//! Text operations behind CotEditor's **Text** menu.
//!
//! Every function here takes the buffer and the current selection and returns
//! the replacement buffer plus the selection that should follow the edit, so
//! the caller can push one undoable change. Offsets are byte offsets into the
//! buffer and are always kept on `char` boundaries.

use std::cmp::Ordering;
use std::ops::Range;

use crate::line_ending::line_ending_at;
use crate::unicode_tables;
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthChar;

/// A buffer replacement: the new text and where the selection lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub text: String,
    pub selection: Range<usize>,
}

impl Edit {
    /// A no-op, used when an operation does not apply.
    pub fn unchanged(text: impl Into<String>, selection: Range<usize>) -> Self {
        Self {
            text: text.into(),
            selection,
        }
    }
}

/// Comment markers for the document's syntax, used by [`toggle_comment`].
#[derive(Debug, Clone, Default)]
pub struct CommentDelimiters {
    /// Line comment prefix, e.g. `//` or `#`.
    pub inline: Option<String>,
    /// Block comment pair, e.g. `/*` and `*/`.
    pub block: Option<(String, String)>,
}

/// The lines touched by `selection`, as byte ranges.
///
/// A selection that ends exactly at the start of a line does not include that
/// line — the same rule NSTextView and CotEditor use.
pub fn selected_line_ranges(text: &str, selection: &Range<usize>) -> Vec<Range<usize>> {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let start = floor_char_boundary(text, start);
    let end = floor_char_boundary(text, end);
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let mut line_end = text[end..].find('\n').map_or(text.len(), |i| end + i);
    if line_end < text.len() {
        // include the newline itself so line moves keep their structure
        line_end += 1;
    }
    std::iter::once(line_start..line_end).collect()
}

/// Index of the first line wholly or partially covered by `offset`.
fn line_index_at(text: &str, offset: usize) -> usize {
    text[..floor_char_boundary(text, offset)]
        .matches('\n')
        .count()
}

pub(crate) fn floor_char_boundary(text: &str, mut index: usize) -> usize {
    if index >= text.len() {
        return text.len();
    }
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

/// Round `index` up to the next character boundary.
fn ceil_char_boundary(text: &str, mut index: usize) -> usize {
    if index >= text.len() {
        return text.len();
    }
    while index < text.len() && !text.is_char_boundary(index) {
        index += 1;
    }
    index
}

/// Shift every selected line right by one indentation step.
pub fn shift_right(text: &str, selection: &Range<usize>, indent: &str) -> Edit {
    indent_lines(text, selection, indent)
}

/// Remove one indentation step from every selected line.
pub fn shift_left(text: &str, selection: &Range<usize>, indent: &str) -> Edit {
    let range = selection.clone();
    let (start, end) = (range.start.min(text.len()), range.end.min(text.len()));
    let block_start = text[..floor_char_boundary(text, start)]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    let block_end = block_end_of(text, end);

    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..block_start]);
    for line in split_inclusive_newline(&text[block_start..block_end]) {
        let body = line.trim_end_matches('\n');
        let newline = &line[body.len()..];
        match strip_one_indent(body, indent) {
            Some(rest) => out.push_str(rest),
            None => out.push_str(body),
        }
        out.push_str(newline);
    }
    out.push_str(&text[block_end..]);

    // Keep the selection over the same characters where possible.
    let removed_before = removed_before(&text[..start], &text[block_start..start], indent);
    let new_start = start.saturating_sub(removed_before).max(block_start);
    let new_end = (end.saturating_sub(removed_before)).min(out.len());
    Edit {
        text: out,
        selection: new_start..new_end.max(new_start),
    }
}

fn removed_before(_prefix: &str, before_cursor: &str, indent: &str) -> usize {
    strip_one_indent(before_cursor, indent).map_or(0, |rest| before_cursor.len() - rest.len())
}

fn strip_one_indent<'a>(line: &'a str, indent: &'a str) -> Option<&'a str> {
    if line.is_empty() {
        return None;
    }
    if let Some(rest) = line.strip_prefix(indent) {
        return Some(rest);
    }
    // A partial indent made of the same unit still counts as one step, which
    // is what makes Shift Left feel right on a half-indented line: four spaces
    // of indent strips at most four leading spaces, one tab strips one tab.
    let unit = indent.chars().next()?;
    let mut taken = 0;
    for c in line.chars() {
        if c == unit && taken < indent.len() {
            taken += c.len_utf8();
        } else {
            break;
        }
    }
    if taken > 0 {
        Some(&line[taken..])
    } else {
        None
    }
}

fn indent_lines(text: &str, selection: &Range<usize>, indent: &str) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let block_start = text[..floor_char_boundary(text, start)]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    let block_end = block_end_of(text, end);

    let mut out = String::with_capacity(text.len() + indent.len() * 4);
    out.push_str(&text[..block_start]);
    let mut count = 0;
    for line in split_inclusive_newline(&text[block_start..block_end]) {
        // A blank line is left alone: indenting it would only create trailing
        // whitespace the user then has to clean up.
        if !line.trim_end_matches('\n').is_empty() {
            out.push_str(indent);
            count += indent.len();
        }
        out.push_str(line);
    }
    out.push_str(&text[block_end..]);

    let extra = if start == block_start {
        0
    } else {
        indent.len()
    };
    let new_start = start + extra;
    let new_end = (end + count).min(out.len());
    Edit {
        text: out,
        selection: new_start..new_end,
    }
}

fn block_end_of(text: &str, end: usize) -> usize {
    let end = floor_char_boundary(text, end);
    let line_end = text[end..].find('\n').map_or(text.len(), |i| end + i + 1);
    line_end.min(text.len())
}

fn split_inclusive_newline(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut parts = Vec::new();
    let mut start = 0;
    for (i, c) in text.char_indices() {
        if c == '\n' {
            parts.push(&text[start..=i]);
            start = i + 1;
        }
    }
    if start < text.len() {
        parts.push(&text[start..]);
    }
    parts
}

/// Convert the leading whitespace of the selection to spaces.
pub fn convert_indentation_to_spaces(
    text: &str,
    selection: &Range<usize>,
    tab_width: usize,
) -> Edit {
    map_selected_lines(text, selection, |line| {
        let leading = line.len() - line.trim_start_matches([' ', '\t']).len();
        let mut column = 0;
        for c in line[..leading].chars() {
            if c == '\t' {
                column += tab_width - (column % tab_width);
            } else {
                column += 1;
            }
        }
        format!("{}{}", " ".repeat(column), &line[leading..])
    })
}

/// Convert the leading whitespace of the selection to tabs.
pub fn convert_indentation_to_tabs(text: &str, selection: &Range<usize>, tab_width: usize) -> Edit {
    map_selected_lines(text, selection, |line| {
        let leading = line.len() - line.trim_start_matches([' ', '\t']).len();
        let mut column = 0;
        for c in line[..leading].chars() {
            if c == '\t' {
                column += tab_width - (column % tab_width);
            } else {
                column += 1;
            }
        }
        let tabs = column / tab_width;
        let spaces = column % tab_width;
        format!(
            "{}{}{}",
            "\t".repeat(tabs),
            " ".repeat(spaces),
            &line[leading..]
        )
    })
}

/// Wrap the **selection** in `begin` and `end`.
///
/// CotEditor's `String.surround(in:begin:end:)`, which is what all six
/// *Surround Selection With* commands call. The delimiters go around the
/// selection itself and not around the lines it touches — upstream's own
/// fixture is `"foo\nbar\nbaz"` with `<` and `>` over the ranges
/// `0..<3`, `4..<4` and `8..<11`, giving `"<foo>\n<>bar\n<baz>"`. An empty
/// selection is a range like any other, so a bare caret gets the pair with the
/// caret left between its two halves.
///
/// The selection stays on the text that was selected rather than growing to
/// cover the delimiters, so pressing ⌘' twice nests the quotes.
pub fn surround(text: &str, selection: &Range<usize>, begin: &str, end: &str) -> Edit {
    let (start, end_of_selection) = if selection.start <= selection.end {
        (selection.start, selection.end)
    } else {
        (selection.end, selection.start)
    };
    let start = floor_char_boundary(text, start);
    let end_of_selection = ceil_char_boundary(text, end_of_selection);

    let mut out = String::with_capacity(text.len() + begin.len() + end.len());
    out.push_str(&text[..start]);
    out.push_str(begin);
    out.push_str(&text[start..end_of_selection]);
    out.push_str(end);
    out.push_str(&text[end_of_selection..]);

    let offset = start + begin.len();
    Edit {
        text: out,
        selection: offset..offset + (end_of_selection - start),
    }
}

/// Trim whitespace at the end of every selected line.
pub fn trim_trailing_whitespace(text: &str, selection: &Range<usize>) -> Edit {
    map_selected_lines(text, selection, |line| line.trim_end().to_string())
}

/// How a document's lines are indented, for CotEditor's *Detect indent style on
/// document opening*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndentStyle {
    Tab,
    Space,
}

/// Detect a document's indentation style from its leading whitespace, for
/// CotEditor's *Detect indent style on document opening*.
///
/// This is upstream's `String.detectedIndentStyle` (EditorCore
/// `String+Indenting.swift`) line for line: the first 100 lines are counted by
/// their first character — a line starting with a tab counts as tab-indented,
/// a line starting with two spaces as space-indented — and at least 3 lines of
/// one kind or the other are needed before anything is guessed. The style is
/// tab when tab lines outnumber space lines more than two to one, space when
/// space lines outnumber tab lines more than two to one, and otherwise nothing
/// is detected: a mixed file keeps the user's choice rather than guessing.
///
/// Only the style is reported, never a width: upstream sets the text view's
/// tab-expansion flag from it and leaves the width at whatever the mode or the
/// Edit pane says.
pub fn detected_indent_style(text: &str) -> Option<IndentStyle> {
    // Upstream's limits: `DetectionLines.min = 3`, `DetectionLines.max = 100`.
    const MIN_LINES: usize = 3;
    const MAX_LINES: usize = 100;

    if text.is_empty() {
        return None;
    }

    let mut tab_count = 0usize;
    let mut space_count = 0usize;
    let mut line_count = 0usize;
    for line in text.lines() {
        // `str::lines` already strips the `\r` of a CRLF ending, which is what
        // `enumerateLines` does on the Swift side.
        match line.as_bytes().first() {
            Some(b'\t') => tab_count += 1,
            Some(b' ') if line.starts_with("  ") => space_count += 1,
            _ => {}
        }
        line_count += 1;
        if line_count >= MAX_LINES {
            break;
        }
    }

    // Not enough lines to detect.
    if tab_count.max(space_count) < MIN_LINES {
        return None;
    }

    if tab_count > space_count * 2 {
        return Some(IndentStyle::Tab);
    }
    if space_count > tab_count * 2 {
        return Some(IndentStyle::Space);
    }
    None
}

/// CotEditor's *Automatically trim trailing whitespace*, with the *Including
/// whitespace-only lines* half: a normal line always loses its trailing run,
/// but a line that is nothing but whitespace is left alone unless
/// `include_whitespace_only` says otherwise.
pub fn trim_trailing_whitespace_lines(
    text: &str,
    selection: &Range<usize>,
    include_whitespace_only: bool,
) -> Edit {
    map_selected_lines(text, selection, |line| {
        if include_whitespace_only || !line.trim().is_empty() {
            line.trim_end().to_string()
        } else {
            line.to_string()
        }
    })
}

fn map_selected_lines(
    text: &str,
    selection: &Range<usize>,
    mut map: impl FnMut(&str) -> String,
) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let block_start = text[..floor_char_boundary(text, start)]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    let block_end = block_end_of(text, end);

    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..block_start]);
    for line in split_inclusive_newline(&text[block_start..block_end]) {
        let body = line.trim_end_matches('\n');
        let newline = &line[body.len()..];
        out.push_str(&map(body));
        out.push_str(newline);
    }
    out.push_str(&text[block_end..]);
    let delta = out.len() as isize - text.len() as isize;
    let new_end = (end as isize + delta).max(start as isize) as usize;
    let new_end = new_end.min(out.len());
    Edit {
        text: out,
        selection: start..new_end,
    }
}

/// How CotEditor spells comment insertion: whether the marker goes after the
/// line's indentation, and whether a space follows it.
#[derive(Clone, Copy, Debug)]
pub struct CommentOptions {
    pub insert_after_indent: bool,
    pub append_space: bool,
}

impl Default for CommentOptions {
    fn default() -> Self {
        Self {
            insert_after_indent: true,
            append_space: true,
        }
    }
}

/// Toggle line or block comments with CotEditor's defaults.
pub fn toggle_comment(
    text: &str,
    selection: &Range<usize>,
    delimiters: &CommentDelimiters,
) -> Edit {
    toggle_comment_with(text, selection, delimiters, CommentOptions::default())
}

/// Toggle line or block comments over the selection.
///
/// CotEditor's rule: if every selected line already carries the inline
/// prefix, remove it; otherwise add it. When the syntax has no inline
/// comment, the block delimiters are wrapped around the whole selection
/// instead, and unwrapped if they are already there.
pub fn toggle_comment_with(
    text: &str,
    selection: &Range<usize>,
    delimiters: &CommentDelimiters,
    options: CommentOptions,
) -> Edit {
    if let Some(inline) = &delimiters.inline {
        let (start, end) = (
            selection.start.min(text.len()),
            selection.end.min(text.len()),
        );
        let block_start = text[..floor_char_boundary(text, start)]
            .rfind('\n')
            .map_or(0, |i| i + 1);
        let block_end = block_end_of(text, end);
        let lines = split_inclusive_newline(&text[block_start..block_end]);

        let all_commented = !lines.is_empty()
            && lines.iter().all(|line| {
                let body = line.trim_end_matches('\n');
                body.trim_start().is_empty() || body.trim_start().starts_with(inline.as_str())
            });

        let mut out = String::with_capacity(text.len());
        out.push_str(&text[..block_start]);
        for line in &lines {
            let body = line.trim_end_matches('\n');
            let newline = &line[body.len()..];
            if body.trim_start().is_empty() {
                out.push_str(line);
                continue;
            }
            if all_commented {
                let indent = body.len() - body.trim_start().len();
                let stripped = body[indent..]
                    .strip_prefix(inline.as_str())
                    .unwrap_or(&body[indent..]);
                // Remove the single space CotEditor puts after the marker only
                // when that is configured.
                let stripped = if options.append_space {
                    stripped.strip_prefix(' ').unwrap_or(stripped)
                } else {
                    stripped
                };
                out.push_str(&body[..indent]);
                out.push_str(stripped);
            } else {
                let indent = body.len() - body.trim_start().len();
                let marker = if options.append_space {
                    format!("{inline} ")
                } else {
                    inline.to_string()
                };
                if options.insert_after_indent {
                    out.push_str(&body[..indent]);
                    out.push_str(&marker);
                    out.push_str(&body[indent..]);
                } else {
                    out.push_str(&marker);
                    out.push_str(body);
                }
            }
            out.push_str(newline);
        }
        out.push_str(&text[block_end..]);
        let new_end = out.len().min(text.len() + lines.len() * (inline.len() + 1));
        return Edit {
            text: out,
            selection: start..new_end,
        };
    }

    if let Some((open, close)) = &delimiters.block {
        let (start, end) = (
            selection.start.min(text.len()),
            selection.end.min(text.len()),
        );
        let selected = &text[start..end];
        let trimmed = selected.trim();
        let (new_text, delta) = if trimmed.starts_with(open.as_str())
            && trimmed.ends_with(close.as_str())
            && trimmed.len() >= open.len() + close.len()
        {
            // Strip the outer delimiters, keeping whatever padding sat
            // between them and the text.
            let inner_start = selected.find(open.as_str()).unwrap_or(0);
            let inner_end = selected.rfind(close.as_str()).unwrap_or(selected.len());
            let mut replaced = String::with_capacity(selected.len());
            replaced.push_str(&selected[..inner_start]);
            replaced.push_str(&selected[inner_start + open.len()..inner_end]);
            replaced.push_str(&selected[inner_end + close.len()..]);
            let delta = -(open.len() as isize + close.len() as isize);
            (replaced, delta)
        } else {
            (
                format!("{open}{selected}{close}"),
                (open.len() + close.len()) as isize,
            )
        };
        let mut out = String::with_capacity(text.len() + 4);
        out.push_str(&text[..start]);
        out.push_str(&new_text);
        out.push_str(&text[end..]);
        let new_end = (end as isize + delta).max(start as isize) as usize;
        return Edit {
            text: out,
            selection: start..new_end,
        };
    }

    Edit::unchanged(text.to_string(), selection.clone())
}

/// Whether uncommenting would remove a delimiter from the selection.
///
/// This is CotEditor's `String.canUncomment(partly:delimiters:in:)` for a
/// single selection. `partly` asks the question the *Uncomment* menu item
/// asks: is there anything here to remove? `partly == false` asks the one
/// *Toggle Comment* asks when it picks its title: can the whole selection be
/// uncommented?
///
/// The selection is widened to whole line contents first, so a caret in the
/// middle of `// foo` counts as commented. Block delimiters are tried before
/// inline ones, in the same order upstream tries them.
pub fn can_uncomment(
    text: &str,
    selection: &Range<usize>,
    delimiters: &CommentDelimiters,
    partly: bool,
) -> bool {
    can_uncomment_contents(
        &text[line_contents_range(text, selection)],
        delimiters,
        partly,
    )
}

/// [`can_uncomment`] for a caller that already has the selected lines.
///
/// The workspace reads the text out of the editor's rope, where copying the
/// whole document on every caret move would be wasteful; slicing just these
/// lines first keeps the same answer without the copy.
pub fn can_uncomment_contents(
    contents: &str,
    delimiters: &CommentDelimiters,
    partly: bool,
) -> bool {
    if delimiters.inline.is_none() && delimiters.block.is_none() {
        return false;
    }

    if contents.is_empty() {
        return false;
    }

    if let Some((begin, end)) = &delimiters.block {
        // One selection means one target line range, so an exact block match
        // is always 2 captured delimiter ranges against 2 * 1 — true.
        if has_block_delimiters(contents, begin, end) {
            return true;
        }
    }

    if let Some(inline) = &delimiters.inline {
        let (commented, lines) = inline_commented_lines(contents, inline);
        if commented > 0 {
            return partly || commented == lines;
        }
    }

    false
}

/// The line contents touched by `selection`: first line start through last
/// line contents end.
///
/// A selection that ends after a line's terminating newline stops at that
/// newline's contents end rather than picking up the next line, which is what
/// `NSString.getLineStart(_:end:contentsEnd:for:)` does for the same range.
///
/// The terminator is excluded whether it is `\n`, `\r\n`, or a lone `\r`;
/// [`line_bounds`] is the single place that knows all three. That matters
/// beyond tidiness: leaving a `\r` on the end of the line makes a completed
/// block comment — `/* foo */\r` — look unclosed, which greys out *Uncomment*
/// in every CRLF document.
pub fn line_contents_range(text: &str, selection: &Range<usize>) -> Range<usize> {
    let start = floor_char_boundary(text, selection.start.min(text.len()));
    let end = floor_char_boundary(text, selection.end.min(text.len()));
    // `end - 1` can land inside a multi-byte character; step back to the start
    // of that character before asking which line holds it.
    let probe = if end > start {
        floor_char_boundary(text, end - 1)
    } else {
        start
    };
    let bounds = line_bounds(text);
    let first = line_at(&bounds, start);
    let last = line_at(&bounds, probe);
    bounds[first].0..bounds[last].1
}

/// Index of the logical line that holds `offset`.
///
/// A line starts at its own start and runs through its terminator, which is
/// what keeps a caret just after a newline on the line it ended rather than
/// pulling in the next one.
fn line_at(bounds: &[(usize, usize)], offset: usize) -> usize {
    bounds
        .iter()
        .rposition(|&(line_start, _)| line_start <= offset)
        .unwrap_or(0)
}

/// Whether `contents` is exactly one block comment: optional indentation, the
/// begin marker, anything, the end marker, optional trailing whitespace.
///
/// The `.*?` between the markers is what makes this "fits exactly": the end
/// marker has to be the last non-space text in the range.
fn has_block_delimiters(contents: &str, begin: &str, end: &str) -> bool {
    let indent = contents.len() - contents.trim_start_matches([' ', '\t']).len();
    if !contents[indent..].starts_with(begin) {
        return false;
    }
    if end.is_empty() {
        return true;
    }
    let trimmed = contents.trim_end_matches([' ', '\t']);
    // `strip_suffix` is the boundary-safe way to ask this: arithmetic on the
    // length (`trimmed[trimmed.len() - end.len()..]`) can land in the middle
    // of a multi-byte character and panic, which a selection change must never
    // do.
    let Some(rest) = trimmed.strip_suffix(end) else {
        return false;
    };
    // The end marker must start at or after the begin marker ended.
    rest.len() >= indent + begin.len()
}

/// `(lines that begin with the inline delimiter, lines in total)`.
///
/// Both counts are over `contents`, which is one line or several; blank lines
/// count as lines but never as commented ones.
fn inline_commented_lines(contents: &str, inline: &str) -> (usize, usize) {
    // A lone `\r` is a line terminator too. Normalise only when one is
    // present, so the common case stays allocation-free.
    let normalized;
    let contents = if contents.contains('\r') {
        normalized = contents.replace("\r\n", "\n").replace('\r', "\n");
        normalized.as_str()
    } else {
        contents
    };
    let mut commented = 0;
    let mut lines = 0;
    for line in contents.split('\n') {
        lines += 1;
        if line.trim_start_matches([' ', '\t']).starts_with(inline) {
            commented += 1;
        }
    }
    (commented, lines)
}

/// Move the selected lines up one line, or down one line.
pub fn move_lines(text: &str, selection: &Range<usize>, up: bool) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let block_start = text[..floor_char_boundary(text, start)]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    let block_end = block_end_of(text, end);

    if up {
        if block_start == 0 {
            return Edit::unchanged(text.to_string(), selection.clone());
        }
        let previous_start = text[..block_start - 1].rfind('\n').map_or(0, |i| i + 1);
        let previous = &text[previous_start..block_start];
        let block = &text[block_start..block_end];
        let mut out = String::with_capacity(text.len());
        out.push_str(&text[..previous_start]);
        out.push_str(block);
        out.push_str(previous);
        out.push_str(&text[block_end..]);
        let shift = block.len() as isize - previous.len() as isize;
        let new_start = (start as isize + shift) as usize;
        let new_end = (end as isize + shift) as usize;
        Edit {
            text: out,
            selection: new_start..new_end,
        }
    } else {
        if block_end >= text.len() {
            return Edit::unchanged(text.to_string(), selection.clone());
        }
        let next_end = text[block_end..]
            .find('\n')
            .map_or(text.len(), |i| block_end + i + 1);
        let next = &text[block_end..next_end];
        let block = &text[block_start..block_end];
        let mut out = String::with_capacity(text.len());
        out.push_str(&text[..block_start]);
        out.push_str(next);
        out.push_str(block);
        out.push_str(&text[next_end..]);
        let shift = next.len() as isize;
        let new_start = (start as isize + shift) as usize;
        let new_end = (end as isize + shift) as usize;
        Edit {
            text: out,
            selection: new_start..new_end,
        }
    }
}

