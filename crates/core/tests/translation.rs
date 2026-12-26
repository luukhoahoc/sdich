mod mock;

use std::path::Path;

use mock::{Reply, chat, reply, serve};
use sdich_core::config::{Config, ProviderConfig};
use sdich_core::keystore::SessionStore;
use sdich_core::log::Log;
use sdich_core::pool::KeyState;
use sdich_core::provider::Failure;
use sdich_core::translator::Translator;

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
        .map(|attempt| (attempt.provider.as_str(), attempt.reason.as_str()))
        .collect();
    assert_eq!(
        reasons,
        [
            ("Cerebras", "no key"),
            ("Groq", "key …er-1 rate limited (429)"),
            ("Mistral", "key …um-1 invalid key (401)"),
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
