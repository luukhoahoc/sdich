//! Runs a text through the provider chain.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use serde::Serialize;

use crate::config::Config;
use crate::keystore::KeyStore;
use crate::lang;
use crate::log::{Event, Log};
use crate::pool::{Key, KeyState, Pool};
use crate::provider::{self, Endpoint, Failure, Http, Kind, ModelList, Preset};

const CACHE_LIMIT: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Translation {
    pub text: String,
    pub source: Option<&'static str>,
    pub target: String,
    pub provider: String,
    pub provider_name: String,
    /// Last four characters of the key that answered.
    pub key: Option<String>,
    /// Keys and providers that were tried before the answer came.
    pub skipped: Vec<Attempt>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Attempt {
    pub provider: String,
    pub reason: String,
}

/// Every provider failed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Exhausted {
    pub attempts: Vec<Attempt>,
}

impl std::fmt::Display for Exhausted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.attempts.is_empty() {
            return write!(f, "No provider is turned on");
        }
        let reasons: Vec<String> = self
            .attempts
            .iter()
            .map(|attempt| format!("{}: {}", attempt.provider, attempt.reason))
            .collect();
        write!(f, "No provider answered. {}", reasons.join(" · "))
    }
}

impl std::error::Error for Exhausted {}

/// What the providers screen shows.
#[derive(Clone, Debug, Serialize)]
pub struct ProviderView {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub key_page: Option<&'static str>,
    pub base_url: String,
    pub local: bool,
    pub model: Option<String>,
    /// Position in the chain, from 1. `None` when the provider is off.
    pub position: Option<usize>,
    pub keys: Vec<KeyView>,
}

#[derive(Clone, Debug, Serialize)]
pub struct KeyView {
    pub id: String,
    pub tail: String,
    #[serde(flatten)]
    pub state: KeyState,
}

struct State {
    config: Config,
    pools: BTreeMap<&'static str, Pool>,
    /// Models picked for providers without a configured one.
    models: HashMap<String, String>,
    cache: HashMap<(String, String), Translation>,
}

pub struct Translator {
    http: Http,
    store: Box<dyn KeyStore>,
    config_dir: PathBuf,
    log: Log,
    state: Mutex<State>,
    /// Held from reading the config to writing it, so two changes never undo each other.
    saving: Mutex<()>,
}

impl Translator {
    pub fn open(config_dir: PathBuf, log: Log, store: Box<dyn KeyStore>) -> Result<Self> {
        let config = Config::load(&config_dir)?;
        let pools = build_pools(&config, store.as_ref());
        Ok(Self {
            http: Http::default(),
            store,
            config_dir,
            log,
            state: Mutex::new(State {
                config,
                pools,
                models: HashMap::new(),
                cache: HashMap::new(),
            }),
            saving: Mutex::new(()),
        })
    }

    /// Reads the config again after another process changed it.
    pub fn reload(&self) -> Result<()> {
        let config = Config::load(&self.config_dir)?;
        let pools = build_pools(&config, self.store.as_ref());
        let mut state = self.state.lock().unwrap();
        state.config = config;
        state.pools = pools;
        state.models.clear();
        state.cache.clear();
        Ok(())
    }

    pub fn config(&self) -> Config {
        self.state.lock().unwrap().config.clone()
    }

    pub fn keys_are_persistent(&self) -> bool {
        self.store.persistent()
    }

    /// Changes the config and saves it. Nothing changes in memory when saving fails.
    pub fn update(&self, change: impl FnOnce(&mut Config)) -> Result<()> {
        let _saving = self.saving.lock().unwrap();
        // From the file, because the command line or an editor may have changed it.
        let mut config = Config::load(&self.config_dir)?;
        change(&mut config);
        config.save(&self.config_dir)?;
        self.reload()
    }

    pub fn add_key(&self, provider: &str, secret: &str) -> Result<()> {
        let preset = provider::preset(provider).context("unknown provider")?;
        let secret = secret.trim();
        if preset.kind == Kind::GoogleWeb {
            bail!("{} needs no key", preset.name);
        }
        if secret.is_empty() || secret.contains(char::is_whitespace) {
            bail!("a key is one word without spaces");
        }
        let _saving = self.saving.lock().unwrap();
        // From the file, because the command line or an editor may have changed it.
        let mut config = Config::load(&self.config_dir)?;
        let known = config
            .providers
            .get(provider)
            .map(|entry| entry.keys.clone());
        for key in known.unwrap_or_default() {
            if self
                .store
                .get(provider, &key.id)
                .is_ok_and(|old| old == secret)
            {
                bail!("this key is already in the pool");
            }
        }
        let id = config.add_key(provider, &crate::tail(secret));
        self.store.set(provider, &id, secret)?;
        config.save(&self.config_dir)?;
        self.reload()
    }

