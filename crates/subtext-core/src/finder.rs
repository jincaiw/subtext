//! Find and replace for the find bar: one query, one replacement, in the
//! flavour CotEditor's **Find** menu uses.
//!
//! The *Multiple Replace* sheet runs a whole table of rules instead, and its
//! model lives in [`crate::multireplace`].

use std::ops::Range;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;
use unicode_segmentation::UnicodeSegmentation;

use regex::{Regex, RegexBuilder};

use crate::textops::CommentDelimiters;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindOptions {
    /// Treat the query as a regular expression.
    pub regex: bool,
    pub case_sensitive: bool,
    /// Match canonically equivalent characters only when false. The default is
    /// false, matching Foundation's ordinary textual search; true is CotEditor's
    /// *Distinguish characters strictly*.
    pub distinguish_characters_strictly: bool,
    /// Ignore combining diacritical marks in textual queries.
    pub ignore_diacritics: bool,
    /// Treat East Asian full-width and half-width forms as equivalent.
    pub ignore_width: bool,
    /// Match only at word boundaries. Ignored for regex queries, where the
    /// pattern is expected to spell out its own boundaries.
    pub whole_word: bool,
    /// Continue from the other end of the document when no match remains.
    pub wrap_around: bool,
    /// Interpret `\n`, `\t`, `\r` and `\0` in a non-regex query.
    pub escape_sequences: bool,
    /// Restrict matches to the current selection.
    pub in_selection: bool,
    /// Let `.` match line separators — upstream's *Dot matches line separators*
    /// (`findRegexIsSingleline`).
    pub singleline: bool,
    /// Let `^` and `$` match the start and end of lines — upstream's
    /// *Anchors match lines* (`findRegexIsMultiline`).
    pub multiline: bool,
}

impl Default for FindOptions {
    fn default() -> Self {
        Self {
            regex: false,
            case_sensitive: false,
            distinguish_characters_strictly: false,
            ignore_diacritics: false,
            ignore_width: false,
            whole_word: false,
            wrap_around: true,
            escape_sequences: false,
            in_selection: false,
            // Upstream's defaults: `findRegexIsSingleline: false`,
            // `findRegexIsMultiline: true`.
            singleline: false,
            multiline: true,
        }
    }
}

/// The text-only equivalences requested by CotEditor's textual-search options.
#[derive(Debug, Clone, Copy)]
struct SearchTransform {
    distinguish_characters_strictly: bool,
    ignore_diacritics: bool,
    ignore_width: bool,
}

impl SearchTransform {
    fn from_options(options: &FindOptions) -> Option<Self> {
        (!options.regex
            && (!options.distinguish_characters_strictly
                || options.ignore_diacritics
                || options.ignore_width))
            .then_some(Self {
                distinguish_characters_strictly: options.distinguish_characters_strictly,
                ignore_diacritics: options.ignore_diacritics,
                ignore_width: options.ignore_width,
            })
    }

    fn apply(self, source: &str) -> String {
        let width_folded = if self.ignore_width {
            width_fold(source)
        } else {
            source.to_owned()
        };
        if self.ignore_diacritics || !self.distinguish_characters_strictly {
            width_folded
                .nfd()
                .filter(|ch| !self.ignore_diacritics || !is_combining_mark(*ch))
                .collect()
        } else {
            width_folded
        }
    }
}

/// Map regex byte ranges in a normalized string back to its source text.
#[derive(Debug)]
struct MappedText {
    text: String,
    segments: Vec<MappedSegment>,
    source_len: usize,
}

#[derive(Debug)]
struct MappedSegment {
    output: Range<usize>,
    source: Range<usize>,
}

impl MappedText {
    fn new(source: &str, transform: SearchTransform) -> Self {
        let mut text = String::with_capacity(source.len());
        let mut segments = Vec::new();
        for (source_start, grapheme) in source.grapheme_indices(true) {
            let output_start = text.len();
            text.push_str(&transform.apply(grapheme));
            if text.len() > output_start {
                segments.push(MappedSegment {
                    output: output_start..text.len(),
                    source: source_start..source_start + grapheme.len(),
                });
            }
        }
        Self {
            text,
            segments,
            source_len: source.len(),
        }
    }

