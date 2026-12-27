//! The keys in `sdich.lua`, the file that `sdich setup hyprland` writes. A change touches only the
//! key in its own line, because people edit that file too.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context as _, Result};
use sdich_platform::hyprland::{Bind, Hyprland};

use crate::text::tr;

const FILE: &str = "sdich.lua";
/// The commands a key can run, in the order of the setup file.
pub const COMMANDS: [&str; 5] = ["selection", "replace", "input", "ocr", "smart"];
/// The modifiers the settings offer, with Hyprland's bits for them.
pub const MODIFIERS: [(&str, u32); 5] = [
    ("SUPER", 64),
    ("SUPER + ALT", 72),
    ("SUPER + CTRL", 68),
    ("SUPER + SHIFT", 65),
    ("CTRL + ALT", 12),
];
/// Hyprland needs a moment to load its files again.
const LOAD_CHECKS: u32 = 20;
const LOAD_PAUSE: Duration = Duration::from_millis(100);

const START: &str = r#"hl.exec_cmd("sdich start")"#;
const START_WITH_SESSION: &str = r#"hl.exec_cmd("sdich start --session")"#;

pub fn name(command: &str) -> &'static str {
    match command {
        "selection" => tr("Translate to read", "Dịch để đọc"),
        "replace" => tr("Translate and replace", "Dịch thay thế"),
        "input" => tr("Open the window", "Mở cửa sổ dịch"),
        "ocr" => tr("Translate a screen region", "Dịch vùng màn hình"),
        _ => tr("Smart editing on or off", "Bật tắt chỉnh sửa thông minh"),
    }
}

/// Keys and the command they run, for example `SUPER + D` and `selection`.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Hotkeys(pub Vec<(String, &'static str)>);

/// The keys and the command of a line that binds a key to sdich.
fn parse_line(line: &str) -> Option<(&str, &'static str)> {
    let (keys, rest) = line.trim().strip_prefix("hl.bind(\"")?.split_once('"')?;
    let wanted = rest.split_once("\"sdich ")?.1.split_once('"')?.0;
    let command = COMMANDS.into_iter().find(|command| *command == wanted)?;
    Some((keys, command))
}

impl Hotkeys {
    pub fn read(dir: &Path) -> Self {
        Self::parse(&std::fs::read_to_string(dir.join(FILE)).unwrap_or_default())
    }

    fn parse(lua: &str) -> Self {
        let binds = lua.lines().filter_map(parse_line);
        Self(
            binds
                .map(|(keys, command)| (keys.to_string(), command))
                .collect(),
        )
    }

    /// The keys that run `command`.
    pub fn of(&self, command: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(_, other)| *other == command)
            .map(|(keys, _)| keys.as_str())
    }
}

pub fn exists(dir: &Path) -> bool {
    dir.join(FILE).exists()
}

/// The modifiers and the key of `SUPER + ALT + D`. `None` for keys that are written in another way.
pub fn split(keys: &str) -> Option<(u32, String)> {
    let mut parts: Vec<String> = keys
        .split('+')
        .map(|part| part.trim().to_uppercase())
        .collect();
    let key = parts.pop().filter(|key| !key.is_empty())?;
    let mut mods = 0;
    for part in parts {
        mods |= match part.as_str() {
            "SHIFT" => 1,
            "CTRL" | "CONTROL" => 4,
            "ALT" => 8,
            "SUPER" => 64,
            _ => return None,
        };
    }
    Some((mods, key))
}

/// The file with other keys for `command`. A command without a line gets one below the others.
fn with_keys(lua: &str, command: &str, keys: &str) -> String {
    let is_own = |line: &str| parse_line(line).is_some_and(|(_, other)| other == command);
    let lines: Vec<&str> = lua.split_inclusive('\n').collect();
    let mut changed = String::with_capacity(lua.len() + 100);
    if let Some(own) = lines.iter().position(|line| is_own(line)) {
        for (at, line) in lines.iter().enumerate() {
            match line.split('"').nth(1) {
                Some(old) if at == own => {
                    changed += &line.replacen(&format!("\"{old}\""), &format!("\"{keys}\""), 1);
                }
                _ => changed += line,
            }
        }
        return changed;
    }
    let added = format!(
        "hl.bind(\"{keys}\", hl.dsp.exec_cmd(\"sdich {command}\"), {{ description = \"{}\" }})\n",
        description(command)
    );
    let last = lines.iter().rposition(|line| parse_line(line).is_some());
    let below = last.map_or(lines.len(), |last| last + 1);
    changed.extend(lines[..below].iter().copied());
    if !changed.is_empty() && !changed.ends_with('\n') {
        changed.push('\n');
    }
    changed += &added;
    changed.extend(lines[below..].iter().copied());
    changed
}