/// Duplicate every selected line.
/// CotEditor's `transpose:` — swap the characters around the insertion point.
///
/// Matches NSTextView: with the caret at the end of a line, the two characters
/// before it are swapped and the caret stays put; elsewhere the character
/// before the caret swaps with the one after it and the caret moves forward
/// one. A selection, or a caret at offset 0 with nothing to swap, is left
/// alone. Works on `char`s, so it never splits a multi-byte character.
pub fn transpose(text: &str, selection: &Range<usize>) -> Edit {
    let unchanged = || Edit {
        text: text.to_string(),
        selection: selection.clone(),
    };
    if selection.start != selection.end {
        return unchanged();
    }
    let caret = selection.start.min(text.len());
    // Character boundaries around the caret.
    let mut indices: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    indices.push(text.len());
    let pos = match indices.binary_search(&caret) {
        Ok(p) => p,
        Err(_) => return unchanged(), // caret not on a char boundary: leave it
    };
    let at_line_end = pos >= indices.len() - 1
        || text[caret..]
            .chars()
            .next()
            .is_some_and(|c| c == '\n' || c == '\r');
    let (a, b, new_caret) = if at_line_end {
        // Swap the two characters before the caret.
        if pos < 2 {
            return unchanged();
        }
        (indices[pos - 2], indices[pos - 1], caret)
    } else {
        if pos == 0 {
            return unchanged();
        }
        (indices[pos - 1], indices[pos], indices[pos + 1])
    };
    // Both characters are single `char`s; splice them swapped.
    let before = &text[..a];
    let ca = &text[a..b];
    let cb_len = text[b..].chars().next().map(|c| c.len_utf8()).unwrap_or(0);
    if cb_len == 0 {
        return unchanged();
    }
    let cb = &text[b..b + cb_len];
    let after = &text[b + cb_len..];
    let text_out = format!("{before}{cb}{ca}{after}");
    Edit {
        text: text_out,
        selection: new_caret..new_caret,
    }
}

pub fn duplicate_lines(text: &str, selection: &Range<usize>) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let block_start = text[..floor_char_boundary(text, start)]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    let block_end = block_end_of(text, end);
    let block = text[block_start..block_end].to_string();
    let needs_newline = !block.ends_with('\n');
    let mut inserted = block;
    if needs_newline {
        inserted.push('\n');
    }

    let mut out = String::with_capacity(text.len() + inserted.len());
    out.push_str(&text[..block_end]);
    out.push_str(&inserted);
    out.push_str(&text[block_end..]);
    let new_start = start + inserted.len();
    let new_end = end + inserted.len();
    Edit {
        text: out,
        selection: new_start..new_end,
    }
}

/// Delete the selection, or the character before the caret when there is none.
///
/// CotEditor's `Edit ▸ Delete`, which is `NSTextView.delete:` behind ⌘⌫. That
/// action deletes backwards, so the shortcut does what ⌫ does — the menu's key
/// equivalent wins over AppKit's own `deleteToBeginningOfLine:`, and this is
/// the shortcut the menu actually shows.
///
/// "Character" is one extended grapheme cluster, so ⌘⌫ after `👍🏻` takes the
/// whole thing rather than half of it.
pub fn delete_backward(text: &str, selection: &Range<usize>) -> Edit {
    let (start, end) = if selection.start <= selection.end {
        (selection.start, selection.end)
    } else {
        (selection.end, selection.start)
    };
    let start = floor_char_boundary(text, start);
    let end = ceil_char_boundary(text, end);

    // A selection is deleted outright.
    if start < end {
        let mut out = String::with_capacity(text.len());
        out.push_str(&text[..start]);
        out.push_str(&text[end..]);
        return Edit {
            text: out,
            selection: start..start,
        };
    }

    // A bare caret deletes the character before it, and does nothing at the
    // start of the document.
    let Some(previous) = text[..start].grapheme_indices(true).next_back() else {
        return Edit::unchanged(text.to_string(), selection.clone());
    };
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..previous.0]);
    out.push_str(&text[start..]);
    Edit {
        text: out,
        selection: previous.0..previous.0,
    }
}

/// Delete from the caret back to the start of its line.
///
/// CotEditor's `deleteToBeginningOfLine`, which is what Command-Delete does on
/// macOS: the menu item named "Delete" carries that key equivalent and its
/// behaviour is the line prefix, not one character. A selection is deleted
/// outright, as with every other delete command.
pub fn delete_to_beginning_of_line(text: &str, selection: &Range<usize>) -> Edit {
    let (start, end) = if selection.start <= selection.end {
        (selection.start, selection.end)
    } else {
        (selection.end, selection.start)
    };
    let start = floor_char_boundary(text, start.min(text.len()));
    let end = ceil_char_boundary(text, end.min(text.len()));

    if start < end {
        let mut out = String::with_capacity(text.len());
        out.push_str(&text[..start]);
        out.push_str(&text[end..]);
        return Edit {
            text: out,
            selection: start..start,
        };
    }

    // The line start: just after the previous newline, or the document start.
    let line_start = text[..start].rfind('\n').map_or(0, |index| index + 1);
    if line_start == start {
        return Edit::unchanged(text.to_string(), selection.clone());
    }
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..line_start]);
    out.push_str(&text[start..]);
    Edit {
        text: out,
        selection: line_start..line_start,
    }
}

/// Delete every selected line.
pub fn delete_lines(text: &str, selection: &Range<usize>) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let block_start = text[..floor_char_boundary(text, start)]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    let block_end = block_end_of(text, end);
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..block_start]);
    out.push_str(&text[block_end..]);
    let caret = block_start.min(out.len());
    Edit {
        text: out,
        selection: caret..caret,
    }
}

/// Join the selected lines into one, collapsing the whitespace at each break.
pub fn join_lines(text: &str, selection: &Range<usize>) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let block_start = text[..floor_char_boundary(text, start)]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    let block_end = block_end_of(text, end);
    let block = text[block_start..block_end].trim_end_matches('\n');
    let joined = block
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..block_start]);
    out.push_str(&joined);
    out.push_str(&text[block_end..]);
    Edit {
        text: out,
        selection: block_start..block_start + joined.len(),
    }
}

/// Options for [`sort_lines`], mirroring CotEditor's *Sort Lines by Pattern*
/// sheet.
///
/// The defaults are CotEditor's, which is why they are not all `false`: the
/// sheet opens with case folding and numeric interpretation already on.
#[derive(Debug, Clone, PartialEq)]
pub struct SortOptions {
    pub descending: bool,
    pub ignores_case: bool,
    pub numeric: bool,
    /// Hold the first line at the top and sort the rest — a header row.
    pub keeps_first_line: bool,
}

impl Default for SortOptions {
    fn default() -> Self {
        Self {
            descending: false,
            ignores_case: true,
            numeric: true,
            keeps_first_line: false,
        }
    }
}

impl SortOptions {
    /// What plain *Sort Lines* uses: the whole line, compared as text.
    ///
    /// CotEditor sorts that command with a localized comparator and no numeric
    /// reading, which is why `10` lands before `9` there. Locale collation is
    /// the one part of this we cannot reproduce without an ICU dependency; the
    /// rest of the shape is the same.
    pub fn whole_line() -> Self {
        Self {
            ignores_case: false,
            numeric: false,
            ..Self::default()
        }
    }
}

/// Where a line's sort key comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SortKey {
    /// The whole line.
    EntireLine,
    /// One field of a delimited record, numbered from 1.
    Column { delimiter: String, column: usize },
    /// The text a regular expression matches, or one of its capture groups.
    RegularExpression {
        pattern: String,
        ignore_case: bool,
        group: Option<usize>,
    },
}

impl SortKey {
    /// The part of `line` this key sorts on.
    ///
    /// `None` means the line has no such part — a record with too few fields,
    /// or a line the pattern does not match — and such lines sort to the end,
    /// which is how a header or a comment keeps out of the way.
    pub fn key_for(&self, line: &str) -> Option<String> {
        match self {
            SortKey::EntireLine => Some(line.to_string()),
            SortKey::Column { delimiter, column } => {
                // The field is a literal, so `\t` means a tab — which is how a
                // TSV file gets sorted by one of its columns.
                let delimiter = if delimiter.is_empty() {
                    ",".to_string()
                } else {
                    crate::finder::unescape(delimiter)
                };
                let index = column.saturating_sub(1);
                let field = line.split(delimiter.as_str()).nth(index)?;
                Some(field.trim().to_string())
            }
            SortKey::RegularExpression {
                pattern,
                ignore_case,
                group,
            } => {
                let pattern = if *ignore_case {
                    format!("(?i){pattern}")
                } else {
                    pattern.clone()
                };
                let regex = regex::Regex::new(&pattern).ok()?;
                let captures = regex.captures(line)?;
                match group {
                    Some(index) => captures.get(*index).map(|m| m.as_str().to_string()),
                    None => captures.get(0).map(|m| m.as_str().to_string()),
                }
            }
        }
    }

    /// Why the key cannot be used, or `None` when it can.
    ///
    /// The sheet calls this before enabling its Sort button, so an
    /// unparseable pattern is reported while the user is still typing it
    /// rather than after they commit to a sort that would do nothing.
    pub fn validate(&self) -> Option<SortKeyError> {
        match self {
            SortKey::EntireLine => None,
            SortKey::Column { column, .. } => (*column == 0).then_some(SortKeyError::EmptyColumn),
            SortKey::RegularExpression {
                pattern,
                ignore_case,
                group,
            } => {
                if pattern.is_empty() {
                    return Some(SortKeyError::EmptyPattern);
                }
                let pattern = if *ignore_case {
                    format!("(?i){pattern}")
                } else {
                    pattern.clone()
                };
                let Ok(regex) = regex::Regex::new(&pattern) else {
                    return Some(SortKeyError::InvalidPattern);
                };
                // Group 0 is the whole match, so the count of usable indices
                // is the capture count plus one.
                if let Some(index) = group
                    && *index > regex.captures_len() - 1
                {
                    return Some(SortKeyError::InvalidPattern);
                }
                None
            }
        }
    }

    /// Where in `line` the key sits, for the sheet's sample-line preview.
    ///
    /// This is not quite [`Self::key_for`]'s range. A delimited field that is
    /// nothing but spaces has the key `""` — it sorts as an empty string — but
    /// no range to highlight, and upstream draws the same distinction.
    pub fn span_for(&self, line: &str) -> Option<Range<usize>> {
        match self {
            SortKey::EntireLine => Some(0..line.len()),
            SortKey::Column { delimiter, column } => {
                let delimiter = if delimiter.is_empty() {
                    ",".to_string()
                } else {
                    crate::finder::unescape(delimiter)
                };
                let mut start = 0;
                for _ in 1..(*column).max(1) {
                    let offset = line[start..].find(delimiter.as_str())?;
                    start += offset + delimiter.len();
                }
                let end = line[start..]
                    .find(delimiter.as_str())
                    .map_or(line.len(), |offset| start + offset);
                let field = &line[start..end];
                let head = start + field.len() - field.trim_start().len();
                let tail = end - (field.len() - field.trim_end().len());
                (head < tail).then_some(head..tail)
            }
            SortKey::RegularExpression {
                pattern,
                ignore_case,
                group,
            } => {
                let pattern = if *ignore_case {
                    format!("(?i){pattern}")
                } else {
                    pattern.clone()
                };
                let regex = regex::Regex::new(&pattern).ok()?;
                let captures = regex.captures(line)?;
                let matched = captures.get(group.unwrap_or(0))?;
                Some(matched.start()..matched.end())
            }
        }
    }
}

/// Why a [`SortKey`] cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKeyError {
    EmptyPattern,
    InvalidPattern,
    EmptyColumn,
}

/// Sort the selected lines by `key`.
pub fn sort_lines(
    text: &str,
    selection: &Range<usize>,
    key: &SortKey,
    options: &SortOptions,
) -> Edit {
    reorder_lines(text, selection, |lines| {
        let first = options.keeps_first_line.then(|| lines.remove(0));

        let mut keyed: Vec<(Option<String>, LogicalLine)> = lines
            .drain(..)
            .map(|line| (key.key_for(&line.contents), line))
            .collect();
        keyed.sort_by(|(a, _), (b, _)| compare_keys(a, b, options));

        lines.extend(keyed.into_iter().map(|(_, line)| line));
        if options.descending {
            lines.reverse();
        }
        if let Some(first) = first {
            lines.insert(0, first);
        }
    })
}

/// Reverse the order of the selected lines.
pub fn reverse_lines(text: &str, selection: &Range<usize>) -> Edit {
    reorder_lines(text, selection, |lines| lines.reverse())
}

/// Shuffle the selected lines with a caller-supplied random source.
pub fn shuffle_lines(
    text: &str,
    selection: &Range<usize>,
    mut random: impl FnMut(usize) -> usize,
) -> Edit {
    reorder_lines(text, selection, |lines| {
        // Fisher-Yates.
        for i in (1..lines.len()).rev() {
            let j = random(i + 1) % (i + 1);
            lines.swap(i, j);
        }
    })
}

/// One logical line: its text, and the terminator that followed it.
///
/// The terminator is carried rather than normalised because a document can mix
/// them — a file assembled from two sources often does — and a sort that
/// rewrites every ending is a sort that quietly edits lines the user never
/// asked it to touch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalLine {
    /// The line, without its terminator.
    pub contents: String,
    /// `\n`, `\r\n`, `\r`, or `None` for the last line of a file that does
    /// not end in one.
    pub line_ending: Option<String>,
}

/// Split `range` into logical lines, each keeping its own terminator.
pub fn logical_lines(text: &str, range: &Range<usize>) -> Vec<LogicalLine> {
    let contents = line_content_ranges(text, range);
    let end = floor_char_boundary(text, range.end.min(text.len()));

    contents
        .iter()
        .enumerate()
        .map(|(index, line)| {
            // The terminator runs from the end of this line's text to the start
            // of the next line, or to the end of the range for the last one.
            let next = contents.get(index + 1).map_or(end, |next| next.start);
            let ending = &text[line.end..next.max(line.end)];
            LogicalLine {
                contents: text[line.clone()].to_string(),
                line_ending: (!ending.is_empty()).then(|| ending.to_string()),
            }
        })
        .collect()
}

/// Join logical lines, re-attaching each one's own terminator.
///
/// A line that arrives without one — the last line of a file that does not end
/// in a newline — is given `base` when it lands anywhere but last, and nothing
/// when it stays last unless `including_trailing_line_ending` says otherwise.
/// `base` is the first terminator the block had, so a block that had any keeps
/// ending its lines the way its author did.
pub fn join_logical_lines(
    lines: &[LogicalLine],
    base: &str,
    including_trailing_line_ending: bool,
) -> String {
    let last = lines.len().saturating_sub(1);
    let mut out = String::new();
    for (index, line) in lines.iter().enumerate() {
        out.push_str(&line.contents);
        if index == last && !including_trailing_line_ending {
            continue;
        }
        out.push_str(line.line_ending.as_deref().unwrap_or(base));
    }
    out
}

/// The whole lines `selection` touches, terminator included.
fn line_block(text: &str, selection: &Range<usize>) -> Range<usize> {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let block_start = text[..floor_char_boundary(text, start)]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    let block_end = block_end_of(text, end);
    block_start..block_end
}

/// Reorder the selected lines with `reorder`, keeping each line's own
/// terminator attached to it.
///
/// The selection that comes back covers the first line's text, which is what
/// CotEditor leaves highlighted after a sort: the block the user picked is
/// still the block they are looking at, and the caret is at its head.
fn reorder_lines(
    text: &str,
    selection: &Range<usize>,
    reorder: impl FnOnce(&mut Vec<LogicalLine>),
) -> Edit {
    let block = line_block(text, selection);
    let mut lines = logical_lines(text, &block);
    let includes_trailing = lines.last().is_some_and(|line| line.line_ending.is_some());

    // One line is already sorted, and a block with no terminators at all has
    // nothing to re-attach — CotEditor bails out of both.
    if lines.len() < 2 {
        return Edit::unchanged(text, selection.clone());
    }
    let Some(base) = lines.iter().find_map(|line| line.line_ending.clone()) else {
        return Edit::unchanged(text, selection.clone());
    };

    reorder(&mut lines);

    let joined = join_logical_lines(&lines, &base, includes_trailing);
    let head = lines.first().map_or(0, |line| line.contents.len());
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..block.start]);
    out.push_str(&joined);
    out.push_str(&text[block.end..]);
    Edit {
        text: out,
        selection: block.start..block.start + head,
    }
}

/// Compare two sort keys under `options`.
fn compare_keys(a: &Option<String>, b: &Option<String>, options: &SortOptions) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => {
            // A pair of numbers is compared as numbers; everything else — and
            // any pair where the numbers are equal — falls back to text.
            if options.numeric
                && let (Some(x), Some(y)) = (leading_number(a), leading_number(b))
                && x != y
            {
                return x.partial_cmp(&y).unwrap_or(Ordering::Equal);
            }
            if options.ignores_case {
                a.to_lowercase().cmp(&b.to_lowercase())
            } else {
                a.cmp(b)
            }
        }
        // A line with no key at all sorts after one that has a key.
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (None, None) => Ordering::Equal,
    }
}

/// The number at the head of `value`, if there is one.
///
/// CotEditor reads numbers with `FloatingPointFormatStyle`, which consumes a
/// *prefix*: `-1000.1 m/s` is `-1000.1`, and `dog 10` is nothing at all.
/// `f64::from_str` insists on the whole string, so the leading number is cut
/// out first.
///
/// Grouping separators follow the rule ICU applies — a separator only counts
/// when exactly three digits follow it — which is why `-1000,1` reads as
/// `-1000` and not as `-10001`. The locale is fixed to the one CotEditor falls
/// back on, so `.` is the decimal point and `,` and a space group digits.
fn leading_number(value: &str) -> Option<f64> {
    let text = value.trim_start();
    let bytes = text.as_bytes();
    let mut cleaned = String::new();
    let mut i = 0;

    if let Some(&sign @ (b'+' | b'-')) = bytes.first() {
        cleaned.push(sign as char);
        i = 1;
    }

    let integer_start = i;
    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    if i == integer_start {
        return None;
    }
    cleaned.push_str(&text[integer_start..i]);

    while let Some(&separator) = bytes.get(i)
        && matches!(separator, b',' | b' ')
    {
        let group = i + 1;
        let end = group + 3;
        if end > bytes.len() || !bytes[group..end].iter().all(u8::is_ascii_digit) {
            break;
        }
        cleaned.push_str(&text[group..end]);
        i = end;
    }

    if bytes.get(i) == Some(&b'.') {
        let point = i;
        i += 1;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i > point + 1 {
            cleaned.push_str(&text[point..i]);
        }
    }

    cleaned.parse().ok()
}

/// Remove duplicate lines, keeping the first occurrence.
pub fn delete_duplicate_lines(
    text: &str,
    selection: &Range<usize>,
    case_insensitive: bool,
) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let block_start = text[..floor_char_boundary(text, start)]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    let block_end = block_end_of(text, end);
    let block = &text[block_start..block_end];
    let trailing_newline = block.ends_with('\n');
    let body = block.trim_end_matches('\n');
    let lines: Vec<&str> = if body.is_empty() {
        Vec::new()
    } else {
        body.split('\n').collect()
    };

    let mut seen = std::collections::HashSet::new();
    let mut kept = Vec::with_capacity(lines.len());
    for line in lines {
        let key = if case_insensitive {
            line.to_lowercase()
        } else {
            line.to_string()
        };
        if seen.insert(key) {
            kept.push(line);
        }
    }

    let mut joined = kept.join("\n");
    if trailing_newline && !joined.is_empty() {
        joined.push('\n');
    }
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..block_start]);
    out.push_str(&joined);
    out.push_str(&text[block_end..]);
    Edit {
        text: out,
        selection: block_start..block_start + joined.len(),
    }
}

/// Which case transformation to apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseTransform {
    Upper,
    Lower,
    Capitalize,
}

/// Change the case of the selection.
pub fn transform_case(text: &str, selection: &Range<usize>, transform: CaseTransform) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let start = floor_char_boundary(text, start);
    let end = floor_char_boundary(text, end);
    if start == end {
        return Edit::unchanged(text.to_string(), selection.clone());
    }
    let selected = &text[start..end];
    let replaced = match transform {
        CaseTransform::Upper => selected.to_uppercase(),
        CaseTransform::Lower => selected.to_lowercase(),
        CaseTransform::Capitalize => capitalize_words(selected),
    };
    let mut out = String::with_capacity(text.len() + replaced.len());
    out.push_str(&text[..start]);
    out.push_str(&replaced);
    out.push_str(&text[end..]);
    Edit {
        text: out,
        selection: start..start + replaced.len(),
    }
}

/// Uppercase the first letter of each word, leaving the rest untouched —
/// CotEditor's "Capitalize", which is *not* title-casing.
fn capitalize_words(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut at_word_start = true;
    for c in input.chars() {
        if c.is_alphanumeric() {
            if at_word_start {
                out.extend(c.to_uppercase());
                at_word_start = false;
            } else {
                out.push(c);
            }
        } else {
            at_word_start = true;
            out.push(c);
        }
    }
    out
}

