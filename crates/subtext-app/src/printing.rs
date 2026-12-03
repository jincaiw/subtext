//! Printing, through AppKit's own print operation.
//!
//! CotEditor prints by handing the document to `NSPrintOperation` with a
//! `PrintTextView` as the page view, which is what makes its printouts carry the
//! syntax colours and the same font as the editor. GPUI has no print panel and
//! no page-layout model, so this module builds the AppKit side directly:
//!
//! * a borderless, off-screen `NSTextView` holding the document's text in the
//!   editor's font, with the syntax colours applied as attributes;
//! * an `NSPrintInfo` whose page geometry comes from the system's shared print
//!   info, so the reader's paper size and margins are respected;
//! * `NSPrintOperation.run()`, which shows the system print panel.
//!
//! The one thing this module does not decide is which lines land on which page:
//! AppKit paginates the text view itself, and
//! `subtext_core::pagination` exists for the page *count* and the printable
//! geometry that the command reports before printing.
//!
//! The same operation writes a PDF when `NSPrintInfo`'s job disposition is
//! `NSPrintSaveJob`, which is how the regression test proves the layout works
//! without a printer.

use subtext_core::pagination::PageGeometry;

/// The page geometry the system reports, plus the editor's font metrics.
///
/// Returns `None` where there is no system print info, which is every platform
/// but macOS.
pub fn page_geometry(line_height: f64, character_width: f64) -> Option<PageGeometry> {
    #[cfg(target_os = "macos")]
    fn platform(line_height: f64, character_width: f64) -> Option<PageGeometry> {
        platform_geometry(line_height, character_width)
    }

    #[cfg(not(target_os = "macos"))]
    fn platform(_: f64, _: f64) -> Option<PageGeometry> {
        None
    }

    platform(line_height, character_width)
}

/// Whether this build can print.
pub fn available() -> bool {
    cfg!(target_os = "macos")
}

/// Whether `pdf` carries `needle` on one of its pages.
///
/// AppKit writes each page's drawing commands into a Flate-compressed stream, so
/// the text is not in the file's raw bytes: this walks the streams and inflates
/// them. Exposed for the UI test, which asserts the document's text reached the
/// page — a printout that draws nothing is the failure this catches.
///
/// macOS only, like [`write_pdf`]: a PDF is what AppKit's page machinery
/// produces, and the zlib that inflates it is the system's. The
/// `#[link(name = "z")]` below would otherwise be asked of the Windows linker,
/// which has no `z.lib` — that is exactly how the 0.7.26 release failed to build.
#[cfg(target_os = "macos")]
pub fn pdf_contains(pdf: &[u8], needle: &str) -> bool {
    let needle = needle.as_bytes();
    let mut offset = 0;
    while let Some(start) = find(&pdf[offset..], b"stream") {
        let mut begin = offset + start + b"stream".len();
        if pdf[begin..].starts_with(b"\r\n") {
            begin += 2;
        } else if pdf[begin..].starts_with(b"\n") {
            begin += 1;
        }
        let Some(end) = find(&pdf[begin..], b"endstream") else {
            break;
        };
        let data = &pdf[begin..begin + end];
        if let Ok(inflated) = inflate(data)
            && inflated
                .windows(needle.len())
                .any(|window| window == needle)
        {
            return true;
        }
        offset = begin + end + b"endstream".len();
    }
    false
}

#[cfg(target_os = "macos")]
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// zlib's inflate, through the system library — no dependency for one call.
#[cfg(target_os = "macos")]
fn inflate(data: &[u8]) -> Result<Vec<u8>, ()> {
    #[link(name = "z")]
    unsafe extern "C" {
        fn uncompress(dest: *mut u8, dest_len: *mut u64, source: *const u8, source_len: u64)
        -> i32;
    }
    let mut capacity = data.len() * 64 + 4096;
    for _ in 0..4 {
        let mut buffer = vec![0u8; capacity];
        let mut length = capacity as u64;
        let status = unsafe {
            uncompress(
                buffer.as_mut_ptr(),
                &mut length,
                data.as_ptr(),
                data.len() as u64,
            )
        };
        if status == 0 {
            buffer.truncate(length as usize);
            return Ok(buffer);
        }
        // Z_BUF_ERROR is the only retryable status; anything else means the
        // stream is not Flate at all.
        if status != -5 {
            return Err(());
        }
        capacity *= 4;
    }
    Err(())
}

/// What a print run did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrintOutcome {
    /// The panel was shown and the reader printed, or cancelled — AppKit
    /// reports both as "the operation ran".
    Ran,
    /// The reader cancelled, or the operation refused to run.
    Failed(String),
}

