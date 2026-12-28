//! User settings. Holds no secret: a key appears only as an id and its last four characters.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::smart::{Keep, Smart};

pub const FILE: &str = "config.toml";
/// Languages kept at the top of the list in the popup.
const RECENT: usize = 3;
#[cfg(target_os = "linux")]
const TERMINALS: [&str; 6] = [
    "kitty",
    "com.mitchellh.ghostty",
    "ghostty",
    "alacritty",
    "foot",
    "org.wezfurlong.wezterm",
];
/// Bundle identifiers.
#[cfg(target_os = "macos")]
const TERMINALS: [&str; 7] = [
    "com.apple.Terminal",
    "com.googlecode.iterm2",
    "com.mitchellh.ghostty",
    "net.kovidgoyal.kitty",
    "org.alacritty",
    "com.github.wez.wezterm",
    "dev.warp.Warp-Stable",
];
/// Names of programs.
#[cfg(windows)]
const TERMINALS: [&str; 11] = [
    "windowsterminal",
    "openconsole",
    "conhost",
    "cmd",
    "powershell",
    "pwsh",
    "alacritty",
    "wezterm-gui",
    "mintty",
    "putty",
    "warp",
];

/// Language of the interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ui {
    Vi,
    En,
}

impl Ui {
    /// From the variables that set the language of messages, the strongest first.
    fn of_system(variable: impl Fn(&str) -> Option<String>) -> Self {
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(variable)
            .find(|value| !value.is_empty());
        match locale {
            Some(locale) if locale.starts_with("vi") => Self::Vi,
            _ => Self::En,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    /// The colours of the Omarchy theme, or light and dark as Windows has them.
    #[default]
    Omarchy,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Language most text is translated to.
    pub target: String,
    /// Language used when the text is already in `target`.
    pub second: String,
    /// Providers in the order they are tried.
    pub chain: Vec<String>,
    /// Tesseract language pack(s) used to read a screen region, for example `eng+vie`.
    pub ocr_lang: String,
    /// Window classes that never receive a paste.
    pub terminals: Vec<String>,
    /// Shows an icon beside selected text. A click on it translates the text.
    pub icon: bool,
    /// Shows a second icon that replaces the selected text.
    pub replace_icon: bool,
    /// Window classes where no icon shows.
    pub icon_never_in: Vec<String>,
    /// Width of an icon in pixels.
    pub icon_size: u32,
    /// Language a replaced text gets. `None` follows `target` and `second`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replace_into: Option<String>,
    /// Languages picked in the popup, the last one first.
    pub recent: Vec<String>,
    /// Language of the interface. `None` follows the system.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<Ui>,
    pub appearance: Appearance,
    /// Moves and fades parts of the interface.
    pub motion: bool,
    pub notifications: bool,
    /// Starts with the desktop session. On Windows a person turns it on.
    pub autostart: bool,
    /// Commands and their keys, where sdich registers them itself.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub hotkeys: BTreeMap<String, String>,
    /// What an AI provider must leave as it is.
    pub keep: Keep,
    pub smart: Smart,
    pub providers: BTreeMap<String, ProviderConfig>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<KeyRef>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyRef {
    pub id: String,
    pub tail: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            target: "vi".into(),
            second: "en".into(),
            chain: vec!["google".into()],
            ocr_lang: "eng".into(),
            terminals: TERMINALS.map(String::from).to_vec(),
            icon: true,
            replace_icon: true,
            icon_never_in: Vec::new(),
            icon_size: 28,
            replace_into: None,
            recent: Vec::new(),
            language: None,
            appearance: Appearance::default(),
            motion: true,
            notifications: true,
            autostart: cfg!(not(windows)),
            hotkeys: BTreeMap::new(),
            keep: Keep::default(),
            smart: Smart::default(),
            providers: BTreeMap::new(),
        }
    }
}

impl Config {
    pub fn load(dir: &Path) -> Result<Self> {
        let path = dir.join(FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let mut config: Self = toml::from_str(&text)
                    .with_context(|| format!("{} is not valid", path.display()))?;
                // An icon of 0 px cannot be clicked, and a huge one covers the screen.
                config.icon_size = config.icon_size.clamp(20, 64);
                Ok(config)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
        }
    }

    /// Writes to a temporary file first, so a crash cannot leave half a config behind.
    pub fn save(&self, dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir)?;
        let text = toml::to_string_pretty(self)?;
        let temporary = dir.join(format!("{FILE}.{}.tmp", std::process::id()));
        let mut file = std::fs::File::create(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&temporary, dir.join(FILE))?;
        Ok(())
    }

    /// Adds a key reference and puts its provider in the chain. Returns the id for the keyring.
    pub fn add_key(&mut self, provider: &str, tail: &str) -> String {
        let keys = &mut self.providers.entry(provider.into()).or_default().keys;
        let next = keys
            .iter()
            .filter_map(|key| key.id.strip_prefix('k')?.parse::<u32>().ok())
            .max()
            .unwrap_or(0)
            + 1;
        let id = format!("k{next}");
        keys.push(KeyRef {
            id: id.clone(),
            tail: tail.into(),
        });
        self.enable(provider);
        id
    }

