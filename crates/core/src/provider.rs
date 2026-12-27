//! Translation services: what sdich knows about each one and how to talk to it.

use std::time::{Duration, SystemTime};

use icu_normalizer::ComposingNormalizer;
use serde::Serialize;
use serde_json::{Value, json};

use crate::lang;

/// Asked when the usual address of Google refuses.
const GOOGLE_SECOND: &str = "https://clients5.google.com";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The public web endpoint of Google Translate. No key, no promise that it stays.
    GoogleWeb,
    DeepL,
    OpenAi,
}

#[derive(Debug, Serialize)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub base_url: &'static str,
    /// Page where the user creates a key.
    pub key_page: Option<&'static str>,
    /// Environment variables that usually hold a key for this provider.
    #[serde(skip)]
    pub env_names: &'static [&'static str],
    /// Path that answers 401 to a bad key. `/models` is public on some services, routers included.
    #[serde(skip)]
    pub check_path: &'static str,
    /// Parts of model names, best first, used when the user chose no model.
    #[serde(skip)]
    pub model_hints: &'static [&'static str],
    /// A name the service itself resolves to a model.
    #[serde(skip)]
    pub default_model: Option<&'static str>,
    /// Runs on a machine of the user: the address can change and a key is optional.
    pub local: bool,
}

impl Preset {
    /// A gateway in front of many providers, such as 9Router.
    pub fn is_router(&self) -> bool {
        self.local && !matches!(self.id, "custom" | "ollama" | "lmstudio")
    }
}

