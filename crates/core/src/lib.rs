//! Translation core of sdich: no window system, no GPUI.

pub mod config;
pub mod detect;
pub mod ipc;
pub mod keystore;
pub mod lang;
pub mod log;
pub mod ocr;
pub mod paths;
pub mod pool;
pub mod provider;
pub mod smart;
pub mod theme;
pub mod translator;

/// Last four characters of a secret, the only part that may be shown or stored in a file.
pub fn tail(secret: &str) -> String {
    let count = secret.chars().count();
    if count <= 8 {
        return "****".into();
    }
    secret.chars().skip(count - 4).collect()
}
