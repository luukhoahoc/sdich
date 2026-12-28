//! Secrets live in the OS keyring. Without one they live in memory until the app closes.

use std::collections::HashMap;
use std::sync::Mutex;

use anyhow::{Context, Result};

pub const SERVICE: &str = "sdich";

pub trait KeyStore: Send + Sync {
    fn set(&self, provider: &str, id: &str, secret: &str) -> Result<()>;
    fn get(&self, provider: &str, id: &str) -> Result<String>;
    fn delete(&self, provider: &str, id: &str) -> Result<()>;
    /// False when keys are lost as soon as the app closes.
    fn persistent(&self) -> bool;
}

struct OsKeyring;

impl OsKeyring {
    fn entry(provider: &str, id: &str) -> Result<keyring::Entry> {
        keyring::Entry::new(SERVICE, &format!("{provider}/{id}"))
            .context("the keyring is not available")
    }
}

impl KeyStore for OsKeyring {
    fn set(&self, provider: &str, id: &str, secret: &str) -> Result<()> {
        Self::entry(provider, id)?
            .set_password(secret)
            .context("the keyring refused the key")
    }

    fn get(&self, provider: &str, id: &str) -> Result<String> {
        Self::entry(provider, id)?
            .get_password()
            .context("the key is not in the keyring")
    }

    fn delete(&self, provider: &str, id: &str) -> Result<()> {
        match Self::entry(provider, id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error).context("the keyring did not delete the key"),
        }
    }

    fn persistent(&self) -> bool {
        true
    }
}

#[derive(Default)]
pub struct SessionStore(Mutex<HashMap<String, String>>);

impl KeyStore for SessionStore {
    fn set(&self, provider: &str, id: &str, secret: &str) -> Result<()> {
        self.0
            .lock()
            .unwrap()
            .insert(format!("{provider}/{id}"), secret.into());
        Ok(())
    }

    fn get(&self, provider: &str, id: &str) -> Result<String> {
        self.0
            .lock()
            .unwrap()
            .get(&format!("{provider}/{id}"))
            .cloned()
            .context("the key was kept for an earlier session only")
    }

    fn delete(&self, provider: &str, id: &str) -> Result<()> {
        self.0.lock().unwrap().remove(&format!("{provider}/{id}"));
        Ok(())
    }

    fn persistent(&self) -> bool {
        false
    }
}

/// Picks the OS keyring when it works. `SDICH_KEYRING=off` forces the session store.
pub fn open() -> Box<dyn KeyStore> {
    let disabled = std::env::var("SDICH_KEYRING").is_ok_and(|value| value == "off");
    choose(!disabled && keyring::Entry::store_status().is_ok())
}

fn choose(keyring_works: bool) -> Box<dyn KeyStore> {
    if keyring_works {
        Box::new(OsKeyring)
    } else {
        Box::new(SessionStore::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes to the real keychain, so only the build server runs it.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "writes to the keychain"]
    fn the_keychain_keeps_a_key() {
        OsKeyring.set("groq", "test-of-sdich", "gsk_fake").unwrap();
        // A store that is opened again reads it, as after a restart.
        assert_eq!(open().get("groq", "test-of-sdich").unwrap(), "gsk_fake");
        OsKeyring.delete("groq", "test-of-sdich").unwrap();
        assert!(open().get("groq", "test-of-sdich").is_err());
    }

    #[test]
    fn keyring_absent_keeps_keys_for_the_session_only() {
        let store = choose(false);
        assert!(!store.persistent());
        store.set("groq", "k1", "gsk_fake").unwrap();
        assert_eq!(store.get("groq", "k1").unwrap(), "gsk_fake");
        store.delete("groq", "k1").unwrap();
        assert!(store.get("groq", "k1").is_err());
        assert!(choose(false).get("groq", "k1").is_err());
    }
}