    pub fn remove_key(&mut self, provider: &str, id: &str) {
        if let Some(entry) = self.providers.get_mut(provider) {
            entry.keys.retain(|key| key.id != id);
        }
    }

    pub fn enable(&mut self, provider: &str) {
        if !self.chain.iter().any(|id| id == provider) {
            self.chain.push(provider.into());
        }
    }

    pub fn disable(&mut self, provider: &str) {
        self.chain.retain(|id| id != provider);
    }

    /// Keeps both languages different, because equal ones would translate a text into itself.
    pub fn set_target(&mut self, code: &str) {
        let old = std::mem::replace(&mut self.target, code.into());
        if self.second == code {
            self.second = old;
        }
    }

    pub fn set_second(&mut self, code: &str) {
        let old = std::mem::replace(&mut self.second, code.into());
        if self.target == code {
            self.target = old;
        }
    }

    /// The chosen language of the interface, or the one of the system.
    pub fn ui(&self) -> Ui {
        #[cfg(target_os = "linux")]
        let system = |name: &str| std::env::var(name).ok();
        // An app that was opened here has no `LANG`.
        #[cfg(any(windows, target_os = "macos"))]
        let system = |_: &str| sys_locale::get_locale();
        self.language.unwrap_or_else(|| Ui::of_system(system))
    }

    pub fn remember_language(&mut self, code: &str) {
        self.recent.retain(|known| known != code);
        self.recent.insert(0, code.into());
        self.recent.truncate(RECENT);
    }

    pub fn use_first(&mut self, provider: &str) {
        self.disable(provider);
        self.chain.insert(0, provider.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trip_and_unknown_file_is_default() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Config::load(dir.path()).unwrap(), Config::default());
        let mut config = Config::default();
        assert_eq!(config.add_key("groq", "x9Qa"), "k1");
        assert_eq!(config.add_key("groq", "Zp81"), "k2");
        config.remove_key("groq", "k1");
        assert_eq!(config.add_key("groq", "aaaa"), "k3", "ids are never reused");
        assert_eq!(config.chain, ["google", "groq"]);
        config.use_first("groq");
        assert_eq!(config.chain, ["groq", "google"]);
        config.replace_into = Some("en".into());
        config.language = Some(Ui::Vi);
        config.smart.set_prompt("Only fix typos.");
        config.save(dir.path()).unwrap();
        assert_eq!(Config::load(dir.path()).unwrap(), config);
    }

    #[test]
    fn config_keeps_the_icon_usable() {
        for (written, used) in [(0, 20), (34, 34), (100_000, 64)] {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join(FILE), format!("icon_size = {written}")).unwrap();
            assert_eq!(Config::load(dir.path()).unwrap().icon_size, used);
        }
    }

    #[test]
    fn config_keeps_the_last_three_languages() {
        let mut config = Config::default();
        for code in ["ja", "ko", "ja", "fr", "de"] {
            config.remember_language(code);
        }
        assert_eq!(config.recent, ["de", "fr", "ja"]);
    }

    #[test]
    fn config_takes_the_interface_language_from_the_system() {
        let system = |all: &'static str, lang: &'static str| {
            Ui::of_system(move |name| match name {
                "LC_ALL" => Some(all.into()),
                "LANG" => Some(lang.into()),
                _ => None,
            })
        };
        assert_eq!(system("", "vi_VN.UTF-8"), Ui::Vi);
        assert_eq!(system("en_US.UTF-8", "vi_VN.UTF-8"), Ui::En);
        assert_eq!(Ui::of_system(|_| None), Ui::En);
    }

    #[test]
    fn a_config_of_the_first_version_loads_with_the_icon_on() {
        let dir = tempfile::tempdir().unwrap();
        let old = r#"
target = "vi"
second = "en"
chain = ["groq", "google"]
ocr_lang = "eng"
terminals = ["kitty"]

[providers.groq]
model = "some-model"

[[providers.groq.keys]]
id = "k1"
tail = "x9Qa"
"#;
        std::fs::write(dir.path().join(FILE), old).unwrap();
        let config = Config::load(dir.path()).unwrap();
        assert!(config.icon && config.replace_icon && config.icon_never_in.is_empty());
        assert!(!config.smart.on && config.replace_into.is_none());
        assert!(config.keep.lines && config.keep.links && config.keep.code);
        assert!(config.autostart == cfg!(not(windows)));
        assert!(config.appearance == Appearance::Omarchy);
        assert_eq!(config.chain, ["groq", "google"]);
        assert_eq!(config.providers["groq"].keys[0].tail, "x9Qa");
    }

    #[test]
    fn the_two_languages_never_become_equal() {
        let mut config = Config::default();
        config.set_target("en");
        assert_eq!((&*config.target, &*config.second), ("en", "vi"));
        config.set_second("en");
        assert_eq!((&*config.target, &*config.second), ("vi", "en"));
        config.set_target("ja");
        assert_eq!((&*config.target, &*config.second), ("ja", "en"));
    }

    #[test]
    fn a_broken_config_is_an_error_not_a_reset() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(FILE), "target = [").unwrap();
        assert!(Config::load(dir.path()).is_err());
    }
}
