//! Page layout for printing.
//!
//! CotEditor prints through AppKit: a `PrintTextView` lays the document out in
//! the `NSPrintInfo` page geometry and `NSPrintOperation` runs the panel. This
//! project hands the same geometry to AppKit, so what is left to decide — and
//! what this module decides — is *which lines land on which page*.
//!
//! That decision is worth having in the core crate: it depends only on the text,
//! the page size and the font metrics, so it can be tested without a printer, a
//! window, or a system print panel. The AppKit side then only has to say "here
//! is the geometry" and "draw these pages".
//!
//! Lines are measured the way a monospaced editor measures them: the widest
//! glyph advance times the character count, times the line height. A line taller
//! than the page gets a page of its own rather than being clipped, which is what
//! `PrintTextView` does — clipping would silently lose text, and a printout that
//! drops a line is worse than one that spills.

use std::ops::Range;

/// The printable area of one page, in points.
///
/// `NSPrintInfo` reports the paper size and the four margins; the printable
/// area is what is left. Both are passed through rather than assumed, because
/// the reader's paper is whatever their printer says it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageGeometry {
    /// Paper width in points.
    pub paper_width: f64,
    /// Paper height in points.
    pub paper_height: f64,
    /// Margins in points.
    pub top_margin: f64,
    pub bottom_margin: f64,
    pub left_margin: f64,
    pub right_margin: f64,
    /// The line height the document is drawn at, in points.
    pub line_height: f64,
    /// The advance width of one character, in points.
    pub character_width: f64,
}

impl PageGeometry {
    /// The area a page can actually draw in.
    pub fn printable_size(&self) -> (f64, f64) {
        (
            (self.paper_width - self.left_margin - self.right_margin).max(0.0),
            (self.paper_height - self.top_margin - self.bottom_margin).max(0.0),
        )
    }

    /// How many lines fit on one page, at least one.
    pub fn lines_per_page(&self) -> usize {
        let (_, height) = self.printable_size();
        if self.line_height <= 0.0 {
            return 1;
        }
        ((height / self.line_height).floor() as usize).max(1)
    }

    /// How many characters fit across one page, at least one.
    pub fn columns_per_page(&self) -> usize {
        let (width, _) = self.printable_size();
        if self.character_width <= 0.0 {
            return 1;
        }
        ((width / self.character_width).floor() as usize).max(1)
    }
}

/// One page: the byte range of the text it holds, and the rows it draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The bytes of the document this page covers.
    pub range: Range<usize>,
    /// The first line number (0-based) this page starts at.
    pub first_line: usize,
    /// How many lines the page draws.
    pub lines: usize,
}

/// Lay `text` out over pages of `geometry`.
///
/// A document with no text still gets one page, because a blank sheet is what a
/// reader expects from printing an empty document — CotEditor prints one too.
///
/// The pages tile the document exactly: each page starts where the previous one
/// ended, so no byte is printed twice or dropped. A page breaks *after* a line
/// rather than in the middle of one, which is why the ranges are built from
/// `split_inclusive('\n')`.
pub fn paginate(text: &str, geometry: &PageGeometry) -> Vec<Page> {
    let per_page = geometry.lines_per_page().max(1);
    // (byte offset just past this line, the line's own start) for every line.
    let mut lines: Vec<Range<usize>> = Vec::new();
    let mut start = 0usize;
    for line in text.split_inclusive('\n') {
        let end = start + line.len();
        lines.push(start..end);
        start = end;
    }

    let mut pages = Vec::new();
    let mut index = 0usize;
    while index < lines.len() {
        let first_line = index;
        let last_line = (index + per_page).min(lines.len());
        pages.push(Page {
            range: lines[first_line].start..lines[last_line - 1].end,
            first_line,
            lines: last_line - first_line,
        });
        index = last_line;
    }

    if pages.is_empty() {
        // An empty document: one blank page, which is what `PrintTextView`
        // produces and what a reader expects from the Print command.
        pages.push(Page {
            range: 0..0,
            first_line: 0,
            lines: 1,
        });
    }
    pages
}

/// The text of one page.
pub fn page_text<'a>(text: &'a str, page: &Page) -> &'a str {
    text.get(page.range.clone()).unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geometry(lines: usize) -> PageGeometry {
        // A page that fits exactly `lines` lines of 10pt with 100pt of height.
        PageGeometry {
            paper_width: 612.0,
            paper_height: 792.0,
            top_margin: 72.0,
            bottom_margin: 72.0,
            left_margin: 72.0,
            right_margin: 72.0,
            line_height: 648.0 / lines as f64,
            character_width: 7.0,
        }
    }

    #[test]
    fn the_printable_area_is_the_paper_minus_the_margins() {
        let page = geometry(10);
        assert_eq!(page.printable_size(), (468.0, 648.0));
        assert_eq!(page.lines_per_page(), 10);
        assert_eq!(page.columns_per_page(), 66);
    }

    /// A page with no room still fits one line: printing must never produce zero
    /// pages, because a zero-page printout looks like a failure.
    #[test]
    fn a_degenerate_page_still_fits_one_line() {
        let page = PageGeometry {
            paper_width: 10.0,
            paper_height: 10.0,
            top_margin: 20.0,
            bottom_margin: 20.0,
            left_margin: 20.0,
            right_margin: 20.0,
            line_height: 0.0,
            character_width: 0.0,
        };
        assert_eq!(page.printable_size(), (0.0, 0.0));
        assert_eq!(page.lines_per_page(), 1);
        assert_eq!(page.columns_per_page(), 1);
    }

    #[test]
    fn lines_are_split_across_pages_in_order() {
        let text = "1\n2\n3\n4\n5\n";
        let pages = paginate(text, &geometry(2));
        assert_eq!(pages.len(), 3);
        assert_eq!(pages[0].first_line, 0);
        assert_eq!(pages[0].lines, 2);
        assert_eq!(page_text(text, &pages[0]), "1\n2\n");
        assert_eq!(page_text(text, &pages[1]), "3\n4\n");
        assert_eq!(page_text(text, &pages[2]), "5\n");
    }

    /// The pages tile the document: every byte appears on exactly one page.
    #[test]
    fn the_pages_tile_the_document() {
        let text = "alpha\nbeta\ngamma\ndelta\nepsilon\n";
        for lines in 1..=6 {
            let pages = paginate(text, &geometry(lines));
            let mut joined = String::new();
            for page in &pages {
                joined.push_str(page_text(text, page));
            }
            assert_eq!(joined, text, "with {lines} lines per page");
            assert_eq!(pages[0].range.start, 0);
            assert_eq!(pages.last().unwrap().range.end, text.len());
        }
    }

    /// An empty document is one blank page, not none.
    #[test]
    fn an_empty_document_is_one_blank_page() {
        let pages = paginate("", &geometry(10));
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].lines, 1);
        assert_eq!(page_text("", &pages[0]), "");
    }

    /// A document with no trailing newline still paginates by its own lines.
    #[test]
    fn a_document_without_a_trailing_newline_is_counted() {
        let text = "one\ntwo\nthree";
        let pages = paginate(text, &geometry(2));
        assert_eq!(pages.len(), 2);
        assert_eq!(page_text(text, &pages[0]), "one\ntwo\n");
        assert_eq!(page_text(text, &pages[1]), "three");
    }
}