pub static PRESETS: &[Preset] = &[
    Preset {
        id: "google",
        name: "Google",
        kind: Kind::GoogleWeb,
        base_url: "https://translate.googleapis.com",
        key_page: None,
        env_names: &[],
        check_path: "",
        model_hints: &[],
        default_model: None,
        local: false,
    },
    Preset {
        id: "deepl",
        name: "DeepL Free",
        kind: Kind::DeepL,
        base_url: "https://api-free.deepl.com",
        key_page: Some("https://www.deepl.com/your-account/keys"),
        env_names: &["DEEPL_API_KEY", "DEEPL_AUTH_KEY"],
        check_path: "/v2/usage",
        model_hints: &[],
        default_model: None,
        local: false,
    },
    Preset {
        id: "groq",
        name: "Groq",
        kind: Kind::OpenAi,
        base_url: "https://api.groq.com/openai/v1",
        key_page: Some("https://console.groq.com/keys"),
        env_names: &["GROQ_API_KEY"],
        check_path: "/models",
        model_hints: &["llama-3.3-70b", "gpt-oss-120b", "qwen", "llama"],
        default_model: None,
        local: false,
    },
    Preset {
        id: "openrouter",
        name: "OpenRouter",
        kind: Kind::OpenAi,
        base_url: "https://openrouter.ai/api/v1",
        key_page: Some("https://openrouter.ai/settings/keys"),
        env_names: &["OPENROUTER_API_KEY"],
        check_path: "/key",
        model_hints: &["gemma", "glm", "openrouter/free"],
        default_model: None,
        local: false,
    },
    Preset {
        id: "gemini",
        name: "Gemini",
        kind: Kind::OpenAi,
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        key_page: Some("https://aistudio.google.com/apikey"),
        env_names: &[
            "GEMINI_API_KEY",
            "GOOGLE_API_KEY",
            "GOOGLE_GENERATIVE_AI_API_KEY",
        ],
        check_path: "/models",
        model_hints: &["flash-lite-latest", "flash-latest", "flash-lite", "flash"],
        default_model: None,
        local: false,
    },
    Preset {
        id: "cerebras",
        name: "Cerebras",
        kind: Kind::OpenAi,
        base_url: "https://api.cerebras.ai/v1",
        key_page: Some("https://cloud.cerebras.ai/"),
        env_names: &["CEREBRAS_API_KEY"],
        check_path: "/models",
        model_hints: &["gpt-oss-120b", "qwen", "llama"],
        default_model: None,
        local: false,
    },
    Preset {
        id: "mistral",
        name: "Mistral",
        kind: Kind::OpenAi,
        base_url: "https://api.mistral.ai/v1",
        key_page: Some("https://console.mistral.ai/api-keys"),
        env_names: &["MISTRAL_API_KEY"],
        check_path: "/models",
        model_hints: &["mistral-small-latest", "mistral-small", "mistral-medium"],
        default_model: None,
        local: false,
    },
    Preset {
        id: "openai",
        name: "OpenAI",
        kind: Kind::OpenAi,
        base_url: "https://api.openai.com/v1",
        key_page: Some("https://platform.openai.com/api-keys"),
        env_names: &["OPENAI_API_KEY"],
        check_path: "/models",
        model_hints: &["gpt-6-luna", "luna", "mini"],
        default_model: None,
        local: false,
    },
    Preset {
        id: "deepseek",
        name: "DeepSeek",
        kind: Kind::OpenAi,
        base_url: "https://api.deepseek.com",
        key_page: Some("https://platform.deepseek.com/api_keys"),
        env_names: &["DEEPSEEK_API_KEY"],
        check_path: "/models",
        model_hints: &["deepseek-flash", "flash"],
        default_model: None,
        local: false,
    },
    Preset {
        id: "ollama",
        name: "Ollama",
        kind: Kind::OpenAi,
        base_url: "http://127.0.0.1:11434/v1",
        key_page: None,
        env_names: &[],
        check_path: "/models",
        model_hints: &["gemma", "qwen", "llama"],
        default_model: None,
        local: true,
    },
    Preset {
        id: "lmstudio",
        name: "LM Studio",
        kind: Kind::OpenAi,
        base_url: "http://127.0.0.1:1234/v1",
        key_page: None,
        env_names: &[],
        check_path: "/models",
        model_hints: &["gemma", "qwen", "llama"],
        default_model: None,
        local: true,
    },
    Preset {
        id: "9router",
        name: "9Router",
        kind: Kind::OpenAi,
        base_url: "http://127.0.0.1:20128/v1",
        key_page: None,
        env_names: &["NINEROUTER_API_KEY", "NINEROUTER_KEY"],
        check_path: "",
        model_hints: &["flash-free", "free"],
        default_model: None,
        local: true,
    },
    Preset {
        id: "omniroute",
        name: "OmniRoute",
        kind: Kind::OpenAi,
        base_url: "http://127.0.0.1:20128/v1",
        key_page: None,
        env_names: &["OMNIROUTE_API_KEY"],
        check_path: "",
        model_hints: &[],
        default_model: Some("auto"),
        local: true,
    },
    Preset {
        id: "freellmapi",
        name: "FreeLLMAPI",
        kind: Kind::OpenAi,
        base_url: "http://127.0.0.1:3001/v1",
        key_page: None,
        env_names: &["FREELLMAPI_API_KEY"],
        check_path: "",
        model_hints: &[],
        default_model: Some("auto"),
        local: true,
    },
    Preset {
        id: "litellm",
        name: "LiteLLM",
        kind: Kind::OpenAi,
        base_url: "http://127.0.0.1:4000/v1",
        key_page: None,
        env_names: &["LITELLM_API_KEY", "LITELLM_MASTER_KEY"],
        check_path: "",
        model_hints: &["free"],
        default_model: None,
        local: true,
    },
    Preset {
        id: "cliproxyapi",
        name: "CLIProxyAPI",
        kind: Kind::OpenAi,
        base_url: "http://127.0.0.1:8317/v1",
        key_page: None,
        env_names: &["CLIPROXYAPI_API_KEY"],
        check_path: "",
        model_hints: &["free"],
        default_model: None,
        local: true,
    },
    Preset {
        id: "newapi",
        name: "New API",
        kind: Kind::OpenAi,
        base_url: "http://127.0.0.1:3000/v1",
        key_page: None,
        env_names: &["NEW_API_KEY"],
        check_path: "",
        model_hints: &["free"],
        default_model: None,
        local: true,
    },
    Preset {
        id: "custom",
        name: "Custom",
        kind: Kind::OpenAi,
        base_url: "",
        key_page: None,
        env_names: &[],
        check_path: "/models",
        model_hints: &["gemma", "qwen", "llama"],
        default_model: None,
        local: true,
    },
];

