//! Colours of the current Omarchy theme.

use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Palette {
    /// `dark` or `light`.
    pub mode: String,
    pub accent: String,
    pub selection: String,
    pub muted: String,
    pub background: String,
    pub dark_background: String,
    pub lighter_background: String,
    pub foreground: String,
    pub dark_foreground: String,
    pub red: String,
    pub yellow: String,
    pub green: String,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            mode: "dark".into(),
            accent: "#f5c518".into(),
            selection: "#3a3a46".into(),
            muted: "#50505e".into(),
            background: "#1c1c22".into(),
            dark_background: "#141418".into(),
            lighter_background: "#2a2a33".into(),
            foreground: "#e6e6ea".into(),
            dark_foreground: "#9a9aa6".into(),
            red: "#f2777a".into(),
            yellow: "#f5c518".into(),
            green: "#8fce8b".into(),
        }
    }
}

impl Palette {
    /// The built-in light colours. The default ones are dark.
    pub fn light() -> Self {
        Self {
            mode: "light".into(),
            accent: "#8a5a00".into(),
            selection: "#dcdce6".into(),
            muted: "#c4c4ce".into(),
            background: "#fafafb".into(),
            dark_background: "#ffffff".into(),
            lighter_background: "#ececf1".into(),
            foreground: "#24242b".into(),
            dark_foreground: "#5c5c68".into(),
            red: "#c0282f".into(),
            yellow: "#8a5a00".into(),
            green: "#2b7a1b".into(),
        }
    }
}

fn is_colour(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Reads `colors.toml`. A missing or malformed key keeps the built-in value.
pub fn parse(text: &str) -> Option<Palette> {
    let table: toml::Table = text.parse().ok()?;
    let mut palette = Palette::default();
    if let Some(mode @ ("dark" | "light")) = table.get("mode").and_then(|value| value.as_str()) {
        palette.mode = mode.into();
    }
    let fields = [
        ("accent", &mut palette.accent),
        ("selection", &mut palette.selection),
        ("muted", &mut palette.muted),
        ("background", &mut palette.background),
        ("dark_background", &mut palette.dark_background),
        ("lighter_background", &mut palette.lighter_background),
        ("foreground", &mut palette.foreground),
        ("dark_foreground", &mut palette.dark_foreground),
        ("red", &mut palette.red),
        ("yellow", &mut palette.yellow),
        ("green", &mut palette.green),
    ];
    for (key, slot) in fields {
        if let Some(value) = table.get(key).and_then(|value| value.as_str())
            && is_colour(value)
        {
            *slot = value.to_lowercase();
        }
    }
    Some(palette)
}

/// The palette and the file it came from; `None` means the built-in palette.
pub fn load(dirs: &[PathBuf]) -> (Palette, Option<PathBuf>) {
    dirs.iter()
        .map(|dir| dir.join("colors.toml"))
        .find_map(|path| read(&path).map(|palette| (palette, Some(path))))
        .unwrap_or_default()
}

fn read(path: &Path) -> Option<Palette> {
    parse(&std::fs::read_to_string(path).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_fallback_covers_missing_directory_and_missing_keys() {
        let (palette, source) = load(&[PathBuf::from("/nonexistent")]);
        assert_eq!((palette, source), (Palette::default(), None));

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("colors.toml");
        std::fs::write(
            &file,
            "mode = \"light\"\naccent = \"#1E66F5\"\nred = \"tomato\"\n",
        )
        .unwrap();
        let (palette, source) = load(&[dir.path().into()]);
        assert_eq!(source, Some(file));
        assert_eq!(palette.mode, "light");
        assert_eq!(palette.accent, "#1e66f5");
        assert_eq!(palette.red, Palette::default().red);
        assert_eq!(palette.background, Palette::default().background);
    }
}
