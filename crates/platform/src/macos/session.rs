//! What macOS remembers for the user: the start at login, and notifications.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_foundation::{NSBundle, NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotificationRequest,
    UNUserNotificationCenter,
};

const APP: &str = "io.github.luukhoahoc.sdich";

/// The login item of sdich, a file that macOS reads when the user signs in.
fn login_item() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join("Library/LaunchAgents")
            .join(format!("{APP}.plist")),
    )
}

fn plist(program: &Path, argument: &str) -> String {
    let escape = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let program = escape(&program.to_string_lossy());
    let argument = escape(argument);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key><string>{APP}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{program}</string>
		<string>{argument}</string>
	</array>
	<key>RunAtLoad</key><true/>
	<key>ProcessType</key><string>Interactive</string>
</dict>
</plist>
"#
    )
}

/// Starts `program` with `argument` when the user signs in, or no longer does.
pub fn start_at_login(program: &Path, argument: &str, on: bool) -> Result<()> {
    let file = login_item().context("there is no home folder")?;
    if !on {
        return match std::fs::remove_file(&file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        };
    }
    // macOS runs a downloaded app from a folder that is gone after a restart, until the user moves
    // the app.
    anyhow::ensure!(
        !program.to_string_lossy().contains("/AppTranslocation/"),
        "move sdich to the Applications folder first"
    );
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(&file, plist(program, argument)).context("cannot save the login item")
}

/// Shows a short message. Only `sdich.app` may show one.
pub fn notify(message: &str) -> Result<()> {
    anyhow::ensure!(
        NSBundle::mainBundle().bundleIdentifier().is_some(),
        "notifications need sdich.app"
    );
    let message = message.to_string();
    let allowed = RcBlock::new(move |granted: Bool, _: *mut NSError| {
        if !granted.as_bool() {
            return;
        }
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str("sdich"));
        content.setBody(&NSString::from_str(&message));
        // One name, so that a new message takes the place of the old one.
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(APP),
            &content,
            None,
        );
        UNUserNotificationCenter::currentNotificationCenter()
            .addNotificationRequest_withCompletionHandler(&request, None);
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert, &allowed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_login_item_names_the_program() {
        let text = plist(Path::new("/Applications/a & b.app/sdich"), "--background");
        assert!(text.contains("<string>/Applications/a &amp; b.app/sdich</string>"));
        assert!(text.contains("<string>--background</string>"));
    }
}