pub fn preset(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|preset| preset.id == id)
}

/// Why a provider gave no translation. Never holds text from the request or the response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    InvalidKey {
        status: u16,
    },
    RateLimited {
        status: u16,
        retry_after: Option<Duration>,
    },
    Unreachable(&'static str),
    /// The service answered with a 5xx status.
    Server {
        status: u16,
    },
    Rejected {
        status: u16,
    },
    BadAnswer,
    NoModel,
    /// The service does not offer the language.
    NoLanguage,
}

impl Failure {
    /// The service itself is in trouble, so another key would not help and asking again soon
    /// only costs time.
    pub fn is_outage(&self) -> bool {
        matches!(self, Self::Unreachable(_) | Self::Server { .. })
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidKey { status } => write!(f, "invalid key ({status})"),
            Self::RateLimited { status, .. } => write!(f, "rate limited ({status})"),
            Self::Unreachable(reason) => write!(f, "unreachable ({reason})"),
            Self::Server { status } => write!(f, "server error ({status})"),
            Self::Rejected { status } => write!(f, "request refused ({status})"),
            Self::BadAnswer => write!(f, "unexpected answer"),
            Self::NoModel => write!(f, "choose a model first"),
            Self::NoLanguage => write!(f, "does not offer this language"),
        }
    }
}

/// Everything one request needs.
#[derive(Clone)]
pub struct Endpoint {
    pub preset: &'static Preset,
    pub base_url: String,
    pub model: Option<String>,
    pub secret: Option<String>,
}

pub struct Http(ureq::Agent);

impl Default for Http {
    fn default() -> Self {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(6)))
            .timeout_global(Some(Duration::from_secs(30)))
            .build();
        Self(config.into())
    }
}

type Answer = Result<ureq::http::Response<ureq::Body>, ureq::Error>;

impl Http {
    fn json(&self, answer: Answer) -> Result<Value, Failure> {
        let mut response = answer.map_err(|error| match error {
            ureq::Error::Timeout(_) => Failure::Unreachable("timeout"),
            ureq::Error::HostNotFound => Failure::Unreachable("host not found"),
            _ => Failure::Unreachable("connection failed"),
        })?;
        let status = response.status().as_u16();
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(retry_after);
        let body = response.body_mut().read_to_string().unwrap_or_default();
        match status {
            200..=299 => serde_json::from_str(&body).map_err(|_| Failure::BadAnswer),
            401 | 403 => Err(Failure::InvalidKey { status }),
            // Gemini reports a bad key as a bad request.
            400 if body.contains("API key") => Err(Failure::InvalidKey { status }),
            // 456 is DeepL's "quota for this month is used up".
            456 => Err(Failure::RateLimited {
                status,
                retry_after: Some(Duration::from_secs(6 * 3600)),
            }),
            429 => Err(Failure::RateLimited {
                status,
                retry_after,
            }),
            500..=599 => Err(Failure::Server { status }),
            _ => Err(Failure::Rejected { status }),
        }
    }

    fn authorization(endpoint: &Endpoint) -> String {
        let secret = endpoint.secret.as_deref().unwrap_or_default();
        match endpoint.preset.kind {
            Kind::DeepL => format!("DeepL-Auth-Key {secret}"),
            _ => format!("Bearer {secret}"),
        }
    }