    pub fn remove_key(&self, provider: &str, id: &str) -> Result<()> {
        self.store.delete(provider, id)?;
        self.update(|config| config.remove_key(provider, id))
    }

    pub fn providers(&self) -> Vec<ProviderView> {
        let state = self.state.lock().unwrap();
        let now = Instant::now();
        provider::PRESETS
            .iter()
            .map(|preset| {
                let settings = state.config.providers.get(preset.id);
                ProviderView {
                    id: preset.id,
                    name: preset.name,
                    kind: preset.kind,
                    key_page: preset.key_page,
                    base_url: base_url(&state.config, preset),
                    local: preset.local,
                    model: settings
                        .and_then(|entry| entry.model.clone())
                        .or_else(|| state.models.get(preset.id).cloned()),
                    position: state
                        .config
                        .chain
                        .iter()
                        .position(|id| id == preset.id)
                        .map(|at| at + 1),
                    keys: state.pools[preset.id]
                        .keys
                        .iter()
                        .filter(|key| key.secret.is_some())
                        .map(|key| KeyView {
                            id: key.id.clone(),
                            tail: key.tail.clone(),
                            state: key.state(now),
                        })
                        .collect(),
                }
            })
            .collect()
    }

    /// Tests a pasted key without storing it.
    pub fn check_secret(&self, provider: &str, secret: Option<&str>) -> Result<(), Failure> {
        let Some(preset) = provider::preset(provider) else {
            return Err(Failure::NoModel);
        };
        let endpoint = Endpoint {
            preset,
            base_url: base_url(&self.config(), preset),
            model: None,
            secret: secret.map(|secret| secret.trim().to_string()),
        };
        self.http.check_key(&endpoint)
    }

    /// Tests a key that is in the pool.
    pub fn check_key(&self, provider: &str, id: &str) -> Result<(), Failure> {
        let secret = {
            let state = self.state.lock().unwrap();
            state
                .pools
                .get(provider)
                .and_then(|pool| pool.keys.iter().find(|key| key.id == id))
                .and_then(|key| key.secret.clone())
        };
        let result = self.check_secret(provider, secret.as_deref());
        if let Some(pool) = self.state.lock().unwrap().pools.get_mut(provider) {
            match &result {
                Ok(()) => pool.accept(id),
                Err(Failure::InvalidKey { status }) => pool.reject(id, *status),
                Err(_) => {}
            }
        }
        result
    }

    /// Asks a provider for its models, with a key from its pool.
    pub fn models(&self, provider: &str) -> Result<ModelList, Failure> {
        let preset = provider::preset(provider).ok_or(Failure::NoModel)?;
        let endpoint = {
            let state = self.state.lock().unwrap();
            let key = state.pools[preset.id].pick(Instant::now());
            Endpoint {
                preset,
                base_url: base_url(&state.config, preset),
                model: None,
                secret: key.and_then(|key| key.secret),
            }
        };
        self.http.models(&endpoint)
    }

    pub fn direction(&self, text: &str) -> String {
        let state = self.state.lock().unwrap();
        lang::direction(text, &state.config.target, &state.config.second).to_string()
    }

    /// Translates with the automatic direction, or into `to` when it is given.
    pub fn translate(&self, text: &str, to: Option<&str>) -> Result<Translation, Exhausted> {
        let text = text.trim();
        let target = to.map_or_else(|| self.direction(text), String::from);
        let cache_key = (text.to_string(), target.clone());
        let (chain, cached) = {
            let state = self.state.lock().unwrap();
            (
                state.config.chain.clone(),
                state.cache.get(&cache_key).cloned(),
            )
        };
        if let Some(cached) = cached {
            return Ok(cached);
        }

        let mut skipped = Vec::new();
        for preset in chain.iter().filter_map(|id| provider::preset(id)) {
            let Some((translated, key)) = self.try_provider(preset, text, &target, &mut skipped)
            else {
                continue;
            };
            let translation = Translation {
                text: translated,
                source: lang::detect(text),
                target,
                provider: preset.id.into(),
                provider_name: preset.name.into(),
                key: key.secret.is_some().then_some(key.tail),
                skipped,
            };
            let mut state = self.state.lock().unwrap();
            if state.cache.len() >= CACHE_LIMIT {
                state.cache.clear();
            }
            let mut remembered = translation.clone();
            remembered.skipped.clear();
            state.cache.insert(cache_key, remembered);
            return Ok(translation);
        }
        Err(Exhausted { attempts: skipped })
    }

