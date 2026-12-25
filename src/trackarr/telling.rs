//! Where the adapter says what went wrong beside an answer: a step it could not take that
//! fails no call, so no answer carries it. A line names what failed and why and never a
//! credential, a mark or a session.

/// Where a line is told.
pub trait Telling: Send + Sync {
    /// Tell `line`.
    fn tell(&self, line: &str);
}

/// The adapter's log: its standard error, each line under its own name.
pub struct Stderr;

impl Telling for Stderr {
    fn tell(&self, line: &str) {
        eprintln!("trackarr-adapter: {line}");
    }
}

#[cfg(test)]
mod tests;
