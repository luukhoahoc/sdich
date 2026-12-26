use std::path::Path;

use sdich_core::detect::keys;

fn write(home: &Path, file: &str, text: &str) {
    let path = home.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn detect_reads_env_files_and_tool_configs_without_showing_a_key() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    write(
        home,
        ".zshenv",
        "export GROQ_API_KEY=\"gsk_FAKEFAKEFAKE1111\"\n\
         export MISTRAL_API_KEY=$(pass mistral)\n\
         # export CEREBRAS_API_KEY=csk-commented-out-0000\n\
         GROQ_MODEL=gsk_not_a_known_name_1\n",
    );
    write(
        home,
        ".hermes/.env",
        "GOOGLE_API_KEY=AIzaFAKEFAKEFAKE2222 # note\n",
    );
    write(home, ".env", "GOOGLE_API_KEY=other-google-product-key\n");
    write(
        home,
        ".config/fish/config.fish",
        "set -gx DEEPL_API_KEY fake-FAKE-fake-3333\n",
    );
    write(
        home,
        ".config/environment.d/ai.conf",
        "GROQ_API_KEY=gsk_FAKEFAKEFAKE1111\nCEREBRAS_API_KEY=csk-FAKEFAKE-4444\n",
    );
    write(
        home,
        ".local/share/opencode/auth.json",
        r#"{"openrouter":{"type":"api","key":"sk-or-FAKEFAKE-5555"},
            "anthropic":{"type":"oauth","access":"oauth-session-token-6666"},
            "mistral":{"type":"oauth","key":"oauth-session-token-7777"}}"#,
    );
    let environment = [(
        "MISTRAL_API_KEY".to_string(),
        "FAKEFAKEFAKE-8888".to_string(),
    )];

    let found = keys(home, environment.into_iter());
    let mut rows: Vec<String> = found
        .iter()
        .map(|key| format!("{} {} {}", key.id, key.source, key.name))
        .collect();
    rows.sort();
    assert_eq!(
        rows,
        [
            "cerebras:4444 ~/.config/environment.d/ai.conf CEREBRAS_API_KEY",
            "deepl:3333 ~/.config/fish/config.fish DEEPL_API_KEY",
            "gemini:2222 ~/.hermes/.env GOOGLE_API_KEY",
            "groq:1111 ~/.zshenv GROQ_API_KEY",
            "mistral:8888 environment MISTRAL_API_KEY",
            "openrouter:5555 ~/.local/share/opencode/auth.json openrouter",
        ]
    );
    let shown = format!("{}{found:?}", serde_json::to_string(&found).unwrap());
    assert!(
        !shown.contains("FAKE") && !shown.contains("session"),
        "{shown}"
    );
}
