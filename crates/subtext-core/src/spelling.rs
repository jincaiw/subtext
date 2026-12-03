//! Spell checking, as far as it can be described without a window system.
//!
//! CotEditor does not spell-check itself: it turns on `NSTextView`'s checking
//! and lets AppKit underline the words. The words come from the system's spell
//! checker, the dictionary and the language list are the user's, and there is
//! no way to reproduce that from text alone — so this module holds the part
//! that *is* reproducible (which text to read, how to keep the reported ranges
//! usable by a renderer) and leaves the words to a [`SpellChecker`].
//!
//! Splitting it this way means the interesting decisions are tested without a
//! dictionary: a check of a selection must not report a word outside it, a
//! word split across the selection edge must not be reported as two halves, and
//! ranges must stay on character boundaries.

use std::ops::Range;

/// Whatever can say which words are misspelled.
///
/// The macOS implementation asks `NSSpellChecker`; the other platforms have no
/// system dictionary, so they report nothing and the command says why.
pub trait SpellChecker {
    /// Misspelled ranges in `text`, in bytes, in ascending order.
    ///
    /// Implementations are allowed to return ranges outside `text`'s length or
    /// on a non-character boundary — [`misspellings`] cleans that up rather
    /// than trusting every backend to be careful.
    fn misspellings(&self, text: &str) -> Vec<Range<usize>>;

    /// What the checker suggests for a misspelled word, best first.
    fn guesses(&self, word: &str) -> Vec<String>;
}

/// The part of `text` a spell check reads.
///
/// CotEditor checks the selection when there is one and the whole document
/// otherwise, which is what *Edit ▸ Spelling ▸ Check Spelling* does.
pub fn checked_region(text: &str, selection: &Range<usize>) -> Range<usize> {
    if selection.is_empty() {
        return 0..text.len();
    }
    let start = floor_char_boundary(text, selection.start.min(text.len()));
    let end = floor_char_boundary(text, selection.end.min(text.len()));
    start..end.max(start)
}

/// The misspelled ranges inside `region`, as byte ranges into `text`.
///
/// A backend reports what it likes; this keeps only what a renderer can paint:
/// ranges that fall inside `region`, sit on character boundaries, and are not
/// empty. A word that the region cuts in half is dropped rather than underlined
/// halfway — the same reason the selection transforms read their context from
/// the whole document.
pub fn misspellings(
    checker: &dyn SpellChecker,
    text: &str,
    region: &Range<usize>,
) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = checker
        .misspellings(text)
        .into_iter()
        .filter(|range| {
            range.start < range.end
                && range.start >= region.start
                && range.end <= region.end
                && text.is_char_boundary(range.start)
                && text.is_char_boundary(range.end)
        })
        .collect();
    found.sort_by_key(|range| range.start);
    found.dedup();
    found
}

/// The words at `ranges`, in order, for a suggestions list.
/// The word under `caret`, or `None` when the caret is not in one.
///
/// A word here is the run of letters, digits and underscores around the caret,
/// which is what `NSSpellChecker` treats as a word for its guess panel. The
/// caret may sit at either end of the run — clicking just past a word should
/// still offer guesses for it — and inside a multi-byte character resolves to
/// that character's start rather than panicking on a bad boundary.
pub fn word_at(text: &str, caret: usize) -> Option<String> {
    word_range_at(text, caret).map(|range| text[range].to_string())
}

/// The byte range of the word under `caret`.
pub fn word_range_at(text: &str, caret: usize) -> Option<Range<usize>> {
    let caret = floor_char_boundary(text, caret.min(text.len()));
    let start = text[..caret]
        .char_indices()
        .rev()
        .take_while(|(_, character)| is_word_character(*character))
        .last()
        .map(|(index, _)| index)
        .unwrap_or(caret);
    let end = text[caret..]
        .char_indices()
        .take_while(|(_, character)| is_word_character(*character))
        .last()
        .map(|(index, character)| caret + index + character.len_utf8())
        .unwrap_or(caret);
    if start == end {
        return None;
    }
    Some(start..end)
}

