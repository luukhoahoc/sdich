//! Text from an image, through the `tesseract` program.

use std::path::Path;
use std::process::Command;

#[derive(Debug, PartialEq, Eq)]
pub enum OcrError {
    NotInstalled,
    MissingPack { lang: String, package: String },
    NoText,
    Failed(String),
}

impl std::fmt::Display for OcrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInstalled => write!(f, "tesseract is not installed"),
            Self::MissingPack { lang, package } => write!(
                f,
                "OCR data for \"{lang}\" is not installed. Install the package {package}, then try again."
            ),
            Self::NoText => write!(f, "No text was found in the region"),
            Self::Failed(reason) => write!(f, "tesseract failed: {reason}"),
        }
    }
}

impl std::error::Error for OcrError {}

fn package_for(lang: &str) -> String {
    if Path::new("/usr/bin/apt").exists() {
        format!("tesseract-ocr-{}", lang.replace('_', "-"))
    } else {
        format!("tesseract-data-{lang}")
    }
}

/// The packs in the output of `tesseract --list-langs`.
fn packs(listing: &str) -> Vec<String> {
    listing
        .lines()
        .skip(1)
        .map(|line| line.trim().to_string())
        .collect()
}

/// Installed languages. `osd` only finds the direction of a page, so it is left out.
pub fn installed() -> Vec<String> {
    let listing = Command::new("tesseract").arg("--list-langs").output();
    let mut packs = listing
        .map(|output| packs(&String::from_utf8_lossy(&output.stdout)))
        .unwrap_or_default();
    packs.retain(|pack| pack != "osd");
    packs
}

/// Checks every pack in `wanted` (`eng+vie`) against the output of `tesseract --list-langs`.
fn check_packs(wanted: &str, listing: &str) -> Result<(), OcrError> {
    let installed = packs(listing);
    match wanted
        .split('+')
        .find(|lang| !installed.iter().any(|pack| pack == lang))
    {
        Some(lang) => Err(OcrError::MissingPack {
            lang: lang.into(),
            package: package_for(lang),
        }),
        None => Ok(()),
    }
}

/// Joins the lines of a paragraph, because a line break in an image is only layout.
fn reflow(raw: &str) -> String {
    let raw = raw.replace(['\r', '\u{c}'], "");
    let mut text = String::new();
    for paragraph in raw.split("\n\n") {
        let words: Vec<&str> = paragraph.split_whitespace().collect();
        if words.is_empty() {
            continue;
        }
        if !text.is_empty() {
            // Tesseract sometimes sees a gap in the middle of a sentence.
            let goes_on = words[0].starts_with(char::is_lowercase)
                && !text.ends_with(['.', '!', '?', ':', '…']);
            text.push_str(if goes_on { " " } else { "\n\n" });
        }
        text.push_str(&words.join(" "));
    }
    text
}

pub fn recognize(image: &Path, lang: &str) -> Result<String, OcrError> {
    let listing = Command::new("tesseract")
        .arg("--list-langs")
        .output()
        .map_err(|_| OcrError::NotInstalled)?;
    check_packs(lang, &String::from_utf8_lossy(&listing.stdout))?;
    let output = Command::new("tesseract")
        .arg(image)
        .args(["-", "-l", lang])
        .output()
        .map_err(|_| OcrError::NotInstalled)?;
    if !output.status.success() {
        return Err(OcrError::Failed(format!("exit {}", output.status)));
    }
    let text = reflow(&String::from_utf8_lossy(&output.stdout));
    if text.is_empty() {
        return Err(OcrError::NoText);
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocr_missing_pack_names_the_pack_and_the_package() {
        let listing = "List of available languages in \"/usr/share/tessdata/\" (2):\neng\nosd\n";
        assert_eq!(check_packs("eng", listing), Ok(()));
        let error = check_packs("eng+vie", listing).unwrap_err().to_string();
        assert!(error.contains("\"vie\""), "{error}");
        assert!(error.contains(&package_for("vie")), "{error}");
    }

    #[test]
    fn ocr_reflow_keeps_paragraphs_and_joins_sentences() {
        assert_eq!(reflow("one\ntwo\n\n three \n\u{c}"), "one two three");
        assert_eq!(reflow("One\ntwo.\n\n three \n\u{c}"), "One two.\n\nthree");
        assert_eq!(reflow("Title\n\nBody text"), "Title\n\nBody text");
    }
}
