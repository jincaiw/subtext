//! The system spell checker, and the settings that turn checking on.
//!
//! CotEditor does not spell-check anything itself: it sets `NSTextView`'s
//! `isContinuousSpellCheckingEnabled` and lets AppKit underline misspellings
//! with a red squiggle. The words come from `NSSpellChecker`, the dictionary is
//! whatever the user installed in System Settings, and the languages are the
//! system's — none of which can be reproduced from the text alone.
//!
//! So this module is the macOS half of the feature: [`SystemSpellChecker`] asks
//! `NSSpellChecker` and nothing else. The decisions worth testing live in
//! `subtext_core::spelling`, which has no platform code at all. On Linux and
//! Windows [`SystemSpellChecker`] reports nothing and
//! [`available`] says so, which is what makes the menu items explain
//! themselves instead of silently doing nothing.
//!
//! `NSSpellChecker` is called through `objc2-app-kit`, which the dependency
//! graph already carries (GPUI uses it for its own AppKit work), so this adds no
//! new native code to the build.

use std::ops::Range;

use subtext_core::spelling::SpellChecker;

/// Whether this build has a system spell checker at all.
pub fn available() -> bool {
    cfg!(target_os = "macos")
}

/// The system spell checker.
pub struct SystemSpellChecker;

impl SystemSpellChecker {
    pub fn new() -> Self {
        Self
    }
}

impl Default for SystemSpellChecker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    use objc2_app_kit::NSSpellChecker;
    use objc2_foundation::{NSRange, NSString};

    impl SpellChecker for SystemSpellChecker {
        /// Every misspelling `NSSpellChecker` reports for `text`.
        ///
        /// The checker's own loop, as AppKit documents it: ask from an offset,
        /// get the next misspelled range, continue after it. `NSNotFound` ends
        /// the walk. The document tag is `0`, the "no document" tag, because
        /// this project does not keep per-document spell state.
        fn misspellings(&self, text: &str) -> Vec<Range<usize>> {
            if text.is_empty() {
                return Vec::new();
            }
            let checker = NSSpellChecker::sharedSpellChecker();
            let document = NSString::from_str(text);
            let language = checker.language();
            let mut found = Vec::new();
            let mut start = 0usize;
            while start < text.len() {
                let mut word_count: isize = 0;
                let range = unsafe {
                    checker.checkSpellingOfString_startingAt_language_wrap_inSpellDocumentWithTag_wordCount(
                        &document,
                        start as isize,
                        Some(&language),
                        false,
                        0,
                        &mut word_count,
                    )
                };
                // `NSNotFound` is `NSIntegerMax`, which is what ends the walk.
                // `NSNotFound` is `NSIntegerMax`, which is what ends the walk;
                // any location at or past the end means the same.
                if range.location >= text.len() {
                    break;
                }
                let location = range.location;
                let length = range.length;
                if length == 0 {
                    start = location + 1;
                    continue;
                }
                found.push(location..location + length);
                start = location + length;
            }
            found
        }

        /// What the checker suggests for `word`, best first.
        fn guesses(&self, word: &str) -> Vec<String> {
            let checker = NSSpellChecker::sharedSpellChecker();
            let document = NSString::from_str(word);
            let language = checker.language();
            let whole = NSRange {
                location: 0,
                length: word.encode_utf16().count(),
            };
            let guesses = checker.guessesForWordRange_inString_language_inSpellDocumentWithTag(
                whole,
                &document,
                Some(&language),
                0,
            );
            // `None` means "no suggestions", not "no dictionary": AppKit
            // returns nil rather than an empty array for a word it accepts.
            guesses
                .iter()
                .flat_map(|guesses| guesses.iter())
                .map(|guess| guess.to_string())
                .collect()
        }
    }
}

#[cfg(not(target_os = "macos"))]
impl SpellChecker for SystemSpellChecker {
    fn misspellings(&self, _: &str) -> Vec<Range<usize>> {
        Vec::new()
    }

    fn guesses(&self, _: &str) -> Vec<String> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The trait is implemented on every platform, so the menu can call it
    /// without a `cfg` at each site.
    #[test]
    fn a_checker_exists_on_every_supported_system() {
        let checker = SystemSpellChecker::new();
        // Empty text never has a misspelling, on any platform.
        assert!(checker.misspellings("").is_empty());
        assert!(checker.guesses("").is_empty());
    }

    /// On macOS the system dictionary really answers. This is the only test that
    /// proves the `objc2` call is wired correctly; it is skipped elsewhere,
    /// where there is no dictionary to ask.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_system_dictionary_reports_a_misspelling() {
        let checker = SystemSpellChecker::new();
        let text = "This is a mispeled wrod.";
        let found = checker.misspellings(text);
        let words: Vec<&str> = found.iter().map(|range| &text[range.clone()]).collect();
        assert_eq!(words, vec!["mispeled", "wrod"], "the system's own verdict");
        // And it can suggest a correction for one of them.
        let guesses = checker.guesses("mispeled");
        assert!(
            guesses.iter().any(|guess| guess == "misspelled"),
            "expected a correction, got {guesses:?}"
        );
    }
}
