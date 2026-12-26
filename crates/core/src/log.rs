//! Diagnostic log. The event type has no field that could carry user text, by design.

use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

const MAX_BYTES: u64 = 512 * 1024;

#[derive(Serialize)]
pub struct Event<'a> {
    pub event: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    pub provider: &'a str,
    /// A fixed word or a status code, never text from a request or a response.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub outcome: &'a str,
    pub chars: usize,
    pub ms: u128,
}

#[derive(Clone)]
pub struct Log {
    dir: PathBuf,
}

impl Log {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Best effort: a full disk must not stop a translation.
    pub fn write(&self, event: Event<'_>) {
        let _ = self.append(&event);
    }

    fn append(&self, event: &Event<'_>) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let path = self.dir.join("sdich.log");
        if std::fs::metadata(&path).is_ok_and(|meta| meta.len() > MAX_BYTES) {
            std::fs::rename(&path, self.dir.join("sdich.log.1"))?;
        }
        let mut options = std::fs::OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        let mut line = serde_json::to_value(event)?;
        line["ts"] = seconds.into();
        writeln!(options.open(path)?, "{line}")
    }
}
