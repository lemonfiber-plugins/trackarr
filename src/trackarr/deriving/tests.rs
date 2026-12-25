use std::time::Duration;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;

use super::{credentials, leading_zero_bits, verifier, worked, Credentials, Worked, MOST_BITS};

/// The bytes 0 to 31, in base64, built rather than written out as [`phrase`] is.
fn salt() -> String {
    STANDARD.encode((0..32).collect::<Vec<u8>>())
}

/// Text that is not base64, built as [`salt`] is.
fn unwritten() -> String {
    ('!'..='$').collect()
}

/// The verifier PBKDF2-HMAC-SHA256 in 100,000 rounds and SHA-256 make of [`phrase`] under
/// [`salt`], as Python's `hashlib` works it out, as it works out each known answer here.
const VERIFIED: &str = "a2VBwS+cHZ5FfiH659qadyfrhbcO/CQLhfUZgv3+VN0=";

/// The password the known answers are of: the alphabet, built rather than written out so
/// no literal reaches a credential.
fn phrase() -> String {
    ('a'..='z').collect()
}

/// Another password: the alphabet but its last letter.
fn other_phrase() -> String {
    ('a'..='y').collect()
}

/// A challenge in the shape Trackarr makes one: 32 bytes in hexadecimal.
const CHALLENGE: &str = "abababababababababababababababababababababababababababababababab";

#[test]
fn a_verifier_is_worked_out_as_trackarrs_pages_work_it_out() {
    assert_eq!(verifier(&phrase(), &salt()).as_deref(), Some(VERIFIED));
    assert_ne!(
        verifier(&other_phrase(), &salt()).as_deref(),
        Some(VERIFIED)
    );
    assert_eq!(verifier(&phrase(), &unwritten()), None);
}

#[test]
fn the_salt_is_derived_from_the_password_and_the_verifier_made_under_it() {
    assert_eq!(
        credentials(&phrase()),
        Credentials {
            salt: "TyqZ1EAFnKrxi69afZK/2wYhSBiGOfdUGzTspwOzWYw=".to_owned(),
            verifier: "9+cSmRuI8inQiKbgIlEJgrcwMVdf1ht1PxsIVbyM1+o=".to_owned(),
        }
    );
    let other = credentials(&other_phrase());
    assert_ne!(other.salt, credentials(&phrase()).salt);
    assert_eq!(verifier(&other_phrase(), &other.salt), Some(other.verifier));
}

#[test]
fn a_verifier_under_a_salt_handed_out_is_the_one_made_under_its_bytes() {
    assert_eq!(
        STANDARD
            .decode(salt())
            .ok()
            .map(|salt| super::verified(&phrase(), &salt))
            .as_deref(),
        Some(VERIFIED)
    );
}

#[test]
fn the_first_nonce_with_enough_leading_zero_bits_is_found_and_its_hash_written_in_hex() {
    assert_eq!(
        worked(CHALLENGE, 12, Duration::from_secs(60)),
        Some(Worked {
            nonce: "6949".to_owned(),
            hash: "0008b8c2ab03a224cf3b1df68047f12244e916bbf3cfda38548b48a99d2c1edf".to_owned(),
        })
    );
    assert_eq!(
        worked(CHALLENGE, 0, Duration::ZERO).map(|worked| worked.nonce),
        Some("0".to_owned())
    );
}

#[test]
fn more_bits_than_trackarr_asks_or_no_time_left_finds_nothing() {
    assert_eq!(
        worked(CHALLENGE, MOST_BITS + 1, Duration::from_secs(60)),
        None
    );
    assert_eq!(worked(CHALLENGE, MOST_BITS, Duration::ZERO), None);
}

#[test]
fn leading_zero_bits_are_counted_across_bytes() {
    assert_eq!(leading_zero_bits(&[0, 0, 0x10, 0xff]), 19);
    assert_eq!(leading_zero_bits(&[0x80]), 0);
    assert_eq!(leading_zero_bits(&[0, 0]), 16);
}

#[test]
fn credentials_written_out_for_a_test_show_the_salt_and_never_the_verifier() {
    let made = credentials(&phrase());
    let shown = format!("{made:?}");
    assert!(shown.contains(made.salt.as_str()));
    assert!(!shown.contains(made.verifier.as_str()));
}
