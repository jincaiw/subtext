//! The system *Text Replacement* dictionary.
//!
//! *Edit ▸ Substitutions ▸ Replace Text* rewrites the selection with the user's
//! Text Replacement list — System Settings ▸ Keyboard ▸ Text on macOS, and the
//! equivalent on the other two systems. AppKit reaches it through
//! `NSTextView.replaceTextInSelection:`, a responder action whose rules this
//! project measured against a live text view (see
//! `subtext_core::textops::replace_text`).
//!
//! The list itself lives in the global preferences domain under
//! `NSUserDictionaryReplacementItems`, an array of `{on, replace, with}`
//! dictionaries. Reading it needs no framework: `plutil` is part of macOS and
//! prints exactly that one key as JSON, which is why this module shells out the
//! way [`crate::file_browser`] does for `gio` and `powershell`.
//!
//! Windows keeps the same idea in `HKCU\Software\Microsoft\Speech_OneCore\…`
//! and Linux has no system-wide list at all, so both return `None` — the menu
//! item stays and says why rather than pretending to have rewritten anything.

use subtext_core::textops::TextReplacement;

/// The system's replacement list, or `None` when the platform has none.
///
/// `Some(vec![])` means the system *has* a list and it is empty, which is a
/// different message from "this platform has no such list": the first is
/// something the reader can fix in System Settings.
pub fn text_replacements() -> Option<Vec<TextReplacement>> {
    // Two definitions rather than one `if cfg!(…)`: the function this calls
    // only exists on macOS, and `cfg!` is a runtime boolean, so the call would
    // still have to type-check — and fail — on the other two targets.
    // `tools/check-cfg-guards.py` guards this shape.
    #[cfg(target_os = "macos")]
    fn platform() -> Option<Vec<TextReplacement>> {
        macos_replacements()
    }

    #[cfg(not(target_os = "macos"))]
    fn platform() -> Option<Vec<TextReplacement>> {
        None
    }

    platform()
}

#[cfg(target_os = "macos")]
fn macos_replacements() -> Option<Vec<TextReplacement>> {
    // `plutil` prints one key of a plist as JSON. Reading the file directly
    // would need a plist parser, and `defaults export` cannot print a single
    // key — this is the shortest path to the same bytes.
    let home = std::env::var_os("HOME")?;
    let plist = std::path::PathBuf::from(home).join("Library/Preferences/.GlobalPreferences.plist");
    let output = std::process::Command::new("plutil")
        .args([
            "-extract",
            "NSUserDictionaryReplacementItems",
            "json",
            "-o",
            "-",
        ])
        .arg(&plist)
        .output()
        .ok()?;
    if !output.status.success() {
        // A machine that has never opened the Text pane has no such key; that
        // is an empty list, not a failure.
        return Some(Vec::new());
    }
    let text = String::from_utf8(output.stdout).ok()?;
    Some(parse(&text))
}

/// Read the JSON `plutil` printed.
///
/// Kept separate from the process call so the parsing is testable: the shape is
/// `[{"replace": "shi", "with": "⑩", "on": 1}, …]`, and an entry is used only
/// when it is switched on and both sides are non-empty — AppKit does the same,
/// which is why an `on = 0` entry never fires.
pub fn parse(json: &str) -> Vec<TextReplacement> {
    let Ok(items) = serde_json::from_str::<Vec<serde_json::Value>>(json) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|item| {
            // `plutil` prints the switch as the integer the plist holds
            // (`on = 1`), not as a JSON boolean, so both shapes are read.
            let on = match item.get("on") {
                Some(serde_json::Value::Bool(on)) => *on,
                Some(serde_json::Value::Number(on)) => on.as_i64().unwrap_or(1) != 0,
                Some(serde_json::Value::String(on)) => on != "0",
                _ => true,
            };
            if !on {
                return None;
            }
            let replace = item.get("replace")?.as_str()?.to_string();
            let with = item.get("with")?.as_str()?.to_string();
            (!replace.is_empty() && !with.is_empty()).then_some(TextReplacement { replace, with })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shape `plutil -extract … json` prints, including an entry that is
    /// switched off.
    #[test]
    fn the_system_list_is_read_in_plutils_shape() {
        let json = r#"[{"replace":"shi","with":"⑩","on":1},
                       {"replace":"jiu","with":"⑨","on":1},
                       {"replace":"off","with":"X","on":0}]"#;
        let replacements = parse(json);
        assert_eq!(
            replacements,
            vec![
                TextReplacement {
                    replace: "shi".into(),
                    with: "⑩".into()
                },
                TextReplacement {
                    replace: "jiu".into(),
                    with: "⑨".into()
                },
            ],
            "a switched-off entry must not be used"
        );
    }

    /// `on` is optional in the file; an entry without it is on.
    #[test]
    fn an_entry_without_the_switch_is_on() {
        let replacements = parse(r#"[{"replace":"a","with":"b"}]"#);
        assert_eq!(replacements.len(), 1);
    }

    /// Empty sides and malformed JSON yield nothing rather than a panic: the
    /// file belongs to the system and this code only reads it.
    #[test]
    fn malformed_or_empty_entries_are_skipped() {
        assert!(parse("not json").is_empty());
        assert!(parse("[]").is_empty());
        assert!(parse(r#"[{"replace":"","with":"x","on":1}]"#).is_empty());
        assert!(parse(r#"[{"replace":"x","with":"","on":1}]"#).is_empty());
        assert!(parse(r#"[{"replace":"x","on":1}]"#).is_empty());
    }
}
