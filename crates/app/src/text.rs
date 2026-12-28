//! The words of the interface, in English and in Vietnamese. Both stand side by side where they are
//! used, so no label can miss one of them.

use std::sync::atomic::{AtomicBool, Ordering};

use sdich_core::config::Ui;
use sdich_core::lang;
#[cfg(target_os = "linux")]
use sdich_core::ocr::OcrError;
use sdich_core::provider::Failure;
use sdich_core::translator::{Attempt, Blocked, Exhausted, Reason, Translation};
use sdich_platform::replace::Refusal;

static VIETNAMESE: AtomicBool = AtomicBool::new(false);

/// Returns whether that changed the language.
pub fn use_language(ui: Ui) -> bool {
    let wanted = ui == Ui::Vi;
    VIETNAMESE.swap(wanted, Ordering::Relaxed) != wanted
}

fn is_vietnamese() -> bool {
    VIETNAMESE.load(Ordering::Relaxed)
}

/// The text in the language of the interface.
pub fn tr(english: &'static str, vietnamese: &'static str) -> &'static str {
    if is_vietnamese() { vietnamese } else { english }
}

pub fn language_name(language: &lang::Language) -> &'static str {
    tr(language.english, language.vietnamese)
}

/// The name of a language, or its code when sdich does not list it.
pub fn language(code: &str) -> String {
    lang::LANGUAGES
        .iter()
        .find(|language| language.code == code)
        .map_or_else(|| code.to_uppercase(), |found| language_name(found).into())
}

pub fn failure(failure: &Failure) -> String {
    if !is_vietnamese() {
        return failure.to_string();
    }
    match failure {
        Failure::InvalidKey { status } => format!("key không hợp lệ ({status})"),
        Failure::RateLimited { status, .. } => format!("bị giới hạn ({status})"),
        Failure::Unreachable("timeout") => "không trả lời kịp".into(),
        Failure::Unreachable("host not found") => "không tìm thấy máy chủ".into(),
        Failure::Unreachable(_) => "không kết nối được".into(),
        Failure::Server { status } => format!("lỗi máy chủ ({status})"),
        Failure::Rejected { status } => format!("từ chối yêu cầu ({status})"),
        Failure::BadAnswer => "trả lời không đúng dạng".into(),
        Failure::NoModel => "chưa chọn model".into(),
        Failure::NoLanguage => "không có ngôn ngữ này".into(),
    }
}

fn reason(reason: &Reason) -> String {
    if !is_vietnamese() {
        return reason.to_string();
    }
    match reason {
        Reason::Failed {
            key: Some(key),
            failure: why,
        } => format!("key …{key} {}", failure(why)),
        Reason::Failed {
            key: None,
            failure: why,
        } => failure(why),
        Reason::Resting { seconds } => format!("vừa bị lỗi, thử lại sau {seconds} giây"),
        Reason::Limited { seconds } => format!("bị giới hạn, có key lại sau {seconds} giây"),
        Reason::NoKey => "chưa có key".into(),
        Reason::InvalidKeys => "mọi key đều không hợp lệ".into(),
        Reason::NoUrl => "chưa có địa chỉ".into(),
    }
}

fn attempts<'a>(attempts: impl Iterator<Item = &'a Attempt>) -> String {
    let reasons: Vec<String> = attempts
        .map(|attempt| format!("{}: {}", attempt.provider, reason(&attempt.reason)))
        .collect();
    reasons.join(" · ")
}

pub fn exhausted(error: &Exhausted) -> String {
    if error.attempts.is_empty() {
        return tr("No provider is turned on", "Chưa bật provider nào").into();
    }
    format!(
        "{} {}",
        tr("No provider answered.", "Không provider nào trả lời."),
        attempts(error.attempts.iter())
    )
}

/// Which providers failed before this one answered. One that was never set up is no news.
pub fn skipped(done: &Translation) -> Option<String> {
    let failed: Vec<&Attempt> = done
        .skipped
        .iter()
        .filter(|attempt| attempt.provider != done.provider_name)
        .filter(|attempt| !matches!(attempt.reason, Reason::NoKey | Reason::NoUrl))
        .collect();
    if failed.is_empty() {
        return None;
    }
    let answered = tr("answered instead", "dịch thay");
    Some(format!(
        "{}. {} {answered}.",
        attempts(failed.into_iter()),
        done.provider_name
    ))
}

