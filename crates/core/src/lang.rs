//! Languages and the automatic direction.

pub struct Language {
    pub code: &'static str,
    pub english: &'static str,
    pub vietnamese: &'static str,
}

const fn language(code: &'static str, english: &'static str, vietnamese: &'static str) -> Language {
    Language {
        code,
        english,
        vietnamese,
    }
}

/// Every language offered in the interface, the common ones first.
pub static LANGUAGES: &[Language] = &[
    language("vi", "Vietnamese", "Tiếng Việt"),
    language("en", "English", "Tiếng Anh"),
    language("zh", "Chinese (Simplified)", "Tiếng Trung (giản thể)"),
    language("zh-TW", "Chinese (Traditional)", "Tiếng Trung (phồn thể)"),
    language("ja", "Japanese", "Tiếng Nhật"),
    language("ko", "Korean", "Tiếng Hàn"),
    language("fr", "French", "Tiếng Pháp"),
    language("de", "German", "Tiếng Đức"),
    language("es", "Spanish", "Tiếng Tây Ban Nha"),
    language("pt", "Portuguese", "Tiếng Bồ Đào Nha"),
    language("it", "Italian", "Tiếng Ý"),
    language("ru", "Russian", "Tiếng Nga"),
    language("th", "Thai", "Tiếng Thái"),
    language("id", "Indonesian", "Tiếng Indonesia"),
    language("lo", "Lao", "Tiếng Lào"),
    language("km", "Khmer", "Tiếng Khmer"),
    language("my", "Burmese", "Tiếng Miến Điện"),
    language("ms", "Malay", "Tiếng Mã Lai"),
    language("tl", "Filipino", "Tiếng Philippines"),
    language("ar", "Arabic", "Tiếng Ả Rập"),
    language("hi", "Hindi", "Tiếng Hindi"),
    language("bn", "Bengali", "Tiếng Bengal"),
    language("ur", "Urdu", "Tiếng Urdu"),
    language("fa", "Persian", "Tiếng Ba Tư"),
    language("he", "Hebrew", "Tiếng Do Thái"),
    language("tr", "Turkish", "Tiếng Thổ Nhĩ Kỳ"),
    language("nl", "Dutch", "Tiếng Hà Lan"),
    language("pl", "Polish", "Tiếng Ba Lan"),
    language("uk", "Ukrainian", "Tiếng Ukraina"),
    language("cs", "Czech", "Tiếng Séc"),
    language("sk", "Slovak", "Tiếng Slovak"),
    language("hu", "Hungarian", "Tiếng Hungary"),
    language("ro", "Romanian", "Tiếng Romania"),
    language("bg", "Bulgarian", "Tiếng Bulgaria"),
    language("el", "Greek", "Tiếng Hy Lạp"),
    language("sv", "Swedish", "Tiếng Thụy Điển"),
    language("no", "Norwegian", "Tiếng Na Uy"),
    language("da", "Danish", "Tiếng Đan Mạch"),
    language("fi", "Finnish", "Tiếng Phần Lan"),
    language("is", "Icelandic", "Tiếng Iceland"),
    language("ga", "Irish", "Tiếng Ireland"),
    language("et", "Estonian", "Tiếng Estonia"),
    language("lv", "Latvian", "Tiếng Latvia"),
    language("lt", "Lithuanian", "Tiếng Litva"),
    language("ka", "Georgian", "Tiếng Gruzia"),
    language("hy", "Armenian", "Tiếng Armenia"),
    language("az", "Azerbaijani", "Tiếng Azerbaijan"),
    language("uz", "Uzbek", "Tiếng Uzbek"),
    language("mn", "Mongolian", "Tiếng Mông Cổ"),
    language("sw", "Swahili", "Tiếng Swahili"),
    language("ha", "Hausa", "Tiếng Hausa"),
    language("yo", "Yoruba", "Tiếng Yoruba"),
    language("ig", "Igbo", "Tiếng Igbo"),
    language("ta", "Tamil", "Tiếng Tamil"),
    language("te", "Telugu", "Tiếng Telugu"),
    language("mr", "Marathi", "Tiếng Marathi"),
    language("gu", "Gujarati", "Tiếng Gujarat"),
    language("kn", "Kannada", "Tiếng Kannada"),
    language("ml", "Malayalam", "Tiếng Malayalam"),
    language("pa", "Punjabi", "Tiếng Punjab"),
    language("or", "Odia", "Tiếng Odia"),
];

