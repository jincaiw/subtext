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
//! # What works, and what does not
//!
//! Working: the dictionary. `resources/SubText.sdef` ships in the bundle and the
//! Info.plist declares it, so the system parses it — a command the dictionary
//! declares is accepted, and a misspelled one fails with -2753.
//!
//! **Not measured: whether events reach this handler.** Everything below is
//! installed correctly, but the test cannot get past macOS automation permission:
//!
//! * The handler installs (logged, 23 command IDs).
//! * Its class implements `handleEvent:withReplyEvent:` (`respondsToSelector:`
//!   answered true when the probe was in place).
//! * Every scripted call from this shell — including `count documents` and
//!   `quit` — now fails with **-10004, `errAEEventNotPermitted`**, which is TCC
//!   refusing to deliver the event, not a dispatch failure.
//!
//! An earlier note here concluded "no Apple event reaches this process" from
//! `osascript` timing out (exit 124). That conclusion was wrong: 124 is what a
//! *pending permission prompt* looks like when nobody answers it, and the same
//! probe run later returns -10004 instead. The `TextEdit` control settles it —
//! a signed system application returns -10004 for `quit` too, from the same
//! shell, so the denial is this shell's automation permission and says nothing
//! about SubText's event dispatch.
//!
//! Why permission cannot simply be granted here: the development bundle is
//! **ad-hoc signed** (`Signature=adhoc`, no TeamIdentifier). macOS records
//! automation consent against a stable code identity, so an ad-hoc bundle cannot
//! hold the grant; a properly signed build could. `tccutil reset` is also
//! unavailable from this sandbox.
//!
//! So the honest state is: dictionary shipped and parsed; handler installed and
//! believed correct; **delivery unverified**, blocked on signing rather than on
//! code. The mapping, sink and reply code are kept because they are what a
//! signed build would exercise.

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

/// Install the Apple event handler. Returns whether one is installed afterwards.
#[cfg(target_os = "macos")]
pub fn install() -> bool {
    platform::install()
}

/// Install the Apple event handler. Always false: no Apple events off macOS.
#[cfg(not(target_os = "macos"))]
#[allow(dead_code)] // Kept so ungated callers still type-check; see tools/check-cfg-guards.py.
pub fn install() -> bool {
    false
}

/// Whether a handler is installed.
#[cfg(target_os = "macos")]
pub fn is_installed() -> bool {
    platform::is_installed()
}

/// Whether a handler is installed. Always false off macOS.
#[cfg(not(target_os = "macos"))]
#[allow(dead_code)] // Kept so ungated callers still type-check; see tools/check-cfg-guards.py.
pub fn is_installed() -> bool {
    false
}

/// Run the event scripts subscribed to `event`, one Apple event per bundle.
///
/// This is the path upstream takes (`ScriptManager.dispatch(event:)`): the event
/// is built once and handed to every script that named it in its
/// `CotEditorHandlers`, through `NSUserAppleScriptTask`. Unlike scripting the
/// application from outside, this needs no automation permission — the sender and
/// the target bundle are the same process's own task.
///
/// Returns the names of the scripts the event was handed to. An empty list means
/// nothing was subscribed, which is not an error.
#[cfg(target_os = "macos")]
pub fn dispatch_event(
    event: subtext_core::scripts::ScriptEvent,
    scripts: &[(String, std::path::PathBuf)],
    document: Option<&std::path::Path>,
) -> Vec<String> {
    platform::dispatch_event(event, scripts, document)
}

/// Run the event scripts subscribed to `event`. Nothing runs off macOS.
#[cfg(not(target_os = "macos"))]
#[allow(dead_code)] // Kept so ungated callers still type-check; see tools/check-cfg-guards.py.
pub fn dispatch_event(
    _event: subtext_core::scripts::ScriptEvent,
    _scripts: &[(String, std::path::PathBuf)],
    _document: Option<&std::path::Path>,
) -> Vec<String> {
    Vec::new()
}

#[cfg(target_os = "macos")]
mod platform {
    //! The Objective-C half: one handler on the shared event manager.
    //!
    //! `NSAppleEventManager` takes a target and a selector and does not retain the
    //! target, so the handler is kept in a thread-local for the life of the
    //! process. Only the main thread dispatches Apple events, which is the thread
    //! the manager is used from.

    use std::cell::{Cell, RefCell};

