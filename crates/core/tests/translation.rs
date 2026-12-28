mod mock;

use std::path::Path;

use mock::{Reply, chat, reply, serve};
use sdich_core::config::{Config, ProviderConfig};
use sdich_core::keystore::SessionStore;
use sdich_core::log::Log;
use sdich_core::pool::KeyState;
use sdich_core::provider::Failure;
use sdich_core::translator::{Blocked, Reason, Translator};

fn open(dir: &Path, chain: &[&str], urls: &[(&str, &str)], model: Option<&str>) -> Translator {
    let mut config = Config {
        chain: chain.iter().map(|id| id.to_string()).collect(),
        ..Config::default()
    };
    for (id, url) in urls {
        config.providers.insert(
            id.to_string(),
            ProviderConfig {
                base_url: Some(url.to_string()),
                model: model.map(String::from),
                keys: vec![],
            },
        );
    }
    config.save(dir).unwrap();
    Translator::open(
        dir.into(),
        Log::new(dir.join("log")),
        Box::new(SessionStore::default()),
    )
    .unwrap()
}

#[test]
fn keyless_translates_on_a_first_run() {
    let mock = serve(|_| {
        reply(
            200,
            r#"[[["Xin ","Hello ",null],["chào","there",null]],null,"en"]"#,
        )
    });
    let dir = tempfile::tempdir().unwrap();
    let translator = open(dir.path(), &["google"], &[("google", &mock.url)], None);
    assert_eq!(translator.config().chain, Config::default().chain);
    let done = translator.translate("Hello there", None).unwrap();
    assert_eq!(done.text, "Xin chào");
    assert_eq!(done.target, "vi");
    assert_eq!(done.key, None);
    let seen = mock.seen.lock().unwrap();
    assert!(seen[0].path.contains("tl=vi"));
    assert!(seen[0].body.starts_with("q=Hello"));
}