    fn get(&self, endpoint: &Endpoint, path: &str) -> Result<Value, Failure> {
        let mut request = self.0.get(format!("{}{path}", endpoint.base_url));
        if endpoint.secret.is_some() {
            request = request.header("authorization", Self::authorization(endpoint));
        }
        self.json(request.call())
    }

    fn post(&self, endpoint: &Endpoint, path: &str, body: &Value) -> Result<Value, Failure> {
        let mut request = self.0.post(format!("{}{path}", endpoint.base_url));
        if endpoint.preset.id == "9router" {
            // Its token saver tells the model to write as few words as possible. That suits an
            // agent and ruins a text for people.
            request = request.header("x-9router-token-saver", "off");
        }
        if endpoint.secret.is_some() {
            request = request.header("authorization", Self::authorization(endpoint));
        }
        self.json(request.send_json(body))
    }

    /// One request that tells a good key from a bad one.
    pub fn check_key(&self, endpoint: &Endpoint) -> Result<(), Failure> {
        if endpoint.preset.kind == Kind::GoogleWeb {
            return self.google(endpoint, "ok", "vi").map(drop);
        }
        if endpoint.preset.is_router() {
            // An empty request passes the key check and then fails, so it costs nothing.
            return match self.post(endpoint, "/chat/completions", &json!({})) {
                Ok(_) | Err(Failure::Rejected { status: 400 | 422 }) => Ok(()),
                Err(failure) => Err(failure),
            };
        }
        self.get(endpoint, endpoint.preset.check_path).map(drop)
    }

    /// Chat models the endpoint offers, best guess first.
    pub fn models(&self, endpoint: &Endpoint) -> Result<ModelList, Failure> {
        let list = self.get(endpoint, "/models")?;
        Ok(model_list(&list, endpoint.preset))
    }

    /// Translates `text`. Only AI providers read the `instruction`.
    pub fn translate(
        &self,
        endpoint: &Endpoint,
        text: &str,
        to: &str,
        instruction: &str,
    ) -> Result<String, Failure> {
        let translated = match endpoint.preset.kind {
            Kind::GoogleWeb => split(text, 4000)
                .into_iter()
                .map(|part| self.google(endpoint, part, to))
                .collect::<Result<String, _>>()?,
            Kind::DeepL => self.deepl(endpoint, text, to)?,
            Kind::OpenAi => self.chat(endpoint, text, instruction)?,
        };
        if translated.trim().is_empty() {
            return Err(Failure::BadAnswer);
        }
        // Google sometimes sends letters and accents apart. They look the same, but a search in the
        // pasted text would not find them.
        Ok(ComposingNormalizer::new_nfc()
            .normalize(&translated)
            .into_owned())
    }

    fn google(&self, endpoint: &Endpoint, text: &str, to: &str) -> Result<String, Failure> {
        // An address the user typed is the only one asked.
        let second = (endpoint.base_url == endpoint.preset.base_url).then_some(GOOGLE_SECOND);
        self.google_at(&endpoint.base_url, second, text, to)
    }

    fn google_at(
        &self,
        first: &str,
        second: Option<&str>,
        text: &str,
        to: &str,
    ) -> Result<String, Failure> {
        let failure = match self.google_ask(first, "gtx", text, to) {
            Err(failure @ (Failure::RateLimited { .. } | Failure::Server { .. })) => failure,
            other => return other,
        };
        match second {
            Some(second) => self
                .google_ask(second, "dict-chrome-ex", text, to)
                .map_err(|_| failure),
            None => Err(failure),
        }
    }

    fn google_ask(
        &self,
        base: &str,
        client: &str,
        text: &str,
        to: &str,
    ) -> Result<String, Failure> {
        let to = lang::google_code(to);
        let url = format!("{base}/translate_a/single?client={client}&sl=auto&tl={to}&dt=t");
        let answer = self
            .json(self.0.post(url).send_form([("q", text)]))
            .map_err(|failure| match failure {
                // There is no key that could be wrong: Google blocks this address for a while.
                Failure::InvalidKey { status } => Failure::RateLimited {
                    status,
                    retry_after: None,
                },
                other => other,
            })?;
        let sentences = answer[0].as_array().ok_or(Failure::BadAnswer)?;
        Ok(sentences
            .iter()
            .filter_map(|part| part[0].as_str())
            .collect())
    }

