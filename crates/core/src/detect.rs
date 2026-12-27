//! Finds API keys and local model servers the user already has. Reads files, stores nothing.

use std::collections::HashSet;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::provider::{self, PRESETS, Preset};

#[derive(Clone, Serialize)]
pub struct Found {
    /// `<provider>:<last four characters>`, the argument of `sdich providers import`.
    pub id: String,
    pub provider: &'static str,
    pub provider_name: &'static str,
    /// The file, or `environment`.
    pub source: String,
    /// The variable or field that holds the key.
    pub name: String,
    pub tail: String,
    #[serde(skip)]
    pub secret: String,
}

// A derived Debug would print the secret.
impl std::fmt::Debug for Found {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Found({} in {})", self.id, self.source)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LocalServer {
    pub provider: &'static str,
    pub name: &'static str,
    pub base_url: &'static str,
}

const ENV_FILES: &[&str] = &[
    ".zshenv",
    ".zshrc",
    ".zprofile",
    ".bashrc",
    ".bash_profile",
    ".profile",
    ".env",
    ".secrets",
    ".config/fish/config.fish",
    ".config/zsh/.zshenv",
    ".config/zsh/.zshrc",
    ".config/uwsm/env",
    ".config/uwsm/default",
    ".config/goose/.env",
    ".hermes/.env",
    ".aider.env",
];

/// JSON files shaped `{ "<provider>": { "type": "api", "key": "…" } }`.
const AUTH_FILES: &[&str] = &[".local/share/opencode/auth.json"];

const MAX_FILE: u64 = 1024 * 1024;

fn read_small(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

fn looks_like_key(value: &str) -> bool {
    value.len() >= 16
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
}

/// Reads `NAME=value`, `export NAME="value"` and fish's `set -gx NAME value`.
fn parse_line(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    let line = line.strip_prefix("export ").unwrap_or(line).trim_start();
    let (name, value) = if let Some(rest) = line.strip_prefix("set ") {
        rest.trim_start_matches(|c: char| c == '-' || c.is_ascii_lowercase() || c == ' ')
            .split_once(' ')?
    } else {
        line.split_once('=')?
    };
    let value = value.trim();
    let value = match value.chars().next()? {
        quote @ ('"' | '\'') => value[1..].split(quote).next()?,
        _ => value.split([' ', '\t', '#', ';']).next()?,
    };
    Some((name.trim(), value))
}

struct Scan {
    home: PathBuf,
    seen: HashSet<String>,
    found: Vec<Found>,
}

impl Scan {
    fn add(&mut self, preset: &'static Preset, source: &str, name: &str, secret: &str) {
        // GOOGLE_API_KEY is shared by many Google products; only this shape is an AI Studio key.
        let other_google = name == "GOOGLE_API_KEY" && !secret.starts_with("AIza");
        if !looks_like_key(secret) || other_google || !self.seen.insert(secret.into()) {
            return;
        }
        let tail = crate::tail(secret);
        self.found.push(Found {
            id: format!("{}:{tail}", preset.id),
            provider: preset.id,
            provider_name: preset.name,
            source: source.into(),
            name: name.into(),
            tail,
            secret: secret.into(),
        });
    }

    fn variable(&mut self, source: &str, name: &str, value: &str) {
        if let Some(preset) = PRESETS.iter().find(|p| p.env_names.contains(&name)) {
            self.add(preset, source, name, value);
        }
    }

    fn label(&self, path: &Path) -> String {
        match path.strip_prefix(&self.home) {
            Ok(relative) => {
                let parts: Vec<_> = relative.iter().map(|part| part.to_string_lossy()).collect();
                format!("~/{}", parts.join("/"))
            }
            Err(_) => path.display().to_string(),
        }
    }

    fn env_file(&mut self, path: &Path) {
        let Some(text) = read_small(path) else { return };
        let source = self.label(path);
        for (name, value) in text.lines().filter_map(parse_line) {
            self.variable(&source, name, value);
        }
    }

    fn auth_file(&mut self, path: &Path) {
        let Some(Value::Object(entries)) =
            read_small(path).and_then(|text| serde_json::from_str(&text).ok())
        else {
            return;
        };
        let source = self.label(path);
        for (name, entry) in &entries {
            let id = if name == "google" { "gemini" } else { name };
            // Only plain API keys. OAuth sessions of a subscription are never touched.
            if entry["type"] == "api"
                && let (Some(preset), Some(key)) = (provider::preset(id), entry["key"].as_str())
                && preset.key_page.is_some()
            {
                self.add(preset, &source, name, key);
            }
        }
    }
}

/// Keys in `home` and in the given environment. The first place that holds a key wins.
pub fn keys(home: &Path, environment: impl Iterator<Item = (String, String)>) -> Vec<Found> {
    let mut scan = Scan {
        home: home.into(),
        seen: HashSet::new(),
        found: Vec::new(),
    };
    for file in ENV_FILES {
        scan.env_file(&home.join(file));
    }
    let mut extra: Vec<PathBuf> = std::fs::read_dir(home.join(".config/environment.d"))
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "conf"))
        .collect();
    extra.sort();
    for path in extra {
        scan.env_file(&path);
    }
    for file in AUTH_FILES {
        scan.auth_file(&home.join(file));
    }
    for (name, value) in environment {
        scan.variable("environment", &name, &value);
    }
    scan.found
}

/// Model servers listening on this machine. Only checks that the port is open.
pub fn local_servers() -> Vec<LocalServer> {
    [("ollama", 11434), ("lmstudio", 1234)]
        .into_iter()
        .filter(|(_, port)| {
            let address = SocketAddr::from(([127, 0, 0, 1], *port));
            TcpStream::connect_timeout(&address, Duration::from_millis(150)).is_ok()
        })
        .filter_map(|(id, _)| provider::preset(id))
        .map(|preset| LocalServer {
            provider: preset.id,
            name: preset.name,
            base_url: preset.base_url,
        })
        .collect()
}