    fn output_start_for_source(&self, offset: usize) -> usize {
        self.segments
            .iter()
            .find(|segment| segment.source.end > offset)
            .map_or(self.text.len(), |segment| segment.output.start)
    }

    fn output_end_for_source(&self, offset: usize) -> usize {
        self.segments
            .iter()
            .rev()
            .find(|segment| segment.source.start < offset)
            .map_or(0, |segment| segment.output.end)
    }

    fn source_range_for_output(&self, range: Range<usize>) -> Range<usize> {
        if range.is_empty() {
            let offset = self
                .segments
                .iter()
                .find(|segment| segment.output.end > range.start)
                .map_or(self.source_len, |segment| segment.source.start);
            return offset..offset;
        }
        let first = self
            .segments
            .iter()
            .find(|segment| segment.output.end > range.start)
            .expect("nonempty output range has a source segment");
        let last = self
            .segments
            .iter()
            .rev()
            .find(|segment| segment.output.start < range.end)
            .expect("nonempty output range has a source segment");
        first.source.start..last.source.end
    }
}

/// Normalize only East Asian width forms. NFKC is applied to the Unicode
/// Halfwidth and Fullwidth Forms block plus ideographic space, avoiding the
/// unrelated compatibility folds (ligatures, circled letters, superscripts)
/// that a whole-string NFKC pass would introduce.
fn width_fold(source: &str) -> String {
    fn is_width_variant(ch: char) -> bool {
        ch == '\u{3000}'
            || ('\u{ff01}'..='\u{ff9f}').contains(&ch)
            || ('\u{ffe0}'..='\u{ffe6}').contains(&ch)
    }

    let mut out = String::with_capacity(source.len());
    let mut run = String::new();
    for ch in source.chars() {
        if is_width_variant(ch) {
            run.push(ch);
        } else {
            if !run.is_empty() {
                out.extend(run.nfkc());
                run.clear();
            }
            out.push(ch);
        }
    }
    if !run.is_empty() {
        out.extend(run.nfkc());
    }
    out
}

/// A compiled search that can be reused across keystrokes.
#[derive(Debug)]
pub struct Searcher {
    regex: Regex,
    /// Textual-only normalization, with result ranges mapped back to source.
    transform: Option<SearchTransform>,
    /// The pattern was empty, so nothing can ever match.
    empty: bool,
}

impl Searcher {
    /// Compile `query` under `options`. A malformed regex is reported as an
    /// error so the find bar can show it instead of silently matching nothing.
    pub fn new(query: &str, options: &FindOptions) -> Result<Self, regex::Error> {
        let transform = SearchTransform::from_options(options);
        if query.is_empty() {
            return Ok(Self {
                regex: Regex::new("").expect("empty pattern is valid"),
                transform,
                empty: true,
            });
        }
        let pattern = if options.regex {
            query.to_string()
        } else {
            let mut literal = if options.escape_sequences {
                unescape(query)
            } else {
                query.to_string()
            };
            if let Some(transform) = transform {
                literal = transform.apply(&literal);
            }
            if literal.is_empty() {
                return Ok(Self {
                    regex: Regex::new("").expect("empty pattern is valid"),
                    transform,
                    empty: true,
                });
            }
            literal = regex::escape(&literal);
            if options.whole_word {
                literal = format!(r"\b{literal}\b");
            }
            literal
        };
        let regex = RegexBuilder::new(&pattern)
            .case_insensitive(!options.case_sensitive)
            .multi_line(options.multiline)
            .dot_matches_new_line(options.singleline)
            .build()?;
        Ok(Self {
            regex,
            transform,
            empty: false,
        })
    }