/// Replace every curly quote in the selection with the straight one.
///
/// CotEditor's `straightenQuotesInSelection:`, which is its own
/// `String.straighteningQuotes` applied to the selection. That property is two
/// character classes and nothing more — the four single quotation marks of the
/// U+2018 block fold to `'`, the four double ones of the U+201C block fold to
/// `"` — so guillemets, primes, the fullwidth forms and the straight quotes
/// themselves are all left alone.
///
/// Upstream greys this item out while the selection is empty, even though its
/// command would work on the word under the cursor, and it says why in its own
/// source: to keep the item's state the same as `Replace Quotes`, which does
/// need a selection. The empty case here is therefore the no-op it is for every
/// other transform in this module; the caller is what tells the user.
pub fn straighten_quotes(text: &str, selection: &Range<usize>) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let start = floor_char_boundary(text, start);
    let end = floor_char_boundary(text, end);
    if start == end {
        return Edit::unchanged(text.to_string(), selection.clone());
    }

    let replaced: String = text[start..end]
        .chars()
        .map(|c| match c {
            // U+2018 ‘, U+2019 ’, U+201A ‚, U+201B ‛
            '\u{2018}'..='\u{201B}' => '\'',
            // U+201C “, U+201D ”, U+201E „, U+201F ‟
            '\u{201C}'..='\u{201F}' => '"',
            other => other,
        })
        .collect();

    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..start]);
    out.push_str(&replaced);
    out.push_str(&text[end..]);
    Edit {
        text: out,
        selection: start..start + replaced.len(),
    }
}

/// *Edit ▸ Substitutions ▸ Replace Quotes*: the selection's straight quotes
/// become curly ones, by context.
///
/// AppKit's `replaceQuotesInSelection:` is a responder action with no public
/// implementation, so the rules below were measured against a live `NSTextView`
/// (macOS 26, `automaticQuoteSubstitutionEnabled = YES`) rather than guessed:
///
/// * a quote opens when it is at the start of the text or preceded by
///   whitespace, an opening bracket, a dash, a slash or another opening quote;
/// * a single quote closes when it follows a letter or digit — `don't`, `5'2"` —
///   and a double quote does the same (`中文"词"` → `中文”词”`, because the
///   CJK ideograph before it is a letter);
/// * a lone `'` followed by one of AppKit's elisions (`'tis`, `'twas`, `'til`,
///   `'n`, `'s`, `'t`) closes when the text continues past the word and opens
///   when the word ends the text, which is what `'tis` → `‘tis` at the very end
///   but `x 'tis y` → `x ’tis y` shows;
/// * `'` between letters is an apostrophe (`rock'n'roll`), never a pair.
///
/// The result is a replacement plus the range the *first* changed character
/// ends up at, which is where AppKit leaves the caret: a selection that starts
/// with a quote collapses to just after it.
pub fn smart_quotes(text: &str, selection: &Range<usize>) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let start = floor_char_boundary(text, start);
    let end = floor_char_boundary(text, end);
    if start == end {
        return Edit::unchanged(text.to_string(), selection.clone());
    }

    let mut replaced = String::with_capacity(end - start);
    // The character before the one being converted, *after* conversion. The
    // probe shows the decision reads the output: a second `'` after a produced
    // `‘` closes, while `'` after a produced `“` opens.
    let mut previous = text[..start].chars().next_back();
    let mut caret = None;
    for (offset, character) in text[start..end].char_indices() {
        let replacement = match character {
            '"' => {
                if opens_quote(previous, '"') {
                    '\u{201C}'
                } else {
                    '\u{201D}'
                }
            }
            '\'' => {
                let after = &text[start + offset + character.len_utf8()..];
                let next = after.chars().next();
                if previous.is_some_and(is_letter_or_digit) && next.is_some_and(is_letter_or_digit)
                {
                    // A letter on both sides: `rock'n'roll`.
                    '\u{2019}'
                } else if previous.is_some_and(is_letter_or_digit) {
                    // After a letter or digit: `5'2"`, `word'`.
                    '\u{2019}'
                } else if opens_quote(previous, '\'') && !elided_word_closes(after) {
                    '\u{2018}'
                } else {
                    '\u{2019}'
                }
            }
            other => other,
        };
        if caret.is_none() && replacement != character {
            // AppKit leaves an empty selection just after the first changed
            // character.
            caret = Some(start + offset + replacement.len_utf8());
        }
        replaced.push(replacement);
        previous = Some(replacement);
    }
    // Nothing converted: AppKit leaves the text and the selection alone.
    let Some(caret) = caret else {
        return Edit::unchanged(text.to_string(), selection.clone());
    };

    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..start]);
    out.push_str(&replaced);
    out.push_str(&text[end..]);
    Edit {
        text: out,
        selection: caret..caret,
    }
}

/// Whether a `quote` in the position after `previous` opens.
///
/// Measured: nothing, whitespace, `(`, `[`, `{`, `<`, `-`, `/` and `\` open.
/// So does an *opening quote of the other kind* — `“` before `'` gives `“'` →
/// `“‘` — while an opening quote of the same kind closes (`""` → `“”`).
/// Everything else, letters and digits and closing quotes included, closes.
fn opens_quote(previous: Option<char>, quote: char) -> bool {
    match previous {
        None => true,
        Some(c) if c.is_whitespace() => true,
        Some('(' | '[' | '{' | '<' | '-' | '/' | '\\') => true,
        Some('\u{2018}') => quote == '"',
        Some('\u{201C}') => quote == '\'',
        Some(_) => false,
    }
}

fn is_letter_or_digit(c: char) -> bool {
    c.is_alphanumeric()
}

/// Whether the apostrophe starting `after` opens one of AppKit's elided words
/// *and* the text continues past it.
///
/// Measured against `replaceQuotesInSelection:`: `'tis`, `'twas`, `'til`, `'n`,
/// `'s` and `'t` close when something follows the word (`x 'tis y` →
/// `x ’tis y`, `'tis ` → `’tis `) and open when the word ends the text
/// (`'tis` → `‘tis`). The other short forms AppKit knows — `'em`, `'m`, `'d`,
/// `'ll`, `'re`, `'ve`, `'twere` — always open, so they are not listed.
fn elided_word_closes(after: &str) -> bool {
    const ELISIONS: [&str; 6] = ["tis", "twas", "til", "n", "s", "t"];
    let word: String = after
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect::<String>()
        .to_ascii_lowercase();
    ELISIONS.contains(&word.as_str()) && after.chars().count() > word.chars().count()
}

/// *Edit ▸ Substitutions ▸ Replace Dashes*: runs of hyphens become dashes.
///
/// Measured the same way as [`smart_quotes`], against
/// `replaceDashesInSelection:`:
///
/// * a single hyphen is left alone (`a-b`, `1-2`, ` - `);
/// * a run of exactly two between digits is an en dash (`1--2` → `1–2`); every
///   other run is em dashes;
/// * a run of `n` hyphens becomes `n / 2` em dashes — 2 and 3 give one, 4 and 5
///   give two, 6 and 7 give three;
/// * a run that only partly overlaps the selection is left untouched
///   altogether: with `a----b` selected as just the middle two hyphens nothing
///   happens at all.
pub fn smart_dashes(text: &str, selection: &Range<usize>) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let start = floor_char_boundary(text, start);
    let end = floor_char_boundary(text, end);
    if start == end {
        return Edit::unchanged(text.to_string(), selection.clone());
    }

    let mut replaced = String::with_capacity(end - start);
    let mut caret = None;
    let mut previous = text[..start].chars().next_back();
    let mut chars = text[start..end].char_indices().peekable();
    while let Some((offset, character)) = chars.next() {
        if character != '-' {
            replaced.push(character);
            previous = Some(character);
            continue;
        }
        let mut run = 1;
        while chars.peek().is_some_and(|(_, c)| *c == '-') {
            chars.next();
            run += 1;
        }
        // A run cut by the selection boundary is not converted. The probe shows
        // `a----b` with the middle two hyphens selected staying as it is.
        let cut_left = start + offset > 0 && text[..start + offset].ends_with('-');
        let run_end = start + offset + run;
        let cut_right = text[run_end..].starts_with('-');
        if run == 1 || cut_left || cut_right {
            for _ in 0..run {
                replaced.push('-');
            }
            previous = Some('-');
            continue;
        }
        let after = text[run_end..].chars().next();
        let en_dash = run == 2
            && previous.is_some_and(|c| c.is_ascii_digit())
            && after.is_some_and(|c| c.is_ascii_digit());
        let dash = if en_dash { '\u{2013}' } else { '\u{2014}' };
        let count = if en_dash { 1 } else { run / 2 };
        if caret.is_none() {
            caret = Some(start + offset + dash.len_utf8());
        }
        for _ in 0..count {
            replaced.push(dash);
        }
        previous = Some(dash);
    }
    // Nothing converted — a lone hyphen, or a run cut by the selection edge:
    // AppKit leaves the text and the selection alone.
    let Some(caret) = caret else {
        return Edit::unchanged(text.to_string(), selection.clone());
    };

    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..start]);
    out.push_str(&replaced);
    out.push_str(&text[end..]);
    Edit {
        text: out,
        selection: caret..caret,
    }
}

/// One entry of the system *Text Replacement* dictionary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextReplacement {
    /// The text that is typed and matched.
    pub replace: String,
    /// What it turns into.
    pub with: String,
}

/// *Edit ▸ Substitutions ▸ Replace Text*: apply the system dictionary to the
/// selection.
///
/// AppKit's `replaceTextInSelection:` reads the user's Text Replacement list
/// (System Settings ▸ Keyboard ▸ Text, `NSUserDictionaryReplacementItems`) and
/// rewrites whole words in the selection. The matching rules below were
/// measured against a live `NSTextView` with a dictionary holding `shi → ⑩`:
///
/// * matching is case-insensitive (`SHI`, `Shi`, `sHi` all match) and the
///   replacement keeps the dictionary's own casing;
/// * a match must sit on word boundaries: `xshi`, `shix`, `shishi` and `shi1`
///   are left alone, while `(shi)`, `shi.`, `"shi"`, `shi。`, `shi_`, `-shi`
///   and `中文shi中文` all match. `shi/`, `/shi`, `shi's` and `a\u{301}shi` do
///   **not** — a slash and an apostrophe are treated as word characters, and a
///   combining mark makes the neighbouring character part of the word. An
///   underscore does not block (`shi_`, `_shi`);
/// * every match in the selection is replaced, including several in one line;
/// * a bare caret changes nothing.
///
/// An empty dictionary, or one with no match, leaves the text exactly as it is.
pub fn replace_text(
    text: &str,
    selection: &Range<usize>,
    replacements: &[TextReplacement],
) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let start = floor_char_boundary(text, start);
    let end = floor_char_boundary(text, end);
    if start == end || replacements.is_empty() {
        return Edit::unchanged(text.to_string(), selection.clone());
    }

    let selected = &text[start..end];
    let mut replaced = String::with_capacity(selected.len());
    let mut caret = None;
    let mut index = 0;
    while index < selected.len() {
        let rest = &selected[index..];
        // Longest entry first, so `abc` wins over `ab` when both are listed —
        // the system panel offers no ordering, and a shorter match would hide
        // the longer one.
        let mut matched = None;
        for entry in replacements {
            if entry.replace.is_empty() {
                continue;
            }
            let candidate = rest.get(..entry.replace.len());
            let Some(candidate) = candidate else {
                continue;
            };
            if !candidate.eq_ignore_ascii_case(&entry.replace)
                && candidate.to_lowercase() != entry.replace.to_lowercase()
            {
                continue;
            }
            // The boundaries are read from the whole document, not from the
            // selection: the probe shows `shix` staying untouched even when
            // the selection ends before the `x`.
            if !at_word_boundary(text, start + index, entry.replace.len()) {
                continue;
            }
            if matched
                .as_ref()
                .is_none_or(|(length, _): &(usize, &TextReplacement)| entry.replace.len() > *length)
            {
                matched = Some((entry.replace.len(), entry));
            }
        }
        match matched {
            Some((length, entry)) => {
                if caret.is_none() {
                    caret = Some(start + index + entry.with.len());
                }
                replaced.push_str(&entry.with);
                index += length;
            }
            None => {
                let character = rest.chars().next().expect("a character");
                replaced.push(character);
                index += character.len_utf8();
            }
        }
    }

    let Some(caret) = caret else {
        return Edit::unchanged(text.to_string(), selection.clone());
    };
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..start]);
    out.push_str(&replaced);
    out.push_str(&text[end..]);
    Edit {
        text: out,
        selection: caret..caret,
    }
}

/// Whether `text[start..start + length]` sits on the word boundaries AppKit
/// uses for text replacement.
///
/// Measured: letters, digits, `/`, `'` and combining marks count as word
/// characters on both sides; whitespace, punctuation (underscore included), CJK
/// ideographs and the selection edges do not.
fn at_word_boundary(text: &str, start: usize, length: usize) -> bool {
    let before = text[..start].chars().next_back();
    let after = text[start + length..].chars().next();
    !before.is_some_and(is_word_character) && !after.is_some_and(is_word_character)
}

fn is_word_character(c: char) -> bool {
    // Measured: `shi_` and `_shi` both match, so an underscore is not a word
    // character here even though a regex `\b` would call it one.
    if matches!(c, '/' | '\'' | '\u{2019}') {
        return true;
    }
    // A combining mark belongs to the character before it, so `a\u{301}shi` must
    // not match — the accent makes the `a` part of the word.
    if matches!(c as u32, 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x20D0..=0x20FF) {
        return true;
    }
    // CJK ideographs and kana do not block a match (`中文shi中文` → `中文⑩中文`),
    // while Hangul, Latin, Greek and Cyrillic letters do (`한글shi한글` is left
    // alone). That is the same split the system's word segmentation makes, and
    // the reason this cannot be `is_alphanumeric` alone.
    c.is_alphanumeric() && !is_cjk_ideograph_or_kana(c)
}

/// Whether `c` is a CJK ideograph or a kana, the scripts the system's text
/// replacement treats as word *separators* rather than word characters.
fn is_cjk_ideograph_or_kana(c: char) -> bool {
    matches!(c as u32,
        0x3040..=0x30FF      // Hiragana and Katakana
        | 0x31F0..=0x31FF    // Katakana phonetic extensions
        | 0x3400..=0x4DBF    // CJK Unified Ideographs Extension A
        | 0x4E00..=0x9FFF    // CJK Unified Ideographs
        | 0xF900..=0xFAFF    // CJK Compatibility Ideographs
        | 0xFF66..=0xFF9F    // Halfwidth Katakana
        | 0x20000..=0x3FFFF  // Extensions B and beyond
    )
}

#[cfg(test)]
mod substitution_tests {
    use super::*;

    fn quoted(text: &str) -> String {
        smart_quotes(text, &(0..text.len())).text
    }

    fn dashed(text: &str) -> String {
        smart_dashes(text, &(0..text.len())).text
    }

    /// Every expectation here is a measured `NSTextView` result, not a guess;
    /// see the doc comments on [`smart_quotes`] and [`smart_dashes`].
    #[test]
    fn quotes_follow_the_measured_appkit_rules() {
        for (input, expected) in [
            ("\"a b\"", "\u{201C}a b\u{201D}"),
            ("a \"b\" c", "a \u{201C}b\u{201D} c"),
            ("\"\"", "\u{201C}\u{201D}"),
            ("''", "\u{2018}\u{2019}"),
            ("'a'", "\u{2018}a\u{2019}"),
            ("a'b", "a\u{2019}b"),
            ("(\"x\")", "(\u{201C}x\u{201D})"),
            ("[\"x\"]", "[\u{201C}x\u{201D}]"),
            (" \"x\" ", " \u{201C}x\u{201D} "),
            (
                "\u{4E2D}\u{6587}\"\u{8BCD}\"",
                "\u{4E2D}\u{6587}\u{201D}\u{8BCD}\u{201D}",
            ),
            (
                "He said \"don't\".",
                "He said \u{201C}don\u{2019}t\u{201D}.",
            ),
            ("`code`", "`code`"),
            ("5'", "5\u{2019}"),
            ("5'2\"", "5\u{2019}2\u{201D}"),
            ("''x''", "\u{2018}\u{2019}x\u{2019}\u{2019}"),
            (
                "nested \"a 'b' c\" end",
                "nested \u{201C}a \u{2018}b\u{2019} c\u{201D} end",
            ),
            ("rock'n'roll", "rock\u{2019}n\u{2019}roll"),
            ("l'ami", "l\u{2019}ami"),
            ("\u{201C}'", "\u{201C}\u{2018}"),
            ("\u{2018}\"", "\u{2018}\u{201C}"),
            ("'tis", "\u{2018}tis"),
            ("'tis y", "\u{2019}tis y"),
            ("x 'tis y", "x \u{2019}tis y"),
            ("x 'em y", "x \u{2018}em y"),
            ("x 'twere y", "x \u{2018}twere y"),
        ] {
            assert_eq!(quoted(input), expected, "{input:?}");
        }
    }

    #[test]
    fn dashes_follow_the_measured_appkit_rules() {
        for (input, expected) in [
            ("a - b", "a - b"),
            ("a -- b", "a \u{2014} b"),
            ("1--2", "1\u{2013}2"),
            ("1 -- 2", "1 \u{2014} 2"),
            ("1-2", "1-2"),
            ("a--b", "a\u{2014}b"),
            ("a---b", "a\u{2014}b"),
            ("a----b", "a\u{2014}\u{2014}b"),
            ("a-----b", "a\u{2014}\u{2014}b"),
            ("a------b", "a\u{2014}\u{2014}\u{2014}b"),
            ("a--------b", "a\u{2014}\u{2014}\u{2014}\u{2014}b"),
            ("1---2", "1\u{2014}2"),
            ("1--2--3", "1\u{2013}2\u{2013}3"),
            ("v1.2--3.4", "v1.2\u{2013}3.4"),
            ("x - y - z", "x - y - z"),
            (" - ", " - "),
            (" -- ", " \u{2014} "),
            ("--", "\u{2014}"),
            ("---", "\u{2014}"),
            ("a--", "a\u{2014}"),
            ("--b", "\u{2014}b"),
            ("A-B", "A-B"),
            ("word--word", "word\u{2014}word"),
        ] {
            assert_eq!(dashed(input), expected, "{input:?}");
        }
    }

    /// A transform with nothing selected does nothing, and leaves the caret
    /// where it was — the probe shows the same for a bare caret.
    #[test]
    fn an_empty_selection_is_left_alone() {
        let edit = smart_dashes("a--b", &(2..2));
        assert_eq!(edit.text, "a--b");
        assert_eq!(edit.selection, 2..2);
        let edit = smart_quotes("\"hi\"", &(2..2));
        assert_eq!(edit.text, "\"hi\"");
        assert_eq!(edit.selection, 2..2);
    }

    /// The caret lands just after the first changed character, which is where
    /// AppKit leaves it: `"a b"` selected whole becomes `“a b”` with an empty
    /// caret right after the opening quote, and `a--b` becomes `a—b` with the
    /// caret after the dash.
    ///
    /// The numbers differ from the probe transcript by design: AppKit reports
    /// UTF-16 offsets (`1` after `“`), while these are UTF-8 byte offsets
    /// (`3`, the width of `“`). Both name the same place between characters.
    #[test]
    fn the_caret_follows_the_first_change() {
        assert_eq!(smart_quotes("\"a b\"", &(0..5)).selection, 3..3);
        assert_eq!(smart_dashes("a--b", &(0..4)).selection, 4..4);
        let edit = smart_dashes("xa--by", &(2..4));
        assert_eq!(edit.text, "xa\u{2014}by");
        assert_eq!(edit.selection, 5..5);
    }

    /// The context comes from the whole document, not from the selection: a
    /// selected `--` between digits is an en dash even though the digits are
    /// outside the selection.
    #[test]
    fn context_outside_the_selection_counts() {
        let edit = smart_dashes("1--2", &(1..3));
        assert_eq!(edit.text, "1\u{2013}2");
        let edit = smart_quotes("x\"y\"z", &(1..4));
        assert_eq!(edit.text, "x\u{201D}y\u{201D}z");
    }

    fn dictionary() -> Vec<TextReplacement> {
        vec![
            TextReplacement {
                replace: "shi".into(),
                with: "\u{2469}".into(),
            },
            TextReplacement {
                replace: "qi".into(),
                with: "\u{2466}".into(),
            },
            // A longer entry that starts with a shorter one, to check that the
            // longest match wins.
            TextReplacement {
                replace: "shirt".into(),
                with: "SHIRT".into(),
            },
        ]
    }

    fn replaced(text: &str) -> String {
        replace_text(text, &(0..text.len()), &dictionary()).text
    }

    /// Every expectation is a measured `NSTextView` result; see the doc comment
    /// on [`replace_text`].
    #[test]
    fn text_replacement_follows_the_measured_appkit_rules() {
        for (input, expected) in [
            ("shi", "\u{2469}"),
            ("x shi y", "x \u{2469} y"),
            ("(shi)", "(\u{2469})"),
            ("shi.", "\u{2469}."),
            ("\"shi\"", "\"\u{2469}\""),
            ("shi\u{3002}", "\u{2469}\u{3002}"),
            ("shi_", "\u{2469}_"),
            ("_shi", "_\u{2469}"),
            ("-shi", "-\u{2469}"),
            ("shi-shI", "\u{2469}-\u{2469}"),
            (
                "\u{4E2D}\u{6587}shi\u{4E2D}\u{6587}",
                "\u{4E2D}\u{6587}\u{2469}\u{4E2D}\u{6587}",
            ),
            ("SHI", "\u{2469}"),
            ("Shi", "\u{2469}"),
            // Word characters on either side stop the match.
            ("xshi", "xshi"),
            ("shix", "shix"),
            ("shishi", "shishi"),
            ("shi1", "shi1"),
            ("1shi", "1shi"),
            ("shi/", "shi/"),
            ("/shi", "/shi"),
            ("shi's", "shi's"),
            // A combining mark makes the neighbour part of the word.
            ("a\u{301}shi", "a\u{301}shi"),
            // Several matches in one selection.
            ("shi shi shi", "\u{2469} \u{2469} \u{2469}"),
            ("a. shi b", "a. \u{2469} b"),
            // The longest entry wins.
            ("shirt", "SHIRT"),
            // Nothing to do.
            ("nothing here", "nothing here"),
        ] {
            assert_eq!(replaced(input), expected, "{input:?}");
        }
    }

    /// An empty dictionary and an empty selection both leave the text alone.
    #[test]
    fn text_replacement_without_work_changes_nothing() {
        let edit = replace_text("shi", &(0..3), &[]);
        assert_eq!(edit.text, "shi");
        assert_eq!(edit.selection, 0..3);
        let edit = replace_text("shi", &(3..3), &dictionary());
        assert_eq!(edit.text, "shi");
        assert_eq!(edit.selection, 3..3);
        // A selection with no match keeps its own range.
        let edit = replace_text("x shi y", &(0..2), &dictionary());
        assert_eq!(edit.text, "x shi y");
        assert_eq!(edit.selection, 0..2);
    }