/// The code of Google Translate.
pub fn google_code(code: &str) -> &str {
    if code == "zh" { "zh-CN" } else { code }
}

/// The code of DeepL, or `None` when it does not offer the language.
pub fn deepl_code(code: &str) -> Option<String> {
    Some(match code {
        "en" => "EN-US".into(),
        "pt" => "PT-BR".into(),
        "zh" => "ZH-HANS".into(),
        "zh-TW" => "ZH-HANT".into(),
        "no" => "NB".into(),
        "lo" | "km" | "yo" | "kn" | "or" => return None,
        other => other.to_uppercase(),
    })
}

/// The English name, which every AI model understands.
pub fn name(code: &str) -> &str {
    LANGUAGES
        .iter()
        .find(|language| language.code == code)
        .map_or(code, |language| language.english)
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

/// Whether a text the detector is unsure about is Vietnamese with a few English words, as in
/// "mai tui gửi file nha". One Vietnamese name in an English sentence is not enough: a name starts
/// with a capital letter.
fn mixes_vietnamese(text: &str) -> bool {
    let words = || {
        text.split(|c: char| !c.is_alphabetic())
            .filter(|word| word.starts_with(char::is_lowercase))
    };
    // French has some of the accents too, so one such word says too little.
    let accented = words()
        .filter(|word| word.chars().any(is_shared_accent) && is_vietnamese_syllable(word))
        .count();
    accented > 1 || words().any(|word| word.chars().any(is_vietnamese_letter))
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

/// Common characters that exist only in traditional Chinese.
fn is_traditional(letter: char) -> bool {
    "們這個來時說國會對學發經過還後開關無與從東車門見長問間電話語讀書寫讓點為麼樣動"
        .contains(letter)
}

fn rare(lang: whatlang::Lang) -> Option<&'static str> {
    Some(match lang {
        whatlang::Lang::Ara => "ar",
        whatlang::Lang::Hin => "hi",
        whatlang::Lang::Ben => "bn",
        whatlang::Lang::Urd => "ur",
        whatlang::Lang::Pes => "fa",
        whatlang::Lang::Heb => "he",
        whatlang::Lang::Tur => "tr",
        whatlang::Lang::Nld => "nl",
        whatlang::Lang::Pol => "pl",
        whatlang::Lang::Ukr => "uk",
        whatlang::Lang::Ces => "cs",
        whatlang::Lang::Slk => "sk",
        whatlang::Lang::Hun => "hu",
        whatlang::Lang::Ron => "ro",
        whatlang::Lang::Bul => "bg",
        whatlang::Lang::Ell => "el",
        whatlang::Lang::Swe => "sv",
        whatlang::Lang::Nob => "no",
        whatlang::Lang::Dan => "da",
        whatlang::Lang::Fin => "fi",
        whatlang::Lang::Est => "et",
        whatlang::Lang::Lav => "lv",
        whatlang::Lang::Lit => "lt",
        whatlang::Lang::Kat => "ka",
        whatlang::Lang::Hye => "hy",
        whatlang::Lang::Aze => "az",
        whatlang::Lang::Uzb => "uz",
        whatlang::Lang::Tgl => "tl",
        whatlang::Lang::Mya => "my",
        whatlang::Lang::Khm => "km",
        whatlang::Lang::Tam => "ta",
        whatlang::Lang::Tel => "te",
        whatlang::Lang::Mar => "mr",
        whatlang::Lang::Guj => "gu",
        whatlang::Lang::Kan => "kn",
        whatlang::Lang::Mal => "ml",
        whatlang::Lang::Pan => "pa",
        whatlang::Lang::Ori => "or",
        _ => return None,
    })
}

/// Best guess of the language of `text`, as one of the codes in [`LANGUAGES`].
pub fn detect(text: &str) -> Option<&'static str> {
    if looks_vietnamese(text) {
        return Some("vi");
    }
    let info = whatlang::detect(text)?;
    let code = match info.lang() {
        // The rules above know Vietnamese better than an unsure detector.
        whatlang::Lang::Vie if info.is_reliable() || mixes_vietnamese(text) => "vi",
        whatlang::Lang::Eng => "en",
        whatlang::Lang::Cmn if text.contains(is_traditional) => "zh-TW",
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
        // Many languages share these two scripts, so a short text says too little.
        other
            if info.is_reliable()
                || !matches!(
                    info.script(),
                    whatlang::Script::Latin | whatlang::Script::Cyrillic
                ) =>
        {
            rare(other)?
        }
        _ => return None,
    };
    // Short Latin text gives the detector too little to work with. Plain ASCII is then taken as
    // English, the most common case, instead of a random European language.
    if !info.is_reliable() && text.is_ascii() {
        return Some("en");
    }
    Some(code)
}

