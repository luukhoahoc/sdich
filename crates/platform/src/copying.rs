//! Copies the selected text of another app and gives the clipboard its old content back, also when
//! the app copies late.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::Result;

const STEP: Duration = Duration::from_millis(5);
const FILL_TIME: Duration = Duration::from_millis(300);

pub struct Times {
    /// How long the user waits for the text.
    pub answer: Duration,
    /// How long the clipboard is watched after that.
    pub late: Duration,
}

#[cfg(any(windows, target_os = "macos"))]
pub const TIMES: Times = Times {
    answer: Duration::from_millis(1500),
    late: Duration::from_secs(10),
};

/// The app in front and the clipboard.
pub trait Source: Send + 'static {
    type Saved: Send;
    /// Goes up with every change of the clipboard.
    fn version(&self) -> i64;
    /// Reads the text and gives the clipboard its old content back, in one step, because something
    /// that is copied in between would be lost. None when there is no text, or when it must be from
    /// the app and is not. The clipboard is then as it was.
    fn exchange(&self, saved: &Self::Saved, only_from_app: bool) -> Result<Option<String>>;
    fn save(&self) -> Result<Self::Saved>;
    fn restore(&self, saved: &Self::Saved) -> Result<()>;
    fn press_copy(&self) -> Result<()>;
    /// Whether the content can be from the app that was asked to copy.
    fn is_from_app(&self) -> bool;
    /// Whether the user presses a mouse button or a key that can copy something.
    fn user_can_copy(&self) -> bool;
}

/// A thread that waits for apps that did not answer in time.
pub struct Watch {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<usize>,
}

impl Watch {
    fn start<S: Source>(
        source: S,
        saved: S::Saved,
        version: i64,
        owed: usize,
        time: Duration,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = std::thread::spawn(move || {
            wait_for_late(&source, &saved, version, owed, time, &stopped)
        });
        Self { stop, thread }
    }

    /// Ends the thread and tells how many answers are still missing.
    fn stop(self) -> usize {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.join().unwrap_or(0)
    }
}

/// Gives the clipboard its old content back after each late answer. Gives up at the first sign that
/// a change can be from the user, because losing that would be worse.
fn wait_for_late<S: Source>(
    source: &S,
    saved: &S::Saved,
    mut version: i64,
    mut owed: usize,
    time: Duration,
    stop: &AtomicBool,
) -> usize {
    let deadline = Instant::now() + time;
    while owed > 0 && Instant::now() < deadline {
        // Read before the look at the clipboard, so that a change just before the end counts.
        let stops = stop.load(Ordering::Relaxed);
        if source.user_can_copy() {
            return 0;
        }
        if source.version() != version {
            // Some apps empty the clipboard first and fill it a moment later. When no text comes, it
            // was emptied on purpose, by a password manager for example.
            let filled = Instant::now() + FILL_TIME;
            while !matches!(source.exchange(saved, true), Ok(Some(_))) {
                if !source.is_from_app() || source.user_can_copy() || Instant::now() > filled {
                    return 0;
                }
                std::thread::sleep(STEP);
            }
            version = source.version();
            owed -= 1;
        }
        if stops {
            return owed;
        }
        std::thread::sleep(STEP);
    }
    0
}