/// What Hyprland shows for the key. The same words as in the setup file.
fn description(command: &str) -> &'static str {
    match command {
        "selection" => "Translate selection",
        "replace" => "Replace selection with its translation",
        "input" => "Open the translate window",
        "ocr" => "Translate a screen region",
        _ => "Smart editing on or off",
    }
}

/// Writes to a temporary file first. A symlink stays one, because dotfiles are often linked.
fn write(path: &Path, text: &str) -> Result<()> {
    let path = path.canonicalize()?;
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temporary, text)?;
    let done = std::fs::metadata(&path)
        .and_then(|old| std::fs::set_permissions(&temporary, old.permissions()))
        .and_then(|()| std::fs::rename(&temporary, &path));
    if done.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    done.with_context(|| format!("cannot write {}", path.display()))
}

/// The bind that already uses these keys, apart from the one that is about to change.
fn owner<'a>(
    binds: &'a [Bind],
    wanted: &(u32, String),
    current: Option<&(u32, String)>,
) -> Option<&'a Bind> {
    if current == Some(wanted) {
        return None;
    }
    binds
        .iter()
        .find(|bind| bind.mods == wanted.0 && bind.key.eq_ignore_ascii_case(&wanted.1))
}

/// Gives `command` other keys and makes Hyprland use them. The error is a text for the user.
pub fn change(hyprland: &Hyprland, dir: &Path, command: &str, keys: &str) -> Result<(), String> {
    let path = dir.join(FILE);
    let lua = std::fs::read_to_string(&path).map_err(|error| {
        let cannot = tr("Cannot read", "Không đọc được");
        format!("{cannot} {}: {error}", path.display())
    })?;
    let failed = |error: anyhow::Error| format!("{error:#}");
    let hotkeys = Hotkeys::parse(&lua);
    let wanted = split(keys).ok_or_else(|| keys.to_string())?;
    let refused = |action: &str| {
        let (kept, is_used) = (
            tr("Not changed", "Không đổi"),
            tr("is used by", "đang dùng cho"),
        );
        Err(format!("{kept}. {keys} {is_used}: {action}"))
    };
    // Hyprland may not have loaded this file, so it is checked on its own too.
    let own = hotkeys
        .0
        .iter()
        .find(|(other, of)| *of != command && split(other).as_ref() == Some(&wanted));
    if let Some((_, other)) = own {
        return refused(name(other));
    }
    let current = hotkeys.of(command).and_then(split);
    let binds = hyprland.binds().map_err(failed)?;
    if let Some(bind) = owner(&binds, &wanted, current.as_ref()) {
        return refused(match bind.description.as_str() {
            "" => tr("another action", "một thao tác khác"),
            action => action,
        });
    }
    write(&path, &with_keys(&lua, command, keys)).map_err(failed)?;
    hyprland.reload().map_err(failed)?;
    for _ in 0..LOAD_CHECKS {
        let binds = hyprland.binds().map_err(failed)?;
        if owner(&binds, &wanted, None).is_some() {
            return Ok(());
        }
        std::thread::sleep(LOAD_PAUSE);
    }
    Err(tr(
        "Saved, but Hyprland does not load sdich.lua. Add require(\"hypr.sdich\") to hyprland.lua.",
        "Đã lưu, nhưng Hyprland chưa nạp sdich.lua. Thêm require(\"hypr.sdich\") vào hyprland.lua.",
    )
    .into())
}

