//! CotEditor's text-editing commands — the movement, selection, deletion,
//! editing and scrolling commands AppKit answers through `interpretKeyEvents`
//! rather than through a menu item. They never appear in `menu.json`, so this
//! hand-written module carries them: the same commands, categories and default
//! chords as upstream's `TextKeyBindingCommand`, the tables the Shortcuts pane
//! draws, and the machinery that turns a user customization into live
//! `KeyBinding`s.
//!
//! `keymap.rs` is generated from `menu.json`; this file is not, which is why
//! the text commands live here rather than in it.

use gpui_kit::KeyBinding;
use gpui_kit::base::actions as ui_actions;
use gpui_kit::base::input;

/// CotEditor's *text editing commands* — the ones its Shortcuts pane calls
/// 「テキスト編集コマンド」/ *Text Editing*: cursor movement, selection,
/// deletion and transposition that AppKit answers through `interpretKeyEvents`
/// rather than through a menu item, so a menu-based table like [`crate::keymap::SHORTCUTS`]
/// never sees them.
///
/// Upstream keeps them in `TextKeyBindingCommand` (Categories: *movement*,
/// *selection*, *deletion*, *editing*, *scrolling*) with each command's
/// canonical `Shortcut` list; the Shortcuts pane reads that table, and
/// `TextKeyBindingMap` applies the user's customizations on top. SubText
/// mirrors both halves here: the same commands, the same defaults (the chords
/// are Cocoa's, translated to the other platforms by the same rules the
/// generator uses — see the module comment at the top of this file), and the
/// same customization contract:
///
/// * a command not in the user's map answers to its defaults — which are the
///   Cocoa chords, and are bound on macOS only: on Windows/Linux the
///   translation would collide with the translated menu chords by
///   construction (⌘F is Find, so Ctrl+F is Find *and* Move Forward), and a
///   key that dies twice serves nobody. The commands stay listed with an
///   empty key column, and a customization can still assign a chord;
/// * a customization replaces the defaults outright — and an *empty*
///   customization disables the command (that is how upstream turns ⌃K off);
/// * a keystroke a customization assigns is taken away from any command whose
///   defaults hold it, but never from a command that was *explicitly* given it
///   (upstream's `explicitOwner` guard throws `alreadyTaken` instead);
/// * a customization equal to the command's defaults is stored as no
///   customization at all (upstream's `setShortcuts` removes the entry).
///
/// `TEXT_SHORTCUTS` is the table the Shortcuts pane draws, in the same
/// `(path, glyph, modifiers, key, keystroke)` shape [`crate::keymap::SHORTCUTS`] has; the
/// `path` is `Text Editing > <command>`, which is the heading upstream draws.
///
/// Upstream's `TextKeyBindingCommand` lists 50 commands; 45 of them are here,
/// across all five upstream categories (movement, selection, deletion,
/// editing, scrolling). The fifteen that move by line end, by paragraph, by
/// page, transpose, delete to a paragraph's start and scroll the view are
/// carried either by a framework action (`MoveHome`/`MoveEnd`,
/// `SelectToStartOfLine`/`SelectToEndOfLine`, `DeleteToBeginningOfLine`) or by
/// a small SubText action (`Transpose` goes through `textops::transpose`; the
/// six scrolling commands turn the editor's public scroll API, so the caret
/// stays put as upstream's do).
///
/// Five remain absent because gpui-base exposes no primitive and faking them
/// would mean a wrong action — they are recorded in `docs/PLAN.md`'s gap table
/// rather than guessed at: `Yank` (needs a kill ring), and the four
/// *extending-selection* moves by paragraph and by page
/// (`MoveParagraphBackward/ForwardExtendingSelection`,
/// `MovePageUp/DownExtendingSelection`). The *labels* are upstream 7.2's: the
/// selection commands are "… Extending Selection", not the older
/// "… and Modify Selection".
///
/// One upstream nuance is reproduced through the framework rather than here:
/// CotEditor's `nextWord` treats `.` `,` `:` as extra word separators, so ⌥→
/// stops at `foo` in `foo.bar`. That lives in gpui-base's
/// `previous_start_of_word_at`/`next_end_of_word_at` (fork commit `7d6aaa2d`,
/// `feat/word-word-delimiters`), so the boundary functions every word command
/// — and `move_all_cursors` for multi-cursor — shares all honour it; nothing
/// in this table has to special-case it.
pub const TEXT_SHORTCUTS: &[(&str, &str, &str, &str, &str)] = &[
    // -- movement --------------------------------------------------
    (
        "Text Editing > Move Forward",
        "⌃F",
        "control",
        "f",
        if cfg!(target_os = "macos") {
            "ctrl-f"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Backward",
        "⌃B",
        "control",
        "b",
        if cfg!(target_os = "macos") {
            "ctrl-b"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Up",
        "⌃P",
        "control",
        "p",
        if cfg!(target_os = "macos") {
            "ctrl-p"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Down",
        "⌃N",
        "control",
        "n",
        if cfg!(target_os = "macos") {
            "ctrl-n"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Word Forward",
        "⌃⌥F",
        "control alt",
        "f",
        if cfg!(target_os = "macos") {
            "ctrl-alt-f"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Word Backward",
        "⌃⌥B",
        "control alt",
        "b",
        if cfg!(target_os = "macos") {
            "ctrl-alt-b"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Word Left",
        "⌥←",
        "alt",
        "left",
        if cfg!(target_os = "macos") {
            "alt-left"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Word Right",
        "⌥→",
        "alt",
        "right",
        if cfg!(target_os = "macos") {
            "alt-right"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move to Left End of Line",
        "⌘←",
        "command",
        "left",
        if cfg!(target_os = "macos") {
            "cmd-left"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move to Right End of Line",
        "⌘→",
        "command",
        "right",
        if cfg!(target_os = "macos") {
            "cmd-right"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move to Beginning of Paragraph",
        "⌃A",
        "control",
        "a",
        if cfg!(target_os = "macos") {
            "ctrl-a"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move to End of Paragraph",
        "⌃E",
        "control",
        "e",
        if cfg!(target_os = "macos") {
            "ctrl-e"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Page Up",
        "⌥⇞",
        "alt",
        "pageup",
        if cfg!(target_os = "macos") {
            "alt-pageup"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Page Down",
        "⌥⇟",
        "alt",
        "pagedown",
        if cfg!(target_os = "macos") {
            "alt-pagedown"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move to Beginning of Document",
        "⌘↑",
        "command",
        "up",
        if cfg!(target_os = "macos") {
            "cmd-up"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move to End of Document",
        "⌘↓",
        "command",
        "down",
        if cfg!(target_os = "macos") {
            "cmd-down"
        } else {
            ""
        },
    ),
    // -- selection -------------------------------------------------
    (
        "Text Editing > Move Forward Extending Selection",
        "⌃⇧F",
        "control shift",
        "f",
        if cfg!(target_os = "macos") {
            "ctrl-shift-f"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Backward Extending Selection",
        "⌃⇧B",
        "control shift",
        "b",
        if cfg!(target_os = "macos") {
            "ctrl-shift-b"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Left Extending Selection",
        "⇧←",
        "shift",
        "left",
        if cfg!(target_os = "macos") {
            "shift-left"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Right Extending Selection",
        "⇧→",
        "shift",
        "right",
        if cfg!(target_os = "macos") {
            "shift-right"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Word Forward Extending Selection",
        "⌃⌥⇧F",
        "control alt shift",
        "f",
        if cfg!(target_os = "macos") {
            "ctrl-alt-shift-f"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Word Backward Extending Selection",
        "⌃⌥⇧B",
        "control alt shift",
        "b",
        if cfg!(target_os = "macos") {
            "ctrl-alt-shift-b"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Word Left Extending Selection",
        "⌥⇧←",
        "alt shift",
        "left",
        if cfg!(target_os = "macos") {
            "alt-shift-left"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Word Right Extending Selection",
        "⌥⇧→",
        "alt shift",
        "right",
        if cfg!(target_os = "macos") {
            "alt-shift-right"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move to Left End of Line Extending Selection",
        "⇧⌘←",
        "shift command",
        "left",
        if cfg!(target_os = "macos") {
            "shift-cmd-left"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move to Right End of Line Extending Selection",
        "⇧⌘→",
        "shift command",
        "right",
        if cfg!(target_os = "macos") {
            "shift-cmd-right"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move to Beginning of Paragraph Extending Selection",
        "⌃⇧A",
        "control shift",
        "a",
        if cfg!(target_os = "macos") {
            "ctrl-shift-a"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move to End of Paragraph Extending Selection",
        "⌃⇧E",
        "control shift",
        "e",
        if cfg!(target_os = "macos") {
            "ctrl-shift-e"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Up Extending Selection",
        "⇧↑",
        "shift",
        "up",
        if cfg!(target_os = "macos") {
            "shift-up"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move Down Extending Selection",
        "⇧↓",
        "shift",
        "down",
        if cfg!(target_os = "macos") {
            "shift-down"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move to Beginning of Document Extending Selection",
        "⇧⌘↑",
        "shift command",
        "up",
        if cfg!(target_os = "macos") {
            "shift-cmd-up"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Move to End of Document Extending Selection",
        "⇧⌘↓",
        "shift command",
        "down",
        if cfg!(target_os = "macos") {
            "shift-cmd-down"
        } else {
            ""
        },
    ),
    // -- deletion --------------------------------------------------
    (
        "Text Editing > Delete Word Backward",
        "⌥⌫",
        "alt",
        "backspace",
        if cfg!(target_os = "macos") {
            "alt-backspace"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Delete Word Forward",
        "⌥⌦",
        "alt",
        "delete",
        if cfg!(target_os = "macos") {
            "alt-delete"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Delete to Beginning of Line",
        "⌘⌫",
        "command",
        "backspace",
        if cfg!(target_os = "macos") {
            "cmd-backspace"
        } else {
            ""
        },
    ),
    ("Text Editing > Delete to End of Line", "", "", "", ""),
    (
        "Text Editing > Delete to Beginning of Paragraph",
        "",
        "",
        "",
        "",
    ),
    (
        "Text Editing > Delete to End of Paragraph",
        "⌃K",
        "control",
        "k",
        if cfg!(target_os = "macos") {
            "ctrl-k"
        } else {
            ""
        },
    ),
    // -- scrolling ------------------------------------------------------
    ("Text Editing > Scroll Line Up", "", "", "", ""),
    ("Text Editing > Scroll Line Down", "", "", "", ""),
    (
        "Text Editing > Scroll Page Up",
        "⌃↑",
        "control",
        "up",
        if cfg!(target_os = "macos") {
            "ctrl-up"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Scroll Page Down",
        "⌃↓",
        "control",
        "down",
        if cfg!(target_os = "macos") {
            "ctrl-down"
        } else {
            ""
        },
    ),
    (
        "Text Editing > Scroll to Beginning of Document",
        "",
        "",
        "",
        "",
    ),
    ("Text Editing > Scroll to End of Document", "", "", "", ""),
    // -- editing --------------------------------------------------------
    (
        "Text Editing > Transpose",
        "⌃T",
        "control",
        "t",
        if cfg!(target_os = "macos") {
            "ctrl-t"
        } else {
            ""
        },
    ),
];

/// One text-editing command: its leaf name, the framework action that carries
/// the behaviour, and its canonical (macOS) default chords.
#[derive(Clone, Copy)]
pub struct TextBinding {
    /// The command's leaf name, the same string [`TEXT_SHORTCUTS`]'s path
    /// ends with.
    pub command: &'static str,
    /// The gpui-base action that carries the behaviour.
    pub action: TextAction,
    /// The command's canonical (Cocoa) defaults; bound on macOS only.
    pub defaults: &'static [&'static str],
}

impl TextBinding {
    /// The defaults actually installed on this platform.
    ///
    /// The canonical chords are Cocoa's and are bound on macOS only: the
    /// Command→Control translation for Windows/Linux collides with the
    /// translated menu chords, so there they bind nothing (the command stays
    /// listed and customizable).
    pub fn effective_defaults(&self) -> &'static [&'static str] {
        if cfg!(target_os = "macos") {
            self.defaults
        } else {
            &[]
        }
    }
}

/// The gpui-base actions the text commands map onto.
#[derive(Clone, Copy)]
pub enum TextAction {
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    MoveToStart,
    MoveToEnd,
    MoveToPreviousWord,
    MoveToNextWord,
    MoveHome,
    MoveEnd,
    MovePageUp,
    MovePageDown,
    SelectUp,
    SelectDown,
    SelectLeft,
    SelectRight,
    SelectToStart,
    SelectToEnd,
    SelectToStartOfLine,
    SelectToEndOfLine,
    SelectToPreviousWordStart,
    SelectToNextWordEnd,
    DeleteToPreviousWordStart,
    DeleteToNextWordEnd,
    DeleteToBeginningOfLine,
    DeleteToEndOfLine,
    ScrollLineUp,
    ScrollLineDown,
    ScrollPageUp,
    ScrollPageDown,
    ScrollToBeginningOfDocument,
    ScrollToEndOfDocument,
    Transpose,
}

impl TextAction {
    /// The action as GPUI wants it, for `bind_keys`.
    pub fn to_binding(self, keystroke: &'static str) -> gpui_kit::KeyBinding {
        match self {
            Self::MoveUp => KeyBinding::new(keystroke, input::MoveUp, None),
            Self::MoveDown => KeyBinding::new(keystroke, input::MoveDown, None),
            Self::MoveLeft => KeyBinding::new(keystroke, input::MoveLeft, None),
            Self::MoveRight => KeyBinding::new(keystroke, input::MoveRight, None),
            Self::MoveToStart => KeyBinding::new(keystroke, input::MoveToStart, None),
            Self::MoveToEnd => KeyBinding::new(keystroke, input::MoveToEnd, None),
            Self::MoveToPreviousWord => KeyBinding::new(keystroke, input::MoveToPreviousWord, None),
            Self::MoveToNextWord => KeyBinding::new(keystroke, input::MoveToNextWord, None),
            Self::MoveHome => KeyBinding::new(keystroke, input::MoveHome, None),
            Self::MoveEnd => KeyBinding::new(keystroke, input::MoveEnd, None),
            Self::MovePageUp => KeyBinding::new(keystroke, input::MovePageUp, None),
            Self::MovePageDown => KeyBinding::new(keystroke, input::MovePageDown, None),
            Self::SelectUp => KeyBinding::new(keystroke, ui_actions::SelectUp, None),
            Self::SelectDown => KeyBinding::new(keystroke, ui_actions::SelectDown, None),
            Self::SelectLeft => KeyBinding::new(keystroke, ui_actions::SelectLeft, None),
            Self::SelectRight => KeyBinding::new(keystroke, ui_actions::SelectRight, None),
            Self::SelectToStart => KeyBinding::new(keystroke, input::SelectToStart, None),
            Self::SelectToEnd => KeyBinding::new(keystroke, input::SelectToEnd, None),
            Self::SelectToStartOfLine => {
                KeyBinding::new(keystroke, input::SelectToStartOfLine, None)
            }
            Self::SelectToEndOfLine => KeyBinding::new(keystroke, input::SelectToEndOfLine, None),
            Self::SelectToPreviousWordStart => {
                KeyBinding::new(keystroke, input::SelectToPreviousWordStart, None)
            }
            Self::SelectToNextWordEnd => {
                KeyBinding::new(keystroke, input::SelectToNextWordEnd, None)
            }
            Self::DeleteToPreviousWordStart => {
                KeyBinding::new(keystroke, input::DeleteToPreviousWordStart, None)
            }
            Self::DeleteToNextWordEnd => {
                KeyBinding::new(keystroke, input::DeleteToNextWordEnd, None)
            }
            Self::DeleteToBeginningOfLine => {
                KeyBinding::new(keystroke, input::DeleteToBeginningOfLine, None)
            }
            Self::DeleteToEndOfLine => KeyBinding::new(keystroke, input::DeleteToEndOfLine, None),
            Self::ScrollLineUp => {
                KeyBinding::new(keystroke, crate::actions::text::ScrollLineUp, None)
            }
            Self::ScrollLineDown => {
                KeyBinding::new(keystroke, crate::actions::text::ScrollLineDown, None)
            }
            Self::ScrollPageUp => {
                KeyBinding::new(keystroke, crate::actions::text::ScrollPageUp, None)
            }
            Self::ScrollPageDown => {
                KeyBinding::new(keystroke, crate::actions::text::ScrollPageDown, None)
            }
            Self::ScrollToBeginningOfDocument => KeyBinding::new(
                keystroke,
                crate::actions::text::ScrollToBeginningOfDocument,
                None,
            ),
            Self::ScrollToEndOfDocument => {
                KeyBinding::new(keystroke, crate::actions::text::ScrollToEndOfDocument, None)
            }
            Self::Transpose => KeyBinding::new(keystroke, crate::actions::text::Transpose, None),
        }
    }

    /// Boxed for [`text_bindings_with_overrides`]'s `KeyBinding::load`.
    fn boxed(self) -> Box<dyn gpui_kit::Action> {
        match self {
            Self::MoveUp => Box::new(input::MoveUp),
            Self::MoveDown => Box::new(input::MoveDown),
            Self::MoveLeft => Box::new(input::MoveLeft),
            Self::MoveRight => Box::new(input::MoveRight),
            Self::MoveToStart => Box::new(input::MoveToStart),
            Self::MoveToEnd => Box::new(input::MoveToEnd),
            Self::MoveToPreviousWord => Box::new(input::MoveToPreviousWord),
            Self::MoveToNextWord => Box::new(input::MoveToNextWord),
            Self::MoveHome => Box::new(input::MoveHome),
            Self::MoveEnd => Box::new(input::MoveEnd),
            Self::MovePageUp => Box::new(input::MovePageUp),
            Self::MovePageDown => Box::new(input::MovePageDown),
            Self::SelectUp => Box::new(ui_actions::SelectUp),
            Self::SelectDown => Box::new(ui_actions::SelectDown),
            Self::SelectLeft => Box::new(ui_actions::SelectLeft),
            Self::SelectRight => Box::new(ui_actions::SelectRight),
            Self::SelectToStart => Box::new(input::SelectToStart),
            Self::SelectToEnd => Box::new(input::SelectToEnd),
            Self::SelectToStartOfLine => Box::new(input::SelectToStartOfLine),
            Self::SelectToEndOfLine => Box::new(input::SelectToEndOfLine),
            Self::SelectToPreviousWordStart => Box::new(input::SelectToPreviousWordStart),
            Self::SelectToNextWordEnd => Box::new(input::SelectToNextWordEnd),
            Self::DeleteToPreviousWordStart => Box::new(input::DeleteToPreviousWordStart),
            Self::DeleteToNextWordEnd => Box::new(input::DeleteToNextWordEnd),
            Self::DeleteToBeginningOfLine => Box::new(input::DeleteToBeginningOfLine),
            Self::DeleteToEndOfLine => Box::new(input::DeleteToEndOfLine),
            Self::ScrollLineUp => Box::new(crate::actions::text::ScrollLineUp),
            Self::ScrollLineDown => Box::new(crate::actions::text::ScrollLineDown),
            Self::ScrollPageUp => Box::new(crate::actions::text::ScrollPageUp),
            Self::ScrollPageDown => Box::new(crate::actions::text::ScrollPageDown),
            Self::ScrollToBeginningOfDocument => {
                Box::new(crate::actions::text::ScrollToBeginningOfDocument)
            }
            Self::ScrollToEndOfDocument => Box::new(crate::actions::text::ScrollToEndOfDocument),
            Self::Transpose => Box::new(crate::actions::text::Transpose),
        }
    }
}

/// Every text command in table order, with its defaults.
pub const TEXT_BINDINGS: &[TextBinding] = &[
    TextBinding {
        command: "Move Forward",
        action: TextAction::MoveRight,
        defaults: &["ctrl-f"],
    },
    TextBinding {
        command: "Move Backward",
        action: TextAction::MoveLeft,
        defaults: &["ctrl-b"],
    },
    TextBinding {
        command: "Move Up",
        action: TextAction::MoveUp,
        defaults: &["ctrl-p"],
    },
    TextBinding {
        command: "Move Down",
        action: TextAction::MoveDown,
        defaults: &["ctrl-n"],
    },
    TextBinding {
        command: "Move Word Forward",
        action: TextAction::MoveToNextWord,
        defaults: &["ctrl-alt-f"],
    },
    TextBinding {
        command: "Move Word Backward",
        action: TextAction::MoveToPreviousWord,
        defaults: &["ctrl-alt-b"],
    },
    TextBinding {
        command: "Move Word Left",
        action: TextAction::MoveToPreviousWord,
        defaults: &["alt-left"],
    },
    TextBinding {
        command: "Move Word Right",
        action: TextAction::MoveToNextWord,
        defaults: &["alt-right"],
    },
    TextBinding {
        command: "Move to Left End of Line",
        action: TextAction::MoveHome,
        defaults: &["cmd-left"],
    },
    TextBinding {
        command: "Move to Right End of Line",
        action: TextAction::MoveEnd,
        defaults: &["cmd-right"],
    },
    TextBinding {
        command: "Move to Beginning of Paragraph",
        action: TextAction::MoveHome,
        defaults: &["ctrl-a"],
    },
    TextBinding {
        command: "Move to End of Paragraph",
        action: TextAction::MoveEnd,
        defaults: &["ctrl-e"],
    },
    TextBinding {
        command: "Move Page Up",
        action: TextAction::MovePageUp,
        defaults: &["alt-pageup"],
    },
    TextBinding {
        command: "Move Page Down",
        action: TextAction::MovePageDown,
        defaults: &["alt-pagedown"],
    },
    TextBinding {
        command: "Move to Beginning of Document",
        action: TextAction::MoveToStart,
        defaults: &["cmd-up"],
    },
    TextBinding {
        command: "Move to End of Document",
        action: TextAction::MoveToEnd,
        defaults: &["cmd-down"],
    },
    TextBinding {
        command: "Move Forward Extending Selection",
        action: TextAction::SelectRight,
        defaults: &["ctrl-shift-f"],
    },
    TextBinding {
        command: "Move Backward Extending Selection",
        action: TextAction::SelectLeft,
        defaults: &["ctrl-shift-b"],
    },
    TextBinding {
        command: "Move Left Extending Selection",
        action: TextAction::SelectLeft,
        defaults: &["shift-left"],
    },
    TextBinding {
        command: "Move Right Extending Selection",
        action: TextAction::SelectRight,
        defaults: &["shift-right"],
    },
    TextBinding {
        command: "Move Word Forward Extending Selection",
        action: TextAction::SelectToNextWordEnd,
        defaults: &["ctrl-alt-shift-f"],
    },
    TextBinding {
        command: "Move Word Backward Extending Selection",
        action: TextAction::SelectToPreviousWordStart,
        defaults: &["ctrl-alt-shift-b"],
    },
    TextBinding {
        command: "Move Word Left Extending Selection",
        action: TextAction::SelectToPreviousWordStart,
        defaults: &["alt-shift-left"],
    },
    TextBinding {
        command: "Move Word Right Extending Selection",
        action: TextAction::SelectToNextWordEnd,
        defaults: &["alt-shift-right"],
    },
    TextBinding {
        command: "Move to Left End of Line Extending Selection",
        action: TextAction::SelectToStartOfLine,
        defaults: &["shift-cmd-left"],
    },
    TextBinding {
        command: "Move to Right End of Line Extending Selection",
        action: TextAction::SelectToEndOfLine,
        defaults: &["shift-cmd-right"],
    },
    TextBinding {
        command: "Move to Beginning of Paragraph Extending Selection",
        action: TextAction::SelectToStartOfLine,
        defaults: &["ctrl-shift-a"],
    },
    TextBinding {
        command: "Move to End of Paragraph Extending Selection",
        action: TextAction::SelectToEndOfLine,
        defaults: &["ctrl-shift-e"],
    },
    TextBinding {
        command: "Move Up Extending Selection",
        action: TextAction::SelectUp,
        defaults: &["shift-up"],
    },
    TextBinding {
        command: "Move Down Extending Selection",
        action: TextAction::SelectDown,
        defaults: &["shift-down"],
    },
    TextBinding {
        command: "Move to Beginning of Document Extending Selection",
        action: TextAction::SelectToStart,
        defaults: &["shift-cmd-up"],
    },
    TextBinding {
        command: "Move to End of Document Extending Selection",
        action: TextAction::SelectToEnd,
        defaults: &["shift-cmd-down"],
    },
    TextBinding {
        command: "Delete Word Backward",
        action: TextAction::DeleteToPreviousWordStart,
        defaults: &["alt-backspace"],
    },
    TextBinding {
        command: "Delete Word Forward",
        action: TextAction::DeleteToNextWordEnd,
        defaults: &["alt-delete"],
    },
    TextBinding {
        command: "Delete to Beginning of Line",
        action: TextAction::DeleteToBeginningOfLine,
        defaults: &["cmd-backspace"],
    },
    TextBinding {
        command: "Delete to End of Line",
        action: TextAction::DeleteToEndOfLine,
        defaults: &[],
    },
    TextBinding {
        command: "Delete to Beginning of Paragraph",
        action: TextAction::DeleteToBeginningOfLine,
        defaults: &[],
    },
    TextBinding {
        command: "Delete to End of Paragraph",
        action: TextAction::DeleteToEndOfLine,
        defaults: &["ctrl-k"],
    },
    TextBinding {
        command: "Scroll Line Up",
        action: TextAction::ScrollLineUp,
        defaults: &[],
    },
    TextBinding {
        command: "Scroll Line Down",
        action: TextAction::ScrollLineDown,
        defaults: &[],
    },
    TextBinding {
        command: "Scroll Page Up",
        action: TextAction::ScrollPageUp,
        defaults: &["ctrl-up"],
    },
    TextBinding {
        command: "Scroll Page Down",
        action: TextAction::ScrollPageDown,
        defaults: &["ctrl-down"],
    },
    TextBinding {
        command: "Scroll to Beginning of Document",
        action: TextAction::ScrollToBeginningOfDocument,
        defaults: &[],
    },
    TextBinding {
        command: "Scroll to End of Document",
        action: TextAction::ScrollToEndOfDocument,
        defaults: &[],
    },
    TextBinding {
        command: "Transpose",
        action: TextAction::Transpose,
        defaults: &["ctrl-t"],
    },
];

/// Upstream's `TextKeyBindingCommand.Category`: the group a text command is
/// filed under in the Shortcuts pane.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TextCategory {
    Movement,
    Selection,
    Deletion,
    Editing,
    Scrolling,
}

impl TextCategory {
    /// Every category in the order the pane draws them.
    pub const ALL: [TextCategory; 5] = [
        TextCategory::Movement,
        TextCategory::Selection,
        TextCategory::Deletion,
        TextCategory::Editing,
        TextCategory::Scrolling,
    ];

    /// The English heading, the key [`crate::localization::t`] translates.
    pub fn label(self) -> &'static str {
        match self {
            TextCategory::Movement => "Movement",
            TextCategory::Selection => "Selection",
            TextCategory::Deletion => "Deletion",
            TextCategory::Editing => "Editing",
            TextCategory::Scrolling => "Scrolling",
        }
    }
}

/// The category of `command` (its leaf name), matching how upstream files the
/// command. Selection commands are the ones named "… Extending Selection";
/// deletion the ones starting "Delete"; the rest are movement.
pub fn text_category(command: &str) -> TextCategory {
    if command.starts_with("Delete") {
        TextCategory::Deletion
    } else if command.starts_with("Scroll") {
        TextCategory::Scrolling
    } else if command.starts_with("Transpose") || command.starts_with("Yank") {
        TextCategory::Editing
    } else if command.contains("Extending Selection") {
        TextCategory::Selection
    } else {
        TextCategory::Movement
    }
}

pub fn text_bindings_with_overrides(
    overrides: &std::collections::BTreeMap<String, String>,
    cx: &gpui_kit::App,
) -> Vec<gpui_kit::KeyBinding> {
    let mut bindings = Vec::new();
    let mut taken: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    // The explicit assignments first: a chord one command holds by
    // customization is out of reach of every other command's defaults.
    for binding in TEXT_BINDINGS {
        let Some(keystroke) = overrides.get(binding.command) else {
            continue;
        };
        if keystroke.is_empty() || binding.effective_defaults().contains(&keystroke.as_str()) {
            continue;
        }
        if let Ok(loaded) =
            KeyBinding::load(keystroke, binding.action.boxed(), None, false, None, cx)
        {
            bindings.push(loaded);
            taken.insert(keystroke.clone());
        }
    }
    // Then the defaults of every command not disabled: a chord the
    // customizations took is dropped, so the taking command wins.
    for binding in TEXT_BINDINGS {
        let defaults = binding.effective_defaults();
        match overrides.get(binding.command) {
            // Disabled outright.
            Some(keystroke) if keystroke.is_empty() => continue,
            // Re-bound: its own defaults give way to the customization, which
            // was already installed above.
            Some(keystroke) if !defaults.contains(&keystroke.as_str()) => continue,
            _ => {}
        }
        for keystroke in defaults {
            if taken.contains(*keystroke) {
                continue;
            }
            bindings.push(binding.action.to_binding(keystroke));
        }
    }
    bindings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::SHORTCUTS;

    /// The text table and the binding table agree: every row of
    /// [`TEXT_SHORTCUTS`] names a command [`TEXT_BINDINGS`] carries, and the
    /// defaults match (an unbound command lists `""` in both).
    #[test]
    fn the_text_table_matches_the_text_bindings() {
        for row in TEXT_SHORTCUTS {
            let command = row.0.rsplit(" > ").next().unwrap_or(row.0);
            let binding = TEXT_BINDINGS
                .iter()
                .find(|b| b.command == command)
                .unwrap_or_else(|| panic!("{} has no TextBinding", command));
            assert_eq!(
                row.4,
                binding.effective_defaults().first().copied().unwrap_or(""),
                "{}'s shown shortcut and defaults disagree",
                command
            );
        }
        // And every bound command is shown: a binding the pane never lists is
        // a command the user cannot see or customize.
        for binding in TEXT_BINDINGS {
            assert!(
                TEXT_SHORTCUTS
                    .iter()
                    .any(|row| row.0.rsplit(" > ").next() == Some(binding.command)),
                "{} is bound but not listed in the pane",
                binding.command
            );
        }
    }

    /// The word commands move by *word*, not by character.
    ///
    /// A regression guard: the table once mapped *Move Word Forward* to the
    /// character action, so a user who customized that command got a
    /// one-character step under the word command's name.
    #[test]
    fn word_commands_carry_word_actions() {
        let action_of = |command: &str| {
            TEXT_BINDINGS
                .iter()
                .find(|b| b.command == command)
                .unwrap_or_else(|| panic!("{command} missing"))
                .action
                .to_binding("ctrl-alt-f")
        };
        let is_word = |binding: &gpui_kit::KeyBinding, expected: &str| {
            let any = binding.action().as_any();
            match expected {
                "next" => any.is::<input::MoveToNextWord>(),
                "prev" => any.is::<input::MoveToPreviousWord>(),
                "sel_next" => any.is::<input::SelectToNextWordEnd>(),
                "sel_prev" => any.is::<input::SelectToPreviousWordStart>(),
                "del_prev" => any.is::<input::DeleteToPreviousWordStart>(),
                "del_next" => any.is::<input::DeleteToNextWordEnd>(),
                _ => false,
            }
        };
        assert!(is_word(&action_of("Move Word Forward"), "next"));
        assert!(is_word(&action_of("Move Word Backward"), "prev"));
        assert!(is_word(&action_of("Move Word Left"), "prev"));
        assert!(is_word(&action_of("Move Word Right"), "next"));
        assert!(is_word(
            &action_of("Move Word Forward Extending Selection"),
            "sel_next"
        ));
        assert!(is_word(
            &action_of("Move Word Backward Extending Selection"),
            "sel_prev"
        ));
        assert!(is_word(&action_of("Delete Word Backward"), "del_prev"));
        assert!(is_word(&action_of("Delete Word Forward"), "del_next"));
        // And the plain moves did not quietly become word moves.
        assert!(
            action_of("Move Forward")
                .action()
                .as_any()
                .is::<input::MoveRight>()
        );
        assert!(
            action_of("Move Backward")
                .action()
                .as_any()
                .is::<input::MoveLeft>()
        );
    }

    /// No two text commands answer to one default on this platform, and no
    /// text default collides with a menu command: the menu command keeps its
    /// key (the pane refuses the assignment), so a collision here would make
    /// the text command unreachable rather than visible.
    #[test]
    fn text_defaults_do_not_collide() {
        let mut parsed: Vec<_> = SHORTCUTS
            .iter()
            .filter(|row| !row.4.is_empty())
            .map(|row| gpui_kit::Keystroke::parse_with_os(row.4, crate::host_os()).expect(row.4))
            .collect();
        // Upstream lets a text command share the chord of a menu command that
        // holds it *by default* (Command-Delete is Edit ▸ Delete's and
        // Delete-to-Beginning-of-Line's at once); every other collision is a
        // bug, because the text binding would take the key from the menu.
        let shared: &[(&str, &str)] = &[
            ("Delete to Beginning of Line", "cmd-backspace"),
            ("Delete to End of Line", "cmd-delete"),
        ];
        for binding in TEXT_BINDINGS {
            for keystroke in binding.effective_defaults() {
                let typed = gpui_kit::Keystroke::parse_with_os(keystroke, crate::host_os())
                    .expect(keystroke);
                let allowed = shared
                    .iter()
                    .any(|(command, chord)| *command == binding.command && *chord == *keystroke);
                assert!(
                    allowed || !parsed.contains(&typed),
                    "{}'s default {} collides with a menu command",
                    binding.command,
                    keystroke
                );
                parsed.push(typed);
            }
        }
    }
}