pub fn blocked(blocked: &Blocked) -> String {
    match blocked {
        Blocked::NotEdited(error) if error.attempts.is_empty() => tr(
            "Not pasted: smart editing needs an AI provider that is on. This is a plain translation.",
            "Chưa dán: chỉnh sửa thông minh cần một provider AI đang bật. Đây là bản dịch thường.",
        )
        .into(),
        Blocked::NotEdited(_) => tr(
            "Not pasted: no AI provider answered. This is a plain translation.",
            "Chưa dán: không AI nào trả lời. Đây là bản dịch thường.",
        )
        .into(),
        Blocked::AlreadyIn(code) if is_vietnamese() => {
            format!("Chưa dán: chữ này đã là {}.", language(code))
        }
        Blocked::AlreadyIn(code) => {
            format!("Not pasted: the text is already in {}.", language(code))
        }
        Blocked::Unchanged => tr(
            "Not pasted: the translation is the same as the text.",
            "Chưa dán: bản dịch giống hệt chữ gốc.",
        )
        .into(),
    }
}

pub fn refusal(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Terminal => tr(
            "Not pasted: this is a terminal.",
            "Chưa dán: đây là terminal.",
        ),
        Refusal::NoWindow => tr(
            "Not pasted: no window has the focus.",
            "Chưa dán: không có cửa sổ nào đang được chọn.",
        ),
        Refusal::WindowChanged => tr(
            "Not pasted: you moved to another window.",
            "Chưa dán: bạn đã chuyển sang cửa sổ khác.",
        ),
        Refusal::SelectionChanged => tr(
            "Not pasted: the selection changed.",
            "Chưa dán: đoạn đang chọn đã đổi.",
        ),
        Refusal::KeysHeld => tr(
            "Not pasted: a key was still held down.",
            "Chưa dán: vẫn còn phím đang được giữ.",
        ),
    }
}

#[cfg(target_os = "linux")]
pub fn ocr(error: &OcrError) -> String {
    if !is_vietnamese() {
        return error.to_string();
    }
    match error {
        OcrError::NotInstalled => "Chưa cài tesseract".into(),
        OcrError::MissingPack { lang, package } => {
            format!("Chưa có dữ liệu OCR cho \"{lang}\". Cài gói {package} rồi thử lại.")
        }
        OcrError::NoText => "Không thấy chữ nào trong vùng này".into(),
        OcrError::Failed(reason) => format!("tesseract bị lỗi: {reason}"),
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI has a `test` macro of its own.
    use super::{Failure, Reason, Ui, reason, use_language};

    /// Every text a person reads goes through `tr`.
    #[test]
    fn labels_are_never_only_english() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for file in walk(&source) {
            let code = std::fs::read_to_string(&file).unwrap();
            let code = code.split("#[cfg(test)]").next().unwrap_or_default();
            for call in [".label(", ".child(", ".tooltip(", ".placeholder("] {
                for (at, _) in code.match_indices(call) {
                    let argument = code[at + call.len()..].trim_start();
                    let Some(literal) = argument.strip_prefix('"') else {
                        continue;
                    };
                    let literal = literal.split('"').next().unwrap_or_default();
                    let is_name = matches!(literal, "sdich" | "Model")
                        || literal.starts_with("http")
                        || !literal.contains(char::is_alphabetic);
                    assert!(is_name, "{}: {literal}", file.display());
                }
            }
        }
    }

    fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            if entry.path().is_dir() {
                files.extend(walk(&entry.path()));
            } else {
                files.push(entry.path());
            }
        }
        files
    }

    #[test]
    fn labels_follow_the_language_of_the_interface() {
        let failed = Reason::Failed {
            key: Some("abcd".into()),
            failure: Failure::Server { status: 503 },
        };
        assert_eq!(reason(&failed), "key …abcd server error (503)");
        assert!(use_language(Ui::Vi) && !use_language(Ui::Vi));
        assert_eq!(reason(&failed), "key …abcd lỗi máy chủ (503)");
        assert_eq!(super::language("ja"), "Tiếng Nhật");
        use_language(Ui::En);
    }
}