/// Makes the start line in the file ask the settings. An older setup file starts sdich always.
/// `on` is the new setting: only then is a file without that line a problem.
pub fn follow_session(dir: &Path, on: bool) -> Result<(), String> {
    let path = dir.join(FILE);
    let lua = std::fs::read_to_string(&path).unwrap_or_default();
    if lua.contains(START_WITH_SESSION) {
        return Ok(());
    }
    if lua.contains(START) {
        return write(&path, &lua.replacen(START, START_WITH_SESSION, 1))
            .map_err(|error| format!("{error:#}"));
    }
    if !on {
        return Ok(());
    }
    Err(tr(
        "sdich.lua has no line that starts sdich. Copy it from: sdich setup hyprland",
        "sdich.lua chưa có dòng khởi động sdich. Chép dòng đó từ: sdich setup hyprland",
    )
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LUA: &str = r#"-- hl.bind("SUPER + Q", hl.dsp.exec_cmd("sdich input"))
hl.bind("SUPER + D", hl.dsp.exec_cmd("sdich selection"), { description = "SUPER + D" })
	hl.bind("SUPER+Y",hl.dsp.exec_cmd("sdich input"))  -- mine
hl.bind("SUPER + E", hl.dsp.exec_cmd("other tool"))
-- end"#;

    #[test]
    fn hotkeys_come_from_the_setup_file() {
        let hotkeys = Hotkeys::parse(LUA);
        assert_eq!(hotkeys.of("selection"), Some("SUPER + D"));
        assert_eq!(hotkeys.of("input"), Some("SUPER+Y"));
        assert_eq!(hotkeys.of("smart"), None);
        assert_eq!(hotkeys.0.len(), 2);
    }

    #[test]
    fn a_new_key_changes_only_its_own_text() {
        let changed = with_keys(LUA, "input", "SUPER + ALT + J");
        assert_eq!(changed, LUA.replace("SUPER+Y", "SUPER + ALT + J"));
        let changed = with_keys(LUA, "selection", "SUPER + J");
        assert_eq!(changed, LUA.replacen("SUPER + D", "SUPER + J", 1));
    }

    #[test]
    fn a_command_without_a_line_gets_one_below_the_others() {
        let changed = with_keys(LUA, "smart", "SUPER + ALT + E");
        assert_eq!(
            Hotkeys::parse(&changed).of("smart"),
            Some("SUPER + ALT + E")
        );
        let others: Vec<&str> = changed
            .lines()
            .filter(|line| !line.contains("sdich smart"))
            .collect();
        assert_eq!(others, LUA.lines().collect::<Vec<_>>());
        assert_eq!(
            Hotkeys::parse(&with_keys("-- x", "smart", "SUPER + E"))
                .0
                .len(),
            1
        );
    }

    #[test]
    fn a_change_never_damages_an_unusual_file() {
        let changed = with_keys(&LUA.replace('\n', "\r\n"), "input", "SUPER + J");
        assert_eq!(
            changed,
            LUA.replace("SUPER+Y", "SUPER + J").replace('\n', "\r\n")
        );
        // Two hotkeys for one command are a choice of the user, so the second one stays.
        let bind = |keys| format!("hl.bind(\"{keys}\", hl.dsp.exec_cmd(\"sdich ocr\"))\n");
        let two = bind("SUPER + F1") + &bind("SUPER + F2");
        assert_eq!(
            with_keys(&two, "ocr", "SUPER + J"),
            bind("SUPER + J") + &bind("SUPER + F2")
        );
        // Single quotes are not read, so that line is left alone.
        let quoted = "hl.bind('SUPER + D', hl.dsp.exec_cmd('sdich ocr'))";
        assert!(with_keys(quoted, "ocr", "SUPER + J").starts_with(&format!("{quoted}\n")));
        assert_eq!(
            Hotkeys::parse(&with_keys("", "ocr", "SUPER + J")).0.len(),
            1
        );
    }

    #[test]
    fn a_file_without_a_start_line_matters_only_when_turning_on() {
        let dir = std::env::temp_dir().join(format!("sdich-session-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(FILE), LUA).unwrap();
        let (off, on) = (follow_session(&dir, false), follow_session(&dir, true));
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(off.is_ok() && on.is_err());
    }

    #[test]
    fn keys_in_use_have_an_owner() {
        let bind = |mods, key: &str| Bind {
            mods,
            key: key.into(),
            description: String::new(),
        };
        let binds = [bind(68, "e"), bind(64, "D")];
        let keys = |text| split(text).unwrap();
        assert_eq!(keys("ALT + SUPER + d"), (72, "D".into()));
        assert_eq!(split("SUPER ALT + D"), None);
        assert!(owner(&binds, &keys("SUPER + CTRL + E"), None).is_some());
        assert!(owner(&binds, &keys("SUPER + D"), Some(&keys("SUPER + D"))).is_none());
        assert!(owner(&binds, &keys("SUPER + ALT + D"), Some(&keys("SUPER + D"))).is_none());
    }

    #[test]
    fn a_change_keeps_a_link_and_the_mode_of_the_file() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = std::env::temp_dir().join(format!("sdich-hotkeys-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let real = dir.join("real.lua");
        std::fs::write(&real, format!("{LUA}\n{START}\n")).unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o640)).unwrap();
        std::os::unix::fs::symlink(&real, dir.join(FILE)).unwrap();
        follow_session(&dir, false).unwrap();
        follow_session(&dir, false).unwrap();
        let text = std::fs::read_to_string(&real).unwrap();
        let link = dir.join(FILE).is_symlink();
        let mode = std::fs::metadata(&real).unwrap().permissions().mode() & 0o777;
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(text, format!("{LUA}\n{START_WITH_SESSION}\n"));
        assert!(link && mode == 0o640);
    }
}