    /// Every match in `text`, in document order and non-overlapping.
    pub fn find_all(&self, text: &str, scope: &Range<usize>) -> Vec<Range<usize>> {
        self.find_all_with_captures(text, scope)
            .iter()
            .map(|captures| captures[0].clone().expect("group 0 always participates"))
            .collect()
    }

    /// Every match with its capture groups, in document order.
    ///
    /// Group 0 is the whole match; the remaining entries follow the pattern's
    /// capture groups, `None` where a group did not participate in that match.
    /// A literal search has exactly one group, so every entry is
    /// `[Some(range)]` — the result table's highlighter keys off the group
    /// count either way, the way upstream's `numberOfCaptureGroups + 1`
    /// colours do.
    pub fn find_all_with_captures(
        &self,
        text: &str,
        scope: &Range<usize>,
    ) -> Vec<Vec<Option<Range<usize>>>> {
        if self.empty {
            return Vec::new();
        }
        let start = scope.start.min(text.len());
        let end = scope.end.min(text.len());
        if start >= end {
            return Vec::new();
        }

        if let Some(transform) = self.transform {
            let mapped = MappedText::new(text, transform);
            let output_start = mapped.output_start_for_source(start);
            let output_end = mapped.output_end_for_source(end);
            if output_start >= output_end {
                return Vec::new();
            }
            let mut results: Vec<Vec<Option<Range<usize>>>> = Vec::new();
            for captures in self
                .regex
                .captures_iter(&mapped.text[output_start..output_end])
            {
                let groups: Vec<Option<Range<usize>>> = captures
                    .iter()
                    .map(|group| {
                        group.map(|matched| {
                            mapped.source_range_for_output(
                                output_start + matched.start()..output_start + matched.end(),
                            )
                        })
                    })
                    .collect();
                let start_range = groups[0].as_ref().expect("group 0 always participates");
                if results
                    .last()
                    .is_some_and(|previous| previous[0].as_ref() == Some(start_range))
                {
                    continue;
                }
                results.push(groups);
            }
            return results;
        }

        let haystack = &text[start..end];
        self.regex
            .captures_iter(haystack)
            .map(|captures| {
                captures
                    .iter()
                    .map(|group| {
                        group.map(|matched| start + matched.start()..start + matched.end())
                    })
                    .collect()
            })
            .collect()
    }

    /// The first match at or after `from`, wrapping when enabled.
    pub fn find_next(
        &self,
        text: &str,
        from: usize,
        scope: &Range<usize>,
        wrap_around: bool,
    ) -> Option<Range<usize>> {
        if self.empty {
            return None;
        }
        let start = scope.start.min(text.len());
        let end = scope.end.min(text.len());
        let from = from.clamp(start, end);
        if self.transform.is_some() {
            let matches = self.find_all(text, scope);
            return matches
                .iter()
                .find(|range| range.start >= from)
                .cloned()
                .or_else(|| wrap_around.then(|| matches.first().cloned()).flatten());
        }

        if let Some(found) = self.regex.find_at(text, from)
            && found.start() >= from
            && found.end() <= end
        {
            return Some(found.start()..found.end());
        }
        if wrap_around {
            let found = self.regex.find_at(text, start)?;
            if found.end() <= end {
                return Some(found.start()..found.end());
            }
        }
        None
    }

    /// Expand a replacement pattern against the capture groups of `range`.
    ///
    /// `range` must be a match this searcher produced. `$1`, `${name}` and
    /// `$$` follow `regex`'s syntax. Returns `None` when the range is not a
    /// match after all, which can only happen if the text changed underneath.
    pub fn expand(&self, text: &str, range: &Range<usize>, replacement: &str) -> Option<String> {
        let slice = text.get(range.clone())?;
        let transformed;
        let slice = if let Some(transform) = self.transform {
            transformed = MappedText::new(slice, transform);
            transformed.text.as_str()
        } else {
            slice
        };
        let captures = self.regex.captures(slice)?;
        let mut out = String::with_capacity(replacement.len());
        captures.expand(replacement, &mut out);
        Some(out)
    }

