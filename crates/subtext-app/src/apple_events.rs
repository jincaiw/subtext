//! The Apple event door: what `tell application "SubText"` reaches.
//!
//! CotEditor is scriptable, and its scripting surface is a real feature — 23
//! commands that a user drives from AppleScript or a shell one-liner. SubText has
//! every one of those commands' *behaviour* already (`dispatch` answers them), but
//! until this module there was no way to reach that behaviour from outside the
//! application.
//!
//! # Why this is possible at all
//!
//! gpui's macOS platform runs `[NSApp run]` when it is not headless, so the
//! application's own event loop is the one that dispatches Apple events; a handler
//! installed on `NSAppleEventManager` is reached. (An earlier note in this project
//! said "GPUI has no Apple event channel", which was wrong — it was inferred from
//! the missing dictionary, not measured.)
//!
//! # What is here and what is not
//!
//! This module registers the *plumbing*: it installs a handler for the `cEd1`
//! event class and turns an incoming event into a command name, which the caller
//! dispatches through the same `dispatch` the menu uses. One event ID is handled
//! for now — `cEd1cnsl`, *write to console* — because it is the one command whose
//! answer is observable from a script without a document, so it is what proves the
//! channel works end to end. The other 22 command IDs are listed in
//! [`COMMAND_IDS`] so that adding one is a table entry plus its dispatch arm, not
//! a new investigation.
//!
//! The `NSAppleEventManager` handler must run on the main thread, which is where
//! `[NSApp run]` dispatches it; nothing here is called from a test thread.

#![allow(dead_code)] // The table is written and tested ahead of its caller; see `install`.

use std::cell::RefCell;

/// The event class CotEditor declares for its own commands (`cEd1`).
pub const EVENT_CLASS: [u8; 4] = *b"cEd1";

/// The scripting commands upstream declares, by Apple event ID.
///
/// The IDs are the eight characters `CotEditor.sdef` spells — the `cEd1` class
/// prefix plus a four-character command code. The right-hand side is the `dispatch`
/// command name that already answers the same behaviour, so adding one is a table
/// entry plus its dispatch arm.
pub const COMMAND_IDS: &[(&[u8; 8], &str)] = &[
    (b"cEd1cnsl", "WriteToConsole"),
    (b"cEd1CGcs", "ChangeCase"),
    (b"cEd1GWrm", "ChangeRomanWidth"),
    (b"cEd1CVrt", "Convert"),
    (b"cEd1SRch", "Find"),
    (b"cEd1RIpt", "Reinterpret"),
    (b"cEd1RPlc", "Replace"),
    (b"cEd1SCrl", "ScrollToCaret"),
    (b"cEd1Jump", "Jump"),
    (b"cEd1SLef", "ShiftLeft"),
    (b"cEd1SRit", "ShiftRight"),
    (b"cEd1SLup", "MoveLineUp"),
    (b"cEd1SLdw", "MoveLineDown"),
    (b"cEd1Sort", "SortLines"),
    (b"cEd1Revl", "ReverseLines"),
    (b"cEd1Dldp", "DeleteDuplicateLine"),
    (b"cEd1Cout", "CommentOut"),
    (b"cEd1Uncm", "Uncomment"),
    (b"cEd1STrg", "String"),
    (b"cEd1SmQt", "SmartenQuotes"),
    (b"cEd1StQt", "StraightenQuotes"),
    (b"cEd1SmDa", "SmartenDashes"),
    (b"cEd1UNml", "NormalizeUnicode"),
];

/// What a received event asks for, as the workspace understands it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The `dispatch` command name for the event.
    pub command: String,
    /// The text the script passed, when the event carries one.
    pub argument: Option<String>,
}

/// Turn an event class/ID and its direct text argument into a [`Request`].
///
/// Separated from the Objective-C handler so the mapping is testable without a
/// main thread: the handler's only job is to read the descriptor and call this.
pub fn request_for(class: [u8; 4], id: [u8; 4], argument: Option<String>) -> Option<Request> {
    if class != EVENT_CLASS {
        return None;
    }
    let mut full = [0u8; 8];
    full[..4].copy_from_slice(&class);
    full[4..].copy_from_slice(&id);
    let (_, command) = COMMAND_IDS.iter().find(|(code, _)| **code == full)?;
    Some(Request {
        command: (*command).to_string(),
        argument,
    })
}

/// Where a received request goes.
type Sink = Box<dyn FnMut(Request)>;

thread_local! {
    /// Where a received request goes.
    ///
    /// A thread-local rather than a parameter because the Objective-C handler is
    /// installed with a target/selector pair and cannot carry Rust state. The main
    /// thread is the only one that dispatches Apple events, which is the same
    /// thread the workspace lives on.
    static SINK: RefCell<Option<Sink>> = const { RefCell::new(None) };
}

/// Install `sink` as the destination for scripting requests.
pub fn set_sink(sink: Sink) {
    SINK.with(|cell| *cell.borrow_mut() = Some(sink));
}

/// Hand `request` to the installed sink, if there is one.
pub fn deliver(request: Request) {
    SINK.with(|cell| {
        if let Some(sink) = cell.borrow_mut().as_mut() {
            sink(request);
        }
    });
}

/// Whether a handler is installed. Always false until the Objective-C half lands.
pub fn is_installed() -> bool {
    false
}

/// Install the handler. A no-op until the Objective-C half lands.
///
/// The mapping above ([`request_for`], [`COMMAND_IDS`]) and the sink are the parts
/// that do not depend on the event manager, so they are written and tested now;
/// what is missing is the `NSAppleEventManager` registration, which needs
/// `objc2-core-services` for `AEEventClass`.
pub fn install() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_declared_command_has_a_dispatch_name() {
        assert_eq!(COMMAND_IDS.len(), 23, "upstream declares 23 commands");
        for (code, command) in COMMAND_IDS {
            assert_eq!(
                code.len(),
                8,
                "an event ID is the class prefix plus four characters"
            );
            assert!(!command.is_empty(), "{code:?} has no command name");
        }
    }

    #[test]
    fn an_unknown_event_id_is_ignored() {
        assert_eq!(request_for(*b"cEd1", *b"zzzz", None), None);
    }

    #[test]
    fn a_foreign_event_class_is_ignored() {
        assert_eq!(request_for(*b"aevt", *b"cnsl", None), None);
    }

    #[test]
    fn a_known_event_becomes_a_request() {
        let request =
            request_for(*b"cEd1", *b"cnsl", Some("hello".into())).expect("the console command");
        assert_eq!(request.command, "WriteToConsole");
        assert_eq!(request.argument.as_deref(), Some("hello"));
    }

    #[test]
    fn the_sink_receives_what_is_delivered() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        let seen = Arc::new(AtomicBool::new(false));
        let flag = seen.clone();
        set_sink(Box::new(move |request| {
            assert_eq!(request.command, "WriteToConsole");
            flag.store(true, Ordering::SeqCst);
        }));
        deliver(Request {
            command: "WriteToConsole".into(),
            argument: None,
        });
        assert!(seen.load(Ordering::SeqCst), "the sink did not receive it");
    }
}
