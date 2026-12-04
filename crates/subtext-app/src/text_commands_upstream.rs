//! CotEditor's text commands, as upstream declares them.
//!
//! Generated from `TextKeyBindingCommand.swift`; do not edit by hand.
//! Regenerate with `tools/snapshot-text-commands.py` after moving the pin.
//!
//! `.refs/` is not in version control, so the table is kept here and
//! `the_table_matches_upstream` compares `TEXT_BINDINGS` against it.

/// One upstream command: its Swift case name, the label the Shortcuts pane
/// shows, and its default chords (`ctrl-alt-shift-key`; empty when unbound).
pub const UPSTREAM: &[(&str, &str, &[&str])] = &[
    ("moveForward", "Move Forward", &["ctrl-f"]),
    ("moveBackward", "Move Backward", &["ctrl-b"]),
    ("moveUp", "Move Up", &["ctrl-p"]),
    ("moveDown", "Move Down", &["ctrl-n"]),
    ("moveWordForward", "Move Word Forward", &["ctrl-alt-f"]),
    ("moveWordBackward", "Move Word Backward", &["ctrl-alt-b"]),
    ("moveWordLeft", "Move Word Left", &[]),
    ("moveWordRight", "Move Word Right", &[]),
    ("moveToLeftEndOfLine", "Move to Left End of Line", &[]),
    ("moveToRightEndOfLine", "Move to Right End of Line", &[]),
    (
        "moveToBeginningOfParagraph",
        "Move to Beginning of Paragraph",
        &["ctrl-a"],
    ),
    (
        "moveToEndOfParagraph",
        "Move to End of Paragraph",
        &["ctrl-e"],
    ),
    ("pageUp", "Move Page Up", &[]),
    ("pageDown", "Move Page Down", &["ctrl-v"]),
    (
        "moveToBeginningOfDocument",
        "Move to Beginning of Document",
        &[],
    ),
    ("moveToEndOfDocument", "Move to End of Document", &[]),
    (
        "moveForwardAndModifySelection",
        "Move Forward Extending Selection",
        &["ctrl-shift-f"],
    ),
    (
        "moveBackwardAndModifySelection",
        "Move Backward Extending Selection",
        &["ctrl-shift-b"],
    ),
    (
        "moveLeftAndModifySelection",
        "Move Left Extending Selection",
        &[],
    ),
    (
        "moveRightAndModifySelection",
        "Move Right Extending Selection",
        &[],
    ),
    (
        "moveUpAndModifySelection",
        "Move Up Extending Selection",
        &["ctrl-shift-p"],
    ),
    (
        "moveDownAndModifySelection",
        "Move Down Extending Selection",
        &["ctrl-shift-n"],
    ),
    (
        "moveWordForwardAndModifySelection",
        "Move Word Forward Extending Selection",
        &["ctrl-alt-shift-f"],
    ),
    (
        "moveWordBackwardAndModifySelection",
        "Move Word Backward Extending Selection",
        &["ctrl-alt-shift-b"],
    ),
    (
        "moveWordLeftAndModifySelection",
        "Move Word Left Extending Selection",
        &[],
    ),
    (
        "moveWordRightAndModifySelection",
        "Move Word Right Extending Selection",
        &[],
    ),
    (
        "moveToLeftEndOfLineAndModifySelection",
        "Move to Left End of Line Extending Selection",
        &[],
    ),
    (
        "moveToRightEndOfLineAndModifySelection",
        "Move to Right End of Line Extending Selection",
        &[],
    ),
    (
        "moveToBeginningOfParagraphAndModifySelection",
        "Move to Beginning of Paragraph Extending Selection",
        &["ctrl-shift-a"],
    ),
    (
        "moveToEndOfParagraphAndModifySelection",
        "Move to End of Paragraph Extending Selection",
        &["ctrl-shift-e"],
    ),
    (
        "moveParagraphBackwardAndModifySelection",
        "Move Paragraph Backward Extending Selection",
        &[],
    ),
    (
        "moveParagraphForwardAndModifySelection",
        "Move Paragraph Forward Extending Selection",
        &[],
    ),
    (
        "pageUpAndModifySelection",
        "Move Page Up Extending Selection",
        &[],
    ),
    (
        "pageDownAndModifySelection",
        "Move Page Down Extending Selection",
        &["ctrl-shift-v"],
    ),
    (
        "moveToBeginningOfDocumentAndModifySelection",
        "Move to Beginning of Document Extending Selection",
        &[],
    ),
    (
        "moveToEndOfDocumentAndModifySelection",
        "Move to End of Document Extending Selection",
        &[],
    ),
    ("deleteWordBackward", "Delete Word Backward", &[]),
    ("deleteWordForward", "Delete Word Forward", &[]),
    (
        "deleteToBeginningOfLine",
        "Delete to Beginning of Line",
        &[],
    ),
    ("deleteToEndOfLine", "Delete to End of Line", &[]),
    (
        "deleteToBeginningOfParagraph",
        "Delete to Beginning of Paragraph",
        &[],
    ),
    (
        "deleteToEndOfParagraph",
        "Delete to End of Paragraph",
        &["ctrl-k"],
    ),
    ("transpose", "Transpose", &["ctrl-t"]),
    ("yank", "Yank", &["ctrl-y"]),
    ("scrollLineUp", "Scroll Line Up", &[]),
    ("scrollLineDown", "Scroll Line Down", &[]),
    ("scrollPageUp", "Scroll Page Up", &[]),
    ("scrollPageDown", "Scroll Page Down", &[]),
    (
        "scrollToBeginningOfDocument",
        "Scroll to Beginning of Document",
        &[],
    ),
    ("scrollToEndOfDocument", "Scroll to End of Document", &[]),
];