    /// The last match that ends at or before `from`, wrapping when enabled.
    pub fn find_previous(
        &self,
        text: &str,
        from: usize,
        scope: &Range<usize>,
        wrap_around: bool,
    ) -> Option<Range<usize>> {
        if self.empty {
            return None;
        }
        let start = scope.start.min(text.len());
        let end = scope.end.min(text.len());
        let limit = from.clamp(start, end);
        if self.transform.is_some() {
            let matches = self.find_all(text, scope);
            return matches
                .iter()
                .rev()
                .find(|range| range.end <= limit)
                .cloned()
                .or_else(|| wrap_around.then(|| matches.last().cloned()).flatten());
        }

        let mut best: Option<Range<usize>> = None;
        for found in self.regex.find_iter(&text[start..limit]) {
            best = Some(start + found.start()..start + found.end());
        }
        if best.is_some() {
            return best;
        }
        if wrap_around {
            let mut last = None;
            for found in self.regex.find_iter(&text[start..end]) {
                last = Some(start + found.start()..start + found.end());
            }
            return last;
        }
        None
    }
}

/// Expand `\n`, `\t`, `\r`, `\0` and `\\` in a literal query.
pub fn unescape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('0') => out.push('\0'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// How a replacement pattern is interpreted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReplacementSyntax {
    /// `$1`, `${name}` and `$$` as `regex` defines them.
    #[default]
    Regex,
    /// Insert the text verbatim; `$` has no meaning.
    Literal,
}

/// Replace every match in `text`.
pub fn replace_all(
    text: &str,
    searcher: &Searcher,
    replacement: &str,
    syntax: ReplacementSyntax,
    scope: &Range<usize>,
) -> (String, usize) {
    let matches = searcher.find_all(text, scope);
    if matches.is_empty() {
        return (text.to_string(), 0);
    }
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    for m in &matches {
        out.push_str(&text[cursor..m.start]);
        match syntax {
            // `expand` is what turns `$1` into the captured text.
            ReplacementSyntax::Regex => {
                if let Some(expanded) = searcher.expand(text, m, replacement) {
                    out.push_str(&expanded);
                }
            }
            ReplacementSyntax::Literal => out.push_str(replacement),
        }
        cursor = m.end;
    }
    out.push_str(&text[cursor..]);
    (out, matches.len())
}

/// Replace one match, returning the new text and where the caret should sit.
pub fn replace_one(
    text: &str,
    searcher: &Searcher,
    replacement: &str,
    syntax: ReplacementSyntax,
    range: &Range<usize>,
) -> (String, usize) {
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..range.start]);
    let inserted = match syntax {
        ReplacementSyntax::Regex => searcher
            .expand(text, range, replacement)
            .unwrap_or_default(),
        ReplacementSyntax::Literal => replacement.to_string(),
    };
    let caret = range.start + inserted.len();
    out.push_str(&inserted);
    out.push_str(&text[range.end..]);
    (out, caret)
}

