//! Goal: one capture of the process's logs for the tests that read them; a global subscriber can be installed once per process, so the tests of every file share it, and it keeps nothing while none of them runs.

use std::io;
use std::sync::{Arc, Mutex, Once, PoisonError, Weak};

/// What was logged, at every level, while a test held it.
pub type Logged = Mutex<Vec<u8>>;

/// The buffer that takes what is logged, there for as long as a test holds it.
struct Capture(Mutex<Weak<Logged>>);

impl Capture {
    /// The buffer the tests that run now share.
    fn hold(&self) -> Arc<Logged> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.upgrade().unwrap_or_else(|| {
            let buffer = Arc::default();
            *held = Arc::downgrade(&buffer);
            buffer
        })
    }

    /// Adds `bytes` to the buffer, if a test holds it.
    fn add(&self, bytes: &[u8]) {
        let held = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .upgrade();
        if let Some(buffer) = held {
            let mut logged = buffer.lock().unwrap_or_else(PoisonError::into_inner);
            logged.extend_from_slice(bytes);
        }
    }
}

static CAPTURE: Capture = Capture(Mutex::new(Weak::new()));

/// Hands the lines of the subscriber to `CAPTURE`.
struct Lines;

impl io::Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        CAPTURE.add(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Captures the process's logs for as long as the returned buffer is held; tests read it for their own ids and secrets, which no other test shares.
#[must_use = "nothing is captured once no test holds the buffer"]
pub fn capture_logs() -> Arc<Logged> {
    static INSTALLED: Once = Once::new();
    let held = CAPTURE.hold();
    INSTALLED.call_once(|| {
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_ansi(false)
            .with_writer(|| Lines)
            .finish();
        tracing::subscriber::set_global_default(subscriber).expect("one subscriber per process");
    });
    held
}

#[test]
fn what_is_logged_is_kept_only_while_a_test_holds_it() {
    let capture = Capture(Mutex::default());
    capture.add(b"before ");
    let (first, second) = (capture.hold(), capture.hold());
    capture.add(b"both ");
    drop(first);
    capture.add(b"one ");
    assert_eq!(*second.lock().unwrap(), b"both one ");
    let gone = Arc::downgrade(&second);
    drop(second);
    capture.add(b"nobody ");
    assert!(gone.upgrade().is_none());
    assert!(capture.hold().lock().unwrap().is_empty());
}
