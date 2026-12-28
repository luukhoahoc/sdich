//! Where sdich keeps its files. Every location can be moved with an environment variable for tests.

use std::path::PathBuf;

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

pub fn home() -> PathBuf {
    env_path("HOME")
        .or_else(|| env_path("USERPROFILE"))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn xdg_config() -> PathBuf {
    env_path("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"))
}

fn xdg_state() -> PathBuf {
    env_path("XDG_STATE_HOME").unwrap_or_else(|| home().join(".local/state"))
}

/// The folder where programs keep settings.
fn settings() -> PathBuf {
    if cfg!(windows) {
        env_path("APPDATA").unwrap_or_else(|| home().join("AppData/Roaming"))
    } else {
        xdg_config()
    }
}

/// The folder for what belongs to this machine only.
fn local() -> PathBuf {
    if cfg!(windows) {
        env_path("LOCALAPPDATA").unwrap_or_else(|| home().join("AppData/Local"))
    } else {
        xdg_state()
    }
}

pub fn config_dir() -> PathBuf {
    env_path("SDICH_CONFIG_DIR").unwrap_or_else(|| settings().join("sdich"))
}

pub fn state_dir() -> PathBuf {
    env_path("SDICH_STATE_DIR").unwrap_or_else(|| local().join("sdich"))
}

pub fn hypr_config_dir() -> PathBuf {
    env_path("SDICH_HYPR_DIR").unwrap_or_else(|| xdg_config().join("hypr"))
}

/// Programs that a desktop starts with its session.
pub fn autostart_dir() -> Option<PathBuf> {
    let dir = xdg_config().join("autostart");
    dir.is_absolute().then_some(dir)
}

pub fn socket() -> PathBuf {
    env_path("SDICH_SOCKET").unwrap_or_else(|| {
        // Both are private to the user, unlike the shared temporary directory.
        env_path("XDG_RUNTIME_DIR")
            .unwrap_or_else(state_dir)
            .join("sdich.sock")
    })
}

/// Directories that may hold the current Omarchy theme, best first.
pub fn theme_dirs() -> Vec<PathBuf> {
    if let Some(dir) = env_path("SDICH_THEME_DIR") {
        return vec![dir];
    }
    vec![
        xdg_config().join("omarchy/current/theme"),
        xdg_state().join("omarchy/current/theme"),
    ]
}