/// Whether `delimiters` can be used to comment out a document.
pub fn supports_comments(delimiters: &CommentDelimiters) -> bool {
    delimiters.inline.is_some() || delimiters.block.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_bounded_scope_still_reports_offsets_into_the_whole_text() {
        // What *In Selection* rests on: the search is narrowed by the scope,
        // and the matches come back as offsets into the whole buffer — so the
        // editor can select one without translating it back.
        let text = "cat dog cat";
        let searcher = Searcher::new("cat", &FindOptions::default()).expect("a literal query");

        assert_eq!(searcher.find_all(text, &(0..text.len())), vec![0..3, 8..11]);
        assert_eq!(searcher.find_all(text, &(4..11)), vec![8..11]);
        // A scope with nothing in it finds nothing.
        assert!(searcher.find_all(text, &(4..7)).is_empty());
    }

    #[test]
    fn literal_search_is_case_insensitive_by_default() {
        let searcher = Searcher::new("hello", &FindOptions::default()).unwrap();
        let text = "Hello world, hello there";
        assert_eq!(searcher.find_all(text, &(0..text.len())).len(), 2);
    }

    #[test]
    fn case_sensitive_search_narrows_results() {
        let options = FindOptions {
            case_sensitive: true,
            ..Default::default()
        };
        let searcher = Searcher::new("hello", &options).unwrap();
        let text = "Hello world, hello there";
        assert_eq!(searcher.find_all(text, &(0..text.len())).len(), 1);
    }

    #[test]
    fn ordinary_text_search_matches_canonically_equivalent_characters() {
        let text = "café cafe\u{301}";
        let searcher = Searcher::new("café", &FindOptions::default()).unwrap();
        assert_eq!(
            searcher.find_all(text, &(0..text.len())),
            vec![0.."café".len(), "café ".len()..text.len()]
        );

        let strict = FindOptions {
            distinguish_characters_strictly: true,
            ..Default::default()
        };
        let strict_searcher = Searcher::new("café", &strict).unwrap();
        assert_eq!(
            strict_searcher.find_all(text, &(0..text.len())),
            vec![0.."café".len()]
        );
    }

    #[test]
    fn textual_search_can_ignore_diacritics_and_width_and_maps_original_ranges() {
        let diacritic_options = FindOptions {
            ignore_diacritics: true,
            ..Default::default()
        };
        let text = "café CAFE";
        let searcher = Searcher::new("cafe", &diacritic_options).unwrap();
        assert_eq!(
            searcher.find_all(text, &(0..text.len())),
            vec![0.."café".len(), "café ".len()..text.len()]
        );

        let width_options = FindOptions {
            ignore_width: true,
            ..Default::default()
        };
        let text = "ａｂｃ abc";
        let searcher = Searcher::new("abc", &width_options).unwrap();
        let first_end = "ａｂｃ".len();
        let second_start = "ａｂｃ ".len();
        assert_eq!(
            searcher.find_all(text, &(0..text.len())),
            vec![0..first_end, second_start..text.len()]
        );
        let (replaced, count) = replace_all(
            text,
            &searcher,
            "X",
            ReplacementSyntax::Literal,
            &(0..text.len()),
        );
        assert_eq!((replaced.as_str(), count), ("X X", 2));
    }

    #[test]
    fn textual_equivalence_options_do_not_change_regular_expressions() {
        let options = FindOptions {
            regex: true,
            ignore_diacritics: true,
            ignore_width: true,
            ..Default::default()
        };
        let searcher = Searcher::new("cafe", &options).unwrap();
        assert!(searcher.find_all("café", &(0.."café".len())).is_empty());
    }

    #[test]
    fn find_all_with_captures_returns_group_zero_and_optional_groups_in_order() {
        let text = "a=1 b=two";
        let options = FindOptions {
            regex: true,
            ..Default::default()
        };
        let searcher = Searcher::new(r"([a-z])=(1|(two))", &options).unwrap();
        let found = searcher.find_all_with_captures(text, &(0..text.len()));
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], vec![Some(0..3), Some(0..1), Some(2..3), None]);
        assert_eq!(
            found[1],
            vec![Some(4..9), Some(4..5), Some(6..9), Some(6..9)]
        );
    }

    #[test]
    fn find_all_with_captures_preserves_document_offsets_for_a_scoped_search() {
        let text = "prefix alpha suffix";
        let options = FindOptions {
            regex: true,
            ..Default::default()
        };
        let searcher = Searcher::new(r"(alpha)", &options).unwrap();
        assert_eq!(
            searcher.find_all_with_captures(text, &(7..12)),
            vec![vec![Some(7..12), Some(7..12)]]
        );
    }

    #[test]
    fn singleline_lets_dot_match_line_separators() {
        let text = "one\ntwo";
        let options = FindOptions {
            regex: true,
            singleline: true,
            ..Default::default()
        };
        let searcher = Searcher::new("one.two", &options).unwrap();
        assert_eq!(searcher.find_all(text, &(0..text.len())).len(), 1);

        let options = FindOptions {
            regex: true,
            singleline: false,
            ..Default::default()
        };
        let searcher = Searcher::new("one.two", &options).unwrap();
        assert!(searcher.find_all(text, &(0..text.len())).is_empty());
    }

    #[test]
    fn multiline_controls_whether_anchors_match_lines() {
        let text = "x\ny";
        // Upstream's default: anchors match lines.
        let options = FindOptions {
            regex: true,
            multiline: true,
            ..Default::default()
        };
        let searcher = Searcher::new(r"^y", &options).unwrap();
        assert_eq!(searcher.find_all(text, &(0..text.len())).len(), 1);

        let options = FindOptions {
            regex: true,
            multiline: false,
            ..Default::default()
        };
        let searcher = Searcher::new(r"^y", &options).unwrap();
        assert!(searcher.find_all(text, &(0..text.len())).is_empty());
    }

    #[test]
    fn regex_search_uses_capture_groups() {
        let options = FindOptions {
            regex: true,
            ..Default::default()
        };
        let searcher = Searcher::new(r"\d{3}", &options).unwrap();
        let text = "abc 123 def 456";
        assert_eq!(searcher.find_all(text, &(0..text.len())).len(), 2);

        let (replaced, count) = replace_all(
            text,
            &searcher,
            "[$0]",
            ReplacementSyntax::Regex,
            &(0..text.len()),
        );
        assert_eq!(count, 2);
        assert_eq!(replaced, "abc [123] def [456]");
    }

    #[test]
    fn whole_word_does_not_match_substrings() {
        let options = FindOptions {
            whole_word: true,
            ..Default::default()
        };
        let searcher = Searcher::new("cat", &options).unwrap();
        let text = "cat catalog cats";
        assert_eq!(searcher.find_all(text, &(0..text.len())).len(), 1);
    }

    #[test]
    fn find_next_wraps_to_the_top() {
        let searcher = Searcher::new("a", &FindOptions::default()).unwrap();
        let text = "a b a";
        assert_eq!(
            searcher.find_next(text, 1, &(0..text.len()), true),
            Some(4..5)
        );
        assert_eq!(
            searcher.find_next(text, 5, &(0..text.len()), true),
            Some(0..1)
        );
        assert_eq!(searcher.find_next(text, 5, &(0..text.len()), false), None);
    }

    #[test]
    fn find_previous_scans_backwards() {
        let searcher = Searcher::new("a", &FindOptions::default()).unwrap();
        let text = "a b a";
        assert_eq!(
            searcher.find_previous(text, 4, &(0..text.len()), true),
            Some(0..1)
        );
        assert_eq!(
            searcher.find_previous(text, 0, &(0..text.len()), false),
            None
        );
    }

    #[test]
    fn empty_query_matches_nothing() {
        let searcher = Searcher::new("", &FindOptions::default()).unwrap();
        let text = "anything";
        assert!(searcher.find_all(text, &(0..text.len())).is_empty());
    }

    #[test]
    fn escape_sequences_decode_newlines() {
        assert_eq!(unescape(r"a\nb\tc"), "a\nb\tc");
        let options = FindOptions {
            escape_sequences: true,
            ..Default::default()
        };
        let searcher = Searcher::new(r"a\nb", &options).unwrap();
        let text = "a\nb";
        assert_eq!(searcher.find_all(text, &(0..text.len())).len(), 1);
    }

    #[test]
    fn literal_replacement_keeps_dollar_signs() {
        let searcher = Searcher::new("x", &FindOptions::default()).unwrap();
        let (replaced, _) = replace_all("x", &searcher, "$1", ReplacementSyntax::Literal, &(0..1));
        assert_eq!(replaced, "$1");
    }

    #[test]
    fn invalid_regex_is_reported() {
        let options = FindOptions {
            regex: true,
            ..Default::default()
        };
        assert!(Searcher::new("([", &options).is_err());
    }
}