/// The word that just finished, if the caret sits right after one.
///
/// This is the trigger for automatic spelling correction: a native text view
/// corrects a word when the reader leaves it — by typing a space, punctuation, or
/// by moving the caret — not while it is still being typed. So the caller passes
/// the text as it now stands and the caret's offset, and this answers "the caret
/// is immediately after a word, here it is" or nothing.
///
/// The character before the word must be a boundary rather than another word
/// character, which is what makes this a *finished* word: typing `hel` then `lo`
/// has not finished `hello`, and correcting it on every keystroke would fight the
/// reader.
pub fn word_just_finished(text: &str, caret: usize) -> Option<Range<usize>> {
    let caret = floor_char_boundary(text, caret.min(text.len()));
    // The character before the caret must end a word, so walk back over
    // non-word characters first: `"hello "` finishes `hello`, `"hello"` (caret at
    // the end of the buffer, still typing) does not.
    let mut end = caret;
    let mut saw_boundary = false;
    for (index, character) in text[..caret].char_indices().rev() {
        if is_word_character(character) {
            end = index + character.len_utf8();
            break;
        }
        saw_boundary = true;
        end = index;
    }
    if !saw_boundary {
        return None;
    }
    let range = word_range_at(text, end)?;
    // A word with no letters is not a word to correct: `123` and `_` are not
    // misspellings, and the dictionary has no opinion on them.
    if !text[range.clone()].chars().any(char::is_alphabetic) {
        return None;
    }
    Some(range)
}

/// Whether `character` counts as part of a word, as the dictionary sees it.
fn is_word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

pub fn words_at<'a>(text: &'a str, ranges: &[Range<usize>]) -> Vec<&'a str> {
    ranges
        .iter()
        .filter_map(|range| text.get(range.clone()))
        .collect()
}

/// Whether `offset` starts a word — the caret positions a suggestion menu can
/// usefully be opened at.
///
/// A misspelling is only actionable when the caret is inside it, which is what
/// CotEditor's *Show Spelling and Grammar* panel and the context menu both key
/// off.
pub fn misspelling_at(ranges: &[Range<usize>], caret: usize) -> Option<Range<usize>> {
    ranges
        .iter()
        .find(|range| range.start <= caret && caret <= range.end)
        .cloned()
}

