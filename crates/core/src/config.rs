//! User settings. Holds no secret: a key appears only as an id and its last four characters.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

pub const FILE: &str = "config.toml";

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
    /// Window classes where the icon never shows.
    pub icon_never_in: Vec<String>,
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
            terminals: [
                "kitty",
                "com.mitchellh.ghostty",
                "ghostty",
                "alacritty",
                "foot",
                "org.wezfurlong.wezterm",
            ]
            .map(String::from)
            .to_vec(),
            icon: true,
            icon_never_in: Vec::new(),
            providers: BTreeMap::new(),
        }
    }
}

impl Config {
    pub fn load(dir: &Path) -> Result<Self> {
        let path = dir.join(FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                toml::from_str(&text).with_context(|| format!("{} is not valid", path.display()))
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
        config.save(dir.path()).unwrap();
        assert_eq!(Config::load(dir.path()).unwrap(), config);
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
        assert!(config.icon && config.icon_never_in.is_empty());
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
