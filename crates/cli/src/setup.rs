//! Key binds and window rules for Hyprland.

use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::json;

use crate::Output;

const FILE: &str = "sdich.lua";
const REQUIRE: &str = r#"require("hypr.sdich")"#;

const LUA: &str = r#"-- sdich: translate selected text. Change the keys as you like.
hl.bind("SUPER + D", hl.dsp.exec_cmd("sdich selection"), { description = "Translate selection" })
hl.bind("SUPER + ALT + D", hl.dsp.exec_cmd("sdich replace"), { description = "Replace selection with its translation" })
hl.bind("SUPER + Y", hl.dsp.exec_cmd("sdich input"), { description = "Open the translate window" })
hl.bind("SUPER + ALT + T", hl.dsp.exec_cmd("sdich ocr"), { description = "Translate a screen region" })
hl.bind("SUPER + ALT + E", hl.dsp.exec_cmd("sdich smart"), { description = "Smart editing on or off" })

-- The popup and the icons appear at once, without the layer animation.
hl.layer_rule({ match = { namespace = "^sdich-(popup|icon|tip)$" }, no_anim = true })
-- The translate window floats in the middle.
hl.window_rule({ match = { class = "^sdich$" }, float = true, center = true })

-- Starts with the session, so the first hotkey is as fast as the next ones. The settings of sdich
-- can turn that off.
hl.on("hyprland.start", function()
  hl.exec_cmd("sdich start --session")
end)
"#;

pub fn hyprland(dir: &Path, write: bool) -> Result<Output> {
    let path = dir.join(FILE);
    let next = format!(
        "Add this line to {}:\n{REQUIRE}",
        dir.join("hyprland.lua").display()
    );
    if !write {
        return Ok(Output::new(
            format!(
                "{LUA}\n-- Save it as {} or run: sdich setup hyprland --write",
                path.display()
            ),
            json!({ "lua": LUA, "path": path, "require": REQUIRE, "written": false }),
        ));
    }
    std::fs::create_dir_all(dir)?;
    // `create_new` never touches a file that exists.
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(mut file) => file.write_all(LUA.as_bytes())?,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            bail!("{} exists and was not changed", path.display())
        }
        Err(error) => return Err(error).context(format!("cannot create {}", path.display())),
    }
    Ok(Output::new(
        format!("Created {}\n{next}", path.display()),
        json!({ "lua": LUA, "path": path, "require": REQUIRE, "written": true }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_creates_one_file_and_changes_none() {
        let dir = tempfile::tempdir().unwrap();
        let main = dir.path().join("hyprland.lua");
        std::fs::write(&main, "-- mine\n").unwrap();

        let printed = hyprland(dir.path(), false).unwrap();
        assert!(printed.text.contains("sdich selection"));
        assert!(printed.text.contains("sdich-(popup|icon|tip)"));
        assert!(!dir.path().join(FILE).exists());

        let written = hyprland(dir.path(), true).unwrap();
        assert!(written.text.ends_with(REQUIRE));
        assert_eq!(std::fs::read_to_string(dir.path().join(FILE)).unwrap(), LUA);
        assert_eq!(std::fs::read_to_string(&main).unwrap(), "-- mine\n");

        std::fs::write(dir.path().join(FILE), "-- edited by hand\n").unwrap();
        assert!(hyprland(dir.path(), true).is_err());
        let kept = std::fs::read_to_string(dir.path().join(FILE)).unwrap();
        assert_eq!(kept, "-- edited by hand\n");
    }
}
