//! Tells when the selected text changes. It never reads the text.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::Change;

/// A new watcher reports the selection that is already there. That one is old.
const OLD_NEWS: Duration = Duration::from_millis(500);
/// A watcher that lived this long was healthy, so the next one starts soon.
const HEALTHY: Duration = Duration::from_secs(10);
const SHORTEST_PAUSE: Duration = Duration::from_secs(1);
const LONGEST_PAUSE: Duration = Duration::from_secs(60);

#[derive(Default)]
struct State {
    stopped: bool,
    child: Option<Child>,
}

/// Watches until it is dropped.
pub struct Watcher(Arc<Mutex<State>>);

impl Drop for Watcher {
    fn drop(&mut self) {
        let mut state = self.0.lock().unwrap();
        state.stopped = true;
        if let Some(child) = &mut state.child {
            let _ = child.kill();
        }
    }
}

/// Calls `changed` after every change. A password manager marks its text as sensitive, and that
/// counts as no text.
pub fn start(changed: impl Fn(Change) + Send + 'static) -> Watcher {
    let state = Arc::new(Mutex::new(State::default()));
    let shared = state.clone();
    // The kernel ends the child together with this thread, so it cannot outlive a crash.
    std::thread::spawn(move || {
        let mut pause = SHORTEST_PAUSE;
        loop {
            let started = Instant::now();
            // A failed start is tried again too, so an installed program works without a restart.
            if let Some(output) = spawn(&shared) {
                for line in BufReader::new(output).lines().map_while(Result::ok) {
                    if started.elapsed() > OLD_NEWS {
                        changed(match line.as_str() {
                            "data" => Change::Selected { over_text: false },
                            _ => Change::Gone,
                        });
                    }
                }
            }
            {
                let mut state = shared.lock().unwrap();
                if let Some(mut child) = state.child.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                if state.stopped {
                    return;
                }
            }
            pause = if started.elapsed() > HEALTHY {
                SHORTEST_PAUSE
            } else {
                (pause * 2).min(LONGEST_PAUSE)
            };
            std::thread::sleep(pause);
        }
    });
    Watcher(state)
}

/// `None` when the watcher was stopped or a program is missing.
fn spawn(shared: &Mutex<State>) -> Option<std::process::ChildStdout> {
    let mut state = shared.lock().unwrap();
    if state.stopped {
        return None;
    }
    let mut child = Command::new("setpriv")
        .args(["--pdeathsig", "KILL", "wl-paste", "--primary", "--watch"])
        // The text arrives on standard input. Reading it to the end keeps the other app happy.
        .args(["sh", "-c", "echo \"$CLIPBOARD_STATE\"; exec cat >/dev/null"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let output = child.stdout.take();
    state.child = Some(child);
    output
}
