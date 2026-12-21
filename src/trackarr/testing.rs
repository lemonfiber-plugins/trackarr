//! What the tests share: Trackarr's Torznab capabilities in the form its v1.6.2 source
//! writes them, and Trackarr at an address of its own.

use std::sync::Arc;

use lemonfiber_ports::http::Http;

use super::Trackarr;

/// Where Trackarr answers in the tests.
pub const AT: &str = "http://trackarr-app:3000";

/// The key the tests hold, in the form Trackarr makes one.
pub const KEY: &str = "tk_00112233445566778899aabbccddeeff00112233";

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

/// Trackarr asked through `http`, holding [`KEY`].
pub fn trackarr(http: Arc<dyn Http>) -> Trackarr {
    Trackarr::new(http, AT.to_owned(), Arc::new(KEY.to_owned()))
}