    /// The caret lands after the first replacement, the way AppKit leaves it
    /// (`x shi y` selected whole ends with an empty caret at 3 in UTF-16).
    #[test]
    fn text_replacement_leaves_the_caret_after_the_first_match() {
        let edit = replace_text("x shi y", &(0..7), &dictionary());
        assert_eq!(edit.text, "x \u{2469} y");
        assert_eq!(edit.selection, 5..5);
    }

    /// A run of hyphens only partly inside the selection is not converted at
    /// all: `a----b` with just the middle two hyphens selected stays as it is.
    #[test]
    fn a_partly_selected_dash_run_is_untouched() {
        for selection in [1..3, 1..4, 2..4] {
            let edit = smart_dashes("a----b", &selection);
            assert_eq!(edit.text, "a----b", "{selection:?}");
            assert_eq!(edit.selection, selection);
        }
        let edit = smart_dashes("a----b", &(1..5));
        assert_eq!(edit.text, "a\u{2014}\u{2014}b");
    }
}

/// Which width conversion to apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidthTransform {
    /// Every character, including punctuation and katakana.
    Full,
    /// Only ASCII letters and digits.
    FullAlphanumeric,
    Half,
    HalfAlphanumeric,
}

/// Convert between full-width and half-width forms.
pub fn transform_width(text: &str, selection: &Range<usize>, transform: WidthTransform) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let start = floor_char_boundary(text, start);
    let end = floor_char_boundary(text, end);
    if start == end {
        return Edit::unchanged(text.to_string(), selection.clone());
    }
    let selected = &text[start..end];
    let replaced = match transform {
        WidthTransform::Full => to_full_width(selected, true),
        WidthTransform::FullAlphanumeric => to_full_width(selected, false),
        WidthTransform::Half => to_half_width(selected, true),
        WidthTransform::HalfAlphanumeric => to_half_width(selected, false),
    };
    let mut out = String::with_capacity(text.len() + replaced.len());
    out.push_str(&text[..start]);
    out.push_str(&replaced);
    out.push_str(&text[end..]);
    Edit {
        text: out,
        selection: start..start + replaced.len(),
    }
}

fn to_full_width(input: &str, include_kana: bool) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for c in input.chars() {
        match c {
            ' ' => out.push('\u{3000}'),
            '\u{21}'..='\u{7E}' => {
                out.push(char::from_u32(c as u32 + 0xFEE0).unwrap_or(c));
            }
            '\u{FF61}'..='\u{FF9F}' if include_kana => {
                out.push_str(&half_kana_to_full(c));
            }
            _ => out.push(c),
        }
    }
    out
}

fn to_half_width(input: &str, include_kana: bool) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '\u{3000}' => out.push(' '),
            '\u{FF01}'..='\u{FF5E}' => {
                out.push(char::from_u32(c as u32 - 0xFEE0).unwrap_or(c));
            }
            '\u{3041}'..='\u{30FF}' if include_kana => {
                out.push_str(&full_kana_to_half(c));
            }
            _ => out.push(c),
        }
    }
    out
}

/// Half-width katakana, with the dakuten/handakuten forms expanded.
fn half_kana_to_full(c: char) -> String {
    const TABLE: [(char, &str); 63] = [
        ('\u{FF61}', "。"),
        ('\u{FF62}', "「"),
        ('\u{FF63}', "」"),
        ('\u{FF64}', "、"),
        ('\u{FF65}', "・"),
        ('\u{FF66}', "ヲ"),
        ('\u{FF67}', "ァ"),
        ('\u{FF68}', "ィ"),
        ('\u{FF69}', "ゥ"),
        ('\u{FF6A}', "ェ"),
        ('\u{FF6B}', "ォ"),
        ('\u{FF6C}', "ャ"),
        ('\u{FF6D}', "ュ"),
        ('\u{FF6E}', "ョ"),
        ('\u{FF6F}', "ッ"),
        ('\u{FF70}', "ー"),
        ('\u{FF71}', "ア"),
        ('\u{FF72}', "イ"),
        ('\u{FF73}', "ウ"),
        ('\u{FF74}', "エ"),
        ('\u{FF75}', "オ"),
        ('\u{FF76}', "カ"),
        ('\u{FF77}', "キ"),
        ('\u{FF78}', "ク"),
        ('\u{FF79}', "ケ"),
        ('\u{FF7A}', "コ"),
        ('\u{FF7B}', "サ"),
        ('\u{FF7C}', "シ"),
        ('\u{FF7D}', "ス"),
        ('\u{FF7E}', "セ"),
        ('\u{FF7F}', "ソ"),
        ('\u{FF80}', "タ"),
        ('\u{FF81}', "チ"),
        ('\u{FF82}', "ツ"),
        ('\u{FF83}', "テ"),
        ('\u{FF84}', "ト"),
        ('\u{FF85}', "ナ"),
        ('\u{FF86}', "ニ"),
        ('\u{FF87}', "ヌ"),
        ('\u{FF88}', "ネ"),
        ('\u{FF89}', "ノ"),
        ('\u{FF8A}', "ハ"),
        ('\u{FF8B}', "ヒ"),
        ('\u{FF8C}', "フ"),
        ('\u{FF8D}', "ヘ"),
        ('\u{FF8E}', "ホ"),
        ('\u{FF8F}', "マ"),
        ('\u{FF90}', "ミ"),
        ('\u{FF91}', "ム"),
        ('\u{FF92}', "メ"),
        ('\u{FF93}', "モ"),
        ('\u{FF94}', "ヤ"),
        ('\u{FF95}', "ユ"),
        ('\u{FF96}', "ヨ"),
        ('\u{FF97}', "ラ"),
        ('\u{FF98}', "リ"),
        ('\u{FF99}', "ル"),
        ('\u{FF9A}', "レ"),
        ('\u{FF9B}', "ロ"),
        ('\u{FF9C}', "ワ"),
        ('\u{FF9D}', "ン"),
        ('\u{FF9E}', "\u{3099}"),
        ('\u{FF9F}', "\u{309A}"),
    ];
    for (from, to) in TABLE {
        if from == c {
            return to.to_string();
        }
    }
    c.to_string()
}

fn full_kana_to_half(c: char) -> String {
    // Reverse of the table above, applied to the voiced forms first.
    const VOICED: [(char, &str); 21] = [
        ('ガ', "ｶﾞ"),
        ('ギ', "ｷﾞ"),
        ('グ', "ｸﾞ"),
        ('ゲ', "ｹﾞ"),
        ('ゴ', "ｺﾞ"),
        ('ザ', "ｻﾞ"),
        ('ジ', "ｼﾞ"),
        ('ズ', "ｽﾞ"),
        ('ゼ', "ｾﾞ"),
        ('ゾ', "ｿﾞ"),
        ('ダ', "ﾀﾞ"),
        ('ヂ', "ﾁﾞ"),
        ('ヅ', "ﾂﾞ"),
        ('デ', "ﾃﾞ"),
        ('ド', "ﾄﾞ"),
        ('バ', "ﾊﾞ"),
        ('ビ', "ﾋﾞ"),
        ('ブ', "ﾌﾞ"),
        ('ベ', "ﾍﾞ"),
        ('ボ', "ﾎﾞ"),
        ('ヴ', "ｳﾞ"),
    ];
    const SEMI: [(char, &str); 5] = [
        ('パ', "ﾊﾟ"),
        ('ピ', "ﾋﾟ"),
        ('プ', "ﾌﾟ"),
        ('ペ', "ﾍﾟ"),
        ('ポ', "ﾎﾟ"),
    ];
    const PLAIN: [(char, &str); 56] = [
        ('。', "｡"),
        ('「', "｢"),
        ('」', "｣"),
        ('、', "､"),
        ('・', "･"),
        ('ヲ', "ｦ"),
        ('ァ', "ｧ"),
        ('ィ', "ｨ"),
        ('ゥ', "ｩ"),
        ('ェ', "ｪ"),
        ('ォ', "ｫ"),
        ('ャ', "ｬ"),
        ('ュ', "ｭ"),
        ('ョ', "ｮ"),
        ('ッ', "ｯ"),
        ('ー', "ｰ"),
        ('ア', "ｱ"),
        ('イ', "ｲ"),
        ('ウ', "ｳ"),
        ('エ', "ｴ"),
        ('オ', "ｵ"),
        ('カ', "ｶ"),
        ('キ', "ｷ"),
        ('ク', "ｸ"),
        ('ケ', "ｹ"),
        ('コ', "ｺ"),
        ('サ', "ｻ"),
        ('シ', "ｼ"),
        ('ス', "ｽ"),
        ('セ', "ｾ"),
        ('ソ', "ｿ"),
        ('タ', "ﾀ"),
        ('チ', "ﾁ"),
        ('ツ', "ﾂ"),
        ('テ', "ﾃ"),
        ('ト', "ﾄ"),
        ('ナ', "ﾅ"),
        ('ニ', "ﾆ"),
        ('ヌ', "ﾇ"),
        ('ネ', "ﾈ"),
        ('ノ', "ﾉ"),
        ('ハ', "ﾊ"),
        ('ヒ', "ﾋ"),
        ('フ', "ﾌ"),
        ('ヘ', "ﾍ"),
        ('ホ', "ﾎ"),
        ('マ', "ﾏ"),
        ('ミ', "ﾐ"),
        ('ム', "ﾑ"),
        ('メ', "ﾒ"),
        ('モ', "ﾓ"),
        ('ヤ', "ﾔ"),
        ('ユ', "ﾕ"),
        ('ヨ', "ﾖ"),
        ('ラ', "ﾗ"),
        ('リ', "ﾘ"),
    ];
    for (from, to) in VOICED.iter().chain(SEMI.iter()).chain(PLAIN.iter()) {
        if *from == c {
            return (*to).to_string();
        }
    }
    // Hiragana shares its codepoints' shapes; map the common range by offset.
    if ('\u{3041}'..='\u{3093}').contains(&c) {
        let katakana = char::from_u32(c as u32 + 0x60).unwrap_or(c);
        if katakana != c {
            return full_kana_to_half(katakana);
        }
    }
    // The tail of the katakana block that the table above omits.
    const TAIL: [(char, &str); 13] = [
        ('ル', "ﾙ"),
        ('レ', "ﾚ"),
        ('ロ', "ﾛ"),
        ('ワ', "ﾜ"),
        ('ン', "ﾝ"),
        ('゛', "ﾞ"),
        ('゜', "ﾟ"),
        ('ヮ', "ﾜ"),
        ('ヰ', "ｲ"),
        ('ヱ', "ｴ"),
        ('ヵ', "ｶ"),
        ('ヶ', "ｹ"),
        ('ヽ', "ﾂ"),
    ];
    for (from, to) in TAIL {
        if from == c {
            return to.to_string();
        }
    }
    c.to_string()
}

/// Percent-encode the selection, avoiding double-encoding.
///
/// CotEditor's `urlPercentEncoded` (7.2): a run of well-formed `%XX` escapes is
/// decoded first and then re-encoded, so encoding an already-encoded string
/// leaves it alone (`a%20b` stays `a%20b`) and `%41` becomes `A`; a run that
/// does not decode to UTF-8 is kept verbatim (`%FF` stays `%FF`) while its
/// surroundings are still encoded. Everything outside such runs is encoded
/// byte by byte, keeping only the RFC 3986 unreserved characters.
pub fn url_encode(text: &str, selection: &Range<usize>) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let start = floor_char_boundary(text, start);
    let end = floor_char_boundary(text, end);
    if start == end {
        return Edit::unchanged(text.to_string(), selection.clone());
    }
    let replaced = encode_url_str(&text[start..end]);
    let mut out = String::with_capacity(text.len() + replaced.len());
    out.push_str(&text[..start]);
    out.push_str(&replaced);
    out.push_str(&text[end..]);
    Edit {
        text: out,
        selection: start..start + replaced.len(),
    }
}

/// Percent-encode every byte but the RFC 3986 unreserved characters.
fn encode_url_allowed(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(*byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The `[start, end)` byte ranges of `s` that are runs of `%XX` escapes.
fn percent_escape_runs(s: &str) -> Vec<(usize, usize)> {
    let bytes = s.as_bytes();
    let hex = |b: u8| b.is_ascii_hexdigit();
    let mut runs = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() && hex(bytes[i + 1]) && hex(bytes[i + 2]) {
            let start = i;
            let mut j = i;
            while j + 2 < bytes.len() && bytes[j] == b'%' && hex(bytes[j + 1]) && hex(bytes[j + 2])
            {
                j += 3;
            }
            runs.push((start, j));
            i = j;
        } else {
            i += 1;
        }
    }
    runs
}

/// Decode `%XX` escapes, or `None` when the result is not valid UTF-8.
fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = (bytes[i + 1] as char).to_digit(16)?;
            let lo = (bytes[i + 2] as char).to_digit(16)?;
            out.push((hi * 16 + lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The body of [`url_encode`], on a bare string.
fn encode_url_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut index = 0;
    for (start, end) in percent_escape_runs(s) {
        out.push_str(&encode_url_allowed(&s[index..start]));
        let run = &s[start..end];
        match percent_decode(run) {
            Some(decoded) => out.push_str(&encode_url_allowed(&decoded)),
            None => out.push_str(run),
        }
        index = end;
    }
    out.push_str(&encode_url_allowed(&s[index..]));
    out
}

/// Decode percent-escapes in the selection.
///
/// CotEditor's `decodeURL` is `removingPercentEncoding ?? substring`, and
/// Foundation answers `nil` for a string holding a percent sign that does not
/// start a valid escape as well as for escapes that do not decode to UTF-8.
/// Both cases therefore leave the selection exactly as it was, rather than
/// replacing it with something lossy.
pub fn url_decode(text: &str, selection: &Range<usize>) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let start = floor_char_boundary(text, start);
    let end = floor_char_boundary(text, end);
    if start == end {
        return Edit::unchanged(text.to_string(), selection.clone());
    }
    let Some(replaced) = percent_decode(&text[start..end]) else {
        return Edit::unchanged(text.to_string(), selection.clone());
    };
    let mut out = String::with_capacity(text.len() + replaced.len());
    out.push_str(&text[..start]);
    out.push_str(&replaced);
    out.push_str(&text[end..]);
    Edit {
        text: out,
        selection: start..start + replaced.len(),
    }
}

/// Which Unicode normalization form to apply.
///
/// Upstream's `UnicodeNormalizationForm`, all seven of them, in its order. The
/// first four are Unicode's own, and the `unicode-normalization` crate provides
/// them. The last three are Apple's:
///
/// * `NfkcCaseFold` is NFKC with a full case fold, and with the
///   default-ignorable code points taken out before and after — upstream calls
///   `removingDefaultIgnorableCodePoints`, which is a regular expression over
///   the `Default_Ignorable_Code_Point` property. Both pieces are Unicode data,
///   so [`unicode_tables`] carries them: the fold table and the property are
///   generated from Foundation, which is where upstream gets them.
/// * `ModifiedNfd` / `ModifiedNfc` are the forms HFS+ used. They are not
///   normalization forms at all: they are Apple's frozen tables, and the only
///   way to produce them is `CFStringGetFileSystemRepresentation` and the
///   composition-exclusion set behind `precomposedStringWithHFSPlusMapping`.
///
/// All seven are applied. Upstream lists five under *Standard Forms* and two
/// under *Modified Forms*; so does the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Normalization {
    /// Canonical decomposition.
    Nfd,
    /// Canonical composition.
    Nfc,
    /// Compatibility decomposition.
    Nfkd,
    /// Compatibility composition.
    Nfkc,
    /// NFKC, case-folded, with the default-ignorable code points removed.
    NfkcCaseFold,
    /// The decomposition HFS+ used.
    ModifiedNfd,
    /// The composition HFS+ used.
    ModifiedNfc,
}

impl Normalization {
    /// Every form, in upstream's `CaseIterable` order.
    pub const ALL: [Normalization; 7] = [
        Normalization::Nfd,
        Normalization::Nfc,
        Normalization::Nfkd,
        Normalization::Nfkc,
        Normalization::NfkcCaseFold,
        Normalization::ModifiedNfd,
        Normalization::ModifiedNfc,
    ];

    /// The five upstream calls the standard forms, which its menu lists first.
    pub const STANDARD: [Normalization; 5] = [
        Normalization::Nfd,
        Normalization::Nfc,
        Normalization::Nfkd,
        Normalization::Nfkc,
        Normalization::NfkcCaseFold,
    ];

    /// The two upstream calls the modified forms, which its menu lists after a
    /// separator.
    pub const MODIFIED: [Normalization; 2] =
        [Normalization::ModifiedNfd, Normalization::ModifiedNfc];

    /// The label the Text ▸ Unicode Normalizations submenu shows.
    pub fn name(self) -> &'static str {
        match self {
            Normalization::Nfd => "NFD",
            Normalization::Nfc => "NFC",
            Normalization::Nfkd => "NFKD",
            Normalization::Nfkc => "NFKC",
            Normalization::NfkcCaseFold => "NFKC Case-Fold",
            Normalization::ModifiedNfd => "Modified NFD",
            Normalization::ModifiedNfc => "Modified NFC",
        }
    }

    /// A stable identifier, used in an action's payload.
    pub fn identifier(self) -> &'static str {
        match self {
            Normalization::Nfd => "nfd",
            Normalization::Nfc => "nfc",
            Normalization::Nfkd => "nfkd",
            Normalization::Nfkc => "nfkc",
            Normalization::NfkcCaseFold => "nfkc-case-fold",
            Normalization::ModifiedNfd => "modified-nfd",
            Normalization::ModifiedNfc => "modified-nfc",
        }
    }

    pub fn from_identifier(identifier: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|form| form.identifier() == identifier)
    }
}

/// The HFS+ decomposition — Apple's "modified NFD".
///
/// Canonical decomposition of every character **except** the three ranges the
/// file system leaves composed — U+2000–2FFF, U+F900–FAFF and U+2F800–2FA1F —
/// with the result canonically ordered.
///
/// Both halves are measured against `CFStringGetFileSystemRepresentation`,
/// which is the function upstream calls. `é` and `가` decompose; `Ω` (U+2126),
/// `K` (U+212A), `Å` (U+212B) and the CJK compatibility ideographs keep their
/// code points, because they sit inside those ranges; and an excluded character
/// is a barrier that does not decompose its neighbours either —
/// `U+2126 U+0301` stays `U+2126 U+0301`.
fn modified_nfd(text: &str) -> String {
    let mut decomposed: Vec<char> = Vec::with_capacity(text.len());
    for character in text.chars() {
        if hfs_keeps_composed(character) {
            decomposed.push(character);
        } else {
            unicode_normalization::char::decompose_canonical(character, |part| {
                decomposed.push(part);
            });
        }
    }
    canonical_order(&mut decomposed);
    decomposed.into_iter().collect()
}

/// Whether HFS+ leaves this character as it is.
///
/// The three ranges from Apple's TN1150: these are the code points the file
/// system stores composed even though Unicode would decompose some of them.
fn hfs_keeps_composed(character: char) -> bool {
    matches!(
        character as u32,
        0x2000..=0x2FFF | 0xF900..=0xFAFF | 0x2F_800..=0x2F_A1F
    )
}

/// Put a decomposed sequence into canonical order.
///
/// Canonical ordering is the second half of a decomposition, and it is not
/// implied by decomposing each character on its own: `a U+0301 U+0316` has to
/// become `a U+0316 U+0301`, because the mark below (ccc 220) sorts before the
/// acute (ccc 230). Insertion sort, because combining sequences are short and
/// this only moves characters with a non-zero combining class.
fn canonical_order(characters: &mut [char]) {
    for index in 1..characters.len() {
        let class = unicode_normalization::char::canonical_combining_class(characters[index]);
        if class == 0 {
            continue;
        }
        let mut position = index;
        while position > 0 {
            let previous =
                unicode_normalization::char::canonical_combining_class(characters[position - 1]);
            if previous == 0 || previous <= class {
                break;
            }
            characters.swap(position - 1, position);
            position -= 1;
        }
    }
}

/// The composition HFS+ uses — Apple's "modified NFC".
///
/// Upstream's rule, transcribed: **every maximal run of characters that are
/// not Full_Composition_Exclusion is composed with NFC**, with the excluded
/// characters passed through untouched. Those characters are the ones Unicode
/// will not compose: singletons (`Ω` U+2126), non-starters (`U+0344`), and the
/// script-specific exclusions (`क़` U+0958, which decomposes but does not come
/// back together).
fn modified_nfc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run = String::new();
    for character in text.chars() {
        if is_full_composition_exclusion(character) {
            if !run.is_empty() {
                out.extend(run.nfc());
                run.clear();
            }
            out.push(character);
        } else {
            run.push(character);
        }
    }
    if !run.is_empty() {
        out.extend(run.nfc());
    }
    out
}

/// Whether `character` is in Unicode's Full_Composition_Exclusion.
///
/// Derived rather than tabulated, so it stays right as the Unicode version of
/// the normalizer moves: a character is excluded when its canonical
/// decomposition is a singleton, begins with a non-starter, or does not
/// compose back into the character. Those three cases are exactly the three
/// parts of the property's definition.
fn is_full_composition_exclusion(character: char) -> bool {
    let mut parts = Vec::new();
    unicode_normalization::char::decompose_canonical(character, |part| parts.push(part));
    match parts.split_first() {
        // A character with no decomposition at all is not excluded — it is
        // just a code point, and a combining mark has to stay in the run it
        // belongs to or nothing would ever compose.
        None => false,
        // A singleton decomposition is excluded.
        Some((first, [])) => *first != character,
        Some((first, rest)) => {
            if unicode_normalization::char::canonical_combining_class(*first) != 0 {
                return true;
            }
            let mut composed = *first;
            for part in rest {
                match unicode_normalization::char::compose(composed, *part) {
                    Some(next) => composed = next,
                    None => return true,
                }
            }
            composed != character
        }
    }
}

/// Apply `form` to the selection.
///
/// Every one of upstream's seven forms is applied. An earlier revision refused
/// NFKC Case-Fold because full case folding is a table rather than an
/// algorithm; the table is now generated (see [`unicode_tables`]), so there is
/// nothing left to refuse.
pub fn normalize(text: &str, selection: &Range<usize>, form: Normalization) -> Edit {
    let (start, end) = (
        selection.start.min(text.len()),
        selection.end.min(text.len()),
    );
    let start = floor_char_boundary(text, start);
    let end = floor_char_boundary(text, end);
    if start == end {
        return Edit::unchanged(text.to_string(), selection.clone());
    }
    let selected = &text[start..end];
    let replaced: String = match form {
        Normalization::Nfd => selected.nfd().collect(),
        Normalization::Nfc => selected.nfc().collect(),
        Normalization::Nfkd => selected.nfkd().collect(),
        Normalization::Nfkc => selected.nfkc().collect(),
        Normalization::NfkcCaseFold => nfkc_case_fold(selected),
        Normalization::ModifiedNfd => modified_nfd(selected),
        Normalization::ModifiedNfc => modified_nfc(selected),
    };
    let mut out = String::with_capacity(text.len() + replaced.len());
    out.push_str(&text[..start]);
    out.push_str(&replaced);
    out.push_str(&text[end..]);
    Edit {
        text: out,
        selection: start..start + replaced.len(),
    }
}