    fn deepl(&self, endpoint: &Endpoint, text: &str, to: &str) -> Result<String, Failure> {
        let to = lang::deepl_code(to).ok_or(Failure::NoLanguage)?;
        let body = json!({ "text": [text], "target_lang": to });
        let answer = self.post(endpoint, "/v2/translate", &body)?;
        answer["translations"][0]["text"]
            .as_str()
            .map(String::from)
            .ok_or(Failure::BadAnswer)
    }

    fn chat(&self, endpoint: &Endpoint, text: &str, instruction: &str) -> Result<String, Failure> {
        let model = endpoint.model.as_deref().ok_or(Failure::NoModel)?;
        let body = json!({
            "model": model,
            "messages": [
                { "role": "system", "content": instruction },
                { "role": "user", "content": text },
            ],
        });
        let answer = self.post(endpoint, "/chat/completions", &body)?;
        answer["choices"][0]["message"]["content"]
            .as_str()
            .map(|content| without_thinking(content).trim().to_string())
            .ok_or(Failure::BadAnswer)
    }
}

/// `Retry-After` is either seconds or an HTTP date.
fn retry_after(value: &str) -> Option<Duration> {
    if let Ok(seconds) = value.trim().parse::<f64>() {
        return Duration::try_from_secs_f64(seconds).ok();
    }
    httpdate::parse_http_date(value)
        .ok()?
        .duration_since(SystemTime::now())
        .ok()
}

/// Some open models put their reasoning in the answer.
fn without_thinking(content: &str) -> &str {
    match content.split_once("</think>") {
        Some((head, answer)) if head.trim_start().starts_with("<think>") => answer,
        _ => content,
    }
}

/// Cuts long text after a line or sentence end, because the web endpoint refuses long bodies.
fn split(text: &str, limit: usize) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut rest = text;
    while rest.len() > limit {
        let window = &rest[..rest.floor_char_boundary(limit)];
        let cut = window
            .rfind('\n')
            .map(|at| at + 1)
            .or_else(|| window.rfind(". ").map(|at| at + 2))
            .or_else(|| window.rfind(' ').map(|at| at + 1))
            .unwrap_or(window.len());
        parts.push(&rest[..cut]);
        rest = &rest[cut..];
    }
    parts.push(rest);
    parts
}
/// What a service offers for translation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelList {
    /// Used when the user chose no model. `None` when none is safe to pick.
    pub automatic: Option<String>,
    /// Every chat model, the ones sdich would pick first.
    pub names: Vec<String>,
}

fn model_list(list: &Value, preset: &Preset) -> ModelList {
    let has = |id: &str, words: &[&str]| {
        let id = id.to_lowercase();
        words.iter().any(|word| id.contains(word))
    };
    const NOT_CHAT: &[&str] = &[
        "whisper",
        "tts",
        "embed",
        "guard",
        "moderation",
        "image",
        "veo",
        "lyria",
        "audio",
        "transcribe",
        "rerank",
        "ocr",
        "orpheus",
        "live",
        "robotics",
        "aqa",
        "realtime",
        "sora",
        "dall-e",
        "davinci",
        "babbage",
    ];
    // They answer, but a general model translates better.
    const SPECIAL: &[&str] = &["toolcall", "code"];
    let entries = list["data"].as_array().or(list.as_array());
    let mut picks: Vec<String> = Vec::new();
    let mut others: Vec<String> = Vec::new();
    for model in entries.into_iter().flatten() {
        let Some(id) = model["id"].as_str() else {
            continue;
        };
        let id = id.strip_prefix("models/").unwrap_or(id);
        if has(id, NOT_CHAT) {
            continue;
        }
        // OpenRouter mixes paid and free models, and a router can sit in front of a paid account
        // without prices in its list. Only free ones may be used without a choice of the user.
        let costs_nothing = match preset.id {
            "openrouter" => is_free(model),
            _ => !preset.is_router() || has(id, &["free"]),
        };
        if costs_nothing && !has(id, SPECIAL) {
            picks.push(id.into());
        } else {
            others.push(id.into());
        }
    }
    picks.sort_by_key(|name| {
        preset
            .model_hints
            .iter()
            .position(|hint| name.contains(hint))
            // `gpt-6-luna` before `gpt-6-luna-healthcare`.
            .map_or((usize::MAX, 0), |place| (place, name.len()))
    });
    others.sort();
    ModelList {
        automatic: preset
            .default_model
            .map(String::from)
            .or_else(|| picks.first().cloned()),
        names: picks.into_iter().chain(others).collect(),
    }
}

