//! What Trackarr's own pages work out before they send an account's credentials: the salt
//! and the verifier its sign-up and sign-in take in place of the password, and the proof of
//! work its sign-up asks for. The verifier and the proof are worked out as Trackarr's v1.6.2
//! source does, `app/utils/crypto.ts` and `shared/utils/pow.ts`. Trackarr's pages make the
//! salt at random; the adapter derives it from the password, so the salt Trackarr answers
//! for a name tells whether the account under it was registered with that password before
//! any sign-in is sent.

use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use ring::digest::{Context, SHA256};

/// How many rounds of PBKDF2 Trackarr's pages derive a verifier with.
const ROUNDS: u32 = 100_000;

/// How many bytes a salt Trackarr's sign-up makes holds.
const SALT_BYTES: usize = 32;

/// How many bytes the key PBKDF2 derives holds.
const DERIVED_BYTES: usize = 32;

/// The most leading zero bits Trackarr asks a proof of work for.
pub const MOST_BITS: u32 = 32;

/// How many nonces are tried between two looks at the clock.
const BETWEEN_LOOKS: u64 = 1 << 16;

/// How many rounds of PBKDF2 Trackarr's pages derive a verifier with, as the count PBKDF2
/// takes.
const ROUNDS_COUNTED: NonZeroU32 = match NonZeroU32::new(ROUNDS) {
    Some(rounds) => rounds,
    None => NonZeroU32::MIN,
};

/// What a salt is derived under, beside the password.
const SALTED_UNDER: &[u8] = b"lemonfiber:trackarr:salt";

/// The salt and the verifier an account is registered with and signed in to, each written
/// in base64.
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    /// The salt: [`SALT_BYTES`] bytes PBKDF2-HMAC-SHA256 derives from the password under
    /// [`SALTED_UNDER`] in [`ROUNDS`] rounds.
    pub salt: String,
    /// The verifier the password amounts to under that salt.
    pub verifier: String,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("salt", &self.salt)
            .finish_non_exhaustive()
    }
}

/// The salt and the verifier `password` is registered with and signed in to.
#[must_use]
pub fn credentials(password: &str) -> Credentials {
    let mut salt = [0_u8; SALT_BYTES];
    ring::pbkdf2::derive(
        ring::pbkdf2::PBKDF2_HMAC_SHA256,
        ROUNDS_COUNTED,
        SALTED_UNDER,
        password.as_bytes(),
        &mut salt,
    );
    Credentials {
        salt: STANDARD.encode(salt),
        verifier: verified(password, &salt),
    }
}

/// The verifier `password` amounts to under `salt`, written in base64: SHA-256 of the key
/// PBKDF2-HMAC-SHA256 derives from them in [`ROUNDS`] rounds.
#[must_use]
pub fn verified(password: &str, salt: &[u8]) -> String {
    let mut derived = [0_u8; DERIVED_BYTES];
    ring::pbkdf2::derive(
        ring::pbkdf2::PBKDF2_HMAC_SHA256,
        ROUNDS_COUNTED,
        salt,
        password.as_bytes(),
        &mut derived,
    );
    STANDARD.encode(ring::digest::digest(&SHA256, &derived))
}

/// The verifier `password` amounts to under `salt`, a salt written in base64 as Trackarr
/// hands one out; none where `salt` is not base64.
#[must_use]
pub fn verifier(password: &str, salt: &str) -> Option<String> {
    STANDARD
        .decode(salt)
        .ok()
        .map(|salt| verified(password, &salt))
}

/// A proof of work Trackarr's sign-up takes: a nonce, and the SHA-256 of `challenge:nonce`
/// written in lowercase hexadecimal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worked {
    /// The nonce, as the decimal number it is sent as.
    pub nonce: String,
    /// The SHA-256 of `challenge:nonce`, in lowercase hexadecimal.
    pub hash: String,
}

/// The first nonce whose SHA-256 of `challenge:nonce` begins with `bits` zero bits, found
/// within `within`; none where `bits` is above [`MOST_BITS`] or none is found in time.
#[must_use]
pub fn worked(challenge: &str, bits: u32, within: Duration) -> Option<Worked> {
    if bits > MOST_BITS {
        return None;
    }
    let started = Instant::now();
    let mut prefixed = Context::new(&SHA256);
    prefixed.update(challenge.as_bytes());
    prefixed.update(b":");
    let mut nonce: u64 = 0;
    loop {
        let mut hashing = prefixed.clone();
        let written = nonce.to_string();
        hashing.update(written.as_bytes());
        let hash = hashing.finish();
        if leading_zero_bits(hash.as_ref()) >= bits {
            return Some(Worked {
                nonce: written,
                hash: hex(hash.as_ref()),
            });
        }
        nonce += 1;
        if nonce.is_multiple_of(BETWEEN_LOOKS) && started.elapsed() >= within {
            return None;
        }
    }
}

/// How many zero bits `bytes` begins with.
#[must_use]
pub fn leading_zero_bits(bytes: &[u8]) -> u32 {
    let mut bits = 0;
    for byte in bytes {
        if *byte != 0 {
            return bits + byte.leading_zeros();
        }
        bits += 8;
    }
    bits
}

/// The digits of lowercase hexadecimal.
const DIGITS: &[u8; 16] = b"0123456789abcdef";

/// `bytes` in lowercase hexadecimal.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|byte| {
            [
                DIGITS.get(usize::from(byte >> 4)),
                DIGITS.get(usize::from(byte & 0x0f)),
            ]
        })
        .flatten()
        .map(|digit| char::from(*digit))
        .collect()
}

#[cfg(test)]
mod tests;
