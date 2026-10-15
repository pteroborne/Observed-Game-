//! A crash leaves a report on disk: what panicked, where, on which thread, and the whole
//! stack, in `crashes/` beside the settings (`settings::config_dir`).
//!
//! The 2026-10-14 playtest crashed for the first time in a long while, and nothing of it
//! survived: a panic is printed to the console the game was started from, and the game
//! is often started from somewhere whose console nobody keeps. The hook is chained in
//! front of whatever was installed, so the console still says what it always said.

use std::io::Write as _;
use std::time::{SystemTime, UNIX_EPOCH};

/// Install the hook: once, at start-up.
pub(crate) fn install() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let report = report(
            info.payload_as_str()
                .unwrap_or("a non-string panic payload"),
            &info
                .location()
                .map_or_else(|| "unknown location".to_owned(), ToString::to_string),
            std::thread::current().name().unwrap_or("unnamed"),
            &std::backtrace::Backtrace::force_capture().to_string(),
        );
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let dir = crate::settings::config_dir().join("crashes");
        let path = dir.join(format!("crash-{seconds}.log"));
        let written = std::fs::create_dir_all(&dir)
            .and_then(|()| std::fs::File::create(&path))
            .and_then(|mut file| file.write_all(report.as_bytes()));
        previous(info);
        match written {
            Ok(()) => eprintln!("crash report written to {}", path.display()),
            Err(error) => eprintln!("could not write a crash report: {error}"),
        }
    }));
}

/// The report's text.
#[must_use]
fn report(message: &str, location: &str, thread: &str, backtrace: &str) -> String {
    format!(
        "Observed 2 crashed.\n\nversion: {}\nthread: {thread}\nat: {location}\nmessage: {message}\n\nbacktrace:\n{backtrace}\n",
        env!("CARGO_PKG_VERSION")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_says_what_where_and_how() {
        let text = report("boom", "src/x.rs:1:2", "main", "0: frame");
        assert!(text.contains("message: boom"));
        assert!(text.contains("at: src/x.rs:1:2"));
        assert!(text.contains("thread: main"));
        assert!(text.contains("0: frame"));
    }
}