    use objc2::rc::Retained;
    use objc2::runtime::NSObject;
    use objc2::{AllocAnyThread, MainThreadOnly, define_class, msg_send, sel};
    use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSUserAppleScriptTask};

    use super::{deliver, request_for};

    thread_local! {
        /// Whether a handler is already installed, so a second call is a no-op
        /// rather than a second handler answering the same event twice.
        static INSTALLED: Cell<bool> = const { Cell::new(false) };
        /// The handler the manager points at. The manager does not retain it.
        static HANDLER: RefCell<Option<Retained<Handler>>> = const { RefCell::new(None) };
    }

    define_class!(
        // SAFETY: the superclass is `NSObject` and the class adds no ivars.
        #[unsafe(super(NSObject))]
        #[name = "SubTextAppleEventHandler"]
        #[thread_kind = MainThreadOnly]
        #[derive(Debug)]
        pub struct Handler;

        impl Handler {
            /// `-handleEvent:withReplyEvent:` — read the event and deliver it.
            ///
            /// The reply is left alone: these commands act on the front document
            /// rather than returning a value.
            #[unsafe(method(handleEvent:withReplyEvent:))]
            fn handle_event(
                &self,
                event: &NSAppleEventDescriptor,
                reply: &NSAppleEventDescriptor,
            ) {
                let Some(class) = four_char_code(event.eventClass()) else {
                    return;
                };
                let Some(id) = four_char_code(event.eventID()) else {
                    return;
                };
                log::info!(
                    "scripting: event class={} id={}",
                    String::from_utf8_lossy(&class),
                    String::from_utf8_lossy(&id)
                );
                match request_for(class, id, direct_text(event)) {
                    Some(request) => {
                        log::info!("scripting: {} received", request.command);
                        deliver(request);
                    }
                    // An event the dictionary declares but this build does not
                    // answer yet, or one from another application entirely. Logged
                    // rather than ignored so a script that silently does nothing
                    // can be told apart from one that never arrived.
                    None => log::warn!(
                        "scripting: no handler for class {:?} id {:?}",
                        String::from_utf8_lossy(&class),
                        String::from_utf8_lossy(&id)
                    ),
                }
                // The event must be answered. Without a reply the script waits
                // forever — `osascript` exits 124 — even though the command ran.
                // `NSAppleEventManager` hands us reply events for this purpose.
                set_reply_empty(reply);
            }
        }
    );

    impl Handler {
        fn new(marker: objc2::MainThreadMarker) -> Retained<Self> {
            let this = Self::alloc(marker);
            unsafe { msg_send![this, init] }
        }
    }

    /// Put an empty success descriptor into the reply event.
    ///
    /// A command that acts on the front document has no result to return, but
    /// AppleScript still needs a reply to finish. An empty descriptor is the
    /// conventional "done, nothing to report" answer.
    fn set_reply_empty(reply: &NSAppleEventDescriptor) {
        // A null descriptor is the conventional "done, nothing to report" answer.
        let empty = NSAppleEventDescriptor::nullDescriptor();
        reply.setParamDescriptor_forKeyword(&empty, u32::from_be_bytes(*b"----"));
    }

    /// The four characters of an `AEEventClass`/`AEEventID`, as bytes.
    ///
    /// The manager reports them as a `FourCharCode` — a big-endian four-character
    /// code — so the bytes read in the order the `.sdef` spells them.
    fn four_char_code(value: u32) -> Option<[u8; 4]> {
        Some(value.to_be_bytes())
    }

    /// The event's direct object as text, when it carries text.
    ///
    /// The direct object of an Apple event is addressed by the `----` keyword.
    fn direct_text(event: &NSAppleEventDescriptor) -> Option<String> {
        let keyword = u32::from_be_bytes(*b"----");
        let descriptor = event.paramDescriptorForKeyword(keyword)?;
        descriptor.stringValue().map(|value| value.to_string())
    }

    /// Install the handler on the shared Apple event manager.
    ///
    /// Safe to call more than once: the second call does nothing, because two
    /// handlers for one event ID would answer it twice.
    ///
    /// Returns whether a handler is installed afterwards. On a thread that is not
    /// the main thread there is no manager to talk to, so this reports failure
    /// rather than panicking.
    pub fn install() -> bool {
        if INSTALLED.with(Cell::get) {
            return true;
        }
        let Some(marker) = objc2::MainThreadMarker::new() else {
            return false;
        };
        let manager = NSAppleEventManager::sharedAppleEventManager();
        let handler = Handler::new(marker);
        let class = u32::from_be_bytes(super::EVENT_CLASS);
        // One registration per command: the manager keys handlers by class *and*
        // ID, so registering the class alone would answer nothing.
        for (id, _) in super::COMMAND_IDS {
            // The table spells the whole eight characters; the manager wants the
            // four-character ID, which is the half after the class prefix.
            let event_id = u32::from_be_bytes([id[4], id[5], id[6], id[7]]);
            unsafe {
                manager.setEventHandler_andSelector_forEventClass_andEventID(
                    &handler,
                    sel!(handleEvent:withReplyEvent:),
                    class,
                    event_id,
                );
            }
        }
        HANDLER.with(|cell| {
            let _ = cell.replace(Some(handler));
        });
        INSTALLED.with(|installed| installed.set(true));
        log::info!(
            "scripting: installed handlers for {} commands",
            super::COMMAND_IDS.len()
        );
        true
    }

    /// Whether a handler is installed.
    pub fn is_installed() -> bool {
        INSTALLED.with(Cell::get)
    }

    /// Hand `event` to each script bundle, and return the ones it was given to.
    ///
    /// `NSUserAppleScriptTask` runs the bundle's handler on its own queue and
    /// answers through a block. The block is waited on here because the caller is
    /// already on a background thread and the alternative — returning before the
    /// script has run — would make "the script ran" unobservable.
    pub fn dispatch_event(
        event: subtext_core::scripts::ScriptEvent,
        scripts: &[(String, std::path::PathBuf)],
        document: Option<&std::path::Path>,
    ) -> Vec<String> {
        let mut ran = Vec::new();
        for (name, path) in scripts {
            match run_one(event, path, document) {
                Ok(()) => ran.push(name.clone()),
                Err(error) => log::warn!("scripting: the event script {name} failed: {error}"),
            }
        }
        ran
    }

    /// Build the Apple event for `event` and run it against one bundle.
    fn run_one(
        event: subtext_core::scripts::ScriptEvent,
        path: &std::path::Path,
        document: Option<&std::path::Path>,
    ) -> Result<(), String> {
        let url = objc2_foundation::NSURL::fileURLWithPath(&objc2_foundation::NSString::from_str(
            &path.to_string_lossy(),
        ));
        let task = NSUserAppleScriptTask::initWithURL_error(NSUserAppleScriptTask::alloc(), &url)
            .map_err(|error| error.localizedDescription().to_string())?;

        let apple_event = build_event(event, document)?;
        let (sender, receiver) = std::sync::mpsc::channel::<Option<String>>();
        let handler = block2::RcBlock::new(
            move |_result: *mut objc2_foundation::NSAppleEventDescriptor,
                  error: *mut objc2_foundation::NSError| {
                let message = if error.is_null() {
                    None
                } else {
                    Some(unsafe { (*error).localizedDescription().to_string() })
                };
                let _ = sender.send(message);
            },
        );
        unsafe {
            task.executeWithAppleEvent_completionHandler(
                Some(&apple_event),
                block2::RcBlock::as_ptr(&handler),
            );
        }
        match receiver.recv_timeout(std::time::Duration::from_secs(30)) {
            Ok(None) => Ok(()),
            Ok(Some(message)) => Err(message),
            Err(_) => Err("the script did not answer within 30 seconds".to_string()),
        }
    }

    /// The `cEd1`/`edod` or `cEd1`/`edsd` event upstream sends, with the document
    /// as its direct object.
    fn build_event(
        event: subtext_core::scripts::ScriptEvent,
        document: Option<&std::path::Path>,
    ) -> Result<Retained<NSAppleEventDescriptor>, String> {
        let id: [u8; 4] = match event {
            subtext_core::scripts::ScriptEvent::DocumentOpened => *b"edod",
            subtext_core::scripts::ScriptEvent::DocumentSaved => *b"edsd",
        };
        let descriptor =
            NSAppleEventDescriptor::initWithEventClass_eventID_targetDescriptor_returnID_transactionID(
                NSAppleEventDescriptor::alloc(),
                u32::from_be_bytes(super::EVENT_CLASS),
                u32::from_be_bytes(id),
                None,
                0,
                0,
            );
        if let Some(document) = document {
            let text = objc2_foundation::NSString::from_str(&document.to_string_lossy());
            descriptor.setParamDescriptor_forKeyword(
                &NSAppleEventDescriptor::descriptorWithString(&text),
                u32::from_be_bytes(*b"----"),
            );
        }
        Ok(descriptor)
    }
}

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
