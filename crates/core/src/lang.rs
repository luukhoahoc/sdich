//! Languages and the automatic direction.

/// Code and English name of every language offered in the interface.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("vi", "Vietnamese"),
    ("en", "English"),
    ("zh", "Chinese (Simplified)"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("fr", "French"),
    ("de", "German"),
    ("es", "Spanish"),
    ("pt", "Portuguese"),
    ("it", "Italian"),
    ("ru", "Russian"),
    ("th", "Thai"),
    ("id", "Indonesian"),
];

pub fn name(code: &str) -> &str {
    LANGUAGES
        .iter()
        .find(|(known, _)| *known == code)
        .map_or(code, |(_, name)| name)
}

/// Whether a selection is worth offering a translation for. Numbers and symbols are not.
pub fn is_translatable(text: &str) -> bool {
    let text = text.trim();
    text.chars().nth(1).is_some() && text.chars().any(char::is_alphabetic)
}

/// Letters that only Vietnamese uses among the supported languages, tone marks included.
fn is_vietnamese_letter(letter: char) -> bool {
    matches!(
        letter.to_lowercase().next().unwrap_or(letter),
        'ă' | 'đ' | 'ơ' | 'ư' | 'ĩ' | 'ũ' | '\u{1ea0}'..='\u{1ef9}'
    )
}

/// Letters Vietnamese shares with French, Portuguese and others.
fn is_shared_accent(letter: char) -> bool {
    matches!(
        letter.to_lowercase().next().unwrap_or(letter),
        'à' | 'á'
            | 'â'
            | 'ã'
            | 'è'
            | 'é'
            | 'ê'
            | 'ì'
            | 'í'
            | 'ò'
            | 'ó'
            | 'ô'
            | 'õ'
            | 'ù'
            | 'ú'
            | 'ý'
    )
}

fn looks_vietnamese(text: &str) -> bool {
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphabetic())
        .filter(|word| !word.is_empty())
        .collect();
    let certain = words
        .iter()
        .filter(|word| word.chars().any(is_vietnamese_letter))
        .count();
    let marked = words
        .iter()
        .filter(|word| {
            word.chars()
                .any(|c| is_vietnamese_letter(c) || is_shared_accent(c))
        })
        .count();
    // A Vietnamese name inside an English sentence must not flip the direction.
    let mostly_marked = certain > 0 && marked * 10 >= words.len() * 3;
    // "xin chào" has only letters French uses too, but every word is one Vietnamese syllable.
    mostly_marked || (marked > 0 && words.iter().all(|word| is_vietnamese_syllable(word)))
}

/// Whether a word has the shape of one Vietnamese syllable: first consonant, vowels, last consonant.
fn is_vietnamese_syllable(word: &str) -> bool {
    const FIRST: &[&str] = &[
        "ngh", "ch", "gh", "gi", "kh", "ng", "nh", "ph", "qu", "th", "tr", "b", "c", "d", "đ", "g",
        "h", "k", "l", "m", "n", "p", "r", "s", "t", "v", "x",
    ];
    const LAST: &[&str] = &["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];
    let is_vowel = |c: char| {
        matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
            || (c != 'đ' && (is_vietnamese_letter(c) || is_shared_accent(c)))
    };
    let word = word.to_lowercase();
    let fits = |rest: &str| {
        let last = rest.trim_start_matches(is_vowel);
        let vowels = rest[..rest.len() - last.len()].chars().count();
        (1..=3).contains(&vowels) && LAST.contains(&last)
    };
    fits(&word)
        || FIRST
            .iter()
            .filter_map(|first| word.strip_prefix(first))
            .any(fits)
}

/// Best guess of the language of `text`, as one of the codes in [`LANGUAGES`].
pub fn detect(text: &str) -> Option<&'static str> {
    if looks_vietnamese(text) {
        return Some("vi");
    }
    let info = whatlang::detect(text)?;
    let code = match info.lang() {
        // The rules above know Vietnamese better than an unsure detector.
        whatlang::Lang::Vie if info.is_reliable() => "vi",
        whatlang::Lang::Eng => "en",
        whatlang::Lang::Cmn => "zh",
        whatlang::Lang::Jpn => "ja",
        whatlang::Lang::Kor => "ko",
        whatlang::Lang::Fra => "fr",
        whatlang::Lang::Deu => "de",
        whatlang::Lang::Spa => "es",
        whatlang::Lang::Por => "pt",
        whatlang::Lang::Ita => "it",
        whatlang::Lang::Rus => "ru",
        whatlang::Lang::Tha => "th",
        whatlang::Lang::Ind => "id",
        _ => return None,
    };
    // Short Latin text gives the detector too little to work with. Plain ASCII is then taken as
    // English, the most common case, instead of a random European language.
    if !info.is_reliable() && text.is_ascii() {
        return Some("en");
    }
    Some(code)
}

/// Text already in the target language goes to the second one, everything else to the target.
pub fn direction<'a>(text: &str, target: &'a str, second: &'a str) -> &'a str {
    if detect(text) == Some(target) {
        second
    } else {
        target
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_symbols_and_single_letters_are_not_translatable() {
        for text in ["", " a ", "42", "1,250.00", "--> !!", " \n "] {
            assert!(!is_translatable(text), "{text:?}");
        }
        for text in ["ok", "漢字", "3 files", "ừ!"] {
            assert!(is_translatable(text), "{text:?}");
        }
    }

    #[test]
    fn direction_flips_only_for_the_target_language() {
        let vi = [
            "Mình sẽ gửi bản cập nhật trước 5 giờ chiều nay.",
            "xin chào mọi người",
            "xin chào",
            "cảm ơn",
            "gì thế",
            "được",
            "Deploy lên server rồi nhé, check giúp mình",
            "TIẾNG VIỆT",
        ];
        for text in vi {
            assert_eq!(direction(text, "vi", "en"), "en", "{text}");
        }
        let other = [
            "An idle window draws nothing.",
            "ok",
            "déjà vu",
            "très bien",
            "café",
            "você está bem",
            "Nguyễn Văn An sent the quarterly report to the whole engineering team",
            "Je suis très heureux de vous écrire à propos de cette idée",
            "今日はとても良い天気ですね",
            "你好，世界，今天天气很好",
        ];
        for text in other {
            assert_eq!(direction(text, "vi", "en"), "vi", "{text}");
        }
    }

    #[test]
    fn direction_works_with_english_as_target() {
        assert_eq!(direction("Good morning everyone", "en", "vi"), "vi");
        assert_eq!(direction("chào buổi sáng", "en", "vi"), "en");
    }
}