    fn try_provider(
        &self,
        preset: &'static Preset,
        text: &str,
        target: &str,
        skipped: &mut Vec<Attempt>,
    ) -> Option<(String, Key)> {
        let mut skip = |reason: String| {
            skipped.push(Attempt {
                provider: preset.name.into(),
                reason,
            });
        };
        loop {
            let (key, url) = {
                let state = self.state.lock().unwrap();
                let pool = &state.pools[preset.id];
                let Some(key) = pool.pick(Instant::now()) else {
                    skip(pool.exhausted(Instant::now()));
                    return None;
                };
                (key, base_url(&state.config, preset))
            };
            if url.is_empty() {
                skip("no base URL".into());
                return None;
            }
            let mut endpoint = Endpoint {
                preset,
                base_url: url,
                model: None,
                secret: key.secret.clone(),
            };
            let started = Instant::now();
            let result = self
                .pick_model(&mut endpoint)
                .and_then(|()| self.http.translate(&endpoint, text, target));
            let outcome = match &result {
                Ok(_) => "ok".to_string(),
                Err(failure) => failure.to_string(),
            };
            self.log.write(Event {
                event: "translate",
                provider: preset.id,
                outcome: &outcome,
                chars: text.chars().count(),
                ms: started.elapsed().as_millis(),
            });
            let failure = match result {
                Ok(translated) => return Some((translated, key)),
                Err(failure) => failure,
            };
            skip(if key.secret.is_some() {
                format!("key …{} {failure}", key.tail)
            } else {
                failure.to_string()
            });
            let mut state = self.state.lock().unwrap();
            let pool = state.pools.get_mut(preset.id)?;
            match failure {
                Failure::RateLimited { retry_after, .. } => {
                    pool.rest(&key.id, retry_after, Instant::now());
                }
                Failure::InvalidKey { status } => pool.reject(&key.id, status),
                // Another key would meet the same answer.
                _ => return None,
            }
            // Every key was tried and its reason is listed already.
            pool.pick(Instant::now())?;
        }
    }

    /// Fills in the model: the configured one, the one picked earlier, or the best offered one.
    fn pick_model(&self, endpoint: &mut Endpoint) -> Result<(), Failure> {
        if endpoint.preset.kind != Kind::OpenAi {
            return Ok(());
        }
        let id = endpoint.preset.id;
        {
            let state = self.state.lock().unwrap();
            let configured = state.config.providers.get(id);
            endpoint.model = configured
                .and_then(|entry| entry.model.clone())
                .or_else(|| endpoint.preset.default_model.map(String::from))
                .or_else(|| state.models.get(id).cloned());
        }
        if endpoint.model.is_none() {
            let best = self.http.models(endpoint)?.automatic;
            let best = best.ok_or(Failure::NoModel)?;
            let mut state = self.state.lock().unwrap();
            state.models.insert(id.into(), best.clone());
            endpoint.model = Some(best);
        }
        Ok(())
    }
}

fn base_url(config: &Config, preset: &Preset) -> String {
    config
        .providers
        .get(preset.id)
        .and_then(|entry| entry.base_url.as_deref())
        .unwrap_or(preset.base_url)
        .trim_end_matches('/')
        .to_string()
}

fn build_pools(config: &Config, store: &dyn KeyStore) -> BTreeMap<&'static str, Pool> {
    provider::PRESETS
        .iter()
        .map(|preset| {
            let settings = config.providers.get(preset.id);
            let mut keys: Vec<Key> = settings
                .into_iter()
                .flat_map(|entry| &entry.keys)
                .filter_map(|key| {
                    let secret = store.get(preset.id, &key.id).ok()?;
                    Some(Key::new(&key.id, &key.tail, Some(secret)))
                })
                .collect();
            // Google needs no key, and neither does a local server such as Ollama.
            if keys.is_empty() && (preset.id == "google" || preset.local) {
                keys.push(Key::new("keyless", "", None));
            }
            (preset.id, Pool { keys })
        })
        .collect()
}