/// NFKC Case-Fold — upstream's `precomposedStringWithCompatibilityMappingWithCaseFold`.
///
/// The sequence is upstream's, step for step:
///
/// ```text
/// remove default-ignorables
/// NFKC
/// case fold
/// NFC
/// remove default-ignorables
/// ```
///
/// The removal happens on both sides because composition moves things around:
/// NFKC can pull a default-ignorable out of a cluster it was hiding in, and the
/// fold itself can produce one. Doing it once would leave a document that is
/// normalized by one implementation and not by the other.
///
/// The case fold is the **full** mapping, not lower-casing: `ß` folds to `ss`,
/// `ς` to `σ`, `İ` to `i` plus a combining dot. That distinction is why this
/// form needed a table at all.
fn nfkc_case_fold(text: &str) -> String {
    let stripped = remove_default_ignorable(text);
    let compatible: String = stripped.nfkc().collect();
    let mut folded = String::with_capacity(compatible.len());
    for character in compatible.chars() {
        match unicode_tables::case_fold(character as u32) {
            Some(fold) => folded.push_str(fold),
            None => folded.push(character),
        }
    }
    let composed: String = folded.nfc().collect();
    remove_default_ignorable(&composed)
}

/// Drop the default-ignorable code points, as upstream's regular expression does.
fn remove_default_ignorable(text: &str) -> String {
    text.chars()
        .filter(|character| !unicode_tables::is_default_ignorable(*character as u32))
        .collect()
}

// ---- enclosing symbols --------------------------------------------------

/// A pair of characters that enclose a region, such as `(` and `)`.
///
/// This is CotEditor's `SymbolPair`. The Select menu looks for the nearest
/// enclosing pair; a syntax's own quote delimiters are built from the same
/// shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SymbolPair {
    pub begin: char,
    pub end: char,
}

impl SymbolPair {
    pub const fn new(begin: char, end: char) -> Self {
        Self { begin, end }
    }

    /// `()`, `{}` and `[]` — the pairs a syntax names as its brackets.
    pub const BRACES: [SymbolPair; 3] = [
        SymbolPair::new('(', ')'),
        SymbolPair::new('{', '}'),
        SymbolPair::new('[', ']'),
    ];

    /// `<>`, which *Select Enclosing Symbols* adds to [`Self::BRACES`].
    pub const LTGT: SymbolPair = SymbolPair::new('<', '>');

    /// What *Select Enclosing Symbols* searches, in CotEditor's order.
    pub const ENCLOSING: [SymbolPair; 4] = [
        SymbolPair::new('(', ')'),
        SymbolPair::new('{', '}'),
        SymbolPair::new('[', ']'),
        SymbolPair::new('<', '>'),
    ];
}

/// The partner of the bracket at `index`, as a one-character range.
///
/// This is the question *highlight matching brace* asks: the caret sits right
/// after a bracket, so which bracket closes (or opens) it? It is CotEditor's
/// `indexOfSymbolPair(at:candidates:in:ignoring:escapeCharacter:)` for the case
/// that path actually uses — `SymbolPair.braces`, no pair to ignore, no escape
/// character — so nesting is counted and a stray closer ends the search.
///
/// `index` is a byte offset onto the bracket itself; the answer is the partner's
/// range, or `None` when the bracket is unmatched. An escape character would
/// make `\(` not an opener; the brace-highlighting path upstream passes none,
/// so neither does this.
pub fn matching_symbol_pair(
    text: &str,
    index: usize,
    candidates: &[SymbolPair],
) -> Option<Range<usize>> {
    if index >= text.len() || !text.is_char_boundary(index) {
        return None;
    }
    let here = text[index..].chars().next()?;
    let pair = candidates
        .iter()
        .find(|pair| pair.begin == here || pair.end == here)?;
    // A pair whose halves are the same character (a quote) is matched by
    // counting hits, which is the double-delimiter path — not what brace
    // highlighting asks, and not what this answers.
    if pair.begin == pair.end {
        return None;
    }

    if here == pair.begin {
        let mut depth = 0i64;
        for (offset, character) in text[index..].char_indices() {
            if character == pair.begin {
                depth += 1;
            } else if character == pair.end {
                depth -= 1;
                if depth == 0 {
                    let start = index + offset;
                    return Some(start..start + character.len_utf8());
                }
            }
        }
        None
    } else {
        // One level deep already: this is the closer we are pairing, so the
        // opener that takes the count to zero is its partner. Scanning back
        // also steps over the closers of inner pairs, which is what makes
        // `(a(b)c)` pair the outer halves when the caret sits before the last
        // one.
        let mut depth = 1i64;
        for (offset, character) in text[..index].char_indices().rev() {
            if character == pair.end {
                depth += 1;
            } else if character == pair.begin {
                depth -= 1;
                if depth == 0 {
                    return Some(offset..offset + character.len_utf8());
                }
            }
        }
        None
    }
}

/// The nearest range enclosed by one of `candidates`, delimiters included.
///
/// This answers the question *Select Enclosing Symbols* asks: starting from
/// `range`, which bracketed region am I inside? It is CotEditor's
/// `rangeOfEnclosingSymbolPair(at:candidates:escapeCharacter:)` with the
/// escape character left out — see the note at the end.
///
/// It works outwards in two passes. The forward pass walks on from the end of
/// `range` until it meets a closing delimiter no opener accounts for, counting
/// nesting per pair so that `{ foo {} }` does not stop at the inner `}`. The
/// backward pass then walks back from the start of `range` to the matching
/// opener, and it considers only the pair the forward pass settled on — which
/// is why `def [ foo }` finds nothing rather than pairing `[` with `}`.
///
/// `range` and the result are byte offsets; the scan itself runs on
/// characters, because a delimiter is always exactly one of them.
///
/// CotEditor also lets a caller name an escape character, so that `\(` is not
/// an opener. Nothing in SubText needs that yet: the Select menu passes no
/// escape character, and the brace-highlighting path that does is not built.
pub fn range_of_enclosing_symbol_pair(
    text: &str,
    range: &Range<usize>,
    candidates: &[SymbolPair],
) -> Option<Range<usize>> {
    if candidates.is_empty() {
        return None;
    }

    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let to_char = |offset: usize| chars.partition_point(|(byte, _)| *byte < offset);

    let mut scanner = PairScanner {
        chars: &chars,
        candidates,
        scanning: to_char(range.start)..to_char(range.end),
        pair: None,
        finished: false,
        found: false,
    };
    let found = scanner.scan()?;

    // A character index maps to the byte offset of the character sitting at
    // it; `end` points one past the last character in play, which is the end
    // of the text when the delimiter was the last thing in the document.
    let to_byte = |index: usize| chars.get(index).map_or(text.len(), |(byte, _)| *byte);
    Some(to_byte(found.start)..to_byte(found.end))
}

/// The two-pass scan behind [`range_of_enclosing_symbol_pair`].
///
/// `scanning` is a half-open range of *character* indices, so its `end` points
/// one past the last character in play — which is what makes a closing
/// delimiter part of the range the scan reports.
struct PairScanner<'a> {
    chars: &'a [(usize, char)],
    candidates: &'a [SymbolPair],
    scanning: Range<usize>,
    /// The pair the forward pass found a closer for. The backward pass then
    /// looks for that pair's opener alone, which is what stops a stray `}` in
    /// `def [ foo }` from pairing up with the `[`.
    pair: Option<SymbolPair>,
    finished: bool,
    found: bool,
}

impl PairScanner<'_> {
    /// The nearest enclosing pair, or `None` when there is not one.
    fn scan(&mut self) -> Option<Range<usize>> {
        // The backward pass always finishes — either by finding the opener or
        // by running off the start of the text — so one round trip is enough.
        while !self.finished {
            self.scan_forward();
            if self.finished {
                return None;
            }
            self.scan_backward();
        }
        self.found.then(|| self.scanning.clone())
    }

    /// Walk on to the first closing delimiter no opener accounts for.
    fn scan_forward(&mut self) {
        let start = self.scanning.start;
        let mut depths = vec![0usize; self.candidates.len()];

        for i in self.scanning.end..self.chars.len() {
            let character = self.chars[i].1;

            // An opener wins over a closer for a pair whose two halves are the
            // same character, which is how `'` and `"` are meant to read.
            if let Some(pair) = position_of_begin(self.candidates, character) {
                depths[pair] += 1;
            } else if let Some(pair) = position_of_end(self.candidates, character) {
                if depths[pair] > 0 {
                    depths[pair] -= 1;
                } else {
                    // `i + 1`, not `i`: the closer belongs to the range the
                    // scan reports, so the end has to point past it.
                    self.scanning = start..i + 1;
                    self.pair = Some(self.candidates[pair]);
                    return;
                }
            }
        }

        self.finished = true;
    }

    /// Walk back to the opener that matches the closer the forward pass found.
    fn scan_backward(&mut self) {
        // Only the pair the forward pass settled on counts now. When it found
        // nothing — because the range ended inside unclosed text — every
        // candidate is still in play.
        let narrowed;
        let candidates: &[SymbolPair] = match self.pair {
            Some(pair) => {
                narrowed = [pair];
                &narrowed
            }
            None => self.candidates,
        };

        let start = self.scanning.start;
        let end = self.scanning.end;
        let mut depths = vec![0usize; candidates.len()];

        for i in (0..start).rev() {
            let character = self.chars[i].1;

            if let Some(pair) = position_of_begin(candidates, character) {
                if depths[pair] > 0 {
                    depths[pair] -= 1;
                } else {
                    self.finished = true;
                    self.found = true;
                    self.scanning = i..end;
                    return;
                }
            } else if let Some(pair) = position_of_end(candidates, character) {
                depths[pair] += 1;
            }
        }

        self.finished = true;
    }
}

/// Index of the first candidate that opens with `character`.
fn position_of_begin(candidates: &[SymbolPair], character: char) -> Option<usize> {
    candidates.iter().position(|pair| pair.begin == character)
}

/// Index of the first candidate that closes with `character`.
fn position_of_end(candidates: &[SymbolPair], character: char) -> Option<usize> {
    candidates.iter().position(|pair| pair.end == character)
}

// ---- selection expansion ------------------------------------------------

/// The logical-line content ranges `range` covers, terminators excluded.
///
/// This is CotEditor's `lineContentsRanges(for:)`, the work behind ⌃L
/// (*Split Selection by Lines*): a multi-line selection becomes one selection
/// per line, so the next keystroke lands on all of them.
///
/// The range is cut at line starts, each piece runs to the end of its line's
/// content — so a `\r\n` pair is never split down the middle — and each piece
/// is clipped to `range`. The clipping is what makes a caret mid-line yield
/// that caret back rather than the whole line, and what keeps a selection
/// ending exactly at a line start from pulling in the line below.
pub fn line_content_ranges(text: &str, range: &Range<usize>) -> Vec<Range<usize>> {
    let start = floor_char_boundary(text, range.start.min(text.len()));
    let end = floor_char_boundary(text, range.end.min(text.len()));
    if end < start {
        return Vec::new();
    }

    let mut ranges = Vec::new();
    for (line_start, content_end) in line_bounds(text) {
        // A line counts when it holds the range's start, or when its own start
        // falls strictly inside the range. A line beginning exactly at the
        // range's end does not: the selection stopped before it.
        if line_start > start && line_start >= end {
            continue;
        }
        let from = line_start.max(start);
        let to = content_end.min(end);
        if from <= to {
            ranges.push(from..to);
        }
    }
    ranges
}

/// `(start, content_end)` for every logical line in `text`.
///
/// A line terminator is `\r\n`, a lone `\r`, or a lone `\n` — the three
/// NSString recognises, which is why a document saved with classic Mac line
/// endings still splits where its author meant it to. The final line always
/// appears, even when the text ends with a terminator and the line is empty.
fn line_bounds(text: &str) -> Vec<(usize, usize)> {
    // Scanning bytes is safe here: `\r` and `\n` are ASCII and cannot occur
    // inside a multi-byte sequence.
    let bytes = text.as_bytes();
    let mut bounds = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\r' => {
                bounds.push((start, i));
                i += if bytes.get(i + 1) == Some(&b'\n') {
                    2
                } else {
                    1
                };
                start = i;
            }
            b'\n' => {
                bounds.push((start, i));
                i += 1;
                start = i;
            }
            _ => i += 1,
        }
    }
    bounds.push((start, text.len()));
    bounds
}

/// The line number (1-based) containing `offset`, and the column (1-based).
pub fn line_and_column(text: &str, offset: usize) -> (usize, usize) {
    let offset = floor_char_boundary(text, offset.min(text.len()));
    let line = line_index_at(text, offset) + 1;
    let line_start = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    let column = text[line_start..offset].chars().count() + 1;
    (line, column)
}

/// Where the caret is, as CotEditor's status bar reports it: `(line, column,
/// location)`.
///
/// Three numbers that do **not** share a base. That is upstream's shape rather
/// than an accident of this port — `String+Counting.swift` gets them from three
/// different functions, and they are easy to reconcile wrongly:
///
/// | count | base | unit |
/// | --- | --- | --- |
/// | `Location` | 0 | grapheme clusters from the start of the text |
/// | `Line` | 1 | line endings wholly behind the caret |
/// | `Column` | 0 | grapheme clusters from the start of its own line |
///
/// The unit is Swift's `Character`, an extended grapheme cluster, which is why
/// a `\r\n` is one column wide and `🐱` is one too. `line_and_column` above
/// counts `\n` bytes and scalars instead, so it answers a different question —
/// it is the *Go to Line* dialog's, which parses a fuzzy line range and never
/// asks for a column.
///
/// A line ending belongs to the line it **terminates**: a caret sitting on the
/// `\r` of a `\r\n` is still on the line that `\r\n` ends, and only the
/// position after the whole ending is on the next line. Upstream reaches that
/// through Foundation's `getLineStart(_:end:contentsEnd:for:)`; this walks the
/// endings itself.
pub fn status_position(text: &str, offset: usize) -> (usize, usize, usize) {
    let offset = floor_char_boundary(text, offset.min(text.len()));
    let location = text[..offset].graphemes(true).count();

    let mut line = 1;
    let mut line_start = 0;
    let mut cursor = 0;
    while cursor < offset {
        match line_ending_at(text, cursor) {
            Some((_, len)) if cursor + len <= offset => {
                line += 1;
                cursor += len;
                line_start = cursor;
            }
            // The caret is inside this ending, so the ending is not behind it:
            // step over it for the scan, but leave the line alone.
            Some((_, len)) => cursor += len,
            None => cursor += text[cursor..].chars().next().map_or(1, char::len_utf8),
        }
    }

    let column = text[line_start..offset].graphemes(true).count();
    (line, column, location)
}

/// Where a line and column put the caret, as CotEditor's `fuzzyLocation` does.
///
/// CotEditor's `cot` script takes `--line` and `--column` that may be
/// negative, and counts from the end of the document when they are; the same
/// rule is what the `jump` AppleScript command uses, and it lives in
/// `String+FuzzyRange.swift` upstream. This is that rule, kept beside the other
/// offset arithmetic because it is about text rather than about arguments.
///
/// | Input | Meaning |
/// | ----- | ------- |
/// | line 0 | the first line, as line 1 does |
/// | line N > 0 | the Nth line; past the end, the end of the document |
/// | line N < 0 | counted back from the last line, -1 being the last |
/// | column 0 | the start of the line |
/// | column N > 0 | N characters into the line; past its end is an error |
/// | column N < 0 | counted back from the end of the line, -1 being its end |
///
/// A column counts extended grapheme clusters, which is what Swift's
/// `String.count` counts: a combining accent and the letter under it are one
/// column, and so is a family emoji.
pub fn fuzzy_location(text: &str, line: i64, column: i64) -> Result<usize, LocationError> {
    let lines = line_bounds(text);

    // Line 0 is line 1; upstream maps it before asking.
    let line = if line == 0 { 1 } else { line };
    // A positive line past the end is the end of the document rather than an
    // error: upstream's `rangeForLine` answers with an empty range there.
    if line > lines.len() as i64 {
        return Ok(text.len());
    }
    let index = if line > 0 {
        line - 1
    } else {
        // Negative: counted back from the last line, -1 being the last.
        lines.len() as i64 + line
    };
    if index < 0 || index >= lines.len() as i64 {
        return Err(LocationError::Line(line));
    }

    let (start, end) = lines[index as usize];
    let offset = column_offset(&text[start..end], column).ok_or(LocationError::Column(column))?;
    Ok(start + offset)
}

/// Why a line or column could not be resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocationError {
    Line(i64),
    Column(i64),
}

impl std::fmt::Display for LocationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LocationError::Line(line) => {
                write!(f, "The line number {line} is out of the range.")
            }
            LocationError::Column(column) => {
                write!(f, "The column number {column} is out of the range.")
            }
        }
    }
}

/// The byte offset a column names inside one line's contents.
///
/// Counted in extended grapheme clusters, so a column means what the status bar
/// calls a column. Negative counts back from the end, -1 being the position
/// after the last character.
fn column_offset(content: &str, column: i64) -> Option<usize> {
    let clusters: Vec<&str> = content.graphemes(true).collect();
    let length = clusters.len() as i64;
    let index = if column >= 0 {
        column
    } else {
        length + column + 1
    };
    if index < 0 || index > length {
        return None;
    }
    Some(
        clusters
            .iter()
            .take(index as usize)
            .map(|cluster| cluster.len())
            .sum(),
    )
}

/// Byte offset of the start of 1-based `line`.
pub fn offset_of_line(text: &str, line: usize) -> usize {
    if line <= 1 {
        return 0;
    }
    let mut current = 1;
    for (i, c) in text.char_indices() {
        if c == '\n' {
            current += 1;
            if current == line {
                return i + 1;
            }
        }
    }
    text.len()
}

/// How wide `line[..offset]` looks on screen, in columns.
///
/// Tabs advance to the next multiple of `tab_width`, East Asian wide
/// characters count two, combining marks count zero. *Select Column Up/Down*
/// uses this rather than a character count so the carets it adds line up
/// visually: a line of Chinese and a line of Latin text have the same
/// character column long before they have the same displayed column.
///
/// `offset` is a byte offset into `line`; a value past the end (a caret at the
/// line ending) is clamped to the line. Zero-width joiners are not collapsed,
/// so an emoji sequence can count wider than the glyph it paints as — the
/// approximation upstream avoids by asking the layout manager for a glyph
/// index. See §22.54 in `docs/PLAN.md`.
pub fn display_column(line: &str, offset: usize, tab_width: usize) -> usize {
    let tab_width = tab_width.max(1);
    let end = offset.min(line.len());
    let mut column = 0;
    for (index, ch) in line.char_indices() {
        if index >= end {
            break;
        }
        column += char_display_width(ch, column, tab_width);
    }
    column
}

/// The byte offset in `line` that sits at display `column`.
///
/// The inverse of [`display_column`], clamped to the end of the line: a target
/// column past the last character is the line's end, which is where upstream's
/// line-fragment placement puts a caret on a line too short for the run.
/// A column that falls inside a wide character resolves to its start, so the
/// caret never splits a glyph.
pub fn offset_for_display_column(line: &str, column: usize, tab_width: usize) -> usize {
    let tab_width = tab_width.max(1);
    let mut current = 0;
    for (index, ch) in line.char_indices() {
        if current >= column {
            return index;
        }
        let width = char_display_width(ch, current, tab_width);
        if current + width > column {
            return index;
        }
        current += width;
    }
    line.len()
}

fn char_display_width(ch: char, column: usize, tab_width: usize) -> usize {
    match ch {
        '\t' => tab_width - column % tab_width,
        _ => ch.width().unwrap_or(0),
    }
}

/// What a column insertion puts on each line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColumnContent {
    /// The same text on every line. An empty string is allowed: it pads the
    /// short lines without adding anything, which is how a block gets aligned
    /// before some other operation.
    Text(String),
    /// A numbered run, one value per line.
    Number(ColumnNumbering),
}

/// The numbering a [`ColumnContent::Number`] insertion runs through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnNumbering {
    /// The value on the first line.
    pub start: i64,
    /// What the value gains on every line below. Negative counts down.
    pub step: i64,
    /// Pad every value to the width of the widest one in the run.
    ///
    /// The width comes from the run itself rather than from a fixed number of
    /// digits, so `9, 10, 11` becomes `09, 10, 11` — a column that lines up
    /// even though the digits do not have the same count.
    pub leading_zeros: bool,
    /// The base the values are written in.
    pub format: ColumnNumberFormat,
}

/// The bases a numbered column can be written in — Notepad++'s four.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnNumberFormat {
    Decimal,
    Hexadecimal,
    Octal,
    Binary,
}

/// Everything one column insertion needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnInsert {
    /// The display column to insert at, 0-based.
    ///
    /// Tabs and East Asian characters count the way they are drawn, so the
    /// insertion lines up with what the user sees rather than with a character
    /// count.
    pub column: usize,
    /// The document's tab width, for the two conversions above.
    pub tab_width: usize,
    /// What to insert.
    pub content: ColumnContent,
}

/// Insert at a display column on every selected line.
///
/// This is the *Column Editor*: the lines the selection touches — or just the
/// caret's line when nothing is selected — each receive the same text, or the
/// next value of a numbered run, at the same visual column. A line too short
/// for the column is padded with spaces, so the inserted run stays in a
/// straight column; that padding is what makes this a column edit rather than
/// a find-and-replace over lines.
///
/// The selection is read the way every line command reads it: a selection that
/// stops exactly at a line start has not reached that line
/// ([`selected_line_ranges`] uses the same rule). Line terminators are left
/// untouched — CRLF and lone-CR documents keep their endings — and the padding
/// goes before the terminator, never after it.
///
/// The caret ends after the last insertion. The run is left collapsed rather
/// than selected, because a linear selection over a rectangular result would
/// shade every character between the first and last insertion.
pub fn insert_at_column(text: &str, selection: &Range<usize>, request: &ColumnInsert) -> Edit {
    let bounds = line_bounds(text);
    let (first, last) = column_line_span(&bounds, text.len(), selection);

    let count = last - first + 1;
    let values = column_values(&request.content, count);

    let mut out = String::with_capacity(text.len() + count * values.first().map_or(0, String::len));
    let mut copied = 0;
    let mut caret = 0;
    for (index, line) in (first..=last).enumerate() {
        let (line_start, content_end) = bounds[line];
        let line = &text[line_start..content_end];
        let offset =
            line_start + offset_for_display_column(line, request.column, request.tab_width);
        // Where that offset is *drawn*. Usually it is the target column; it is
        // short of it when the line ends first (a short line) or when the
        // column falls inside a tab or a wide character, which cannot be
        // split. Padding with spaces is what puts the insertion at the column
        // the user asked for in all three cases.
        let reached = display_column(line, offset - line_start, request.tab_width);
        out.push_str(&text[copied..offset]);
        if reached < request.column {
            out.push_str(&" ".repeat(request.column - reached));
        }
        out.push_str(&values[index]);
        copied = offset;
        caret = out.len();
    }
    out.push_str(&text[copied..]);

    Edit {
        text: out,
        selection: caret..caret,
    }
}