fn is_free(model: &Value) -> bool {
    ["prompt", "completion"].iter().all(|side| {
        model["pricing"][side]
            .as_str()
            .and_then(|price| price.parse::<f64>().ok())
            == Some(0.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_the_agreed_key_pages() {
        let expected = [
            ("google", None),
            ("deepl", Some("https://www.deepl.com/your-account/keys")),
            ("groq", Some("https://console.groq.com/keys")),
            ("openrouter", Some("https://openrouter.ai/settings/keys")),
            ("gemini", Some("https://aistudio.google.com/apikey")),
            ("cerebras", Some("https://cloud.cerebras.ai/")),
            ("mistral", Some("https://console.mistral.ai/api-keys")),
            ("openai", Some("https://platform.openai.com/api-keys")),
            ("deepseek", Some("https://platform.deepseek.com/api_keys")),
            ("ollama", None),
            ("lmstudio", None),
            ("9router", None),
            ("omniroute", None),
            ("freellmapi", None),
            ("litellm", None),
            ("cliproxyapi", None),
            ("newapi", None),
            ("custom", None),
        ];
        let actual: Vec<_> = PRESETS.iter().map(|p| (p.id, p.key_page)).collect();
        assert_eq!(actual, expected);
        for preset in PRESETS {
            let safe = if preset.local {
                "http://127.0.0.1:"
            } else {
                "https://"
            };
            assert!(preset.base_url.is_empty() || preset.base_url.starts_with(safe));
        }
    }

    #[test]
    fn openrouter_never_picks_a_paid_model() {
        let list = json!({ "data": [
            { "id": "google/gemma-9", "pricing": { "prompt": "0.001", "completion": "0" } },
            { "id": "openrouter/free", "pricing": { "prompt": "0", "completion": "0" } },
            { "id": "google/gemma-4:free", "pricing": { "prompt": "0", "completion": "0" } },
            { "id": "google/lyria-4", "pricing": { "prompt": "0", "completion": "0" } },
        ]});
        let offered = model_list(&list, preset("openrouter").unwrap());
        assert_eq!(offered.automatic.unwrap(), "google/gemma-4:free");
        // The paid one can still be chosen by hand.
        assert_eq!(
            offered.names,
            ["google/gemma-4:free", "openrouter/free", "google/gemma-9"]
        );
    }

    #[test]
    fn a_router_never_picks_a_model_that_may_cost_money() {
        let list = json!({ "data": [
            { "id": "cx/gpt-6-luna" },
            { "id": "oc/iceman-free" },
            { "id": "oc/deepseek-v4-flash-free" },
        ]});
        let router = preset("9router").unwrap();
        let offered = model_list(&list, router);
        assert_eq!(offered.automatic.unwrap(), "oc/deepseek-v4-flash-free");
        assert_eq!(offered.names.last().unwrap(), "cx/gpt-6-luna");
        let paid = json!({ "data": [{ "id": "cx/gpt-6-luna" }] });
        assert_eq!(model_list(&paid, router).automatic, None);
        let own = model_list(&paid, preset("omniroute").unwrap());
        assert_eq!(own.automatic.unwrap(), "auto");
    }

    #[test]
    fn the_plain_model_wins_over_its_special_versions() {
        let list = json!({ "data": [
            { "id": "gpt-realtime-mini" },
            { "id": "gpt-6-luna-healthcare" },
            { "id": "gpt-6-luna" },
            { "id": "gpt-6.3-astra" },
        ]});
        let offered = model_list(&list, preset("openai").unwrap());
        assert_eq!(offered.automatic.unwrap(), "gpt-6-luna");
        // A model on the own machine costs nothing, whatever its name.
        let own = json!({ "data": [{ "id": "phi-9" }] });
        let offered = model_list(&own, preset("ollama").unwrap());
        assert_eq!(offered.automatic.unwrap(), "phi-9");
    }

    /// Answers one request with `status` and tells whether it was asked.
    fn google_server(status: u16, greeting: &'static str) -> (String, std::thread::JoinHandle<()>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut part = [0; 1024];
            while !request.ends_with(b"q=Hello") {
                let read = stream.read(&mut part).unwrap();
                request.extend_from_slice(&part[..read]);
            }
            let body = format!(r#"[[["{greeting}","Hello"]]]"#);
            let length = body.len();
            write!(
                stream,
                "HTTP/1.1 {status} X\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
            )
            .unwrap();
        });
        (url, thread)
    }

    #[test]
    fn google_has_a_second_address_for_a_refusal() {
        let http = Http::default();
        for status in [429, 403, 500, 503] {
            let (first, asked_first) = google_server(status, "Xin chào");
            let (second, asked_second) = google_server(200, "Xin chào");
            let answer = http.google_at(&first, Some(&second), "Hello", "vi");
            assert_eq!(answer.unwrap(), "Xin chào", "{status}");
            asked_first.join().unwrap();
            asked_second.join().unwrap();
        }
        // Without a second address the refusal is a limit, not a bad key.
        let (only, _) = google_server(403, "Xin chào");
        assert_eq!(
            http.google_at(&only, None, "Hello", "vi"),
            Err(Failure::RateLimited {
                status: 403,
                retry_after: None
            })
        );
    }

    #[test]
    fn an_accent_is_one_with_its_letter() {
        let (url, _) = google_server(200, "Cha\u{300}o buo\u{302}\u{309}i sa\u{301}ng");
        let endpoint = Endpoint {
            preset: preset("google").unwrap(),
            base_url: url,
            model: None,
            secret: None,
        };
        let answer = Http::default().translate(&endpoint, "Hello", "vi", "");
        assert_eq!(answer.unwrap(), "Ch\u{e0}o bu\u{1ed5}i s\u{e1}ng");
    }

    #[test]
    fn long_text_is_split_without_losing_a_character() {
        let text = "Câu số một. Câu số hai rất dài.\nDòng mới ".repeat(300);
        let parts = split(&text, 500);
        assert!(parts.len() > 10 && parts.iter().all(|part| part.len() <= 500));
        assert_eq!(parts.concat(), text);
        assert_eq!(split(&"ệ".repeat(400), 500).concat(), "ệ".repeat(400));
    }

    #[test]
    fn reasoning_is_removed_and_retry_after_reads_both_forms() {
        assert_eq!(
            without_thinking("<think>hm</think>\nXin chào").trim(),
            "Xin chào"
        );
        assert_eq!(without_thinking("a </think> b"), "a </think> b");
        assert_eq!(retry_after("7"), Some(Duration::from_secs(7)));
        assert_eq!(retry_after("-3"), None);
        let date = httpdate::fmt_http_date(SystemTime::now() + Duration::from_secs(90));
        let wait = retry_after(&date).unwrap().as_secs();
        assert!((85..=90).contains(&wait), "{wait}");
    }
}
