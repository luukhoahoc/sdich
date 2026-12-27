//! Several keys for one provider. A key that hits a limit rests while the next one works.

use std::time::{Duration, Instant};

use serde::Serialize;

use crate::translator::Reason;

pub const DEFAULT_REST: Duration = Duration::from_secs(60);

#[derive(Clone)]
pub struct Key {
    pub id: String,
    pub tail: String,
    /// `None` for a provider that needs no key.
    pub secret: Option<String>,
    resting_until: Option<Instant>,
    rejected: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum KeyState {
    Ready,
    Resting { seconds: u64 },
    Invalid { status: u16 },
}

impl Key {
    pub fn new(id: &str, tail: &str, secret: Option<String>) -> Self {
        Self {
            id: id.into(),
            tail: tail.into(),
            secret,
            resting_until: None,
            rejected: None,
        }
    }

    pub fn state(&self, now: Instant) -> KeyState {
        if let Some(status) = self.rejected {
            return KeyState::Invalid { status };
        }
        match self.resting_until {
            Some(until) if until > now => KeyState::Resting {
                seconds: (until - now).as_secs_f64().ceil() as u64,
            },
            _ => KeyState::Ready,
        }
    }
}

#[derive(Clone, Default)]
pub struct Pool {
    pub keys: Vec<Key>,
    /// The service itself did not answer, so no key would help before this moment.
    down_until: Option<Instant>,
}

impl Pool {
    pub fn new(keys: Vec<Key>) -> Self {
        Self {
            keys,
            down_until: None,
        }
    }

    /// Seconds until a service that did not answer is asked again.
    pub fn down(&self, now: Instant) -> Option<u64> {
        let left = self.down_until?.checked_duration_since(now)?;
        (!left.is_zero()).then(|| left.as_secs_f64().ceil() as u64)
    }

    pub fn set_down(&mut self, now: Instant) {
        self.down_until = Some(now + DEFAULT_REST);
    }

    pub fn set_up(&mut self) {
        self.down_until = None;
    }

    /// Ends every rest. Rejected keys stay rejected.
    pub fn wake(&mut self) {
        self.down_until = None;
        for key in &mut self.keys {
            key.resting_until = None;
        }
    }

    /// Takes over the rests of the pool this one replaces.
    pub fn inherit(&mut self, old: &Self) {
        self.down_until = old.down_until;
        for key in &mut self.keys {
            let same = old
                .keys
                .iter()
                .find(|known| known.id == key.id && known.secret == key.secret);
            key.resting_until = same.and_then(|known| known.resting_until);
        }
    }

    /// The first usable key. Staying on one key keeps the others fresh for when it is limited.
    pub fn pick(&self, now: Instant) -> Option<Key> {
        self.keys
            .iter()
            .find(|key| key.state(now) == KeyState::Ready)
            .cloned()
    }

    pub fn rest(&mut self, id: &str, retry_after: Option<Duration>, now: Instant) {
        if let Some(key) = self.keys.iter_mut().find(|key| key.id == id) {
            key.resting_until = Some(now + retry_after.unwrap_or(DEFAULT_REST));
        }
    }

    pub fn reject(&mut self, id: &str, status: u16) {
        if let Some(key) = self.keys.iter_mut().find(|key| key.id == id) {
            key.rejected = Some(status);
        }
    }

    /// The key passed a test, so whatever stopped it is over.
    pub fn accept(&mut self, id: &str) {
        if let Some(key) = self.keys.iter_mut().find(|key| key.id == id) {
            key.rejected = None;
            key.resting_until = None;
        }
    }

    /// Why no key can be used right now.
    pub fn exhausted(&self, now: Instant) -> Reason {
        if self.keys.is_empty() {
            return Reason::NoKey;
        }
        let resting = self
            .keys
            .iter()
            .filter_map(|key| match key.state(now) {
                KeyState::Resting { seconds } => Some(seconds),
                _ => None,
            })
            .min();
        match resting {
            Some(seconds) => Reason::Limited { seconds },
            None => Reason::InvalidKeys,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_rests_a_key_for_retry_after_or_sixty_seconds() {
        let now = Instant::now();
        let mut pool = Pool::new(vec![
            Key::new("k1", "aaaa", Some("a".into())),
            Key::new("k2", "bbbb", Some("b".into())),
        ]);
        pool.rest("k1", Some(Duration::from_secs(5)), now);
        assert_eq!(pool.pick(now).unwrap().id, "k2");
        assert_eq!(pool.pick(now + Duration::from_secs(6)).unwrap().id, "k1");
        pool.rest("k2", None, now);
        assert_eq!(pool.keys[1].state(now), KeyState::Resting { seconds: 60 });
        assert!(pool.pick(now).is_none());
        assert_eq!(pool.exhausted(now), Reason::Limited { seconds: 5 });
        pool.reject("k1", 401);
        pool.reject("k2", 401);
        assert_eq!(pool.exhausted(now), Reason::InvalidKeys);
        pool.accept("k1");
        assert_eq!(pool.pick(now).unwrap().id, "k1");
    }

    #[test]
    fn a_silent_service_rests_and_a_new_pool_takes_that_over() {
        let now = Instant::now();
        let key = || Key::new("k1", "aaaa", Some("a".into()));
        let mut pool = Pool::new(vec![key()]);
        pool.set_down(now);
        pool.rest("k1", None, now);
        let mut reloaded = Pool::new(vec![key(), Key::new("k2", "bbbb", Some("b".into()))]);
        reloaded.inherit(&pool);
        assert_eq!(reloaded.down(now), Some(60));
        assert_eq!(reloaded.down(now + DEFAULT_REST), None);
        assert_eq!(reloaded.pick(now).unwrap().id, "k2");
        reloaded.wake();
        assert_eq!(reloaded.down(now), None);
        assert_eq!(reloaded.pick(now).unwrap().id, "k1");
    }
}
