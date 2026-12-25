//! The mark Trackarr sets on a browser that signed in to an account, kept in the adapter's
//! own configuration directory. Trackarr pauses sign-ins to a name after 20 failed ones from
//! anywhere within 15 minutes, save from a browser presenting that mark
//! (`server/utils/knownDevice.ts`, `server/utils/rateLimit.ts`), so the adapter presents it
//! with each sign-in as the administrator lemonfiber registered.

use std::path::Path;

use lemonfiber_adapter_kit::shared::{Shared, SharedName};

/// The cookie Trackarr sets the mark in.
pub const COOKIE: &str = "trackarr-device";

/// The file the mark is kept in.
pub const FILE: &str = "trackarr-device";

/// The mode it is written with: the owner's alone.
pub const MODE: u32 = 0o600;

/// Why a mark is not kept that is not spelled as Trackarr spells one.
pub const UNSPELLED: &str = "Trackarr set a mark not spelled as it spells one";

/// The longest mark kept.
const LONGEST: usize = 128;

/// Where the mark is kept.
#[derive(Debug, Clone)]
pub struct Known {
    directory: Shared,
}

impl Known {
    /// Kept in the adapter's configuration directory at `configuration`.
    #[must_use]
    pub fn in_directory(configuration: &Path) -> Self {
        Self {
            directory: Shared::at(configuration),
        }
    }

    /// The mark kept, or none where none is kept, it cannot be read, or what is kept is not
    /// spelled as Trackarr spells one.
    pub async fn recalled(&self) -> Option<String> {
        let name = SharedName::new(FILE).ok()?;
        let kept = self.directory.read(&name).await.ok()??;
        String::from_utf8(kept).ok().filter(|mark| marked(mark))
    }

    /// Keep `mark` where it is spelled as Trackarr spells one.
    ///
    /// # Errors
    ///
    /// Why it was not kept, naming the file and never the mark.
    pub async fn remember(&self, mark: &str) -> Result<(), String> {
        let name = SharedName::new(FILE).or(Err(format!("{FILE} is not a file name")))?;
        if !marked(mark) {
            return Err(UNSPELLED.to_owned());
        }
        self.directory
            .write(&name, mark.as_bytes().to_vec(), MODE)
            .await
            .map_err(|why| why.to_string())
    }
}

/// Whether `mark` is spelled as Trackarr spells one, an HMAC in unpadded base64url, and
/// so is safe to carry in a cookie.
fn marked(mark: &str) -> bool {
    (1..=LONGEST).contains(&mark.len())
        && mark
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

#[cfg(test)]
mod tests;
