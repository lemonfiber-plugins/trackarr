//! What the tests share: Trackarr's Torznab capabilities in the form its v1.6.2 source
//! writes them, Trackarr at an address of its own, and Trackarr standing in for itself.

pub mod standing;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use lemonfiber_ports::http::Http;

use super::known::Known;
use super::telling::Telling;
use super::Trackarr;

/// Where Trackarr answers in the tests.
pub const AT: &str = "http://trackarr:3000";

/// The password the tests hold for the administrator, built rather than written out so no
/// literal reaches a credential.
pub static PASSWORD: LazyLock<String> = LazyLock::new(|| ('a'..='p').chain('a'..='p').collect());

/// The panic password the tests hold, built as [`PASSWORD`] is.
pub static PANIC: LazyLock<String> = LazyLock::new(|| ('a'..='z').rev().collect());

/// The password somebody else registered with, built as [`PASSWORD`] is.
pub static THEIRS: LazyLock<String> = LazyLock::new(|| ('k'..='z').collect());

/// Serving films and television.
pub const SERVING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<caps>
  <server version="1.0" title="Trackarr"/>
  <limits max="100" default="25"/>
  <registration available="no" open="no"/>

  <searching>
    <search available="yes" supportedParams="q"/>
    <tv-search available="yes" supportedParams="q,season,ep,tvdbid,imdbid,tmdbid"/>
    <movie-search available="yes" supportedParams="q,imdbid,tmdbid"/>
    <audio-search available="no"/>
    <book-search available="no"/>
  </searching>

  <categories>
    <category id="2000" name="Movies"></category>
    <category id="5000" name="TV"></category>
  </categories>
</caps>"#;

/// Serving no category.
pub const SERVING_NONE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<caps>
  <server version="1.0" title="Trackarr"/>
  <categories>

  </categories>
</caps>"#;

/// With its Torznab API turned off by an administrator.
pub const TURNED_OFF: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<error code="900" description="Torznab API is currently disabled"/>"#;

/// Trackarr asked through `http`, holding [`PASSWORD`] and [`PANIC`] and a directory that
/// is not there, so no mark is kept.
pub fn trackarr(http: Arc<dyn Http>) -> Trackarr {
    keeping(
        http,
        &std::env::temp_dir().join("trackarr-adapter-keeps-no-mark"),
        Heard::new(),
    )
}

/// Trackarr asked through `http`, holding [`PASSWORD`] and [`PANIC`], keeping its mark in
/// `directory` and telling `heard`.
pub fn keeping(http: Arc<dyn Http>, directory: &Path, heard: Arc<Heard>) -> Trackarr {
    Trackarr::new(
        http,
        AT.to_owned(),
        Arc::new(PASSWORD.as_str().to_owned()),
        Arc::new(PANIC.as_str().to_owned()),
        Known::in_directory(directory),
        heard,
    )
}

/// Every line the adapter told, in order.
#[derive(Default)]
pub struct Heard(Mutex<Vec<String>>);

impl Heard {
    /// None heard yet.
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// The lines told.
    pub fn lines(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Telling for Heard {
    fn tell(&self, line: &str) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(line.to_owned());
    }
}

/// A directory of its own for one test, gone when it is dropped.
pub struct Directory(PathBuf);

static MADE: AtomicUsize = AtomicUsize::new(0);

impl Directory {
    /// A new, empty one.
    pub fn new() -> Self {
        let made = MADE.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("trackarr-adapter-{}-{made}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        assert!(std::fs::create_dir_all(&path).is_ok());
        Self(path)
    }

    /// Where it is.
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