/// Whether `text` is in the language `code` beyond a guess. `detect` takes short plain text for
/// English, which is also what "Merci beaucoup" and Vietnamese without accents look like.
pub fn is_surely(text: &str, code: &str) -> bool {
    let is_clear = |info: whatlang::Info| {
        let script = info.script();
        info.is_reliable()
            || !matches!(script, whatlang::Script::Latin | whatlang::Script::Cyrillic)
    };
    detect(text) == Some(code)
        && (looks_vietnamese(text) || whatlang::detect(text).is_some_and(is_clear))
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
    fn vietnamese_mixed_with_english_words_is_vietnamese() {
        for text in [
            "mai tui gửi file nha",
            "update giúp tui cái config nhé",
            "tui push code rồi nha",
            "họp lúc 3h nha team",
        ] {
            assert_eq!(detect(text), Some("vi"), "{text}");
        }
        for text in [
            "Ask Hương to send the file",
            "Send it to Tuấn",
            "I met Nguyễn in the main hall",
            "The phở here is good",
        ] {
            assert_ne!(detect(text), Some("vi"), "{text}");
        }
    }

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
    fn languages_have_unique_codes_and_a_code_for_each_service() {
        assert_eq!(LANGUAGES.len(), 61);
        let codes: std::collections::HashSet<_> = LANGUAGES.iter().map(|l| l.code).collect();
        assert_eq!(codes.len(), 61);
        assert!(LANGUAGES.iter().all(|l| !google_code(l.code).is_empty()));
        assert_eq!(google_code("zh"), "zh-CN");
        assert_eq!(deepl_code("no").as_deref(), Some("NB"));
        assert_eq!(deepl_code("km"), None);
    }

    #[test]
    fn languages_are_told_apart() {
        for (text, code) in [
            ("這個週末我們去看電影吧", "zh-TW"),
            ("你好，世界，今天天气很好", "zh"),
            ("Сьогодні чудова погода, ходімо гуляти до парку разом", "uk"),
            ("สวัสดีครับ วันนี้อากาศดีมาก", "th"),
            ("مرحبا، كيف حالك اليوم؟ الطقس جميل جدا", "ar"),
        ] {
            assert_eq!(detect(text), Some(code), "{text}");
        }
    }

    #[test]
    fn direction_works_with_english_as_target() {
        assert_eq!(direction("Good morning everyone", "en", "vi"), "vi");
        assert_eq!(direction("chào buổi sáng", "en", "vi"), "en");
    }
}
