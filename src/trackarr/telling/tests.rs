use super::{Stderr, Telling as _};

#[test]
fn a_line_is_told_to_the_adapters_log() {
    Stderr.tell("a line the test tells");
}