/// How many lines a column insertion would touch.
///
/// The lines the selection covers, or one line for a bare caret. The sheet
/// shows this number and [`insert_at_column`] uses the same span, so the
/// promise and the edit cannot disagree.
pub fn column_target_line_count(text: &str, selection: &Range<usize>) -> usize {
    let (first, last) = column_line_span(&line_bounds(text), text.len(), selection);
    last - first + 1
}

/// The first and last line a column insertion targets, as indices into
/// `bounds`.
fn column_line_span(
    bounds: &[(usize, usize)],
    text_len: usize,
    selection: &Range<usize>,
) -> (usize, usize) {
    let start = selection.start.min(text_len);
    let end = selection.end.min(text_len);
    let (start, end) = if start <= end {
        (start, end)
    } else {
        (end, start)
    };

    let first = line_holding(bounds, text_len, start);
    let mut last = line_holding(bounds, text_len, end);
    // A selection ending exactly at a line start does not include that line.
    // This is the same rule `line_content_ranges` states; without it, select
    // all on a document whose last line is empty would insert into a line the
    // user cannot see.
    if end > start && last > first && bounds[last].0 == end {
        last -= 1;
    }
    (first, last)
}

/// The line whose content or terminator holds `offset`.
///
/// A terminator belongs to the line it ends, so an offset inside `\r\n` is the
/// line before it. The end of the document belongs to the last line, which is
/// where a caret at EOF sits.
fn line_holding(bounds: &[(usize, usize)], text_len: usize, offset: usize) -> usize {
    for (index, &(line_start, content_end)) in bounds.iter().enumerate() {
        let next_start = bounds.get(index + 1).map_or(text_len, |bound| bound.0);
        if line_start <= offset && offset < next_start {
            return index;
        }
        if index + 1 == bounds.len() && line_start <= offset && offset <= content_end {
            return index;
        }
    }
    bounds.len().saturating_sub(1)
}

/// One insertion per target line.
fn column_values(content: &ColumnContent, count: usize) -> Vec<String> {
    match content {
        ColumnContent::Text(value) => vec![value.clone(); count],
        ColumnContent::Number(numbering) => {
            let mut values = Vec::with_capacity(count);
            let mut value = numbering.start;
            for _ in 0..count {
                values.push(column_number(value, numbering.format));
                value = value.saturating_add(numbering.step);
            }
            if numbering.leading_zeros {
                let width = values
                    .iter()
                    .map(|value| value.trim_start_matches('-').len())
                    .max()
                    .unwrap_or(0);
                for value in &mut values {
                    let padded = match value.strip_prefix('-') {
                        Some(digits) => format!("-{digits:0>width$}"),
                        None => format!("{value:0>width$}"),
                    };
                    *value = padded;
                }
            }
            values
        }
    }
}

/// A value in the chosen base, without padding. Hex letters are upper case,
/// which is how Notepad++ writes them.
fn column_number(value: i64, format: ColumnNumberFormat) -> String {
    let magnitude = value.unsigned_abs();
    let digits = match format {
        ColumnNumberFormat::Decimal => magnitude.to_string(),
        ColumnNumberFormat::Hexadecimal => format!("{magnitude:X}"),
        ColumnNumberFormat::Octal => format!("{magnitude:o}"),
        ColumnNumberFormat::Binary => format!("{magnitude:b}"),
    };
    if value < 0 {
        format!("-{digits}")
    } else {
        digits
    }
}

/// Line geometry for a whole text, computed once.
///
/// This is the **six-terminator** view — `\r\n`, `\r`, `\n`, NEL, LS, PS —
/// because that is what the status bar and the *Find All* result table report.
/// Upstream gets both from Foundation: `LineCounter` counts whatever
/// `enumerateSubstrings(.byLines)` yields, which includes the three Unicode
/// terminators.
///
/// It is deliberately *not* [`line_bounds`], the three-terminator scanner behind
/// `line_content_ranges` and the line-splitting commands. Those two are
/// NSString-based upstream as well, so the split is upstream's rather than an
/// accident here. Mixing them would put the result table's line numbers out of
/// step with the status bar's on a document written with, say, `\u{2028}`.
pub struct LineIndex {
    /// `(start, content_end)` for every line, the terminator excluded.
    bounds: Vec<(usize, usize)>,
    /// The indexed text's byte length, to clamp an out-of-range offset.
    len: usize,
}

impl LineIndex {
    /// Index `text`. The final line always appears, even when the text ends
    /// with a terminator and that line is empty.
    pub fn new(text: &str) -> Self {
        let mut bounds = Vec::new();
        let mut start = 0;
        let mut cursor = 0;
        while cursor < text.len() {
            match line_ending_at(text, cursor) {
                Some((_, len)) => {
                    bounds.push((start, cursor));
                    cursor += len;
                    start = cursor;
                }
                None => cursor += text[cursor..].chars().next().map_or(1, char::len_utf8),
            }
        }
        bounds.push((start, text.len()));
        Self {
            bounds,
            len: text.len(),
        }
    }

    /// The 1-based line number holding `offset`, and that line's content range.
    ///
    /// An offset inside a terminator belongs to the line it terminates: the
    /// `\n` of a `\r\n` is still on the line the pair ends, which is what
    /// upstream's `lineNumber(at:)` documents and what searching for the last
    /// line start at or before `offset` gives for free.
    pub fn locate(&self, offset: usize) -> (usize, Range<usize>) {
        let offset = offset.min(self.len);
        // The last line whose start is at or before `offset`. `bounds` is
        // sorted by start, so this is a partition point.
        let index = self
            .bounds
            .partition_point(|(start, _)| *start <= offset)
            .saturating_sub(1);
        let (start, end) = self.bounds[index];
        (index + 1, start..end)
    }
}

