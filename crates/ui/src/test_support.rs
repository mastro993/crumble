//! Helpers for tests that drive the window headless on fixture state: the runtime with a handle
//! for jobs, a fake server on 127.0.0.1, and reading what the views set. Keys here are made up,
//! and the Keychain is the in-memory seam, so nothing reads or writes the Mac's.

use crate::crumble::Crumble;
use chrono::{DateTime, Local, TimeZone};
use rune::{App, Env, Key, KeyEvent, Mods, Runtime};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// The moment fixtures are drawn at.
pub(crate) fn now() -> DateTime<Local> {
    match Local.with_ymd_and_hms(2026, 1, 14, 11, 7, 0).single() {
        Some(now) => now,
        None => panic!("11:07 on 2026-01-14 is not one local time"),
    }
}

/// `state`, with a handle for jobs, drawn headless.
pub(crate) fn runtime(mut state: Crumble) -> Runtime<Crumble> {
    let app = App::new(crate::scenes::spec());
    state.connect(app.handle());
    let mut runtime = app
        .with_state(state)
        .headless_runtime(crate::SIZE, Env::new(false, 1.0));
    runtime.set_wall_time(SystemTime::from(now()));
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
    runtime
}

/// A server on this Mac that logs "METHOD path" per request, nothing else, and answers
/// Anthropic's model list after `delay`, or with `status` when it isn't 200.
pub(crate) struct Fake {
    pub(crate) address: String,
    log: Arc<Mutex<Vec<String>>>,
}

impl Fake {
    pub(crate) fn start(status: u16, delay: Duration) -> Self {
        let (listener, address) = match TcpListener::bind("127.0.0.1:0") {
            Ok(listener) => match listener.local_addr() {
                Ok(address) => (listener, format!("http://{address}")),
                Err(error) => panic!("no local address: {error}"),
            },
            Err(error) => panic!("could not bind a local port: {error}"),
        };
        let log = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&log);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut head = Vec::new();
                let mut byte = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
                    head.push(byte[0]);
                }
                let head = String::from_utf8_lossy(&head).into_owned();
                let mut line = head.lines().next().unwrap_or_default().split(' ');
                let request = format!(
                    "{} {}",
                    line.next().unwrap_or(""),
                    line.next().unwrap_or("")
                );
                if let Ok(mut seen) = seen.lock() {
                    seen.push(request);
                }
                thread::sleep(delay);
                let body = if status == 200 {
                    r#"{"data":[{"id":"claude-fake-1"},{"id":"claude-fake-2"}]}"#
                } else {
                    r#"{"error":{"message":"nope"}}"#
                };
                let reply = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(reply.as_bytes());
            }
        });
        Self { address, log }
    }

    /// The requests so far, as "METHOD path".
    pub(crate) fn requests(&self) -> Vec<String> {
        self.log.lock().map(|log| log.clone()).unwrap_or_default()
    }
}

/// Steps frames, a real moment apart so the task pool's answers land, until `done` or 5 s.
pub(crate) fn settle(runtime: &mut Runtime<Crumble>, done: impl Fn(&Runtime<Crumble>) -> bool) {
    let start = Instant::now();
    while !done(runtime) && start.elapsed() < Duration::from_secs(5) {
        runtime.frame(0.05);
        thread::sleep(Duration::from_millis(10));
    }
    assert!(done(runtime), "did not settle within 5 s");
}

/// The accessibility label of the element keyed `key`.
pub(crate) fn label(runtime: &Runtime<Crumble>, key: &str) -> Option<String> {
    (runtime.accessibility_tree().nodes.iter())
        .find(|(_, node)| node.author_id() == Some(key))
        .and_then(|(_, node)| node.label().map(str::to_owned))
}

/// Whether an element keyed `key` is on screen.
pub(crate) fn has(runtime: &Runtime<Crumble>, key: &str) -> bool {
    (runtime.accessibility_tree().nodes.iter()).any(|(_, node)| node.author_id() == Some(key))
}

/// Types `text` into the focused field, as the keyboard does, not as a paste.
pub(crate) fn type_text(runtime: &mut Runtime<Crumble>, text: &str) {
    runtime.key(KeyEvent {
        key: Key::Text(text.into()),
        mods: Mods::default(),
    });
    runtime.frame(1.0 / 60.0);
}