fn floor_char_boundary(text: &str, mut index: usize) -> usize {
    if index >= text.len() {
        return text.len();
    }
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A checker that reports fixed ranges, so the driver can be tested without
    /// a dictionary.
    struct Fixed(Vec<Range<usize>>);

    impl SpellChecker for Fixed {
        fn misspellings(&self, _: &str) -> Vec<Range<usize>> {
            self.0.clone()
        }

        fn guesses(&self, _: &str) -> Vec<String> {
            Vec::new()
        }
    }

    #[test]
    fn a_check_reads_the_selection_or_the_whole_document() {
        let text = "one two";
        assert_eq!(checked_region(text, &(4..4)), 0..7);
        assert_eq!(checked_region(text, &(4..7)), 4..7);
        // Out-of-range and mid-character offsets are pulled back, not trusted.
        assert_eq!(checked_region(text, &(99..99)), 0..7);
        assert_eq!(checked_region("中文", &(1..2)), 0..0);
    }

    #[test]
    fn only_ranges_inside_the_region_survive() {
        let text = "teh cat iz happy";
        // "teh" 0..3, "iz" 8..10.
        let checker = Fixed(vec![0..3, 8..10]);
        assert_eq!(misspellings(&checker, text, &(0..16)), vec![0..3, 8..10]);
        assert_eq!(misspellings(&checker, text, &(4..16)), vec![8..10]);
        assert_eq!(misspellings(&checker, text, &(0..3)), vec![0..3]);
        // A range the region cuts is dropped, not clipped.
        assert_eq!(misspellings(&checker, text, &(1..16)), vec![8..10]);
    }

    #[test]
    fn ranges_are_cleaned_up_and_ordered() {
        let text = "ab cd ef";
        let checker = Fixed(vec![6..8, 0..2, 0..2, 2..2, 0..99]);
        // The duplicate is removed, the empty range dropped, the out-of-range
        // one dropped, and the rest sorted.
        assert_eq!(misspellings(&checker, text, &(0..8)), vec![0..2, 6..8]);
    }

    #[test]
    fn a_range_on_a_non_character_boundary_is_dropped() {
        let text = "中文";
        // Byte 1 is inside '中', so this range cannot be painted.
        // One range, built through an iterator: `vec![1..4]` would be read by
        // `clippy::single_range_in_vec_init` as a mistake for `vec![1; 4]`, and
        // `Vec::new` + `push` trips `vec_init_then_push`. The test wants a
        // one-element list of ranges, which is what this says.
        let checker = Fixed(std::iter::once(1..4).collect());
        assert!(misspellings(&checker, text, &(0..6)).is_empty());
    }

    #[test]
    fn a_word_counts_as_finished_only_after_a_boundary() {
        // A space finishes the word before it.
        assert_eq!(
            word_just_finished("the mispeled ", 13).map(|r| &"the mispeled "[r]),
            Some("mispeled")
        );
        // Punctuation does too.
        assert_eq!(
            word_just_finished("mispeled.", 9).map(|r| &"mispeled."[r]),
            Some("mispeled")
        );
        // Still typing the word: no boundary yet, so nothing to correct.
        assert_eq!(word_just_finished("mispeled", 8), None);
        // Nothing typed at all.
        assert_eq!(word_just_finished("", 0), None);
        assert_eq!(word_just_finished("   ", 3), None);
        // A number is not a word the dictionary corrects.
        assert_eq!(word_just_finished("123 ", 4), None);
        assert_eq!(word_just_finished("__ ", 3), None);
    }

    /// The range must be the word alone, not the boundary that finished it.
    #[test]
    fn the_finished_word_range_excludes_the_boundary() {
        let text = "a mispeled, more";
        let range = word_just_finished(text, 11).expect("the finished word");
        assert_eq!(&text[range], "mispeled");
    }

    #[test]
    fn a_caret_in_a_word_finds_that_word() {
        let text = "the mispeled wrod here";
        // Inside "mispeled".
        assert_eq!(word_at(text, 6).as_deref(), Some("mispeled"));
        // At the start of the word and at its end both count: clicking just
        // past a word should still offer guesses for it.
        assert_eq!(word_at(text, 4).as_deref(), Some("mispeled"));
        assert_eq!(word_at(text, 12).as_deref(), Some("mispeled"));
        // A caret on the space after a word belongs to the word before it, which
        // is what makes clicking past a word offer guesses for it.
        assert_eq!(word_at(text, 12).as_deref(), Some("mispeled"));
        // Text with no word characters at all has no word.
        assert_eq!(word_at("   ", 1), None);
        assert_eq!(word_at("...!", 2), None);
        // The word after the space.
        assert_eq!(word_at(text, 13).as_deref(), Some("wrod"));
        // Underscores and digits are part of a word, as in the dictionary.
        assert_eq!(word_at("a foo_bar2 b", 5).as_deref(), Some("foo_bar2"));
    }

    /// A caret inside a multi-byte character must not panic, and it belongs to
    /// that character's word.
    #[test]
    fn a_caret_inside_a_multibyte_character_still_finds_its_word() {
        let text = "中文词 and more";
        let range = word_range_at(text, 1).expect("the CJK word");
        assert_eq!(&text[range], "中文词");
    }

    #[test]
    fn an_empty_document_has_no_word() {
        assert_eq!(word_at("", 0), None);
        assert_eq!(word_range_at("", 0), None);
        // A caret past the end is clamped rather than panicking.
        assert_eq!(word_at("word", 99).as_deref(), Some("word"));
    }

    #[test]
    fn words_and_the_caret_look_up_what_was_reported() {
        let text = "teh cat";
        let ranges: Vec<Range<usize>> = std::iter::once(0..3).collect();
        assert_eq!(words_at(text, &ranges), vec!["teh"]);
        assert_eq!(misspelling_at(&ranges, 0), Some(0..3));
        assert_eq!(misspelling_at(&ranges, 2), Some(0..3));
        assert_eq!(misspelling_at(&ranges, 3), Some(0..3));
        assert_eq!(misspelling_at(&ranges, 4), None);
    }
}