/// `text` shortened in the middle to at most `limit` characters.
///
/// CotEditor draws the inspector's path with `truncationMode(.middle)`, which
/// keeps the beginning of the path and the file name and drops the middle. GPUI
/// truncates at the end (`truncate()`), so the elision is done here, by
/// character count rather than by measured width — the inspector panel is
/// resizable, and a number that fits the default width is the honest
/// approximation. The full text is one hover away.
///
/// The tail gets the larger share: on a path, the last segment is the part
/// that identifies the file.
pub fn middle_elided(text: &str, limit: usize) -> String {
    let count = text.chars().count();
    // A limit under three cannot hold both sides and the ellipsis.
    if count <= limit || limit < 3 {
        return text.to_string();
    }
    let keep = limit - 1;
    let head = keep * 2 / 5;
    let tail = keep - head;
    let start: String = text.chars().take(head).collect();
    let end: String = text.chars().skip(count - tail).collect();
    format!("{start}…{end}")
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- transpose ---------------------------------------------------------

    #[test]
    fn transpose_swaps_the_characters_around_the_caret() {
        // Caret between 'a' and 'b' in "abc": 'a' and 'b' swap -> "bac", caret
        // moves one place forward.
        let e = transpose("abc", &(1..1));
        assert_eq!(e.text, "bac");
        assert_eq!(e.selection, 2..2);
    }

    #[test]
    fn transpose_at_line_end_swaps_the_two_before_and_stays_put() {
        // Caret at end of the line swaps the last two characters.
        let e = transpose("abc", &(3..3));
        assert_eq!(e.text, "acb");
        assert_eq!(e.selection, 3..3);
        // Mid-line caret just before a newline behaves like line end.
        let e = transpose("ab\ncd", &(2..2));
        assert_eq!(e.text, "ba\ncd");
        assert_eq!(e.selection, 2..2);
    }

    #[test]
    fn transpose_leaves_a_selection_or_the_start_alone() {
        assert_eq!(transpose("abc", &(0..2)).text, "abc");
        let e = transpose("abc", &(0..0));
        assert_eq!(e.text, "abc");
        assert_eq!(e.selection, 0..0);
    }

    /// Upstream's `transposeKeepingCRLF`: a CRLF pair is never split.
    ///
    /// `StringTransposeTests.transposeKeepingCRLF` transposes `"ab\r\ncd"` with the
    /// caret just before the CRLF and expects `"ba\r\ncd"` — the two characters
    /// *before* the line ending swap, and the pair stays whole.
    #[test]
    fn transpose_keeps_a_crlf_line_ending_intact() {
        let e = transpose("ab\r\ncd", &(2..2));
        assert_eq!(e.text, "ba\r\ncd", "the CRLF must not be split or moved");
        assert_eq!(e.selection, 2..2);
    }

    /// Upstream's `transposeWithOverlappingSwap`: a grapheme cluster is one unit.
    ///
    /// `StringTransposeTests` transposes `"b😀"` at UTF-16 offset 3 — the document
    /// end — expecting `"😀b"`. This crate indexes in bytes, so the same place is
    /// 5: `b` is one byte and the emoji four. The point of the case is that the
    /// emoji is one unit, never split.
    #[test]
    fn transpose_treats_an_emoji_as_one_character() {
        let e = transpose("b😀", &(5..5));
        assert_eq!(e.text, "😀b", "the emoji must swap whole");
    }

    #[test]
    fn transpose_never_splits_a_multibyte_character() {
        // "éa" is one char 'é' (2 bytes) then 'a'. Caret after 'a' (end):
        let e = transpose("éa", &(3..3));
        assert_eq!(e.text, "aé");
        assert_eq!(e.selection, 3..3);
    }

    /// The partner of a bracket, which is what *highlight matching brace* flashes.
    #[test]
    fn a_bracket_finds_its_partner() {
        let braces = SymbolPair::BRACES;
        let text = "(a(b)c)";
        // The outer pair, from either half.
        assert_eq!(matching_symbol_pair(text, 0, &braces), Some(6..7));
        assert_eq!(matching_symbol_pair(text, 6, &braces), Some(0..1));
        // The inner one: nesting is counted, not "the next closer".
        assert_eq!(matching_symbol_pair(text, 2, &braces), Some(4..5));
        assert_eq!(matching_symbol_pair(text, 4, &braces), Some(2..3));

        // Each kind of pair is answered by its own halves.
        assert_eq!(matching_symbol_pair("{[x]}", 0, &braces), Some(4..5));
        assert_eq!(matching_symbol_pair("{[x]}", 1, &braces), Some(3..4));
        assert_eq!(matching_symbol_pair("{[x]}", 3, &braces), Some(1..2));
    }

    #[test]
    fn an_unmatched_bracket_has_no_partner() {
        let braces = SymbolPair::BRACES;
        assert_eq!(matching_symbol_pair("(a", 0, &braces), None);
        assert_eq!(matching_symbol_pair("a)", 1, &braces), None);
        // A closer that no opener accounts for ends the backward search rather
        // than pairing across it.
        assert_eq!(matching_symbol_pair(")(", 1, &braces), None);
        // Interleaved kinds do not pair with each other.
        assert_eq!(matching_symbol_pair("(]", 0, &braces), None);
        // Not a bracket at all, out of range, and mid-character.
        assert_eq!(matching_symbol_pair("abc", 0, &braces), None);
        assert_eq!(matching_symbol_pair("(", 9, &braces), None);
        assert_eq!(matching_symbol_pair("é(", 1, &braces), None);
    }

    #[test]
    fn a_brackets_partner_is_a_byte_range() {
        // The characters around the pair are not one byte each, so the answer
        // has to be measured, not counted.
        let braces = SymbolPair::BRACES;
        let text = "é(ß)é";
        let open = text.find('(').expect("the opener");
        let close = text.find(')').expect("the closer");
        assert_eq!(
            matching_symbol_pair(text, open, &braces),
            Some(close..close + 1)
        );
        assert_eq!(
            matching_symbol_pair(text, close, &braces),
            Some(open..open + 1)
        );
        assert_eq!(&text[open + 1..close], "ß");
    }

    /// The whole document selected — what the Text-menu commands operate on
    /// when the user has picked everything.
    fn all(text: &str) -> Range<usize> {
        0..text.len()
    }

    #[test]
    fn detected_indent_style_follows_the_first_hundred_lines() {
        use super::{IndentStyle, detected_indent_style};
        // Upstream's `StringIndentingTests.detectIndentStyle` vectors.
        assert_eq!(
            detected_indent_style("\t\tfoo\tbar"),
            None,
            "one line is not enough"
        );
        assert_eq!(
            detected_indent_style("\tfoo\n\tbar\n\tbaz\n"),
            Some(IndentStyle::Tab)
        );
        assert_eq!(
            detected_indent_style("  foo\n  bar\n  baz\n"),
            Some(IndentStyle::Space)
        );
        // Two lines fall short of the three-line minimum.
        assert_eq!(detected_indent_style("\tfoo\n  bar\n"), None);
        // Two of each: neither outnumbers the other two to one.
        assert_eq!(detected_indent_style("\tfoo\n  bar\n\tbaz\n  qux\n"), None);
        // A single leading space is not space indentation.
        assert_eq!(detected_indent_style(" foo\n bar\n baz\n"), None);
        // Empty, and lines that start flush, detect nothing.
        assert_eq!(detected_indent_style(""), None);
        assert_eq!(detected_indent_style("a\nb\nc\n"), None);
        // CRLF endings do not count the `\r` as the first character.
        assert_eq!(
            detected_indent_style("\tfoo\r\n\tbar\r\n\tbaz\r\n"),
            Some(IndentStyle::Tab)
        );
        // Only the first 100 lines are looked at: three tab lines after the
        // limit cannot outweigh three space lines before it.
        let mut text = String::from("  a\n  b\n  c\n");
        for i in 0..97 {
            text.push_str(&format!("line {i}\n"));
        }
        text.push_str("\t1\n\t2\n\t3\n");
        assert_eq!(detected_indent_style(&text), Some(IndentStyle::Space));
        // A minority of space lines within the first 100 does not block a tab
        // majority of three.
        let mut text = String::from("\ta\n\tb\n\tc\n  d\n");
        for i in 0..96 {
            text.push_str(&format!("line {i}\n"));
        }
        assert_eq!(detected_indent_style(&text), Some(IndentStyle::Tab));
    }

    #[test]
    fn shift_right_then_left_is_a_round_trip() {
        let text = "one\ntwo\n";
        let right = shift_right(text, &all(text), "    ");
        assert_eq!(right.text, "    one\n    two\n");
        let left = shift_left(&right.text, &right.selection, "    ");
        assert_eq!(left.text, text);
    }

    #[test]
    fn shift_left_strips_a_partial_indent() {
        let text = "  one\n";
        assert_eq!(shift_left(text, &all(text), "    ").text, "one\n");
    }

    #[test]
    fn shift_right_skips_blank_lines() {
        let text = "one\n\ntwo";
        assert_eq!(shift_right(text, &all(text), "  ").text, "  one\n\n  two");
    }

    #[test]
    fn comment_toggle_adds_then_removes() {
        let delimiters = CommentDelimiters {
            inline: Some("//".into()),
            block: None,
        };
        let text = "let a = 1;\nlet b = 2;";
        let commented = toggle_comment(text, &all(text), &delimiters);
        assert_eq!(commented.text, "// let a = 1;\n// let b = 2;");
        let restored = toggle_comment(&commented.text, &all(&commented.text), &delimiters);
        assert_eq!(restored.text, text);
    }

    #[test]
    fn comment_toggle_preserves_indentation() {
        let delimiters = CommentDelimiters {
            inline: Some("#".into()),
            block: None,
        };
        let text = "def f():\n    return 1";
        assert_eq!(
            toggle_comment(text, &all(text), &delimiters).text,
            "# def f():\n    # return 1"
        );
    }

    /// The two Edit-pane comment options: no spacer puts the marker tight
    /// against the text, and disabling "after indentation" puts it before the
    /// indent instead of after.
    #[test]
    fn comment_options_control_spacer_and_indent() {
        let delimiters = CommentDelimiters {
            inline: Some("//".into()),
            block: None,
        };
        let text = "  x";
        let no_space = toggle_comment_with(
            text,
            &all(text),
            &delimiters,
            CommentOptions {
                insert_after_indent: true,
                append_space: false,
            },
        );
        assert_eq!(no_space.text, "  //x");
        let before_indent = toggle_comment_with(
            text,
            &all(text),
            &delimiters,
            CommentOptions {
                insert_after_indent: false,
                append_space: true,
            },
        );
        assert_eq!(before_indent.text, "//   x");
    }

    #[test]
    fn block_comment_wraps_and_unwraps() {
        let delimiters = CommentDelimiters {
            inline: None,
            block: Some(("/*".into(), "*/".into())),
        };
        let text = "abc";
        let wrapped = toggle_comment(text, &(0..3), &delimiters);
        assert_eq!(wrapped.text, "/*abc*/");
        let unwrapped = toggle_comment(&wrapped.text, &(0..wrapped.text.len()), &delimiters);
        assert_eq!(unwrapped.text, "abc");
    }

    #[test]
    fn can_uncomment_needs_delimiters() {
        let text = "// foo";
        let none = CommentDelimiters::default();
        assert!(!can_uncomment(text, &all(text), &none, true));
        assert!(!can_uncomment(text, &all(text), &none, false));
    }

    #[test]
    fn can_uncomment_with_every_line_commented() {
        // CotEditor's `checkIncompatibility`: "//" is a valid comment line,
        // so the whole selection can be uncommented.
        let delimiters = CommentDelimiters {
            inline: Some("//".into()),
            block: None,
        };
        let text = "// foo\n//\n// foo bar";
        assert!(can_uncomment(text, &all(text), &delimiters, true));
        assert!(can_uncomment(text, &all(text), &delimiters, false));
    }

    #[test]
    fn can_uncomment_with_an_uncommented_line() {
        // CotEditor's `checkPartialIncompatibility`: the blank line keeps
        // this from being a full uncomment.
        let delimiters = CommentDelimiters {
            inline: Some("//".into()),
            block: None,
        };
        let text = "// foo\n\n// foo bar";
        assert!(can_uncomment(text, &all(text), &delimiters, true));
        assert!(!can_uncomment(text, &all(text), &delimiters, false));
    }

    #[test]
    fn can_uncomment_reads_the_line_around_the_caret() {
        let delimiters = CommentDelimiters {
            inline: Some("//".into()),
            block: None,
        };
        let text = "abc\n  // foo\ndef";
        // A collapsed caret inside the comment still counts.
        assert!(can_uncomment(text, &(7..7), &delimiters, true));
        // A caret on an uncommented line does not.
        assert!(!can_uncomment(text, &(0..0), &delimiters, true));
    }

    #[test]
    fn can_uncomment_recognises_a_wrapped_block() {
        let delimiters = CommentDelimiters {
            inline: None,
            block: Some(("<-".into(), "->".into())),
        };
        let text = "<-foo->";
        assert!(can_uncomment(text, &all(text), &delimiters, true));
        assert!(can_uncomment(text, &all(text), &delimiters, false));
        // The end marker has to close the range; `bar` after it is not a
        // complete comment.
        let text = "<-foo-> bar";
        assert!(!can_uncomment(text, &all(text), &delimiters, true));
    }

    #[test]
    fn can_uncomment_stops_at_the_selections_last_line() {
        let delimiters = CommentDelimiters {
            inline: Some("//".into()),
            block: None,
        };
        let text = "// one\nplain";
        // Selecting through the newline that ends line one still targets
        // only line one.
        assert!(can_uncomment(text, &(0..7), &delimiters, false));
    }

    #[test]
    fn can_uncomment_handles_every_line_terminator() {
        let delimiters = CommentDelimiters {
            inline: Some("//".into()),
            block: Some(("/*".into(), "*/".into())),
        };
        // Cocoa's line contents exclude `\r\n` as one terminator; leaving the
        // `\r` behind made a closed block comment look unclosed.
        assert!(can_uncomment(
            "/* foo */\r\nplain",
            &(0..0),
            &delimiters,
            false
        ));
        // A classic Mac line ending is a terminator too.
        assert!(can_uncomment(
            "/* foo */\rplain",
            &(0..0),
            &delimiters,
            false
        ));
    }

    #[test]
    fn can_uncomment_does_not_slice_inside_a_character() {
        let block = CommentDelimiters {
            inline: None,
            block: Some(("/*".into(), "*/".into())),
        };
        // Measuring the missing end marker from the end of the string used to
        // land inside 語 and panic.
        assert!(!can_uncomment("/* 日本語", &(0..0), &block, false));

        let inline = CommentDelimiters {
            inline: Some("//".into()),
            block: None,
        };
        // `end - 1` is the second byte of `é`, not a character boundary.
        assert!(!can_uncomment("é", &(0..2), &inline, true));
    }

    #[test]
    fn move_lines_up_and_down_are_inverses() {
        let text = "a\nb\nc";
        let down = move_lines(text, &(0..1), false);
        assert_eq!(down.text, "b\na\nc");
        let up = move_lines(&down.text, &(2..3), true);
        assert_eq!(up.text, text);
    }

    #[test]
    fn duplicate_and_delete_line() {
        let text = "a\nb";
        let dup = duplicate_lines(text, &(0..1));
        assert_eq!(dup.text, "a\na\nb");
        let del = delete_lines(text, &(0..1));
        assert_eq!(del.text, "b");
    }

    #[test]
    fn join_lines_collapses_breaks() {
        let text = "one\n   two\nthree";
        assert_eq!(join_lines(text, &all(text)).text, "one two three");
    }

    #[test]
    fn sort_lines_ascending_and_descending() {
        let text = "banana\napple\ncherry";
        let options = SortOptions::whole_line();
        assert_eq!(
            sort_lines(text, &all(text), &SortKey::EntireLine, &options).text,
            "apple\nbanana\ncherry"
        );
        let desc = SortOptions {
            descending: true,
            ..options
        };
        assert_eq!(
            sort_lines(text, &all(text), &SortKey::EntireLine, &desc).text,
            "cherry\nbanana\napple"
        );
    }

    #[test]
    fn sort_lines_numeric_orders_by_value() {
        let text = "10\n9\n100";
        let options = SortOptions {
            numeric: true,
            ..SortOptions::whole_line()
        };
        assert_eq!(
            sort_lines(text, &all(text), &SortKey::EntireLine, &options).text,
            "9\n10\n100"
        );
    }

    #[test]
    fn sort_by_column_reads_the_field_and_leaves_short_rows_alone() {
        // CotEditor's own fixture: `dog, 🐕, 2, イヌ` and friends, sorted by the
        // third field.
        let text = "dog, 🐕, 2, イヌ\ncat, 🐈, 1, ねこ\ncow, 🐄, 3, ｳｼ\n";
        let key = SortKey::Column {
            delimiter: String::new(),
            column: 3,
        };
        assert_eq!(
            sort_lines(text, &all(text), &key, &SortOptions::default()).text,
            "cat, 🐈, 1, ねこ\ndog, 🐕, 2, イヌ\ncow, 🐄, 3, ｳｼ\n"
        );

        // A row with no such field has no key, so it sorts to the end.
        let ragged = "a,b,c\nx\ny,b,z\n";
        let key = SortKey::Column {
            delimiter: String::new(),
            column: 3,
        };
        assert_eq!(
            sort_lines(ragged, &all(ragged), &key, &SortOptions::default()).text,
            "a,b,c\ny,b,z\nx\n"
        );
    }

    #[test]
    fn sort_by_column_understands_an_escaped_delimiter() {
        let text = "b\t2\na\t1\n";
        let key = SortKey::Column {
            delimiter: "\\t".to_string(),
            column: 2,
        };
        assert_eq!(
            sort_lines(text, &all(text), &key, &SortOptions::default()).text,
            "a\t1\nb\t2\n"
        );
    }

    #[test]
    fn sort_by_regular_expression_uses_the_match_or_a_group() {
        let text = "dog, 🐕, 2, イヌ\ncat, 🐈, 1, ねこ\ncow, 🐄, 3, ｳｼ\n";
        let sorted = "cat, 🐈, 1, ねこ\ndog, 🐕, 2, イヌ\ncow, 🐄, 3, ｳｼ\n";

        let whole_match = SortKey::RegularExpression {
            pattern: ", ([0-9]),".to_string(),
            ignore_case: true,
            group: None,
        };
        assert_eq!(
            sort_lines(text, &all(text), &whole_match, &SortOptions::default()).text,
            sorted
        );

        let first_group = SortKey::RegularExpression {
            pattern: ", ([0-9]),".to_string(),
            ignore_case: true,
            group: Some(1),
        };
        assert_eq!(
            sort_lines(text, &all(text), &first_group, &SortOptions::default()).text,
            sorted
        );
    }

    #[test]
    fn a_line_without_a_key_keeps_out_of_the_way() {
        // Nothing matches `^x`, so every line has no key and the order stands.
        let text = "b\na\nc\n";
        let key = SortKey::RegularExpression {
            pattern: "^x".to_string(),
            ignore_case: true,
            group: None,
        };
        assert_eq!(
            sort_lines(text, &all(text), &key, &SortOptions::default()).text,
            text
        );
    }

    #[test]
    fn sort_keeps_the_first_line_when_asked() {
        let text = "3\n12\n1\n";
        let options = SortOptions {
            keeps_first_line: true,
            ..SortOptions::whole_line()
        };
        assert_eq!(
            sort_lines(text, &all(text), &SortKey::EntireLine, &options).text,
            "3\n1\n12\n"
        );
    }

    #[test]
    fn sort_carries_each_line_s_own_terminator() {
        // CotEditor's `sortMixedLineEndings` fixture. A file whose lines end
        // differently must not have them rewritten by a sort.
        let options = SortOptions::whole_line();
        let key = SortKey::EntireLine;

        assert_eq!(
            sort_lines("b\r\na\nc", &(0..6), &key, &options).text,
            "a\nb\r\nc"
        );
        assert_eq!(
            sort_lines("b\r\na\n", &(0..5), &key, &options).text,
            "a\nb\r\n"
        );
    }

    #[test]
    fn sort_needs_two_lines_and_a_terminator() {
        // A single line is already sorted; a block with no terminator at all
        // has nothing to re-attach.
        let options = SortOptions::whole_line();
        for text in ["abc", "abc\n", ""] {
            let edit = sort_lines(text, &all(text), &SortKey::EntireLine, &options);
            assert_eq!(edit.text, text);
            assert_eq!(edit.selection, all(text));
        }
    }

    #[test]
    fn sort_hands_back_the_first_line_as_the_selection() {
        let text = "banana\napple\n";
        let edit = sort_lines(
            text,
            &all(text),
            &SortKey::EntireLine,
            &SortOptions::whole_line(),
        );
        assert_eq!(edit.text, "apple\nbanana\n");
        // "apple" — the first line of the result, not the whole block.
        assert_eq!(edit.selection, 0..5);
    }

    #[test]
    fn logical_lines_keep_their_endings_apart() {
        let text = "a\r\nb\nc";
        let lines = logical_lines(text, &(0..text.len()));
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].contents, "a");
        assert_eq!(lines[0].line_ending.as_deref(), Some("\r\n"));
        assert_eq!(lines[1].line_ending.as_deref(), Some("\n"));
        assert_eq!(lines[2].line_ending, None);

        // A block that ends in a terminator produces no phantom last line.
        let text = "a\nb\n";
        assert_eq!(logical_lines(text, &(0..text.len())).len(), 2);
    }

    #[test]
    fn leading_numbers_follow_the_parser_coteditor_uses() {
        assert_eq!(leading_number("0"), Some(0.0));
        assert_eq!(leading_number("10 000"), Some(10_000.0));
        assert_eq!(leading_number("-1000.1 m/s"), Some(-1000.1));
        // A grouping separator needs exactly three digits behind it, so the
        // comma in `-1000,1` ends the number rather than joining it.
        assert_eq!(leading_number("-1000,1 m/s"), Some(-1000.0));
        assert_eq!(leading_number("+1,000"), Some(1000.0));
        assert_eq!(leading_number("dog 10"), None);
        assert_eq!(leading_number(""), None);
    }

    #[test]
    fn sort_keys_report_why_they_cannot_be_used() {
        assert_eq!(SortKey::EntireLine.validate(), None);
        assert_eq!(
            SortKey::RegularExpression {
                pattern: String::new(),
                ignore_case: true,
                group: None,
            }
            .validate(),
            Some(SortKeyError::EmptyPattern)
        );
        assert_eq!(
            SortKey::RegularExpression {
                pattern: "\\".to_string(),
                ignore_case: true,
                group: None,
            }
            .validate(),
            Some(SortKeyError::InvalidPattern)
        );
        // `(a)(b)c` has two groups, so 0, 1 and 2 are usable and 3 is not.
        let key = |group| SortKey::RegularExpression {
            pattern: "(a)(b)c".to_string(),
            ignore_case: true,
            group: Some(group),
        };
        assert_eq!(key(2).validate(), None);
        assert_eq!(key(3).validate(), Some(SortKeyError::InvalidPattern));
        assert_eq!(
            SortKey::Column {
                delimiter: String::new(),
                column: 0
            }
            .validate(),
            Some(SortKeyError::EmptyColumn)
        );
    }

    #[test]
    fn delete_duplicates_keeps_first() {
        let text = "a\nb\na\nB";
        assert_eq!(
            delete_duplicate_lines(text, &all(text), false).text,
            "a\nb\nB"
        );
        assert_eq!(delete_duplicate_lines(text, &all(text), true).text, "a\nb");
    }

    #[test]
    fn case_transforms() {
        let text = "hello WORLD";
        assert_eq!(
            transform_case(text, &(0..5), CaseTransform::Upper).text,
            "HELLO WORLD"
        );
        assert_eq!(
            transform_case(text, &(0..11), CaseTransform::Capitalize).text,
            "Hello WORLD"
        );
    }

    /// The eight code points upstream folds, and the two it folds them to. The
    /// mapping is written as upstream writes it — two character classes — so
    /// the guillemets, the primes and the fullwidth forms that a reader might
    /// expect to find here are the point of the test.
    #[test]
    fn straighten_quotes_folds_the_eight_curly_ones() {
        let text = "‘a’‚b‛ “c”„d‟";
        let edit = straighten_quotes(text, &all(text));
        assert_eq!(edit.text, "'a''b' \"c\"\"d\"");
        // Nothing else moved, and the selection covers what was replaced.
        assert_eq!(edit.selection, 0..edit.text.len());
    }

    /// The characters that look like quotes and are *not* in the class:
    /// guillemets, primes, the fullwidth forms, and the straight quotes the
    /// fold produces — which is what makes it one-way rather than a toggle.
    #[test]
    fn straighten_quotes_leaves_every_other_quote_alone() {
        let text = "«a» ‹b› ′c″ ＂d＂ 'e' \"f\"";
        assert_eq!(straighten_quotes(text, &all(text)).text, text);
    }

    /// Only the selection is touched, and the multi-byte characters on either
    /// side of it keep their offsets: 日 is 0..3, 本 3..6, ‘ 6..9, 語 9..12,
    /// ’ 12..15 — so `6..15` is the quoted word and `6..11` is what it becomes.
    #[test]
    fn straighten_quotes_edits_only_the_selection() {
        let text = "日本‘語’";
        let edit = straighten_quotes(text, &(6..15));
        assert_eq!(edit.text, "日本'語'");
        assert_eq!(edit.selection, 6..11);
    }

    /// Upstream greys the item out with nothing selected, so this is the state
    /// the command can never be reached in — but it is the same no-op every
    /// other transform in this module is, rather than a panic or a surprise.
    #[test]
    fn straighten_quotes_with_nothing_selected_changes_nothing() {
        let text = "‘a’";
        let edit = straighten_quotes(text, &(3..3));
        assert_eq!(edit.text, text);
        assert_eq!(edit.selection, 3..3);
    }

    #[test]
    fn width_transforms_round_trip_ascii() {
        let text = "ABC 123";
        let full = transform_width(text, &(0..text.len()), WidthTransform::Full);
        assert_eq!(full.text, "ＡＢＣ　１２３");
        let half = transform_width(&full.text, &(0..full.text.len()), WidthTransform::Half);
        assert_eq!(half.text, text);
    }

    #[test]
    fn half_width_katakana_becomes_full_width() {
        let text = "ｶﾀｶﾅ";
        let full = transform_width(text, &(0..text.len()), WidthTransform::Full);
        assert_eq!(full.text, "カタカナ");
    }

    #[test]
    fn url_encode_matches_coteditor() {
        // CotEditor 7.2's `StringURLEncodeTests.encode`, verbatim.
        let enc = |text: &str| url_encode(text, &(0..text.len())).text;
        assert_eq!(enc("a%20b%"), "a%20b%25");
        assert_eq!(enc("100%"), "100%25");
        assert_eq!(enc("a%20%2G"), "a%20%252G");
        assert_eq!(enc("%41"), "A");
        assert_eq!(enc("あ%20%"), "%E3%81%82%20%25");
        assert_eq!(enc("AZaz09-._~ /"), "AZaz09-._~%20%2F");
        assert!(enc("").is_empty());
        // A lone percent sign is encoded even beside a valid escape.
        assert_eq!(enc("%41 %"), "A%20%25");
        // A valid multibyte sequence is not double-encoded.
        assert_eq!(enc("%E3%81%82"), "%E3%81%82");
        // An undecodable but hex-formed run is kept while the rest is encoded.
        assert_eq!(enc("%FF test"), "%FF%20test");
        assert_eq!(enc("50% off %FF x"), "50%25%20off%20%FF%20x");
    }

    #[test]
    fn url_decode_leaves_undecodable_text_alone() {
        let dec = |text: &str| url_decode(text, &(0..text.len())).text;
        assert_eq!(dec("a%20b"), "a b");
        assert_eq!(dec("%E3%81%82"), "あ");
        // Invalid UTF-8 after decoding: the selection is returned unchanged,
        // as `removingPercentEncoding ?? substring` does.
        assert_eq!(dec("%FF"), "%FF");
        // A percent sign that does not start an escape makes the whole decode
        // impossible, so nothing is decoded — not even the valid part.
        assert_eq!(dec("100%"), "100%");
        assert_eq!(dec("a%20b 100%"), "a%20b 100%");
        assert_eq!(dec("a%2"), "a%2");
    }

    #[test]
    fn url_encode_decode_round_trip() {
        let text = "a b/c?d=あ";
        let encoded = url_encode(text, &(0..text.len()));
        assert_eq!(encoded.text, "a%20b%2Fc%3Fd%3D%E3%81%82");
        let decoded = url_decode(&encoded.text, &(0..encoded.text.len()));
        assert_eq!(decoded.text, text);
    }

    #[test]
    fn normalize_nfc_composes() {
        let text = "e\u{301}";
        let nfc = normalize(text, &(0..text.len()), Normalization::Nfc);
        assert_eq!(nfc.text, "é");
    }

    /// Upstream's `standardForms + [nil] + modifiedForms`: five labels, a
    /// separator, two more. The menu is built from these three constants, so
    /// their order is user-visible.
    #[test]
    fn the_forms_are_upstream_s_seven_in_upstream_s_order() {
        assert_eq!(
            Normalization::ALL.map(Normalization::name),
            [
                "NFD",
                "NFC",
                "NFKD",
                "NFKC",
                "NFKC Case-Fold",
                "Modified NFD",
                "Modified NFC",
            ]
        );
        assert_eq!(&Normalization::ALL[..5], Normalization::STANDARD);
        assert_eq!(&Normalization::ALL[5..], Normalization::MODIFIED);
    }

    /// The identifiers are what an action's payload carries, so every form has
    /// to have a distinct one and come back from it.
    #[test]
    fn every_form_round_trips_through_its_identifier() {
        for form in Normalization::ALL {
            assert_eq!(
                Normalization::from_identifier(form.identifier()),
                Some(form)
            );
        }
        assert_eq!(Normalization::from_identifier("nfkccf"), None);
    }

    /// NFKC Case-Fold, which is the one that needed a table: full case folding
    /// is `CaseFolding.txt`, and lower-casing is a different mapping — `ß`
    /// stays `ß` where folding makes it `ss`.
    #[test]
    fn the_case_fold_form_folds_instead_of_lowercasing() {
        let fold = |text: &str| normalize(text, &(0..text.len()), Normalization::NfkcCaseFold).text;

        // The three cases lower-casing gets wrong.
        assert_eq!(fold("ß"), "ss");
        assert_eq!(fold("ẞ"), "ss");
        assert_eq!(fold("ς"), "σ");
        // `İ` folds to `i` plus a combining dot, which is not `i`.
        assert_eq!(fold("İ"), "i\u{307}");

        // NFKC's half: compatibility characters become their composed forms.
        assert_eq!(fold("ﬁ"), "fi");
        assert_eq!(fold("①"), "1");
        assert_eq!(fold("ＡＢＣ"), "abc");

        // Default-ignorables go, before and after — a soft hyphen, a zero-width
        // joiner and a byte-order mark leave nothing behind.
        assert_eq!(fold("a\u{AD}b\u{200D}c\u{FEFF}d"), "abcd");
        // …and one that is hiding inside a compatibility composition still goes.
        assert_eq!(fold("\u{212B}\u{FEFF}"), "å");

        // Ordinary text is only folded, not otherwise touched.
        assert_eq!(fold("Hello, World!"), "hello, world!");
        assert_eq!(fold(""), "");
    }

    /// The whole form against the implementation it is measured from:
    /// Foundation's `precomposedStringWithCompatibilityMappingWithCaseFold`,
    /// which is what CotEditor calls. Each expected value was produced by
    /// running that method — not by reading a table.
    #[test]
    fn the_case_fold_form_matches_foundation() {
        let fold = |text: &str| normalize(text, &(0..text.len()), Normalization::NfkcCaseFold).text;
        assert_eq!(fold("Ｈｅｌｌｏ　Ｗｏｒｌｄ"), "hello world");
        assert_eq!(fold("Straße"), "strasse");
        assert_eq!(fold("ΣΊΣΥΦΟΣ"), "σίσυφοσ");
        assert_eq!(fold("İstanbul"), "i\u{307}stanbul");
        assert_eq!(fold("ℌ𝔢𝔩𝔩𝔬"), "hello");
        assert_eq!(fold("㍿"), "株式会社");
        assert_eq!(fold("ǅ"), "dž");
        assert_eq!(fold("ẛ"), "ṡ");
    }

    /// The same form against Foundation, row by row.
    ///
    /// The fixture's second column was produced by running
    /// `precomposedStringWithCompatibilityMappingWithCaseFold` — the method
    /// upstream calls — over the first column;
    /// `tools/generate_nfkc_fixture.swift` re-measures it. This test is what
    /// keeps the two implementations honest between those runs, and it is the
    /// reason the hand-written cases above can be short.
    #[test]
    fn the_case_fold_form_matches_the_measured_fixture() {
        let fixture = include_str!("../tests/fixtures/nfkc-case-fold.tsv");
        let mut checked = 0;
        let mut failures = Vec::new();
        for line in fixture.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (input, want) = line.split_once('\t').expect("two columns");
            let got = points_of(&nfkc_case_fold(&text_of(input)));
            if got != want {
                failures.push(format!("in={input:?}\n  want={want:?}\n  got ={got:?}"));
            }
            checked += 1;
        }
        assert!(checked > 300, "the fixture looks truncated: {checked} rows");
        assert!(
            failures.is_empty(),
            "{} of {checked} rows differ from Foundation:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// The corpus's two encodings: space-separated hex code points, and back.
    fn text_of(points: &str) -> String {
        points
            .split(' ')
            .filter(|part| !part.is_empty())
            .filter_map(|part| u32::from_str_radix(part, 16).ok())
            .filter_map(char::from_u32)
            .collect()
    }

    fn points_of(text: &str) -> String {
        text.chars()
            .map(|character| format!("{:X}", character as u32))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The HFS+ decomposition, measured against
    /// `CFStringGetFileSystemRepresentation` — the call upstream makes.
    #[test]
    fn the_hfs_decomposition_keeps_the_ranges_apple_keeps() {
        let decompose =
            |text: &str| normalize(text, &(0..text.len()), Normalization::ModifiedNfd).text;

        // Outside the excluded ranges, the canonical decomposition happens.
        assert_eq!(decompose("é"), "e\u{301}");
        assert_eq!(decompose("가"), "\u{1100}\u{1161}");
        assert_eq!(decompose("\u{1D15E}"), "\u{1D157}\u{1D165}");
        // Inside them, macOS keeps the character as it is. These four are the
        // ones that separate this form from NFD: each has a canonical
        // decomposition Unicode would apply.
        for kept in ['\u{2126}', '\u{212A}', '\u{212B}', '\u{FA10}', '\u{2F800}'] {
            let text = kept.to_string();
            assert_eq!(
                normalize(&text, &(0..text.len()), Normalization::ModifiedNfd).text,
                text,
                "{kept:?} should survive the HFS+ form"
            );
            // …and NFD is what would have decomposed it.
            assert_ne!(
                normalize(&text, &(0..text.len()), Normalization::Nfd).text,
                text,
                "{kept:?} was meant to be a character NFD changes"
            );
        }
    }

    /// Canonical ordering is part of the decomposition, and it has to run
    /// across the assembled output rather than inside each character.
    #[test]
    fn the_hfs_decomposition_orders_its_combining_marks() {
        let decompose =
            |text: &str| normalize(text, &(0..text.len()), Normalization::ModifiedNfd).text;
        // The mark below (ccc 220) sorts before the acute (ccc 230).
        assert_eq!(decompose("a\u{301}\u{316}"), "a\u{316}\u{301}");
        // An excluded character is a barrier, so the acute stays after it.
        assert_eq!(decompose("\u{2126}\u{301}"), "\u{2126}\u{301}");
    }

    /// The HFS+ composition, measured against upstream's own
    /// `precomposedStringWithHFSPlusMapping` run on this machine.
    #[test]
    fn the_hfs_composition_composes_around_the_excluded_characters() {
        let compose =
            |text: &str| normalize(text, &(0..text.len()), Normalization::ModifiedNfc).text;
        assert_eq!(compose("e\u{301}"), "é");
        assert_eq!(compose("\u{1100}\u{1161}"), "가");
        // U+2126 is a composition exclusion, so the run on either side of it
        // composes without it and it passes through untouched.
        assert_eq!(compose("e\u{301}\u{2126}"), "é\u{2126}");
        assert_eq!(compose("\u{2126}e\u{301}"), "\u{2126}é");
        // Devanagari ka + nukta decomposes but does not recompose: the pair is
        // left as it was.
        assert_eq!(compose("\u{0915}\u{093C}"), "\u{0915}\u{093C}");
        // Composition reorders first, then composes.
        assert_eq!(compose("a\u{316}\u{301}"), "á\u{316}");
    }

    #[test]
    fn delete_takes_the_selection_or_the_character_before_the_caret() {
        // A selection goes, and the caret lands where it began.
        let edit = delete_backward("hello world", &(5..11));
        assert_eq!(edit.text, "hello");
        assert_eq!(edit.selection, 5..5);

        // A bare caret takes the character before it.
        let edit = delete_backward("hello", &(5..5));
        assert_eq!(edit.text, "hell");
        assert_eq!(edit.selection, 4..4);

        // At the start of the document there is nothing to take.
        let edit = delete_backward("hello", &(0..0));
        assert_eq!(edit.text, "hello");
        assert_eq!(edit.selection, 0..0);
    }

    #[test]
    fn delete_takes_a_whole_character_not_a_code_point() {
        // `👍🏻` is one character of two scalars, so ⌘⌫ takes both of them.
        let text = "x👍🏻";
        let edit = delete_backward(text, &(text.len()..text.len()));
        assert_eq!(edit.text, "x");
        // A CRLF is one character of two scalars too.
        let text = "a\r\nb";
        let edit = delete_backward(text, &(3..3));
        assert_eq!(edit.text, "ab");
    }

    #[test]
    fn surround_and_trim() {
        let text = "a  \nb  ";
        assert_eq!(trim_trailing_whitespace(text, &all(text)).text, "a\nb");
        // A whitespace-only line keeps its indentation unless the option asks.
        let dotted = "a  \n   \nb\t\n";
        assert_eq!(
            trim_trailing_whitespace_lines(dotted, &all(dotted), false).text,
            "a\n   \nb\n"
        );
        assert_eq!(
            trim_trailing_whitespace_lines(dotted, &all(dotted), true).text,
            "a\n\nb\n"
        );
    }

    /// Upstream's own fixture for `String.surround(in:begin:end:)`.
    ///
    /// `StringEditingTests.surround` runs it over three ranges of
    /// `"foo\nbar\nbaz"` — one full line, one *empty* range just after a
    /// newline, and one at the end — and expects `"<foo>\n<>bar\n<baz>"`.
    /// SubText has a single selection, so the three are three separate calls
    /// whose results are stitched the way upstream's `applying(_:)` stitches
    /// them.
    #[test]
    fn surround_wraps_the_selection_not_the_line() {
        let text = "foo\nbar\nbaz";

        // The middle range is empty and sits at offset 4, immediately after
        // the first newline: the pair is inserted there and the caret lands
        // between its halves.
        let middle = surround(text, &(4..4), "<", ">");
        assert_eq!(middle.text, "foo\n<>bar\nbaz");
        assert_eq!(middle.selection, 5..5);

        // A range that starts and ends inside one line wraps only what it
        // covers — the whole-line reading would have produced `(hello world)`.
        let partial = surround("hello world", &(6..11), "(", ")");
        assert_eq!(partial.text, "hello (world)");
        assert_eq!(partial.selection, 7..12);

        // The selection does not grow to cover the delimiters, so a second
        // surround nests rather than replacing.
        let once = surround("abc", &all("abc"), "'", "'");
        assert_eq!(once.text, "'abc'");
        assert_eq!(once.selection, 1..4);
        let twice = surround(&once.text, &once.selection, "\"", "\"");
        assert_eq!(twice.text, "'\"abc\"'");
    }

    #[test]
    fn surround_keeps_the_delimiters_off_a_multibyte_boundary() {
        // An offset in the middle of a character is rounded outwards rather
        // than panicking on a slice.
        let text = "aé b";
        let edit = surround(text, &(2..2), "[", "]");
        assert_eq!(edit.text, "a[é] b");
    }

    #[test]
    fn a_custom_surround_pair_can_be_anything() {
        // The sheet lets the user type both halves, and an empty end half
        // means "the same as the beginning" — upstream's `submit`.
        let text = "let x";
        assert_eq!(surround(text, &(4..5), "**", "**").text, "let **x**");
        assert_eq!(
            surround(text, &all(text), "```\n", "\n```").text,
            "```\nlet x\n```"
        );
    }

    /// The three status-bar counts, against CotEditor's own test vectors.
    ///
    /// Every expectation below is copied from `StringCountingTests.swift`
    /// (`lineNumberAtLocation`, `lineNumberAtIndex`, `columnNumberAtIndex`) or
    /// from `String+Counting.swift`'s definitions. They are worth pinning
    /// because the three numbers have three different bases and a reader will
    /// assume they agree unless told otherwise.
    #[test]
    fn the_status_position_has_three_different_bases() {
        // `lineNumberAtLocation`: `"a\nb c\n\n"`, one-based, LF endings.
        let lf = "a\nb c\n\n";
        for (offset, line) in [(0, 1), (1, 1), (2, 2), (5, 2), (6, 3), (7, 4)] {
            assert_eq!(status_position(lf, offset).0, line, "line at {offset}");
        }

        // The same, with a CRLF: the LF of the pair is still on the line the
        // pair terminates, and only the position after it moves on.
        let crlf = "a\r\nb";
        for (offset, line) in [(0, 1), (1, 1), (2, 1), (3, 2), (4, 2)] {
            assert_eq!(status_position(crlf, offset).0, line, "line at {offset}");
        }

        // `lineNumberAtIndex`: `"a\n\n b"`.
        let blank = "a\n\n b";
        for (offset, line) in [(0, 1), (1, 1), (2, 2), (3, 3)] {
            assert_eq!(status_position(blank, offset).0, line, "line at {offset}");
        }
    }

    /// `columnNumberAtIndex`: `"aaa \r\n🐱 "`.
    ///
    /// The offsets in upstream's test are Swift `Character` offsets, so they are
    /// translated to byte offsets here — `\r\n` is one Character spanning two
    /// bytes, and `🐱` is one spanning four. That translation *is* the point:
    /// the unit is the grapheme cluster.
    #[test]
    fn the_status_column_counts_graphemes() {
        let text = "aaa \r\n🐱 ";
        // Character 3 is the space, 4 the CRLF, 5 the cat, 6 the last space.
        for (offset, column) in [(3, 3), (4, 4), (6, 0), (10, 1), (11, 2)] {
            assert_eq!(
                status_position(text, offset).1,
                column,
                "column at {offset}"
            );
        }

        // …and `Location` is the same unit, from the start of the text.
        assert_eq!(status_position(text, 0).2, 0);
        assert_eq!(status_position(text, 3).2, 3, "three letters and a space");
        assert_eq!(status_position(text, 6).2, 5, "the CRLF is one cluster");
        assert_eq!(status_position(text, 11).2, 7, "…and the cat is another");
    }

    /// All six line endings, not just the two the status bar used to know.
    ///
    /// `line_and_column` counts `\n` bytes, so a document written with CR, NEL,
    /// LS or PS reported line 1 for every position. This is the count the status
    /// bar shows, so it has to know what the editor can write.
    #[test]
    fn every_line_ending_moves_the_line_number() {
        for ending in ["\n", "\r", "\r\n", "\u{85}", "\u{2028}", "\u{2029}"] {
            let text = format!("a{ending}b");
            let after = 1 + ending.len();
            assert_eq!(status_position(&text, 0).0, 1, "{ending:?} at the start");
            assert_eq!(
                status_position(&text, 1).0,
                1,
                "{ending:?} inside the ending"
            );
            assert_eq!(status_position(&text, after).0, 2, "{ending:?} behind us");
            assert_eq!(
                status_position(&text, after + 1).0,
                2,
                "{ending:?} at the end"
            );
        }
    }

    #[test]
    fn line_and_column_round_trip() {
        let text = "ab\ncde\nf";
        assert_eq!(line_and_column(text, 0), (1, 1));
        assert_eq!(line_and_column(text, 3), (2, 1));
        assert_eq!(line_and_column(text, 5), (2, 3));
        assert_eq!(offset_of_line(text, 2), 3);
        assert_eq!(offset_of_line(text, 3), 7);
    }

    #[test]
    fn display_columns_count_tabs_and_wide_characters() {
        // Tabs land on the next stop, not one column further.
        assert_eq!(display_column("\tab", 0, 4), 0);
        assert_eq!(display_column("\tab", 1, 4), 4);
        assert_eq!(display_column("\tab", 3, 4), 6);
        assert_eq!(display_column("a\tb", 3, 8), 9);
        assert_eq!(display_column("\t", 1, 1), 1, "a one-column tab is a space");
        // East Asian characters take two columns each.
        assert_eq!(display_column("名称", "名".len(), 4), 2);
        assert_eq!(display_column("名称状态", "名称".len(), 4), 4);
        // Combining marks take none.
        assert_eq!(display_column("e\u{301}x", "e\u{301}".len(), 4), 1);
        // An offset past the end is a caret at the line's end.
        assert_eq!(display_column("abc", 99, 4), 3);
    }

    #[test]
    fn display_column_offsets_round_trip_and_clamp() {
        assert_eq!(offset_for_display_column("abcdef", 2, 4), 2);
        assert_eq!(offset_for_display_column("\tab", 4, 4), 1);
        assert_eq!(offset_for_display_column("\tab", 3, 4), 0, "inside a tab");
        assert_eq!(offset_for_display_column("名称状态", 4, 4), "名称".len());
        assert_eq!(offset_for_display_column("名称状态", 3, 4), "名".len());
        assert_eq!(offset_for_display_column("abc", 99, 4), 3, "clamped to end");

        let line = "a\tb名称\n";
        for offset in [0, 1, 2, 3, 4, 7, 10, 11] {
            let column = display_column(line, offset, 4);
            let back = offset_for_display_column(line, column, 4);
            assert_eq!(
                display_column(line, back, 4),
                column,
                "offset {offset} should keep its column"
            );
        }
    }

    #[test]
    fn a_column_insert_lines_up_on_every_selected_line() {
        let text = "alpha\nb\ncharlie";
        let request = ColumnInsert {
            column: 4,
            tab_width: 4,
            content: ColumnContent::Text("|".into()),
        };
        let edit = insert_at_column(text, &all(text), &request);
        assert_eq!(edit.text, "alph|a\nb   |\nchar|lie");
        // The caret is after the last insertion.
        assert_eq!(edit.selection, 18..18);
    }

    #[test]
    fn a_short_line_is_padded_to_the_column() {
        let text = "a\n\nbc";
        let request = ColumnInsert {
            column: 3,
            tab_width: 4,
            content: ColumnContent::Text("x".into()),
        };
        assert_eq!(
            insert_at_column(text, &all(text), &request).text,
            "a  x\n   x\nbc x"
        );
    }

    /// A column that falls inside a tab or a wide character cannot be written
    /// through the middle of it, so spaces push the insertion to the requested
    /// column and the character moves right.
    #[test]
    fn a_column_inside_a_tab_or_a_wide_character_is_padded_to_reach_it() {
        let request = ColumnInsert {
            column: 2,
            tab_width: 4,
            content: ColumnContent::Text("|".into()),
        };
        assert_eq!(insert_at_column("\tab", &(0..0), &request).text, "  |\tab");

        let request = ColumnInsert {
            column: 3,
            tab_width: 4,
            content: ColumnContent::Text("|".into()),
        };
        assert_eq!(insert_at_column("名称", &(0..0), &request).text, "名 |称");
    }

    #[test]
    fn a_column_counts_tabs_and_wide_characters_the_way_they_are_drawn() {
        let text = "\tab\n名称\nx";
        let request = ColumnInsert {
            column: 4,
            tab_width: 4,
            content: ColumnContent::Text("|".into()),
        };
        assert_eq!(
            insert_at_column(text, &all(text), &request).text,
            "\t|ab\n名称|\nx   |"
        );
    }

    #[test]
    fn a_column_insert_leaves_a_selection_ending_at_a_line_start_alone() {
        // Select all of "a\n" but not the line "b": the caret's line is the
        // only one the empty line below is not.
        let text = "a\nb";
        let request = ColumnInsert {
            column: 0,
            tab_width: 4,
            content: ColumnContent::Text("X".into()),
        };
        assert_eq!(insert_at_column(text, &(0..2), &request).text, "Xa\nb");
        // With no selection the caret's own line is the target.
        assert_eq!(insert_at_column(text, &(2..2), &request).text, "a\nXb");
    }

    #[test]
    fn a_column_insert_keeps_crlf_and_cr_line_endings() {
        let request = ColumnInsert {
            column: 2,
            tab_width: 4,
            content: ColumnContent::Text("+".into()),
        };
        let crlf = "ab\r\ncd\r\n";
        assert_eq!(
            insert_at_column(crlf, &all(crlf), &request).text,
            "ab+\r\ncd+\r\n"
        );
        let cr = "ab\rcd\ref";
        assert_eq!(
            insert_at_column(cr, &all(cr), &request).text,
            "ab+\rcd+\ref+"
        );
    }

    #[test]
    fn a_numbered_column_counts_from_the_start_and_steps_by_the_increase() {
        let text = "a\nb\nc\nd";
        let request = ColumnInsert {
            column: 0,
            tab_width: 4,
            content: ColumnContent::Number(ColumnNumbering {
                start: 3,
                step: -2,
                leading_zeros: false,
                format: ColumnNumberFormat::Decimal,
            }),
        };
        assert_eq!(
            insert_at_column(text, &all(text), &request).text,
            "3a\n1b\n-1c\n-3d"
        );
    }

    #[test]
    fn leading_zeros_pad_to_the_widest_value_in_the_run() {
        let text = "a\nb\nc";
        let decimal = ColumnInsert {
            column: 0,
            tab_width: 4,
            content: ColumnContent::Number(ColumnNumbering {
                start: 9,
                step: 1,
                leading_zeros: true,
                format: ColumnNumberFormat::Decimal,
            }),
        };
        assert_eq!(
            insert_at_column(text, &all(text), &decimal).text,
            "09a\n10b\n11c"
        );

        let hexadecimal = ColumnInsert {
            column: 0,
            tab_width: 4,
            content: ColumnContent::Number(ColumnNumbering {
                start: 15,
                step: 1,
                leading_zeros: true,
                format: ColumnNumberFormat::Hexadecimal,
            }),
        };
        assert_eq!(
            insert_at_column(text, &all(text), &hexadecimal).text,
            "0Fa\n10b\n11c"
        );
    }

    #[test]
    fn every_base_writes_its_own_digits() {
        let text = "x";
        let number = |format| ColumnInsert {
            column: 0,
            tab_width: 4,
            content: ColumnContent::Number(ColumnNumbering {
                start: 30,
                step: 0,
                leading_zeros: false,
                format,
            }),
        };
        assert_eq!(
            insert_at_column(text, &all(text), &number(ColumnNumberFormat::Decimal)).text,
            "30x"
        );
        assert_eq!(
            insert_at_column(text, &all(text), &number(ColumnNumberFormat::Hexadecimal)).text,
            "1Ex"
        );
        assert_eq!(
            insert_at_column(text, &all(text), &number(ColumnNumberFormat::Octal)).text,
            "36x"
        );
        assert_eq!(
            insert_at_column(text, &all(text), &number(ColumnNumberFormat::Binary)).text,
            "11110x"
        );
    }

    #[test]
    fn an_empty_column_insert_only_pads() {
        let text = "ab\nc";
        let request = ColumnInsert {
            column: 2,
            tab_width: 4,
            content: ColumnContent::Text(String::new()),
        };
        assert_eq!(insert_at_column(text, &all(text), &request).text, "ab\nc ");
    }

    #[test]
    fn the_line_count_the_sheet_shows_is_the_span_the_insert_touches() {
        let text = "a\nb\nc";
        assert_eq!(column_target_line_count(text, &all(text)), 3);
        // A selection ending at a line start has not reached that line.
        assert_eq!(column_target_line_count(text, &(0..2)), 1);
        // A bare caret targets its own line.
        assert_eq!(column_target_line_count(text, &(2..2)), 1);
        assert_eq!(column_target_line_count("", &(0..0)), 1);
    }

    #[test]
    fn indentation_conversion_respects_tab_width() {
        let text = "\tx\n  y";
        assert_eq!(
            convert_indentation_to_spaces(text, &all(text), 4).text,
            "    x\n  y"
        );
        assert_eq!(
            convert_indentation_to_tabs("        x", &all("        x"), 4).text,
            "\t\tx"
        );
    }

    #[test]
    fn enclosing_symbols_find_the_nearest_pair() {
        // CotEditor's own fixture for `rangeOfEnclosingSymbolPair`.
        let text = "def { foo {} | { bar } } ";
        let pairs = SymbolPair::BRACES;

        // Outside every pair, and past the end of the text.
        assert_eq!(range_of_enclosing_symbol_pair(text, &(1..2), &pairs), None);
        assert_eq!(
            range_of_enclosing_symbol_pair(text, &(24..24), &pairs),
            None
        );
        // The outer braces, not the inner ones the caret sits between.
        assert_eq!(
            range_of_enclosing_symbol_pair(text, &(13..14), &pairs),
            Some(4..24)
        );
        // Standing inside the empty pair, the nearest thing is that pair.
        assert_eq!(
            range_of_enclosing_symbol_pair(text, &(11..11), &pairs),
            Some(10..12)
        );
    }

    #[test]
    fn enclosing_symbols_will_not_pair_mismatched_delimiters() {
        // The `[` never gets to claim the `}`: the forward pass settles on the
        // brace, and the backward pass then finds no `{` before it.
        assert_eq!(
            range_of_enclosing_symbol_pair("def [ foo }", &(7..7), &SymbolPair::BRACES),
            None
        );
    }

    #[test]
    fn enclosing_symbols_nest_the_angle_pair() {
        let text = "if < foo < bar > > else";
        assert_eq!(
            range_of_enclosing_symbol_pair(text, &(8..8), &SymbolPair::ENCLOSING),
            Some(3..18)
        );
    }

    #[test]
    fn enclosing_symbols_measure_in_characters_not_bytes() {
        // A multi-byte character before the pair must not shift the answer:
        // the scan counts characters, the caller counts bytes.
        let text = "🐕 (woof)";
        let inside = text.find('(').expect("the fixture has an opener") + 1;
        assert_eq!(
            range_of_enclosing_symbol_pair(text, &(inside..inside), &SymbolPair::BRACES),
            Some(inside - 1..text.len())
        );
    }

    #[test]
    fn line_content_ranges_clip_to_the_selection() {
        // A caret mid-line comes back as that caret, not as the whole line.
        assert_eq!(line_content_ranges("foo\nbar", &(1..1)), vec![1..1]);
        // A selection reaching into two lines is cut at the line start, and
        // stops before the line whose start is its own end.
        assert_eq!(
            line_content_ranges("foo\nbar\nbaz", &(1..8)),
            vec![1..3, 4..7]
        );
    }

    #[test]
    fn line_content_ranges_cover_every_line_terminator() {
        assert_eq!(line_content_ranges("foo\nbar", &(0..7)), vec![0..3, 4..7]);
        assert_eq!(line_content_ranges("foo\r\nbar", &(0..8)), vec![0..3, 5..8]);
        assert_eq!(
            line_content_ranges("foo\r\r\rbar", &(0..9)),
            vec![0..3, 4..4, 5..5, 6..9]
        );
        // The line after a trailing terminator is empty, and an empty range at
        // the end of the selection is not a selection.
        assert_eq!(line_content_ranges("foo\nbar\n", &(0..8)), vec![0..3, 4..7]);
    }
    #[test]
    fn a_short_text_is_left_alone() {
        assert_eq!(middle_elided("~/a.rs", 44), "~/a.rs");
        assert_eq!(middle_elided("", 44), "");
    }

    #[test]
    fn a_long_path_keeps_both_ends_and_exactly_the_limit() {
        let path = "/Users/someone/Documents/projects/subtext/crates/subtext-app/src/workspace.rs";
        let elided = middle_elided(path, 24);
        assert_eq!(elided.chars().count(), 24, "{elided}");
        assert!(elided.starts_with("/Users/"), "{elided}");
        assert!(elided.ends_with("workspace.rs"), "{elided}");
        assert!(elided.contains('…'), "{elided}");
    }

    #[test]
    fn the_tail_gets_the_larger_share_because_it_names_the_file() {
        let path = "/a/b/c/d/e/f/g/h/i/j/file.rs";
        let elided = middle_elided(path, 12);
        // 11 kept: 4 head, 7 tail — and the tail is the whole file name.
        assert_eq!(elided, "/a/b…file.rs", "{elided}");
    }

    #[test]
    fn characters_are_counted_the_way_they_are_drawn() {
        // Twelve characters, thirty bytes: the limit is about what is drawn.
        let path = "/文档/项目/说明.md";
        assert_eq!(middle_elided(path, 12), path);
        let elided = middle_elided(path, 6);
        // 5 kept: 2 head, 3 tail — and at this width the tail is only the
        // extension, which is why the rows in the inspector use a much larger
        // limit than this test does.
        assert_eq!(elided, "/文….md", "{elided}");
    }

    /// CotEditor's `fuzzyLocation`, against the vectors its own test file pins
    /// down: mixed line endings, and every position in the fixture.
    #[test]
    fn a_fuzzy_location_resolves_the_way_upstream_resolves_it() {
        let text = "1\r\n2\r\n3\r\n456\n567";
        // Lines only.
        assert_eq!(fuzzy_location(text, 0, 0), Ok(0));
        assert_eq!(fuzzy_location(text, 1, 0), Ok(0));
        assert_eq!(fuzzy_location(text, 2, 0), Ok(3));
        assert_eq!(fuzzy_location(text, 4, 0), Ok(9));
        assert_eq!(fuzzy_location(text, 5, 0), Ok(13));
        // Negative lines count back from the last one.
        assert_eq!(fuzzy_location(text, -1, 0), Ok(13));
        assert_eq!(fuzzy_location(text, -2, 0), Ok(9));
        assert_eq!(fuzzy_location(text, -5, 0), Ok(0));
        assert_eq!(fuzzy_location(text, -6, 0), Err(LocationError::Line(-6)));
        // A line with an ending behind it.
        assert_eq!(fuzzy_location(text, 4, 1), Ok(10));
        assert_eq!(fuzzy_location(text, 4, 3), Ok(12));
        assert_eq!(fuzzy_location(text, 4, 4), Err(LocationError::Column(4)));
        assert_eq!(fuzzy_location(text, 4, -1), Ok(12));
        assert_eq!(fuzzy_location(text, 4, -2), Ok(11));
        // The last line has no ending after it.
        assert_eq!(fuzzy_location(text, 5, 1), Ok(14));
        assert_eq!(fuzzy_location(text, 5, 3), Ok(16));
        assert_eq!(fuzzy_location(text, 5, 4), Err(LocationError::Column(4)));
        assert_eq!(fuzzy_location(text, 5, -1), Ok(16));
        assert_eq!(fuzzy_location(text, 5, -2), Ok(15));
    }

    /// A line past the end is the end of the document, not an error: upstream's
    /// `rangeForLine` answers with an empty range there.
    #[test]
    fn a_line_past_the_end_is_the_end_of_the_document() {
        assert_eq!(fuzzy_location("abc\ndef", 99, 0), Ok(7));
    }

    /// A column counts extended grapheme clusters, which is what Swift's
    /// `String.count` counts — so an accent or an emoji is one column.
    #[test]
    fn a_column_counts_grapheme_clusters() {
        // "e" + combining acute is one character to a reader, three bytes to
        // the buffer.
        let text = "e\u{301}xy";
        assert_eq!(fuzzy_location(text, 1, 1), Ok(3));
        assert_eq!(fuzzy_location(text, 1, 3), Ok(5));
        // A family emoji is one cluster however many scalars it takes.
        let family = "👨‍👩‍👧‍👦";
        let text = format!("{family}ab");
        assert_eq!(fuzzy_location(&text, 1, 1), Ok(family.len()));
    }

    /// The two errors say what upstream's say, because the `cot` script puts
    /// them in front of the user verbatim.
    #[test]
    fn a_location_error_names_the_number_that_failed() {
        assert_eq!(
            LocationError::Line(-6).to_string(),
            "The line number -6 is out of the range."
        );
        assert_eq!(
            LocationError::Column(4).to_string(),
            "The column number 4 is out of the range."
        );
    }
}
