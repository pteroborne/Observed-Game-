//! A crash leaves a report on disk: what panicked, where, on which thread, and the whole
//! stack, in `crashes/` beside the settings (`settings::config_dir`).
//!
//! The 2026-10-14 playtest crashed for the first time in a long while, and nothing of it
//! survived: a panic is printed to the console the game was started from, and the game
//! is often started from somewhere whose console nobody keeps. The hook is chained in
//! front of whatever was installed, so the console still says what it always said.
//!
//! The 2026-10-15 playtest's crash left no report and no signal: the game had quit
//! cleanly. Bevy quits on any GPU error (`bevy_render::error_handler`), logging one line
//! the console had scrolled past. So a GPU error writes a report too ([`render_error`]),
//! and every session's whole log is kept on disk, in `logs/` beside the settings
//! ([`session_log`]), the newest [`KEPT_LOGS`] of them.

use std::io::Write as _;
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::log::BoxedLayer;
use bevy::log::tracing_subscriber::Layer as _;
use bevy::prelude::*;
use bevy::render::error_handler::{RenderError, RenderErrorPolicy};

/// How many sessions' logs are kept.
pub(crate) const KEPT_LOGS: usize = 10;

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Write `report` to `crashes/crash-<secs>.log`, saying on the console where it went.
fn write_report(report: &str) {
    let dir = crate::settings::config_dir().join("crashes");
    let path = dir.join(format!("crash-{}.log", now_secs()));
    let written = std::fs::create_dir_all(&dir)
        .and_then(|()| std::fs::File::create(&path))
        .and_then(|mut file| file.write_all(report.as_bytes()));
    match written {
        Ok(()) => eprintln!("crash report written to {}", path.display()),
        Err(error) => eprintln!("could not write a crash report: {error}"),
    }
}

/// The log layer that keeps this session's log on disk, as `logs/session-<secs>.log`,
/// after clearing out all but the newest [`KEPT_LOGS`] - 1 earlier ones. `None` when the
/// file cannot be made; the console log carries on regardless.
pub(crate) fn session_log(_app: &mut App) -> Option<BoxedLayer> {
    let dir = crate::settings::config_dir().join("logs");
    std::fs::create_dir_all(&dir).ok()?;
    let mut old: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("session-") && name.ends_with(".log"))
        })
        .collect();
    old.sort();
    let surplus = (old.len() + 1).saturating_sub(KEPT_LOGS);
    for path in old.into_iter().take(surplus) {
        let _ = std::fs::remove_file(path);
    }
    let file = std::fs::File::create(dir.join(format!("session-{}.log", now_secs()))).ok()?;
    Some(
        bevy::log::tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_writer(std::sync::Mutex::new(file))
            .boxed(),
    )
}

/// What the game does on a GPU error: what Bevy does (log it and quit, since rendering on
/// past one risks rapid flashing), and leave a report saying what it was.
pub(crate) fn render_error(
    error: &RenderError,
    main_world: &mut World,
    _render_world: &mut World,
) -> RenderErrorPolicy {
    error!("Quitting the application due to {:?} RenderError", error.ty);
    write_report(&report(
        &format!("a {:?} GPU error: {}", error.ty, error.description),
        "the renderer",
        "render",
        "(a GPU error has no stack; the session log in logs/ has what led to it)",
    ));
    main_world.write_message(AppExit::error());
    RenderErrorPolicy::StopRendering
}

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
        previous(info);
        write_report(&report);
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

    /// A session's log goes to a new file beside the settings, and the oldest are cleared
    /// so only the newest [`KEPT_LOGS`] stay, the new one among them; anything else in the
    /// folder is left alone.
    #[test]
    fn a_session_log_is_kept_and_old_ones_are_cleared() {
        let root = std::env::temp_dir().join(format!(
            "observed2-session-log-{}-{}",
            std::process::id(),
            now_secs()
        ));
        let logs = root.join("logs");
        std::fs::create_dir_all(&logs).expect("a temporary folder");
        for n in 0..12 {
            std::fs::write(logs.join(format!("session-{n:04}.log")), "old").expect("written");
        }
        std::fs::write(logs.join("notes.txt"), "mine").expect("written");
        crate::settings::TEST_CONFIG_DIR.with(|path| *path.borrow_mut() = Some(root.clone()));
        let layer = session_log(&mut App::new());
        crate::settings::TEST_CONFIG_DIR.with(|path| *path.borrow_mut() = None);
        assert!(layer.is_some());
        let names: Vec<String> = std::fs::read_dir(&logs)
            .expect("the folder")
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        let sessions = names
            .iter()
            .filter(|name| name.starts_with("session-"))
            .count();
        assert_eq!(sessions, KEPT_LOGS);
        assert!(names.contains(&"notes.txt".to_owned()));
        assert!(!names.contains(&"session-0000.log".to_owned()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_report_says_what_where_and_how() {
        let text = report("boom", "src/x.rs:1:2", "main", "0: frame");
        assert!(text.contains("message: boom"));
        assert!(text.contains("at: src/x.rs:1:2"));
        assert!(text.contains("thread: main"));
        assert!(text.contains("0: frame"));
    }
}
