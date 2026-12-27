//! The Unix socket the command line talks to.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, Result};
use sdich_core::ipc::{Request, Response, UnixListener, UnixStream};

pub type Call = (Request, mpsc::Sender<Response>);

pub struct Server {
    listener: UnixListener,
    /// Held for the life of the process, so two daemons can never run at once.
    _lock: File,
}

fn lock_path(socket: &Path) -> PathBuf {
    socket.with_extension("lock")
}

impl Server {
    /// `None` when another daemon already runs.
    pub fn bind(socket: &Path) -> Result<Option<Self>> {
        if let Some(dir) = socket.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let lock = File::create(lock_path(socket)).context("cannot create the lock file")?;
        if lock.try_lock().is_err() {
            return Ok(None);
        }
        // With the lock held, a socket file can only be a leftover of a crashed daemon.
        let _ = std::fs::remove_file(socket);
        let listener = UnixListener::bind(socket).context("cannot open the socket")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(socket, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(Some(Self {
            listener,
            _lock: lock,
        }))
    }

    pub fn listen(self, calls: async_channel::Sender<Call>) {
        std::thread::spawn(move || {
            for stream in self.listener.incoming().flatten() {
                let calls = calls.clone();
                std::thread::spawn(move || {
                    let _ = answer(stream, &calls);
                });
            }
        });
    }
}

fn answer(mut stream: UnixStream, calls: &async_channel::Sender<Call>) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut line = String::new();
    BufReader::new(stream.try_clone()?.take(4096)).read_line(&mut line)?;
    let response = match serde_json::from_str(&line) {
        Ok(request) => {
            let (sender, receiver) = mpsc::channel();
            calls.send_blocking((request, sender))?;
            receiver.recv()?
        }
        Err(_) => Response {
            ok: false,
            data: "unknown command".into(),
        },
    };
    writeln!(stream, "{}", serde_json::to_string(&response)?)?;
    Ok(())
}
