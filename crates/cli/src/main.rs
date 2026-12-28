//! The `sdich` command. Hotkeys run it; it hands the work to the daemon.

mod setup;

use std::env::consts::EXE_SUFFIX;
use std::io::{IsTerminal, Read};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use sdich_core::config::Config;
use sdich_core::ipc::{self, Request};
use sdich_core::translator::Translator;
use sdich_core::{detect, keystore, log::Log, ocr, paths, theme};
use serde_json::{Value, json};

#[derive(Parser)]
#[command(
    name = "sdich",
    version,
    about = "Translate selected text anywhere on the desktop"
)]
struct Cli {
    /// Print JSON instead of text.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Translate the selected text in a popup at the pointer. Run it again to close the popup.
    Selection,
    /// Replace the selected text with its translation.
    Replace,
    /// Turn smart editing on or off. Without a word it changes to the other one.
    Smart { state: Option<Switch> },
    /// Open the window to type or paste text in.
    Input,
    /// Translate the text in a screen region or in an image file.
    Ocr {
        #[arg(long, value_name = "FILE")]
        image: Option<PathBuf>,
        /// Tesseract language, for example eng or eng+vie. Default: ocr_lang in the config.
        #[arg(long)]
        lang: Option<String>,
    },
    /// Translate text in the terminal. Reads standard input when no text is given.
    Translate {
        text: Vec<String>,
        /// Language code, for example en. Default: chosen automatically.
        #[arg(long)]
        to: Option<String>,
        /// Edit the text as smart editing does, also when it is off in the settings.
        #[arg(long)]
        smart: bool,
    },
    /// Manage translation services and their keys. Without a subcommand it opens the window.
    Providers {
        #[command(subcommand)]
        command: Option<Providers>,
    },
    /// Open the settings.
    Settings,
    /// Show the palette taken from the Omarchy theme.
    Theme,
    /// Connect sdich to the desktop.
    Setup {
        #[command(subcommand)]
        command: Setup,
    },
    /// Start the daemon. The other commands do it on their own.
    Start {
        /// Start only when the settings say so. For the start of the desktop session.
        #[arg(long)]
        session: bool,
    },
    /// Show what the daemon is doing.
    Status,
    /// Close the popup.
    Close,
    /// Stop the daemon.
    Quit,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Switch {
    On,
    Off,
}

#[derive(Subcommand)]
enum Providers {
    /// Services, their place in the chain and their keys.
    List,
    /// Look for keys and local model servers on this machine. Stores nothing.
    Detect,
    /// Store one key that detect found, for example groq:x9Qa.
    Import { id: String },
    /// Store a key read from standard input.
    Add { provider: String },
    /// Delete a key from the pool, for example groq k1.
    Remove { provider: String, key: String },
    /// Send one request to check a key. Without a key it checks every key of the provider.
    Test {
        provider: String,
        key: Option<String>,
    },
}

#[derive(Subcommand)]
enum Setup {
    /// Print the key binds for Hyprland.
    Hyprland {
        /// Create ~/.config/hypr/sdich.lua. No existing file is changed.
        #[arg(long)]
        write: bool,
    },
}

/// What a command prints: text for people, JSON for programs.
struct Output {
    text: String,
    data: Value,
}

impl Output {
    fn new(text: impl Into<String>, data: Value) -> Self {
        Self {
            text: text.into(),
            data,
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let as_json = cli.json;
    match run(cli.command) {
        Ok(output) if as_json => println!("{}", output.data),
        Ok(output) if output.text.is_empty() => {}
        Ok(output) => println!("{}", output.text),
        Err(error) => {
            if as_json {
                println!("{}", json!({ "error": format!("{error:#}") }));
            } else {
                eprintln!("sdich: {error:#}");
            }
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

fn run(command: Cmd) -> Result<Output> {
    match command {
        Cmd::Selection => ask(Request::Selection),
        Cmd::Replace => ask(Request::Replace),
        Cmd::Smart { state } => {
            let on = state.map(|state| state == Switch::On);
            let data = ask(Request::Smart { on })?.data;
            let word = if data["smart"] == true { "on" } else { "off" };
            Ok(Output::new(format!("Smart editing is {word}"), data))
        }
        Cmd::Input => ask(Request::Input),
        Cmd::Ocr { image: None, .. } => ask(Request::Ocr),
        Cmd::Ocr {
            image: Some(image),
            lang,
        } => read_image(image, lang),
        Cmd::Translate { text, to, smart } => translate(text, to, smart),
        Cmd::Providers { command: None } => ask(Request::Providers),
        Cmd::Providers {
            command: Some(command),
        } => providers(command),
        Cmd::Settings => ask(Request::Settings),
        Cmd::Theme => {
            let (palette, source) = theme::load(&paths::theme_dirs());
            let from = match &source {
                Some(path) => path.display().to_string(),
                None => "built-in palette, no Omarchy theme found".into(),
            };
            let text = format!("{from}\n{} · accent {}", palette.mode, palette.accent);
            Ok(Output::new(
                text,
                json!({ "source": source, "palette": palette }),
            ))
        }
        Cmd::Setup {
            command: Setup::Hyprland { write },
        } => setup::hyprland(&paths::hypr_config_dir(), write),
        Cmd::Start { session: true } if !Config::load(&paths::config_dir())?.autostart => {
            Ok(Output::new(
                "sdich does not start with the session. The settings can change that.",
                json!({ "running": false }),
            ))
        }
        Cmd::Start { .. } => {
            start_daemon()?;
            Ok(Output::new("sdich is running", json!({ "running": true })))
        }
        Cmd::Status => {
            let data = send(&Request::Status)?;
            Ok(Output::new(serde_json::to_string_pretty(&data)?, data))
        }
        Cmd::Close => send(&Request::Close).map(|data| Output::new("", data)),
        Cmd::Quit => {
            let data = send(&Request::Quit)?;
            // Without this wait, a start right after it finds the old daemon and trusts it.
            let deadline = Instant::now() + Duration::from_secs(3);
            while send(&Request::Status).is_ok() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(Output::new("", data))
        }
    }
}

fn send(request: &Request) -> Result<Value> {
    let response = ipc::send(&paths::socket(), request)?;
    if !response.ok {
        bail!("{}", response.data.as_str().unwrap_or("the command failed"));
    }
    Ok(response.data)
}

/// Sends a request and starts the daemon first when it is not running.
fn ask(request: Request) -> Result<Output> {
    start_daemon()?;
    send(&request).map(|data| Output::new("", data))
}

/// Keeps the daemon from holding the output of this command open. A script that reads the output
/// would wait for as long as the daemon runs.
#[cfg(windows)]
#[allow(unsafe_code)]
fn keep_streams() {
    use std::os::windows::io::AsRawHandle;

    use windows::Win32::Foundation::{
        HANDLE, HANDLE_FLAG_INHERIT, HANDLE_FLAGS, SetHandleInformation,
    };

    let streams = [
        std::io::stdin().as_raw_handle(),
        std::io::stdout().as_raw_handle(),
        std::io::stderr().as_raw_handle(),
    ];
    for stream in streams {
        // A stream that does not exist has nothing to keep.
        let _ =
            unsafe { SetHandleInformation(HANDLE(stream), HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0)) };
    }
}

/// macOS gives the permission of a program that is started here to the terminal. Opened as an app,
/// sdich keeps its own.
fn daemon_command(program: std::path::PathBuf) -> Command {
    #[cfg(target_os = "macos")]
    if let Some(app) = program.ancestors().find(|folder| {
        folder
            .extension()
            .is_some_and(|extension| extension == "app")
    }) {
        let mut command = Command::new("open");
        command.arg("-g").arg(app).arg("--args");
        return command;
    }
    Command::new(program)
}

fn start_daemon() -> Result<()> {
    if send(&Request::Status).is_ok() {
        return Ok(());
    }
    let beside = std::env::current_exe()?.with_file_name(format!("sdich-daemon{EXE_SUFFIX}"));
    let program = if beside.exists() {
        beside
    } else {
        std::path::PathBuf::from("sdich-daemon")
    };
    let mut command = daemon_command(program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        // Its own group, so closing the terminal does not stop it.
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    // Without it the daemon opens its window, as it does for a person who starts it.
    #[cfg(any(windows, target_os = "macos"))]
    command.arg("--background");
    #[cfg(windows)]
    keep_streams();
    command.spawn().context("cannot start sdich-daemon")?;
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        if send(&Request::Status).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    bail!("sdich-daemon did not start. Run sdich-daemon in a terminal to see why")
}

fn translator() -> Result<Translator> {
    Translator::open(
        paths::config_dir(),
        Log::new(paths::state_dir()),
        keystore::open(),
    )
}

fn translate(words: Vec<String>, to: Option<String>, smart: bool) -> Result<Output> {
    let text = if words.is_empty() {
        read_stdin("Type the text, then press Ctrl+D.")?
    } else {
        words.join(" ")
    };
    if text.trim().is_empty() {
        bail!("there is no text to translate");
    }
    let translator = translator()?;
    let done = if smart {
        let into = translator.config().replace_into;
        match translator.edit(&text, to.or(into).as_deref()) {
            Err(error) if error.attempts.is_empty() => {
                bail!("smart editing needs an AI provider that is on")
            }
            done => done?,
        }
    } else {
        translator.translate(&text, to.as_deref())?
    };
    Ok(Output::new(done.text.clone(), serde_json::to_value(done)?))
}

fn read_image(image: PathBuf, lang: Option<String>) -> Result<Output> {
    let translator = translator()?;
    let lang = lang.unwrap_or_else(|| translator.config().ocr_lang);
    let text = ocr::recognize(&image, &lang)?;
    let done = translator.translate(&text, None)?;
    Ok(Output::new(
        format!("{text}\n\n{}", done.text),
        json!({ "text": text, "translation": done }),
    ))
}

fn read_stdin(hint: &str) -> Result<String> {
    let mut input = std::io::stdin();
    if input.is_terminal() {
        eprintln!("{hint}");
    }
    let mut text = String::new();
    input.read_to_string(&mut text)?;
    Ok(text)
}

/// Keys kept only for one session would be lost when this command ends.
fn persistent_translator() -> Result<Translator> {
    let translator = translator()?;
    if !translator.keys_are_persistent() {
        bail!("no keyring is available, so a key cannot be stored. Add it in the window instead");
    }
    Ok(translator)
}

fn providers(command: Providers) -> Result<Output> {
    match command {
        Providers::List => {
            let list = translator()?.providers();
            let lines: Vec<String> = list
                .iter()
                .map(|view| {
                    let place = view
                        .position
                        .map_or("off".to_string(), |position| position.to_string());
                    let keys: Vec<String> = view
                        .keys
                        .iter()
                        .map(|key| format!("{} …{}", key.id, key.tail))
                        .collect();
                    format!("{place:<4}{:<12}{}", view.id, keys.join(", "))
                })
                .collect();
            Ok(Output::new(lines.join("\n"), json!({ "providers": list })))
        }
        Providers::Detect => {
            let keys = detect::keys(&paths::home(), std::env::vars());
            let servers = detect::local_servers();
            let mut lines: Vec<String> = keys
                .iter()
                .map(|key| format!("{:<18}{} ({})", key.id, key.source, key.name))
                .collect();
            lines.extend(
                servers
                    .iter()
                    .map(|server| format!("{:<18}{}", server.name, server.base_url)),
            );
            if lines.is_empty() {
                lines.push("No key was found".into());
            } else if !keys.is_empty() {
                lines.push(
                    "\nNothing was stored. Store one with: sdich providers import <id>".into(),
                );
            }
            Ok(Output::new(
                lines.join("\n"),
                json!({ "keys": keys, "local_servers": servers }),
            ))
        }
        Providers::Import { id } => {
            let found = detect::keys(&paths::home(), std::env::vars());
            let mut matching = found.iter().filter(|key| key.id == id);
            let key = matching
                .next()
                .with_context(|| format!("no key {id} was found. See: sdich providers detect"))?;
            if matching.next().is_some() {
                bail!("more than one key matches {id}. Add it with: sdich providers add");
            }
            store(key.provider, &key.secret)
        }
        Providers::Add { provider } => {
            let secret = read_stdin("Paste the key, press Enter, then press Ctrl+D.")?;
            store(&provider, &secret)
        }
        Providers::Remove { provider, key } => {
            persistent_translator()?.remove_key(&provider, &key)?;
            let _ = send(&Request::Reload);
            Ok(Output::new(
                format!("Deleted {key} of {provider}"),
                json!({ "removed": key, "provider": provider }),
            ))
        }
        Providers::Test { provider, key } => test(&provider, key.as_deref()),
    }
}

fn store(provider: &str, secret: &str) -> Result<Output> {
    persistent_translator()?.add_key(provider, secret)?;
    // A running daemon picks the new key up; without one there is nothing to tell.
    let _ = send(&Request::Reload);
    let tail = sdich_core::tail(secret.trim());
    Ok(Output::new(
        format!("Stored …{tail} for {provider}"),
        json!({ "stored": tail, "provider": provider }),
    ))
}

fn test(provider: &str, key: Option<&str>) -> Result<Output> {
    let translator = translator()?;
    let view = translator
        .providers()
        .into_iter()
        .find(|view| view.id == provider)
        .with_context(|| format!("unknown provider {provider}"))?;
    let keys: Vec<_> = view
        .keys
        .iter()
        .filter(|entry| key.is_none_or(|id| id == entry.id))
        .collect();
    let mut results = Vec::new();
    if keys.is_empty() {
        if view.key_page.is_some() || key.is_some() {
            bail!("{} has no such key", view.name);
        }
        results.push((
            "keyless".to_string(),
            translator.check_secret(provider, None),
        ));
    }
    for entry in keys {
        results.push((
            format!("{} …{}", entry.id, entry.tail),
            translator.check_key(provider, &entry.id),
        ));
    }
    let rows: Vec<(String, String)> = results
        .into_iter()
        .map(|(name, result)| match result {
            Ok(()) => (name, "valid (200)".into()),
            Err(failure) => (name, failure.to_string()),
        })
        .collect();
    let lines: Vec<String> = rows
        .iter()
        .map(|(name, result)| format!("{name}: {result}"))
        .collect();
    let data: Vec<Value> = rows
        .iter()
        .map(|(name, result)| json!({ "key": name, "result": result }))
        .collect();
    Ok(Output::new(lines.join("\n"), json!({ "results": data })))
}