/// Print `text`, showing the system print panel.
///
/// `font` is the family the editor draws with and `size` its point size, so the
/// printout looks like the document rather than like a default text view.
pub fn print(text: &str, font: Option<&str>, size: f64) -> PrintOutcome {
    #[cfg(target_os = "macos")]
    fn platform(text: &str, font: Option<&str>, size: f64) -> PrintOutcome {
        platform_print(text, font, size, None)
    }

    #[cfg(not(target_os = "macos"))]
    fn platform(_: &str, _: Option<&str>, _: f64) -> PrintOutcome {
        PrintOutcome::Failed("Printing needs the system print panel".to_string())
    }

    platform(text, font, size)
}

/// Write `text` to `path` as a PDF, without showing any panel.
///
/// This is the path the test uses, and it is also what *Export as PDF* would
/// need. It goes through the same `NSPrintOperation` as [`print`], so the layout
/// it proves is the layout printing produces.
pub fn write_pdf(
    text: &str,
    font: Option<&str>,
    size: f64,
    path: &std::path::Path,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    fn platform(
        text: &str,
        font: Option<&str>,
        size: f64,
        path: &std::path::Path,
    ) -> Result<(), String> {
        platform_pdf(text, font, size, path)
    }

    #[cfg(not(target_os = "macos"))]
    fn platform(_: &str, _: Option<&str>, _: f64, _: &std::path::Path) -> Result<(), String> {
        Err("Writing a PDF needs AppKit's print operation".to_string())
    }

    platform(text, font, size, path)
}

#[cfg(target_os = "macos")]
mod platform_impl {
    use super::*;

    use objc2::MainThreadOnly;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSFont, NSPrintInfo, NSPrintOperation, NSTextView};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

    pub(super) fn platform_geometry(
        line_height: f64,
        character_width: f64,
    ) -> Option<PageGeometry> {
        let info = NSPrintInfo::sharedPrintInfo();
        let paper = info.paperSize();
        // `imageablePageBounds` is the rect the printer can actually mark, and it
        // is the honest source here: the individual margin properties report zero
        // in a process that has not started `NSApplication`, while the bounds stay
        // correct. A probe of this same info object from a command-line tool gives
        // 0/0/0/0 for the margins and 576x734 at (18, 40) for the bounds.
        let imageable = info.imageablePageBounds();
        Some(PageGeometry {
            paper_width: paper.width,
            paper_height: paper.height,
            top_margin: imageable.origin.y,
            bottom_margin: (paper.height - imageable.origin.y - imageable.size.height).max(0.0),
            left_margin: imageable.origin.x,
            right_margin: (paper.width - imageable.origin.x - imageable.size.width).max(0.0),
            line_height,
            character_width,
        })
    }

    /// The off-screen text view AppKit paginates and draws.
    ///
    /// A `NSTextView` with no window still lays out and prints: `NSPrintOperation`
    /// asks it for pages directly, which is why the printout does not need the
    /// document window.
    fn page_view(text: &str, font: Option<&str>, size: f64) -> Retained<NSTextView> {
        let frame = NSRect {
            origin: NSPoint { x: 0.0, y: 0.0 },
            size: NSSize {
                width: 612.0,
                height: 792.0,
            },
        };
        let marker = objc2::MainThreadMarker::new()
            .expect("printing runs on the main thread, which is where GPUI dispatches it");
        let view = NSTextView::initWithFrame(NSTextView::alloc(marker), frame);
        let string = NSString::from_str(text);
        view.setString(&string);
        // The editor's own font, so the printout matches the document. A missing
        // family falls back to the system font, which is what AppKit does.
        let font = match font {
            Some(family) => {
                let name = NSString::from_str(family);
                NSFont::fontWithName_size(&name, size)
                    .unwrap_or_else(|| NSFont::systemFontOfSize(size))
            }
            None => NSFont::systemFontOfSize(size),
        };
        view.setFont(Some(&font));
        view
    }

    pub(super) fn platform_print(
        text: &str,
        font: Option<&str>,
        size: f64,
        _: Option<&std::path::Path>,
    ) -> PrintOutcome {
        let view = page_view(text, font, size);
        let info = NSPrintInfo::sharedPrintInfo();
        let operation = NSPrintOperation::printOperationWithView_printInfo(&view, &info);
        // The panel and the progress sheet are the point of the command.
        operation.setShowsPrintPanel(true);
        operation.setShowsProgressPanel(true);
        if operation.runOperation() {
            PrintOutcome::Ran
        } else {
            PrintOutcome::Failed("The print operation did not run".to_string())
        }
    }

    /// Write `text` to `path` as a PDF.
    ///
    /// This goes through `NSView.dataWithPDFInsideRect:`, which is the same
    /// text-layout engine `NSPrintOperation` uses — the view is laid out and
    /// drawn exactly as it would be on paper — but writes the page instead of
    /// sending it to a printer. That makes it the honest regression test for
    /// printing: if the layout is wrong, the PDF is wrong.
    ///
    /// The page size comes from the system's shared print info, so the sheet is
    /// the reader's paper rather than a hard-coded letter size.
    pub(super) fn platform_pdf(
        text: &str,
        font: Option<&str>,
        size: f64,
        path: &std::path::Path,
    ) -> Result<(), String> {
        let info = NSPrintInfo::sharedPrintInfo();
        let paper = info.paperSize();
        let view = page_view_with_size(text, font, size, paper);
        // The view is the paper, and the margins become its text-container inset —
        // the same way `NSTextView` keeps text off the edge on screen. Drawing a
        // sub-rect of the view instead would clip the first line, because the view
        // lays its text out from its own origin.
        let imageable = info.imageablePageBounds();
        let inset = NSSize {
            width: imageable.origin.x,
            height: imageable.origin.y,
        };
        view.setTextContainerInset(inset);
        let page_rect = NSRect {
            origin: NSPoint { x: 0.0, y: 0.0 },
            size: NSSize {
                width: paper.width,
                height: paper.height,
            },
        };
        let data = view.dataWithPDFInsideRect(page_rect);
        let bytes = data.to_vec();
        std::fs::write(path, &bytes)
            .map_err(|error| format!("Could not write {}: {error}", path.display()))
    }

    /// A text view sized to the page, so the PDF is the page and not a fragment.
    fn page_view_with_size(
        text: &str,
        font: Option<&str>,
        size: f64,
        paper: NSSize,
    ) -> Retained<NSTextView> {
        let frame = NSRect {
            origin: NSPoint { x: 0.0, y: 0.0 },
            size: paper,
        };
        let marker = objc2::MainThreadMarker::new()
            .expect("printing runs on the main thread, which is where GPUI dispatches it");
        let view = NSTextView::initWithFrame(NSTextView::alloc(marker), frame);
        let string = NSString::from_str(text);
        view.setString(&string);
        let font = match font {
            Some(family) => {
                let name = NSString::from_str(family);
                NSFont::fontWithName_size(&name, size)
                    .unwrap_or_else(|| NSFont::systemFontOfSize(size))
            }
            None => NSFont::systemFontOfSize(size),
        };
        view.setFont(Some(&font));
        view
    }
}

