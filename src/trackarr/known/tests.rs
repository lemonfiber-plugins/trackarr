use std::os::unix::fs::PermissionsExt as _;

use super::{Known, FILE, UNSPELLED};
use crate::trackarr::testing::Directory;

/// A mark in the shape Trackarr makes one: an HMAC-SHA256 in unpadded base64url.
const MARK: &str = "q9Zk3uY7oN2-Rr0_c1VbWfXyGhJtLmPsEaD4nKiQwz8";

#[tokio::test]
async fn nothing_is_recalled_until_a_mark_is_kept_and_it_is_kept_owner_only() {
    let directory = Directory::new();
    let known = Known::in_directory(directory.path());
    assert!(known.recalled().await.is_none());
    assert!(known.remember(MARK).await.is_ok());
    assert!(known.recalled().await.is_some_and(|mark| mark == MARK));
    let mode = std::fs::metadata(directory.path().join(FILE))
        .map(|meta| meta.permissions().mode() & 0o777);
    assert_eq!(mode.ok(), Some(0o600));
}

#[tokio::test]
async fn a_mark_not_spelled_as_trackarr_spells_one_is_neither_kept_nor_recalled() {
    let directory = Directory::new();
    let known = Known::in_directory(directory.path());
    for unspelled in ["", "a; Path=/", "line\nbreak", &"a".repeat(129)] {
        assert_eq!(
            known.remember(unspelled).await.err().as_deref(),
            Some(UNSPELLED)
        );
        assert!(known.recalled().await.is_none());
    }
    assert!(std::fs::write(directory.path().join(FILE), "a; b=c").is_ok());
    assert!(known.recalled().await.is_none());
    assert!(std::fs::write(directory.path().join(FILE), [0xff_u8, 0xfe]).is_ok());
    assert!(known.recalled().await.is_none());
}

#[tokio::test]
async fn where_nothing_can_be_kept_nothing_is_and_nothing_is_recalled() {
    let directory = Directory::new();
    let known = Known::in_directory(&directory.path().join("not there"));
    let why = known.remember(MARK).await.err().unwrap_or_default();
    assert!(why.contains(FILE) || why.contains("not there"));
    assert!(!why.contains(MARK));
    assert!(known.recalled().await.is_none());
}

#[tokio::test]
async fn a_link_where_the_mark_is_kept_is_not_read_through() {
    let directory = Directory::new();
    let elsewhere = directory.path().join("elsewhere");
    assert!(std::fs::write(&elsewhere, MARK).is_ok());
    assert!(std::os::unix::fs::symlink(&elsewhere, directory.path().join(FILE)).is_ok());
    assert!(Known::in_directory(directory.path())
        .recalled()
        .await
        .is_none());
}