/// The selected text, or None when the app does not copy in time. `watch` belongs to the clipboard,
/// so there must be only one.
pub fn copy<S: Source>(
    source: S,
    times: &Times,
    watch: &Mutex<Option<Watch>>,
) -> Result<Option<String>> {
    let mut watch = watch.lock().unwrap_or_else(PoisonError::into_inner);
    let mut owed = watch.take().map_or(0, Watch::stop);
    let saved = source.save()?;
    let mut version = source.version();
    source.press_copy()?;
    let deadline = Instant::now() + times.answer;
    while source.version() == version && Instant::now() < deadline {
        std::thread::sleep(STEP);
    }
    let text = if source.version() == version {
        owed += 1;
        None
    } else {
        let mut text = source.exchange(&saved, false);
        while !matches!(text, Ok(Some(_))) && Instant::now() < deadline {
            std::thread::sleep(STEP);
            text = source.exchange(&saved, false);
        }
        // A picture was copied, for example.
        if !matches!(text, Ok(Some(_))) {
            source.restore(&saved)?;
        }
        let text = text?;
        version = source.version();
        text
    };
    if owed > 0 {
        *watch = Some(Watch::start(source, saved, version, owed, times.late));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT: Times = Times {
        answer: Duration::from_millis(400),
        late: Duration::from_millis(2400),
    };

    #[derive(Default)]
    struct State {
        version: i64,
        text: Option<String>,
        /// How long the app takes for each press, the last one first.
        delays: Vec<Option<u64>>,
        from_other: bool,
        user_acts: bool,
    }

    #[derive(Clone, Default)]
    struct Fake(Arc<Mutex<State>>);

    impl Fake {
        fn new(delays: &[Option<u64>]) -> Self {
            let fake = Self::default();
            fake.0.lock().unwrap().delays = delays.iter().rev().copied().collect();
            fake.put(Some("old"));
            fake
        }

        fn put(&self, text: Option<&str>) {
            let mut state = self.0.lock().unwrap();
            state.version += 1;
            state.text = text.map(str::to_string);
        }

        fn now(&self) -> Option<String> {
            self.0.lock().unwrap().text.clone()
        }
    }

    impl Source for Fake {
        type Saved = Option<String>;

        fn version(&self) -> i64 {
            self.0.lock().unwrap().version
        }

        fn exchange(&self, saved: &Option<String>, only_from_app: bool) -> Result<Option<String>> {
            let mut state = self.0.lock().unwrap();
            if state.text.is_none() || only_from_app && state.from_other {
                return Ok(None);
            }
            state.version += 1;
            Ok(std::mem::replace(&mut state.text, saved.clone()))
        }

        fn save(&self) -> Result<Option<String>> {
            Ok(self.now())
        }

        fn restore(&self, saved: &Option<String>) -> Result<()> {
            self.put(saved.as_deref());
            Ok(())
        }

        fn press_copy(&self) -> Result<()> {
            if let Some(delay) = self.0.lock().unwrap().delays.pop().flatten() {
                let app = self.clone();
                std::thread::spawn(move || {
                    wait(delay);
                    app.put(Some("selected"));
                });
            }
            Ok(())
        }

        fn is_from_app(&self) -> bool {
            !self.0.lock().unwrap().from_other
        }

        fn user_can_copy(&self) -> bool {
            self.0.lock().unwrap().user_acts
        }
    }

    fn wait(milliseconds: u64) {
        std::thread::sleep(Duration::from_millis(milliseconds));
    }

    #[test]
    fn a_fast_app_is_read_and_the_clipboard_comes_back() {
        let (app, watch) = (Fake::new(&[Some(80)]), Mutex::new(None));
        let text = copy(app.clone(), &SHORT, &watch).unwrap();
        assert_eq!(text.as_deref(), Some("selected"));
        assert_eq!(app.now().as_deref(), Some("old"));
        assert!(watch.lock().unwrap().is_none());
    }

    #[test]
    fn a_late_answer_does_not_stay_in_the_clipboard() {
        let (app, watch) = (Fake::new(&[Some(1000)]), Mutex::new(None));
        assert_eq!(copy(app.clone(), &SHORT, &watch).unwrap(), None);
        wait(1200);
        assert_eq!(app.now().as_deref(), Some("old"));
        assert_eq!(app.version(), 3, "the app did copy");
    }

    /// The first answer comes while the second is awaited, and the second one after that.
    #[test]
    fn two_answers_can_be_late() {
        let (app, watch) = (Fake::new(&[Some(800), Some(1000)]), Mutex::new(None));
        assert_eq!(copy(app.clone(), &SHORT, &watch).unwrap(), None);
        wait(200);
        let text = copy(app.clone(), &SHORT, &watch).unwrap();
        assert_eq!(text.as_deref(), Some("selected"));
        wait(1600);
        assert_eq!(app.version(), 5, "both copies and both returns");
        assert_eq!(app.now().as_deref(), Some("old"));
    }

    #[test]
    fn what_the_user_copies_stays() {
        let (app, watch) = (Fake::new(&[None]), Mutex::new(None));
        assert_eq!(copy(app.clone(), &SHORT, &watch).unwrap(), None);
        app.0.lock().unwrap().user_acts = true;
        wait(120);
        app.put(Some("from the user"));
        app.0.lock().unwrap().user_acts = false;
        wait(400);
        assert_eq!(app.now().as_deref(), Some("from the user"));
    }

    #[test]
    fn what_another_program_does_stays() {
        for text in [Some("from another program"), None] {
            let (app, watch) = (Fake::new(&[None]), Mutex::new(None));
            assert_eq!(copy(app.clone(), &SHORT, &watch).unwrap(), None);
            app.0.lock().unwrap().from_other = text.is_some();
            app.put(text);
            wait(1600);
            assert_eq!(app.now().as_deref(), text);
        }
    }

    /// The app empties the clipboard, and another program fills it before the app does.
    #[test]
    fn a_copy_in_the_middle_of_a_late_answer_stays() {
        let (app, watch) = (Fake::new(&[None]), Mutex::new(None));
        assert_eq!(copy(app.clone(), &SHORT, &watch).unwrap(), None);
        app.put(None);
        wait(200);
        app.0.lock().unwrap().from_other = true;
        app.put(Some("from another program"));
        wait(1600);
        assert_eq!(app.now().as_deref(), Some("from another program"));
    }

    #[test]
    fn the_watch_ends() {
        let (app, watch) = (Fake::new(&[None]), Mutex::new(None));
        assert_eq!(copy(app.clone(), &SHORT, &watch).unwrap(), None);
        wait(3000);
        app.put(Some("much later"));
        wait(200);
        assert_eq!(app.now().as_deref(), Some("much later"));
        assert!(watch.lock().unwrap().as_ref().unwrap().thread.is_finished());
    }
}