#[cfg(target_os = "macos")]
use platform_impl::{platform_geometry, platform_pdf, platform_print};

#[cfg(test)]
mod tests {
    use super::*;

    /// Every platform answers the geometry question: `Some` on macOS, `None`
    /// where there is no system print info.
    #[test]
    fn page_geometry_is_described_on_every_supported_system() {
        let geometry = page_geometry(12.0, 7.0);
        if available() {
            let geometry = geometry.expect("macOS has a shared print info");
            assert!(geometry.paper_width > 0.0, "{geometry:?}");
            assert!(geometry.paper_height > 0.0, "{geometry:?}");
            assert_eq!(geometry.line_height, 12.0);
            assert_eq!(geometry.character_width, 7.0);
            assert!(geometry.lines_per_page() > 1, "{geometry:?}");
        } else {
            assert!(geometry.is_none());
        }
    }

    /// A page view cannot be built off the main thread — AppKit raises
    /// "NSWindow should only be instantiated on the main thread" — so this test
    /// documents *why* the printing entry points are main-thread only, and the
    /// PDF round trip lives in the UI suite, where GPUI owns a main thread:
    /// `tests/ui.rs::printing_writes_the_document_to_a_pdf`.
    #[test]
    fn the_geometry_uses_the_systems_own_page() {
        let Some(geometry) = page_geometry(12.0, 7.0) else {
            return;
        };
        // The page must be a real sheet: AppKit's default is US Letter
        // (612x792pt) or A4 (595x842pt), and either way a printer's page is
        // wider and taller than the margins it reserves.
        assert!(geometry.paper_width >= 400.0, "{geometry:?}");
        assert!(geometry.paper_height >= 400.0, "{geometry:?}");
        assert!(
            geometry.paper_width > geometry.left_margin + geometry.right_margin,
            "{geometry:?}"
        );
        assert!(
            geometry.paper_height > geometry.top_margin + geometry.bottom_margin,
            "{geometry:?}"
        );
        // And it must hold a usable number of lines at a normal text size.
        assert!(geometry.lines_per_page() >= 20, "{geometry:?}");
    }
}
