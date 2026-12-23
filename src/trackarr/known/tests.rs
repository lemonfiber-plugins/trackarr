use std::os::unix::fs::PermissionsExt as _;

use super::{Known, FILE};
use crate::trackarr::testing::Directory;

/// A mark in the shape Trackarr makes one: an HMAC-SHA256 in unpadded base64url.
const MARK: &str = "q9Zk3uY7oN2-Rr0_c1VbWfXyGhJtLmPsEaD4nKiQwz8";

#[tokio::test]
async fn nothing_is_recalled_until_a_mark_is_kept_and_it_is_kept_owner_only() {
    let directory = Directory::new();
    let known = Known::in_directory(directory.path());
    assert_eq!(known.recalled().await, None);
    assert!(known.remember(MARK).await);
    assert_eq!(known.recalled().await.as_deref(), Some(MARK));
    let mode = std::fs::metadata(directory.path().join(FILE))
        .map(|meta| meta.permissions().mode() & 0o777);
    assert_eq!(mode.ok(), Some(0o600));
}

#[tokio::test]
async fn a_mark_not_spelled_as_trackarr_spells_one_is_neither_kept_nor_recalled() {
    let directory = Directory::new();
    let known = Known::in_directory(directory.path());
    for unspelled in ["", "a; Path=/", "line\nbreak", &"a".repeat(129)] {
        assert!(!known.remember(unspelled).await);
        assert_eq!(known.recalled().await, None);
    }
    assert!(std::fs::write(directory.path().join(FILE), "a; b=c").is_ok());
    assert_eq!(known.recalled().await, None);
    assert!(std::fs::write(directory.path().join(FILE), [0xff_u8, 0xfe]).is_ok());
    assert_eq!(known.recalled().await, None);
}

#[tokio::test]
async fn where_nothing_can_be_kept_nothing_is_and_nothing_is_recalled() {
    let directory = Directory::new();
    let known = Known::in_directory(&directory.path().join("not there"));
    assert!(!known.remember(MARK).await);
    assert_eq!(known.recalled().await, None);
}

#[tokio::test]
async fn a_link_where_the_mark_is_kept_is_not_read_through() {
    let directory = Directory::new();
    let elsewhere = directory.path().join("elsewhere");
    assert!(std::fs::write(&elsewhere, MARK).is_ok());
    assert!(std::os::unix::fs::symlink(&elsewhere, directory.path().join(FILE)).is_ok());
    assert_eq!(Known::in_directory(directory.path()).recalled().await, None);
}