#[test]
fn a_picked_provider_is_the_only_one_asked_and_leaves_the_default_alone() {
    let google = serve(|_| reply(200, r#"[[["Xin chào","Hello",null]],null,"en"]"#));
    let other = serve(|request| {
        if request.body.contains("Nobody") {
            reply(503, "{}")
        } else {
            chat("Chào bạn")
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let urls = [
        ("google", google.url.as_str()),
        ("custom", other.url.as_str()),
    ];
    let translator = open(dir.path(), &["google", "custom"], &urls, Some("mock"));
    let ids: Vec<&str> = translator.choices().iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, ["google", "custom"]);

    assert_eq!(
        translator.translate("Hello", None).unwrap().text,
        "Xin chào"
    );
    let picked = translator
        .translate_by(Some("custom"), "Hello", None)
        .unwrap();
    assert_eq!(
        (picked.text.as_str(), picked.provider.as_str()),
        ("Chào bạn", "custom")
    );
    assert_eq!(
        translator.translate("Hello", None).unwrap().text,
        "Xin chào"
    );
    assert_eq!(google.seen.lock().unwrap().len(), 1);

    let failed = translator
        .translate_by(Some("custom"), "Nobody answers", None)
        .unwrap_err();
    assert_eq!(failed.attempts.len(), 1);
    assert_eq!(google.seen.lock().unwrap().len(), 1);
}

#[test]
fn pool_moves_to_the_next_key_and_rests_the_limited_one() {
    let mock = serve(|request| {
        if request.authorization.ends_with("first-key-aaaa") {
            Reply {
                status: 429,
                headers: "retry-after: 42\r\n",
                body: "{}".into(),
            }
        } else {
            chat("Xin chào")
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let translator = open(dir.path(), &[], &[("groq", &mock.url)], Some("mock"));
    translator.add_key("groq", "first-key-aaaa").unwrap();
    translator.add_key("groq", "second-key-bbbb").unwrap();
    assert!(translator.add_key("groq", "second-key-bbbb").is_err());

    let done = translator.translate("Hello", None).unwrap();
    assert_eq!(done.text, "Xin chào");
    assert_eq!(done.key.as_deref(), Some("bbbb"));
    assert_eq!(done.skipped.len(), 1);
    assert_eq!(mock.seen.lock().unwrap().len(), 2);

    // The resting key is not asked again.
    translator.translate("Something else", None).unwrap();
    assert_eq!(mock.seen.lock().unwrap().len(), 3);
    let providers = translator.providers();
    let groq = providers.iter().find(|view| view.id == "groq").unwrap();
    assert!(matches!(
        groq.keys[0].state,
        KeyState::Resting { seconds: 40..=42 }
    ));
    assert_eq!(groq.keys[1].state, KeyState::Ready);
}

#[test]
fn chain_goes_to_the_next_provider_and_lists_every_reason() {
    let limited = serve(|_| reply(429, "{}"));
    let good = serve(|_| chat("Xin chào"));
    let refused = serve(|_| reply(401, "{}"));
    let add_keys = |translator: &Translator| {
        translator.add_key("groq", "groq-key-number-1").unwrap();
        translator.add_key("mistral", "mistral-key-num-1").unwrap();
    };

    let dir = tempfile::tempdir().unwrap();
    let urls = [("groq", limited.url.as_str()), ("mistral", &good.url)];
    let translator = open(dir.path(), &[], &urls, Some("mock"));
    add_keys(&translator);
    let done = translator.translate("Hello", None).unwrap();
    assert_eq!(done.provider, "mistral");

    let dir = tempfile::tempdir().unwrap();
    let urls = [("groq", limited.url.as_str()), ("mistral", &refused.url)];
    let translator = open(dir.path(), &["cerebras"], &urls, Some("mock"));
    add_keys(&translator);
    let error = translator.translate("Hello", None).unwrap_err();
    let reasons: Vec<_> = error
        .attempts
        .iter()
        .map(|attempt| (attempt.provider.as_str(), attempt.reason.to_string()))
        .collect();
    assert_eq!(
        reasons,
        [
            ("Cerebras", "no key".into()),
            ("Groq", "key …er-1 rate limited (429)".into()),
            ("Mistral", "key …um-1 invalid key (401)".into()),
        ]
    );
}

#[test]
fn key_test_tells_the_outcomes_apart() {
    let dir = tempfile::tempdir().unwrap();
    let limited = Failure::RateLimited {
        status: 429,
        retry_after: None,
    };
    for (status, body, expected) in [
        (200, r#"{"data":[]}"#, Ok(())),
        // GitHub Models answers this to everything since it was retired.
        (200, "OK", Err(Failure::BadAnswer)),
        (401, "{}", Err(Failure::InvalidKey { status: 401 })),
        (
            400,
            r#"{"error":{"message":"Please pass a valid API key"}}"#,
            Err(Failure::InvalidKey { status: 400 }),
        ),
        (429, "{}", Err(limited)),
    ] {
        let mock = serve(move |_| reply(status, body));
        let translator = open(dir.path(), &[], &[("groq", &mock.url)], None);
        assert_eq!(translator.check_secret("groq", Some("some-key")), expected);
        assert_eq!(mock.seen.lock().unwrap().len(), 1, "one request per test");
    }
    let closed = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", listener.local_addr().unwrap())
    };
    let translator = open(dir.path(), &[], &[("groq", &closed)], None);
    assert!(matches!(
        translator.check_secret("groq", Some("some-key")),
        Err(Failure::Unreachable(_))
    ));
}

#[test]
fn a_model_is_picked_and_no_text_or_key_reaches_a_file() {
    let mock = serve(|request| {
        if request.path == "/models" {
            reply(
                200,
                r#"{"data":[{"id":"whisper-9"},{"id":"zeta"},{"id":"qwen-5"}]}"#,
            )
        } else {
            assert!(request.body.contains(r#""model": "qwen-5""#));
            chat("TRANSLATED-SENTINEL")
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let translator = open(dir.path(), &[], &[("groq", &mock.url)], None);
    translator.add_key("groq", "secret-key-cccc").unwrap();
    let offered = translator.models("groq").unwrap();
    assert_eq!(offered.automatic.as_deref(), Some("qwen-5"));
    assert_eq!(offered.names, ["qwen-5", "zeta"]);
    translator.translate("SOURCE-SENTINEL", None).unwrap();

    let log = std::fs::read_to_string(dir.path().join("log/sdich.log")).unwrap();
    let config = std::fs::read_to_string(dir.path().join("config.toml")).unwrap();
    assert!(log.contains(r#""outcome":"ok""#), "{log}");
    for hidden in ["SENTINEL", "secret-key"] {
        assert!(!log.contains(hidden) && !config.contains(hidden));
    }
}

#[test]
fn deepl_uses_its_own_header_and_language_codes() {
    let mock = serve(|_| reply(200, r#"{"translations":[{"text":"Hello"}]}"#));
    let dir = tempfile::tempdir().unwrap();
    let translator = open(dir.path(), &[], &[("deepl", &mock.url)], None);
    translator.add_key("deepl", "deepl-key-0000:fx").unwrap();
    let done = translator.translate("xin chào", None).unwrap();
    assert_eq!(done.text, "Hello");
    let seen = mock.seen.lock().unwrap();
    assert_eq!(seen[0].authorization, "DeepL-Auth-Key deepl-key-0000:fx");
    assert!(seen[0].body.contains("EN-US"));
}

#[test]
fn a_change_keeps_what_another_program_wrote_to_the_config() {
    let dir = tempfile::tempdir().unwrap();
    let translator = open(dir.path(), &["google"], &[], None);
    let mut edited = translator.config();
    edited.ocr_lang = "eng+vie".into();
    edited.add_key("groq", "x9Qa");
    edited.save(dir.path()).unwrap();

    translator.update(|config| config.icon = false).unwrap();
    let config = Config::load(dir.path()).unwrap();
    assert!(!config.icon);
    assert_eq!(config.ocr_lang, "eng+vie");
    assert_eq!(config.providers["groq"].keys.len(), 1);

    std::fs::write(dir.path().join("config.toml"), "not toml [").unwrap();
    assert!(translator.update(|config| config.icon = true).is_err());
    let text = std::fs::read_to_string(dir.path().join("config.toml")).unwrap();
    assert_eq!(text, "not toml [");
}

fn closed_port() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}", listener.local_addr().unwrap())
}

#[test]
fn a_silent_provider_rests_until_a_retry() {
    let good = serve(|_| chat("Xin chào"));
    for failing in [None, Some(500)] {
        let bad = serve(move |_| reply(failing.unwrap_or(200), "{}"));
        let url = if failing.is_some() {
            bad.url.clone()
        } else {
            closed_port()
        };
        let dir = tempfile::tempdir().unwrap();
        let urls = [("ollama", url.as_str()), ("custom", &good.url)];
        let translator = open(dir.path(), &["ollama", "custom"], &urls, Some("mock"));
        let first = translator.translate("One", None).unwrap();
        assert!(matches!(first.skipped[0].reason, Reason::Failed { .. }));

        // Also after a change of the settings.
        translator.update(|config| config.motion = false).unwrap();
        let second = translator.translate("Two", None).unwrap();
        assert_eq!(second.provider, "custom");
        assert_eq!(second.skipped[0].provider, "Ollama");
        assert!(matches!(
            second.skipped[0].reason,
            Reason::Resting { seconds: 55..=60 }
        ));
        let asked = usize::from(failing.is_some());
        assert_eq!(bad.seen.lock().unwrap().len(), asked);

        translator.wake();
        let third = translator.translate("Three", None).unwrap();
        assert!(matches!(third.skipped[0].reason, Reason::Failed { .. }));
        assert_eq!(bad.seen.lock().unwrap().len(), asked * 2);
    }
}

#[test]
fn resting_providers_are_asked_when_nobody_else_is_left() {
    let healthy = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let switch = healthy.clone();
    let mock = serve(move |_| {
        if switch.load(std::sync::atomic::Ordering::SeqCst) {
            chat("Xin chào")
        } else {
            reply(503, "{}")
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let urls = [("custom", mock.url.as_str())];
    let translator = open(dir.path(), &["custom"], &urls, Some("mock"));
    let error = translator.translate("One", None).unwrap_err();
    assert_eq!(error.attempts.len(), 1);
    healthy.store(true, std::sync::atomic::Ordering::SeqCst);
    let done = translator.translate("Two", None).unwrap();
    assert!(
        done.skipped.is_empty(),
        "it answered, so nothing was skipped"
    );
}

#[test]
fn smart_editing_asks_only_ai_and_never_pastes_a_plain_translation() {
    let google = serve(|_| reply(200, r#"[[["Bản dịch thường","x"]]]"#));
    let ai = serve(|_| chat("Edited text"));
    let dir = tempfile::tempdir().unwrap();
    let urls = [("google", google.url.as_str()), ("custom", &ai.url)];
    let translator = open(dir.path(), &["google", "custom"], &urls, Some("mock"));

    let plain = translator.replacement("Good morning everyone").unwrap();
    assert_eq!(
        (plain.translation.provider.as_str(), &plain.blocked),
        ("google", &None)
    );

    translator
        .update(|config| {
            config.smart.on = true;
            config.smart.set_prompt("PROMPT-MARK");
            config.replace_into = Some("en".into());
        })
        .unwrap();
    let edited = translator.replacement("good morning evryone").unwrap();
    assert_eq!(
        (edited.translation.text.as_str(), &edited.blocked),
        ("Edited text", &None)
    );
    assert_eq!(edited.translation.target, "en");
    {
        let seen = ai.seen.lock().unwrap();
        assert!(seen[0].body.contains("PROMPT-MARK") && seen[0].body.contains("English"));
        assert_eq!(google.seen.lock().unwrap().len(), 1);
    }

    translator
        .update(|config| config.disable("custom"))
        .unwrap();
    let fallback = translator.replacement("good morning evryone").unwrap();
    assert_eq!(fallback.translation.text, "Bản dịch thường");
    assert!(matches!(fallback.blocked, Some(Blocked::NotEdited(_))));
}

#[test]
fn only_text_already_in_the_language_to_replace_into_is_not_pasted() {
    // Like the real service, it gives English back unchanged when asked for English.
    let google = serve(|request| {
        let asked = format!("{} {}", request.path, request.body);
        let text = match (asked.contains("tl=en"), asked.contains("everyone")) {
            (true, true) => "Good morning everyone",
            (true, false) => "Thanks a lot",
            (false, _) => "Chào buổi sáng",
        };
        reply(200, format!(r#"[[["{text}","x"]]]"#))
    });
    let dir = tempfile::tempdir().unwrap();
    let translator = open(dir.path(), &["google"], &[("google", &google.url)], None);
    translator
        .update(|config| config.replace_into = Some("en".into()))
        .unwrap();
    let same = translator.replacement("Good morning everyone").unwrap();
    assert_eq!(same.blocked, Some(Blocked::Unchanged), "a short text");
    assert_eq!(same.translation.target, "vi", "still worth reading");
    // The detector guesses English for the last two.
    for text in [
        "chào buổi sáng",
        "Merci beaucoup",
        "toi dang di lam ve roi an com",
    ] {
        let other = translator.replacement(text).unwrap();
        let translation = (other.translation.text.as_str(), other.blocked);
        assert_eq!(translation, ("Thanks a lot", None), "{text}");
        assert_eq!(other.translation.target, "en");
    }
}

#[test]
fn text_surely_in_the_language_to_replace_into_is_named() {
    let google = serve(|_| reply(200, r#"[[["other","x"]]]"#));
    let dir = tempfile::tempdir().unwrap();
    let translator = open(dir.path(), &["google"], &[("google", &google.url)], None);
    let texts = [
        (
            "en",
            "The meeting moved to Friday because half of the team is travelling this week.",
        ),
        ("vi", "xin chào mọi người"),
        ("ja", "明日の会議は中止になりました"),
        ("zh", "明天的会议取消了"),
        (
            "ru",
            "Спасибо большое за помощь, всё работает отлично, я очень рад это слышать.",
        ),
    ];
    for (into, _) in texts {
        translator
            .update(|config| config.replace_into = Some(into.into()))
            .unwrap();
        for (code, text) in texts {
            let expected = (code == into).then(|| Blocked::AlreadyIn(into.into()));
            let done = translator.replacement(text).unwrap();
            assert_eq!(done.blocked, expected, "{text} into {into}");
        }
    }
    // The automatic language never blocks.
    translator
        .update(|config| config.replace_into = None)
        .unwrap();
    for (_, text) in texts {
        assert_eq!(
            translator.replacement(text).unwrap().blocked,
            None,
            "{text}"
        );
    }
}

#[test]
fn an_unchanged_text_survives_a_failed_second_translation() {
    // Gives the text back when asked for English, and has no answer for the other direction.
    let google = serve(|request| {
        let asked = format!("{} {}", request.path, request.body);
        if asked.contains("tl=en") {
            reply(200, r#"[[["Merci beaucoup","x"]]]"#)
        } else {
            reply(500, "")
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let translator = open(dir.path(), &["google"], &[("google", &google.url)], None);
    translator
        .update(|config| config.replace_into = Some("en".into()))
        .unwrap();
    let kept = translator.replacement(" Merci beaucoup\n").unwrap();
    assert_eq!(kept.translation.text, "Merci beaucoup");
    // French is not "already in English", so the reason does not name a language.
    assert_eq!(serde_json::to_value(&kept.blocked).unwrap(), "unchanged");
}

#[test]
fn a_language_deepl_lacks_goes_to_the_next_provider() {
    let deepl = serve(|_| reply(200, r#"{"translations":[{"text":"no"}]}"#));
    let google = serve(|_| reply(200, r#"[[["ជំរាបសួរ","x"]]]"#));
    let dir = tempfile::tempdir().unwrap();
    let urls = [("deepl", deepl.url.as_str()), ("google", &google.url)];
    let translator = open(dir.path(), &["deepl", "google"], &urls, None);
    translator.add_key("deepl", "deepl-key-0000:fx").unwrap();
    let done = translator.translate("Hello", Some("km")).unwrap();
    assert_eq!(done.provider, "google");
    assert!(deepl.seen.lock().unwrap().is_empty());
}

#[test]
fn only_9router_is_told_to_leave_its_token_saver_off() {
    for (provider, expected) in [("9router", "off"), ("custom", "")] {
        let mock = serve(|_| chat("Xin chào"));
        let dir = tempfile::tempdir().unwrap();
        let translator = open(dir.path(), &[provider], &[(provider, &mock.url)], Some("m"));
        translator.translate("Hello", None).unwrap();
        assert_eq!(mock.seen.lock().unwrap()[0].token_saver, expected);
    }
}
