//! The main window: documents, the chrome around them, and the command
//! dispatch that the menu and the key bindings both feed.
//!
//! CotEditor is a document-based Cocoa application — one `NSWindow` per
//! document, with a tab bar layered on. SubText keeps a single window and a
//! list of open documents, which is the same model with the window management
//! done in one place instead of by the system.
//!
//! # Why the text operations go through `Window::defer`
//!
//! GPUI panics if an entity is updated while it is already being updated, and
//! a view's own event handlers run *inside* that view's update. SubText
//! subscribes to each editor's `InputEvent::Change` so the document model
//! follows the buffer — which means a text operation applied directly from a
//! command handler would emit `Change`, re-enter the workspace, and trip that
//! assertion.
//!
//! [`Window::defer`] hands the work to the end of the current effect cycle,
//! after the workspace has been returned to the app. The editor can then emit
//! `Change` normally, the subscription fires, and the document model updates
//! itself exactly as it does when the user types. That is also why the
//! operations keep the editor's own undo history: `replace_all` is used rather
//! than `set_value`, so ⌘Z undoes a Shift Right the same way it undoes a
//! keystroke.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash as _, Hasher as _};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gpui_kit::AnyWindowHandle;
use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt as _;
use gpui_kit::base::input::{DisplayMap, InputEvent, RopeExt};
use gpui_kit::base::{AccordionPanel, AccordionTrigger, MotionReveal, spring};
use gpui_kit::base::{Placement, Positioner};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Selectable as _, Sizable as _, ThemeStyled as _,
    TitleBar, WindowExt as _,
    button::{Button, ButtonCustomVariant, ButtonVariants as _},
    dialog::DialogFooter,
    h_flex, h_resizable,
    input::{Editor, Input, InputState},
    list::ListItem,
    menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem},
    popover::Popover,
    resizable_panel,
    tab::{Tab, TabBar},
    table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow},
    tooltip::Tooltip,
    tree::{TreeEvent, TreeItem, TreeState, tree},
    v_flex, v_resizable,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, AppContext as _, Bounds, Context, Div, ElementId, Entity,
    ExternalPaths, Focusable as _, Font, FontFeatures, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, MouseUpEvent, ParentElement as _, PinchEvent, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, TestSupportExt as _,
    TextRun, Transformation, WeakEntity, Window, WindowBackgroundAppearance, WindowBounds,
    WindowKind, WindowOptions, div, hsla, percentage, point, px, rems, size,
};

use subtext_core::completion;
use subtext_core::scripts::{InputType, Invocation, Item as ScriptItem, OutputType};
use subtext_core::{
    Document, DroppedFile, FileEncoding, LineEnding, MatchLine, Normalization, TextEncoding,
    charinfo, colorcode, fileattrs, finder, findresult, imagesize, line_ending, multireplace,
    textops,
};
use subtext_syntax::{Syntax, SyntaxManager};
use subtext_theme::{Theme, ThemeManager};

use crate::color_sheet::ColorSheet;
use crate::column_editor_sheet::ColumnEditorSheet;
use crate::command_bar::{self, CommandBar};
use crate::console;
use crate::count_panel::{CountOptionsView, CountSheet};
use crate::dialogs::{AboutView, DonationView};
use crate::file_browser::FileBrowserPane;
use crate::find_panel::{FindPanel, apply_row_selection};
use crate::folder_find::FolderFindPane;
use crate::fonts;
use crate::highlighter;
use crate::localization;
use crate::menus;
use crate::multiple_replace_sheet::MultipleReplaceSheet;
use crate::outline::{FilteredNode, Indent, OutlineEntry, OutlineKind, OutlineRow};
use crate::resources;
use crate::scripts;
use subtext_core::spelling::SpellChecker as _;

use crate::settings::{
    DEFAULT_FIND_RESULT_FONT_SIZE, DEFAULT_OUTLINE_FONT_SIZE, FontType, INSPECTOR_MAX_WIDTH,
    INSPECTOR_MIN_WIDTH, InspectorPane, NoDocumentOnLaunchOption, SIDEBAR_MAX_WIDTH,
    SIDEBAR_MIN_WIDTH, Settings, SettingsPane, SidebarPane, WindowTabbing, WritingDirection,
};
use crate::settings_window::SettingsWindow;
use crate::sort_sheet::SortSheet;
use crate::surround_sheet::SurroundSheet;
use crate::toolbar::{
    PALETTE_WIDTH, ToolbarDisplayMode, ToolbarDrag, ToolbarItemId, ToolbarSheet, fonts_glyph,
    sheet_fill, spell_check_glyph, symbol_glyph,
};

/// How long a status message stays on screen.
const STATUS_LIFETIME: std::time::Duration = std::time::Duration::from_secs(4);

/// How many characters of a path the inspector's Full Path row shows.
///
/// CotEditor elides by measured width (`truncationMode(.middle)`); GPUI has no
/// way to ask a label how wide it ended up, and the inspector is resizable, so
/// this is the count that fills the default width in `text_xs`. A wider panel
/// wastes a little room, a narrower one truncates the rest at the end — and the
/// whole path is the button's tooltip either way.
const INSPECTOR_PATH_ELISION: usize = 20;

/// How many editors one document may be split into.
///
/// CotEditor's `DocumentViewController.maximumNumberOfSplitEditors`. Past it
/// upstream beeps; SubText has no beep and says so in the status bar instead.
const MAXIMUM_SPLIT_EDITORS: usize = 4;

/// The last observed disk metadata for an open document that changed outside
/// SubText. This lets the poller distinguish later edits after the user chose
/// to keep the open version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DiskRevision {
    modified: Option<SystemTime>,
    len: u64,
}

/// How often the script folder and open document metadata are looked at again.
///
/// Upstream is *told* about changes by `NSFilePresenter`; GPUI has no file
/// watcher, so both the small scripts directory and open local documents are
/// checked on a timer instead. The menu refresh is signature-cached, and only
/// file metadata is read for documents.
const SCRIPT_POLL: std::time::Duration = std::time::Duration::from_secs(2);

/// How long a window size change has to be still before it is written down.
///
/// A resize drag delivers a bounds change on every frame. Upstream saves the
/// frame straight into `UserDefaults`, which is free; SubText writes a JSON
/// file, so it waits for the drag to end and writes once. A quarter of a
/// second is longer than the gap between two frames of a drag and shorter than
/// the time it takes to resize a window and quit.
const WINDOW_SIZE_SETTLE: std::time::Duration = std::time::Duration::from_millis(250);

/// How far one outline level is indented, in rem.
///
/// Three quarters of the base font. It is also the width of the disclosure
/// lane, so an indent step and a disclosure triangle occupy the same column and
/// a label's leading edge lands on a consistent spine at every depth.
const OUTLINE_INDENT: f32 = 0.75;

/// How wide each button in the navigation bar is, in points.
///
/// Upstream's `NavigationBar` gives the close button, both outline chevrons
/// and the split button `frame(width: 18)` and puts no spacing between them;
/// the divider between the close button and the chevrons is a 1-pt line with
/// 3 pt of padding on each side, so it occupies 7 pt. The picker therefore
/// begins at 4 + 18 + 7 + 18 + 18 = 65 pt from the bar's leading edge, which
/// is where the reference screenshot puts it.
const NAV_BUTTON_WIDTH: f32 = 18.;

/// The alpha of the tint behind an outline kind's glyph.
///
/// Upstream renders the kind symbol with `.hierarchical`, which fills the
/// square of a `*square.fill` symbol with a tint of the symbol's own colour.
/// Measured off the reference: the tile under the indigo heading symbol reads
/// rgb(204, 201, 251), which is the glyph's #5A4EF3 at about 0.31.
const OUTLINE_TILE_ALPHA: f32 = 0.31;

/// The Document inspector's four sections, in CotEditor's order.
///
/// Upstream's `DocumentInspectorView` is a `VStack` of four `DisclosureGroup`s
/// with these labels, and the panel draws them in this order. Naming them once
/// keeps the labels, the order and the per-section open state from drifting
/// apart — the state is an array indexed by position in this list.
const INSPECTOR_SECTIONS: [&str; 4] = ["File", "Text Settings", "Count", "Character"];
const INSPECTOR_SECTION_COUNT: usize = INSPECTOR_SECTIONS.len();

/// The three counts and the three positions, in CotEditor's order.
///
/// Its `CountType.countCases` followed by `CountType.positionCases`. Both the
/// status bar and the inspector's Count section draw these six in this order —
/// the labels are here so the two cannot disagree about what "Lines" is called
/// or where it sits. The three counts carry a selected half; the three
/// positions do not.
const COUNT_LABELS: [&str; 3] = ["Lines", "Characters", "Words"];
const POSITION_LABELS: [&str; 3] = ["Location", "Line", "Column"];

/// The element id of the middle row's split group.
///
/// The id carries which of the three panes are showing, because
/// `ResizableState` keys its panel sizes by group id *and panel position*: one
/// id shared by all four configurations would hand the sidebar's width to
/// whichever pane moved into slot 0 when the sidebar is hidden. One id per
/// configuration gives each its own sizes.
fn middle_group_id(sidebar: bool, inspector: bool) -> ElementId {
    ElementId::Name(SharedString::from(format!(
        "workspace-columns-{}{}",
        u8::from(sidebar),
        u8::from(inspector)
    )))
}

/// The text colour inside an outline match highlight.
///
/// The fill is a fixed bright yellow in either appearance, so the text on it
/// has to be fixed too. This is the second and last literal colour in the
/// workspace, and it is here for the same reason [`crate::outline`]'s symbol
/// palette is: the value is a property of the highlight, not of the theme, and
/// a theme foreground would be near-white in a dark theme and disappear into
/// the yellow. `hsla(0., 0., 0.1, 0.9)` is 90%-opaque near-black.
const MATCH_FOREGROUND: gpui_kit::Hsla = hsla(0., 0., 0.1, 0.9);

/// Stable identity for an open document.
///
/// A document's element identity must not be its position in `documents`.
/// Tabs are closed, and reordering is on the way; keying a tab by its index
/// means closing the first one hands every remaining tab a different
/// `ElementId`, which resets the hover, scroll and transition state of tabs the
/// user never touched. The counter is monotonic for the life of the workspace.
///
/// `TabBar` assigns each of its children a positional id of its own, so this
/// identity is carried by the parts the strip does not own — the close
/// affordance in each tab's suffix slot, and the document's editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DocumentId(u64);

impl DocumentId {
    /// The element ID for the close affordance inside this document's tab.
    fn tab_close(self) -> ElementId {
        ElementId::NamedInteger("tab-close".into(), self.0)
    }

    /// The element ID for the group that holds this document's split panes.
    ///
    /// Keyed by document so each one keeps its own divider positions, the way
    /// each CotEditor window keeps its own `NSSplitView` autosave.
    fn split_group(self) -> ElementId {
        ElementId::NamedInteger("editor-split".into(), self.0)
    }
}

/// One editor pane of an open document.
///
/// The subscription is owned by the pane rather than by the document so that
/// closing one pane of a split drops exactly its subscription and leaves the
/// others alone.
struct Pane {
    editor: Entity<gpui_kit::base::input::EditorState>,
    /// The decoration collection the find indicator paints into.
    ///
    /// A collection is a handle into the editor it was made from, so each pane
    /// owns one for its lifetime: creating one per flash would leave a new
    /// collection behind on every find.
    indicator: gpui_kit::base::input::TextDecorationCollection,
    /// The collection the *unemphasized* marks use — every match while an
    /// incremental search is running, and the warnings inspector's offenders.
    ///
    /// Separate from `indicator` because the two have different lifetimes: the
    /// flash is a moment, the marks last as long as the thing that asked for
    /// them.
    marks: gpui_kit::base::input::TextDecorationCollection,
    /// The collection the selection-instance highlights paint into.
    ///
    /// A third collection, separate from `marks`, so highlighting the selected
    /// text's instances never clears the find/warning marks and vice versa.
    instances: gpui_kit::base::input::TextDecorationCollection,
    _subscription: Subscription,
    /// The editor's repaint observer, which is how caret and selection moves
    /// reach the menu bar.
    _observed: Subscription,
}

/// Cap on how many instances are painted, so a one-letter selection in a huge
/// file cannot ask for an unbounded decoration list.
const INSTANCE_HIGHLIGHT_LIMIT: usize = 5000;
/// A selected string longer than this is not treated as an instance needle.
const INSTANCE_SELECTION_LIMIT: usize = 200;

/// The zoom range of the editor, as upstream's scroll view declares it.
///
/// AppKit clamps `NSTextView.scale` to `minMagnification...maxMagnification`
/// of its enclosing scroll view; CotEditor sets the ceiling to 6 in 7.2.0
/// (`scrollView.maxMagnification = 6`) and leaves the floor at AppKit's 0.25.
/// A pinch and *Bigger Font* both land in this range.
const MIN_FONT_SCALE: f32 = 0.25;
const MAX_FONT_SCALE: f32 = 6.0;

/// How large a buffer can be before the navigation bar stops extracting its
/// outline inside a frame.
///
/// The parse is 112 ms on a megabyte of Markdown in release (PLAN §22.46), and
/// the bar is rebuilt on every editor repaint. Past this size the frame draws
/// without an outline and the deferred gate check fills the cache instead; below
/// it, a millisecond of parse is cheaper than a bar that blinks empty.
const INLINE_OUTLINE_LIMIT: usize = 128 * 1024;

/// One open document and its editors.
pub struct OpenDocument {
    /// Stable identity, independent of the tab's position.
    pub id: DocumentId,
    pub document: Document,
    /// One editor per split pane, in visual order. Never empty.
    ///
    /// CotEditor shares a single `NSTextStorage` between its split text views,
    /// so an edit in one is instantly visible in the rest. Each SubText pane
    /// owns its own buffer, so the workspace copies the text across — see
    /// [`Workspace::sync_panes`].
    panes: Vec<Pane>,
    /// The pane the commands act on, which is the one the user last typed in
    /// or clicked. CotEditor tracks the same thing in `focusedTextView`.
    active_pane: usize,
    pub syntax: SharedString,
    /// Set when the file changed underneath us since it was last read.
    pub modified_on_disk: bool,
    /// Most recent external disk version seen while the document stayed open.
    last_external_revision: Option<DiskRevision>,
    /// The document's own indentation, from detection on open or the Format
    /// menu's Tab Width/Expand Tabs. Upstream keeps both on the text views
    /// (`DocumentViewController.tabWidth` / `isAutoTabExpandEnabled`), so they
    /// win over a mode's options and the Edit pane's defaults until the mode
    /// changes or the base underneath them is edited.
    pub indent_override: Option<(bool, usize)>,
    /// The indentation the override sits on top of — the mode's options or the
    /// Edit pane's defaults, as they were when the override was made. Editing
    /// that base clears the override, as upstream's `tabWidth` / `autoExpandTab`
    /// / `.modes` publishers re-apply it to the text views (7.2.1 `f574a7a`:
    /// only when the base actually changed).
    base_indent: Option<(bool, usize)>,
    /// Opened by the rmate remote-edit server.
    pub remote: bool,
    /// The handle that saves this remote document back to its client.
    remote_control: Option<crate::rmate::RmateControl>,
    /// Whether this document may be edited.
    ///
    /// Upstream keeps this on the document (`Document.isEditable`), not in a
    /// preference: one tab can be read-only while the next is not, and the
    /// choice survives switching between them. `--readonly` and the Open
    /// panel's accessory set it when the document opens; Format ▸ Prevent
    /// Editing flips it afterwards. A new document starts editable.
    pub editable: bool,
    /// The status bar's three counts, kept from the last time the text changed.
    ///
    /// Counting a megabyte of text takes 24 ms in release — and the status bar
    /// is rebuilt on **every repaint**, which includes every caret move and the
    /// caret's blink. Recomputed when the text changes, not when the frame does.
    counts: Option<charinfo::CharacterCount>,
    /// The outline, kept until the text or the syntax changes.
    ///
    /// Both readers of it run on every repaint: the navigation bar draws the
    /// two arrows and the picker from it, and the menu gates ask whether there
    /// is an item before and after the caret. Extracting means running every
    /// outline rule of the syntax over the whole buffer — **184 ms** for a
    /// megabyte of Markdown in release, measured — and the navigation bar alone
    /// used to pay that once per repaint, which is once per keystroke. One
    /// extraction per edit is what upstream's `syntaxController.outlineItems`
    /// costs too.
    ///
    /// Dropped by the two things that can make it wrong: an edit
    /// ([`Workspace::on_editor_changed`]) and a syntax change
    /// ([`Workspace::set_syntax`]).
    outline: Option<Rc<Vec<OutlineEntry>>>,
    /// A parse of this document is in flight.
    outline_pending: bool,
    /// The font this window draws with, when it is not the mode's choice.
    ///
    /// CotEditor's `Format ▸ Make Standard Font` / `Make Monospaced Font` hand
    /// only the text views of the front window the other face; the setting is
    /// not saved, and the next syntax application (`applyMode`) puts the window
    /// back on the mode's font type. `None` is that "follow the mode" state —
    /// so this is an override, and [`Workspace::set_syntax`] clears it.
    font_type: Option<FontType>,
    /// This window's font magnification, `1.0` for the sizes in Appearance.
    ///
    /// Upstream's scaling lives on the scroll view, per window and outside the
    /// font: bigger multiplies by 1.1, smaller divides by 1.1, and the scale is
    /// clamped to the magnification range AppKit allows (0.25…4.0). It is
    /// serialized with the window in upstream but restored only when it is not
    /// 1 — so a fresh document starts at 1 here too.
    font_scale: f32,
}

impl OpenDocument {
    /// The pane that has the focus.
    pub fn editor(&self) -> &Entity<gpui_kit::base::input::EditorState> {
        &self.panes[self.active_pane].editor
    }

    /// Every pane, in visual order.
    pub fn editors(&self) -> impl Iterator<Item = &Entity<gpui_kit::base::input::EditorState>> {
        self.panes.iter().map(|pane| &pane.editor)
    }

    /// How many editors the document is split into.
    pub fn pane_count(&self) -> usize {
        self.panes.len()
    }

    /// The index of the pane that has the focus.
    pub fn active_pane(&self) -> usize {
        self.active_pane
    }
}

impl OpenDocument {
    fn disk_revision(&self) -> Option<DiskRevision> {
        if self.remote {
            return None;
        }
        let metadata = std::fs::metadata(self.document.path()?).ok()?;
        Some(DiskRevision {
            modified: metadata.modified().ok(),
            len: metadata.len(),
        })
    }

    pub fn title(&self) -> String {
        let mut title = self.document.display_name();
        if self.document.is_dirty() {
            title.push_str(" — Edited");
        }
        if self.modified_on_disk {
            title.push_str(" (modified on disk)");
        }
        title
    }

    /// Which of the two Appearance fonts this window draws with.
    fn type_in_use(&self, settings: &Settings) -> FontType {
        self.font_type
            .unwrap_or(settings.mode_for(Some(self.syntax.as_ref())).font_type)
    }

    /// The Appearance pane's family, size and ligature flag for the font type
    /// in use — the saved values, before the window's zoom.
    fn font_spec<'a>(&self, settings: &'a Settings) -> (&'a Option<String>, f32, bool) {
        let appearance = &settings.appearance;
        match self.type_in_use(settings) {
            FontType::Standard => (
                &appearance.standard_font_family,
                appearance.standard_font_size,
                appearance.standard_ligature,
            ),
            FontType::Monospaced => (
                &appearance.monospaced_font_family,
                appearance.monospaced_font_size,
                appearance.monospaced_ligature,
            ),
        }
    }
}

/// Which *Edit ▸ Substitutions* switch a command flips.
///
/// The four are one shape — flip a mode option and push it into every editor —
/// so they share one implementation and differ only in which field they touch and
/// what the status bar calls them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubstitutionToggle {
    /// *Smart Quotes*: straight quotes become curly ones while typing.
    SmartQuotes,
    /// *Smart Dashes*: a run of hyphens becomes a dash while typing.
    SmartDashes,
    /// *Text Replacement*: the system's replacement list applies while typing.
    TextReplacement,
    /// *Smart Insert Delete*: a delete widens over the whitespace around a word.
    SmartInsertDelete,
    /// *Correct Spelling Automatically*: a finished word is fixed on the spot.
    AutomaticSpellingCorrection,
}

impl SubstitutionToggle {
    /// What the status bar calls this switch.
    fn label(self) -> &'static str {
        match self {
            Self::SmartQuotes => localization::t("Smart Quotes"),
            Self::SmartDashes => localization::t("Smart Dashes"),
            Self::TextReplacement => localization::t("Text Replacement"),
            Self::SmartInsertDelete => localization::t("Smart Insert Delete"),
            Self::AutomaticSpellingCorrection => localization::t("Correct Spelling Automatically"),
        }
    }
}

/// The find bar's state.
///
/// The query and the replacement live in their `InputState`s rather than being
/// mirrored here: one source of truth, and no subscription needed to keep a
/// copy in step.
#[derive(Default)]
pub struct FindState {
    /// Ranges the last search found, kept so the panel and the status bar can
    /// report them without re-running the search.
    pub matches: Vec<Range<usize>>,
    /// Each match's capture groups, in the same order as [`Self::matches`] —
    /// group 0 first, `None` where a group did not participate. The result
    /// table paints these with the decomposed highlighter colours.
    pub capture_matches: Vec<Vec<Option<Range<usize>>>>,
    pub current: Option<usize>,
    pub error: Option<String>,
    /// The rows of the *Find All* result table.
    ///
    /// Empty until *Find All* runs. Upstream builds them in the same pass that
    /// highlights the matches and only when the result view is going to be
    /// shown, because a row costs a copy of its line — so this is a separate
    /// list rather than something derived from `matches` on every frame.
    /// Sorting the table re-orders this list in place, the way upstream sorts
    /// its own `matches` array, so this stays the one display order.
    pub results: Vec<MatchLine>,
    /// Whether the result section is showing.
    ///
    /// Upstream's middle split item is collapsed until a *Find All* finds
    /// something, and the panel's own chevron collapses it again.
    pub results_open: bool,
    /// The last replace action's outcome, as the count and the replacement
    /// text it ran with — the `"\(count) replaced"` message the panel draws at
    /// the replacement field's trailing edge, shown only while the field still
    /// holds that text, the way upstream clears it in
    /// `onChange(of: replacementString)`.
    pub replace_result: Option<(usize, String)>,
}

/// The **Find & Replace** panel's window size, in points.
///
/// A utility window is a short column of rows, so it opens at the size those
/// rows need. The minimum width is where the button row still fits on one line;
/// below it the row wraps and the trailing pair of stepper buttons is what
/// gives way first.
const FIND_PANEL_WIDTH: f32 = 520.;
const FIND_PANEL_MIN_WIDTH: f32 = 420.;
const FIND_PANEL_HEIGHT: f32 = 190.;

/// How much taller the panel becomes while the *Find All* result table is open.
///
/// Upstream's `FindPanelContentViewController.defaultResultViewHeight` — the
/// result split item opens at 200 points, which is what makes the panel grow.
const FIND_PANEL_RESULT_HEIGHT: f32 = 200.;

/// How long the buffer must be still before the automatic completion list
/// opens.
///
/// Upstream's `automaticCompletionDelay` is 0.25 s, and every keystroke
/// restarts it — the list appears when typing pauses, not on every character.
const AUTOMATIC_COMPLETION_DELAY: Duration = Duration::from_millis(250);

/// The shortest word the automatic list opens for.
///
/// Upstream's `minimumAutomaticCompletionLength`. Three characters is where a
/// list stops being noise: at two, every prefix in the document matches.
const MINIMUM_AUTOMATIC_COMPLETION_LENGTH: usize = 3;

/// How the find indicator fades out: one opacity factor per step.
///
/// `NSTextView.showFindIndicator(for:)` draws its yellow mark and then fades it
/// over roughly half a second. A text decoration cannot be animated per frame —
/// the editor repaints when its state changes, not on a clock — so the fade is
/// **stepped**: the mark is re-set at each factor and cleared at zero. Four
/// steps at [`FIND_INDICATOR_STEP`] each is 700 ms, the same lifetime the mark
/// had when it simply vanished.
const FIND_INDICATOR_FADE: [f32; 4] = [0.75, 0.5, 0.25, 0.0];

/// The pause between two fade steps.
const FIND_INDICATOR_STEP: Duration = Duration::from_millis(175);

/// How long the find field must be still before the incremental pass runs.
///
/// Upstream's `incrementalSearch` sleeps 0.2 s (tolerance 0.05) before each
/// pass, so a fast typist runs one search rather than one per character — and
/// sees one indicator, not one per keystroke.
const INCREMENTAL_SEARCH_DELAY: Duration = Duration::from_millis(200);

/// How much of the theme's yellow the indicator paints.
///
/// The decoration sits *behind* the glyphs, so the text keeps its own colour
/// and stays readable; 0.55 is enough to read as a highlight without washing
/// the line out.
const FIND_INDICATOR_OPACITY: f32 = 0.55;

/// A transient message shown in the status bar.
struct Status {
    message: String,
    at: std::time::Instant,
}

/// A column of the inspector's warnings tables.
///
/// Upstream names them by `KeyPathComparator`: `\.lowerBound` (the line),
/// `\.value.character`, `\.value.converted`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WarningColumn {
    Line,
    /// *Character* in the incompatible table, *Line Ending* in the other one.
    First,
    /// *Converted* in the incompatible table; the other table has no third
    /// column, so it is never sorted by this one.
    Second,
}

/// Which of the two warnings tables a click belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum WarningTable {
    Incompatible,
    LineEndings,
}

/// One row of an inspector warnings table.
#[derive(Clone, Debug, PartialEq, Eq)]
struct WarningRow {
    /// 1-based line number, as upstream's `lineNumber(at:)` reports it.
    line: usize,
    /// The *Character* or *Line Ending* cell.
    first: String,
    /// The *Converted* cell; empty in the line-ending table.
    second: String,
    /// What the row selects in the editor.
    range: Range<usize>,
}

/// One step of dragging the counting capsule.
///
/// The capsule is pinned to the top-**right**, so dragging it right *reduces*
/// the right inset while dragging it down *grows* the top offset. Deltas are
/// what the pointer travelled between two positions, which is why the capsule
/// follows the pointer no matter where in the window the editor sits.
fn drag_capsule_offset(
    (right, down): (f32, f32),
    (last_x, last_y): (f32, f32),
    (x, y): (f32, f32),
) -> (f32, f32) {
    (right - (x - last_x), down + (y - last_y))
}

/// Sort `rows` the way a click on `column` does upstream.
///
/// A stable sort by the chosen key, then reversed for descending — which is
/// what comparing with a descending `KeyPathComparator` amounts to, ties
/// included. The line is compared **as a number**: `2` before `10`, which a
/// string comparison would get backwards.
fn sort_warning_rows(rows: &mut [WarningRow], column: WarningColumn, descending: bool) {
    match column {
        WarningColumn::Line => rows.sort_by_key(|row| row.line),
        WarningColumn::First => rows.sort_by(|left, right| left.first.cmp(&right.first)),
        WarningColumn::Second => rows.sort_by(|left, right| left.second.cmp(&right.second)),
    }
    if descending {
        rows.reverse();
    }
}

/// What a click on a header does: same column toggles the direction, a
/// different one starts ascending — SwiftUI's `sortOrder` behaviour.
fn next_sort(
    current: Option<(WarningColumn, bool)>,
    clicked: WarningColumn,
) -> Option<(WarningColumn, bool)> {
    match current {
        Some((column, descending)) if column == clicked => Some((clicked, !descending)),
        _ => Some((clicked, false)),
    }
}

/// The *Character* cell's text.
///
/// Upstream prints the code point instead of the character when it belongs to
/// an invisible general category (control, space, line and paragraph
/// separators) — a tab drawn as a tab is a blank cell, and a blank cell is not
/// a warning. `is_control`/`is_whitespace` are Rust's closest equivalents: they
/// cover those four categories, and the ones they cover extra are separators
/// upstream also hides.
fn character_cell(character: &str) -> String {
    match character.chars().next() {
        Some(c) if c.is_control() || c.is_whitespace() => format!("U+{:04X}", c as u32),
        _ => character.to_string(),
    }
}

/// The completion popup, while it is up.
///
/// Only the *anchor* is kept: the partial word's start, and which row is
/// highlighted. The candidates themselves are derived from the buffer and the
/// caret on every frame, which is what makes typing filter the list without
/// anything having to tell the popup to re-read anything — and why the popup
/// cannot show a word that is no longer there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Completion {
    /// Where the partial word begins.
    start: usize,
    /// The highlighted candidate.
    selected: usize,
}

struct UnicodeInput {
    editor: Entity<gpui_kit::base::input::EditorState>,
    input: Entity<InputState>,
    _preview_updates: Subscription,
    _submit: Subscription,
}

/// What the Outline inspector's tree was last built from.///
/// The inspector is a virtualized list, so its items have to be *pushed* into
/// it rather than computed while rendering — and pushing them is a mutation,
/// which a render cannot do. It therefore refreshes from a deferred callback,
/// and this is what tells that callback whether anything it cares about has
/// changed. The buffer is reduced to a hash rather than kept: the point is only
/// to notice an edit, and a second copy of the document is a lot to hold for
/// that.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OutlineSource {
    document: DocumentId,
    syntax: SharedString,
    text: u64,
    filter: String,
}

/// Which way a text *scroll* command moves the view. CotEditor's scrolling
/// commands move the scroll position without moving the caret, unlike the
/// page-up/down movement commands.
#[derive(Clone, Copy)]
pub enum ScrollKind {
    LineUp,
    LineDown,
    PageUp,
    PageDown,
    ToBeginning,
    ToEnd,
}

pub struct Workspace {
    pub settings: Settings,
    syntaxes: SyntaxManager,
    themes: ThemeManager,
    theme: Theme,
    documents: Vec<OpenDocument>,
    active: usize,
    /// Hands out [`DocumentId`]s. Monotonic, never reused, so a closed
    /// document's identity is never inherited by a new one.
    next_document_id: u64,
    find: FindState,
    find_query: Entity<InputState>,
    _find_query_changes: Subscription,
    find_replacement: Entity<InputState>,
    /// The result-table rows the user has selected, as a set of match ranges.
    ///
    /// Upstream's `FindPanelResultView` keeps a `Set<Match.ID>`; the match
    /// range is SubText's stable row identity, so a selection survives the
    /// table being re-sorted. Copy reads it back in display order.
    find_selected_ranges: Vec<Range<usize>>,
    /// The row every extended selection grows from — the last row chosen as
    /// the primary one, which is what shift-click and shift-arrow measure from.
    find_selection_anchor: Option<Range<usize>>,
    /// Whether the result table is the keyboard focus target, which routes
    /// ⌘C and the standard font-size commands to the table instead of the
    /// editor. Upstream gets this from the responder chain for free; here the
    /// panel's focus listeners keep it current.
    find_results_focused: bool,
    /// The sidebar's *Folder Find* pane. It owns its own query, options and
    /// results, because none of them belong to a document.
    folder_find: Entity<FolderFindPane>,
    /// The sidebar's *File Browser* pane. Like [`Self::folder_find`], it owns
    /// its state — the loaded folder tree, the filter and the selection — and
    /// drives its background reads itself; the workspace only gives it a
    /// place in the sidebar and answers its requests to open files.
    file_browser: Entity<FileBrowserPane>,
    status: Option<Status>,
    /// Set while a document is being loaded, so the change handler does not
    /// mark it dirty.
    loading: bool,
    /// Prevent multiple external-change alerts from being presented at once.
    external_update_alert_pending: Option<DocumentId>,
    settings_window: Option<AnyWindowHandle>,
    /// The settings window's view, for the commands that act on the window
    /// rather than on the document: *Edit Snippets…* asks for a pane and
    /// *Customize Encodings List…* asks the Format pane to present its sheet.
    ///
    /// Weak, because the window owns the view. The handle above says whether
    /// the window is still up; this says whether there is still something to
    /// talk to, and the two are cleared together.
    settings_view: Option<WeakEntity<SettingsWindow>>,
    about_window: Option<AnyWindowHandle>,
    /// The Donation panel, while it is up.
    donation_window: Option<AnyWindowHandle>,
    /// The console, while it is up. Its log outlives the window — the window is
    /// only the view — so closing it and running `Show Console` again brings the
    /// same entries back.
    console_window: Option<AnyWindowHandle>,
    /// The bracket pair the caret was last next to, so a caret that slides
    /// along the same pair does not restart the flash on every key.
    matching_bracket: Option<std::ops::Range<usize>>,
    /// The selection the pair was worked out for. The editor notifies on every
    /// repaint — the caret's blink included — and a repaint that did not move
    /// the caret cannot change the answer.
    matching_bracket_selection: Option<std::ops::Range<usize>>,
    /// The Quick Actions bar, while it is up. It is a panel over this window
    /// rather than part of it, so it is tracked the way the settings window is.
    quick_actions_window: Option<AnyWindowHandle>,
    /// The *Customize Toolbar* palette, while it is open.
    ///
    /// It is an overlay the workspace draws over the window, not a dialog, so
    /// that the real toolbar underneath stays visible and live — the palette's
    /// whole gesture is dragging items between the grid and that toolbar. See
    /// [`Workspace::customize_toolbar`].
    toolbar_sheet: Option<Entity<ToolbarSheet>>,
    /// The colour the *Edit Color Code* panel opens on when the caret is not on
    /// a colour code.
    ///
    /// CotEditor keeps this in the shared `NSColorPanel`, which survives for the
    /// length of a session; SubText has no shared panel, so the workspace holds
    /// the last colour inserted instead. Like upstream's, it is not persisted.
    last_color_code_color: colorcode::Color,
    /// The Outline inspector's tree. See [`OutlineSource`] for why it is held
    /// rather than built while rendering.
    outline_tree: Entity<TreeState>,
    /// The Outline inspector's filter field, in CotEditor's bottom-of-pane slot.
    outline_filter: Entity<InputState>,
    /// The tree's nodes, as the last refresh left them.
    outline_nodes: Vec<FilteredNode>,
    /// What that tree was built from, so a stale one can be noticed.
    outline_built_from: Option<OutlineSource>,
    /// The flat entries behind `outline_nodes`, kept so that moving the caret
    /// can find the row it sits in without re-parsing the document.
    outline_entries: Vec<OutlineEntry>,
    /// Per-row drawing data, keyed by entry id: the tree hands its renderer an
    /// id and a label, and nothing else.
    outline_rows: Rc<HashMap<String, OutlineRow>>,
    /// The ids the user has opened. The tree owns the expansion state of the
    /// items it was handed, but every refresh hands it fresh ones, so the set is
    /// mirrored here and re-applied.
    outline_expanded: HashSet<String>,
    /// The ids of the tree the last refresh built, for the "which ids are new"
    /// comparison that decides what opens by itself.
    outline_ids: Vec<String>,
    /// The entry the caret sits in, so that a caret move can be noticed.
    outline_selected: Option<String>,
    /// Set while a refresh is queued, so that a frame which runs before the
    /// queue drains does not queue a second one.
    outline_refresh_queued: Cell<bool>,
    /// Kept alive for as long as the workspace lives: dropping a subscription
    /// unsubscribes, and the tree's expansion state is mirrored through this
    /// one.
    _outline_expansion: Subscription,
    /// The tree's row-selection observer.
    _outline_selection: Subscription,
    /// The filter field's `Change` subscription.
    _outline_filter_changes: Subscription,
    /// What the menu bar was last built from.
    ///
    /// The bar is application-wide, and four of its submenus are filled in from
    /// the document in front — the snippets, the line endings, the syntax and the
    /// encoding, each with the setting in force checked. CotEditor's
    /// `SnippetManager` watches `currentSyntaxName` for the same reason; this is
    /// what tells the workspace the watch has something to do.
    menus_built_for: Option<menus::MenuSignature>,
    /// The user's scripts, as the last menu rebuild read them.
    ///
    /// Held rather than read on demand because a command names a script by its
    /// path, and the path has to be resolved against the same list the item was
    /// built from — a script deleted between the two should report that it is
    /// gone rather than run a neighbour that happens to sort next to it.
    scripts: Vec<ScriptItem>,
    /// Which of the Document inspector's four sections are open.
    ///
    /// Upstream keeps one `@State private var isExpanded = true` per section,
    /// so all four start open and a collapse is forgotten when the view is
    /// recreated — that is, per document window. The workspace is the closest
    /// thing SubText has to a document window, and the state has to live
    /// *somewhere*: the accordion rebuilds its own state on every frame, and
    /// the inspector redraws on every keystroke.
    inspector_sections: [bool; INSPECTOR_SECTION_COUNT],
    /// The Inspect Character popover, while it is up: the selection it was
    /// opened for, and what that selection is.
    ///
    /// Held together so the surface cannot outlive its subject — the popover is
    /// only drawn while the selection is still the one it describes.
    inspect_character: Option<(Range<usize>, charinfo::CharacterReport)>,
    /// The speech in progress, if any. CotEditor keeps this on the text view;
    /// here it is one engine per window, because the command is per document.
    speech: Box<dyn crate::speech::SpeechEngine>,
    /// The document whose text is being read, so a switch of tabs stops it.
    speaking_document: Option<DocumentId>,
    /// The sharing services the last *File ▸ Share* found, so the follow-up
    /// command can run the one the reader picked without querying the system
    /// twice.
    sharing_services: Vec<crate::sharing::SharingService>,

    /// The dictionary *Replace Text* uses in the UI tests, which must not read
    /// or write the developer's own Text Replacement list.
    #[cfg(feature = "ui-tests")]
    text_replacements_override: Option<Vec<textops::TextReplacement>>,
    unicode_input: Option<UnicodeInput>,
    /// Which column the *Incompatible Characters* table is sorted by.
    ///
    /// `None` is upstream's initial `sortOrder = []`: the list arrives in
    /// document order and stays there until a header is clicked.
    warnings_sort: Option<(WarningColumn, bool)>,
    /// The same for the *Inconsistent Line Endings* table.
    ///
    /// Separate because upstream's two tables own separate `@State`
    /// `sortOrder`s — sorting one must not reorder the other.
    line_endings_sort: Option<(WarningColumn, bool)>,
    /// The row of the warnings tables that was last clicked, so it can stay
    /// highlighted the way a selected table row does upstream.
    warnings_selected: Option<Range<usize>>,
    /// Whether each Block row of that popover is showing the name the interface
    /// uses rather than the one `Blocks.txt` gives.
    ///
    /// One per row, because upstream keeps `isBlockNameLocalized` as `@State`
    /// inside `ScalarDetailView`, so every row remembers its own.
    inspect_block_localized: Vec<bool>,
    /// Which of the popover's per-scalar rows are open.
    inspect_scalar_open: Vec<bool>,
    /// The advanced counter's options panel, while it is up.
    ///
    /// Built once when the sheet opens and kept afterwards: the running
    /// counter's gear shows the same entity, because a second one would be a
    /// second set of selects to keep in step with the settings.
    count_options: Option<Entity<CountOptionsView>>,
    /// Whether the counter is running, which is what shows the capsule.
    count_running: bool,
    /// Whether the capsule's gear popover is open.
    count_options_open: bool,
    /// The **Find & Replace** panel's window, while it is up.
    ///
    /// Weak in the same way the settings window is: the window owns the view,
    /// and this only says whether the window is still there.
    find_window: Option<AnyWindowHandle>,
    /// The document window the panel belongs to.
    ///
    /// A command that edits the buffer has to be deferred onto the window that
    /// owns the editor, and the panel is a window of its own — so it asks for
    /// this handle rather than using its own.
    find_window_owner: Option<AnyWindowHandle>,
    /// The word completion popup, while it is up.
    completion: Option<Completion>,
    /// The pending automatic-completion timer, while one is running.
    ///
    /// Upstream holds a `Debouncer` that is rescheduled by every keystroke and
    /// cancelled when the list is accepted or dismissed. A `Task` dropped is a
    /// task cancelled, so replacing this is the same gesture.
    completion_auto: Option<gpui_kit::Task<()>>,
    /// Which find indicator is up.
    ///
    /// Each flash bumps this, and the timer that clears the decoration only
    /// acts if it still owns the current number — so a second find inside the
    /// first one's lifetime does not have its mark wiped by the older timer.
    find_indicator: u64,
    /// The pending incremental-search timer, while one is running.
    ///
    /// Upstream cancels and restarts its `findTask` on every keystroke in the
    /// find field; a `Task` dropped is a task cancelled.
    incremental_auto: Option<gpui_kit::Task<()>>,
    /// The pending autosave-in-place timer, while one is running.
    autosave_task: Option<gpui_kit::Task<()>>,
    /// The pending *highlight instances of selected text* timer.
    ///
    /// Replacing it cancels the previous timer, like the find debouncer.
    instance_task: Option<gpui_kit::Task<()>>,
    /// The selection the pending/applied instance highlight was asked for.
    instance_selection: Option<Range<usize>>,
    /// A generation so a superseded timer does not paint a stale selection.
    instance_generation: u64,
    /// The ranges currently painted by the instance highlight, so clearing is
    /// skipped when there is nothing to clear.
    instance_ranges: Vec<Range<usize>>,
    /// The incompatible-character scan, memoised.
    ///
    /// The scan is a codec round trip per chunk, so it cannot run on every
    /// frame; the key is the buffer's hash and the encoding, and the answer is
    /// thrown away when either moves. A memo rather than state: nothing outside
    /// the pane reads it, and recomputing it does not change what is drawn.
    incompatible_cache:
        std::cell::RefCell<Option<(u64, TextEncoding, Vec<subtext_core::IncompatibleCharacter>)>>,
    /// How far the counting capsule has been dragged from its corner, in
    /// pixels: `(right, down)` — the two edges it is anchored to.
    ///
    /// Upstream's `DraggableHostingView` lets the reader put the capsule
    /// anywhere over the text; this is that position, measured from the corner
    /// it starts in rather than from the window, so a resize does not move it.
    count_capsule_offset: (f32, f32),
    /// The pointer's last position while the capsule is being dragged.
    ///
    /// Drag deltas come from comparing successive window positions, which keeps
    /// the arithmetic in one frame: the capsule's own coordinates are relative
    /// to the editor area.
    count_capsule_drag: Option<(f32, f32)>,
    /// Whether the menu bar was last built with an empty selection.
    ///
    /// The bar is a tree that is set once, so the `Straighten Quotes` item is
    /// built already greyed or already live. This is what notices the flip —
    /// and it is compared on every edit, which is a boolean, rather than
    /// rebuilding the bar (and re-reading the script folder) on every keystroke.
    /// The editor conditions the menu bar was last built with.
    ///
    /// The bar is a tree that is set once, so `Straighten Quotes` and the two
    /// outline items are built already greyed or already live. This is what
    /// notices a flip — compared on every edit, which is three booleans, rather
    /// than rebuilding the bar (and re-reading the script folder) on every
    /// keystroke. One value rather than three fields: they describe the same
    /// caret, so they are read, written and compared together.
    /// Bumped every time the outline's input changes: an edit, a syntax swap.
    outline_generation: u64,
    menu_gates: menus::MenuGates,
    /// Watches for the find panel closing.
    ///
    /// The panel is a window of its own and reports nothing on the way out, but
    /// its incremental-search marks live on in the document — upstream drops
    /// them in `unhighlight(nil)`, which the panel's close triggers. Watching
    /// window closes is the equivalent seam here.
    _find_panel_closed: Option<Subscription>,
    /// Watches for this window coming to the front.
    ///
    /// The menu bar is application-wide, so whichever document window is in
    /// front is the one whose menu state the bar has to show.
    _window_activation: Option<Subscription>,
    /// The column a run of *Select Column Up/Down* is growing.
    ///
    /// `EditorState` exposes only the active selection, not the whole set, so
    /// the run has to remember which lines it has already reached. Cleared by
    /// an edit and ignored once the caret no longer sits on one of its ends.
    column_walk: Option<ColumnWalk>,
    /// Watches this window's size, so the next one opens at the same size.
    ///
    /// Upstream autosaves the frame under "Document"; this is the same
    /// observation point, `windowDidResize`.
    _window_bounds: Option<Subscription>,
    /// Whether a debounced write of the window size is already scheduled.
    window_size_save_pending: bool,
    /// The window this workspace is the root view of.
    ///
    /// Kept because a workspace can be reached from another window — the
    /// settings window edits it through a weak handle — and there is no
    /// reliable way to ask GPUI which window an entity belongs to at that
    /// moment: `WeakEntity::update_in` answers with the last window that
    /// *read* the entity, which is the window doing the asking, and that
    /// window is on the update stack while its event handler runs, so the
    /// update is refused. See [`Workspace::window_handle`].
    window_handle: AnyWindowHandle,
    /// The editor opacity this window is actually painting at.
    ///
    /// Settings hold what the slider says; this is what the page, the editor
    /// and the bars were last built for. The two differ only between a slider
    /// drag and the frame that follows it, but the value is kept rather than
    /// read from `settings` in `render` because the component theme — which is
    /// application-wide — is re-projected whenever it changes, and the panes
    /// have to be rebuilt from the same number.
    applied_window_alpha: f32,
}

/// The visual rows a *Select Column Up* / *Select Column Down* run walks.
///
/// CotEditor asks its layout manager for the row above or below the caret, so
/// the walk follows *what is on screen*: a soft-wrapped line is several rows,
/// a folded region is one, and a caret that steps off the end of a wrap lands
/// on the next painted row rather than on the next logical line. SubText reads
/// the same rows from the editor's display map, asking it only about the rows
/// the step touches — a document's row count says nothing about how many of
/// them a single key press needs.
enum VisualRows<'a> {
    /// The rows the editor paints, queried on demand.
    Painted(&'a DisplayMap),
    /// Rows given as byte ranges, one per row: the pre-layout fallback, and
    /// what the walk's tests build by hand.
    Spans(Vec<std::ops::Range<usize>>),
}

impl<'a> VisualRows<'a> {
    /// The rows the display map paints, or one row per logical line when it has
    /// not laid the text out yet (its row count is zero before the first frame).
    fn new(map: &'a DisplayMap, text: &str) -> Self {
        if map.display_row_count() == 0 {
            Self::logical_lines(text)
        } else {
            Self::Painted(map)
        }
    }

    /// The rows of unwrapped, unfolded text: one per logical line.
    fn logical_lines(text: &str) -> Self {
        let mut spans = Vec::new();
        let mut start = 0;
        for (index, ch) in text.char_indices() {
            if ch == '\n' {
                spans.push(start..index);
                start = index + 1;
            }
        }
        spans.push(start..text.len());
        Self::Spans(spans)
    }

    /// How many rows the text is painted on.
    #[cfg(test)]
    fn len(&self) -> usize {
        match self {
            Self::Painted(map) => map.display_row_count(),
            Self::Spans(spans) => spans.len(),
        }
    }

    /// The row `offset` is drawn on.
    ///
    /// The display map answers this through both soft wrapping and folding, and
    /// resolves an offset inside a folded region to the fold's visible row.
    fn row_of(&self, text: &str, offset: usize) -> usize {
        let offset = offset.min(text.len());
        match self {
            Self::Painted(map) => map.offset_to_display_row(offset, false),
            Self::Spans(spans) => spans
                .iter()
                .rposition(|span| span.start <= offset)
                .unwrap_or(0),
        }
    }

    /// The byte range row `row` covers, top to bottom.
    ///
    /// A row's range stops at the first newline inside it, so the row of a
    /// folded region covers the fold's first line — the only text it paints —
    /// and the column arithmetic never lands inside a hidden line.
    fn span(&self, text: &str, row: usize) -> Option<std::ops::Range<usize>> {
        let span = match self {
            Self::Painted(map) => {
                let count = map.display_row_count();
                if row >= count {
                    return None;
                }
                let start = map.display_row_column_to_offset(row, 0).min(text.len());
                let end = if row + 1 < count {
                    map.display_row_column_to_offset(row + 1, 0).min(text.len())
                } else {
                    text.len()
                };
                start..end.max(start)
            }
            Self::Spans(spans) => spans.get(row)?.clone(),
        };
        let start = span.start.min(text.len());
        let end = span.end.min(text.len()).max(start);
        let end = text[start..end]
            .find('\n')
            .map_or(end, |index| start + index);
        Some(start..end)
    }
}

/// One run of *Select Column Up* / *Select Column Down*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ColumnWalk {
    /// The document the run belongs to.
    document: DocumentId,
    /// Display column from the start of the visual row: tabs expanded to the
    /// document's tab width, East Asian wide characters counted as two.
    ///
    /// Counting what the editor paints is what upstream gets by asking for a
    /// glyph column; counting characters lined carets up only on text with a
    /// single character width.
    column: usize,
    /// Zero-based indices of the visual rows holding the topmost and
    /// bottommost carets.
    top: usize,
    bottom: usize,
    /// Byte offsets of those two carets, used to notice a caret the user moved.
    top_offset: usize,
    bottom_offset: usize,
}

/// The caret one step of *Select Column Up/Down* adds.
///
/// The step walks `rows` — the editor's painted rows — and keeps the display
/// column, so a caret that steps down a wrapped paragraph stays under the one
/// above it, and a caret that steps off the end of a wrapped line lands on the
/// continuation row instead of skipping to the next paragraph. See §22.54.
fn column_target(
    text: &str,
    rows: &VisualRows,
    walk: ColumnWalk,
    tab_width: usize,
    up: bool,
) -> Option<(usize, ColumnWalk)> {
    let target = if up {
        walk.top.checked_sub(1)?
    } else {
        walk.bottom + 1
    };
    let span = rows.span(text, target)?;
    let start = span.start;
    let end = span.end;
    // A shorter row takes the caret at its end, which is what upstream's
    // line-fragment placement does.
    let offset =
        start + textops::offset_for_display_column(&text[start..end], walk.column, tab_width);

    let mut walk = walk;
    if up {
        walk.top = target;
        walk.top_offset = offset;
    } else {
        walk.bottom = target;
        walk.bottom_offset = offset;
    }
    Some((offset, walk))
}

impl Workspace {
    /// A workspace holding one empty, untitled document.
    pub fn new(
        syntaxes: SyntaxManager,
        themes: ThemeManager,
        settings: Settings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::build(syntaxes, themes, settings, window, cx);
        this.new_document(window, cx);
        this
    }

    /// A workspace for the files named on the command line.
    ///
    /// Opening them without first creating the starter document is what keeps
    /// `subtext notes.txt` to one tab. CotEditor reaches the same end through
    /// `transientDocument`, which it drops as soon as a real file is opened;
    /// here the starter is simply never made.
    pub fn new_with_paths(
        syntaxes: SyntaxManager,
        themes: ThemeManager,
        settings: Settings,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::build(syntaxes, themes, settings, window, cx);
        if paths.is_empty() {
            // CotEditor's *On startup, when nothing else is open* option. A
            // zero-document window is a real window: the editor area draws an
            // empty page and the menus disable what needs a document.
            match this.settings.general.no_document_on_launch_option {
                NoDocumentOnLaunchOption::CreateNewDocument => this.new_document(window, cx),
                NoDocumentOnLaunchOption::ShowOpenDialog | NoDocumentOnLaunchOption::DoNothing => {}
            }
        } else {
            this.open_paths(paths, window, cx);
            // A path that cannot be read is reported in the status bar and
            // leaves no document behind. Without this the launch would produce
            // an empty window, which neither the menu state nor the editor
            // pane is built to show; CotEditor falls back to an untitled
            // document in the same situation.
            if this.documents.is_empty() {
                this.new_document(window, cx);
            }
        }
        #[cfg(target_os = "macos")]
        this.install_scripting_sink(cx);
        this
    }

    /// Point the Apple event door at this workspace.
    ///
    /// A script's command arrives on the main thread, outside any GPUI callback,
    /// so the request is queued onto the workspace rather than dispatched inside
    /// the handler: `dispatch` needs a `Window`, and the handler has none. The
    /// queued request is answered on the next frame, which is where a menu click
    /// would have run it too.
    #[cfg(target_os = "macos")]
    fn install_scripting_sink(&mut self, cx: &mut Context<Self>) {
        // The handler runs on the main thread but outside any GPUI callback, so it
        // cannot borrow an `App`. `AsyncApp` can: the closure hands the request to
        // a task, which runs on the next tick with the app available.
        let handle = cx.to_async();
        let weak = cx.entity().downgrade();
        crate::apple_events::set_sink(Box::new(move |request| {
            let handle = handle.clone();
            let weak = weak.clone();
            handle.update(|app| {
                // `dispatch` needs a window; a scripting command acts on the
                // front one, which is what a menu click would use.
                let Some(window) = app.active_window() else {
                    return;
                };
                let _ = window.update(app, |_, window, cx| {
                    let _ = weak.update(cx, |workspace, cx| {
                        workspace.dispatch(&request.command, window, cx);
                    });
                });
            });
        }));
    }

    fn build(
        syntaxes: SyntaxManager,
        themes: ThemeManager,
        mut settings: Settings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // A settings file can name a toolbar item this build does not have, or
        // omit one AppKit treats as immovable. Normalizing once here means
        // every frame can trust the list rather than re-checking it.
        settings.toolbar_items = ToolbarItemId::sanitize(&settings.toolbar_items);
        highlighter::set_auto_link_detection(settings.edit.auto_link_detection);

        let theme = settings
            .theme
            .as_deref()
            .and_then(|name| themes.by_name(name))
            .cloned()
            .unwrap_or_else(|| themes.default_theme().clone());

        let find_query =
            cx.new(|cx| InputState::new(window, cx).placeholder(localization::t("Find")));
        // Typing in the find field searches as it goes — upstream's
        // `findSearchesIncrementally`, default on. The search leaves the
        // *Find All* table alone; it only updates the match state.
        let find_query_changes =
            cx.subscribe(&find_query, |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.incremental_search(cx);
                }
            });
        // Upstream's second placeholder is *Replace with*, not *Replace* — it is
        // a prepositional phrase there, and the panel's window title already
        // says which command this is.
        let find_replacement =
            cx.new(|cx| InputState::new(window, cx).placeholder(localization::t("Replace with")));

        // The pane reads its switches out of the settings at construction and
        // writes them back as they change, so it is built from the same
        // `Settings` this workspace is about to take ownership of.
        let folder_find = {
            let workspace = cx.entity().downgrade();
            cx.new(|cx| FolderFindPane::new(workspace, &settings, window, cx))
        };

        // The File Browser is built the same way: it reads the folder from
        // the workspace through its weak handle and asks the workspace to
        // open files, so it is constructed from the same `Settings` before
        // they move into the struct below.
        let file_browser = {
            let workspace = cx.entity().downgrade();
            cx.new(|cx| FileBrowserPane::new(workspace, &settings, window, cx))
        };

        // The Outline inspector's tree and its filter field. Both need wiring
        // before they are stored, so they are created here rather than inline.
        let outline_tree = cx.new(|cx| TreeState::new(cx).items(Vec::<TreeItem>::new()));
        let outline_filter =
            cx.new(|cx| InputState::new(window, cx).placeholder(localization::t("Filter")));

        // Opening and closing a row is the tree's own business — it keeps the
        // state on the item it was handed — but a refresh hands it fresh items,
        // so the state has to be mirrored into the workspace and re-applied.
        let outline_expansion = cx.subscribe(
            &outline_tree,
            |this: &mut Self, _tree, event: &TreeEvent, _cx| match event {
                TreeEvent::Expanded(id) => {
                    this.outline_expanded.insert(id.to_string());
                }
                TreeEvent::Collapsed(id) => {
                    this.outline_expanded.remove(id.as_ref());
                }
            },
        );

        // Selecting a row in the tree — by click or by arrow key — is what
        // moves the caret, which is CotEditor's `selectItem(id:)`. `observe_in`
        // rather than `observe` because the row has to be *centred*, and that
        // needs the window: see `on_outline_row_selected`.
        let outline_selection = cx.observe_in(
            &outline_tree,
            window,
            |this: &mut Self, tree, window, cx| {
                this.on_outline_row_selected(tree, window, cx);
            },
        );

        // Typing in the filter changes nothing but the filter, and the refresh
        // that follows is what notices it; the repaint has to be asked for.
        let outline_filter_changes = cx.subscribe_in(
            &outline_filter,
            window,
            |_this: &mut Self, _input, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            },
        );

        // The opacity the window opens at. Read before `settings` moves into
        // the struct below, and put into force now: the first frame is drawn
        // before `apply_settings` ever runs, and an opaque frame of a
        // translucent window is a flash of white.
        let applied_window_alpha =
            crate::settings::clamp_window_alpha(settings.appearance.window_alpha);
        window.set_background_appearance(Self::window_appearance(applied_window_alpha));
        // The root surface is the layer the component library fills with the
        // opaque page colour, so at any alpha below 1 it has to be told the
        // translucent paper instead. The root entity does not exist yet —
        // `open_window` builds it after this constructor returns — so the
        // change waits for the next effect pass, which still runs before the
        // first frame is presented.
        window.defer(cx, move |window, cx| {
            Self::apply_root_paper(window, applied_window_alpha, cx);
        });
        let window_handle = window.window_handle();

        let mut this = Self {
            settings,
            syntaxes,
            themes,
            theme,
            documents: Vec::new(),
            active: 0,
            next_document_id: 1,
            find: FindState::default(),
            find_query,
            _find_query_changes: find_query_changes,
            find_replacement,
            find_selected_ranges: Vec::new(),
            find_selection_anchor: None,
            find_results_focused: false,
            folder_find,
            file_browser,
            status: None,
            loading: false,
            external_update_alert_pending: None,
            settings_window: None,
            settings_view: None,
            about_window: None,
            donation_window: None,
            console_window: None,
            matching_bracket: None,
            matching_bracket_selection: None,
            quick_actions_window: None,
            toolbar_sheet: None,
            last_color_code_color: colorcode::Color::BLACK,
            outline_tree,
            outline_filter,
            outline_nodes: Vec::new(),
            outline_built_from: None,
            outline_entries: Vec::new(),
            outline_rows: Rc::new(HashMap::new()),
            outline_expanded: HashSet::new(),
            outline_ids: Vec::new(),
            outline_selected: None,
            outline_refresh_queued: Cell::new(false),
            _outline_expansion: outline_expansion,
            _outline_selection: outline_selection,
            _outline_filter_changes: outline_filter_changes,
            menus_built_for: None,
            scripts: Vec::new(),
            inspector_sections: [true; INSPECTOR_SECTION_COUNT],
            inspect_character: None,
            speech: Box::new(crate::speech::SystemSpeech::new()),
            speaking_document: None,
            #[cfg(feature = "ui-tests")]
            text_replacements_override: None,
            sharing_services: Vec::new(),
            unicode_input: None,
            warnings_sort: None,
            line_endings_sort: None,
            warnings_selected: None,
            inspect_block_localized: Vec::new(),
            inspect_scalar_open: Vec::new(),
            count_options: None,
            count_running: false,
            count_options_open: false,
            find_window: None,
            find_window_owner: None,
            completion: None,
            completion_auto: None,
            find_indicator: 0,
            incremental_auto: None,
            autosave_task: None,
            instance_task: None,
            instance_selection: None,
            instance_generation: 0,
            instance_ranges: Vec::new(),
            incompatible_cache: std::cell::RefCell::new(None),
            outline_generation: 0,
            menu_gates: menus::MenuGates {
                has_document: false,
                selection_empty: true,
                ..Default::default()
            },
            count_capsule_offset: (0., 0.),
            count_capsule_drag: None,
            _find_panel_closed: None,
            _window_activation: None,
            column_walk: None,
            _window_bounds: None,
            window_size_save_pending: false,
            applied_window_alpha,
            window_handle,
        };
        // The incremental search's grey marks belong to the panel's lifetime,
        // not to the document's.
        let weak = cx.entity().downgrade();
        this._find_panel_closed = Some(cx.on_window_closed(move |cx, id| {
            weak.update(cx, |workspace, cx| {
                if workspace
                    .find_window
                    .is_some_and(|handle| handle.window_id() == id)
                {
                    workspace.find_window = None;
                    workspace.clear_editor_marks(cx);
                }
            })
            .ok();
        }));
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(SCRIPT_POLL).await;
                // Once the window is gone the entity is gone with it, and there
                // is nothing left to keep in step.
                let result = cx.update(|window, cx| {
                    this.update(cx, |workspace, cx| {
                        workspace.refresh_menus(cx);
                        workspace.poll_external_file_changes(window, cx);
                    })
                });
                if !matches!(result, Ok(Ok(()))) {
                    break;
                }
            }
        })
        .detach();

        // The menu bar belongs to the application, not to a window, so a
        // window that comes to the front has to install its own version of it:
        // the documents, the caret state and the theme the bar reports are the
        // front window's. Clear the cached signature first — another window
        // may have built the bar since this one did.
        let workspace = cx.entity().downgrade();
        this._window_activation = Some(cx.observe_window_activation(
            window,
            move |this, window, cx| {
                if window.is_window_active() {
                    crate::bridge::note_front(workspace.entity_id(), cx);
                    this.menus_built_for = None;
                    this.refresh_menus(cx);
                }
            },
        ));

        // CotEditor autosaves a document window's frame under the name
        // "Document" (`windowFrameAutosaveName`) and reopens the next window at
        // the last size. GPUI has no frame autosave, so the size is recorded
        // here — the same moment upstream's `windowDidResize` fires — and
        // folded back in by [`resize_window_to_saved_size`] when a window
        // opens.
        this._window_bounds = Some(cx.observe_window_bounds(window, |this, window, cx| {
            this.remember_window_size(window, cx);
        }));

        this.start_rmate(window, cx);
        this
    }

    /// Record this window's size as the one the next document window opens at.
    ///
    /// Full screen and zoom are not sizes to bring back: upstream's frame
    /// autosave likewise only covers the windowed frame, and `windowWidth` in
    /// the Window pane means the windowed width.
    fn remember_window_size(&mut self, window: &Window, cx: &mut Context<Self>) {
        if window.is_fullscreen() || window.is_simple_fullscreen() {
            return;
        }
        let size = window.viewport_size();
        let size = [f32::from(size.width), f32::from(size.height)];
        // A window that has not been laid out yet reports nothing usable, and
        // an unlaid-out 0 × 0 would otherwise become the size of every window
        // opened after it.
        if size[0] <= 0. || size[1] <= 0. || self.settings.document_window_size == Some(size) {
            return;
        }
        self.settings.document_window_size = Some(size);
        self.save_window_size_when_settled(cx);
    }

    /// Write the settings once the window has stopped being resized.
    ///
    /// The timer is started by the first change and not restarted by the rest,
    /// so a drag writes one file, a quarter of a second after it ends.
    fn save_window_size_when_settled(&mut self, cx: &mut Context<Self>) {
        if self.window_size_save_pending {
            return;
        }
        self.window_size_save_pending = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(WINDOW_SIZE_SETTLE).await;
            let _ = this.update(cx, |this, _cx| {
                this.window_size_save_pending = false;
                if let Err(error) = this.settings.save() {
                    log::warn!("could not save the window size: {error}");
                }
            });
        })
        .detach();
    }

    // ---- document management --------------------------------------------

    fn new_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let document = Document::untitled(
            self.settings.default_file_encoding(),
            self.settings.default_line_ending,
        );
        let syntax_name = self
            .settings
            .default_syntax
            .clone()
            .unwrap_or_else(|| self.syntaxes.plain_text().name.clone());
        self.push_document(document, syntax_name, window, cx);
    }

    /// Open a fresh, empty document beside the current one.
    pub fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_document(window, cx);
        self.set_status(localization::t("New document"), cx);
    }

    /// Open an empty document in a window of its own.
    ///
    /// CotEditor's `newDocument:` and `newDocumentAsWindow:` both hand the new
    /// document a window controller of its own; the second only forces the
    /// tabbing preference to manual first. SubText has no system tab bar to
    /// force, so the two commands land here, and *File ▸ New Tab* is the one
    /// that adds to the current window.
    pub fn open_new_window(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        // The new window needs the same syntax list and themes as this one,
        // and the settings as they stand rather than as they were at launch.
        let syntaxes = self.syntaxes.clone();
        let themes = self.themes.clone();
        let settings = self.settings.clone();
        let saved_size = settings.window;
        let last_size = settings.document_window_size;
        // The new window opens at the opacity the settings name, so its very
        // first frame is already the right one.
        let background = Self::window_appearance(self.applied_window_alpha);

        let opened = gpui_kit::open_window(
            WindowOptions {
                window_min_size: Some(document_window_min_size()),
                window_background: background,
                ..Default::default()
            },
            cx,
            move |window, cx| {
                let workspace = cx.new(|cx| Workspace::new(syntaxes, themes, settings, window, cx));
                crate::bridge::register(workspace.downgrade(), window.window_handle(), cx);
                workspace
            },
        );

        match opened {
            Ok((handle, _)) => {
                let _ = handle.update(cx, |_, window, _| {
                    resize_window_to_saved_size(window, &saved_size, last_size);
                    window.activate_window();
                });
            }
            Err(error) => self.notice(
                localization::tf("Could not open a window: {}", &[&error]),
                cx,
            ),
        }
    }

    /// Open one file in a brand-new window, for *Open documents in tabs: Never*.
    fn open_path_in_new_window(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let syntaxes = self.syntaxes.clone();
        let themes = self.themes.clone();
        let settings = self.settings.clone();
        let saved_size = settings.window;
        let last_size = settings.document_window_size;
        let background = Self::window_appearance(self.applied_window_alpha);

        let opened = gpui_kit::open_window(
            WindowOptions {
                window_min_size: Some(document_window_min_size()),
                window_background: background,
                ..Default::default()
            },
            cx,
            move |window, cx| {
                let workspace = cx.new(|cx| {
                    Workspace::new_with_paths(
                        syntaxes,
                        themes,
                        settings,
                        vec![path.clone()],
                        window,
                        cx,
                    )
                });
                crate::bridge::register(workspace.downgrade(), window.window_handle(), cx);
                workspace
            },
        );

        match opened {
            Ok((handle, _)) => {
                let _ = handle.update(cx, |_, window, _| {
                    resize_window_to_saved_size(window, &saved_size, last_size);
                    window.activate_window();
                });
            }
            Err(error) => self.notice(
                localization::tf("Could not open a window: {}", &[&error]),
                cx,
            ),
        }
    }

    /// Open a new document already holding `text`, in `syntax_name`.
    ///
    /// Used by the one command that creates a document with something in it —
    /// `Help ▸ Create Issue Report`, whose whole point is that the template and
    /// the environment are already written. The document is dirty, because
    /// closing it without saving throws the text away.
    fn new_document_with(
        &mut self,
        text: &str,
        syntax_name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut document = Document::untitled(
            self.settings.default_file_encoding(),
            self.settings.default_line_ending,
        );
        document.set_text(text.to_string(), true);
        self.push_document(document, syntax_name.to_string(), window, cx);
    }

    /// `Edit ▸ Copy as Rich Text` — the selection with its syntax colours.
    ///
    /// Upstream's `copyWithStyle(_:)` builds an `NSAttributedString` from the
    /// selection (plain text plus the colour the highlighter put on each run)
    /// and hands it to `NSPasteboard.writeObjects`, which publishes RTF.
    ///
    /// GPUI's clipboard carries text or an image and has no styled-text entry,
    /// so the RTF is built in `subtext_core::richtext` and put on the pasteboard
    /// through `osascript` — the one call that can write a pasteboard type GPUI
    /// does not model. A platform without `osascript` falls back to plain text
    /// rather than pretending: the status bar says which one happened.
    pub fn copy_as_rich_text(&mut self, cx: &mut Context<Self>) {
        let selection = self.active_selection(cx);
        if selection.is_empty() {
            // Upstream beeps here; a status line says the same thing and is
            // still there a second later.
            self.set_status(localization::t("Select something to copy"), cx);
            return;
        }
        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        let text = document.editor().read(cx).value().to_string();
        if selection.end > text.len() {
            return;
        }
        let syntax_name = document.syntax.clone();

        // The colours come from the same two pieces the editor paints with: the
        // bundle's rules (or its tree-sitter query) and the theme resolver.
        let runs = match self.syntaxes.by_name(&syntax_name) {
            Some(syntax) => {
                let mut highlighter = crate::highlighter::CotHighlighter::new(syntax);
                highlighter.rehighlight_text(&text);
                let resolver = crate::highlighter::CotStyleResolver::new(&self.theme);
                highlighter.styled_runs(&selection, &resolver)
            }
            None => Vec::new(),
        };

        // A byte the highlighter said nothing about keeps the document's own
        // text colour rather than RTF's "automatic", which would come out in
        // whatever the receiving application happens to use.
        let body = rgb_of_theme(self.theme.text_color());
        let mut segments: Vec<subtext_core::richtext::Run<'_>> = Vec::new();
        let mut cursor = selection.start;
        for (range, style) in runs {
            if range.start > cursor {
                segments.push(subtext_core::richtext::Run {
                    text: &text[cursor..range.start],
                    color: Some(body),
                });
            }
            segments.push(subtext_core::richtext::Run {
                text: &text[range.clone()],
                color: Some(style.color.map(rgb_of).unwrap_or(body)),
            });
            cursor = range.end;
        }
        if cursor < selection.end {
            segments.push(subtext_core::richtext::Run {
                text: &text[cursor..selection.end],
                color: Some(body),
            });
        }

        // The font the window is drawn with, at the Appearance pane's own size:
        // upstream's magnification is a view transform, so the attributed
        // string carries the unscaled point size.
        let (font, font_size, _) = self.document_font(document, cx);
        let rtf = subtext_core::richtext::rtf(&segments, &font, font_size);
        // Only the macOS writer reads the RTF; other platforms fall back to the
        // plain flavour below, so the variable is unused there.
        #[cfg(not(target_os = "macos"))]
        let _ = &rtf;

        let plain = text[selection].to_string();
        match put_rich_text_on_the_pasteboard(&rtf, &plain, cx) {
            Ok(true) => self.set_status(localization::t("Copied with syntax colours"), cx),
            Ok(false) => self.set_status(
                localization::t("Copied as plain text — no RTF pasteboard here"),
                cx,
            ),
            Err(error) => self.set_status(
                localization::tf("The clipboard refused the text: {}", &[&error]),
                cx,
            ),
        }
    }

    /// `Help ▸ Create Issue Report` — a new Markdown document holding the bug
    /// report template, with this machine's version, system and language
    /// already filled in.
    ///
    /// Upstream's `createBugReport(_:)` does exactly this: it opens an untitled
    /// document with `IssueReport().template` and sets its syntax to Markdown.
    /// The version and the system are the two things a report most often gets
    /// wrong, which is why they are not left to the person writing it.
    pub fn create_bug_report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let environment = subtext_core::issuereport::Environment::detect();
        let template = subtext_core::issuereport::IssueReport::template(&environment);
        self.new_document_with(&template, "Markdown", window, cx);
        self.set_status(
            localization::t("Bug report template created — fill it in and post it"),
            cx,
        );
    }

    fn push_document(
        &mut self,
        document: Document,
        syntax_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = document.text().to_string();
        // Upstream detects the indent style once the editor is set up
        // (`DocumentViewController.viewDidLoad`), after the mode's options
        // were applied, and sets only the text view's tab-expansion flag: the
        // width stays whatever the mode or the Edit pane says.
        let base_indent = self.settings.effective_indentation_for(Some(&syntax_name));
        let indent_override = if self.settings.edit.detects_indent_style {
            textops::detected_indent_style(&text).map(|style| {
                (
                    style == textops::IndentStyle::Space,
                    base_indent.1.clamp(1, 99),
                )
            })
        } else {
            None
        };
        let indent = self.indentation_for(Some(&syntax_name), indent_override);
        let editor = self.new_editor(text, &syntax_name, true, indent, window, cx);
        let pane = self.new_pane(editor, window, cx);

        let id = DocumentId(self.next_document_id);
        self.next_document_id += 1;

        self.documents.push(OpenDocument {
            id,
            document,
            panes: vec![pane],
            active_pane: 0,
            syntax: SharedString::from(syntax_name),
            modified_on_disk: false,
            last_external_revision: None,
            indent_override,
            base_indent: Some(base_indent),
            remote: false,
            remote_control: None,
            editable: true,
            // Filled on the first repaint: `push_document` has just read the
            // text, and counting it there would put a megabyte's worth of work
            // in front of the window appearing.
            counts: None,
            // Likewise: the outline is extracted on the first repaint that asks
            // for it, not while the window is still being put together.
            outline: None,
            outline_pending: false,
            // A new window follows the mode's font type at its natural size.
            font_type: None,
            font_scale: 1.0,
        });
        self.active = self.documents.len() - 1;
        self.refresh_menus(cx);
        // A document that opens without the caret cannot be typed into: the
        // keystrokes go to the window and stop there (§22.36). Every path that
        // makes a document active ends here or at `focus_pane`.
        self.focus_active_editor(window, cx);
        self.apply_overscroll_when_settled(window, cx);
        cx.notify();
    }

    /// Open a file offered by the rmate server as a remote document.
    pub fn open_remote_file(
        &mut self,
        path: String,
        text: String,
        control: Option<crate::rmate::RmateControl>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let decoded = subtext_core::encoding::DecodedFile {
            text,
            encoding: subtext_core::encoding::TextEncoding::UTF8,
            bom: subtext_core::encoding::Bom::None,
            detection: subtext_core::encoding::Detection::Default,
        };
        let document =
            subtext_core::Document::from_decoded(Some(std::path::PathBuf::from(&path)), decoded);
        let syntax = self
            .syntaxes
            .syntax_for_path(std::path::Path::new(&path))
            .name
            .clone();
        self.push_document(document, syntax, window, cx);
        if let Some(document) = self.documents.get_mut(self.active) {
            document.remote = true;
            document.remote_control = control;
        }
        self.set_status(
            localization::tf("Opened remote file via rmate: {}", &[&path]),
            cx,
        );
    }

    /// Start the rmate listener when the Integration pane turns it on, and poll
    /// its channel on the UI thread to open each offered file.
    fn start_rmate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.settings.enables_remote_editing {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        if crate::rmate::start(self.settings.remote_editing_port, tx).is_err() {
            return;
        }
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(200))
                    .await;
                let mut files = Vec::new();
                while let Ok(file) = rx.try_recv() {
                    files.push(file);
                }
                if files.is_empty() {
                    if this.update(cx, |_, _| {}).is_err() {
                        break;
                    }
                    continue;
                }
                let alive = handle
                    .update(cx, |_, window, cx| {
                        this.update(cx, |workspace, cx| {
                            for file in files {
                                workspace.open_remote_file(
                                    file.path,
                                    file.text,
                                    Some(file.control),
                                    window,
                                    cx,
                                );
                            }
                        })
                        .is_ok()
                    })
                    .unwrap_or(false);
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    /// Put the caret in the active document's focused pane.
    ///
    /// Called when a document becomes the one in front — opened, or switched to
    /// — because the editor only takes the keyboard when something asks it to.
    fn focus_active_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Speech belongs to the document it was started for. Every path that
        // makes a document active ends here (or at `focus_pane`), so this is
        // where a tab switch silences the one being left.
        let speaking_elsewhere = self.speaking_document.is_some_and(|id| {
            self.documents.get(self.active).map(|document| document.id) != Some(id)
        });
        if speaking_elsewhere {
            self.stop_speaking(cx);
        }
        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        let pane = document.active_pane;
        self.focus_pane(pane, window, cx);
    }

    /// Push a mode's smart text settings onto one editor pane.
    ///
    /// The quote/dash/period substitutions and smart copy/paste are per-view
    /// state in the text engine, exactly as `NSTextView` keeps them; the mode
    /// pane and the Format menu both flow through here so a pane never runs a
    /// different mode from the one beside it.
    /// Push the window's base writing direction into an editor.
    ///
    /// CotEditor's *Format ▸ Writing Direction* sets `NSTextView.baseWriting-
    /// Direction`, which decides the edge each paragraph starts at regardless of
    /// what its characters read as. gpui-base carries the same idea as
    /// `BaseWritingDirection`; this maps the setting onto it.
    fn apply_writing_direction(
        state: &mut gpui_kit::base::input::EditorState,
        direction: WritingDirection,
        cx: &mut gpui_kit::Context<gpui_kit::base::input::EditorState>,
    ) {
        use gpui_kit::base::input::BaseWritingDirection;
        let direction = match direction {
            WritingDirection::LeftToRight => BaseWritingDirection::LeftToRight,
            WritingDirection::RightToLeft => BaseWritingDirection::RightToLeft,
        };
        state.set_base_writing_direction(direction, cx);
    }

    fn apply_mode_substitutions(
        state: &mut gpui_kit::base::input::EditorState,
        mode: &crate::settings::ModeOptions,
        window: &mut Window,
        cx: &mut gpui_kit::Context<gpui_kit::base::input::EditorState>,
    ) {
        state.set_automatic_quote_substitution(mode.automatic_quote_substitution, window, cx);
        state.set_automatic_dash_substitution(mode.automatic_dash_substitution, window, cx);
        state.set_automatic_period_substitution(mode.automatic_period_substitution, window, cx);
        state.set_smart_insert_delete(mode.smart_insert_delete, window, cx);
    }

    /// Build one editor pane showing `text`.
    ///
    /// Split panes differ only in their buffer, their caret and their scroll
    /// position; everything else — font, size, line numbers, soft wrap,
    /// whitespace, indent guides, syntax and theme — comes from the same
    /// settings, which is why a pane is built from settings rather than
    /// copied from a sibling.
    fn new_editor(
        &self,
        text: String,
        syntax_name: &str,
        editable: bool,
        indent: (bool, usize),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<gpui_kit::base::input::EditorState> {
        // No `set_editor_style` here on purpose. The pane is a component
        // `Editor`, and `Input::render` re-applies the style from the component
        // theme on every frame — a style set on the state is overwritten before
        // it is read. The colours come from `highlighter::project_theme`
        // instead; see the note on it.
        let language = syntax_name.to_string();
        let options = self.settings.editor;
        let mode = *self.settings.mode_for(Some(&language));
        let symbol_balancing = mode.automatic_symbol_balancing;

        cx.new(|cx| {
            let mut state = gpui_kit::base::input::EditorState::new(window, cx);
            if let Some(factory) = highlighter::current_factory() {
                state.set_highlighter_factory(factory, cx);
            }
            state.set_value(text, window, cx);
            state.set_highlighter(language, cx);
            state.set_line_number(options.show_line_numbers, window, cx);
            state.set_soft_wrap(options.wrap_lines, window, cx);
            state.set_show_whitespaces(options.show_invisibles, window, cx);
            state.set_indent_guides(options.show_indent_guides, window, cx);
            state.set_wrapping_indent(Self::wrapping_indent_for(&self.settings), window, cx);
            state.set_tab_size(Self::tab_size(indent), cx);
            state.set_auto_close(symbol_balancing, window, cx);
            Self::apply_mode_substitutions(&mut state, &mode, window, cx);
            Self::apply_writing_direction(&mut state, self.settings.window.writing_direction, cx);
            // CotEditor's *Auto indent*: keep the previous line's indentation
            // when Return is pressed. gpui calls it *smart indent*.
            state.set_smart_indent(self.settings.edit.auto_indent, window, cx);
            state.set_readonly(!editable, cx);
            // Upstream leaves no blank space below the last line unless the
            // Window pane's overscroll rate asks for some. GPUI's `None`
            // default means half a viewport, so the flush default has to be
            // stated — and a rate above zero is applied once the pane has
            // been laid out, because the viewport's row count is not known
            // before then. See `apply_overscroll_when_settled`.
            state = state.scroll_beyond_last_line(Some(0));
            state
        })
    }

    /// The x of the page-guide hairline, in window pixels, or `None` before the
    /// editor has been laid out.
    ///
    /// The caret's own bounds give the text origin once the width of the prefix
    /// before it is removed, which is why the gutter width never has to be
    /// known. The prefix is measured per character in the editor's font, with
    /// tabs advanced to the next tab stop.
    #[doc(hidden)]
    pub fn page_guide_x(
        state: &gpui_kit::base::input::EditorState,
        column: usize,
        tab_width: usize,
        font_family: &str,
        text_size: f32,
        window: &Window,
    ) -> Option<f32> {
        let bounds = state.text_bounds()?;
        // The text starts after the line-number gutter, which the editor now
        // reports (upstream accessor added for exactly this).
        let origin = f32::from(bounds.origin.x) + f32::from(state.line_number_width());

        let text_system = window.text_system();
        let font = Font {
            family: font_family.into(),
            ..Default::default()
        };
        let font_id = text_system.resolve_font(&font);
        let size = px(text_size);
        let space: f32 = text_system.layout_width(font_id, size, ' ').into();
        let _ = tab_width;
        Some(origin + space * column as f32)
    }

    /// The indentation gpui-base should lay a document out with.
    ///
    /// The editor's tab stop is what turns a hard tab into columns — for the
    /// caret, the selection, the indent guides and the page guide alike — and
    /// what the Tab key inserts when tabs expand to spaces. It comes from the
    /// same three-level chain as `indent_unit`: the mode's override, the
    /// document's own detected or chosen indentation, then the Edit pane.
    fn tab_size(indent: (bool, usize)) -> gpui_kit::base::input::TabSize {
        let (uses_spaces, width) = indent;
        gpui_kit::base::input::TabSize {
            tab_size: width.clamp(1, 99),
            hard_tabs: !uses_spaces,
        }
    }

    /// The indentation in force for a document that is about to be built.
    ///
    /// `push_document` needs it before the document exists in `self.documents`,
    /// so it cannot go through `active_indentation`.
    fn indentation_for(
        &self,
        syntax: Option<&str>,
        indent_override: Option<(bool, usize)>,
    ) -> (bool, usize) {
        self.settings.indentation_for(syntax, indent_override)
    }

    /// CotEditor's *Indent wrapped lines* switch, as far as gpui-base allows.
    ///
    /// The pane also carries a width in characters; gpui-base's
    /// `WrappingIndent` only offers `None` (flush) and `Same` (keep the first
    /// line's indentation), so the width cannot be honoured and the switch is
    /// mapped to those two states.
    fn wrapping_indent_for(settings: &Settings) -> gpui_kit::base::input::WrappingIndent {
        if settings.window.enables_hanging_indent {
            let columns = settings.window.hanging_indent_width.round().max(0.0) as u32;
            gpui_kit::base::input::WrappingIndent::Hanging(columns)
        } else {
            gpui_kit::base::input::WrappingIndent::None
        }
    }

    /// Blank rows the editor keeps below its last line, from the overscroll
    /// rate in the Window settings pane.
    ///
    /// CotEditor's `overscrollRate` is a fraction of the *scrollable* height,
    /// which is the viewport minus one line: at 50%, a viewport showing 40
    /// rows ends up with 20 blank rows below the text. GPUI's editor takes the
    /// same quantity in rows (`scroll_beyond_last_line`), so the viewport's
    /// row count stands in for its height and the line height cancels out.
    ///
    /// A pane that has not been laid out yet gets `Some(0)` rather than
    /// `None`: `None` would mean half a viewport, and the deferred pass that
    /// follows the first frame supplies the real count.
    fn overscroll_rows(state: &gpui_kit::base::input::EditorState, rate: f64) -> Option<usize> {
        let Some(visible) = state.visible_row_range() else {
            return Some(0);
        };
        if rate <= 0.0 {
            return Some(0);
        }
        let rows = (rate * visible.len().saturating_sub(1) as f64).round();
        Some(rows as usize)
    }

    /// Apply the overscroll rate once every pane has been laid out.
    ///
    /// `visible_row_range` is `None` until a frame has been prepared, and a
    /// frame's prepaint runs before the `on_next_frame` callbacks registered
    /// for it — so this waits two frames, the same way
    /// [`center_selection_when_settled`](Self::center_selection_when_settled)
    /// does. See §22.10 in `docs/PLAN.md`.
    ///
    /// The row count is a snapshot of the viewport at this moment: resizing
    /// the window afterwards keeps it until the rate or the layout changes
    /// again. Upstream recomputes on every layout; GPUI's editor has no
    /// per-layout callback, and a wrong blank margin is a smaller cost than
    /// asking for a frame every frame to fix it.
    fn apply_overscroll_when_settled(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.on_next_frame(window, |_this, window, cx| {
            cx.on_next_frame(window, |this, window, cx| {
                let rate = this.settings.window.overscroll_rate;
                for editor in this.all_panes() {
                    editor.update(cx, |state, cx| {
                        let rows = Self::overscroll_rows(state, rate);
                        state.set_scroll_beyond_last_line(rows, window, cx);
                    });
                }
            });
        });
    }

    /// One pane: its editor, the subscription that mirrors it into the
    /// document, and the collection its find indicator paints into.
    fn new_pane(
        &mut self,
        editor: Entity<gpui_kit::base::input::EditorState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Pane {
        let indicator = editor.update(cx, |state, cx| {
            state.create_decorations_collection(Vec::new(), cx)
        });
        let marks = editor.update(cx, |state, cx| {
            state.create_decorations_collection(Vec::new(), cx)
        });
        let instances = editor.update(cx, |state, cx| {
            state.create_decorations_collection(Vec::new(), cx)
        });
        let (subscription, observed) = self.subscribe_pane(&editor, window, cx);
        Pane {
            editor,
            indicator,
            marks,
            instances,
            _subscription: subscription,
            _observed: observed,
        }
    }

    /// Follow one pane's buffer back into the document model.
    fn subscribe_pane(
        &mut self,
        editor: &Entity<gpui_kit::base::input::EditorState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Subscription, Subscription) {
        // The editor notifies whenever it repaints, which includes every caret
        // move and every selection change — the two things the menu bar has to
        // follow and the two it never reports as an `InputEvent`. The handler
        // is a boolean compare, so a cursor blink costs one `is_empty`.
        // The editor notifies *during* our own update of it, so touching the
        // workspace from here would hit GPUI's re-entrancy guard. The check is
        // therefore queued, and queued once: a burst of repaints (a blink, a
        // scroll) collapses into a single comparison.
        let weak = cx.entity().downgrade();
        let queued = std::rc::Rc::new(std::cell::Cell::new(false));
        let observed = cx.observe(editor, move |_, _, cx| {
            if queued.replace(true) {
                return;
            }
            let weak = weak.clone();
            let queued = queued.clone();
            cx.defer(move |cx| {
                queued.set(false);
                weak.update(cx, |workspace, cx| {
                    workspace.sync_menu_gates(cx);
                    // Upstream runs the bracket match on every selection
                    // change, not only on an edit — and the editor notifies on
                    // exactly that (see the note above).
                    workspace.flash_matching_bracket(cx);
                    workspace.refresh_selection_instances(cx);
                })
                .ok();
            });
        });
        let changed = cx.subscribe_in(
            editor,
            window,
            |this: &mut Self, editor, event: &gpui_kit::base::input::InputEvent, window, cx| {
                if matches!(event, gpui_kit::base::input::InputEvent::Change) && !this.loading {
                    this.on_pane_changed(editor, window, cx);
                }
            },
        );
        (changed, observed)
    }

    /// Mirror one pane's buffer into the document model and its siblings.
    fn on_pane_changed(
        &mut self,
        editor: &Entity<gpui_kit::base::input::EditorState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self
            .documents
            .iter()
            .position(|document| document.editors().any(|pane| pane == editor))
        else {
            return;
        };
        let pane = self.documents[index]
            .editors()
            .position(|candidate| candidate == editor)
            .unwrap_or(0);
        self.documents[index].active_pane = pane;

        let text = editor.read(cx).value().to_string();
        // Bringing a sibling up to date emits `Change` as well. Its text is
        // already what the document holds, so there is nothing to mirror and
        // nothing further to copy — which is what keeps the round trip from
        // repeating.
        if self.documents[index].document.text() == text {
            return;
        }
        // Every caret in a column run moves with the edit, so the recorded
        // lines and offsets no longer describe anything.
        self.column_walk = None;

        // Upstream opens the automatic list from `insertText`, so only a
        // buffer that *grew* counts as typing: an undo or a deletion is not,
        // and offering a completion over one would be the interruption the
        // guards exist to avoid.
        //
        // Growth is the closest this seam gets: the editor reports one `Change`
        // per edit and does not say whether the text arrived from a keystroke,
        // an input method commit, or a paste. The first two are upstream's
        // trigger; a paste that happens to land at the end of a word is not,
        // and is recorded in the gap table.
        let grew = text.len() > self.documents[index].document.text().len();
        self.documents[index].document.set_text(text.clone(), true);
        self.find.matches.clear();
        self.find.current = None;
        self.sync_panes(index, pane, text, window, cx);
        if grew {
            self.schedule_automatic_completion(cx);
        }
        // The text changed, so the status bar's counts are stale.
        self.documents[index].counts = None;
        // And so is the outline: an edit can add a heading, remove the last
        // one, or reorder them. Dropped here rather than recomputed here so
        // that a burst of keystrokes costs one extraction, not one per key.
        self.documents[index].outline = None;
        self.documents[index].outline_pending = false;
        self.outline_generation += 1;
        // The text moved under the caret, so the pair may have changed even
        // though the selection did not — the de-duplication the flash does for
        // repaints must not skip this one.
        self.matching_bracket_selection = None;
        self.flash_matching_bracket(cx);
        self.schedule_autosave(index, cx);
        // *Check spelling while typing*: the check runs on the text that just
        // arrived, which is what `NSTextView.isContinuousSpellCheckingEnabled`
        // does from `didChangeText`. Deferred so the work lands after this
        // update rather than inside it — the same reason the completion list is
        // deferred.
        if self.settings.mode.continuous_spell_checking {
            let weak = cx.entity().downgrade();
            cx.defer(move |cx| {
                weak.update(cx, |workspace, cx| workspace.check_spelling(cx))
                    .ok();
            });
        }
        // *Correct spelling automatically*: a word the reader has just finished
        // is replaced with the dictionary's first guess. Deferred for the same
        // reason — the correction writes text, and this runs inside the update
        // the edit itself started.
        if self.settings.mode.automatic_spelling_correction {
            cx.defer_in(window, |workspace, window, cx| {
                workspace.correct_spelling_automatically(window, cx)
            });
        }
        cx.notify();
    }

    /// Copy `text` into every pane of `index` but `source`.
    ///
    /// Deferred for the same reason every other programmatic text write is:
    /// `replace_all` emits `Change`, and this runs inside the workspace update
    /// that the source pane's own change started. Each target pane's caret and
    /// scroll position are put back afterwards, because replacing the whole
    /// text resets both — CotEditor's panes share one text storage and keep
    /// their own selections, so a pane the user is not typing in must not jump
    /// to the top of the document on every keystroke elsewhere.
    fn sync_panes(
        &mut self,
        index: usize,
        source: usize,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let targets: Vec<_> = self.documents[index]
            .panes
            .iter()
            .enumerate()
            .filter(|(pane, _)| *pane != source)
            .map(|(_, pane)| pane.editor.clone())
            .collect();
        if targets.is_empty() {
            return;
        }

        window.defer(cx, move |window, cx| {
            for editor in targets {
                editor.update(cx, |state, cx| {
                    if state.value().as_ref() == text.as_str() {
                        return;
                    }
                    let caret = state.selected_range();
                    let scroll = state.scroll_offset();
                    state.replace_all(text.clone(), window, cx);
                    state.set_selected_range(caret, cx);
                    state.set_scroll_offset(scroll, cx);
                });
            }
        });
    }

    /// The buffer of the active document, straight from the focused editor.
    ///
    /// Public because a UI test has to read back what a command did, and the
    /// editor's own buffer is the honest place to read it: going through the
    /// painted text would be asserting on a picture of the buffer.
    pub fn active_text(&self, cx: &App) -> Option<String> {
        let document = self.documents.get(self.active)?;
        Some(document.editor().read(cx).value().to_string())
    }

    /// The editor of the active document's focused pane.
    ///
    /// The commands that act on the selection go through the workspace, but a
    /// caller that needs to read or place the caret itself — the UI tests, and
    /// anything that builds on the editor's own API — needs the entity.
    pub fn active_editor(&self) -> Option<&Entity<gpui_kit::base::input::EditorState>> {
        self.documents
            .get(self.active)
            .map(|document| document.editor())
    }

    /// The active document's selection, in byte offsets.
    fn active_selection(&self, cx: &App) -> Range<usize> {
        self.documents
            .get(self.active)
            .map(|document| document.editor().read(cx).selected_range())
            .unwrap_or(0..0)
    }

    /// Every pane of every open document.
    fn all_panes(&self) -> Vec<Entity<gpui_kit::base::input::EditorState>> {
        self.documents
            .iter()
            .flat_map(|document| document.editors().cloned())
            .collect()
    }

    pub fn open_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self
            .documents
            .iter()
            .position(|doc| doc.document.path() == Some(path.as_path()))
        {
            self.active = index;
            self.refresh_menus(cx);
            self.focus_active_editor(window, cx);
            cx.notify();
            return;
        }

        // *Open documents in tabs: Never* (WindowTabbing::Manual): a further
        // document opens in its own window rather than joining as a tab.
        if should_open_in_new_window(
            self.settings.window.window_tabbing,
            !self.documents.is_empty(),
        ) {
            self.open_path_in_new_window(path, cx);
            return;
        }

        let candidates = self.settings.detection_candidates();
        let options = self.settings.detection_options(&candidates);
        match Document::open(&path, self.settings.encoding(), &options) {
            Ok(document) => {
                let syntax_name = self.syntaxes.syntax_for_path(&path).name.clone();
                // CotEditor's *Inconsistent line endings* notice: report a file
                // whose endings do not all match its base, unless the user asked
                // not to be told. SubText says it in the status bar rather than
                // a modal, since the open already succeeded.
                let mixed_line_endings = if self
                    .settings
                    .general
                    .suppresses_inconsistent_line_ending_alert
                {
                    0
                } else {
                    subtext_core::warnings::inconsistent_line_endings(
                        document.text(),
                        document.line_ending(),
                    )
                    .len()
                };
                self.settings.note_recent(&path);
                let _ = self.settings.save();
                self.push_document(document, syntax_name, window, cx);
                self.persist_session();
                if mixed_line_endings > 0 {
                    self.set_status(
                        localization::tf(
                            "This document has {} inconsistent line endings",
                            &[&mixed_line_endings],
                        ),
                        cx,
                    );
                } else {
                    self.set_status(localization::tf("Opened {}", &[&path.display()]), cx);
                }
            }
            Err(error) => self.set_status(error.to_string(), cx),
        }
    }

    /// Open several files at once, as the Open panel can.
    pub fn open_paths(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        for path in paths {
            self.open_path(path, window, cx);
        }
        // Once for the batch, not once per file: a launch that reopens six
        // documents is one "documents opened", which is how a script that logs
        // the event reads it.
        #[cfg(target_os = "macos")]
        self.dispatch_script_event(subtext_core::scripts::ScriptEvent::DocumentOpened, cx);
    }

    /// Record the file-backed open documents so the next launch can reopen them
    /// (*Reopen windows from last session*).
    fn persist_session(&mut self) {
        let paths: Vec<PathBuf> = self
            .documents
            .iter()
            .filter_map(|document| document.document.path().map(std::path::Path::to_path_buf))
            .collect();
        if self.settings.last_session_documents != paths {
            self.settings.last_session_documents = paths;
            let _ = self.settings.save();
        }
    }

    /// Schedule an autosave-in-place after the last edit settles.
    ///
    /// CotEditor's *Enable Auto Save with Versions*; SubText has no version
    /// store, so this writes the file in place. A dropped task is a cancelled
    /// one, so each edit restarts the debounce.
    fn schedule_autosave(&mut self, index: usize, cx: &mut Context<Self>) {
        if !self.settings.general.enables_autosave_in_place {
            return;
        }
        if self.documents[index].document.is_untitled() {
            return;
        }
        let id = self.documents[index].id;
        self.autosave_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(2))
                .await;
            this.update(cx, |workspace, cx| workspace.autosave_document(id, cx))
                .ok();
        }));
    }

    /// Write a dirty, file-backed document in place, without a dialog or a
    /// status message. A failure (a permission change, or text the encoding
    /// cannot spell) leaves it dirty for a real save to report.
    fn autosave_document(&mut self, id: DocumentId, cx: &mut Context<Self>) {
        if !self.settings.general.enables_autosave_in_place {
            return;
        }
        let Some(index) = self.find_document(id) else {
            return;
        };
        if self.documents[index].document.is_untitled()
            || !self.documents[index].document.is_dirty()
        {
            return;
        }
        if self.settings.general.document_conflict_option
            != crate::settings::DocumentConflictOption::KeepOpenVersion
            && self.documents[index].document.file_status() == subtext_core::FileStatus::Modified
        {
            return;
        }
        let text = self.documents[index].editor().read(cx).value().to_string();
        self.documents[index].document.set_text(text, true);
        if self.documents[index].document.save(None).is_ok() {
            self.documents[index].modified_on_disk = false;
            self.documents[index].last_external_revision = None;
            self.refresh_menus(cx);
            cx.notify();
        }
    }

    /// Reload one document from disk, replacing the buffer, for the *Update to
    /// modified version* conflict choice. The encoding the document is kept in
    /// does not move, exactly as *Revert* does it.
    fn reload_document_from_disk(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let candidates = self.settings.detection_candidates();
        let options = self.settings.detection_options(&candidates);
        let Some(document) = self.documents.get_mut(index) else {
            return;
        };
        match document.document.revert(&options) {
            Ok(()) => {
                let text = document.document.text().to_string();
                self.loading = true;
                for editor in document.editors() {
                    editor.update(cx, |state, cx| state.set_value(text.clone(), window, cx));
                }
                self.loading = false;
                document.modified_on_disk = false;
                document.last_external_revision = None;
                self.set_status(
                    localization::t("Updated to the file's modified version"),
                    cx,
                );
            }
            Err(error) => self.set_status(error.to_string(), cx),
        }
    }

    /// The Open panel.
    ///
    /// The picker is the platform's own, reached through GPUI's async prompt —
    /// the same `NSOpenPanel` CotEditor uses, so the dialog looks native on all
    /// three platforms instead of being a reimplementation of one.
    pub fn open_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Open".into()),
        });
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| match receiver.await {
            Ok(Ok(Some(paths))) if !paths.is_empty() => {
                let _ = handle.update(cx, move |_, window, cx| {
                    this.update(cx, |workspace, cx| {
                        workspace.open_paths(paths, window, cx);
                    })
                    .ok();
                });
            }
            Ok(Ok(_)) => {}
            Ok(Err(error)) => {
                let _ = handle.update(cx, move |_, _, cx| {
                    this.update(cx, |workspace, cx| {
                        workspace.notice(localization::tf("Open failed: {}", &[&error]), cx);
                    })
                    .ok();
                });
            }
            Err(_) => {}
        })
        .detach();
    }

    /// Save the active document, asking for a path when it has none or when
    /// Save As was chosen.
    pub fn save(&mut self, as_new_path: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.documents.get(self.active).map(|document| document.id) else {
            return;
        };
        self.save_document(id, as_new_path, false, window, cx);
    }

    /// Save one document by identity, asking for a path when it has none or
    /// when Save As was chosen.
    ///
    /// Identity rather than position because the close flow saves the tab the
    /// reader asked to close, which is not necessarily the one in front — and
    /// because the save panel answers after the list may have moved.
    ///
    /// `close_after` is upstream's close flow, which continues once the save
    /// panel answers. It travels *with the write* rather than being parked on
    /// the workspace: a dismissed panel then leaves nothing behind that could
    /// close the tab on some later save.
    fn save_document(
        &mut self,
        id: DocumentId,
        as_new_path: bool,
        close_after: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.find_document(id) else {
            return;
        };

        // rmate files have no local path: saving in place writes back to the
        // remote client instead. Save As still writes a local copy.
        if self.documents[index].remote && !as_new_path {
            let text = self.documents[index].editor().read(cx).value().to_string();
            let control = self.documents[index].remote_control.clone();
            let result = match control {
                Some(control) => control.save(&text),
                None => Err("the rmate connection is closed".to_string()),
            };
            match result {
                Ok(()) => {
                    if let Some(document) = self.documents.get_mut(index) {
                        document.document.set_text(text, false);
                    }
                    self.set_status(localization::t("Saved to the remote host"), cx);
                }
                Err(error) => self.set_status(
                    localization::tf("Could not save the remote file: {}", &[&error]),
                    cx,
                ),
            }
            return;
        }

        // Keep a save-time guard as well as the live metadata poll: a file can
        // change between two timer ticks while the user is saving.
        if self.documents[index].document.file_status() == subtext_core::FileStatus::Modified {
            match self.settings.general.document_conflict_option {
                crate::settings::DocumentConflictOption::KeepOpenVersion => {}
                crate::settings::DocumentConflictOption::AskHowToResolve => {
                    let document = &mut self.documents[index];
                    if self.external_update_alert_pending == Some(document.id) {
                        return;
                    }
                    let revision = document.disk_revision();
                    if revision.is_none() || document.last_external_revision != revision {
                        document.modified_on_disk = true;
                        document.last_external_revision = revision;
                        self.refresh_menus(cx);
                        self.set_status(
                            localization::t(
                                "This file was changed on disk. Save again to overwrite it, or use File ▸ Revert to reload it.",
                            ),
                            cx,
                        );
                        return;
                    }
                }
                crate::settings::DocumentConflictOption::UpdateToModifiedVersion => {
                    self.reload_document_from_disk(index, window, cx);
                    return;
                }
            }
        }

        // CotEditor's *Automatically trim trailing whitespace*: clean the buffer
        // in the editor before it is written, so the file on disk and what the
        // reader sees agree. Deferred because replacing the editor's text here
        // would re-enter this workspace through its change subscription.
        if self.settings.edit.auto_trims_trailing_whitespace {
            let editor = self.documents[index].editor().clone();
            let current = editor.read(cx).value().to_string();
            if !current.is_empty() {
                let trimmed = textops::trim_trailing_whitespace_lines(
                    &current,
                    &(0..current.len()),
                    self.settings.edit.trims_whitespace_only_lines,
                )
                .text;
                if trimmed != current {
                    let workspace = cx.entity().downgrade();
                    window.defer(cx, move |window, cx| {
                        editor.update(cx, |state, cx| {
                            state.replace_all(trimmed, window, cx);
                        });
                        workspace
                            .update(cx, |workspace, cx| {
                                workspace.save_document(id, as_new_path, close_after, window, cx)
                            })
                            .ok();
                    });
                    return;
                }
            }
        }

        // Pull the buffer back out of the editor before writing.
        let text = self.documents[index].editor().read(cx).value().to_string();
        self.documents[index].document.set_text(text, true);

        if as_new_path || self.documents[index].document.is_untitled() {
            let name = self.documents[index].document.display_name();
            let directory = self.documents[index]
                .document
                .path()
                .and_then(|path| path.parent())
                .map(|path| path.to_path_buf())
                .unwrap_or_else(|| dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")));

            let receiver = cx.prompt_for_new_path(&directory, Some(&name));
            let handle = window.window_handle();
            cx.spawn(async move |this, cx| {
                // A dismissed panel is a cancelled save: no write, and so no
                // close either. Nothing is left behind to remember otherwise.
                let Ok(Ok(Some(path))) = receiver.await else {
                    return;
                };
                let _ = handle.update(cx, move |_, window, cx| {
                    this.update(cx, |workspace, cx| {
                        workspace.write_document(id, Some(path), close_after, window, cx);
                    })
                    .ok();
                });
            })
            .detach();
            return;
        }

        self.write_document(id, None, close_after, window, cx);
    }

    /// Write one document, to `target` when one was chosen.
    fn write_document(
        &mut self,
        id: DocumentId,
        target: Option<PathBuf>,
        close_after: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.find_document(id) else {
            return;
        };
        let text = self.documents[index].editor().read(cx).value().to_string();
        self.documents[index].document.set_text(text, true);

        let written = match self.documents[index].document.save(target.clone()) {
            Ok(()) => {
                if let Some(path) = self.documents[index].document.path() {
                    let path = path.to_path_buf();
                    let syntax = self.syntaxes.syntax_for_path(&path).name.clone();
                    self.documents[index].syntax = SharedString::from(syntax);
                    self.documents[index].outline = None;
                    self.documents[index].outline_pending = false;
                    self.outline_generation += 1;
                    self.settings.note_recent(&path);
                    let _ = self.settings.save();
                }
                // A Save As changed a document's path (or gave it one), so the
                // session list may have changed.
                self.persist_session();
                self.documents[index].modified_on_disk = false;
                self.documents[index].last_external_revision = None;
                let name = self.documents[index].document.display_name();
                self.set_status(localization::tf("Saved {}", &[&name]), cx);
                #[cfg(target_os = "macos")]
                self.dispatch_script_event(subtext_core::scripts::ScriptEvent::DocumentSaved, cx);
                true
            }
            Err(subtext_core::DocumentError::LossyEncoding(name)) => {
                // The alert asks, so the write may yet happen — and with it the
                // close this save was asked to complete, which is why the
                // intent is handed to the alert.
                self.ask_lossy_saving(id, name, target, close_after, window, cx);
                return;
            }
            Err(error) => {
                self.set_status(error.to_string(), cx);
                false
            }
        };
        // A save the reader started from the close alert is also the answer to
        // that alert: upstream closes the window once the write returns. A
        // failed write closes nothing — the tab stays up with the message.
        if written && close_after {
            if let Some(index) = self.find_document(id) {
                self.close_document_now(index, window, cx);
            }
            return;
        }
        let _ = window;
        cx.notify();
    }

    /// The position of a document by identity.
    fn find_document(&self, id: DocumentId) -> Option<usize> {
        self.documents.iter().position(|document| document.id == id)
    }

    /// The lossy-save alert — upstream's `DocumentSavingError(code:
    /// .lossyEncoding)`. *Save Available Text* permits lossy saving for the
    /// rest of the session and writes; *Review Incompatible Characters*
    /// opens the Warnings inspector without saving; *Cancel* does nothing.
    fn ask_lossy_saving(
        &mut self,
        id: DocumentId,
        name: &'static str,
        target: Option<PathBuf>,
        close_after: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = format!("The document contains characters incompatible with “{name}”.");
        let body = "Incompatible characters are either substituted or removed in saving. \
                    Do you want to save anyway?";
        let workspace = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, window, _| {
            let save = workspace.clone();
            let review = workspace.clone();
            let save_target = target.clone();
            dialog
                .w(window.rem_size() * 26.)
                .child(
                    v_flex()
                        .gap_1()
                        .child(div().text_sm().child(message.clone()))
                        .child(div().text_sm().child(body)),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("dialog-cancel")
                                .label(localization::t("Cancel"))
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("lossy-review")
                                .label(localization::t("Review Incompatible Characters"))
                                .on_click(move |_, window, cx| {
                                    review
                                        .update(cx, |workspace, cx| {
                                            workspace.show_inspector(InspectorPane::Warnings, cx)
                                        })
                                        .ok();
                                    window.close_dialog(cx);
                                }),
                        )
                        .child(
                            Button::new("lossy-save")
                                .label(localization::t("Save Available Text"))
                                .primary()
                                .on_click(move |_, window, cx| {
                                    save.update(cx, |workspace, cx| {
                                        let Some(index) = workspace.find_document(id) else {
                                            return;
                                        };
                                        workspace.documents[index]
                                            .document
                                            .set_allows_lossy_saving(true);
                                        workspace.write_document(
                                            id,
                                            save_target.clone(),
                                            close_after,
                                            window,
                                            cx,
                                        );
                                    })
                                    .ok();
                                    window.close_dialog(cx);
                                }),
                        ),
                )
                .on_ok(|_, _, _| false)
        });
    }

    /// Reload the active document from disk, discarding the buffer.
    pub fn revert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let candidates = self.settings.detection_candidates();
        let options = self.settings.detection_options(&candidates);
        let Some(document) = self.documents.get_mut(self.active) else {
            return;
        };
        if document.document.is_untitled() {
            self.set_status(localization::t("This document has never been saved"), cx);
            return;
        }
        match document.document.revert(&options) {
            Ok(()) => {
                let text = document.document.text().to_string();
                self.loading = true;
                for editor in document.editors() {
                    editor.update(cx, |state, cx| state.set_value(text.clone(), window, cx));
                }
                self.loading = false;
                document.modified_on_disk = false;
                document.last_external_revision = None;
                self.set_status(localization::t("Reverted to the saved version"), cx);
            }
            Err(error) => self.set_status(error.to_string(), cx),
        }
    }

    /// Close the active document, keeping one open so the window stays usable.
    pub fn close_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.active_document() {
            Some(document) => {
                let id = document.id;
                self.close_document(id, window, cx);
            }
            None => self.new_document(window, cx),
        }
    }

    /// Close one document by identity.
    ///
    /// Closing by identity rather than by position is what lets a tab's close
    /// affordance be wired to the tab it belongs to: the active index is not
    /// the clicked tab, and by the time the click runs the list may have moved.
    ///
    /// A document with unsaved changes asks first — upstream's `canClose` —
    /// and a clean one closes without a word (upstream also suppresses the
    /// question for an empty draft).
    pub fn close_document(&mut self, id: DocumentId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.documents.iter().position(|document| document.id == id) else {
            return;
        };
        if self.documents[index].document.is_dirty() {
            self.ask_close_document(id, window, cx);
            return;
        }
        if self.documents.len() <= 1 {
            // CotEditor closes the window with its last document. SubText does
            // the same when another document window is open — there is
            // somewhere to go. As the last window it keeps one blank document,
            // so the application never sits with nothing to show.
            if crate::bridge::has_other_window(cx.entity().entity_id(), cx) {
                window.remove_window();
                return;
            }
            self.new_document(window, cx);
            return;
        }
        self.close_document_now(index, window, cx);
    }

    /// The unsaved-changes alert — upstream's `DocumentClosingAlert`. A
    /// lossy-to-save document replaces *Save* with *Save Available Text* and
    /// says so in the body, exactly as upstream swaps its buttons.
    ///
    /// The *Save* answer writes a named document and then closes it. An
    /// untitled one opens the save panel, whose outcome arrives
    /// asynchronously, so the tab stays open either way and a second close on
    /// the now-clean document succeeds without asking.
    fn ask_close_document(&mut self, id: DocumentId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.documents.iter().position(|document| document.id == id) else {
            return;
        };
        let open = &self.documents[index];
        let name = open.document.display_name();
        let encoding_name = open.document.encoding().name;
        let lossy = !open.document.allows_lossy_saving()
            && !subtext_core::incompatible_characters(
                open.document.text(),
                open.document.encoding(),
            )
            .is_empty();

        let message = if lossy {
            format!(
                "Do you want to save the changes made to the document “{name}”?\n\
                 The document contains characters incompatible with “{encoding_name}”."
            )
        } else {
            format!("Do you want to save the changes made to the document “{name}”?")
        };
        let body = if lossy {
            "Your changes will be lost if you don’t save them. Incompatible characters \
             are either substituted or removed in saving."
        } else {
            "Your changes will be lost if you don’t save them."
        };

        let workspace = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, window, _| {
            let save = workspace.clone();
            let discard = workspace.clone();
            let save_label = if lossy { "Save Available Text" } else { "Save" };
            let save_button =
                Button::new("close-save")
                    .label(save_label)
                    .on_click(move |_, window, cx| {
                        save.update(cx, |workspace, cx| {
                            let Some(index) = workspace.find_document(id) else {
                                return;
                            };
                            // The alert's button *is* "save the available text":
                            // upstream permits lossy saving from here rather than
                            // asking a second question.
                            workspace.documents[index]
                                .document
                                .set_allows_lossy_saving(true);
                            // Save this very document and close it once the write
                            // returns. An untitled one has no path yet, so the
                            // panel opens and the close waits for its answer —
                            // which is the whole reason this is one call rather
                            // than a save followed by an unrelated close.
                            workspace.save_document(id, false, true, window, cx);
                        })
                        .ok();
                        window.close_dialog(cx);
                    });
            dialog
                .w(window.rem_size() * 26.)
                .child(
                    v_flex()
                        .gap_1()
                        .child(div().text_sm().child(message.clone()))
                        .child(div().text_sm().child(body)),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("dialog-cancel")
                                .label(localization::t("Cancel"))
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("close-discard")
                                .label(localization::t("Don’t Save"))
                                .danger()
                                .on_click(move |_, window, cx| {
                                    discard
                                        .update(cx, |workspace, cx| {
                                            let index = workspace
                                                .documents
                                                .iter()
                                                .position(|document| document.id == id);
                                            if let Some(index) = index {
                                                workspace.close_document_now(index, window, cx);
                                            }
                                        })
                                        .ok();
                                    window.close_dialog(cx);
                                }),
                        )
                        .child(save_button),
                )
                .on_ok(|_, _, _| false)
        });
    }

    /// The removal itself, once a close has been confirmed.
    fn close_document_now(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.documents.len() <= 1 {
            // The confirmation may also land on the last document's tab; a
            // confirmed close there still leaves one document open.
            self.new_document(window, cx);
            return;
        }
        if self.documents.get(index).map(|document| document.id) == self.speaking_document {
            self.stop_speaking(cx);
        }
        self.documents.remove(index);
        self.persist_session();
        // Keep the selection on the same document where possible, and on the
        // neighbour that took its place when the closed one was selected.
        self.active = self.active.min(self.documents.len() - 1);
        if self
            .unicode_input
            .as_ref()
            .is_some_and(|panel| self.active_editor() != Some(&panel.editor))
        {
            self.focus_active_editor(window, cx);
        }
        self.refresh_menus(cx);
        cx.notify();
    }

    fn active_document(&self) -> Option<&OpenDocument> {
        self.documents.get(self.active)
    }

    /// Whether the front document may be edited.
    ///
    /// Upstream asks the document (`Document.isEditable`), not a preference, so
    /// the menu bar, the toolbar, the status bar and the line-ending picker all
    /// read it from here. With no document open nothing is editable, which is
    /// the state the menu bar is built in at launch.
    pub fn active_editable(&self) -> bool {
        self.active_document()
            .map(|document| document.editable)
            .unwrap_or(true)
    }

    /// Format ▸ Prevent Editing: flip the front document's read-only state.
    ///
    /// Upstream's `Document.toggleEditable`, which is per document — the other
    /// tabs keep the state they were opened or left in. The editor state has to
    /// be told as well as the document, because the read-only flag lives on the
    /// text input, and the menu bar's item is retitled from the same flag.
    pub fn toggle_editable(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_unicode_input(window, cx);
        let Some(document) = self.documents.get_mut(self.active) else {
            return;
        };
        document.editable = !document.editable;
        let editable = document.editable;
        let editors: Vec<_> = document.editors().cloned().collect();
        for editor in editors {
            editor.update(cx, |state, cx| state.set_readonly(!editable, cx));
        }
        // The item is retitled from the gate, so the bar has to be rebuilt;
        // `sync_menu_gates` does that when the answer changes.
        self.sync_menu_gates(cx);
        cx.notify();
    }

    /// The active document's syntax name, if a document is open.
    pub fn active_syntax_name(&self) -> Option<String> {
        self.active_syntax()
    }

    fn active_syntax(&self) -> Option<String> {
        self.active_document()
            .map(|document| document.syntax.to_string())
    }

    /// The indentation unit the active document uses, for the status bar and
    /// tests.
    pub fn active_indent_unit(&self) -> String {
        self.indent_unit_for_active()
    }

    /// The indentation detection recorded on the active document, if any.
    pub fn active_indent_override(&self) -> Option<(bool, usize)> {
        self.active_document()
            .and_then(|document| document.indent_override)
    }

    /// The indentation unit the active document's mode uses.
    pub(crate) fn indent_unit_for_active(&self) -> String {
        let (uses_spaces, width) = self.active_indentation();
        if uses_spaces {
            " ".repeat(width)
        } else {
            "\t".to_string()
        }
    }

    /// The indentation in force for the active document: the document's own
    /// detected/chosen indent first, then the mode's override, then the Edit
    /// pane's defaults — upstream's text-view state over the mode's options.
    fn active_indentation(&self) -> (bool, usize) {
        self.settings.indentation_for(
            self.active_syntax().as_deref(),
            self.active_indent_override(),
        )
    }

    /// Change the active document's indentation.
    ///
    /// This is upstream's `DocumentViewController.tabWidth` /
    /// `isAutoTabExpandEnabled`: the Format menu writes the text views, never
    /// the mode's options, so a document in a mode with its own indentation
    /// still gets the width picked for it — until the mode changes or its base
    /// is edited in Settings, which clears the override (`rebase_indent`).
    fn set_active_indentation(&mut self, uses_spaces: bool, width: usize) {
        if let Some(document) = self.documents.get_mut(self.active) {
            document.indent_override = Some((uses_spaces, width.clamp(1, 99)));
        }
    }

    /// Bring a document's indent override onto the current base, the way
    /// upstream's preference publishers re-apply the mode's options (or the
    /// Edit pane's defaults) to the text views whenever that base changes.
    ///
    /// Upstream 7.2.1 `f574a7a` only re-applies when the document's own mode
    /// options actually changed — editing another mode, or another section of
    /// this one, left the document's tab width alone — so the same comparison
    /// guards the override here. Returns the indentation now in force.
    fn rebase_indent(document: &mut OpenDocument, settings: &Settings) -> (bool, usize) {
        let base = settings.effective_indentation_for(Some(&document.syntax));
        if document.base_indent != Some(base) {
            document.base_indent = Some(base);
            document.indent_override = None;
        }
        settings.indentation_for(Some(&document.syntax), document.indent_override)
    }

    /// Push the active document's tab stop onto its editors.
    ///
    /// `apply_settings` does this for every document, but a tab width chosen
    /// from the Format menu (or a syntax change that brings a mode's own
    /// indentation with it) has to take effect without a settings pass.
    fn refresh_active_tab_size(&mut self, cx: &mut Context<Self>) {
        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        let indent = self.indentation_for(Some(&document.syntax), document.indent_override);
        let tab = Self::tab_size(indent);
        for editor in document.editors() {
            editor.update(cx, |state, cx| state.set_tab_size(tab, cx));
        }
    }

    /// Put a message in the status bar.
    ///
    /// `notice` is the public door for "this command cannot do what you asked".
    /// This is the door for everything else — a command that worked and says so —
    /// so the two stay distinguishable in the source: the menu contract's test
    /// reads the dispatcher for `notice` calls to find commands that only
    /// apologise, and a confirmation must not look like an apology.
    pub(crate) fn set_status(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        let at = std::time::Instant::now();
        self.status = Some(Status {
            message: message.into(),
            at,
        });
        cx.notify();

        // `render_status_bar` only hides the notice once `STATUS_LIFETIME` has
        // passed, and that filter runs on a repaint. An idle window with no
        // caret blink or focus change would keep the notice up indefinitely, so
        // wake once at expiry. A newer notice has a later `at` and is left for
        // its own wake-up, which is why this compares the timestamp rather than
        // clearing whatever is current.
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(STATUS_LIFETIME).await;
            let _ = this.update(cx, |workspace, cx| {
                if workspace
                    .status
                    .as_ref()
                    .is_some_and(|status| status.at <= at)
                {
                    workspace.status = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The current status-bar message, for tests.
    pub fn status_message(&self) -> Option<String> {
        self.status.as_ref().map(|status| status.message.clone())
    }

    /// Say something in the status bar.
    pub fn notice(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.set_status(message, cx);
    }

    pub fn clear_recent(&mut self, cx: &mut Context<Self>) {
        self.settings.recent_documents.clear();
        let _ = self.settings.save();
        // The list is what File ▸ Open Recent is built from, so the bar has to
        // hear about it. `refresh_menus` compares the signature and rebuilds, so
        // this is one rebuild rather than one per row.
        self.refresh_menus(cx);
        self.set_status(localization::t("Cleared the recent documents"), cx);
    }

    /// Reveal the active document in the platform's file manager.
    pub fn show_in_finder(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self
            .documents
            .get(self.active)
            .and_then(|document| document.document.path())
            .map(|path| path.to_path_buf())
        else {
            self.set_status(localization::t("This document has never been saved"), cx);
            return;
        };
        cx.reveal_path(&path);
    }

    pub fn copy_path(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self
            .documents
            .get(self.active)
            .and_then(|document| document.document.path())
            .map(|path| path.display().to_string())
        else {
            self.set_status(localization::t("This document has never been saved"), cx);
            return;
        };
        // Upstream 7.2.1 `ca52497` writes the path as a plain string rather
        // than an NSURL: a file-URL pasteboard object is not accepted as a
        // path by every app that receives it.
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(path.clone()));
        self.set_status(localization::tf("Copied {}", &[&path]), cx);
    }

    // ---- text operations -------------------------------------------------

    /// Text ▸ Unicode Normalizations, for the form the menu named.
    pub fn normalize_unicode(
        &mut self,
        form: Normalization,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.text_op(window, cx, move |text, selection, _| {
            textops::normalize(text, selection, form)
        });
    }

    /// CotEditor's two comment-insertion options, read where a comment command
    /// runs.
    pub(crate) fn comment_options(&self) -> textops::CommentOptions {
        textops::CommentOptions {
            insert_after_indent: self.settings.edit.inserts_comment_delimiters_after_indent,
            append_space: self.settings.edit.appends_comment_spacer,
        }
    }

    /// Run a text operation over the active document's selection.
    ///
    /// The work is deferred to the end of the effect cycle so the editor's
    /// `Change` event can reach the subscription without re-entering the
    /// workspace; see the module comment.
    pub fn text_op(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        operation: impl FnOnce(&str, &Range<usize>, &textops::CommentDelimiters) -> textops::Edit,
    ) {
        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        let editor = document.editor().clone();
        let delimiters = self
            .syntaxes
            .by_name(&document.syntax)
            .map(Syntax::comment_delimiters)
            .unwrap_or_default();

        // Read the buffer out before touching `cx` again: the borrow of the
        // editor ends at the last use of `state`, so the deferred update below
        // can take `cx` mutably.
        let state = editor.read(cx);
        let text = state.value().to_string();
        let selection = state.selected_range();

        let edit = operation(&text, &selection, &delimiters);
        let (new_text, new_selection) = (edit.text, edit.selection);

        window.defer(cx, move |window, cx| {
            editor.update(cx, |state, cx| {
                state.replace_all(new_text, window, cx);
                state.set_selected_range(new_selection, cx);
            });
        });
    }

    /// Edit ▸ Substitutions ▸ Straighten Quotes.
    ///
    /// Upstream greys this item out while the selection is empty, even though
    /// its command would work on the word under the cursor, and it says why in
    /// its own source: to keep the item's state the same as *Replace Quotes*,
    /// which does need a selection. The gate carries that same answer into the
    /// menu bar (`MenuGates::selection_empty`), so the item is greyed exactly
    /// while upstream greys it; the command still checks the selection itself,
    /// because a shortcut reaches it whether the item is live or not.
    pub fn straighten_quotes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_selection(cx).is_empty() {
            self.set_status(localization::t("Select something first"), cx);
            return;
        }
        self.text_op(window, cx, |text, selection, _| {
            textops::straighten_quotes(text, selection)
        });
    }

    /// The family and point size the document prints in.
    ///
    /// The Appearance pane's values for the font type the front document uses,
    /// so a printout looks like the document rather than like a default text
    /// view. A window-level zoom is not applied: CotEditor prints at the
    /// configured size, not at whatever the reader zoomed to.
    fn print_font(&self) -> (Option<String>, f64) {
        let appearance = &self.settings.appearance;
        let font_type = self
            .documents
            .get(self.active)
            .map(|document| {
                self.settings
                    .mode_for(Some(document.syntax.as_ref()))
                    .font_type
            })
            .unwrap_or(self.settings.mode.font_type);
        let (family, size) = match font_type {
            FontType::Standard => (
                &appearance.standard_font_family,
                appearance.standard_font_size,
            ),
            FontType::Monospaced => (
                &appearance.monospaced_font_family,
                appearance.monospaced_font_size,
            ),
        };
        (family.clone(), f64::from(size))
    }

    /// *File ▸ Print…*: print the document through the system print panel.
    ///
    /// CotEditor prints through `NSPrintOperation` with a `PrintTextView` as the
    /// page view. GPUI exposes neither the panel nor a page model, so this builds
    /// the AppKit side itself in [`crate::printing`]: an off-screen text view in
    /// the editor's font, the system's own page geometry, and the system's print
    /// panel.
    pub fn print_document(&mut self, cx: &mut Context<Self>) {
        if !crate::printing::available() {
            self.notice(
                localization::t(
                    "Printing needs the system print panel, which this system does not have",
                ),
                cx,
            );
            return;
        }
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let (family, size) = self.print_font();
        let family = family.clone();
        match crate::printing::print(&text, family.as_deref(), size) {
            crate::printing::PrintOutcome::Ran => {}
            crate::printing::PrintOutcome::Failed(error) => self.set_status(error, cx),
        }
    }

    /// *File ▸ Page Setup…*: report the page the document would print on.
    ///
    /// AppKit's page setup *is* a panel over `NSPrintInfo`, and the same info
    /// object is what the print panel edits — so opening the print panel is the
    /// page setup. CotEditor's own *Page Setup…* item forwards to
    /// `NSPrintOperation`'s page layout, which is what this does; the geometry
    /// is read back and reported so the command says what it found.
    pub fn page_setup(&mut self, cx: &mut Context<Self>) {
        let (_, size) = self.print_font();
        let line_height = size * 1.2;
        let character_width = size * 0.6;
        let Some(geometry) = crate::printing::page_geometry(line_height, character_width) else {
            self.notice(
                localization::t(
                    "Printing needs the system print panel, which this system does not have",
                ),
                cx,
            );
            return;
        };
        let (width, height) = geometry.printable_size();
        self.set_status(
            format!(
                "{:.0} x {:.0} pt, {} lines, {} columns",
                width,
                height,
                geometry.lines_per_page(),
                geometry.columns_per_page()
            ),
            cx,
        );
    }

    /// *File ▸ Share*: offer the system's sharing services for the document.
    ///
    /// CotEditor shows `NSSharingServicePicker` here. GPUI has no anchor to hang
    /// a popover from, but the picker is only the menu: the services behind it
    /// run from a plain call. So this reads the list from the system and shows
    /// it as a status-bar prompt naming the first few, with the command taking a
    /// service name once the reader picks one — see [`Self::share_with`].
    ///
    /// The shared item is the document's own file when it has one, because
    /// sharing a file gives the receiving app the file rather than a copy of its
    /// text; an unsaved document shares its text.
    pub fn share_document(&mut self, cx: &mut Context<Self>) {
        if !crate::sharing::available() {
            self.notice(localization::t("This system has no sharing services"), cx);
            return;
        }
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let services = crate::sharing::services_for_text(&text);
        if services.is_empty() {
            self.notice(
                localization::t("No sharing service accepts this document"),
                cx,
            );
            return;
        }
        // The names, so the reader knows what `share_with` would take.
        let names: Vec<&str> = services
            .iter()
            .map(|service| service.title.as_str())
            .collect();
        self.set_status(
            format!("{}: {}", localization::t("Share with"), names.join(", ")),
            cx,
        );
        self.sharing_services = services;
    }

    /// Run the sharing service called `title` on the active document.
    ///
    /// The title is what the menu showed; the identifier behind it is what the
    /// system needs. Matching on the title keeps the entry point readable from a
    /// menu item, which cannot carry a struct.
    pub fn share_with(&mut self, title: &str, cx: &mut Context<Self>) {
        let Some(service) = self
            .sharing_services
            .iter()
            .find(|service| service.title == title)
            .cloned()
        else {
            return;
        };
        let Some(text) = self.active_text(cx) else {
            return;
        };
        match crate::sharing::share_text(&service.identifier, &text) {
            Ok(()) => self.set_status(
                format!("{}: {}", localization::t("Shared with"), service.title),
                cx,
            ),
            Err(error) => self.set_status(error, cx),
        }
    }

    /// *Edit ▸ Spelling ▸ Check Spelling*: underline every misspelling in the
    /// selection, or in the whole document when nothing is selected.
    ///
    /// CotEditor hands this to `NSTextView.checkSpelling(_:)`, which checks the
    /// selection and leaves the squiggles up. The words come from the system
    /// dictionary; what this decides is *which* text is read and how the result
    /// is kept usable by the renderer, both of which live in
    /// `subtext_core::spelling`.
    pub fn check_spelling(&mut self, cx: &mut Context<Self>) {
        if self.documents.get(self.active).is_none() {
            return;
        }
        if !crate::spelling::available() {
            self.notice(
                localization::t(
                    "Spell checking needs a system dictionary, which this system does not have",
                ),
                cx,
            );
            return;
        }
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let selection = self.active_selection(cx);
        let region = subtext_core::spelling::checked_region(&text, &selection);
        let found = subtext_core::spelling::misspellings(
            &crate::spelling::SystemSpellChecker::new(),
            &text,
            &region,
        );
        let count = found.len();
        crate::highlighter::set_misspellings(found);
        // The runs are rebuilt from the cached snapshot, so a repaint is enough
        // to show the squiggles without re-running the syntax rules.
        cx.notify();
        if count == 0 {
            self.set_status(localization::t("No misspellings found"), cx);
        } else {
            self.set_status(format!("{count} misspelling(s) found"), cx);
        }
    }

    /// *Edit ▸ Spelling ▸ Correct Spelling Automatically*: fix a word the moment
    /// the reader finishes it.
    ///
    /// CotEditor sets `NSTextView.isAutomaticSpellingCorrectionEnabled` and lets
    /// AppKit correct as the text changes. GPUI's text system has no such hook —
    /// its `autocorrect` is a construction-time hint that changes no text — so
    /// this does the same job from the change notification the editor already
    /// sends: when the caret sits right after a word that the dictionary rejects,
    /// the word is replaced with the dictionary's first guess.
    ///
    /// The "finished" part matters. Correcting on every keystroke would fight the
    /// reader mid-word (`hel` → `help` → …), so
    /// [`subtext_core::spelling::word_just_finished`] only answers once a
    /// boundary has been typed. A word with no guesses is left alone rather than
    /// deleted or replaced with something arbitrary.
    fn correct_spelling_automatically(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !crate::spelling::available() {
            return;
        }
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let caret = self.active_selection(cx).start;
        let Some(range) = subtext_core::spelling::word_just_finished(&text, caret) else {
            return;
        };
        let word = text[range.clone()].to_string();
        let checker = crate::spelling::SystemSpellChecker::new();
        // Only a word the dictionary rejects is a candidate; a correct word is
        // left exactly as typed.
        if !subtext_core::spelling::misspellings(&checker, &text, &(range.start..range.end))
            .contains(&range)
        {
            return;
        }
        let Some(best) = checker.guesses(&word).into_iter().next() else {
            return;
        };
        // The replacement is the whole buffer with one word swapped, because that
        // is the shape `text_op` takes. The caret stays where it was relative to
        // the end of the word, so typing continues after the correction.
        let caret_after = range.start + best.len() + (caret - range.end);
        self.text_op(window, cx, move |text, _, _| {
            let mut replaced = String::with_capacity(text.len() + best.len());
            replaced.push_str(&text[..range.start]);
            replaced.push_str(&best);
            replaced.push_str(&text[range.end..]);
            textops::Edit {
                text: replaced,
                selection: caret_after..caret_after,
            }
        });
    }

    /// *Edit ▸ Spelling ▸ Show Guess Panel*: offer the dictionary's suggestions
    /// for the misspelled word at the caret, and apply the best one.
    ///
    /// CotEditor puts up `NSSpellChecker`'s guess panel, an AppKit table of
    /// candidates the reader clicks to replace the word. GPUI has no such panel,
    /// but the candidates come from one call and the panel exists to apply one of
    /// them — so this reports the list in the status bar and applies the first,
    /// which is the row the panel preselects.
    pub fn show_guess_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !crate::spelling::available() {
            self.notice(
                localization::t(
                    "Spell checking needs a system dictionary, which this system does not have",
                ),
                cx,
            );
            return;
        }
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let selection = self.active_selection(cx);
        let checker = crate::spelling::SystemSpellChecker::new();
        let Some(word) = subtext_core::spelling::word_at(&text, selection.start) else {
            self.set_status(localization::t("No word at the caret"), cx);
            return;
        };
        let guesses = checker.guesses(&word);
        if guesses.is_empty() {
            self.set_status(format!("{}: {word}", localization::t("No guesses")), cx);
            return;
        }
        self.set_status(
            format!("{}: {}", localization::t("Guesses"), guesses.join(", ")),
            cx,
        );
        let Some(best) = guesses.first().cloned() else {
            return;
        };
        // The word range is read again beside the replacement, so the two cannot
        // drift apart.
        let Some(range) = subtext_core::spelling::word_range_at(&text, selection.start) else {
            return;
        };
        self.text_op(window, cx, move |text, _, _| {
            let mut replaced = String::with_capacity(text.len() + best.len());
            replaced.push_str(&text[..range.start]);
            replaced.push_str(&best);
            replaced.push_str(&text[range.end..]);
            // The caret lands after the replacement, where the reader would be
            // after clicking a guess.
            let caret = range.start + best.len();
            textops::Edit {
                text: replaced,
                selection: caret..caret,
            }
        });
    }

    /// *Edit ▸ Spelling ▸ Toggle Continuous Spell Checking*: check while typing.
    ///
    /// CotEditor flips `NSTextView.isContinuousSpellCheckingEnabled`; the check
    /// itself then runs as the text changes. Here the switch decides whether
    /// [`Self::check_spelling`] runs after each edit, which is the same
    /// behaviour without a text-system hook.
    pub fn toggle_continuous_spell_checking(&mut self, cx: &mut Context<Self>) {
        self.settings.mode.continuous_spell_checking =
            !self.settings.mode.continuous_spell_checking;
        let enabled = self.settings.mode.continuous_spell_checking;
        crate::highlighter::set_continuous_spell_checking(enabled);
        let _ = self.settings.save();
        if enabled {
            self.check_spelling(cx);
        } else {
            // Turning it off clears what it drew, which is what AppKit does.
            crate::highlighter::set_misspellings(Vec::new());
            cx.notify();
        }
        self.sync_menu_gates(cx);
        self.set_status(
            if enabled {
                localization::t("Check spelling while typing is on")
            } else {
                localization::t("Check spelling while typing is off")
            },
            cx,
        );
    }

    /// *Edit ▸ Substitutions ▸ Smart Quotes* and its siblings: the four switches
    /// that decide whether typing substitutes as it goes.
    ///
    /// CotEditor's four toggles are `NSTextView` flags — `isAutomaticQuote-
    /// SubstitutionEnabled` and the rest — which AppKit reads from the text view
    /// on every keystroke. GPUI's editor has the same four switches
    /// (`set_automatic_quote_substitution` and friends), so these commands flip
    /// the setting and push it into every pane, which is what the AppKit flags
    /// do through the text system.
    ///
    /// `ToggleSmartInsertDelete` is the same shape: AppKit's
    /// `smartInsertDeleteEnabled` decides whether a delete widens over the
    /// whitespace around a word, and the editor has `set_smart_insert_delete`.
    pub fn toggle_substitution(
        &mut self,
        which: SubstitutionToggle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mode = &mut self.settings.mode;
        let enabled = match which {
            SubstitutionToggle::SmartQuotes => {
                mode.automatic_quote_substitution = !mode.automatic_quote_substitution;
                mode.automatic_quote_substitution
            }
            SubstitutionToggle::SmartDashes => {
                mode.automatic_dash_substitution = !mode.automatic_dash_substitution;
                mode.automatic_dash_substitution
            }
            SubstitutionToggle::TextReplacement => {
                mode.automatic_text_replacement = !mode.automatic_text_replacement;
                mode.automatic_text_replacement
            }
            SubstitutionToggle::SmartInsertDelete => {
                mode.smart_insert_delete = !mode.smart_insert_delete;
                mode.smart_insert_delete
            }
            SubstitutionToggle::AutomaticSpellingCorrection => {
                mode.automatic_spelling_correction = !mode.automatic_spelling_correction;
                mode.automatic_spelling_correction
            }
        };
        let mode = self.settings.mode;
        let _ = self.settings.save();
        // Every pane of every document, because the switch is a mode option: a
        // split pane is the same document and must substitute the same way.
        for document in &self.documents {
            for editor in document.editors() {
                editor.update(cx, |state, cx| {
                    state.set_automatic_quote_substitution(
                        mode.automatic_quote_substitution,
                        window,
                        cx,
                    );
                    state.set_automatic_dash_substitution(
                        mode.automatic_dash_substitution,
                        window,
                        cx,
                    );
                    state.set_smart_insert_delete(mode.smart_insert_delete, window, cx);
                });
            }
        }
        self.sync_menu_gates(cx);
        self.set_status(
            format!(
                "{}: {}",
                which.label(),
                if enabled {
                    localization::t("on")
                } else {
                    localization::t("off")
                }
            ),
            cx,
        );
    }

    /// *Format ▸ Writing Direction ▸ Left to Right* / *Right to Left*.
    ///
    /// CotEditor sets `NSTextView.baseWritingDirection` on the text view, which
    /// decides the edge every paragraph starts at. The setting is window-wide
    /// here, like the toolbar's direction button, and this pushes it into every
    /// open editor so the change is visible at once rather than on the next
    /// document.
    pub fn set_writing_direction(&mut self, direction: WritingDirection, cx: &mut Context<Self>) {
        if self.settings.window.writing_direction == direction {
            return;
        }
        self.settings.window.writing_direction = direction;
        let _ = self.settings.save();
        for document in &self.documents {
            for editor in document.editors() {
                editor.update(cx, |state, cx| {
                    Self::apply_writing_direction(state, direction, cx);
                });
            }
        }
        self.sync_menu_gates(cx);
        cx.notify();
    }

    /// *Edit ▸ Substitutions ▸ Replace Quotes*: straight quotes in the
    /// selection become curly ones, by the context around them.
    pub fn replace_quotes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_substitution(window, cx, textops::smart_quotes);
    }

    /// *Edit ▸ Substitutions ▸ Replace Dashes*: runs of hyphens in the
    /// selection become dashes.
    pub fn replace_dashes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_substitution(window, cx, textops::smart_dashes);
    }

    /// The replacement list *Replace Text* should use.
    ///
    /// Read from the system each time the command runs; the UI tests set it
    /// here because a test must not depend on the developer's Text Replacement
    /// list, and must not write to it either.
    fn text_replacements(&self) -> Option<Vec<textops::TextReplacement>> {
        #[cfg(feature = "ui-tests")]
        if let Some(replacements) = &self.text_replacements_override {
            return Some(replacements.clone());
        }
        crate::substitutions::text_replacements()
    }

    /// Supply the dictionary for the UI tests.
    #[cfg(feature = "ui-tests")]
    pub fn set_text_replacements(&mut self, replacements: Vec<textops::TextReplacement>) {
        self.text_replacements_override = Some(replacements);
    }

    /// *Edit ▸ Substitutions ▸ Replace Text*: apply the system's Text
    /// Replacement dictionary to the selection.
    ///
    /// The dictionary is read when the command runs rather than at launch, so
    /// an entry added in System Settings is picked up without restarting, and a
    /// machine without one reports that instead of silently doing nothing.
    pub fn replace_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_selection(cx).is_empty() {
            self.set_status(localization::t("Select something first"), cx);
            return;
        }
        let Some(replacements) = self.text_replacements() else {
            self.notice(
                localization::t("The system has no Text Replacement dictionary here"),
                cx,
            );
            return;
        };
        if replacements.is_empty() {
            self.notice(
                localization::t("The system Text Replacement list is empty"),
                cx,
            );
            return;
        }
        self.text_op(window, cx, |text, selection, _| {
            textops::replace_text(text, selection, &replacements)
        });
    }

    /// Apply a selection transform, complaining like *Straighten Quotes* does
    /// when there is nothing selected.
    fn run_substitution(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        transform: fn(&str, &Range<usize>) -> textops::Edit,
    ) {
        if self.active_selection(cx).is_empty() {
            self.set_status(localization::t("Select something first"), cx);
            return;
        }
        self.text_op(window, cx, |text, selection, _| transform(text, selection));
    }

    /// The *Custom…* surround sheet, and the command it runs.    ///
    /// CotEditor opens the sheet with the pair last used — `UserDefaults` under
    /// `beginCustomSurroundString` / `endCustomSurroundString` — and wraps the
    /// selection in whatever the sheet ends up holding. The pair is written
    /// back here rather than by the sheet, so the setting and the edit are one
    /// step from the workspace's point of view.
    pub fn custom_surround(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        begin: &str,
        end: &str,
    ) {
        self.settings.custom_surround_begin = begin.to_string();
        self.settings.custom_surround_end = end.to_string();
        let _ = self.settings.save();
        self.surround(window, cx, begin, end);
    }

    /// Wrap the selection in `open`/`close` — CotEditor's *Surround Selection
    /// With* commands, including the one the custom sheet drives.
    ///
    /// The delimiters go around the selection, not around the lines it touches:
    /// upstream's `surroundSelections(begin:end:)` hands
    /// `String.surround(in:begin:end:)` the selected *ranges*. With a bare
    /// caret the selection is an empty range, so the pair is inserted and the
    /// caret is left between its halves.
    pub fn surround(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        open: &str,
        close: &str,
    ) {
        let (open, close) = (open.to_string(), close.to_string());
        self.text_op(window, cx, move |text, selection, _| {
            textops::surround(text, selection, &open, &close)
        });
    }

    /// Sort the selection by a pattern sort key, as the sheet describes one.
    pub fn sort_lines_by(
        &mut self,
        key: &textops::SortKey,
        options: &textops::SortOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (key, options) = (key.clone(), options.clone());
        self.text_op(window, cx, move |text, selection, _| {
            textops::sort_lines(text, selection, &key, &options)
        });
    }

    /// The line the Pattern Sort sheet shows as its sample: the one the caret
    /// sits on, which is CotEditor's rule as well.
    fn sample_line(&self, cx: &App) -> SharedString {
        let Some(text) = self.active_text(cx) else {
            return SharedString::default();
        };
        let offset = self.active_selection(cx).start.min(text.len());
        let start = text[..offset].rfind('\n').map_or(0, |index| index + 1);
        let end = text[offset..]
            .find('\n')
            .map_or(text.len(), |index| offset + index);
        SharedString::from(text[start..end].to_string())
    }

    /// The *Custom…* surround sheet.
    ///
    /// Upstream's sheet has no title — it is a bare `beginSheet { … }` — so
    /// the title here is SubText's, named after the command that opens it. The
    /// two fields are seeded from the pair last used.
    pub fn surround_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = Workspace::weak(cx);
        let begin = self.settings.custom_surround_begin.clone();
        let end = self.settings.custom_surround_end.clone();
        let sheet = cx.new(|cx| SurroundSheet::new(workspace, &begin, &end, window, cx));
        window.open_dialog(cx, move |dialog, window, _| {
            let submit = sheet.clone();
            dialog
                .title(localization::t("Custom Surround"))
                // `Dialog::w` takes pixels, not a `Length`, so the interface
                // scale is applied by hand rather than by the layout engine.
                // 30 rem holds both field pairs side by side: 4 rem of label
                // plus 6 rem of field, twice, plus the gap and the padding.
                .w(window.rem_size() * 32.)
                .child(sheet.clone())
                // A footer, not buttons drawn by the sheet: a dialog without
                // one collapses to `min_h`, and the sheet's own button row was
                // being cut off. Enter reaches the dialog's own actions, so the
                // callbacks are installed there as well.
                .on_ok(move |_, _, cx| {
                    submit.update(cx, |sheet, cx| sheet.submit(cx));
                    true
                })
        });
    }

    /// The *Sort Lines by Pattern* sheet.
    pub fn pattern_sort_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sample = self.sample_line(cx);
        let workspace = Workspace::weak(cx);
        let sheet = cx.new(|cx| SortSheet::new(workspace, sample, window, cx));
        window.open_dialog(cx, move |dialog, window, _| {
            let submit = sheet.clone();
            dialog
                .title(localization::t("Sort Lines by Pattern"))
                // `Dialog::w` takes pixels, not a `Length`, so the interface
                // scale is applied by hand rather than by the layout engine.
                .w(window.rem_size() * 32.)
                .child(sheet.clone())
                // Enter and Escape reach the dialog's own actions, not the
                // buttons the sheet draws, so the callbacks are installed here
                // too. `submit` re-checks the key, so confirming an unfinished
                // pattern is a no-op rather than a surprise.
                .on_ok(move |_, _, cx| {
                    submit.update(cx, |sheet, cx| sheet.submit(cx));
                    true
                })
        });
    }

    /// Read the front document aloud, the way `NSTextView.startSpeaking(_:)`
    /// does: the selection when there is one, the whole buffer otherwise.
    ///
    /// A second Start replaces the first rather than layering two voices over
    /// each other, and a read-only document is read like any other — speaking
    /// is not editing, which is why AppKit enables it for a non-editable text
    /// view too.
    pub fn start_speaking(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.documents.get(self.active).map(|document| document.id) else {
            self.notice(localization::t("There is no text to speak"), cx);
            return;
        };
        let Some(text) = self.speaking_text(cx) else {
            self.notice(localization::t("There is no text to speak"), cx);
            return;
        };
        match self.speech.speak(&text) {
            Ok(()) => {
                self.speaking_document = Some(id);
                self.sync_menu_gates(cx);
                cx.notify();
            }
            Err(message) => self.notice(message, cx),
        }
    }

    /// Stop the speech this window started. Harmless when nothing is speaking.
    pub fn stop_speaking(&mut self, cx: &mut Context<Self>) {
        if self.speaking_document.take().is_some() || self.speech.is_speaking() {
            self.speech.stop();
            self.sync_menu_gates(cx);
            cx.notify();
        }
    }

    /// Swap in a recording engine, so the UI tests can check which text a
    /// command would read without making a sound.
    #[cfg(feature = "ui-tests")]
    pub fn set_speech_engine(&mut self, engine: Box<dyn crate::speech::SpeechEngine>) {
        self.speech.stop();
        self.speaking_document = None;
        self.speech = engine;
    }

    /// The text *Start Speaking* would read: the selection, or all of it.
    ///
    /// Empty text has nothing to say, and a whitespace-only selection is the
    /// same: reading spaces aloud is a long silence with no way to tell it from
    /// a broken synthesizer.
    fn speaking_text(&self, cx: &App) -> Option<String> {
        let text = self.active_text(cx)?;
        let selection = self.active_selection(cx);
        let (start, end) = (
            selection.start.min(text.len()),
            selection.end.min(text.len()),
        );
        let spoken = if start < end {
            text.get(start..end).unwrap_or_default()
        } else {
            text.as_str()
        };
        (!spoken.trim().is_empty()).then(|| spoken.to_string())
    }

    /// Whether speech started here is still going.
    ///
    /// The engine is asked rather than a flag being trusted: a child that ended
    /// on its own — the document was short, or the synthesizer was killed —
    /// must not leave *Start Speaking* looking busy forever.
    fn is_speaking(&mut self) -> bool {
        if self.speaking_document.is_some() && !self.speech.is_speaking() {
            self.speaking_document = None;
        }
        self.speaking_document.is_some()
    }

    /// The text the caret has selected, or empty when it is a bare caret.
    ///
    /// The *Edit Color Code* panel opens on this, the way CotEditor's does.
    fn selected_text(&self, cx: &App) -> String {
        let Some(text) = self.active_text(cx) else {
            return String::new();
        };
        let selection = self.active_selection(cx);
        let (start, end) = (
            selection.start.min(text.len()),
            selection.end.min(text.len()),
        );
        if start >= end {
            return String::new();
        }
        // `get` rather than `[..]`: a selection reported in the middle of a
        // multi-byte character would otherwise panic, and a panel opening on an
        // empty field is a better failure than a crash.
        text.get(start..end).unwrap_or_default().to_string()
    }

    /// The *Edit Color Code* panel.
    pub fn color_code_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.selected_text(cx);
        let kind = colorcode::ColorCodeType::from_raw_value(self.settings.color_code_type);
        let fallback = self.last_color_code_color;
        let workspace = Workspace::weak(cx);
        let sheet = cx.new(|cx| ColorSheet::new(workspace, &selected, kind, fallback, window, cx));
        window.open_dialog(cx, move |dialog, window, _| {
            let submit = sheet.clone();
            dialog
                .title(localization::t("Edit Color Code"))
                // `Dialog::w` takes pixels, not a `Length`, so the interface
                // scale is applied by hand rather than by the layout engine.
                .w(window.rem_size() * 32.)
                .child(sheet.clone())
                // Enter and Escape reach the dialog's own actions, not the
                // buttons the panel draws. Confirming something that is not a
                // colour code leaves the panel open with the reason in the
                // status bar, rather than closing on a no-op.
                .on_ok(move |_, _, cx| submit.update(cx, |sheet, cx| sheet.submit(cx)))
        });
    }

    /// Put a colour code at the caret, leaving it selected.
    ///
    /// The notation and the colour are remembered past the panel's lifetime:
    /// the notation is CotEditor's `colorCodeType`, which outlives the
    /// application, and the colour stands in for the shared `NSColorPanel`
    /// upstream keeps for the length of a session.
    pub fn insert_color_code(
        &mut self,
        code: &str,
        kind: colorcode::ColorCodeType,
        color: colorcode::Color,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.last_color_code_color = color;
        if self.settings.color_code_type != kind.raw_value() {
            self.settings.color_code_type = kind.raw_value();
            let _ = self.settings.save();
        }

        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        let editor = document.editor().clone();
        let code = code.to_string();
        // Deferred for the same reason every other text change is: `replace`
        // emits `Change`, and the subscription that follows the buffer back
        // into the document model must not run inside this update.
        window.defer(cx, {
            let code = code.clone();
            move |window, cx| {
                editor.update(cx, |state, cx| {
                    let start = state.selected_range().start;
                    state.replace(code.clone(), window, cx);
                    // CotEditor leaves the inserted code selected, so pressing
                    // Insert twice replaces the code rather than stacking two.
                    state.set_selected_range(start..start + code.len(), cx);
                });
            }
        });
        self.set_status(localization::tf("Inserted {}", &[&code]), cx);
    }

    // ---- multiple replace -------------------------------------------------

    /// The *Multiple Replace* sheet.
    ///
    /// CotEditor's panel is a window with a sidebar of named rule sets; SubText
    /// opens the rule table alone, as a dialog, because there is no set to name
    /// and no file to keep it in yet.
    pub fn multiple_replace_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = Workspace::weak(cx);
        let sheet = cx.new(|cx| MultipleReplaceSheet::new(workspace, window, cx));
        window.open_dialog(cx, move |dialog, window, _| {
            dialog
                .title(localization::t("Multiple Replace"))
                // `Dialog::w` takes pixels, not a `Length`, so the interface
                // scale is applied by hand rather than by the layout engine.
                .w(window.rem_size() * 34.)
                .child(sheet.clone())
                // The panel upstream is a window, and its way out is the window's
                // close button. A dialog needs the same affordance spelled out,
                // and `DialogClose` is the component that owns dismissing one.
                .footer(
                    // A plain `Button`, not `DialogClose`: the latter renders
                    // `div().size_full()`, so as the only child it becomes a
                    // full-width bar across the dialog instead of a button.
                    DialogFooter::new().child(
                        Button::new("multiple-replace-done")
                            .label(localization::t("Done"))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
                )
                // Enter reaches the dialog's confirm action, and there is
                // nothing here for it to confirm: *Replace All* is the button
                // that does the work, and it says so on its own.
                .on_ok(|_, _, _| false)
        });
    }

    /// Run the *Multiple Replace* rules over the active document.
    ///
    /// Returns how many matches were replaced, or `None` when there is no
    /// document to run them over. The sheet shows the number; the status bar
    /// gets it too, so the outcome is not lost if the sheet is behind.
    pub fn apply_multiple_replace(
        &mut self,
        definition: &multireplace::MultipleReplace,
        in_selection: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let text = self.active_text(cx)?;
        let selection = self.active_selection(cx);
        let line_ending = self
            .active_document()
            .map(|document| document.document.line_ending());

        let multireplace::Outcome {
            string,
            selected_range,
            count,
        } = definition.replace(&text, selection, in_selection, line_ending);
        if count == 0 {
            self.set_status(localization::t("No matches"), cx);
            return Some(0);
        }

        let editor = self.documents.get(self.active)?.editor().clone();
        // Deferred for the same reason every other text change is: `replace_all`
        // emits `Change`, and the subscription that follows the buffer back into
        // the document model must not run inside this update.
        window.defer(cx, move |window, cx| {
            editor.update(cx, |state, cx| {
                state.replace_all(string, window, cx);
                // Only a batch confined to a selection reports one; upstream
                // leaves the caret alone when the rules ran over the whole
                // document.
                if let Some(range) = selected_range {
                    state.set_selected_range(range, cx);
                }
            });
        });
        self.set_status(localization::tf("Replaced {} occurrence(s)", &[&count]), cx);
        Some(count)
    }

    /// Paint every match the *Multiple Replace* rules describe.
    ///
    /// Returns how many matches were found, or `None` when there is no
    /// document. The ranges go into the same channel the find bar uses, so
    /// *Find Next* steps through them afterwards — SubText's find bar does not
    /// paint its own matches either, and painting them here would be the first
    /// highlight in the application that nothing can turn off.
    pub fn highlight_multiple_replace(
        &mut self,
        definition: &multireplace::MultipleReplace,
        in_selection: bool,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let text = self.active_text(cx)?;
        let selection = self.active_selection(cx);
        let mut ranges = definition.find(&text, selection, in_selection);
        // `find` hands back the hits in rule order, which is the order upstream
        // returns them in; the caller that paints them sorts them first.
        ranges.sort_by_key(|range| range.start);
        let count = ranges.len();
        self.find.matches = ranges;
        self.find.current = None;
        cx.notify();
        Some(count)
    }

    /// Select the word under the caret or add the next matching selection.
    pub fn select_word(&mut self, cx: &mut Context<Self>) {
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let current = self.active_selection(cx);
        // Upstream's `selectWord(_:)` extends a non-empty selection to the next
        // occurrence of the same text, wrapping around from the top. Only an
        // empty selection picks the word at the caret.
        if !current.is_empty() {
            let Some(document) = self.documents.get(self.active) else {
                return;
            };
            let editor = document.editor();
            editor.update(cx, |state, cx| {
                let Some(selected) = text.get(current.clone()) else {
                    return;
                };
                let next = text[current.end..]
                    .match_indices(selected)
                    .map(|(index, _)| current.end + index)
                    .chain(
                        text[..current.start]
                            .match_indices(selected)
                            .map(|(index, _)| index),
                    )
                    .map(|start| start..start + selected.len())
                    .find(|candidate| {
                        state.selection_ranges().all(|range| {
                            candidate.end <= range.start || range.end <= candidate.start
                        })
                    });
                if let Some(next) = next {
                    state.add_selection_and_activate(next, cx);
                }
            });
            return;
        }
        let offset = current.start.min(text.len());
        // Upstream's `wordRange(at:)` selects one of its `additionalWordSeparators`
        // on its own when the insertion point is on it; otherwise the word stops
        // at such a separator. Selection has to agree with ⌥←/⌥→ (`.,:`).
        if let Some(separator @ ('.' | ',' | ':')) = text[offset..].chars().next() {
            self.set_selection(offset..offset + separator.len_utf8(), cx);
            return;
        }
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let start = text[..offset]
            .char_indices()
            .rev()
            .take_while(|(_, c)| is_word(*c))
            .last()
            .map_or(offset, |(index, _)| index);
        let end = text[offset..]
            .char_indices()
            .take_while(|(_, c)| is_word(*c))
            .last()
            .map_or(offset, |(index, c)| offset + index + c.len_utf8());
        if start == end {
            return;
        }
        self.set_selection(start..end, cx);
    }

    /// Select the whole line the caret sits on, as ⇧⌘A does.
    pub fn select_line(&mut self, cx: &mut Context<Self>) {
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let offset = self.active_selection(cx).start.min(text.len());
        let start = text[..offset].rfind('\n').map_or(0, |index| index + 1);
        let end = text[offset..]
            .find('\n')
            .map_or(text.len(), |index| offset + index);
        self.set_selection(start..end, cx);
    }

    /// Add a caret one line above or below the current one, at the same column.
    ///
    /// CotEditor's `selectColumnUp:` / `selectColumnDown:`, which call
    /// `addSelectedColumn(affinity:)`: the first adds an insertion point just
    /// above the topmost caret, the second just below the bottommost. The
    /// editor keeps multiple cursors (`add_selection` is the same call
    /// *Split Selection by Lines* already uses), so the run is real
    /// multi-cursor editing, not a rectangular selection drawn over the text.
    pub fn select_column(&mut self, up: bool, cx: &mut Context<Self>) {
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        let document_id = document.id;
        let editor = document.editor().clone();
        let cursor = editor.read(cx).cursor().min(text.len());

        // The document's own indentation, so a width chosen from the Format
        // menu is the one a column step counts in.
        let tab_width = self.active_indentation().1;
        // The rows the editor paints: soft wraps and folds included. They are
        // read from the display map only for the rows the step touches, so a
        // long document costs no more than a short one.
        let editor_state = editor.read(cx);
        let rows = VisualRows::new(editor_state.display_map(), &text);
        let walk = match self.column_walk {
            Some(walk)
                if walk.document == document_id
                    && (cursor == walk.top_offset || cursor == walk.bottom_offset) =>
            {
                walk
            }
            // A fresh run: the active caret is both ends, and its column is
            // the one the new carets will line up with.
            _ => {
                let row = rows.row_of(&text, cursor);
                let row_start = rows.span(&text, row).map_or(0, |span| span.start);
                ColumnWalk {
                    document: document_id,
                    column: textops::display_column(
                        &text[row_start..],
                        cursor.saturating_sub(row_start),
                        tab_width,
                    ),
                    top: row,
                    bottom: row,
                    top_offset: cursor,
                    bottom_offset: cursor,
                }
            }
        };
        let Some((offset, walk)) = column_target(&text, &rows, walk, tab_width, up) else {
            return;
        };
        editor.update(cx, |state, cx| state.add_selection(offset..offset, cx));
        self.column_walk = Some(walk);
        cx.notify();
    }

    /// The *Column Editor* sheet, seeded with the caret's display column.
    ///
    /// Notepad++'s command, not CotEditor's: CotEditor selects a column but
    /// has nothing that inserts one. The sheet's field counts from 1 because
    /// that is how the user counts; everything below works in the 0-based
    /// display columns [`textops::display_column`] reports.
    pub fn column_editor_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let selection = self.active_selection(cx);
        let tab_width = self.active_indentation().1;
        let offset = selection.start.min(text.len());
        let line_start = text[..offset]
            .rfind(['\n', '\r'])
            .map_or(0, |index| index + 1);
        let column =
            textops::display_column(&text[line_start..offset], offset - line_start, tab_width);
        let lines = textops::column_target_line_count(&text, &selection);

        let workspace = Workspace::weak(cx);
        let sheet =
            cx.new(|cx| ColumnEditorSheet::new(workspace, tab_width, column, lines, window, cx));
        window.open_dialog(cx, move |dialog, window, _| {
            let submit = sheet.clone();
            dialog
                .title(localization::t("Column Editor"))
                // `Dialog::w` takes pixels, not a `Length`, so the interface
                // scale is applied by hand rather than by the layout engine.
                .w(window.rem_size() * 32.)
                .child(sheet.clone())
                // Enter reaches the dialog's own action, not the sheet's
                // button; `submit` is installed here for the same reason as in
                // the other sheets.
                .on_ok(move |_, window, cx| {
                    submit.update(cx, |sheet, cx| sheet.submit(window, cx));
                    true
                })
        });
    }

    /// Insert at a display column on every selected line, as the *Column
    /// Editor* asks.
    pub fn insert_at_column(
        &mut self,
        request: textops::ColumnInsert,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.text_op(window, cx, move |text, selection, _| {
            textops::insert_at_column(text, selection, &request)
        });
    }

    /// Select the nearest enclosing bracketed region, delimiters included.
    ///
    /// Like the two commands above, this stays quiet when there is nothing to
    /// select: the caret sitting outside every pair is an ordinary state, not
    /// a failure worth interrupting the user over.
    pub fn select_enclosing_symbols(&mut self, cx: &mut Context<Self>) {
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let selection = self.active_selection(cx);
        let Some(range) = textops::range_of_enclosing_symbol_pair(
            &text,
            &selection,
            &textops::SymbolPair::ENCLOSING,
        ) else {
            return;
        };
        self.set_selection(range, cx);
    }

    /// ⌃⌘↑ — the outline entry before the caret's, as `Select Previous Outline
    /// Item` does.
    pub fn select_previous_outline_item(&mut self, cx: &mut Context<Self>) {
        self.step_outline_item(false, cx);
    }

    /// ⌃⌘↓ — the outline entry after the caret's.
    pub fn select_next_outline_item(&mut self, cx: &mut Context<Self>) {
        self.step_outline_item(true, cx);
    }

    /// Move the selection onto the neighbouring outline entry.
    ///
    /// CotEditor's `selectPreviousItem()` / `selectNextItem()`, which read the
    /// items off the syntax controller and so work whether or not the Outline
    /// inspector is on screen. `outline_entries` is only as fresh as that
    /// pane's last render, so this parses the outline again rather than
    /// reading it: one pass over the buffer, on a keystroke the user asked for
    /// by hand.
    ///
    /// Finding nothing is an ordinary state rather than a failure — upstream
    /// greys the menu item out, and a GPUI menu item cannot change with the
    /// caret — so the status bar says which way there is nothing to go, and
    /// the selection stays where it was. The text is untouched either way.
    fn step_outline_item(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some((text, _)) = self.outline_input(cx) else {
            return;
        };
        let selection = self.active_selection(cx);
        let entries = match self.active_document() {
            Some(document) => match self.syntaxes.by_name(&document.syntax) {
                Some(syntax) => crate::outline::entries(&text, syntax),
                None => Vec::new(),
            },
            None => return,
        };
        let item = if forward {
            crate::outline::next_item(&entries, &selection)
        } else {
            crate::outline::previous_item(&entries, &selection)
        };
        let Some(range) = item.map(|entry| entry.range.clone()) else {
            self.set_status(
                if forward {
                    "No next outline item"
                } else {
                    "No previous outline item"
                },
                cx,
            );
            return;
        };
        self.set_selection(range, cx);
    }

    /// Split the selection into one selection per line it covers, so the next
    /// keystroke lands on every line at once — CotEditor's ⌃L.
    ///
    /// The editor exposes only the active selection for reading, so this
    /// splits that one and adds the rest. A document already carrying several
    /// cursors therefore splits the active cursor and leaves the others where
    /// they are.
    pub fn split_selection_by_lines(&mut self, cx: &mut Context<Self>) {
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let selection = self.active_selection(cx);
        let ranges = textops::line_content_ranges(&text, &selection);
        let Some((first, rest)) = ranges.split_first() else {
            return;
        };
        let (first, rest) = (first.clone(), rest.to_vec());

        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        document.editor().update(cx, |state, cx| {
            state.set_selected_range(first, cx);
            for range in rest {
                state.add_selection(range, cx);
            }
        });
        cx.notify();
    }

    /// Insert `text` at the caret, replacing the selection.
    ///
    /// The two `Insert …` menu items use this: ⌘Y and ⌘¥ exist because a
    /// Japanese keyboard cannot type `\` or `¥` directly, so the menu has to
    /// stand in for a key the hardware does not have.
    pub fn insert_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        let editor = document.editor().clone();
        let text = text.to_string();
        // Deferred for the same reason the text operations are: `replace`
        // emits `Change`, and the subscription that follows the buffer back
        // into the document model must not run inside this update.
        window.defer(cx, move |window, cx| {
            editor.update(cx, |state, cx| state.replace(text, window, cx));
        });
    }

    pub fn show_unicode_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.active_editable() {
            return;
        }
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("U+1F600"));
        let preview_updates = cx.observe(&input, |_, _, cx| cx.notify());
        let submit = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.submit_unicode_input(window, cx);
            }
        });
        self.dismiss_unicode_input(window, cx);
        self.cancel_completion(cx);
        self.inspect_character = None;
        self.center_selection_when_settled(window, cx);
        let focus = input.focus_handle(cx);
        editor.update(cx, |state, cx| {
            state.set_selection_focus(Some(focus.clone()), cx)
        });
        focus.focus(window, cx);
        self.unicode_input = Some(UnicodeInput {
            editor,
            input,
            _preview_updates: preview_updates,
            _submit: submit,
        });
        cx.notify();
    }

    fn dismiss_unicode_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(panel) = self.unicode_input.take() {
            panel
                .editor
                .update(cx, |state, cx| state.set_selection_focus(None, cx));
            if self.active_editor() == Some(&panel.editor) {
                panel.editor.focus_handle(cx).focus(window, cx);
            }
            cx.notify();
        }
    }

    fn submit_unicode_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = &self.unicode_input else {
            return;
        };
        if !self.active_editable() || self.active_editor() != Some(&panel.editor) {
            self.dismiss_unicode_input(window, cx);
            return;
        }
        let Some(character) = charinfo::parse_code_point(&panel.input.read(cx).value()) else {
            return;
        };
        let editor = panel.editor.clone();
        panel
            .input
            .update(cx, |input, cx| input.set_value("", window, cx));
        let history = &mut self.settings.unicode_history;
        history.retain(|entry| *entry != character);
        history.push(character);
        history.drain(..history.len().saturating_sub(10));
        let _ = self.settings.save();
        window.defer(cx, move |window, cx| {
            editor.update(cx, |state, cx| {
                if state.is_editable() {
                    state.set_selected_range(state.selected_range(), cx);
                    state.replace(character.to_string(), window, cx);
                }
            });
        });
        cx.notify();
    }

    fn render_unicode_input(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let panel = self.unicode_input.as_ref()?;
        if self.active_editor() != Some(&panel.editor) || !self.active_editable() {
            return None;
        }
        let editor = panel.editor.read(cx);
        let anchor = editor
            .range_to_bounds(&editor.selected_range())
            .or_else(|| editor.cursor_layout().map(|(bounds, _)| bounds))?;
        let (glyph, label, valid) = match charinfo::parse_code_point(&panel.input.read(cx).value())
        {
            Some(character) => {
                let scalar = charinfo::ScalarInfo::of(character);
                let glyph = if subtext_core::line_ending::is_line_ending_char(character) {
                    " ".to_owned()
                } else {
                    character.to_string()
                };
                (glyph, scalar.name.unwrap_or(scalar.code_point), true)
            }
            None => ("⬚".into(), localization::t("Invalid code").into(), false),
        };
        let recents = self.settings.unicode_history.clone();
        let input = panel.input.clone();
        let workspace = cx.entity().downgrade();
        let menu = Button::new("unicode-input-recents")
            .icon(IconName::ChevronDown)
            .ghost()
            .xsmall()
            .accessibility_label(localization::t("Recents"))
            .dropdown_menu(move |mut menu, _, _| {
                menu = menu.item(PopupMenuItem::label(localization::t("Recents")));
                for &character in &recents {
                    let info = charinfo::ScalarInfo::of(character);
                    let input = input.clone();
                    let code = info.code_point.clone();
                    menu = menu.item(
                        PopupMenuItem::new(format!("{}  {}", code, info.display_name())).on_click(
                            move |_, window, cx| {
                                input.update(cx, |input, cx| {
                                    input.set_value(code.clone(), window, cx);
                                    input.focus_handle(cx).focus(window, cx);
                                });
                            },
                        ),
                    );
                }
                if recents.is_empty() {
                    return menu;
                }
                let workspace = workspace.clone();
                menu.separator().item(
                    PopupMenuItem::new(localization::t("Clear Recents")).on_click(
                        move |_, _, cx| {
                            let _ = workspace.update(cx, |this, cx| {
                                this.settings.unicode_history.clear();
                                let _ = this.settings.save();
                                cx.notify();
                            });
                        },
                    ),
                )
            });
        Some(
            Positioner::side(anchor)
                .placement(Placement::Top)
                .offset(window.rem_size() * 0.5)
                .margin(window.rem_size() * 0.5)
                .occlude()
                .child(
                    v_flex()
                        .id("unicode-input-panel")
                        .w(rems(12.))
                        .gap_2()
                        .p_3()
                        .popover_style(cx)
                        .shadow_md()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .when(!valid, |row| row.text_color(cx.theme().muted_foreground))
                                .child(div().min_w(rems(2.)).text_size(rems(1.625)).child(glyph))
                                .child(div().min_w_0().text_sm().child(label)),
                        )
                        .child(
                            h_flex()
                                .gap_1()
                                .items_center()
                                .child(menu)
                                .child(div().flex_1().min_w_0().child(Input::new(&panel.input))),
                        ),
                )
                .into_any_element(),
        )
    }

    // ---- snippets ---------------------------------------------------------

    /// Insert the snippet with this id over the selection.
    ///
    /// CotEditor's `insertSnippet(_:)`: expand the snippet against the selected
    /// text and the indentation of the line the selection starts on, replace
    /// the selection with the result, and leave the caret where the format's
    /// `<<<CURSOR>>>` token was. Returns whether a snippet with that id exists,
    /// which is what tells the menu dispatch that the command was recognised.
    ///
    /// The expansion itself is [`subtext_core::Snippet::insertion`], so the two
    /// subtleties — indent before splitting, split before substituting — are
    /// the ones the unit tests in `subtext-core` hold down.
    pub fn insert_snippet(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(snippet) = self
            .settings
            .snippets
            .iter()
            .find(|snippet| snippet.id == id)
        else {
            return false;
        };
        let Some(document) = self.documents.get(self.active) else {
            return false;
        };
        let editor = document.editor().clone();

        // One read of the buffer answers both questions the expansion asks, and
        // the buffer is the whole document: `EditorState::value` materialises
        // it, so asking twice would copy it twice.
        let (selected, start, indent) = {
            let state = editor.read(cx);
            let text = state.value().to_string();
            let selection = state.selected_range();
            let selected = text.get(selection.clone()).unwrap_or_default().to_string();
            let indent = subtext_core::snippets::indent_at(&text, selection.start).to_string();
            (selected, selection.start, indent)
        };

        // Upstream converts the snippet's line endings to the document's
        // before inserting: a snippet written with "\n" must not put LF into a
        // CRLF file (`insertSnippetWithCRLF`).
        let ending = document.document.line_ending();
        let insertion = snippet.insertion(&selected, &indent, ending);
        let caret = start + insertion.caret();
        let text = insertion.text;

        // Deferred for the same reason the text operations are: `replace` emits
        // `Change`, and the subscription that follows the buffer back into the
        // document model must not run inside this update. `replace` rather than
        // `set_value`, so ⌘Z undoes a snippet the way it undoes a keystroke.
        window.defer(cx, move |window, cx| {
            editor.update(cx, |state, cx| {
                state.replace(text, window, cx);
                state.set_selected_range(caret..caret, cx);
            });
        });
        true
    }

    /// Poll open local documents for external changes. Upstream receives these
    /// events from `NSFilePresenter`; SubText uses the same metadata poll as the
    /// dynamic Scripts menu and applies the selected conflict policy.
    fn poll_external_file_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::settings::DocumentConflictOption::{
            AskHowToResolve, KeepOpenVersion, UpdateToModifiedVersion,
        };
        use subtext_core::FileStatus::{Modified, Unchanged};

        let policy = self.settings.general.document_conflict_option;
        let can_ask = self.external_update_alert_pending.is_none() && !window.has_active_dialog(cx);
        let mut title_changed = false;
        let mut conflict = None;

        for (index, document) in self.documents.iter_mut().enumerate() {
            if document.remote {
                continue;
            }
            let status = document.document.file_status();
            if status == Unchanged || policy == KeepOpenVersion {
                document.last_external_revision = None;
                title_changed |= std::mem::take(&mut document.modified_on_disk);
            } else if status == Modified
                && (policy == UpdateToModifiedVersion || can_ask)
                && let Some(revision) = document.disk_revision()
                && document.last_external_revision != Some(revision)
            {
                document.last_external_revision = Some(revision);
                if policy == AskHowToResolve {
                    title_changed |= !std::mem::replace(&mut document.modified_on_disk, true);
                }
                conflict = Some((index, document.id, document.document.is_dirty()));
                break;
            }
        }

        if title_changed {
            self.refresh_menus(cx);
            cx.notify();
        }
        if let Some((index, id, dirty)) = conflict {
            match policy {
                AskHowToResolve => self.present_external_update_alert(id, dirty, window, cx),
                UpdateToModifiedVersion => self.reload_document_from_disk(index, window, cx),
                KeepOpenVersion => {}
            }
        }
    }

    /// Ask what to do after a live poll sees a new disk revision. Update is the
    /// default/OK action; cancelling keeps the open buffer and its title marker.
    fn present_external_update_alert(
        &mut self,
        id: DocumentId,
        dirty: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.external_update_alert_pending = Some(id);
        let title = SharedString::from(localization::t(if dirty {
            "The file has been changed by another application. There are also unsaved changes in SubText."
        } else {
            "The file has been changed by another application."
        }));
        let description = SharedString::from(localization::t(
            "Do you want to keep SubText's version or update it to the modified version?",
        ));
        let keep = SharedString::from(localization::t("Keep SubText's version"));
        let update = SharedString::from(localization::t("Update"));
        let workspace = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let reload = workspace.clone();
            let keep_workspace = workspace.clone();
            alert
                .title(title.clone())
                .description(description.clone())
                .show_cancel(true)
                .ok_text(update.clone())
                .cancel_text(keep.clone())
                .on_ok(move |_, window, cx| {
                    let _ = reload.update(cx, |workspace, cx| {
                        workspace.external_update_alert_pending = None;
                        if let Some(index) = workspace.find_document(id) {
                            workspace.reload_document_from_disk(index, window, cx);
                        }
                    });
                    true
                })
                .on_cancel(move |_, _, cx| {
                    let _ = keep_workspace.update(cx, |workspace, _| {
                        workspace.external_update_alert_pending = None;
                    });
                    true
                })
        });
    }

    /// Rebuild the menu bar, if anything it is built from has moved.
    ///
    /// Cheap to call from anywhere a document is opened, closed or switched: the
    /// comparison is what makes it a no-op the rest of the time, and a rebuild is
    /// a full `App::set_menus` over the whole bar.
    ///
    /// The tables — the syntax list, the theme list, the snippets — are not part
    /// of the comparison. They change only when the settings do, which is
    /// [`rebuild_menus`](Self::rebuild_menus).
    pub fn refresh_menus(&mut self, cx: &mut Context<Self>) {
        // Read before comparing. The Script menu is built from a folder the user
        // can add to at any time and there is no event to wait for, so one
        // `read_dir` per refresh is what notices a script that appeared or went;
        // the comparison is what keeps a folder that has not changed from
        // rebuilding the bar.
        let scripts = scripts::scan();
        let signature = menus::MenuSignature::of(
            self.menu_document(),
            self.theme.name.clone(),
            scripts.clone(),
            self.settings.recent_documents.clone(),
            self.settings.hidden_syntaxes.clone(),
            self.settings.recent_syntaxes.clone(),
            self.settings.command_shortcuts.clone(),
            self.menu_gates,
        );
        if self.menus_built_for.as_ref() == Some(&signature) {
            return;
        }
        self.scripts = scripts;
        self.menus_built_for = Some(signature);
        // A window in the background keeps its signature up to date but does
        // not touch the bar: the bar shows the front window's document, and
        // whichever window comes forward next clears its own cache and
        // installs its own state then.
        if !crate::bridge::may_build_menus(cx.entity().entity_id(), cx) {
            return;
        }
        crate::menus::install(cx, &self.menu_state());
    }

    /// The front document's outline, parsed on a background thread when the
    /// cache is cold.
    ///
    /// The cache is dropped by the two things that can make it wrong — an edit
    /// and a syntax change — and this is the only place a new parse starts: at
    /// most one in flight per document, and a result whose generation is no
    /// longer current is dropped on landing. While it is in flight the callers
    /// read an empty outline, which is one frame of a bar without entries
    /// rather than a frame that costs 112 ms.
    fn ensure_outline(&mut self, cx: &mut Context<Self>) -> Rc<Vec<OutlineEntry>> {
        let index = self.active;
        let Some(document) = self.documents.get(index) else {
            return Rc::new(Vec::new());
        };
        if let Some(outline) = &document.outline {
            return outline.clone();
        }
        if document.outline_pending {
            return Rc::new(Vec::new());
        }
        let syntax_name = document.syntax.clone();
        let text = document.editor().read(cx).value().to_string();
        let Some(syntax) = self.syntaxes.by_name(&syntax_name).cloned() else {
            return Rc::new(Vec::new());
        };
        self.outline_generation += 1;
        let generation = self.outline_generation;
        self.documents[index].outline_pending = true;

        cx.spawn(async move |this, cx| {
            let entries = cx
                .background_executor()
                .spawn(async move { crate::outline::entries(&text, &syntax) })
                .await;
            this.update(cx, |workspace, cx| {
                if let Some(document) = workspace.documents.get_mut(index) {
                    document.outline_pending = false;
                    // The document moved on while the parse ran: the next cold
                    // check starts a fresh one rather than showing a stale bar.
                    if workspace.outline_generation == generation {
                        document.outline = Some(Rc::new(entries));
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();

        Rc::new(Vec::new())
    }

    /// Keep the menu bar's editor-dependent items in step with the caret.
    ///
    /// The bar is a tree that is set once, so `Straighten Quotes`, the two
    /// outline items and the four comment items are built already greyed or
    /// already live. Rebuilding re-reads the script folder, so this compares
    /// first: one `MenuGates` per editor repaint, and a rebuild only when one
    /// of the conditions flips.
    /// The gates the menu bar is currently built from.
    ///
    /// Read by the UI tests, which check that a command is greyed rather than
    /// only that it is reachable.
    pub fn menu_gates(&self) -> menus::MenuGates {
        self.menu_gates
    }

    fn sync_menu_gates(&mut self, cx: &mut Context<Self>) {
        let selection = self.active_selection(cx);
        let entries = self.ensure_outline(cx);
        let editable = self
            .documents
            .get(self.active)
            .map(|document| document.editable)
            .unwrap_or(true);

        // Only the comment gates look at text, and `EditorState::value()`
        // materializes the whole buffer on every call. Read the rope instead
        // and copy just the lines the selection touches: a caret blink in a
        // 10 MB document must not copy 10 MB. A syntax without comment
        // delimiters cannot pass those gates, so Plain Text copies nothing.
        let document = self.documents.get(self.active);
        let delimiters = document
            .and_then(|document| self.syntaxes.by_name(&document.syntax))
            .map(Syntax::comment_delimiters)
            .unwrap_or_default();
        let contents = if delimiters.inline.is_some() || delimiters.block.is_some() {
            document
                .map(|document| {
                    let editor = document.editor().read(cx);
                    let rope = editor.text();
                    let start = selection.start.min(rope.len());
                    let end = selection.end.min(rope.len());
                    // The same probe `textops::line_contents_range` uses: a
                    // selection that stops just after a newline keeps the
                    // previous line, and the range ends before that newline.
                    let probe = if end > start { end - 1 } else { start };
                    let first = RopeExt::offset_to_point(rope, start).row;
                    let last = RopeExt::offset_to_point(rope, probe).row;
                    let range = RopeExt::line_start_offset(rope, first)
                        ..RopeExt::line_start_offset(rope, last) + RopeExt::line_len(rope, last);
                    rope.slice(range).to_string()
                })
                .unwrap_or_default()
        } else {
            String::new()
        };
        let mut gates = menus::MenuGates::for_editor_contents(
            &contents,
            &selection,
            &entries,
            &delimiters,
            editable,
        );
        gates.has_document = document.is_some();
        gates.can_speak = self.speaking_text(cx).is_some();
        gates.is_speaking = self.is_speaking();
        if gates == self.menu_gates {
            return;
        }
        self.menu_gates = gates;
        self.refresh_menus(cx);
    }

    /// Rebuild the menu bar and the key bindings unconditionally.
    ///
    /// The settings pane calls this after the snippet list is edited, where the
    /// document in front has not moved but the items under it have.
    pub fn rebuild_menus(&mut self, cx: &mut Context<Self>) {
        self.scripts = scripts::scan();
        let state = self.menu_state();
        self.menus_built_for = Some(state.signature());
        if !crate::bridge::may_build_menus(cx.entity().entity_id(), cx) {
            return;
        }
        crate::menus::install(cx, &state);
    }

    /// Everything the menu bar is built from, as it is right now.
    fn menu_state(&self) -> menus::MenuState {
        menus::MenuState {
            document: self.menu_document(),
            theme: self.theme.name.clone(),
            syntaxes: self.syntax_names(),
            hidden_syntaxes: self.settings.hidden_syntaxes.clone(),
            recent_syntaxes: self.settings.recent_syntaxes.clone(),
            command_shortcuts: self.settings.command_shortcuts.clone(),
            text_editing_shortcuts: self.settings.text_editing_shortcuts.clone(),
            themes: self.theme_names(),
            encoding_list: self.settings.encoding_list.clone(),
            snippets: self.settings.snippets.clone(),
            scripts: self.scripts.clone(),
            recent_documents: self.settings.recent_documents.clone(),
            gates: self.menu_gates,
        }
    }

    /// The frontmost document, as the menu bar needs to see it.
    fn menu_document(&self) -> Option<menus::DocumentState> {
        let document = self.active_document()?;
        Some(menus::DocumentState {
            syntax: document.syntax.to_string(),
            line_ending: document.document.line_ending(),
            // The pair, not the codec: a UTF-8 document with a byte-order mark
            // is not in the same encoding as one without, and upstream checks
            // one menu item for each.
            encoding: FileEncoding::of_document(
                document.document.encoding(),
                document.document.bom(),
            ),
        })
    }

    // ---- file drop --------------------------------------------------------

    /// Insert the text the dropped files stand for.
    ///
    /// CotEditor's `editorTextView(_:readDroppedURLs:)`, in the same order: the
    /// first file-drop item that answers to a dropped file's extension *and* to
    /// the document's syntax expands it, and a file no item answers to
    /// contributes its own absolute path — which is what a plain text view
    /// would have inserted, and what upstream falls back to.
    ///
    /// Returns whether the drop was handled at all, which is what upstream's
    /// delegate answer means. It is `true` for a drop that expands to nothing,
    /// so that a file the user deliberately described as empty does not fall
    /// through to the platform's own behaviour.
    ///
    /// Two things upstream does are absent here. A macOS `.textClipping` file
    /// is unpacked by AppKit and has no counterpart on the other two platforms,
    /// so it is not special-cased. And a dropped web address arrives as a
    /// `PathBuf`, because that is what GPUI hands over, so it is treated as the
    /// text of its own path rather than as a URL.
    pub fn drop_files(
        &mut self,
        paths: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if paths.is_empty() || self.settings.file_drop.is_empty() {
            return false;
        }
        let Some(document) = self.documents.get(self.active) else {
            return false;
        };
        let editor = document.editor().clone();
        let scope = document.syntax.to_string();
        let document_path = document.document.path().map(Path::to_path_buf);
        let ending = document.document.line_ending();

        let mut text = String::new();
        for path in paths {
            let extension = path
                .extension()
                .map(|part| part.to_string_lossy().into_owned());
            let item = self
                .settings
                .file_drop
                .iter()
                .find(|item| item.supports(extension.as_deref(), Some(&scope)));

            let Some(item) = item else {
                if !text.is_empty() {
                    text.push_str(ending.as_str());
                }
                text.push_str(&path.to_string_lossy());
                continue;
            };

            // The two things that need the file itself are read only when the
            // format asks for them, so dropping a folder of pictures into a
            // Markdown document does not read any of them.
            let mut file = DroppedFile::new(path, document_path.as_deref());
            if item.needs_content() {
                file = file.with_content(std::fs::read_to_string(path).ok());
            }
            if item.needs_image_size() {
                file = file.with_image_size(imagesize::read(path));
            }
            text.push_str(&item.drop_text(&file));
        }

        if text.is_empty() {
            return true;
        }

        // The format's own line breaks are the user's; which of them the file
        // uses is the document's.
        let text = line_ending::convert(&text, ending);
        window.defer(cx, move |window, cx| {
            editor.update(cx, |state, cx| state.replace(text, window, cx));
        });
        true
    }

    fn set_selection(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        document
            .editor()
            .update(cx, |state, cx| state.set_selected_range(range, cx));
        cx.notify();
    }

    /// Scroll the active editor so the caret sits in the middle of the view.
    ///
    /// Upstream's `centerSelectionInVisibleArea`. `EditorState` has no such
    /// call, but it does expose the caret's geometry from the last prepaint
    /// (`prepaint_caret_geometry`) and a public `set_scroll_offset` — which is
    /// enough to do it by hand: move the viewport by however far the caret is
    /// from the middle.
    ///
    /// The offset is applied after the next layout, so this reads the geometry
    /// of the frame that is on screen — a caller that has *just* moved the caret
    /// would centre where it used to be.
    pub fn center_selection(&mut self, cx: &mut Context<Self>) {
        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        let editor = document.editor().clone();
        editor.update(cx, |state, cx| {
            let Some(geometry) = state.prepaint_caret_geometry() else {
                return;
            };
            let caret = geometry.cursor_bounds();
            let viewport = geometry.input_bounds();
            if viewport.size.height <= px(0.) {
                return;
            }
            let centre = viewport.origin.y + viewport.size.height / 2.0;
            // `cursor_bounds` is measured against the content, not the window —
            // it does not move when the view scrolls — so putting the caret in
            // the middle is one subtraction: where the middle is, minus where
            // the caret is.
            let target = centre - caret.origin.y;
            let offset = state.scroll_offset();
            if (offset.y - target).abs() < px(0.5) {
                return;
            }
            state.set_scroll_offset(gpui_kit::point(offset.x, target), cx);
        });
    }

    /// Centre the caret once its geometry reflects a selection that was just
    /// set.
    ///
    /// [`center_selection`](Self::center_selection) reads the caret out of
    /// `prepaint_caret_geometry`, and that is filled in during a frame's
    /// prepaint — so it always describes the frame that is *already on screen*.
    /// Right after a `set_selection` the new caret is two frames away from
    /// being readable:
    ///
    /// 1. the notification schedules a frame — call it N — whose prepaint picks
    ///    up the new caret;
    /// 2. an `on_next_frame` callback runs *before* the frame it was registered
    ///    for, so the first one still sees the caret from before the selection;
    /// 3. the second one runs before N+1, by which point N has been prepared.
    ///
    /// Measured, not guessed: with one hop the offset landed on `0` — the
    /// geometry of the caret at the top of the document — and the view snapped
    /// back to the first line. With two it lands on the caret's own row. See
    /// §22.10 in `docs/PLAN.md`.
    fn center_selection_when_settled(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.on_next_frame(window, |_this, window, cx| {
            cx.on_next_frame(window, |this, _window, cx| this.center_selection(cx));
        });
    }

    /// Put the caret at the start of `line` (1-based) and scroll it into view.
    pub fn goto_line(&mut self, line: usize, cx: &mut Context<Self>) {
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let line = line.max(1);
        let offset = textops::offset_of_line(&text, line);
        self.set_selection(offset..offset, cx);
    }

    /// The Go to Line panel, in CotEditor's ⇧⌘L slot.
    pub fn goto_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(localization::t("Line number")));
        let weak = cx.entity().downgrade();
        let focus_input = input.clone();
        window.open_dialog(cx, move |dialog, window, cx| {
            if !focus_input.read(cx).focus_handle(cx).is_focused(window) {
                focus_input.focus_handle(cx).focus(window, cx);
            }
            let weak = weak.clone();
            let input_value = input.clone();
            let go_value = input.clone();
            // `button_props` wires Enter and Escape to the dialog's own
            // actions but renders nothing on a plain `Dialog`, so the footer
            // is built here as well — otherwise the panel would be a field
            // with no visible way to confirm it.
            let footer_weak = weak.clone();
            let footer = h_flex()
                .w_full()
                .gap_2()
                .justify_end()
                .child(
                    Button::new("goto-cancel")
                        .label(localization::t("Cancel"))
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                )
                .child(
                    Button::new("goto-apply")
                        .primary()
                        .label(localization::t("Go"))
                        .on_click(move |_, window, cx| {
                            let raw = go_value.read(cx).value().to_string();
                            let line = raw.trim().parse::<usize>().unwrap_or(1);
                            footer_weak
                                .update(cx, |workspace, cx| workspace.goto_line(line, cx))
                                .ok();
                            window.close_dialog(cx);
                        }),
                );
            dialog
                .title(localization::t("Go to Line"))
                // `Dialog::w` takes pixels, not a `Length`, so the interface
                // scale is applied by hand rather than by the layout engine.
                .w(window.rem_size() * 20.)
                .child(Input::new(&input))
                .footer(footer)
                .on_ok(move |_, _, cx| {
                    let raw = input_value.read(cx).value().to_string();
                    let line = raw.trim().parse::<usize>().unwrap_or(1);
                    weak.update(cx, |workspace, cx| workspace.goto_line(line, cx))
                        .ok();
                    true
                })
        });
    }

    // ---- find ------------------------------------------------------------

    /// The options the find bar should search with.
    pub fn find_options(&self) -> finder::FindOptions {
        self.settings.find_options()
    }

    /// The query, straight from the find field.
    fn query(&self, cx: &App) -> String {
        self.find_query.read(cx).value().to_string()
    }

    fn replacement(&self, cx: &App) -> String {
        self.find_replacement.read(cx).value().to_string()
    }

    /// The find panel's two fields.
    ///
    /// The panel reads them rather than owning them: every find command in the
    /// menu works on the same query, and two `InputState`s would be two answers
    /// to "what is being searched for".
    pub fn find_fields(&self) -> (Entity<InputState>, Entity<InputState>) {
        (self.find_query.clone(), self.find_replacement.clone())
    }

    /// What the last search found: how many matches, which one is current, and
    /// the error if the query could not be compiled.
    pub fn find_status(&self) -> (usize, usize, Option<String>) {
        (
            self.find.matches.len(),
            self.find.current.map_or(0, |index| index + 1),
            self.find.error.clone(),
        )
    }

    /// The document window, for the views that live in a window of their own.
    pub fn document_window(&self) -> Option<AnyWindowHandle> {
        self.find_window_owner
    }

    /// The window this workspace is the root view of.
    ///
    /// This is the address other windows use to run something here: a sheet in
    /// another window can `update` the entity, but only a `&mut Window` can
    /// paint or re-apply editor options, and the window has to be the one the
    /// workspace is drawn in — see the field's comment for why `update_in`
    /// cannot supply it.
    pub fn window_handle(&self) -> AnyWindowHandle {
        self.window_handle
    }

    /// Run `f` on this workspace in the window it is drawn in.
    ///
    /// The way a view in *another* window — the settings window and the sheets
    /// it presents — changes something that needs a `&mut Window`: the
    /// document window has to be addressed by handle, because an entity's
    /// "current window" is the last one that read it, which is the window
    /// making the request, and that window is on the update stack while it
    /// handles the event that led here. `WeakEntity::update_in` resolves to
    /// exactly that window and is therefore refused; the failure is silent.
    ///
    /// Returns whether the update ran, so callers can skip refreshing a view
    /// that already has the new state.
    pub fn update_in_own_window(
        workspace: &WeakEntity<Self>,
        cx: &mut App,
        update: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> bool {
        let Ok(handle) = workspace.read_with(cx, |workspace, _| workspace.window_handle()) else {
            return false;
        };
        let workspace = workspace.clone();
        handle
            .update(cx, move |_, window, cx| {
                workspace
                    .update(cx, |workspace, cx| update(workspace, window, cx))
                    .is_ok()
            })
            .unwrap_or(false)
    }

    /// `Edit ▸ Find ▸ Find…` (⌘F) and *Find and Replace…* (⌥⌘F).
    ///
    /// Upstream's `FindPanelController` is an `NSPanel` — a floating utility
    /// window titled *Find & Replace* — rather than a bar in the document
    /// window, and it is shared: a second ⌘F brings the same panel forward
    /// instead of opening a second one. The panel shows both fields either
    /// way, so the two commands differ only in which field the caret lands in.
    pub fn show_find(&mut self, show_replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        let owner = window.window_handle();
        if let Some(handle) = self.find_window {
            if handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
            {
                self.find_window_owner = Some(owner);
                self.remember_find_frame(cx);
                // `refresh_matches` drops the previous Find All's rows, so a
                // panel that was left open with the result table showing comes
                // back collapsed and at the collapsed height.
                self.refresh_matches(cx);
                self.resize_find_panel(cx);
                self.focus_find_field(handle, show_replace, cx);
                return;
            }
            self.find_window = None;
        }

        self.find_window_owner = Some(owner);
        self.refresh_matches(cx);

        let weak = cx.entity().downgrade();
        // The frame is read before the defer: the closure must not borrow
        // `self`, and the value cannot change between here and the next tick
        // in any way the panel did not already account for.
        let saved_frame = self.settings.find_panel_frame;
        cx.defer(move |cx| {
            if weak.upgrade().is_none() {
                return;
            }
            // Reopen at the frame the user left the panel at — upstream's
            // `windowFrameAutosaveName`. A stored frame without a screen to
            // hold it is the platform's problem there; GPUI clamps a windowed
            // frame on its own as well.
            let window_bounds = match saved_frame {
                Some([x, y, width, height]) => WindowBounds::Windowed(gpui_kit::Bounds {
                    origin: gpui_kit::point(px(x), px(y)),
                    size: gpui_kit::size(px(width), px(height)),
                }),
                None => WindowBounds::centered(
                    None,
                    gpui_kit::size(px(FIND_PANEL_WIDTH), px(FIND_PANEL_HEIGHT)),
                    cx,
                ),
            };
            let options = WindowOptions {
                // A utility window is a short column of rows, so it opens at
                // the size those rows need rather than filling the screen, and
                // the minimum is the width below which the button row wraps.
                window_bounds: Some(window_bounds),
                window_min_size: Some(gpui_kit::size(px(FIND_PANEL_MIN_WIDTH), px(150.))),
                ..Default::default()
            };
            let panel = weak.clone();
            let focus = weak.clone();
            let opened = gpui_kit::open_window(options, cx, move |window, cx| {
                let view = cx.new(|cx| FindPanel::new(panel, window, cx));
                // Upstream makes the find text view the panel's initial first
                // responder, so the caret is in the field the moment the panel
                // appears. It has to be done *here*: the panel's window is the
                // only one that can hold a handle it draws.
                focus
                    .update(cx, |workspace, cx| {
                        workspace.focus_find_field_in(window, show_replace, cx);
                    })
                    .ok();
                view
            });
            weak.update(cx, |workspace, cx| match opened {
                Ok((handle, _)) => {
                    workspace.find_window = Some(handle);
                    // The panel opens at the collapsed height, but a *Find All*
                    // can run before this window exists — the window is created
                    // in this very defer — so the size the results ask for is
                    // applied here rather than only where the results change.
                    workspace.resize_find_panel(cx);
                }
                Err(error) => workspace.set_status(error.to_string(), cx),
            })
            .ok();
        });
    }

    /// Put the caret in one of the panel's two fields, in the panel's window.
    ///
    /// A focus handle belongs to the window that focused it. Focusing the query
    /// from the document window — which is where every find command is invoked
    /// from — would leave the panel's field unfocused and the document window
    /// holding a handle it does not draw.
    fn focus_find_field(&self, panel: AnyWindowHandle, show_replace: bool, cx: &mut Context<Self>) {
        let weak = cx.entity().downgrade();
        panel
            .update(cx, move |_, window, cx| {
                weak.update(cx, |workspace, cx| {
                    workspace.focus_find_field_in(window, show_replace, cx);
                })
                .ok();
            })
            .ok();
    }

    /// Put the caret in one of the panel's two fields, given the panel's window.
    fn focus_find_field_in(&self, window: &mut Window, show_replace: bool, cx: &mut Context<Self>) {
        let field = if show_replace {
            self.find_replacement.clone()
        } else {
            self.find_query.clone()
        };
        field.update(cx, |state, cx| state.focus_handle(cx).focus(window, cx));
    }

    /// Run the current query and remember where the matches are.
    ///
    /// The result rows are dropped rather than rebuilt: they belong to one
    /// *Find All* pass, and a stale row would point at a range the new query
    /// never produced. Upstream collapses the result view on the same events.
    pub fn refresh_matches(&mut self, cx: &mut Context<Self>) {
        let was_open = self.find.results_open;
        self.find.results.clear();
        self.find.capture_matches.clear();
        // The rows are about to be rebuilt, so no selection can survive: the
        // same pass upstream prunes stale ids with. The replace message also
        // dies with its query, upstream's `onChange(of: findString)`.
        self.find_selected_ranges.clear();
        self.find_selection_anchor = None;
        self.find.replace_result = None;
        self.find.results_open = false;
        if was_open {
            self.resize_find_panel(cx);
        }
        self.run_search(cx);
    }

    /// Search again without touching the *Find All* result table — upstream's
    /// `incrementalSearch`. It updates the match state only: the rows belong
    /// to the last *Find All* pass and keep showing it.
    ///
    /// Upstream's `shouldSearchIncrementally` gates this the same way: the
    /// setting is on, the search is not scoped to the selection, and the query
    /// is neither empty nor (for a regex) invalid.
    pub fn incremental_search(&mut self, cx: &mut Context<Self>) {
        // Every keystroke restarts the timer, and a query that cannot be
        // searched cancels it outright — upstream's `findTask?.cancel()`.
        self.incremental_auto = None;
        if !self.incremental_search_applies(cx) {
            return;
        }
        self.incremental_auto = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(INCREMENTAL_SEARCH_DELAY)
                .await;
            this.update(cx, |workspace, cx| {
                if workspace.incremental_search_applies(cx) {
                    workspace.run_incremental_search(cx);
                }
            })
            .ok();
        }));
    }

    /// The guards upstream applies before an incremental pass.
    fn incremental_search_applies(&self, cx: &App) -> bool {
        if !self.settings.find_searches_incrementally || self.settings.find_in_selection {
            return false;
        }
        let query = self.query(cx);
        if query.is_empty() {
            return false;
        }
        // An invalid regex would only clear the state on every keystroke;
        // upstream's guard skips the search instead.
        if self.settings.find_regex && finder::Searcher::new(&query, &self.find_options()).is_err()
        {
            return false;
        }
        true
    }

    /// One incremental pass — upstream's `find(forward: true, isIncremental: true)`.
    ///
    /// It searches, moves the caret to the match at or after it, and flashes
    /// that match. The *current match* index stays unset: upstream passes
    /// `matchedRange = nil` for an incremental pass, so the panel keeps
    /// reporting the count while the caret moves.
    fn run_incremental_search(&mut self, cx: &mut Context<Self>) {
        self.run_search(cx);
        // Upstream marks every match while the query is being typed:
        // `client.updateBackgroundColor(.unemphasizedSelectedTextBackgroundColor,
        // ranges: matches)`. The marks go away with the panel (see the
        // window-closed observer) or when the query is emptied.
        let matches = self.find.matches.clone();
        self.set_editor_marks(&matches, cx);
        let selection = self.active_selection(cx);
        // A match starting at the caret counts as the one to show — upstream's
        // `includingSelection`, which is what keeps typing on the same match
        // instead of skipping past it.
        let mut next = self
            .find
            .matches
            .iter()
            .find(|range| range.start >= selection.start)
            .cloned();
        if next.is_none() && self.settings.find_wrap_around {
            next = self.find.matches.first().cloned();
        }
        let Some(range) = next else {
            return;
        };
        self.set_selection(range.clone(), cx);
        self.flash_find_indicator(range, cx);
    }

    /// The search itself, shared by the full refresh and the incremental one.
    fn run_search(&mut self, cx: &mut Context<Self>) {
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let query = self.query(cx);
        if query.is_empty() {
            self.find.matches.clear();
            self.find.capture_matches.clear();
            self.find.current = None;
            self.find.error = None;
            self.clear_editor_marks(cx);
            cx.notify();
            return;
        }
        // *In Selection* narrows the scope rather than the pattern: the
        // matches come back as offsets into the whole buffer either way, so
        // nothing downstream has to know the search was bounded.
        let selection = self.active_selection(cx);
        let scope = if self.settings.find_in_selection && !selection.is_empty() {
            selection
        } else {
            0..text.len()
        };
        match finder::Searcher::new(&query, &self.find_options()) {
            Ok(searcher) => {
                self.find.capture_matches = searcher.find_all_with_captures(&text, &scope);
                self.find.matches = self
                    .find
                    .capture_matches
                    .iter()
                    .map(|captures| captures[0].clone().expect("group 0 always participates"))
                    .collect();
                self.find.error = None;
                if self
                    .find
                    .current
                    .is_some_and(|index| index >= self.find.matches.len())
                {
                    self.find.current = None;
                }
            }
            Err(error) => {
                self.find.matches.clear();
                self.find.capture_matches.clear();
                self.find.error = Some(error.to_string());
            }
        }
        cx.notify();
    }

    fn select_match(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(range) = self.find.matches.get(index).cloned() else {
            return;
        };
        self.find.current = Some(index);
        self.set_selection(range.clone(), cx);
        self.flash_find_indicator(range, cx);
    }

    /// Flash a range the way `NSTextView.showFindIndicator(for:)` does.
    ///
    /// Upstream calls this from four places: after a successful find step,
    /// after a click in the *Find All* list, after a folder-find hit, and for
    /// each matched bracket when the caret jumps to its pair. The mark is a
    /// background behind the glyphs, so the text keeps its own colour.
    fn flash_find_indicator(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        // A second find inside the first one's lifetime must not have its mark
        // faded out by the older timer, so each flash takes a number and only
        // the holder of the current one touches the decoration.
        self.find_indicator = self.find_indicator.wrapping_add(1);
        let generation = self.find_indicator;
        self.paint_find_indicator(&range, 1.0, cx);

        cx.spawn(async move |this, cx| {
            for factor in FIND_INDICATOR_FADE {
                cx.background_executor().timer(FIND_INDICATOR_STEP).await;
                let alive = this
                    .update(cx, |workspace, cx| {
                        if workspace.find_indicator != generation {
                            return;
                        }
                        workspace.paint_find_indicator(&range, factor, cx);
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    /// Paint the indicator at `factor` of its full strength.
    ///
    /// `0.0` clears it, which is the last fade step. The decoration lives on the
    /// pane — so a split pane only marks its own — and every step replaces the
    /// range's style rather than adding to it.
    fn paint_find_indicator(&mut self, range: &Range<usize>, factor: f32, cx: &mut Context<Self>) {
        let Some(indicator) = self
            .documents
            .get(self.active)
            .map(|document| document.panes[document.active_pane].indicator.clone())
        else {
            return;
        };
        if factor <= 0. {
            indicator.clear(cx);
            return;
        }
        let style = gpui_kit::HighlightStyle {
            background_color: Some(cx.theme().yellow.opacity(FIND_INDICATOR_OPACITY * factor)),
            ..Default::default()
        };
        indicator.set(
            vec![gpui_kit::base::input::TextDecoration::new(
                range.clone(),
                style,
            )],
            cx,
        );
    }

    /// Flash the bracket that pairs with the one just typed.
    ///
    /// Upstream's `highlightMatchingSymbol`, which runs on every selection
    /// change while `highlightsBraces` is on. The editor reports *edits*, not
    /// caret moves, so this fires when the text changes and the caret then sits
    /// right after a bracket — which is the case the feature is for: typing
    /// `(` leaves the caret inside the pair, and the `)` lights up.
    ///
    /// Only `()`, `{}` and `[]` are considered, as upstream does here; quotes
    /// need the double-delimiter scan and a syntax of their own, and that path
    /// upstream feeds a different candidate list.
    fn flash_matching_bracket(&mut self, cx: &mut Context<Self>) {
        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        let selection = document.editor().read(cx).selected_range();

        // Answering "did the caret move at all" is one range compare; a repaint
        // that did not move it — the blink, a scroll — stops here and never
        // scans for a pair.
        if self.matching_bracket_selection.as_ref() == Some(&selection) {
            return;
        }
        self.matching_bracket_selection = Some(selection.clone());

        let pair = self.matching_bracket_at_caret(&selection, cx);
        // A caret that walks along the same pair — one arrow key at a time past
        // `foo(bar)` — must not restart the fade on every step. Leaving the pair
        // clears the record, so coming back to it flashes again.
        if self.matching_bracket == pair {
            return;
        }
        self.matching_bracket = pair.clone();
        // *Highlight braces* gates the matching-brace cue. The pair is still
        // tracked so turning the setting back on does not wait for the caret to
        // leave and re-enter it.
        if let Some(range) = pair.filter(|_| self.settings.edit.highlight_braces) {
            self.flash_find_indicator(range, cx);
        }
    }

    /// The pair a collapsed caret sits beside, if it sits beside one.
    ///
    /// Read straight off the editor rather than through `active_text`, which
    /// copies the buffer.
    fn matching_bracket_at_caret(
        &self,
        selection: &std::ops::Range<usize>,
        cx: &App,
    ) -> Option<std::ops::Range<usize>> {
        if !selection.is_empty() || selection.start == 0 {
            return None;
        }
        let document = self.documents.get(self.active)?;
        let state = document.editor().read(cx);
        let text = state.value();
        let caret = selection.start;
        if caret > text.len() {
            return None;
        }
        let (start, _) = text[..caret].char_indices().next_back()?;
        textops::matching_symbol_pair(&text, start, &textops::SymbolPair::BRACES)
    }

    /// The active pane's marks collection.
    fn marks_collection(&self) -> Option<gpui_kit::base::input::TextDecorationCollection> {
        self.documents
            .get(self.active)
            .map(|document| document.panes[document.active_pane].marks.clone())
    }

    /// Paint `ranges` with the unemphasized-selection tint.
    ///
    /// This is upstream's `updateBackgroundColor(.unemphasizedSelectedText‌BackgroundColor,
    /// ranges:)` — the grey macOS puts behind every match while an incremental
    /// search is running, and behind every character the warnings inspector
    /// lists. The tint is the theme's selection colour used as a **text
    /// background**, so the glyphs keep their own colour.
    fn set_editor_marks(&mut self, ranges: &[Range<usize>], cx: &mut Context<Self>) {
        let style = gpui_kit::HighlightStyle {
            background_color: Some(cx.theme().muted),
            ..Default::default()
        };
        let Some(marks) = self.marks_collection() else {
            return;
        };
        marks.set(
            ranges
                .iter()
                .cloned()
                .map(|range| gpui_kit::base::input::TextDecoration::new(range, style))
                .collect(),
            cx,
        );
    }

    /// Drop the marks, if there are any.
    fn clear_editor_marks(&mut self, cx: &mut Context<Self>) {
        if let Some(marks) = self.marks_collection() {
            marks.clear(cx);
        }
    }
    /// The active pane's instance-highlight collection.
    fn instances_collection(&self) -> Option<gpui_kit::base::input::TextDecorationCollection> {
        self.documents
            .get(self.active)
            .map(|document| document.panes[document.active_pane].instances.clone())
    }

    /// Paint the ranges with the selection-instance tint.
    fn set_editor_instances(&mut self, ranges: &[Range<usize>], cx: &mut Context<Self>) {
        let style = gpui_kit::HighlightStyle {
            background_color: Some(cx.theme().yellow),
            ..Default::default()
        };
        let Some(collection) = self.instances_collection() else {
            return;
        };
        collection.set(
            ranges
                .iter()
                .cloned()
                .map(|range| gpui_kit::base::input::TextDecoration::new(range, style))
                .collect(),
            cx,
        );
        self.instance_ranges = ranges.to_vec();
    }

    /// Drop the instance highlights, if any are painted.
    fn clear_editor_instances(&mut self, cx: &mut Context<Self>) {
        if self.instance_ranges.is_empty() {
            return;
        }
        if let Some(collection) = self.instances_collection() {
            collection.clear(cx);
        }
        self.instance_ranges.clear();
    }

    /// Every occurrence of the selected text but the selection itself, left to
    /// right and non-overlapping, capped at INSTANCE_HIGHLIGHT_LIMIT.
    fn instance_ranges(text: &str, selection: &Range<usize>) -> Vec<Range<usize>> {
        let Some(needle) = text.get(selection.clone()) else {
            return Vec::new();
        };
        if needle.is_empty() {
            return Vec::new();
        }
        text.match_indices(needle)
            .map(|(start, _)| start..start + needle.len())
            .filter(|range| range != selection)
            .take(INSTANCE_HIGHLIGHT_LIMIT)
            .collect()
    }

    /// CotEditor's invalidateInstanceHighlights + delayed highlightInstances.
    ///
    /// Runs on every selection change (the editor repaints, and the pane's
    /// observer defers to here). Schedules a timer that paints every instance of
    /// the selected text after the settings' delay, replacing any timer still
    /// pending; a superseded timer is dropped (cancelled), so only the newest
    /// selection paints.
    fn refresh_selection_instances(&mut self, cx: &mut Context<Self>) {
        if !self.settings.edit.highlight_selection_instance {
            self.instance_task = None;
            self.instance_selection = None;
            self.clear_editor_instances(cx);
            return;
        }
        let selection = self.active_selection(cx);
        // The same selection as the last request keeps its pending/applied paint.
        if !selection.is_empty() && self.instance_selection.as_ref() == Some(&selection) {
            return;
        }
        let qualifies = !selection.is_empty()
            && selection.end.saturating_sub(selection.start) <= INSTANCE_SELECTION_LIMIT
            && self
                .active_text(cx)
                .and_then(|text| {
                    text.get(selection.clone())
                        .map(|selected| !selected.chars().any(char::is_whitespace))
                })
                .unwrap_or(false);
        if !qualifies {
            self.instance_task = None;
            self.instance_selection = None;
            self.clear_editor_instances(cx);
            return;
        }
        self.instance_selection = Some(selection);
        self.instance_generation = self.instance_generation.wrapping_add(1);
        let generation = self.instance_generation;
        let delay = self
            .settings
            .edit
            .selection_instance_highlight_delay
            .max(0.0);
        self.instance_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs_f32(delay))
                .await;
            this.update(cx, |workspace, cx| {
                workspace.apply_instance_highlight(generation, cx);
            })
            .ok();
        }));
    }

    /// The timer's callback: paint the instances if it is still the newest
    /// selection and the settings still ask for them.
    fn apply_instance_highlight(&mut self, generation: u64, cx: &mut Context<Self>) {
        if generation != self.instance_generation
            || !self.settings.edit.highlight_selection_instance
        {
            return;
        }
        let Some(expected) = self.instance_selection.clone() else {
            return;
        };
        if self.active_selection(cx) != expected {
            return;
        }
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let ranges = Self::instance_ranges(&text, &expected);
        if ranges.is_empty() {
            self.clear_editor_instances(cx);
        } else {
            self.set_editor_instances(&ranges, cx);
        }
    }

    /// Step through the matches, wrapping at either end when the settings say
    /// to — CotEditor's default is to wrap.
    pub fn find_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        // Every find command lands the query in the history, matched or not —
        // upstream notes it after the beep as well; only the empty string is
        // skipped, which the append guard handles.
        self.note_find_history(cx);
        if self.find.matches.is_empty() {
            self.refresh_matches(cx);
        }
        if self.find.matches.is_empty() {
            self.set_status(localization::t("No matches"), cx);
            return;
        }
        let count = self.find.matches.len();
        let next = match self.find.current {
            Some(current) if forward => (current + 1) % count,
            Some(current) => (current + count - 1) % count,
            None if forward => 0,
            None => count - 1,
        };
        self.select_match(next, cx);
        let label = format!("Match {} of {count}", next + 1);
        self.set_status(label, cx);
    }

    /// `Find All ▸ Select All` — put every match into the editor's selections.
    ///
    /// Upstream's `selectAllMatches`: it re-runs the search, assigns every
    /// matched range as a selection, and reports the count. The editor has
    /// supported multiple selections all along (`add_selection`); what was
    /// missing was a command that fills them, which is why this item spent its
    /// first rounds greyed out.
    pub fn select_all_find_matches(&mut self, cx: &mut Context<Self>) {
        self.run_search(cx);
        let matches = self.find.matches.clone();
        if matches.is_empty() {
            self.set_status(localization::t("No matches"), cx);
            return;
        }
        let count = matches.len();
        let Some(document) = self.active_document() else {
            return;
        };
        let editor = document.editor().clone();
        editor.update(cx, |state, cx| {
            // The first one replaces whatever was selected; the rest are added,
            // which is how the editor models several ranges at once.
            state.set_selected_range(matches[0].clone(), cx);
            for range in &matches[1..] {
                state.add_selection(range.clone(), cx);
            }
        });
        self.note_find_history(cx);
        self.set_status(localization::tf("{} match(es) selected", &[&count]), cx);
    }

    /// Select every match, which is what "Find All" does in CotEditor.
    ///
    /// It is also the only command that fills the result table, and the only
    /// one that opens the middle section of the panel — upstream collapses it
    /// again as soon as the panel closes, and leaves it collapsed when nothing
    /// was found.
    pub fn find_all(&mut self, cx: &mut Context<Self>) {
        self.refresh_matches(cx);
        let count = self.find.matches.len();
        if count == 0 {
            self.set_status(localization::t("No matches"), cx);
            return;
        }
        if let Some(text) = self.active_text(cx) {
            // The rows carry their capture-group ranges: the table paints each
            // group with the decomposed highlighter colours, group 0 included,
            // exactly as upstream builds the attributed line string.
            self.find.results =
                findresult::match_lines_with_captures(&text, &self.find.capture_matches);
            self.find.results_open = true;
            self.resize_find_panel(cx);
        }
        self.note_find_history(cx);
        self.set_status(localization::tf("{} match(es)", &[&count]), cx);
    }

    /// Collapse the result section — the panel's `⌃` button.
    pub fn close_find_results(&mut self, cx: &mut Context<Self>) {
        self.find.results_open = false;
        self.resize_find_panel(cx);
        cx.notify();
    }

    /// Grow or shrink the panel to fit the result section.
    ///
    /// Upstream's result view is a split item that opens to 200 points, which
    /// makes the panel taller; the panel is resizable there and the user can
    /// drag it back. Here the window owns its own size, so opening and closing
    /// the section adds and removes the same 200 points.
    fn resize_find_panel(&mut self, cx: &mut Context<Self>) {
        let Some(handle) = self.find_window else {
            return;
        };
        let height = self.find_panel_height();
        // This fails when the caller is the panel itself — a click on *Find All*
        // runs inside that window's own update, and a window cannot be
        // re-entered while it is being updated. The panel reconciles its own
        // height in that case; see `FindPanel::reconcile_panel_height`.
        handle
            .update(cx, |_, window, _| {
                // Keep whatever width the user has dragged the panel to; only
                // the height is ours to decide.
                let width = window.bounds().size.width;
                window.resize(gpui_kit::size(width, px(height)));
            })
            .ok();
        self.remember_find_frame(cx);
    }

    /// Save the panel's current frame for the next opening — the write side of
    /// upstream's `windowFrameAutosaveName`, which macOS updates whenever the
    /// window moves or resizes. SubText has no such callback, so the frame is
    /// remembered at the moments the workspace touches the panel: showing and
    /// resizing it.
    fn remember_find_frame(&mut self, cx: &mut Context<Self>) {
        let Some(handle) = self.find_window else {
            return;
        };
        if let Ok(frame) = handle.update(cx, |_, window, _| {
            let bounds = window.bounds();
            [
                f32::from(bounds.origin.x),
                f32::from(bounds.origin.y),
                f32::from(bounds.size.width),
                f32::from(bounds.size.height),
            ]
        }) {
            self.settings.find_panel_frame = Some(frame);
            let _ = self.settings.save();
        }
    }

    /// The height the panel should have with its current sections showing.
    ///
    /// `resize_find_panel` applies it through the window handle, which cannot
    /// reach the panel while the panel itself is the one asking (a click on
    /// *Find All*). The panel reads this and resizes its own window instead.
    pub fn find_panel_height(&self) -> f32 {
        FIND_PANEL_HEIGHT
            + if self.find.results_open {
                FIND_PANEL_RESULT_HEIGHT
            } else {
                0.0
            }
    }

    /// Apply a click on the result row whose match is `range`.
    ///
    /// This is upstream's `Table(selection:)` behaviour: a plain click selects
    /// that one row, ⌘-click toggles it in the set, and ⇧-click selects the
    /// display-order span from the anchor row. With exactly one row selected
    /// the editor's selection moves to the match, the way upstream's
    /// `onChange(of: selection)` calls `selectMatch` only for a single row.
    pub fn select_find_result_range(
        &mut self,
        range: Range<usize>,
        modifiers: gpui_kit::Modifiers,
        cx: &mut Context<Self>,
    ) {
        let visible = self
            .find
            .results
            .iter()
            .map(|row| row.range.clone())
            .collect::<Vec<_>>();
        let Some(target) = visible.iter().position(|row| *row == range) else {
            return;
        };
        let (selected, anchor) = apply_row_selection(
            &self.find_selected_ranges,
            self.find_selection_anchor
                .as_ref()
                .and_then(|anchor| visible.iter().position(|row| *row == *anchor)),
            target,
            modifiers.shift,
            modifiers.platform || modifiers.control,
            &visible,
        );
        self.find_selected_ranges = selected;
        self.find_selection_anchor = anchor.and_then(|index| visible.get(index).cloned());
        // With exactly one row selected the editor's selection moves to the
        // match, the way upstream's `onChange(of: selection)` does.
        if let [only] = &self.find_selected_ranges[..]
            && let Some(index) = self.find.matches.iter().position(|match_| match_ == only)
        {
            self.select_match(index, cx);
        }
        cx.notify();
    }

    /// Select a result row by its display position — the keyboard path.
    pub fn select_find_result_index(
        &mut self,
        row_ix: usize,
        extend: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(range) = self.find.results.get(row_ix).map(|row| row.range.clone()) else {
            return;
        };
        self.select_find_result_range(
            range,
            gpui_kit::Modifiers {
                shift: extend,
                ..Default::default()
            },
            cx,
        );
    }

    /// Sort the result rows by their `Line` column — upstream's
    /// `KeyPathComparator(\.range.location)` — re-ordering the rows in place so
    /// this list stays the one display order the table and *Copy* both read.
    pub fn sort_find_results(&mut self, descending: bool, cx: &mut Context<Self>) {
        if descending {
            self.find
                .results
                .sort_by_key(|row| std::cmp::Reverse(row.range.start));
        } else {
            self.find.results.sort_by_key(|row| row.range.start);
        }
        cx.notify();
    }

    /// Copy the selected rows' line fragments, newline-separated, in display
    /// order — upstream's `.copyable(matches.filter(with: selection))`.
    pub fn copy_find_results(&self, cx: &mut Context<Self>) {
        let lines = self
            .find
            .results
            .iter()
            .filter(|row| self.find_selected_ranges.contains(&row.range))
            .map(|row| row.line.clone())
            .collect::<Vec<_>>();
        if lines.is_empty() {
            return;
        }
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(lines.join("\n")));
    }

    /// The last replace action's outcome — the count and the replacement text
    /// it ran with — for the panel's replacement-field message.
    pub fn replace_result_message(&self) -> Option<(usize, String)> {
        self.find.replace_result.clone()
    }

    /// Whether the result table is the keyboard focus target.
    pub fn find_results_focused(&self) -> bool {
        self.find_results_focused
    }

    /// Record whether the result table has the keyboard focus.
    ///
    /// The panel's focus listeners keep this current; it only routes commands,
    /// so a change that nobody observed is not worth a redraw.
    pub fn focus_find_results(&mut self, focused: bool, cx: &mut Context<Self>) {
        if self.find_results_focused != focused {
            self.find_results_focused = focused;
            cx.notify();
        }
    }

    /// The result-table rows the user has selected.
    pub fn selected_find_result_ranges(&self) -> &[Range<usize>] {
        &self.find_selected_ranges
    }

    /// Select the match a result row stands for.
    ///
    /// The row's `range` is the match itself, so this is the same selection the
    /// editor's own *Find Next* would make.
    pub fn select_find_result(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        self.select_find_result_range(range, gpui_kit::Modifiers::default(), cx);
    }

    /// The result rows and whether the section is open, for the panel.
    pub fn find_results(&self) -> (&[MatchLine], bool) {
        (&self.find.results, self.find.results_open)
    }

    /// The active document's display name, for the result table's header.
    pub fn document_name(&self) -> String {
        self.documents[self.active_index()].document.display_name()
    }

    /// The result table's text size, in points.
    pub fn find_result_font_size(&self) -> f32 {
        self.settings.find_result_font_size
    }

    /// *Bigger* / *Smaller* from the result table's context menu.
    ///
    /// Upstream steps by one point and stops *Smaller* at the default — the
    /// table may be enlarged past it but not shrunk below it.
    pub fn step_find_result_font_size(&mut self, bigger: bool, cx: &mut Context<Self>) {
        let current = self.settings.find_result_font_size;
        let size = if bigger {
            current + 1.0
        } else {
            (current - 1.0).max(DEFAULT_FIND_RESULT_FONT_SIZE)
        };
        if size != current {
            self.settings.find_result_font_size = size;
            let _ = self.settings.save();
        }
        cx.notify();
    }

    /// *Reset to Default* — upstream's `UserDefaults.restore(key:)`.
    pub fn reset_find_result_font_size(&mut self, cx: &mut Context<Self>) {
        self.settings.find_result_font_size = DEFAULT_FIND_RESULT_FONT_SIZE;
        let _ = self.settings.save();
        cx.notify();
    }

    /// Highlight All and Find All are the same query; the difference in
    /// CotEditor is that Highlight All paints without selecting.
    pub fn highlight_all(&mut self, cx: &mut Context<Self>) {
        self.find_all(cx);
    }

    /// Record the current find string in the recent-searches history —
    /// upstream's `noteFindHistory`, which every find action calls (the
    /// incremental ones aside, which SubText does not have). An empty query is
    /// never recorded, upstream's `appendHistory` guard.
    fn note_find_history(&mut self, cx: &mut Context<Self>) {
        let value = self.query(cx).to_string();
        if value.is_empty() {
            return;
        }
        self.settings.find_history = crate::find_panel::append_unique_history(
            std::mem::take(&mut self.settings.find_history),
            value,
        );
        let _ = self.settings.save();
    }

    /// Record the current find **and** replacement strings — upstream's
    /// `noteReplaceHistory`, which every replace action calls.
    fn note_replace_history(&mut self, cx: &mut Context<Self>) {
        let find = self.query(cx).to_string();
        let replace = self.replacement(cx).to_string();
        if !find.is_empty() {
            self.settings.find_history = crate::find_panel::append_unique_history(
                std::mem::take(&mut self.settings.find_history),
                find,
            );
        }
        if !replace.is_empty() {
            self.settings.replace_history = crate::find_panel::append_unique_history(
                std::mem::take(&mut self.settings.replace_history),
                replace,
            );
        }
        let _ = self.settings.save();
    }

    /// Empty one of the histories — the menus' *Clear Recent …* item.
    pub fn clear_find_history(&mut self, cx: &mut Context<Self>) {
        self.settings.find_history.clear();
        let _ = self.settings.save();
        cx.notify();
    }

    /// Empty the replacement history — the replacement menu's *Clear* item.
    pub fn clear_replace_history(&mut self, cx: &mut Context<Self>) {
        self.settings.replace_history.clear();
        let _ = self.settings.save();
        cx.notify();
    }

    /// Fill one of the two fields from a history menu, **without** starting a
    /// search — upstream writes the binding, and a binding write does not run
    /// the text view's action.
    pub fn set_find_field(
        &mut self,
        field: crate::find_panel::FindField,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match field {
            crate::find_panel::FindField::Query => {
                self.find_query
                    .update(cx, |state, cx| state.set_value(&value, window, cx));
            }
            crate::find_panel::FindField::Replacement => {
                self.find_replacement
                    .update(cx, |state, cx| state.set_value(&value, window, cx));
            }
        }
        cx.notify();
    }

    pub fn clear_highlights(&mut self, cx: &mut Context<Self>) {
        self.find.matches.clear();
        self.find.current = None;
        // The result rows stand for one Find All pass over those matches, so
        // removing the highlights removes the list as well.
        self.find.results.clear();
        if self.find.results_open {
            self.find.results_open = false;
            self.resize_find_panel(cx);
        }
        self.set_status(localization::t("Highlights removed"), cx);
    }

    /// Take the selection as the search term.
    pub fn use_selection_for_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let selection = self.active_selection(cx);
        if selection.is_empty() || selection.end > text.len() {
            self.set_status(localization::t("Select something first"), cx);
            return;
        }
        let query = text[selection].to_string();
        self.find_query.update(cx, |state, cx| {
            state.set_value(query.clone(), window, cx);
        });
        // ⌘E puts the selection in the query *and* brings the panel up, which
        // is what upstream's `useSelectionForFind` does.
        self.show_find(false, window, cx);
        self.set_status(localization::tf("Find: {}", &[&query]), cx);
    }

    pub fn use_selection_for_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let selection = self.active_selection(cx);
        if selection.is_empty() || selection.end > text.len() {
            self.set_status(localization::t("Select something first"), cx);
            return;
        }
        let replacement = text[selection].to_string();
        self.find_replacement.update(cx, |state, cx| {
            state.set_value(replacement.clone(), window, cx);
        });
        self.show_find(true, window, cx);
        self.set_status(localization::tf("Replace: {}", &[&replacement]), cx);
    }

    /// Replace the current match and move to the next one.
    pub fn replace_and_find_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.matches.is_empty() {
            self.refresh_matches(cx);
        }
        let Some(index) = self.find.current.or(if self.find.matches.is_empty() {
            None
        } else {
            Some(0)
        }) else {
            self.set_status(localization::t("No matches"), cx);
            return;
        };
        let Some(range) = self.find.matches.get(index).cloned() else {
            return;
        };
        let Some(text) = self.active_text(cx) else {
            return;
        };
        // The message compares against what the user typed, so the raw text is
        // what it records; the unescaping happens only where the replacement
        // runs — the same split `replace_all` makes.
        let typed_replacement = self.replacement(cx);
        let replacement =
            if self.settings.find_regex && self.settings.find_regex_unescapes_replacement {
                finder::unescape(&typed_replacement)
            } else {
                typed_replacement.clone()
            };
        let searcher = match finder::Searcher::new(&self.query(cx), &self.find_options()) {
            Ok(searcher) => searcher,
            Err(error) => {
                self.find.error = Some(error.to_string());
                cx.notify();
                return;
            }
        };
        let (replaced, caret) = finder::replace_one(
            &text,
            &searcher,
            &replacement,
            finder::ReplacementSyntax::Regex,
            &range,
        );

        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        let editor = document.editor().clone();
        window.defer(cx, move |window, cx| {
            editor.update(cx, |state, cx| {
                state.replace_all(replaced, window, cx);
                state.set_selected_range(caret..caret, cx);
            });
        });

        // Upstream's `replaceAndFind` notes both histories and reports the
        // single replacement at the replacement field. The message is recorded
        // *after* the refresh, which drops any earlier one along with its
        // query (§22.71).
        self.note_replace_history(cx);
        self.refresh_matches(cx);
        self.find.replace_result = Some((1, typed_replacement));
        self.find_step(true, cx);
    }

    /// Replace every match in the document.
    pub fn replace_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.active_text(cx) else {
            return;
        };
        let searcher = match finder::Searcher::new(&self.query(cx), &self.find_options()) {
            Ok(searcher) => searcher,
            Err(error) => {
                self.find.error = Some(error.to_string());
                cx.notify();
                return;
            }
        };
        let typed_replacement = self.replacement(cx);
        // The message compares against what the user typed, so it records the
        // raw text; the unescaping happens only where the replacement runs.
        let replacement =
            if self.settings.find_regex && self.settings.find_regex_unescapes_replacement {
                finder::unescape(&typed_replacement)
            } else {
                typed_replacement.clone()
            };
        // *In Selection* narrows the scope rather than the pattern: the
        // matches come back as offsets into the whole buffer either way, so
        // nothing downstream has to know the search was bounded.
        let selection = self.active_selection(cx);
        let scope = if self.settings.find_in_selection && !selection.is_empty() {
            selection
        } else {
            0..text.len()
        };
        let (replaced, count) = finder::replace_all(
            &text,
            &searcher,
            &replacement,
            finder::ReplacementSyntax::Regex,
            &scope,
        );
        // The histories and the field message are recorded whatever the count
        // was — upstream notifies "0 replaced" and notes the history all the
        // same; only an empty string is skipped, by the append guard.
        self.note_replace_history(cx);
        self.find.replace_result = Some((count, typed_replacement.clone()));
        if count == 0 {
            self.set_status(localization::t("No matches"), cx);
            return;
        }

        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        let editor = document.editor().clone();
        window.defer(cx, move |window, cx| {
            editor.update(cx, |state, cx| state.replace_all(replaced, window, cx));
        });

        self.set_status(localization::tf("Replaced {} occurrence(s)", &[&count]), cx);
    }

    // ---- view toggles ----------------------------------------------------

    /// Mutate an editor option and push the result to every open editor.
    pub fn update_editor_options(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        apply: impl FnOnce(&mut crate::settings::EditorOptions),
    ) {
        apply(&mut self.settings.editor);
        self.apply_settings(window, cx);
    }

    /// The window state an editor opacity calls for.
    ///
    /// Upstream sets `isOpaque = backgroundAlpha == 1` on the `NSWindow` and
    /// clears the window's own background colour at any alpha below it, which
    /// is what lets the desktop show through the text view. GPUI has the same
    /// switch as `WindowBackgroundAppearance`.
    pub(crate) fn window_appearance(alpha: f32) -> WindowBackgroundAppearance {
        if alpha >= 1.0 {
            WindowBackgroundAppearance::Opaque
        } else {
            WindowBackgroundAppearance::Transparent
        }
    }

    /// The page colour at this window's opacity.
    ///
    /// Every region that is page rather than chrome paints this — the editor's
    /// paper, the sidebar, the inspector, the tinted status bar — and nothing
    /// else does. Upstream reaches the same end by clearing `drawsBackground`
    /// on the text view and giving the window a translucent background colour;
    /// painting once per region is that, spelled out.
    fn paper(&self, cx: &App) -> Hsla {
        cx.theme().background.opacity(self.applied_window_alpha)
    }

    /// Whether the desktop is meant to show through this window.
    fn is_translucent(&self) -> bool {
        self.applied_window_alpha < 1.0
    }

    /// The fill a page region paints when the root is the one carrying the
    /// paper.
    ///
    /// At an opacity below 1 the root surface already paints the translucent
    /// page (see [`Self::apply_root_paper`]), so a region that painted the same
    /// colour a second time would composite two 0.6 layers into 0.84 — a
    /// window visibly less transparent than the slider says. Those regions go
    /// clear and let the window layer show through, which is exactly what
    /// upstream does by clearing `drawsBackground` on the text view. At 1.0
    /// nothing changes: each region still paints its own opaque paper.
    fn page_fill(&self, cx: &App) -> Hsla {
        if self.is_translucent() {
            cx.theme().background.opacity(0.0)
        } else {
            self.paper(cx)
        }
    }

    /// Give the window's root surface the translucent page colour.
    ///
    /// The component layer fills the root with `tokens.background` — the
    /// opaque page — from `WindowState`'s `RootPlugin::style`, which is why a
    /// window whose `WindowBackgroundAppearance` is `Transparent` still drew an
    /// opaque rectangle. A root's own instance style refines *after* every
    /// plugin's, so assigning the background there is the one place that fill
    /// can be replaced. Upstream's equivalent is the window's own translucent
    /// `backgroundColor` with the text view's `drawsBackground` cleared.
    ///
    /// Only document windows call this; the settings window and the sheets keep
    /// the opaque page the plugin gives them.
    fn apply_root_paper(window: &Window, alpha: f32, cx: &mut App) {
        let Some(Some(root)) = window.root::<gpui_kit::base::Root>() else {
            return;
        };
        let paper = if alpha >= 1.0 {
            None
        } else {
            Some(cx.theme().background.opacity(alpha).into())
        };
        root.update(cx, |root, cx| {
            root.style().background = paper;
            cx.notify();
        });
    }

    /// Take `alpha` into force in every document window.
    ///
    /// The component theme is application-wide, so the new paper colour is
    /// projected once and every other workspace is told the value — upstream
    /// does the same from the appearance preference change notification. Each
    /// window also has to leave or enter the opaque state; that is the half
    /// that keeps a translucent window from drawing an opaque backing store.
    fn adopt_window_alpha(&mut self, alpha: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.applied_window_alpha = alpha;
        let appearance = Self::window_appearance(alpha);
        // The colours are application-wide, so they are projected once here
        // rather than per window.
        highlighter::project_theme(
            &self.theme,
            alpha,
            self.settings.editor.highlight_current_line,
            cx,
        );

        // The window handed in is this workspace's own — `apply_settings` is
        // only ever called with a document window — and it is off
        // `cx.windows()` for as long as its update runs, so it is done first,
        // directly, rather than through the loop below.
        window.set_background_appearance(appearance);
        Self::apply_root_paper(window, alpha, cx);

        // Every other document window follows. A window handle cannot be
        // downcast to `Workspace`: `gpui_kit::open_window` mounts the view
        // inside `gpui_kit::base::Root`, so `AnyWindowHandle::downcast` only
        // ever succeeds for `Root`. The root's own view is what says whether
        // the window is a document window.
        let here = window.window_handle().window_id();
        let this = cx.entity().entity_id();
        for handle in cx.windows() {
            if handle.window_id() == here {
                continue;
            }
            let found = handle.update(cx, |root, window, cx| {
                // `root` is the window's root view, and `open_window` mounts
                // `base::Root` there; downcasting it to `Workspace` directly
                // can never succeed. Ask the root for the view it wraps.
                let root = root.downcast::<gpui_kit::base::Root>().ok()?;
                let workspace = root.read(cx).view().clone().downcast::<Workspace>().ok()?;
                window.set_background_appearance(appearance);
                Self::apply_root_paper(window, alpha, cx);
                Some(workspace)
            });
            let Ok(Some(workspace)) = found else {
                continue;
            };
            // The settings are per workspace, so the others have to be told
            // the new value; they would otherwise keep painting the old one if
            // the user went back to them.
            if workspace.entity_id() != this {
                workspace.update(cx, |workspace, _cx| {
                    workspace.applied_window_alpha = alpha;
                    workspace.settings.appearance.window_alpha = alpha;
                });
            }
        }

        for editor in self.all_panes() {
            editor.update(cx, |_, cx| cx.notify());
        }
        cx.refresh_windows();
    }

    /// Re-apply every editor setting to every open document, and persist.
    ///
    /// Called after the settings window changes anything: the settings window
    /// edits the same `Settings` the workspace holds, so one pass here is what
    /// makes the change visible without a restart.
    pub fn apply_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        highlighter::set_auto_link_detection(self.settings.edit.auto_link_detection);
        // The Appearance pane's slider is live: every open document window
        // follows it as it moves, which is what upstream's preference-change
        // notification makes happen.
        let alpha = crate::settings::clamp_window_alpha(self.settings.appearance.window_alpha);
        if alpha != self.applied_window_alpha {
            self.adopt_window_alpha(alpha, window, cx);
        }

        let options = self.settings.editor;
        let rate = self.settings.window.overscroll_rate;
        // One row per pane, carrying what the editor needs from its *own*
        // document: a mode can give each syntax its own indentation.
        struct Pane {
            syntax: String,
            editable: bool,
            indent: (bool, usize),
            editor: Entity<gpui_kit::base::input::EditorState>,
        }
        // A mode's options (or the Edit pane's defaults) that just changed in
        // Settings land on its documents, clearing a width picked from the
        // Format menu — but only on the documents whose base changed.
        for document in &mut self.documents {
            Self::rebase_indent(document, &self.settings);
        }
        let panes: Vec<Pane> = self
            .documents
            .iter()
            .flat_map(|document| {
                let syntax = document.syntax.to_string();
                let editable = document.editable;
                // The document's own indentation, then the mode's override,
                // then the Edit pane — the same chain the Tab key uses.
                let indent = self.indentation_for(Some(&syntax), document.indent_override);
                document.editors().map(move |editor| Pane {
                    syntax: syntax.clone(),
                    editable,
                    indent,
                    editor: editor.clone(),
                })
            })
            .collect();
        for Pane {
            syntax,
            editable,
            indent,
            editor,
        } in panes
        {
            let mode = *self.settings.mode_for(Some(&syntax));
            let symbol_balancing = mode.automatic_symbol_balancing;
            editor.update(cx, |state, cx| {
                state.set_line_number(options.show_line_numbers, window, cx);
                state.set_soft_wrap(options.wrap_lines, window, cx);
                state.set_show_whitespaces(options.show_invisibles, window, cx);
                state.set_indent_guides(options.show_indent_guides, window, cx);
                state.set_wrapping_indent(Self::wrapping_indent_for(&self.settings), window, cx);
                state.set_tab_size(Self::tab_size(indent), cx);
                state.set_indent_with_tab(self.settings.edit.indent_with_tab_key, cx);
                state.set_auto_close(symbol_balancing, window, cx);
                Self::apply_mode_substitutions(state, &mode, window, cx);
                Self::apply_writing_direction(state, self.settings.window.writing_direction, cx);
                state.set_smart_indent(self.settings.edit.auto_indent, window, cx);
                // Per document: Format ▸ Prevent Editing flips one tab, and a
                // settings change must not put it back.
                state.set_readonly(!editable, cx);
                // Every pane here has been laid out at least once, so the
                // viewport's row count is known and the new rate applies
                // immediately.
                let rows = Self::overscroll_rows(state, rate);
                state.set_scroll_beyond_last_line(rows, window, cx);
                cx.notify();
            });
        }
        // The Appearance pane's System/Light/Dark preference forces the
        // component theme mode; re-project afterwards so the colours are the
        // ones the (possibly reloaded) component theme expects.
        let mode = self
            .settings
            .appearance
            .document_appearance
            .theme_mode(self.theme.is_dark());
        gpui_kit::component::Theme::change(mode, None, cx);
        highlighter::project_theme(
            &self.theme,
            self.applied_window_alpha,
            self.settings.editor.highlight_current_line,
            cx,
        );

        let _ = self.settings.save();
        cx.notify();
    }

    /// Mutate a window option.
    pub fn update_window_options(
        &mut self,
        cx: &mut Context<Self>,
        apply: impl FnOnce(&mut crate::settings::WindowOptions),
    ) {
        apply(&mut self.settings.window);
        let _ = self.settings.save();
        cx.notify();
    }

    /// The toolbar's items, in the order they are drawn.
    pub fn toolbar_items(&self) -> Vec<ToolbarItemId> {
        self.settings.toolbar_items.clone()
    }

    /// Replace the toolbar's items, sanitizing and saving them.
    ///
    /// Called by the customization palette on every edit. Upstream's toolbar
    /// writes to `UserDefaults` as the drag ends, so this saves here too rather
    /// than waiting for the window to close.
    pub fn set_toolbar_items(&mut self, items: Vec<ToolbarItemId>, cx: &mut Context<Self>) {
        self.settings.toolbar_items = ToolbarItemId::sanitize(&items);
        let _ = self.settings.save();
        cx.notify();
    }

    /// How the toolbar draws its items.
    pub fn toolbar_display_mode(&self) -> ToolbarDisplayMode {
        self.settings.window.toolbar_display_mode
    }

    /// Change how the toolbar draws its items.
    ///
    /// The palette's 显示 pop-up and the height of the title bar both read this,
    /// so it saves immediately the way a toolbar edit does.
    pub fn set_toolbar_display_mode(&mut self, mode: ToolbarDisplayMode, cx: &mut Context<Self>) {
        self.update_window_options(cx, |window| window.toolbar_display_mode = mode);
    }

    /// *View ▸ Customize Toolbar…*
    ///
    /// Upstream runs `NSToolbar.runCustomizationPalette(_:)`, which shows the
    /// toolbar if it was hidden and opens a sheet over the window. This does the
    /// same, with one difference that matters: the palette is drawn by the
    /// workspace as an overlay rather than by `Dialog`. AppKit's palette leaves
    /// the *real* toolbar live — items are dragged from the grid straight into
    /// it — and a `Dialog` here occludes the whole window, so nothing behind it
    /// can be a drop target. See `docs/PLAN.md` §22.52.
    ///
    /// The toolbar behind is updated on every edit, so the user sees the result
    /// while the palette is open, and *Done* closes it. There is no Cancel —
    /// AppKit's palette has none either.
    pub fn customize_toolbar(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.settings.window.show_toolbar {
            self.settings.window.show_toolbar = true;
            let _ = self.settings.save();
            cx.notify();
        }

        let items = self.toolbar_items();
        // The strip draws the syntax item the way the real toolbar does — name
        // and chevron — so it needs the window's document name and syntax.
        let (name, syntax) = self
            .active_document()
            .map(|open| (open.document.display_name(), open.syntax.to_string()))
            .unwrap_or_default();
        let display_mode = self.toolbar_display_mode();
        let workspace = cx.entity().downgrade();
        self.toolbar_sheet =
            Some(cx.new(|_| ToolbarSheet::new(workspace, items, name, syntax, display_mode)));
        cx.notify();
    }

    /// Close the customization palette, keeping everything the user dragged.
    ///
    /// Upstream's Done button dismisses the sheet; there is no rollback, because
    /// every edit was already written to the toolbar and `UserDefaults`.
    pub fn close_toolbar_sheet(&mut self, cx: &mut Context<Self>) {
        if self.toolbar_sheet.take().is_some() {
            cx.notify();
        }
    }

    pub fn show_sidebar(&mut self, pane: SidebarPane, cx: &mut Context<Self>) {
        self.settings.window.show_sidebar = true;
        self.settings.sidebar_pane = pane;
        let _ = self.settings.save();
        cx.notify();
    }

    pub fn show_inspector(&mut self, pane: InspectorPane, cx: &mut Context<Self>) {
        self.settings.window.show_inspector = true;
        self.settings.inspector_pane = pane;
        let _ = self.settings.save();
        // The warnings pane marks its offenders in the text too: upstream
        // paints every incompatible range when the scan finishes and clears
        // them in `onDisappear`. Leaving the pane is our equivalent of that.
        if pane == InspectorPane::Warnings {
            let ranges: Vec<Range<usize>> = self
                .incompatible_characters(cx)
                .into_iter()
                .map(|item| item.range)
                .collect();
            self.set_editor_marks(&ranges, cx);
        } else {
            self.clear_editor_marks(cx);
        }
        cx.notify();
    }

    /// Move to the next or previous open document.
    ///
    /// The caret goes into the document that becomes active: without it the
    /// keyboard stays with the editor of the document that was just left, and
    /// the next keystroke edits a document the user cannot see (§22.36).
    pub fn next_tab(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.documents.len() < 2 {
            return;
        }
        let count = self.documents.len();
        self.active = if forward {
            (self.active + 1) % count
        } else {
            (self.active + count - 1) % count
        };
        self.focus_active_editor(window, cx);
        // The bar's editor-dependent items follow the front document, so a tab
        // switch has to re-ask them: a read-only tab shows *Allow Editing*.
        self.sync_menu_gates(cx);
        cx.notify();
    }

    // ---- split editors ---------------------------------------------------

    /// Split the active document's editor in two, after the pane in focus.
    ///
    /// CotEditor's `openSplitTextView`: the new pane opens *below* (or right
    /// of) the current one, starts on the same selection, and takes the focus.
    /// The cap is four, as upstream's is.
    pub fn open_split_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.active;
        let Some(document) = self.documents.get(index) else {
            return;
        };
        if document.pane_count() >= MAXIMUM_SPLIT_EDITORS {
            self.set_status(
                localization::t("An editor can be split into four at most"),
                cx,
            );
            return;
        }

        let pane = document.active_pane();
        let syntax = document.syntax.to_string();
        let editable = document.editable;
        let text = document.editor().read(cx).value().to_string();
        let caret = document.editor().read(cx).selected_range();

        // A split pane starts from the indentation the document already uses,
        // including a width chosen from the Format menu.
        let indent = self.indentation_for(Some(&syntax), document.indent_override);
        let editor = self.new_editor(text, &syntax, editable, indent, window, cx);
        let split = self.new_pane(editor, window, cx);
        // CotEditor copies the current selection into the new pane and scrolls
        // both to it, so the split starts where the user was looking.
        split
            .editor
            .update(cx, |state, cx| state.set_selected_range(caret, cx));

        let document = &mut self.documents[index];
        document.panes.insert(pane + 1, split);
        document.active_pane = pane + 1;
        // The new pane has not been laid out, so its overscroll is flush until
        // the first frame — which is also when its viewport becomes readable.
        self.apply_overscroll_when_settled(window, cx);
        cx.notify();
    }

    /// Close the pane in focus, keeping one editor per document.
    ///
    /// CotEditor's `closeSplitTextView`: focus goes to the pane before the one
    /// that closed, or to the last pane when the first one closed.
    pub fn close_split_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.active;
        let Some(document) = self.documents.get_mut(index) else {
            return;
        };
        let closing = document.active_pane;
        let count = document.pane_count();
        if count < 2 {
            return;
        }

        document.panes.remove(closing);
        self.focus_pane(successor_pane(closing, count), window, cx);
    }

    /// Stack the split editors the other way round.
    ///
    /// CotEditor's `toggleSplitOrientation`, which persists the choice in
    /// `UserDefaults`; here it goes into the settings file, so the next launch
    /// opens the same way.
    pub fn toggle_split_orientation(&mut self, cx: &mut Context<Self>) {
        self.settings.split_view_vertical = !self.settings.split_view_vertical;
        let _ = self.settings.save();
        let message = if self.settings.split_view_vertical {
            "Editors now sit side by side"
        } else {
            "Editors now stack one above the other"
        };
        self.set_status(message, cx);
    }

    /// Make `pane` the one the commands act on, and put the caret in it.
    fn focus_pane(&mut self, pane: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.documents.get_mut(self.active) else {
            return;
        };
        let Some(editor) = document.editors().nth(pane).cloned() else {
            return;
        };
        document.active_pane = pane;
        self.dismiss_unicode_input(window, cx);
        editor.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    /// Move the focus to the next or previous editor.
    ///
    /// CotEditor's ⌃\` and ⇧⌃\`, which cycle the panes of the window with
    /// wraparound and do nothing when the editor is not split. SubText's tabs
    /// are its windows, though, and those keys would otherwise be dead on an
    /// unsplit document — so there they fall back to switching documents,
    /// which is what they did before the editor could be split at all.
    pub fn focus_next_editor(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = self.active;
        let Some(document) = self.documents.get(index) else {
            return;
        };
        let count = document.pane_count();
        if count < 2 {
            self.next_tab(forward, window, cx);
            return;
        }

        let current = document.active_pane();
        self.focus_pane(cycled_pane(current, count, forward), window, cx);
    }

    // ---- format ----------------------------------------------------------

    pub fn set_line_ending(
        &mut self,
        ending: LineEnding,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(document) = self.documents.get_mut(self.active) else {
            return;
        };
        document.document.set_line_ending(ending);
        let text = document.document.text().to_string();
        self.loading = true;
        for editor in document.editors() {
            editor.update(cx, |state, cx| state.set_value(text.clone(), window, cx));
        }
        self.loading = false;
        // The Format ▸ Line Endings submenu checks the one in use.
        self.refresh_menus(cx);
        self.set_status(
            localization::tf("Line endings: {}", &[&ending.abbreviation()]),
            cx,
        );
    }

    /// Convert the document to `encoding`.
    ///
    /// The byte-order mark comes from the file encoding rather than from the
    /// caller: UTF-8 with a mark and UTF-8 without one are two entries in the
    /// menu, and the four wide Unicode forms are written with one because their
    /// bytes are ambiguous without it.
    pub fn change_encoding(
        &mut self,
        encoding: FileEncoding,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(document) = self.documents.get_mut(self.active) else {
            return;
        };
        document
            .document
            .convert_encoding(encoding.encoding, encoding.bom());
        let text = document.document.text().to_string();
        self.loading = true;
        for editor in document.editors() {
            editor.update(cx, |state, cx| state.set_value(text.clone(), window, cx));
        }
        self.loading = false;
        let _ = window;
        // The Format ▸ Text Encoding submenu checks the encoding in use, and
        // moves the document's own to the top of the list when the list does
        // not already hold it.
        self.refresh_menus(cx);
        self.set_status(localization::tf("Encoding: {}", &[&encoding.name()]), cx);
    }

    /// Reinterpret the bytes on disk with another encoding, without converting.
    pub fn reinterpret_encoding(
        &mut self,
        encoding: TextEncoding,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(document) = self.documents.get_mut(self.active) else {
            return;
        };
        match document.document.reinterpret(encoding) {
            Ok(()) => {
                let text = document.document.text().to_string();
                self.loading = true;
                for editor in document.editors() {
                    editor.update(cx, |state, cx| state.set_value(text.clone(), window, cx));
                }
                self.loading = false;
                self.refresh_menus(cx);
                self.set_status(
                    localization::tf("Reinterpreted as {}", &[&encoding.name]),
                    cx,
                );
            }
            Err(error) => self.set_status(error.to_string(), cx),
        }
    }

    // ---- scripts ----------------------------------------------------------

    /// Run the script at `path` over the document in front.
    ///
    /// CotEditor's `ScriptManager.launchScript`, minus the modifier keys: a GPUI
    /// menu item carries no modifier state, so a click always runs the script
    /// rather than opening it in an editor or showing it in the Finder.
    ///
    /// The script's own source decides what it is given and where its answer
    /// goes — the two `%%%{CotEditorX…}%%%` tokens — so the source is read here,
    /// on this thread, because both answers come from the document. The process
    /// itself runs on the background executor: it is the user's own program, and
    /// there is no telling how long it will take.
    /// Run the scripts that asked to be run for `event`.
    ///
    /// Upstream's event scripts are `.scptd` bundles that name their events in
    /// `Info.plist` (`CotEditorHandlers`); it reaches them with an Apple event
    /// sent to the bundle. This build cannot send that event — the Apple event
    /// channel is blocked on signing (see `apple_events`) — so a script that asks
    /// for an event is *not* run here, and saying so is better than pretending.
    /// The subscription is still read and reported, because that is what tells a
    /// user their script was written correctly and the application is what is
    /// missing.
    #[cfg(target_os = "macos")]
    fn dispatch_script_event(
        &mut self,
        event: subtext_core::scripts::ScriptEvent,
        cx: &mut Context<Self>,
    ) {
        // Upstream reaches these with an Apple event sent to the script bundle
        // (`NSUserAppleScriptTask`), which is what `apple_events::dispatch_event`
        // does. The list is built here because it needs the menu's scan; the run
        // itself happens on a background thread, since a script is a program and
        // the window must not wait for it.
        let subscribers: Vec<(String, PathBuf)> = self
            .scripts
            .iter()
            .flat_map(subtext_core::scripts::Item::scripts)
            .filter(|script| subtext_core::scripts::script_events(&script.path).contains(&event))
            .map(|script| (script.name.clone(), script.path.clone()))
            .collect();
        if subscribers.is_empty() {
            return;
        }
        let document = self
            .documents
            .get(self.active)
            .and_then(|document| document.document.path())
            .map(Path::to_path_buf);

        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let outcome = executor
                .spawn(async move {
                    crate::apple_events::dispatch_event(event, &subscribers, document.as_deref())
                })
                .await;
            // A script that failed is named: an event script runs with nobody
            // watching it, so a silent failure would be invisible.
            if outcome.is_empty() {
                return;
            }
            this.update(cx, |workspace, cx| {
                workspace.set_status(
                    localization::tf("Ran the {0} event script", &[&outcome.join(", ")]),
                    cx,
                );
            })
            .ok();
        })
        .detach();
    }

    pub fn run_script(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some(script) = self
            .scripts
            .iter()
            .find_map(|item| item.find(path))
            .cloned()
        else {
            self.notice(
                localization::tf("There is no script at {}", &[&path.display()]),
                cx,
            );
            return;
        };

        // Upstream reads the modifier keys when the item is chosen, not from the
        // menu item itself (`ScriptManager.launchScript`): Option opens the script
        // in its editor, Option-Shift reveals it in the file manager, and neither
        // runs it. `MenuItem` has no modifier field, so the same reading is done
        // here, from the window's own modifier state.
        let modifiers = window.modifiers();
        match subtext_core::scripts::Choosing::of(
            modifiers.alt,
            modifiers.shift,
            modifiers.platform,
            modifiers.control,
        ) {
            subtext_core::scripts::Choosing::Open => {
                cx.open_with_system(&script.path);
                self.set_status(localization::tf("Opened {}", &[&script.name]), cx);
                return;
            }
            subtext_core::scripts::Choosing::Reveal => {
                if let Some(parent) = script.path.parent() {
                    cx.reveal_path(parent);
                    self.set_status(localization::tf("Revealed {}", &[&script.name]), cx);
                }
                return;
            }
            subtext_core::scripts::Choosing::Run => {}
        }

        let invocation = match std::fs::read_to_string(&script.path) {
            Ok(source) => Invocation::scan(&source),
            Err(error) => {
                self.notice(
                    format!("The script “{}” could not be read: {error}", script.name),
                    cx,
                );
                return;
            }
        };

        let input = invocation
            .input
            .and_then(|kind| self.script_input(kind, cx));
        let document = self
            .documents
            .get(self.active)
            .and_then(|document| document.document.path())
            .map(Path::to_path_buf);
        let output = invocation.output;
        let name = script.name.clone();

        let executor = cx.background_executor().clone();
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let outcome = executor
                .spawn(
                    async move { scripts::execute(&script, input.as_deref(), document.as_deref()) },
                )
                .await;
            let _ = handle.update(cx, |_, window, cx| {
                this.update(cx, |workspace, cx| {
                    workspace.finish_script(&name, outcome, output, window, cx);
                })
                .ok();
            });
        })
        .detach();
    }

    /// Say how a script ended, and put its output where it asked for it.
    fn finish_script(
        &mut self,
        name: &str,
        outcome: scripts::Outcome,
        output: Option<OutputType>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(failure) = outcome.failure {
            // Upstream hands a script's standard error to `NSApp.presentError`,
            // and for a `ScriptError` that means "append it to the console and
            // bring the window forward" — not a modal alert. The status bar
            // cannot hold a traceback: it is one line, and everything past the
            // first was being dropped.
            self.log_to_console(Some(name.to_string()), failure, cx);
            self.show_console(cx);
            self.set_status(
                localization::tf("The script “{}” failed — see the console", &[&name]),
                cx,
            );
            return;
        }
        match output {
            Some(kind) => self.apply_script_output(kind, outcome.output, window, cx),
            // Upstream says nothing at all when a script declares no output,
            // which leaves one that did its work indistinguishable from one
            // that did nothing.
            None => self.set_status(localization::tf("Ran {}", &[&name]), cx),
        }
    }

    /// Put a script's output where its `%%%{CotEditorXOutput=…}%%%` token said.
    fn apply_script_output(
        &mut self,
        kind: OutputType,
        output: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match kind {
            OutputType::Pasteboard => {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(output));
                self.set_status(localization::t("Script output copied to the clipboard"), cx);
            }
            OutputType::NewDocument => {
                // Upstream makes the document only when there is something to
                // put in it, so a script that produced nothing does not leave an
                // empty tab behind.
                if output.is_empty() {
                    self.set_status(localization::t("The script produced no output"), cx);
                    return;
                }
                let mut document = Document::untitled(
                    self.settings.default_file_encoding(),
                    self.settings.default_line_ending,
                );
                document.set_text(output, true);
                let syntax = self
                    .settings
                    .default_syntax
                    .clone()
                    .unwrap_or_else(|| self.syntaxes.plain_text().name.clone());
                self.push_document(document, syntax, window, cx);
                self.set_status(
                    localization::t("Script output opened in a new document"),
                    cx,
                );
            }
            _ => {
                let Some(document) = self.documents.get(self.active) else {
                    self.notice(
                        localization::t("There is no document to put the script's output into"),
                        cx,
                    );
                    return;
                };
                let editor = document.editor().clone();
                let range = {
                    let state = editor.read(cx);
                    kind.range(state.value().as_ref(), &state.selected_range())
                };
                let Some(range) = range else {
                    return;
                };
                let caret = range.start + output.len();
                // Deferred for the same reason a snippet is: `replace` emits
                // `Change`, and the subscription that follows the buffer back
                // into the document model must not run inside this update.
                window.defer(cx, move |window, cx| {
                    editor.update(cx, |state, cx| {
                        state.set_selected_range(range.clone(), cx);
                        state.replace(output, window, cx);
                        state.set_selected_range(caret..caret, cx);
                    });
                });
            }
        }
    }

    /// The document text a script asked for.
    fn script_input(&self, kind: InputType, cx: &App) -> Option<String> {
        let document = self.documents.get(self.active)?;
        let editor = document.editor().read(cx);
        let text = editor.value().to_string();
        let selection = editor.selected_range();

        match kind {
            InputType::Selection => text.get(selection).map(str::to_string),
            InputType::CurrentLine => subtext_core::scripts::line_range(&text, selection)
                .map(|range| text[range].to_string()),
            InputType::AllText => Some(text),
        }
    }

    /// Open the folder the Script menu is built from.
    ///
    /// Upstream only reveals it: a sandboxed application cannot create its own
    /// scripts folder, so the system has already made one. SubText is not
    /// sandboxed, and on the two platforms that have no such folder it would
    /// otherwise never exist at all — so the folder is made first. It is also
    /// the only way to get a script into a menu that is built from it.
    pub fn open_scripts_folder(&mut self, cx: &mut Context<Self>) {
        let directory = resources::script_directory();
        if let Err(error) = std::fs::create_dir_all(&directory) {
            self.notice(
                format!("Could not make {}: {error}", directory.display()),
                cx,
            );
            return;
        }
        cx.reveal_path(&directory);
    }

    /// Apply what the command line asked for beyond the files it named.
    ///
    /// The script makes its documents before the application launches, then
    /// applies `--readonly`, `--syntax` and the jump to the documents it just
    /// made — never to whatever else the window happens to hold. That order is
    /// kept here: the constructor has already opened the paths, so this runs
    /// once, against the documents this launch produced.
    ///
    /// Piped text and `--new` come first because they are the document the rest
    /// of the launch talks about: a jump into a document that does not exist yet
    /// would land in the wrong tab.
    pub fn apply_launch(
        &mut self,
        launch: &crate::command_line::Launch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Which documents this launch owns: the script's `document_count`, minus
        // the folders it skips. A folder never becomes a document here either —
        // `Document::open` fails on one and only the error message is shown — so
        // the documents carrying a path are exactly this launch's files, and the
        // blank tab the constructor falls back to is not one.
        //
        // With no file named the list starts empty: a window restored from the
        // session holds documents this launch did not make, and the script
        // leaves those alone. Piped text and `--new` add their document below.
        let mut owned: Vec<usize> = if launch.files.is_empty() {
            Vec::new()
        } else {
            (0..self.documents.len())
                .filter(|index| self.documents[*index].document.path().is_some())
                .collect()
        };

        if let Some(text) = launch.stdin.clone() {
            // The script's `make new document` + `set contents`, with the caret
            // back at the start rather than after the text.
            let syntax_name = self
                .settings
                .default_syntax
                .clone()
                .unwrap_or_else(|| self.syntaxes.plain_text().name.clone());
            self.new_document_with(&text, &syntax_name, window, cx);
            self.set_selection(0..0, cx);
            owned.push(self.documents.len() - 1);
        } else if launch.new_document && self.documents.is_empty() {
            // `--new` with no file: one blank document. A window that already
            // has one (the *CreateNewDocument* startup option) keeps it — the
            // script would make a second, but two blank tabs on `subtext -n` is
            // not what the option is for.
            self.new_document(window, cx);
            owned.push(self.documents.len() - 1);
        }

        if launch.readonly {
            for index in &owned {
                let Some(document) = self.documents.get_mut(*index) else {
                    continue;
                };
                document.editable = false;
                let editors: Vec<_> = document.editors().cloned().collect();
                for editor in editors {
                    editor.update(cx, |state, cx| state.set_readonly(true, cx));
                }
            }
        }

        if let Some(name) = launch.syntax.clone() {
            if self.syntaxes.by_name(&name).is_some() {
                // One syntax for every document this launch opened, the way the
                // script loops over `document_indexes`. The active document is
                // last so the status line and the menus end up describing it.
                for index in &owned {
                    self.set_syntax_of(*index, &name, window, cx);
                }
            } else {
                self.notice(localization::tf("Unknown syntax: {}", &[&name]), cx);
            }
        }

        // The script jumps into the frontmost document, which is the last file
        // it opened — unless every named path was a folder and nothing else came
        // with it, in which case there is no document of this launch to jump in.
        let jumpable = !owned.is_empty() || launch.files.is_empty();
        if let Some((line, column)) = launch.goto.filter(|_| jumpable) {
            let Some(text) = self.active_text(cx) else {
                return;
            };
            match subtext_core::textops::fuzzy_location(&text, line, column) {
                Ok(offset) => {
                    self.set_selection(offset..offset, cx);
                    self.center_selection_when_settled(window, cx);
                }
                Err(error) => self.notice(error.to_string(), cx),
            }
        }

        self.sync_menu_gates(cx);
    }

    pub fn set_syntax(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        // Upstream's `SyntaxManager.noteRecentSetting`: "None" is not a syntax
        // choice, and the list holds at most `maximumRecentSyntaxCount` (6)
        // names, most recent first, without duplicates.
        if name != super::menus::NO_SYNTAX {
            let recent = &mut self.settings.recent_syntaxes;
            recent.retain(|existing| existing != name);
            recent.insert(0, name.to_string());
            recent.truncate(6);
        }
        self.set_syntax_of(self.active, name, window, cx);
        self.refresh_menus(cx);
    }

    /// Give one document a syntax, by index.
    ///
    /// The command line applies `--syntax` to each document it opened, the way
    /// the script does, so the work has to be addressable by document rather
    /// than only by "the active one".
    fn set_syntax_of(
        &mut self,
        index: usize,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(document) = self.documents.get_mut(index) else {
            return;
        };
        document.syntax = SharedString::from(name.to_string());
        // Upstream's `applyMode` re-applies the indent options along with the
        // font, which discards a tab width picked from the Format menu, and
        // discards a `Make Standard/Monospaced Font` override from this window.
        document.font_type = None;
        // A different syntax means different outline rules, so the cached
        // extraction belongs to the old one.
        document.outline = None;
        document.outline_pending = false;
        self.outline_generation += 1;
        // Upstream's `applyMode` always re-applies the indent options of the
        // mode being switched to (or the Edit pane's defaults when it has
        // none), discarding a tab width picked from the Format menu — unlike
        // the preference publishers, which compare first (`rebase_indent`).
        let tab = Self::tab_size(self.settings.effective_indentation_for(Some(name)));
        let document = &mut self.documents[index];
        document.base_indent = Some(self.settings.effective_indentation_for(Some(name)));
        document.indent_override = None;
        let mode = *self.settings.mode_for(Some(name));
        let symbol_balancing = mode.automatic_symbol_balancing;
        for editor in document.editors() {
            editor.update(cx, |state, cx| {
                state.set_highlighter(name.to_string(), cx);
                state.set_tab_size(tab, cx);
                state.set_auto_close(symbol_balancing, window, cx);
                Self::apply_mode_substitutions(state, &mode, window, cx);
                Self::apply_writing_direction(state, self.settings.window.writing_direction, cx);
            });
        }
        // A snippet may be limited to one syntax, so the submenu's contents
        // follow the document's — and the submenu checks the syntax in use.
        self.refresh_menus(cx);
        self.set_status(localization::tf("Syntax: {}", &[&name]), cx);
    }

    /// Open the link under the caret (Edit pane's *Link URLs in document*).
    pub fn open_link_at_cursor(&mut self, cx: &mut Context<Self>) {
        if !self.settings.edit.auto_link_detection {
            return;
        }
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        let (text, offset) = {
            let state = editor.read(cx);
            (state.value().to_string(), state.cursor())
        };
        if let Some(url) = highlighter::url_at_offset(&text, offset) {
            cx.open_url(&url);
        }
    }

    /// Force the highlighter to run again, which is what "Reset Syntax
    /// Analysis" means in CotEditor.
    pub fn rehighlight(&mut self, cx: &mut Context<Self>) {
        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        let name = document.syntax.to_string();
        for editor in document.editors() {
            editor.update(cx, |state, cx| {
                state.set_highlighter(name.clone(), cx);
                cx.notify();
            });
        }
        cx.notify();
    }

    /// The family, point size and ligature flag a document is drawn at.
    ///
    /// The saved family is only a name; it goes through `fonts::resolve` here
    /// because GPUI panics at layout time on a family it cannot find, and a
    /// settings file written on another machine may name one this machine does
    /// not have.
    fn document_font(&self, document: &OpenDocument, cx: &App) -> (String, f32, bool) {
        let (family, size, ligature) = document.font_spec(&self.settings);
        let fallback = match document.type_in_use(&self.settings) {
            FontType::Standard => cx.theme().font_family.to_string(),
            FontType::Monospaced => cx.theme().mono_font_family.to_string(),
        };
        (
            fonts::resolve(cx, family.as_deref(), &fallback),
            size,
            ligature,
        )
    }

    /// `Format ▸ Make Standard Font`: draw this window in the standard font.
    pub fn set_font_standard(&mut self, cx: &mut Context<Self>) {
        self.set_font_type(FontType::Standard, cx);
    }

    /// `Format ▸ Make Monospaced Font`.
    pub fn set_font_monospaced(&mut self, cx: &mut Context<Self>) {
        self.set_font_type(FontType::Monospaced, cx);
    }

    /// Switch this window's font type without saving it.
    ///
    /// Upstream's `makeFontStandard` / `makeFontMonospaced` loop the front
    /// window's split text views and hand them the other face; nothing is
    /// written to the defaults, and the next `applyMode` — a syntax change —
    /// puts the window back on the mode's font type. That is what
    /// [`Self::set_syntax`] clearing the override reproduces.
    fn set_font_type(&mut self, font_type: FontType, cx: &mut Context<Self>) {
        let Some(document) = self.documents.get_mut(self.active) else {
            return;
        };
        document.font_type = Some(font_type);
        let label = match font_type {
            FontType::Standard => localization::t("Standard"),
            FontType::Monospaced => localization::t("Monospaced"),
        };
        self.set_status(localization::tf("Font: {}", &[&label]), cx);
    }

    /// `Format ▸ Bigger Font` / `Smaller Font`, as upstream's
    /// `EditorTextView+Scaling` applies them: ×1.1 or ÷1.1 on this window's
    /// scale, clamped to the magnification range AppKit's scroll view allows,
    /// see [`MIN_FONT_SCALE`] and [`MAX_FONT_SCALE`].
    pub fn scale_font(&mut self, factor: f32, cx: &mut Context<Self>) {
        let Some(base) = self
            .documents
            .get(self.active)
            .map(|document| document.font_spec(&self.settings).1)
        else {
            return;
        };
        let Some(document) = self.documents.get_mut(self.active) else {
            return;
        };
        document.font_scale = (document.font_scale * factor).clamp(MIN_FONT_SCALE, MAX_FONT_SCALE);
        // The status bar reports the size actually drawn, which is what the
        // user is looking at — not the multiple the scale is stored as.
        let effective = base * document.font_scale;
        self.set_status(
            localization::tf("Font size: {} pt", &[&format!("{:.0}", effective)]),
            cx,
        );
        cx.notify();
    }

    /// A trackpad pinch, as upstream's `magnify(with:)` handles it.
    ///
    /// The gesture is a magnification of the text view, not a change to the
    /// saved Appearance size: it goes through [`Self::scale_font`], so it is
    /// clamped to the same range and reported in the status bar the way
    /// *Bigger Font* is. Each event carries the change since the previous one
    /// (`0.1` is ten percent), which is why the factor is `1 + delta`.
    fn pinch_zoom(&mut self, delta: f32, cx: &mut Context<Self>) {
        if let Some(factor) = pinch_factor(delta) {
            self.scale_font(factor, cx);
        }
    }

    /// `Format ▸ Reset Font`: back to the Appearance pane's sizes.
    ///
    /// Upstream resets the magnification only — the font type in use is left
    /// alone — so this does not touch [`OpenDocument::font_type`].
    pub fn reset_font(&mut self, cx: &mut Context<Self>) {
        let Some(document) = self.documents.get_mut(self.active) else {
            return;
        };
        document.font_scale = 1.0;
        cx.notify();
    }

    pub fn toggle_antialias(&mut self, cx: &mut Context<Self>) {
        let on = {
            let Some(document) = self.documents.get(self.active) else {
                return;
            };
            let font_type = document.type_in_use(&self.settings);
            let appearance = &mut self.settings.appearance;
            let flag = match font_type {
                FontType::Standard => &mut appearance.standard_antialias,
                FontType::Monospaced => &mut appearance.monospaced_antialias,
            };
            *flag = !*flag;
            *flag
        };
        let _ = self.settings.save();
        self.set_status(
            localization::tf(
                "Antialiasing {}",
                &[&localization::t(if on { "on" } else { "off" })],
            ),
            cx,
        );
        self.refresh_menus(cx);
        cx.notify();
    }

    pub fn toggle_ligatures(&mut self, cx: &mut Context<Self>) {
        let on = {
            let Some(document) = self.documents.get(self.active) else {
                return;
            };
            let font_type = document.type_in_use(&self.settings);
            let appearance = &mut self.settings.appearance;
            let flag = match font_type {
                FontType::Standard => &mut appearance.standard_ligature,
                FontType::Monospaced => &mut appearance.monospaced_ligature,
            };
            *flag = !*flag;
            *flag
        };
        let _ = self.settings.save();
        self.set_status(
            localization::tf(
                "Ligatures {}",
                &[&localization::t(if on { "on" } else { "off" })],
            ),
            cx,
        );
        self.refresh_menus(cx);
        cx.notify();
    }

    /// Step through the tab widths CotEditor offers: 2, 4, 8.
    pub fn cycle_tab_width(&mut self, cx: &mut Context<Self>) {
        let width = match self.active_indentation().1 {
            2 => 4,
            4 => 8,
            _ => 2,
        };
        self.set_tab_width(width, cx);
    }

    /// Set the tab width, keeping the current tab/space choice.
    ///
    /// The toolbar's Tab Style menu names the three widths upstream's menu
    /// offers (2, 4, 8); *Custom…* still cycles, which is what the Format menu
    /// does until there is a custom-width sheet.
    pub fn set_tab_width(&mut self, width: usize, cx: &mut Context<Self>) {
        let (uses_spaces, _) = self.active_indentation();
        self.set_active_indentation(uses_spaces, width);
        self.refresh_active_tab_size(cx);
        self.set_status(localization::tf("Tab width: {}", &[&width]), cx);
    }

    pub fn toggle_auto_expand_tabs(&mut self, cx: &mut Context<Self>) {
        let (uses_spaces, width) = self.active_indentation();
        let uses_spaces = !uses_spaces;
        self.set_active_indentation(uses_spaces, width);
        self.refresh_active_tab_size(cx);
        self.set_status(
            if uses_spaces {
                "Tabs expand to spaces"
            } else {
                "Tabs insert tab characters"
            },
            cx,
        );
    }

    // ---- theme -----------------------------------------------------------

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme.clone();
        self.settings.theme = Some(theme.name.clone());

        let mode = self
            .settings
            .appearance
            .document_appearance
            .theme_mode(theme.is_dark());
        gpui_kit::component::Theme::change(mode, None, cx);
        // The document pane is a component `Editor`, which re-applies its own
        // style from the component theme every frame — so the colours have to
        // go there, not onto the editor state.
        highlighter::project_theme(
            &theme,
            self.applied_window_alpha,
            self.settings.editor.highlight_current_line,
            cx,
        );

        // The panes pick the new colours up from the component theme — see
        // `highlighter::project_theme` for why they cannot be set on the state.
        for editor in self.all_panes() {
            editor.update(cx, |_, cx| cx.notify());
        }
        let _ = self.settings.save();
        // The Format ▸ Theme submenu checks the theme in force.
        self.refresh_menus(cx);
        self.set_status(localization::tf("Theme: {}", &[&theme.name]), cx);
        cx.refresh_windows();
    }

    pub fn apply_theme_by_name(&mut self, name: &str, cx: &mut Context<Self>) {
        let theme = self
            .themes
            .by_name(name)
            .cloned()
            .unwrap_or_else(|| self.themes.default_theme().clone());
        self.set_theme(theme, cx);
    }

    /// The names of every theme, for the Format ▸ Theme menu.
    pub fn theme_names(&self) -> Vec<String> {
        self.themes
            .all()
            .iter()
            .map(|theme| theme.name.clone())
            .collect()
    }

    /// The names of every syntax, for the Format ▸ Syntax menu.
    pub fn syntax_names(&self) -> Vec<String> {
        self.syntaxes
            .all()
            .iter()
            .map(|syntax| syntax.name.clone())
            .collect()
    }

    pub fn line_endings(&self) -> [LineEnding; 6] {
        subtext_core::line_ending::ALL
    }

    // ---- inspectors ------------------------------------------------------

    /// `Text ▸ Inspect Character` (⌃⌘I) — upstream's `showSelectionInfo`.
    ///
    /// Upstream shows this as a **popover anchored to the selected character**
    /// (`present(_:asPopoverRelativeTo:of:preferredEdge: .minY, behavior:
    /// .semitransient)`), not as a window: it is a question about one character,
    /// and a modal dialog for it interrupts the editing it is meant to serve.
    ///
    /// Upstream's guard is `textView.selectsSingleCharacter` followed by an
    /// `assertionFailure()`, so in a release build a multi-character selection
    /// simply does nothing. SubText says why instead of swallowing the
    /// keystroke — the menu item cannot grey itself out, for the reason
    /// `Straighten Quotes` cannot either (see the gap table).
    pub fn inspect_selection(&mut self, cx: &mut Context<Self>) {
        let text = self.active_text(cx);
        let selection = self.active_selection(cx);
        let selected = text.as_deref().and_then(|text| text.get(selection.clone()));
        let report = selected.map_or_else(charinfo::CharacterReport::default, |selected| {
            charinfo::CharacterReport::of(selected)
        });
        if report.is_empty() {
            self.set_status(localization::t("Select a single character to inspect"), cx);
            return;
        }

        // One toggle per row: upstream keeps `isBlockNameLocalized` as `@State`
        // *inside* `ScalarDetailView`, so each row remembers its own. The
        // per-scalar rows start closed, which is what a `DisclosureGroup` with
        // no `isExpanded` binding does.
        self.inspect_block_localized = vec![true; report.scalars.len()];
        self.inspect_scalar_open = vec![false; report.scalars.len()];
        self.inspect_character = Some((selection.clone(), report));
        // Upstream scrolls the character into view and flashes it before the
        // popover appears, so the reader can see which character is described.
        self.flash_find_indicator(selection, cx);
        cx.notify();
    }

    /// The Inspect Character popover — upstream's `CharacterInspectorView`.
    ///
    /// `None` while it is not up, and also once the selection is no longer the
    /// one it describes: a surface anchored to a selection must not outlive it,
    /// which is what upstream's `.semitransient` behaviour amounts to here.
    fn render_inspect_character(
        &self,
        rem: gpui_kit::Pixels,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (range, report) = self.inspect_character.as_ref()?;
        let editor = self.active_document()?.editor().clone();
        let anchor = {
            let state = editor.read(cx);
            if state.selected_range() != *range {
                return None;
            }
            // `None` while the character is scrolled out of view — there is
            // nothing on screen to point at.
            state.range_to_bounds(range)?
        };

        let detail = self.render_character_detail(report, cx);

        // The glyph is drawn large, and greyed when it is a *picture* of an
        // invisible control character rather than the character itself —
        // upstream's `textColor = pictureCharacter != nil ? .tertiaryLabelColor
        // : .labelColor`. The face is the serif one upstream asks AppKit for.
        let glyph = report.picture().map_or_else(
            || (report.character.clone(), false),
            |picture| (picture.to_string(), true),
        );
        let surface = h_flex()
            .items_start()
            .gap_3()
            .p_3()
            .popover_style(cx)
            .shadow_md()
            .child(
                div()
                    .flex_none()
                    .min_w(rems(4.))
                    .text_size(rems(4.))
                    .font_family(serif_family())
                    .text_color(if glyph.1 {
                        cx.theme().muted_foreground
                    } else {
                        cx.theme().foreground
                    })
                    .child(glyph.0),
            )
            .child(detail);

        Some(
            Positioner::side(anchor)
                // Upstream's `preferredEdge: .minY` — above the character.
                // `Positioner` flips it below when there is no room, which is
                // what AppKit does with the same preference.
                .placement(Placement::Top)
                // `Positioner` takes pixels, so the design scale is applied
                // by hand here the way `Dialog::w` and `resizable_panel().size()`
                // do.
                .offset(rem * 0.5)
                .margin(rem * 0.5)
                .occlude()
                .child(surface)
                .into_any_element(),
        )
    }

    /// The right-hand column of the Inspect Character popover: the headline,
    /// then either one scalar's detail or one collapsible row per scalar.
    fn render_character_detail(
        &self,
        report: &charinfo::CharacterReport,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut detail = v_flex().gap_1();
        match report.description() {
            Some(description) => {
                detail = detail.child(
                    div()
                        .when(!report.is_complex(), |this| {
                            this.font_weight(FontWeight::SEMIBOLD)
                        })
                        .child(description),
                );
            }
            // Upstream's "Unknown": the character has no Unicode name to show.
            None => {
                detail = detail.child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(localization::t("Unknown")),
                );
            }
        }

        if report.is_single_scalar() {
            detail = detail.child(self.render_scalar_detail(&report.scalars[0], 0, true, cx));
        }

        // A character of several scalars gets a row each, so the panel can say
        // what every part of it is. Upstream shows only the block and the
        // category there — the code point and the version are in the row's own
        // label and in the single-scalar case.
        if report.scalars.len() > 1 {
            let mut rows = v_flex().gap_1();
            for (index, scalar) in report.scalars.iter().enumerate() {
                rows = rows.child(self.render_scalar_row(index, scalar, cx));
            }
            detail = detail.child(rows);
        }

        detail.into_any_element()
    }

    /// One collapsible row of a multi-scalar character.
    fn render_scalar_row(
        &self,
        index: usize,
        scalar: &charinfo::ScalarInfo,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let workspace = cx.entity().downgrade();
        let open = self
            .inspect_scalar_open
            .get(index)
            .copied()
            .unwrap_or(false);
        let trigger = AccordionTrigger::new(("inspect-scalar", index))
            .open(open)
            .h_flex()
            .w_full()
            .gap_1()
            .on_change(move |open, _, _, cx| {
                workspace
                    .update(cx, |this, cx| {
                        if let Some(row) = this.inspect_scalar_open.get_mut(index) {
                            *row = open;
                        }
                        cx.notify();
                    })
                    .ok();
            })
            .child(
                Icon::new(IconName::ChevronRight)
                    .xsmall()
                    .flex_none()
                    .text_color(cx.theme().muted_foreground)
                    .rotate(percentage(if open { 0.25 } else { 0. })),
            )
            // Upstream's label is the code point, in tabular figures so the
            // column of them lines up, then the name in medium weight.
            .child(
                div()
                    .flex_none()
                    .min_w(rems(3.5))
                    .child(scalar.code_point.clone()),
            )
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(scalar.display_name().to_string()),
            );

        v_flex()
            .w_full()
            .child(trigger)
            .when(open, |this| {
                this.child(
                    h_flex()
                        .items_start()
                        .gap_2()
                        .pb_1()
                        .child(
                            div()
                                .flex_none()
                                .min_w(rems(2.))
                                .text_size(rems(1.75))
                                .text_color(cx.theme().muted_foreground)
                                .child(scalar.picture.map_or_else(
                                    || {
                                        char::from_u32(scalar.value)
                                            .map(String::from)
                                            .unwrap_or_default()
                                    },
                                    String::from,
                                )),
                        )
                        .child(self.render_scalar_detail(scalar, index, false, cx)),
                )
            })
            .into_any_element()
    }

    /// A `Grid` of label/value rows — upstream's `ScalarDetailView`.
    ///
    /// `with_code_point` is its `items:` set: `.all` for the single-scalar case,
    /// `[.block, .category]` for a row of a multi-scalar character.
    fn render_scalar_detail(
        &self,
        scalar: &charinfo::ScalarInfo,
        index: usize,
        with_code_point: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut rows = v_flex().gap_0p5();
        let row = |label: &str, value: AnyElement, cx: &App| {
            h_flex()
                .items_start()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .min_w(rems(4.5))
                        .text_right()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("{label}:")),
                )
                .child(div().min_w_0().child(value))
        };

        if with_code_point {
            let code_point = scalar.code_point_with_surrogates();
            rows = rows.child(row(
                "Code Point",
                h_flex()
                    .gap_1()
                    .child(code_point)
                    // Upstream's `DeprecatedBadge`: a bordered word beside the
                    // code point, only when Unicode has deprecated the scalar.
                    .when(scalar.is_deprecated, |this| {
                        this.child(
                            div()
                                .px_0p5()
                                .rounded(cx.theme().radius)
                                .border_1()
                                .border_color(cx.theme().border)
                                .text_color(cx.theme().muted_foreground)
                                .text_xs()
                                .child(localization::t("deprecated")),
                        )
                    })
                    .into_any_element(),
                cx,
            ));
        }

        // The block is a button, not a value: clicking it swaps the name the
        // interface uses for the one `Blocks.txt` gives. An unassigned scalar
        // has no block to toggle, so it stays a muted word.
        let localized = self
            .inspect_block_localized
            .get(index)
            .copied()
            .unwrap_or(true);
        let block = match scalar.block {
            Some(block) if localized => charinfo::display_block_name(block).to_string(),
            Some(block) => block.to_string(),
            None => "No Block".to_string(),
        };
        let mut block_value = Button::new(("inspect-block", index))
            .ghost()
            .xsmall()
            .label(block)
            .tooltip(localization::t("Show the Unicode block name"));
        if scalar.block.is_none() {
            block_value = block_value.disabled(true);
        }
        rows = rows.child(row(
            "Block",
            block_value
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(localized) = this.inspect_block_localized.get_mut(index) {
                        *localized = !*localized;
                    }
                    cx.notify();
                }))
                .into_any_element(),
            cx,
        ));

        rows = rows.child(row(
            "Category",
            div().child(scalar.category.to_string()).into_any_element(),
            cx,
        ));

        // The version is drawn only when Unicode has assigned the scalar, which
        // is upstream's `if let age`.
        if let Some(version) = scalar.version() {
            rows = rows.child(row("Version", div().child(version).into_any_element(), cx));
        }

        rows.into_any_element()
    }

    /// `Text ▸ Advanced Character Count…` — upstream's `toggleAdvancedCounter:`.
    ///
    /// A toggle: while the counter is running the command stops it, which is
    /// what upstream's `dismissAdvancedCharacterCounter` does. It is the same
    /// command the capsule's *Stop Count* runs.
    pub fn advanced_counter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.count_running {
            self.stop_advanced_count(cx);
            return;
        }
        self.advanced_counter_sheet(window, cx);
    }

    /// The sheet that starts the counter — upstream's `CharacterCountOptionsSheetView`.
    ///
    /// Upstream's menu item has no key equivalent, so there is nothing to bind.
    fn advanced_counter_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = Workspace::weak(cx);
        // The panel is built here and kept: the running counter shows the same
        // entity behind its gear, and two of them would be two sets of selects
        // to keep in step.
        let options =
            cx.new(|cx| CountOptionsView::new(workspace.clone(), &self.settings, window, cx));
        self.count_options = Some(options.clone());
        let sheet = cx.new(|cx| CountSheet::new(workspace, options, window, cx));
        window.open_dialog(cx, move |dialog, window, _| {
            let submit = sheet.clone();
            dialog
                .title(localization::t("Advanced Character Count"))
                // `Dialog::w` takes pixels, not a `Length`, so the interface
                // scale is applied by hand rather than by the layout engine.
                .w(window.rem_size() * 32.)
                .child(sheet.clone())
                .on_ok(move |_, window, cx| {
                    submit.update(cx, |sheet, cx| sheet.submit(window, cx));
                    true
                })
        });
    }

    /// Start counting, which is what the sheet's *Start* button does.
    pub fn start_advanced_count(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.count_running = true;
        cx.notify();
    }

    /// Stop counting, and forget the options panel with it.
    pub fn stop_advanced_count(&mut self, cx: &mut Context<Self>) {
        self.count_running = false;
        self.count_options = None;
        self.count_options_open = false;
        // The next count starts in the corner again, as a freshly created
        // capsule does upstream.
        self.count_capsule_offset = (0., 0.);
        self.count_capsule_drag = None;
        cx.notify();
    }

    /// The incompatible characters in the active document, memoised.
    ///
    /// CotEditor's guard is upstream's: a Unicode encoding has nothing to be
    /// incompatible with, and an empty buffer has nothing in it.
    fn incompatible_characters(&self, cx: &App) -> Vec<subtext_core::IncompatibleCharacter> {
        let Some(document) = self.active_document() else {
            return Vec::new();
        };
        let encoding = document.document.encoding();
        if encoding.is_unicode() {
            return Vec::new();
        }
        let Some(text) = self.active_text(cx) else {
            return Vec::new();
        };
        let key = {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            text.hash(&mut hasher);
            hasher.finish()
        };
        if let Some((cached_key, cached_encoding, items)) =
            self.incompatible_cache.borrow().as_ref()
            && *cached_key == key
            && *cached_encoding == encoding
        {
            return items.clone();
        }
        let items = subtext_core::incompatible_characters(&text, encoding);
        *self.incompatible_cache.borrow_mut() = Some((key, encoding, items.clone()));
        items
    }

    /// `Edit ▸ Delete` — `NSTextView.delete:` behind ⌘⌫.
    ///
    /// The text engine handles a bare ⌫ on its own; this is the menu's own
    /// shortcut, which deletes backwards as well rather than to the beginning
    /// of the line, because the menu's key equivalent wins over AppKit's
    /// standard binding.
    pub fn delete_backward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.text_op(window, cx, |text, selection, _| {
            textops::delete_to_beginning_of_line(text, selection)
        });
    }

    /// Option-↑: to the beginning of the previous paragraph.
    ///
    /// CotEditor binds this chord to `moveBackward` + `moveToBeginningOfParagraph`
    /// rather than to a single command, so the caret leaves its own line. The
    /// editor's own `MoveParagraphBackward` is the closest single step; the
    /// two-step behaviour is tracked in docs/FEATURE-MATRIX.md.
    pub fn move_to_previous_paragraph(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.forward_editor_action(
            Box::new(gpui_kit::base::input::MoveParagraphBackward),
            window,
            cx,
        );
    }

    /// Option-↓: to the end of the next paragraph.
    pub fn move_to_next_paragraph_end(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.forward_editor_action(
            Box::new(gpui_kit::base::input::MoveParagraphForward),
            window,
            cx,
        );
    }

    /// Hand an action to the active editor, which is where the input state lives.
    fn forward_editor_action(
        &mut self,
        action: Box<dyn gpui_kit::Action>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        let editor = document.editor().clone();
        window.defer(cx, move |_window, cx| {
            editor.update(cx, |_, cx| {
                cx.dispatch_action(action.as_ref());
            });
        });
    }

    /// CotEditor's *scroll* commands: move the view without moving the caret.
    ///
    /// The editor's public scroll API speaks in scroll-offset units (pixels).
    /// A line is one line height; a page is the viewport height less one line
    /// (so the last visible line stays visible); "to beginning/end" jumps to
    /// the clamp — the editor clamps an out-of-range value to its own bounds.
    pub fn scroll_editor(&mut self, kind: ScrollKind, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        editor.update(cx, |state, cx| {
            let line = state.line_height().map(f32::from).unwrap_or(18.0) as f64;
            let viewport = f32::from(state.input_bounds().size.height) as f64;
            let page = (viewport - line).max(line);
            match kind {
                // Editor scroll offsets are non-positive: moving down makes
                // them more negative, while moving up moves them toward zero.
                ScrollKind::LineUp => state.scroll_by_y_f64(line, cx),
                ScrollKind::LineDown => state.scroll_by_y_f64(-line, cx),
                ScrollKind::PageUp => state.scroll_by_y_f64(page, cx),
                ScrollKind::PageDown => state.scroll_by_y_f64(-page, cx),
                ScrollKind::ToBeginning => state.set_scroll_y_f64(0.0, cx),
                ScrollKind::ToEnd => {
                    state.set_scroll_y_f64((viewport - state.content_height_f64()).min(0.0), cx);
                }
            }
        });
        cx.notify();
    }

    /// `Edit ▸ Complete` (⌥⎋) — upstream's `complete:`.
    ///
    /// Upstream calls `NSTextView.complete(_:)` and lets AppKit draw the list.
    /// SubText draws its own, anchored to the caret, and offers the same
    /// candidates.
    pub fn complete(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        // A command replaces whatever the typing timer was about to do.
        self.completion_auto = None;
        if self.open_completion(cx) {
            return;
        }
        // Upstream's `completions(forPartialWordRange:)` returns nil or an
        // empty list and AppKit then shows nothing at all. SubText says why,
        // which is the same rule the rest of the unimplemented commands follow.
        self.set_status(localization::t("No completions for this word"), cx);
    }

    /// Open the list for the word at the caret.
    ///
    /// Returns whether there is anything to show. A list already open on the
    /// same word keeps its highlight: the automatic timer fires again as the
    /// user pauses, and moving the selection back to the first row each time
    /// would undo a choice they had already made.
    fn open_completion(&mut self, cx: &mut Context<Self>) -> bool {
        let previous = self.completion.take();
        let Some((partial, _)) = self.completions_at_caret(cx) else {
            return false;
        };
        let selected = previous
            .filter(|state| state.start == partial.start)
            .map_or(0, |state| state.selected);
        self.completion = Some(Completion {
            start: partial.start,
            selected,
        });
        cx.notify();
        true
    }

    /// Which sources the Mode pane has switched on.
    fn completion_sources(&self) -> completion::CompletionSources {
        let syntax = self.active_syntax();
        let mode = self.settings.mode_for(syntax.as_deref());
        completion::CompletionSources {
            standard: mode.completion_standard_words,
            document: mode.completion_document_words,
            syntax: mode.completion_syntax_words,
        }
    }

    /// The words the active document's syntax defines.
    fn syntax_completion_words(&self) -> Vec<String> {
        self.active_document()
            .and_then(|document| self.syntaxes.by_name(&document.syntax))
            .map(|syntax| {
                syntax
                    .completions
                    .iter()
                    .map(|item| item.text.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Whether the automatic list should be up — upstream's `performCompletion`.
    ///
    /// Everything it asks for is asked of the live buffer, so the same check
    /// gates the timer and validates it once it fires.
    fn automatic_completion_ready(&self, cx: &App) -> bool {
        let syntax = self.active_syntax();
        if !self
            .settings
            .mode_for(syntax.as_deref())
            .automatic_completion
            || !self.completion_sources().any()
        {
            return false;
        }
        // Upstream refuses while a selection is up: completing would replace
        // the selection rather than continue a word.
        let selection = self.active_selection(cx);
        if !selection.is_empty() {
            return false;
        }
        let Some(text) = self.active_text(cx) else {
            return false;
        };
        let syntax_words = self.syntax_completion_words();
        let first_letters: Vec<char> = syntax_words
            .iter()
            .filter_map(|word| word.chars().next())
            .collect();
        let partial = completion::partial_word_range(&text, selection.start, &first_letters);
        completion::should_complete_automatically(
            &text,
            &partial,
            MINIMUM_AUTOMATIC_COMPLETION_LENGTH,
        )
    }

    /// Restart the automatic-completion timer.
    ///
    /// Called on every insertion. Dropping the previous task cancels it, which
    /// is upstream's `Debouncer.schedule`: the list appears when typing pauses
    /// for [`AUTOMATIC_COMPLETION_DELAY`], not on every character.
    fn schedule_automatic_completion(&mut self, cx: &mut Context<Self>) {
        self.completion_auto = None;
        if !self.automatic_completion_ready(cx) {
            return;
        }
        self.completion_auto = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(AUTOMATIC_COMPLETION_DELAY)
                .await;
            // The caret may have moved, the word may be gone, the setting may
            // have been switched off, or the window may have closed. Upstream
            // re-checks the same guards after the delay; so does this.
            this.update(cx, |workspace, cx| {
                if workspace.automatic_completion_ready(cx) {
                    workspace.open_completion(cx);
                }
            })
            .ok();
        }));
    }

    /// The candidates for the word at the caret.
    ///
    /// `None` when there is no word to complete, no source switched on, or
    /// nothing to offer.
    fn completions_at_caret(&self, cx: &App) -> Option<(Range<usize>, Vec<String>)> {
        let text = self.active_text(cx)?;
        let caret = self.active_selection(cx).start.min(text.len());
        let syntax_words = self.syntax_completion_words();
        let first_letters: Vec<char> = syntax_words
            .iter()
            .filter_map(|word| word.chars().next())
            .collect();
        let partial = completion::partial_word_range(&text, caret, &first_letters);

        let sources = self.completion_sources();
        let candidates = completion::candidates(&text, &partial, sources, &syntax_words);
        (!candidates.is_empty()).then_some((partial, candidates))
    }

    /// What the popup should be showing right now.
    ///
    /// The popup belongs to the *word* it was opened on: typing another
    /// character of that word extends it and re-filters the list, while moving
    /// to a different word abandons the popup.
    fn completion_popup(&self, cx: &App) -> Option<(Range<usize>, Vec<String>)> {
        let anchor = self.completion.as_ref()?;
        let (partial, candidates) = self.completions_at_caret(cx)?;
        (partial.start == anchor.start).then_some((partial, candidates))
    }

    /// Move the highlight, wrapping at both ends as AppKit's list does.
    fn move_completion(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some((_, candidates)) = self.completion_popup(cx) else {
            return;
        };
        let Some(state) = self.completion.as_mut() else {
            return;
        };
        let count = candidates.len();
        state.selected = if down {
            (state.selected + 1) % count
        } else {
            (state.selected + count - 1) % count
        };
        cx.notify();
    }

    /// Put the highlighted candidate in place of the partial word.
    ///
    /// Upstream's `insertCompletion(_:forPartialWordRange:movement:isFinal:)`:
    /// the word replaces the partial, and a word with a parenthesised part
    /// leaves the caret inside it.
    fn apply_completion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((partial, candidates)) = self.completion_popup(cx) else {
            self.completion = None;
            return;
        };
        let Some(word) = self
            .completion
            .and_then(|state| candidates.get(state.selected).cloned())
        else {
            self.completion = None;
            return;
        };
        self.completion = None;

        let selection = completion::selection_after_insert(&word, &partial);
        self.text_op(window, cx, move |text, _, _| {
            let mut out = String::with_capacity(text.len() + word.len());
            out.push_str(&text[..partial.start]);
            out.push_str(&word);
            out.push_str(&text[partial.end..]);
            textops::Edit {
                text: out,
                selection,
            }
        });
        // The insertion above grew the buffer, which scheduled the next
        // automatic list. Upstream's `insertCompletion` cancels the debouncer
        // instead of re-arming it, so the list does not reopen over the word
        // the user just chose.
        self.completion_auto = None;
    }

    /// Dismiss the popup without inserting anything.
    fn cancel_completion(&mut self, cx: &mut Context<Self>) {
        self.completion_auto = None;
        if self.completion.take().is_some() {
            cx.notify();
        }
    }

    /// The completion popup itself: a list anchored to the word being completed.
    ///
    /// The list is not virtualized. It is a transient popup whose length is
    /// bounded by the words sharing a prefix, and its rows are one line of text
    /// each — see the gap table.
    fn render_completion(
        &self,
        rem: gpui_kit::Pixels,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (partial, candidates) = self.completion_popup(cx)?;
        let selected = self
            .completion
            .map_or(0, |state| state.selected)
            .min(candidates.len() - 1);
        let editor = self.active_document()?.editor().clone();
        // Anchored to the *end* of the partial word — the caret.
        let anchor = editor
            .read(cx)
            .range_to_bounds(&(partial.end..partial.end))?;

        let mut rows = v_flex().w_full();
        for (index, candidate) in candidates.iter().enumerate() {
            rows = rows.child(
                div()
                    .id(("completion", index))
                    .w_full()
                    .px_2()
                    .py_0p5()
                    .truncate()
                    .when(index == selected, |this| {
                        this.bg(cx.theme().accent)
                            .text_color(cx.theme().accent_foreground)
                    })
                    // A click picks a row, which is what a pointer user expects
                    // of a list that has a highlight.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            if let Some(state) = this.completion.as_mut() {
                                state.selected = index;
                            }
                            this.apply_completion(window, cx);
                        }),
                    )
                    .child(candidate.clone()),
            );
        }

        Some(
            Positioner::side(anchor)
                .placement(Placement::Bottom)
                // `Positioner` takes pixels, so the design scale is applied
                // by hand here the way `Dialog::w` does.
                .offset(rem * 0.25)
                .margin(rem * 0.5)
                .occlude()
                .child(
                    v_flex()
                        .id("completion-list")
                        .min_w(rems(12.))
                        .max_w(rems(28.))
                        .max_h(rems(14.))
                        .overflow_y_scroll()
                        .p_1()
                        .popover_style(cx)
                        .shadow_md()
                        .child(rows),
                )
                .into_any_element(),
        )
    }

    /// The running counter's capsule.
    ///
    /// `None` while the counter is stopped. Upstream floats it over the text at
    /// the top-right and lets the user drag it anywhere; SubText pins it there
    /// and does not drag — see the gap table.
    fn render_count_capsule(
        &self,
        rem: gpui_kit::Pixels,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.count_running {
            return None;
        }
        let options = self.settings.count_options();
        let (text, selection) = {
            let document = self.active_document()?;
            let state = document.editor().read(cx);
            (state.value().to_string(), state.selected_range())
        };
        // Upstream counts the selection while there is one and the whole
        // document otherwise, which is what makes the capsule useful while
        // editing rather than only after.
        let count = if selection.is_empty() {
            options.count(&text)
        } else {
            text.get(selection)
                .and_then(|selected| options.count(selected))
        };
        // `count_parts` returns the English words, which are what the tests
        // pin down; the capsule draws their translation.
        let (number, suffix) = crate::count_panel::count_parts(count, options.unit);
        let suffix = localization::t(&suffix).to_string();

        let mut row = h_flex().items_center().gap_2();
        if count.is_none() {
            // Upstream's "failed" is drawn with a filled warning triangle.
            row = row.child(
                Icon::new(IconName::TriangleAlert)
                    .xsmall()
                    .text_color(cx.theme().danger),
            );
        }
        row = row
            .when(!number.is_empty(), |this| {
                this.child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .font_family(cx.theme().mono_font_family.clone())
                        .child(number),
                )
            })
            .child(div().text_color(cx.theme().muted_foreground).child(suffix));

        // The gear opens the same options panel the sheet showed, so the count
        // can be adjusted while it is watched.
        if let Some(options_view) = self.count_options.clone() {
            row = row.child(
                Popover::new("count-options")
                    .open(self.count_options_open)
                    .on_open_change({
                        let workspace = cx.entity().downgrade();
                        move |open, _, cx| {
                            let open = *open;
                            workspace
                                .update(cx, |workspace, cx| {
                                    workspace.count_options_open = open;
                                    cx.notify();
                                })
                                .ok();
                        }
                    })
                    .trigger(
                        Button::new("count-options-trigger")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Settings)
                            .accessibility_label(localization::t("Show options"))
                            .tooltip(localization::t("Show options")),
                    )
                    .content(move |_, _, _| {
                        div().p_3().child(options_view.clone()).into_any_element()
                    }),
            );
        }

        let capsule = h_flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_1()
            .rounded_full()
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .shadow_md()
            .child(row)
            // Dragging is the capsule's own business: a press records where the
            // pointer was, each move shifts the offset by the distance it
            // travelled, and releasing ends the drag. Deltas come from
            // successive window positions, so no frame conversion is needed.
            //
            // Nothing is clamped: the capsule is clipped by the editor area it
            // floats over, which is what happens upstream at the edge too.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &gpui_kit::MouseDownEvent, _, cx| {
                    this.count_capsule_drag =
                        Some((f32::from(event.position.x), f32::from(event.position.y)));
                    cx.notify();
                }),
            )
            .on_mouse_move(
                cx.listener(|this, event: &gpui_kit::MouseMoveEvent, _, cx| {
                    let Some((last_x, last_y)) = this.count_capsule_drag else {
                        return;
                    };
                    let (x, y) = (f32::from(event.position.x), f32::from(event.position.y));
                    this.count_capsule_offset =
                        drag_capsule_offset(this.count_capsule_offset, (last_x, last_y), (x, y));
                    this.count_capsule_drag = Some((x, y));
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.count_capsule_drag.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            // Upstream's context menu: the number, then the way out. The copy
            // is the bare count, not the sentence around it.
            .context_menu({
                let count = count.map(crate::count_panel::grouped_count);
                let stop = cx.entity().downgrade();
                move |menu, _, _| {
                    let menu = match &count {
                        Some(number) => menu
                            .item(PopupMenuItem::new(localization::t("Copy")).on_click({
                                let number = number.clone();
                                move |_, window, cx| {
                                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                        number.clone(),
                                    ));
                                    let _ = window;
                                }
                            }))
                            .separator(),
                        None => menu,
                    };
                    menu.item(PopupMenuItem::new(localization::t("Stop Count")).on_click({
                        let workspace = stop.clone();
                        move |_, _, cx| {
                            workspace
                                .update(cx, |workspace, cx| {
                                    workspace.stop_advanced_count(cx);
                                })
                                .ok();
                        }
                    }))
                }
            })
            .into_any_element();

        let (right, down) = self.count_capsule_offset;
        Some(
            div()
                .absolute()
                .top(rem * 0.5 + px(down))
                .right(rem * 0.5 + px(right))
                .child(capsule)
                .into_any_element(),
        )
    }

    // ---- windows ---------------------------------------------------------

    /// Open the settings window, or bring the existing one forward.
    pub fn toggle_settings(&mut self, cx: &mut Context<Self>) {
        self.open_settings(None, cx);
    }

    /// Show the settings window, on a particular pane.
    ///
    /// *Edit Snippets…* uses this: the command lives in the menu bar, but what
    /// it opens is one pane of the settings window. CotEditor reaches it the
    /// same way — `SnippetManager` asks the settings window controller to come
    /// forward on the Snippets pane.
    pub fn show_settings_pane(&mut self, pane: SettingsPane, cx: &mut Context<Self>) {
        self.open_settings(Some(pane), cx);
    }

    /// Bring up the encoding list editor: the settings window on the Format
    /// pane, with the *Edit List…* dialog over it.
    ///
    /// Upstream's `showEncodingsListEditor` is these two steps in this order —
    /// `openPane(.format)`, then a request the pane answers by presenting the
    /// sheet it owns. SubText has the pane open the dialog itself, so what
    /// crosses between the two windows is a call rather than a request; but the
    /// call has to wait for the window, because `open_settings` defers the
    /// window's creation and there is nothing to call until that has run. Both
    /// defers go on the same queue, in this order, so the second one sees the
    /// handle the first one stored.
    pub fn show_encoding_list_editor(&mut self, cx: &mut Context<Self>) {
        self.open_settings(Some(SettingsPane::Format), cx);

        let weak = cx.entity().downgrade();
        cx.defer(move |cx| {
            // Read and release the Workspace borrow before touching the
            // settings window: `edit_encoding_list` reads the settings back
            // through this Workspace, and nesting that read inside its own
            // update would hit GPUI's re-entrant entity guard.
            //
            // The view is held weakly, so `WeakEntity::update_in` is the call
            // for it: it finds the entity's own window instead of taking one,
            // which is what a deferred effect has. `Entity::update_in` would
            // need a `VisualContext`, and an effect only has the `App`.
            let view = weak
                .read_with(cx, |workspace, _| workspace.settings_view.clone())
                .ok()
                .flatten();
            let Some(view) = view else {
                return;
            };
            view.update_in(cx, |settings, window, cx| {
                settings.edit_encoding_list(window, cx);
            })
            .ok();
        });
    }

    /// Bring the settings window forward, opening it if it is not up.
    ///
    /// `pane` is `None` when the caller does not care which pane is showing,
    /// which is the plain Settings… command: moving a window the user has
    /// already arranged would be a surprise.
    fn open_settings(&mut self, pane: Option<SettingsPane>, cx: &mut Context<Self>) {
        if let Some(handle) = self.settings_window {
            // The window's root view is the Base `Root`, not the settings view:
            // `gpui_kit::open_window` wraps whatever the builder returns, so
            // that the window carries the component facilities — overlays,
            // notifications, focus restoration — a view cannot install itself.
            // The view is therefore held separately, and the handle is only
            // asked whether the window is still up.
            if handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
            {
                if let (Some(pane), Some(view)) = (
                    pane,
                    self.settings_view.as_ref().and_then(WeakEntity::upgrade),
                ) {
                    view.update(cx, |settings, cx| settings.show(pane, cx));
                }
                return;
            }
            self.settings_window = None;
            self.settings_view = None;
        }

        let workspace = cx.entity();
        let weak = workspace.downgrade();
        let options = WindowOptions {
            // A settings sheet is a column of labelled controls, not a document:
            // without an explicit size the window opened at the main window's
            // width and left two thirds of itself empty. 620 × 540 is upstream's
            // window, which the toolbar of nine panes and the widest pane
            // (Format's encoding list) both fit inside.
            //
            // Platform window geometry, not design scale: a window size is a
            // constraint on the OS window, so it stays in pixels.
            window_bounds: Some(WindowBounds::centered(
                None,
                gpui_kit::size(px(620.), px(540.)),
                cx,
            )),
            window_min_size: Some(gpui_kit::size(px(620.), px(480.))),
            // Upstream's style mask is `[.closable, .titled]`: there is no
            // resize grip, because the window takes the selected pane's height
            // itself (see `SettingsWindow::on_pane_measured`).
            is_resizable: false,
            // The pane paints its own titlebar — the pane name centred over
            // the nine-cell toolbar, which is the arrangement upstream's
            // toolbar-style window has and AppKit's titlebar cannot produce.
            // These options make the content view full size and hide the
            // native title, and let the app own the drag so a click on a
            // toolbar cell does not become a window move.
            ..gpui_kit::component::TitleBar::window_options()
        };

        // The settings window reads the settings and the syntax list *through*
        // this workspace — it holds a weak handle rather than a copy, so that
        // there is only ever one source of truth. But `open_window` builds and
        // draws the new root view before it returns, and every command that
        // reaches here is dispatched from inside `Workspace::update`, which has
        // the workspace leased and therefore unreadable. Deferring the whole
        // thing to the end of the effect cycle is what makes the read legal:
        // by then the update has returned and the workspace is back in the
        // entity map. Opening a window is not something the caller waits on, so
        // nothing is lost by it happening a moment later.
        cx.defer(move |cx| {
            // Nothing to attach the window to if the workspace has gone.
            if weak.upgrade().is_none() {
                return;
            }
            let root = weak.clone();
            let opened = gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| SettingsWindow::new(root, pane, window, cx))
            });
            workspace.update(cx, |workspace, cx| match opened {
                Ok((handle, settings)) => {
                    workspace.settings_window = Some(handle);
                    workspace.settings_view = Some(settings.downgrade());
                }
                Err(error) => workspace.set_status(error.to_string(), cx),
            });
        });
    }

    pub fn show_about(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.about_window {
            if handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
            {
                return;
            }
            self.about_window = None;
        }
        let options = WindowOptions {
            // Upstream's About panel is 200 points of identity column beside a
            // 350-point description pane, 320 points tall. Without an explicit
            // bound the window opens at the default document size, which turns
            // a small panel into a mostly-empty sheet.
            window_bounds: Some(WindowBounds::centered(
                None,
                gpui_kit::size(px(551.), px(320.)),
                cx,
            )),
            // As above: an OS window constraint, not a design measurement.
            window_min_size: Some(gpui_kit::size(px(551.), px(320.))),
            is_resizable: false,
            ..Default::default()
        };
        match gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| AboutView::new())) {
            Ok((handle, _about)) => self.about_window = Some(handle),
            Err(error) => self.set_status(error.to_string(), cx),
        }
    }

    /// Look for a newer release — *Check for Updates…*, and the launch check.
    ///
    /// `automatic` is the launch path. It honours the General pane's *Check for
    /// updates automatically* switch and the one-day interval, and it does not
    /// turn a failed request into a dialog: a launch is not a question, and a
    /// laptop without a network would otherwise answer it with an alert every
    /// morning. Asking for the check explicitly ignores both — that is what
    /// asking means — but still reads the beta channel, which is a choice about
    /// *what* to offer rather than about *when* to look.
    pub fn check_for_updates(&mut self, automatic: bool, cx: &mut Context<Self>) {
        if crate::update::is_checking(cx) {
            if !automatic {
                self.notice(localization::t("Checking for updates…"), cx);
            }
            return;
        }
        if automatic {
            if !self.settings.general.enable_automatic_update_checks {
                return;
            }
            if !crate::update::check_is_due(
                self.settings.general.last_update_check,
                crate::update::now_seconds(),
            ) {
                return;
            }
        } else {
            self.notice(localization::t("Checking for updates…"), cx);
        }

        crate::update::begin(cx);
        let http = cx.http_client();
        let allow_prerelease = self.settings.general.checks_updates_for_beta;
        cx.spawn(async move |this, cx| {
            let result = crate::update::check(http, allow_prerelease).await;
            // Clear the application-wide flag before reporting: the workspace
            // that asked may have closed while the request was in flight, and
            // the flag belongs to the application, not to the window.
            cx.update(crate::update::finish);
            this.update_in(cx, |workspace, window, cx| {
                workspace.finish_update_check(result, automatic, window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Report what [`Self::check_for_updates`] found.
    ///
    /// A successful answer — update or not — records the time, which is what
    /// makes the daily interval start again; a failed one records nothing, so
    /// the next launch asks again. Sparkle's `SULastCheckTime` is the same
    /// field with the same meaning.
    fn finish_update_check(
        &mut self,
        result: anyhow::Result<Option<crate::update::Update>>,
        automatic: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let found = match result {
            Ok(found) => {
                self.settings.general.last_update_check = Some(crate::update::now_seconds());
                let _ = self.settings.save();
                found
            }
            Err(error) => {
                log::warn!("could not check for updates: {error:#}");
                if !automatic {
                    self.show_alert(
                        localization::t("Couldn’t check for updates."),
                        localization::t(crate::update::failure_message(&error)),
                        window,
                        cx,
                    );
                }
                return;
            }
        };

        match found {
            Some(update) => self.announce_update(update, window, cx),
            None if automatic => {}
            None => {
                let installed = crate::update::current_version().to_string();
                self.show_alert(
                    localization::t("You’re up to date!"),
                    &localization::tf("SubText {} is the latest version.", &[&installed]),
                    window,
                    cx,
                );
            }
        }
    }

    /// The dialog that offers a newer release.
    ///
    /// The button opens the archive for this platform in the default browser.
    /// It does not install anything: see the boundary at the top of
    /// [`crate::update`] for why an unsigned bundle is not something this
    /// window may replace underneath the running process.
    fn announce_update(
        &mut self,
        update: crate::update::Update,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let installed = crate::update::current_version().to_string();
        // The tag, not the parsed version: a prerelease is `0.5.0-beta.1`, and
        // `Version` keeps only the numbers it compares by. Offering "0.5.0"
        // for a beta would name a release that does not exist.
        let released = update
            .tag
            .strip_prefix('v')
            .or_else(|| update.tag.strip_prefix('V'))
            .unwrap_or(&update.tag)
            .to_owned();
        let title = SharedString::from(localization::t("A new version of SubText is available."));
        let description = SharedString::from(localization::tf(
            "SubText {} is available. The installed version is {}.",
            &[&released, &installed],
        ));
        let download = SharedString::from(localization::t("Download"));
        let later = SharedString::from(localization::t("Later"));
        let url = update.download_url;
        window.open_alert_dialog(cx, move |alert, _, _| {
            // Cloned per call: the builder is `Fn` because a window may lay the
            // same dialog out more than once, and `on_ok` below consumes its
            // own copy.
            let url = url.clone();
            alert
                .title(title.clone())
                .description(description.clone())
                .show_cancel(true)
                .ok_text(download.clone())
                .cancel_text(later.clone())
                .on_ok(move |_, _, cx| {
                    cx.open_url(&url);
                    true
                })
        });
    }

    /// A one-button alert that only says something.
    fn show_alert(
        &mut self,
        title: &str,
        description: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = SharedString::from(title.to_owned());
        let description = SharedString::from(description.to_owned());
        let ok = SharedString::from(localization::t("OK"));
        window.open_alert_dialog(cx, move |alert, _, _| {
            alert
                .title(title.clone())
                .description(description.clone())
                .ok_text(ok.clone())
        });
    }

    /// Show the Donation panel — CotEditor's *CotEditor ▸ Donate…*.
    ///
    /// Upstream's panel is a fixed 560-point `NSPanel` that stays visible when
    /// the app deactivates. The content differs only where it has to: SubText
    /// has no App Store build and no donation account, so the panel says that
    /// and points at the project it reimplements.
    pub fn show_donation(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.donation_window {
            if handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
            {
                return;
            }
            self.donation_window = None;
        }
        let options = WindowOptions {
            // Upstream's 560-point content width, with room for the icon,
            // the two paragraphs and the links.
            window_bounds: Some(WindowBounds::centered(
                None,
                gpui_kit::size(px(560.), px(380.)),
                cx,
            )),
            window_min_size: Some(gpui_kit::size(px(560.), px(380.))),
            is_resizable: false,
            ..Default::default()
        };
        match gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| DonationView::new())) {
            Ok((handle, _donation)) => self.donation_window = Some(handle),
            Err(error) => self.set_status(error.to_string(), cx),
        }
    }

    /// Show the console, or bring it forward — CotEditor's `Script ▸ Show
    /// Console`.
    ///
    /// The window holds no state of its own: the log is a `Global`, so the
    /// window is only a view onto it and reopening it shows the entries from
    /// before it was closed, which is what a console is for.
    pub fn show_console(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.console_window {
            if handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
            {
                return;
            }
            self.console_window = None;
        }

        let Some(console) = console::ConsoleHandle::get(cx) else {
            self.set_status(localization::t("The console is not available"), cx);
            return;
        };
        let log = console.entity().clone();
        let options = WindowOptions {
            // Upstream's panel opens at 360 × 200 — an OS window geometry, not
            // a design measurement, so it stays in pixels.
            window_bounds: Some(WindowBounds::centered(
                None,
                gpui_kit::size(px(360.), px(200.)),
                cx,
            )),
            window_min_size: Some(gpui_kit::size(px(280.), px(140.))),
            ..Default::default()
        };
        match gpui_kit::open_window(options, cx, |_, cx| {
            cx.new(|cx| console::ConsoleView::new(log, cx))
        }) {
            Ok((handle, _)) => self.console_window = Some(handle),
            Err(error) => self.set_status(error.to_string(), cx),
        }
    }

    /// Write one entry to the console, whether or not its window is open.
    fn log_to_console(&mut self, title: Option<String>, message: String, cx: &mut Context<Self>) {
        // The console is created at launch, so a missing one only happens in a
        // test that builds a workspace without it.
        if let Some(console) = console::ConsoleHandle::get(cx) {
            console.entity().update(cx, |console, cx| {
                console.append(console::Log::now(title, message), cx)
            });
        }
    }

    /// The Quick Actions bar — CotEditor's ⌘K.
    ///
    /// A floating panel over this window, sized to its content and centred, as
    /// upstream's `NSPanel` is. It is opened the way the settings window is,
    /// and for the same reason: `open_window` builds and draws the new root
    /// view before it returns, and this is reached from inside
    /// `Workspace::update`, which has the workspace leased and therefore
    /// unreadable. Deferring the whole thing to the end of the effect cycle is
    /// what makes the new view's read of the workspace legal.
    pub fn show_quick_actions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(handle) = self.quick_actions_window {
            if handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
            {
                return;
            }
            self.quick_actions_window = None;
        }

        let workspace = cx.entity();
        let weak = workspace.downgrade();
        // The panel runs its commands against *this* window, whichever window
        // happens to be key when a command is confirmed.
        let document_window = window.window_handle();
        // The commands are read off the bar as it stands now, which is what
        // upstream does when it shows the panel and the only way the runtime
        // items can be in the list at all: what the bar offers depends on the
        // document in front and on the scripts in the user's folder.
        let commands = menus::commands(&self.menu_state());
        // The panel is as tall as its content, so it opens at the height of an
        // empty bar and grows as the query brings results in. The metrics come
        // from this window because the two share a theme.
        let bounds = WindowBounds::centered(
            None,
            gpui_kit::size(
                window.rem_size() * command_bar::WIDTH,
                command_bar::window_height(0, window),
            ),
            cx,
        );
        let options = WindowOptions {
            window_bounds: Some(bounds),
            // Upstream's panel hides all three window buttons, hides its
            // title, and lets the whole surface drag the panel. `titlebar:
            // None` is the one style mask that leaves the buttons off.
            titlebar: None,
            kind: WindowKind::Floating,
            // The panel draws its own rounded surface, so the window behind it
            // has to be see-through at the corners.
            window_background: WindowBackgroundAppearance::Transparent,
            is_resizable: false,
            ..Default::default()
        };

        cx.defer(move |cx| {
            // Nothing to attach the panel to if the workspace has gone.
            if weak.upgrade().is_none() {
                return;
            }
            let root = weak.clone();
            let opened = gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| CommandBar::new(commands, root, document_window, window, cx))
            });
            workspace.update(cx, |workspace, cx| match opened {
                Ok((handle, _panel)) => workspace.quick_actions_window = Some(handle),
                Err(error) => workspace.set_status(error.to_string(), cx),
            });
        });
    }

    // ---- rendering -------------------------------------------------------

    fn render_toolbar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let syntax = self
            .active_document()
            .map(|document| document.syntax.to_string())
            .unwrap_or_default();
        let has_document = self.active_document().is_some();
        let mode = self.settings.window.toolbar_display_mode;

        // The items and their order are the user's, from the customization
        // palette. The default is upstream's text-document toolbar — syntax, a
        // flexible space, the inspector toggle — not the row of file commands
        // that used to be here.
        //
        // The bar has no width, background or border of its own: it is drawn
        // inside the title bar (see `render`), which supplies all three, and
        // which is also why it needs no left padding for the traffic lights —
        // the title bar reserves their corner before its children begin.
        // It does need a small one for the title itself: the title is the
        // bar's first child, and an item dropped to the left of a flexible
        // space would otherwise sit flush against it.
        //
        // It takes the room the title leaves and aligns its items to the right
        // edge, which is where upstream's toolbar sits. The mouse handler is
        // the other half of that: the title bar drags the window from its
        // background, and a drag that starts on a toolbar item has to stay a
        // drag of that item.
        //
        // The right edge is not always the window's, though. The inspector
        // tracking separator splits the bar in two: the items before it belong
        // to the content view and end at the content/inspector divider, and the
        // ones after it are laid out over the inspector's header. AppKit's own
        // placement is visible in the reference window — with the tracked item
        // set, everything from 格式 to 查找 ends at 849.5 of a 960-point window
        // while the inspector is closed, and the toggle sits at 910–946.5 — so
        // the content side is trailing-aligned, not leading-aligned as a
        // flexible space alone would make it. That is what `split` below
        // reproduces: a head row that fills whatever is left of the divider and
        // justifies its items against it, then the separator's empty 4-point
        // slot, then a tail row sized to the inspector. The slot is all the
        // reference draws in a running window — see
        // `render_tracking_separator` for the colors and the customization-mode
        // outline.
        let mut bar = h_flex()
            .flex_1()
            .min_w_0()
            // The full strip, so that an item can be pinned to the top inset
            // in the two-line mode instead of being centred with its caption.
            .h_full()
            .pl_2()
            .pr(rems(TOOLBAR_TRAILING_PADDING_REMS))
            .gap(px(TOOLBAR_ITEM_GAP))
            .items_center()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

        // While the palette is open this bar is the surface AppKit edits: a row
        // can be dragged along it to reorder, a tile or strip item can be
        // dragged down into it, and the default set can be dropped anywhere on
        // it. Outside customization it is inert, exactly as upstream's is.
        let sheet = self.toolbar_sheet.as_ref().map(Entity::downgrade);
        if let Some(sheet) = sheet.clone() {
            let dropped = move |drag: &ToolbarDrag, _window: &mut Window, cx: &mut App| {
                sheet
                    .update(cx, |sheet, cx| {
                        match drag {
                            ToolbarDrag::Palette { item, .. } => sheet.add(*item),
                            // A row dropped on the bar's empty part keeps its
                            // place: reordering happens by dropping *on* a row.
                            ToolbarDrag::Row { .. } => return,
                            ToolbarDrag::DefaultSet => sheet.reset(),
                        }
                        sheet.write(cx);
                    })
                    .ok();
            };
            bar = bar.on_drop::<ToolbarDrag>(dropped);
        }

        // Upstream's `.inspectorTrackingSeparator` is in the toolbar's immovable
        // set, not in the palette, so a saved list can never hold it. Where it
        // goes is therefore derived: AppKit inserts it just before the run of
        // spaces that precedes the inspector toggle — syntax ▸ separator ▸
        // flexible space ▸ toggle in upstream's default set, and find ▸
        // separator ▸ flexible space ▸ toggle in the reference window's
        // customized one.
        let split = self
            .settings
            .toolbar_items
            .iter()
            .rposition(|item| *item == ToolbarItemId::ToggleInspector)
            .map(|toggle| {
                let mut at = toggle;
                while at > 0
                    && matches!(
                        self.settings.toolbar_items[at - 1],
                        ToolbarItemId::Space | ToolbarItemId::FlexibleSpace
                    )
                {
                    at -= 1;
                }
                at
            });
        let inspector_shown = self.settings.window.show_inspector;
        let rem = window.rem_size().as_f32();
        let inspector_width = self.settings.window.inspector_width * rem;
        let mut head: Vec<AnyElement> = Vec::new();
        let mut tail: Vec<AnyElement> = Vec::new();

        let target = cx.theme().accent.opacity(0.15);
        for (index, item) in self.settings.toolbar_items.iter().copied().enumerate() {
            let in_tail = split.is_some_and(|split| index >= split);
            if split == Some(index) {
                tail.push(self.render_tracking_separator(sheet.is_some(), cx));
            }
            let drawn = self.render_toolbar_item(item, &syntax, has_document, mode, window, cx);
            // The flexible space stays a direct child: its `flex_1` is what
            // holds the trailing items against the right edge, and wrapping it
            // in a `flex_none` slot would collapse the gap it exists to make.
            if sheet.is_none() || item == ToolbarItemId::FlexibleSpace {
                if in_tail {
                    // With the inspector closed the tail is only as wide as its
                    // items, so a flexible space there has no room to expand and
                    // AppKit gives it no width at all — not even the two item
                    // gaps a zero-width child would cost. Leaving it out is the
                    // same picture with the reference's spacing.
                    if inspector_shown || item != ToolbarItemId::FlexibleSpace {
                        tail.push(drawn);
                    }
                } else {
                    head.push(drawn);
                }
                continue;
            }
            let drag = ToolbarDrag::Row {
                from: index,
                item,
                label: localization::t(item.palette_label()).into(),
            };
            let drop_sheet = sheet.clone();
            let dropped = move |drag: &ToolbarDrag, _window: &mut Window, cx: &mut App| {
                let Some(sheet) = drop_sheet.clone() else {
                    return;
                };
                sheet
                    .update(cx, |sheet, cx| {
                        match drag {
                            ToolbarDrag::Palette { item, .. } => sheet.insert_at(*item, index),
                            ToolbarDrag::Row { from, .. } => sheet.move_row(*from, index),
                            ToolbarDrag::DefaultSet => sheet.reset(),
                        }
                        sheet.write(cx);
                    })
                    .ok();
            };
            let slot = div()
                // The wrapper is full height so a rounded capsule and a caption
                // stay stacked the way `render_toolbar_item` drew them.
                .id(("toolbar-slot", index))
                .relative()
                .flex_none()
                .h_full()
                .flex()
                .items_center()
                .cursor_grab()
                .on_drag(drag.clone(), |drag: &ToolbarDrag, _, _, cx| {
                    drag.preview(cx)
                })
                .on_drop::<ToolbarDrag>(dropped)
                .drag_over::<ToolbarDrag>(move |style, _, _, _| style.bg(target))
                .child(drawn)
                // The item's own control is a `Button`, and a *disabled* one
                // stops the mouse-down it consumes (base/src/button.rs). A
                // Plain Text document disables Comment and a read-only one
                // disables the indent pair, so those items would never start
                // a drag from their body. AppKit's toolbar is inert while its
                // customization palette is open — an item there can only be
                // dragged, not clicked — so a transparent handle is laid over
                // the control. It is drawn last, which puts its hitbox above
                // the button's, so the press reaches the drag source first and
                // the button never is the one that sees it.
                .child(
                    div()
                        .id(("toolbar-drag-handle", index))
                        .absolute()
                        .inset_0()
                        .cursor_grab()
                        .on_drag(drag, |drag: &ToolbarDrag, _, _, cx| drag.preview(cx)),
                )
                // The drag targets are the only part of the bar the UI test
                // can point at: a bare `div` with an id stays out of the
                // observation registry.
                .test_support();
            if in_tail {
                tail.push(slot.into_any_element());
            } else {
                head.push(slot.into_any_element());
            }
        }

        let head_row = h_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .justify_end()
            .items_center()
            .gap(px(TOOLBAR_ITEM_GAP))
            .children(head);
        bar = bar.child(head_row);
        if split.is_some() {
            let mut tail_row = h_flex()
                .flex_none()
                .h_full()
                .items_center()
                .gap(px(TOOLBAR_ITEM_GAP))
                .children(tail);
            if inspector_shown {
                // The divider is at `window - inspector`; the bar's trailing
                // padding is already outside this row, so the row covers the
                // inspector's width minus that padding and the separator lands
                // on the divider itself.
                tail_row = tail_row.w(px(
                    (inspector_width - TOOLBAR_TRAILING_PADDING_REMS * rem).max(0.)
                ));
            }
            bar = bar.child(tail_row);
        }
        bar
    }

    /// AppKit's inspector tracking separator — an empty slot in the bar.
    ///
    /// The item takes 4 points whether or not the inspector is open, and that
    /// slot is why the reference leaves 17.5 points between the last content
    /// item and the toggle (6.75 + 4 + 6.75) while two neighbouring items are
    /// 6.5 apart: find ends at 1785 and the toggle starts at 1821 in a
    /// 1920-pixel-wide 2× capture.
    ///
    /// It draws no ink in a running window. Four reference windows captured
    /// with the inspector closed — cot-ref.md, 未命名, a.md and the plain-text
    /// 临时记录-AI编程.txt — all have the bar's white background running
    /// straight through that gap, with nothing darker than 252 anywhere
    /// between the two items. An earlier version of this comment claimed the
    /// opposite and drew a permanent outline.
    ///
    /// The hollow 4 × 36-point box — a 1-point RGB 197 stroke, nothing filled —
    /// belongs to *customization*: AppKit outlines the toolbar's immovable
    /// items (this one and the flexible spaces) while the bar can be edited.
    /// The only captured window that shows it is 未命名2 with the customization
    /// sheet open, where it measures 8 × 72 pixels at 2× with its vertical
    /// strokes at x = 1798..1799 and 1804..1805, and the customization fill
    /// (242) behind them. So the box is drawn only while `customizing`; the
    /// slot is invisible the rest of the time.
    fn render_tracking_separator(&self, customizing: bool, cx: &mut Context<Self>) -> AnyElement {
        let slot = div().flex_none().w(px(4.)).h(px(36.));
        if customizing {
            slot.border(px(1.))
                .border_color(toolbar_ink(cx).opacity(TOOLBAR_TRACKING_STROKE))
                .into_any_element()
        } else {
            slot.into_any_element()
        }
    }

    /// Whether `item` is available for `syntax`, following the validation
    /// CotEditor installs on its text view.
    ///
    /// `EditorTextView.validateUserInterfaceItem(_:)` (`:1155-1269`) answers
    /// the two document-bound items, and it does not answer them alike:
    ///
    /// * `toggleComment` returns `self.isEditable && (!self.commentDelimiters
    ///   .inlines.isEmpty || !self.commentDelimiters.blocks.isEmpty)` — a
    ///   Plain Text document has no delimiters, so its Comment item greys out.
    /// * `shiftRight`, `shiftLeft`, `convertIndentationToSpaces`,
    ///   `convertIndentationToTabs`, `moveLineUp`, `moveLineDown`, … return
    ///   `self.isEditable` alone, so the Indent pair greys out only for a
    ///   read-only document and stays live in Plain Text.
    ///
    /// That asymmetry is upstream's, not a rendering choice here — and it is
    /// why Plain Text changes exactly one toolbar item. The three remaining
    /// pairs act on the window or the view rather than the document, so their
    /// halves never validate.
    fn toolbar_item_enabled(&self, item: ToolbarItemId, syntax: &str) -> bool {
        match item {
            ToolbarItemId::Comment => {
                let delimiters = self
                    .syntaxes
                    .by_name(syntax)
                    .map(Syntax::comment_delimiters)
                    .unwrap_or_default();
                self.active_editable()
                    && (delimiters.inline.is_some() || delimiters.block.is_some())
            }
            ToolbarItemId::Indent => self.active_editable(),
            _ => true,
        }
    }

    /// One toolbar item, drawn the way its `NSToolbarItem` is.
    ///
    /// AppKit puts the label of a text-mode item *under* its control, centred,
    /// in the bar's secondary colour, and makes the bar taller to hold it. The
    /// control keeps its own representation either way, so this wrapper draws
    /// the control in its icon form and adds the caption beneath it. The spaces
    /// have no caption: AppKit draws them as blanks.
    ///
    /// The bar has two shapes, not three: a side-by-side capture of AppKit's
    /// `.labelOnly` and `.iconAndLabel` with CotEditor's item shapes produced
    /// identical windows, glyphs and captions included, while `.iconOnly` was
    /// the shorter bar without captions. So both text modes take the caption
    /// branch here and only `IconOnly` skips it — see
    /// `ToolbarDisplayMode::title_bar_height`.
    ///
    /// The four pairs are `NSToolbarItemGroup`s — one bordered capsule around
    /// both halves, not two loose buttons. Upstream draws the halves as a
    /// `selectOne` group: a 78 × 37 pill with a 5 % fill, and the chosen half
    /// as a 32 × 28 stadium inset inside it, not as one tall filled button
    /// butted against another. The momentary groups (text size, indent) never
    /// look pressed. A single item that changes a setting shows the change by
    /// swapping its picture, which is upstream's `StatableToolbarItem` — the
    /// fill stays put, so these report their state to assistive technology
    /// with `toggled` rather than painting it.
    fn render_toolbar_item(
        &self,
        item: ToolbarItemId,
        syntax: &str,
        has_document: bool,
        mode: ToolbarDisplayMode,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let spacer = matches!(
            item,
            ToolbarItemId::Space | ToolbarItemId::FlexibleSpace | ToolbarItemId::Unknown
        );
        if mode == ToolbarDisplayMode::IconOnly || spacer {
            return self.render_toolbar_control(item, syntax, has_document, mode, window, cx);
        }
        // The control itself is always the glyph in the caption modes: the
        // caption is the text, and drawing the words twice — once in the
        // capsule and once under it — would differ from AppKit, whose
        // label-only bar is the icon-and-label bar.
        let control = self.render_toolbar_control(
            item,
            syntax,
            has_document,
            ToolbarDisplayMode::IconOnly,
            window,
            cx,
        );
        // AppKit dims the caption along with the item instead of dropping it:
        // the probe's disabled caption read 197 over the bar's 255 (≈23 %) and
        // the enabled one 125 (≈51 %). That is not `TOOLBAR_CAPTION_INK` scaled
        // down — the dimmed caption is ink in its own right — so a disabled
        // caption takes `TOOLBAR_DISABLED_INK` outright, and the one constant
        // also covers the glyph's 27 %.
        let caption_ink = if self.toolbar_item_enabled(item, syntax) {
            TOOLBAR_CAPTION_INK
        } else {
            TOOLBAR_DISABLED_INK
        };
        v_flex()
            .flex_none()
            .h_full()
            .items_center()
            // AppKit hangs the capsule from the same 7.5-point inset the
            // icon-only bar uses and lets the caption take the room the taller
            // strip adds. Centring the pair instead would lift the capsule and
            // push the caption into the strip's bottom edge.
            .pt(px(TOOLBAR_TOP_INSET))
            .gap(px(TOOLBAR_CAPTION_GAP))
            .child(control)
            .child(
                div()
                    .truncate()
                    .text_size(px(TOOLBAR_CAPTION_SIZE))
                    .whitespace_nowrap()
                    // AppKit sets a toolbar label in the system's secondary
                    // label ink, not in the document theme's text colour:
                    // an enabled caption measures 125 over the bar's 255
                    // (see `TOOLBAR_CAPTION_INK`). The theme's `#2b2b2b` at
                    // 25 %, which an earlier pass used, reads 196 and is all
                    // but invisible.
                    .text_color(toolbar_ink(cx).opacity(caption_ink))
                    .child(localization::t(item.label())),
            )
            .into_any_element()
    }

    /// The control itself, without the caption `render_toolbar_item` may stack
    /// under it.
    fn render_toolbar_control(
        &self,
        item: ToolbarItemId,
        syntax: &str,
        has_document: bool,
        mode: ToolbarDisplayMode,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match item {
            ToolbarItemId::Syntax => {
                let names = self.syntax_names();
                let current = syntax.to_string();
                let label = if has_document && !current.is_empty() {
                    current.clone()
                } else {
                    localization::t("Syntax").to_string()
                };
                // *Customize Syntax Menu* hides syntaxes from this pop-up too,
                // but the one in force stays reachable so a document can always
                // switch away from a syntax it already uses.
                let visible_names: Vec<String> = names
                    .iter()
                    .filter(|name| {
                        !self.settings.hidden_syntaxes.contains(*name)
                            || name.as_str() == current.as_str()
                    })
                    .cloned()
                    .collect();
                let workspace = cx.entity().downgrade();
                // Upstream's `.syntax` item is an `NSPopUpButton` with
                // `bezelStyle = .toolbar`: a bordered capsule holding just the
                // syntax name and a ⇕ indicator, no icon. A ghost button with
                // a language glyph is a different control in the same place.
                //
                // An `NSPopUpButton` reports the width of its *widest item* as
                // its intrinsic width, and CotEditor pins the control to it
                // (`updateSyntaxPopUpButtonWidth`), so the pop-up keeps one
                // width while the document's syntax changes — 147 points in
                // the reference, even though "Markdown" is much shorter than
                // "reStructuredText". Sizing it from the current title instead
                // makes the bar reflow every time a document opens.
                let popup_width = toolbar_popup_width(names.iter().map(String::as_str), window, cx);
                toolbar_bezel("toolbar-syntax", toolbar_ink(cx), cx)
                    .w(px(popup_width))
                    .px_3()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .gap_1()
                            .text_size(px(TOOLBAR_POPUP_TEXT_SIZE))
                            .child(div().min_w_0().truncate().child(label))
                            .child(
                                Icon::new(IconName::ChevronsUpDown)
                                    .size(px(TOOLBAR_POPUP_CHEVRON_SIZE))
                                    .text_color(toolbar_ink(cx)),
                            ),
                    )
                    .disabled(!has_document)
                    .accessibility_label(localization::t("Syntax"))
                    .tooltip(localization::t("Change syntax"))
                    .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, _| {
                        let mut menu = menu;
                        let none = workspace.clone();
                        menu = menu.item(
                            PopupMenuItem::new(localization::t("None"))
                                .checked(current == "None")
                                .on_click(move |_, window, cx| {
                                    none.update(cx, |this, cx| this.set_syntax("None", window, cx))
                                        .ok();
                                }),
                        );
                        menu = menu.separator();
                        for name in visible_names.iter() {
                            let workspace = workspace.clone();
                            let chosen = name.clone();
                            menu = menu.item(
                                PopupMenuItem::new(name.clone())
                                    .checked(name == &current)
                                    .on_click(move |_, window, cx| {
                                        let name = chosen.clone();
                                        workspace
                                            .update(cx, |this, cx| {
                                                this.set_syntax(&name, window, cx)
                                            })
                                            .ok();
                                    }),
                            );
                        }
                        // Seventy syntaxes are taller than the screen, and
                        // AppKit's pop-up menu scrolls once its list outgrows
                        // the screen — an unscrolled menu would cut off the
                        // syntaxes past the bottom with no way to reach them.
                        // The widget only applies `max_h` to a scrollable
                        // menu, so this is also what caps the height.
                        menu.scrollable(true)
                    })
                    .into_any_element()
            }
            ToolbarItemId::TextSize => toolbar_group(
                "toolbar-text-size",
                toolbar_ink(cx),
                ToolbarGroupKind::Momentary,
                toolbar_segment(
                    "toolbar-smaller",
                    toolbar_ink(cx),
                    false,
                    ToolbarGroupKind::Momentary,
                    cx,
                )
                .child(crate::toolbar::text_size_glyph(true))
                .accessibility_label(localization::t("Smaller"))
                .tooltip(localization::t("Decrease text size"))
                .on_click(cx.listener(|this, _, _, cx| this.scale_font(1.0 / 1.1, cx))),
                toolbar_segment(
                    "toolbar-bigger",
                    toolbar_ink(cx),
                    false,
                    ToolbarGroupKind::Momentary,
                    cx,
                )
                .child(crate::toolbar::text_size_glyph(false))
                .accessibility_label(localization::t("Bigger"))
                .tooltip(localization::t("Increase text size"))
                .on_click(cx.listener(|this, _, _, cx| this.scale_font(1.1, cx))),
            )
            .into_any_element(),
            ToolbarItemId::WritingDirection => {
                let rtl = self.settings.window.writing_direction == WritingDirection::RightToLeft;
                toolbar_group(
                    "toolbar-writing-direction",
                    toolbar_ink(cx),
                    ToolbarGroupKind::SelectOne,
                    toolbar_segment(
                        "toolbar-ltr",
                        toolbar_ink(cx),
                        !rtl,
                        ToolbarGroupKind::SelectOne,
                        cx,
                    )
                    .child(crate::toolbar::writing_direction_glyph(
                        false,
                        toolbar_ink(cx),
                    ))
                    .accessibility_label(localization::t("Left to Right"))
                    .tooltip(localization::t("Left to right"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.dispatch("MakeWritingDirectionLeftToRight", window, cx);
                    })),
                    toolbar_segment(
                        "toolbar-rtl",
                        toolbar_ink(cx),
                        rtl,
                        ToolbarGroupKind::SelectOne,
                        cx,
                    )
                    .child(crate::toolbar::writing_direction_glyph(
                        true,
                        toolbar_ink(cx),
                    ))
                    .accessibility_label(localization::t("Right to Left"))
                    .tooltip(localization::t("Right to left"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.dispatch("MakeWritingDirectionRightToLeft", window, cx);
                    })),
                )
                .into_any_element()
            }
            // Upstream's group is `selectOne` with Horizontal selected. It stays
            // on Horizontal because the layout cannot change: the vertical arm
            // only reports why (see `dispatch.rs`), so a press that moved the
            // selection would be a state the editor does not have.
            ToolbarItemId::TextOrientation => toolbar_group(
                "toolbar-text-orientation",
                toolbar_ink(cx),
                ToolbarGroupKind::SelectOne,
                toolbar_segment(
                    "toolbar-horizontal",
                    toolbar_ink(cx),
                    true,
                    ToolbarGroupKind::SelectOne,
                    cx,
                )
                .child(crate::toolbar::text_orientation_glyph(
                    false,
                    toolbar_ink(cx),
                ))
                .accessibility_label(localization::t("Horizontal"))
                .tooltip(localization::t("Horizontal"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.dispatch("MakeLayoutOrientationHorizontal", window, cx);
                })),
                toolbar_segment(
                    "toolbar-vertical",
                    toolbar_ink(cx),
                    false,
                    ToolbarGroupKind::SelectOne,
                    cx,
                )
                .child(crate::toolbar::text_orientation_glyph(
                    true,
                    toolbar_ink(cx),
                ))
                .accessibility_label(localization::t("Vertical"))
                .tooltip(localization::t("Vertical"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.dispatch("MakeLayoutOrientationVertical", window, cx);
                })),
            )
            .into_any_element(),
            // Upstream flips this pair only when the *window's* titlebar layout
            // direction is right-to-left, which is the system language's
            // direction and not the document's writing direction. SubText has
            // no right-to-left window chrome, so the order is always Shift
            // Left then Shift Right.
            ToolbarItemId::Indent => {
                // Both halves validate on `isEditable` alone, so the pair greys
                // out for a read-only document and stays live in Plain Text —
                // see `toolbar_item_enabled`. The glyphs are drawn from the ink
                // rather than being symbols, so the dim has to be passed down:
                // a disabled `Button` only replaces the colour its children
                // inherit, and this art paints its own.
                let enabled = self.toolbar_item_enabled(item, syntax);
                let glyph_ink = if enabled {
                    toolbar_ink(cx)
                } else {
                    toolbar_ink(cx).opacity(TOOLBAR_DISABLED_INK)
                };
                toolbar_group(
                    "toolbar-indent",
                    toolbar_ink(cx),
                    ToolbarGroupKind::Momentary,
                    toolbar_segment(
                        "toolbar-shift-left",
                        toolbar_ink(cx),
                        false,
                        ToolbarGroupKind::Momentary,
                        cx,
                    )
                    .disabled(!enabled)
                    .child(crate::toolbar::indent_glyph(true, glyph_ink))
                    .accessibility_label(localization::t("Shift Left"))
                    .tooltip(localization::t("Shift lines to the left"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.dispatch("ShiftLeft", window, cx);
                    })),
                    toolbar_segment(
                        "toolbar-shift-right",
                        toolbar_ink(cx),
                        false,
                        ToolbarGroupKind::Momentary,
                        cx,
                    )
                    .disabled(!enabled)
                    .child(crate::toolbar::indent_glyph(false, glyph_ink))
                    .accessibility_label(localization::t("Shift Right"))
                    .tooltip(localization::t("Shift lines to the right"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.dispatch("ShiftRight", window, cx);
                    })),
                )
                .into_any_element()
            }
            ToolbarItemId::Comment => {
                // The one item Plain Text visibly changes: upstream validates
                // `toggleComment` against the syntax's comment delimiters, and
                // Plain Text has none. The picture is a symbol, which paints its
                // own colour and so ignores the colour a disabled `Button` hands
                // its children — hence the explicit dimmed ink.
                let enabled = self.toolbar_item_enabled(item, syntax);
                let ink = if enabled {
                    toolbar_ink(cx)
                } else {
                    toolbar_ink(cx).opacity(TOOLBAR_DISABLED_INK)
                };
                let picture = Icon::new(IconName::TextQuote)
                    .with_size(px(TOOLBAR_GLYPH_SIZE))
                    .text_color(ink)
                    .into_any_element();
                toolbar_picture_button("toolbar-comment", item, picture, mode, cx)
                    .disabled(!enabled)
                    .tooltip(localization::t("Comment-out or uncomment selection"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.dispatch("ToggleComment", window, cx);
                    }))
                    .into_any_element()
            }
            ToolbarItemId::TabStyle => {
                let (uses_spaces, tab_width) = self.active_indentation();
                let workspace = cx.entity().downgrade();
                // Upstream's `.tabStyle` is a `StatableMenuToolbarItem`: one
                // bordered capsule whose left half toggles the indentation and
                // whose right half opens the "Tab Width" menu. Its state is
                // shown by swapping the image, not by filling the item
                // (`StatableMenuToolbarItem.swift:55-60`), so the glyph does
                // that job here. `DropdownButton` is the split in principle,
                // but its caret half takes neither a height nor rounding of
                // its own, so the halves are built from `toolbar_bezel`: the
                // left keeps its left corners and its right edge, the right
                // keeps its right corners and drops its left edge — so the
                // seam is one hairline between two fills.
                let action = toolbar_bezel("toolbar-tab-style-action", toolbar_ink(cx), cx)
                    .w(px(TOOLBAR_SPLIT_ACTION_WIDTH))
                    .px_0()
                    .rounded_tr_none()
                    .rounded_br_none()
                    .child(toolbar_glyph(if uses_spaces {
                        IconName::Space
                    } else {
                        IconName::ArrowRightToLine
                    }))
                    .accessibility_label(localization::t("Tab Style"))
                    .tooltip(if uses_spaces {
                        localization::t("Use tabs for indentation")
                    } else {
                        localization::t("Use spaces for indentation")
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_auto_expand_tabs(cx);
                    }));
                let menu = toolbar_bezel("toolbar-tab-style-menu", toolbar_ink(cx), cx)
                    .w(px(TOOLBAR_SPLIT_MENU_WIDTH))
                    .px_0()
                    .rounded_tl_none()
                    .rounded_bl_none()
                    .border_l_0()
                    .child(
                        Icon::new(IconName::ChevronDown)
                            .with_size(px(TOOLBAR_CARET_SIZE))
                            .into_any_element(),
                    )
                    .accessibility_label(localization::t("Tab Width"))
                    .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, _| {
                        // Upstream's menu is one section header, the
                        // three widths, Custom…, a separator, and the
                        // spaces/tabs toggle — in that order
                        // (`DocumentWindowController.swift:895-915`).
                        let mut menu = menu.separator().label(localization::t("Tab Width"));
                        for width in [2usize, 4, 8] {
                            let workspace = workspace.clone();
                            menu = menu.item(
                                PopupMenuItem::new(width.to_string())
                                    .checked(tab_width == width)
                                    .on_click(move |_, _, cx| {
                                        workspace
                                            .update(cx, |this, cx| this.set_tab_width(width, cx))
                                            .ok();
                                    }),
                            );
                        }
                        let custom = workspace.clone();
                        menu = menu.item(PopupMenuItem::new(localization::t("Custom…")).on_click(
                            move |_, _, cx| {
                                custom.update(cx, |this, cx| this.cycle_tab_width(cx)).ok();
                            },
                        ));
                        let toggle = workspace.clone();
                        menu.separator().item(
                            PopupMenuItem::new(localization::t("Use Spaces for Indentation"))
                                .checked(uses_spaces)
                                .on_click(move |_, _, cx| {
                                    toggle
                                        .update(cx, |this, cx| this.toggle_auto_expand_tabs(cx))
                                        .ok();
                                }),
                        )
                    });
                h_flex().child(action).child(menu).into_any_element()
            }
            ToolbarItemId::WrapLines => {
                let on = self.settings.editor.wrap_lines;
                toolbar_symbol_button("toolbar-wrap-lines", ToolbarItemId::WrapLines, on, mode, cx)
                    .toggled(on)
                    .tooltip(if on {
                        localization::t("Unwrap lines")
                    } else {
                        localization::t("Wrap lines")
                    })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.dispatch("ToggleLineWrap", window, cx);
                    }))
                    .into_any_element()
            }
            ToolbarItemId::Invisibles => {
                let on = self.settings.editor.show_invisibles;
                // Upstream's `validateUserInterfaceItem` disables the item when
                // no kind of invisible character is switched on, because the
                // toggle would then show nothing. The five booleans here are the
                // same five keys `Invisible+UserDefaults.swift` reads, so the
                // condition is the same one.
                let configured = self.settings.editor.show_invisible_new_line
                    || self.settings.editor.show_invisible_tab
                    || self.settings.editor.show_invisible_space
                    || self.settings.editor.show_invisible_whitespaces
                    || self.settings.editor.show_invisible_control;
                toolbar_symbol_button(
                    "toolbar-invisibles",
                    ToolbarItemId::Invisibles,
                    on,
                    mode,
                    cx,
                )
                .toggled(on)
                .disabled(!configured)
                .tooltip(if !configured {
                    localization::t("To show invisible characters, set them in Window settings")
                } else if on {
                    localization::t("Hide invisible characters")
                } else {
                    localization::t("Show invisible characters")
                })
                .on_click(cx.listener(|this, _, window, cx| {
                    this.dispatch("ToggleInvisibleChars", window, cx);
                }))
                .into_any_element()
            }
            ToolbarItemId::IndentGuides => {
                let on = self.settings.editor.show_indent_guides;
                toolbar_symbol_button(
                    "toolbar-indent-guides",
                    ToolbarItemId::IndentGuides,
                    on,
                    mode,
                    cx,
                )
                .toggled(on)
                .tooltip(if on {
                    localization::t("Hide indent guide lines")
                } else {
                    localization::t("Show indent guide lines")
                })
                .on_click(cx.listener(|this, _, window, cx| {
                    this.dispatch("ToggleIndentGuides", window, cx);
                }))
                .into_any_element()
            }
            ToolbarItemId::KeepOnTop => {
                let on = self.settings.window.keep_on_top;
                toolbar_symbol_button(
                    "toolbar-keep-on-top",
                    ToolbarItemId::KeepOnTop,
                    on,
                    mode,
                    cx,
                )
                .toggled(on)
                // One tooltip either way: upstream defines only
                // `Toolbar.keepOnTop.tooltip`, with no state variants.
                .tooltip(localization::t("Keep the window always on top"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.update_window_options(cx, |window| {
                        window.keep_on_top = !window.keep_on_top
                    })
                }))
                .into_any_element()
            }
            ToolbarItemId::Editable => {
                let editable = self.active_editable();
                // Upstream's `stateImages` put the slashed pencil on `.off` and
                // `validateUserInterfaceItem` sets `.off` while the document is
                // editable: the button's on-state is *read-only*, so the picture
                // and the toggle both take the negation.
                let on = !editable;
                toolbar_symbol_button("toolbar-editable", ToolbarItemId::Editable, on, mode, cx)
                    .toggled(on)
                    .tooltip(if editable {
                        localization::t("Prevent the document from being edited")
                    } else {
                        localization::t("Allow editing the document")
                    })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.dispatch("ToggleEditable", window, cx);
                    }))
                    .into_any_element()
            }
            ToolbarItemId::SpellCheck => toolbar_picture_button(
                "toolbar-spell-check",
                ToolbarItemId::SpellCheck,
                spell_check_glyph(toolbar_ink(cx)),
                mode,
                cx,
            )
            .tooltip(localization::t("Show spelling and grammar"))
            .on_click(cx.listener(|this, _, window, cx| {
                this.dispatch("ShowGuessPanel", window, cx);
            }))
            .into_any_element(),
            ToolbarItemId::EmojiAndSymbols => toolbar_picture_button(
                "toolbar-emoji",
                ToolbarItemId::EmojiAndSymbols,
                crate::toolbar::face_smiling_glyph(TOOLBAR_GLYPH_SIZE, toolbar_ink(cx)),
                mode,
                cx,
            )
            .tooltip(localization::t("Show Emoji & Symbols"))
            .on_click(|_, window, _| window.show_character_palette())
            .into_any_element(),
            ToolbarItemId::Fonts => {
                let workspace = cx.entity().downgrade();
                toolbar_picture_button(
                    "toolbar-fonts",
                    ToolbarItemId::Fonts,
                    fonts_glyph(),
                    mode,
                    cx,
                )
                // Upstream's `.fonts` is an `NSMenuToolbarItem` whose image is
                // the `textformat` symbol — the word 格式 / "Aa", not a square
                // glyph — so its capsule takes the picture's own width: 43
                // points for the two CJK characters at 14 points plus 7.5
                // points either side, which is what the reference measures.
                // The 37-point floor keeps the Latin form a circle. A fixed
                // 37-point circle would squeeze the word. This holds in every
                // display mode: a text-mode item's caption sits under the
                // capsule, so the capsule itself is always the picture's width.
                .w_auto()
                .min_w(px(TOOLBAR_ICON_WIDTH))
                .px(px(TOOLBAR_PICTURE_PADDING))
                .tooltip(localization::t("Change Font"))
                .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, _| {
                    let standard = workspace.clone();
                    let monospaced = workspace.clone();
                    let panel = workspace.clone();
                    // Upstream leads with a "Font Type" section header
                    // (`DocumentWindowController.swift:1002-1014`).
                    menu.separator()
                        .label(localization::t("Font Type"))
                        .item(PopupMenuItem::new(localization::t("Standard")).on_click(
                            move |_, window, cx| {
                                standard
                                    .update(cx, |this, cx| {
                                        this.dispatch("MakeFontStandard", window, cx);
                                    })
                                    .ok();
                            },
                        ))
                        .item(PopupMenuItem::new(localization::t("Monospaced")).on_click(
                            move |_, window, cx| {
                                monospaced
                                    .update(cx, |this, cx| {
                                        this.dispatch("MakeFontMonospaced", window, cx);
                                    })
                                    .ok();
                            },
                        ))
                        .separator()
                        .item(PopupMenuItem::new(localization::t("Show Fonts")).on_click(
                            move |_, window, cx| {
                                panel
                                    .update(cx, |this, cx| {
                                        this.dispatch("OrderFrontFontPanel", window, cx);
                                    })
                                    .ok();
                            },
                        ))
                })
                .into_any_element()
            }
            ToolbarItemId::Find => toolbar_command_button(
                "toolbar-find",
                ToolbarItemId::Find,
                IconName::Search,
                mode,
                cx,
            )
            .tooltip(localization::t("Show Find & Replace"))
            .on_click(cx.listener(|this, _, window, cx| this.show_find(false, window, cx)))
            .into_any_element(),
            ToolbarItemId::Print => toolbar_command_button(
                "toolbar-print",
                ToolbarItemId::Print,
                IconName::Printer,
                mode,
                cx,
            )
            .tooltip(localization::t("Print the document"))
            .on_click(cx.listener(|this, _, window, cx| {
                this.dispatch("PrintDocument", window, cx);
            }))
            .into_any_element(),
            ToolbarItemId::Share => toolbar_command_button(
                "toolbar-share",
                ToolbarItemId::Share,
                IconName::Share,
                mode,
                cx,
            )
            .tooltip(localization::t("Share document file"))
            .on_click(cx.listener(|this, _, window, cx| {
                this.dispatch("ShareDocument", window, cx);
            }))
            .into_any_element(),
            ToolbarItemId::ToggleSidebar => {
                let on = self.settings.window.show_sidebar;
                toolbar_command_button(
                    "toolbar-sidebar",
                    ToolbarItemId::ToggleSidebar,
                    IconName::PanelLeft,
                    mode,
                    cx,
                )
                .toggled(on)
                .tooltip(if on {
                    localization::t("Hide Sidebar")
                } else {
                    localization::t("Show Sidebar")
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.update_window_options(cx, |window| {
                        window.show_sidebar = !window.show_sidebar
                    })
                }))
                .into_any_element()
            }
            ToolbarItemId::ToggleInspector => {
                let on = self.settings.window.show_inspector;
                toolbar_symbol_button(
                    "toolbar-inspector",
                    ToolbarItemId::ToggleInspector,
                    on,
                    mode,
                    cx,
                )
                .toggled(on)
                .tooltip(if on {
                    localization::t("Hide Inspector")
                } else {
                    localization::t("Show Inspector")
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.update_window_options(cx, |window| {
                        window.show_inspector = !window.show_inspector
                    })
                }))
                .into_any_element()
            }
            ToolbarItemId::Space => crate::toolbar::fixed_space(),
            ToolbarItemId::FlexibleSpace => crate::toolbar::flexible_space(),
            // `sanitize` drops these before they reach the setting, so this arm
            // is only the type system's price for a tolerant deserializer.
            ToolbarItemId::Unknown => div().into_any_element(),
        }
    }

    /// The open-document tab strip.
    ///
    /// Built from `TabBar` rather than clickable `div`s so the strip gets the
    /// component's keyboard navigation, focus ring, selection indicator and
    /// accessibility contract for free. Each tab's close affordance rides in
    /// the tab's `suffix` slot.
    fn render_tab_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = self
            .documents
            .iter()
            .map(|document| {
                let id = document.id;
                let mut label = document.document.display_name();
                if document.document.is_dirty() {
                    label.push_str(" — Edited");
                }
                // A `Button`, not a clickable `div`: the close affordance needs
                // focus, a hit area and an accessible name, and the component
                // already supplies all three.
                let close = Button::new(id.tab_close())
                    .ghost()
                    .xsmall()
                    .icon(gpui_kit::assets::IconName::Close)
                    .accessibility_label(format!("Close {label}"))
                    .tooltip(localization::t("Close tab"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.close_document(id, window, cx);
                    }));
                Tab::new().label(label).suffix(close)
            })
            .collect::<Vec<_>>();

        let active = self.active.min(tabs.len().saturating_sub(1));

        h_flex()
            .w_full()
            .px_2()
            .bg(cx.theme().secondary)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                TabBar::new("document-tabs")
                    .children(tabs)
                    .selected_index(active)
                    .on_click(cx.listener(|this, index, _, cx| {
                        if *index < this.documents.len() {
                            this.active = *index;
                            this.refresh_menus(cx);
                            cx.notify();
                        }
                    })),
            )
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let panes = [
            (
                SidebarPane::FileBrowser,
                "File Browser",
                gpui_kit::assets::IconName::Folder,
            ),
            (
                SidebarPane::FolderFind,
                "Folder Find",
                gpui_kit::assets::IconName::Search,
            ),
        ];
        // A segmented TabBar, not two Buttons with `primary()` on the selected
        // one: this is one control with a current value, so it gets one
        // silhouette, arrow-key navigation and a focus ring.
        let selected = panes
            .iter()
            .position(|(pane, _, _)| *pane == self.settings.sidebar_pane)
            .unwrap_or(0);
        let tabs = panes
            .iter()
            .map(|(_, label, icon)| Tab::new().label(*label).icon(*icon))
            .collect::<Vec<_>>();

        let body = match self.settings.sidebar_pane {
            SidebarPane::FileBrowser => self.render_file_browser(cx),
            SidebarPane::FolderFind => self.render_folder_find(cx),
        };

        v_flex()
            // A navigation sidebar gets a minimum, a preferred and a maximum
            // width, so a long label cannot squeeze it and a short one cannot
            // leave a gap.
            .w(rems(15.))
            .min_w(rems(11.))
            .max_w(rems(24.))
            .h_full()
            // Page, not chrome: upstream's split-view items have no background
            // of their own, so the window colour shows through them.
            .bg(self.page_fill(cx))
            .gap_2()
            .p_2()
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                TabBar::new("sidebar-panes")
                    .segmented()
                    .small()
                    .children(tabs)
                    .selected_index(selected)
                    .on_click(cx.listener(|this, index, _, cx| {
                        let pane = match index {
                            1 => SidebarPane::FolderFind,
                            _ => SidebarPane::FileBrowser,
                        };
                        this.settings.sidebar_pane = pane;
                        cx.notify();
                    })),
            )
            .child(
                // The body is the scroll owner for this panel: the content can
                // outgrow the pane, and without this the overflow would simply
                // be unreachable.
                div()
                    .id("sidebar-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(body),
            )
    }

    /// The *File Browser* pane — an outline of the active document's folder.
    ///
    /// Like [`Self::folder_find`], the pane is an entity of its own: it owns
    /// the loaded tree, the filter and the selection, and it drives its
    /// background reads itself. The workspace only hands it a place in the
    /// sidebar; the recent-documents list it replaced stays where it belongs,
    /// in File ▸ Open Recent.
    fn render_file_browser(&self, _cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        self.file_browser.clone().into_any_element()
    }

    /// The *Folder Find* pane.
    ///
    /// The pane is an entity of its own: it owns the query, the options and the
    /// search results, and it drives the background walk itself. The workspace
    /// only hands it a place in the sidebar and the folder of the active
    /// document to fall back on.
    fn render_folder_find(&self, _cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        self.folder_find.clone().into_any_element()
    }

    // ---- File Browser hooks ----------------------------------------------
    //
    // The pane answers for everything inside its own tree; these are the
    // requests it cannot answer for itself, kept small and beside the render
    // that hosts it.

    /// Open a file in its own window — the File Browser's *Open in New
    /// Window* for a file, where upstream opens a second document window.
    pub fn open_file_in_new_window(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.open_path_in_new_window(path, cx);
    }

    /// The active document's path, when it is file-backed. The File Browser
    /// selects this row when its folder loads — upstream's
    /// `selectCurrentDocument()`.
    pub fn active_document_path(&self) -> Option<PathBuf> {
        self.active_document()?
            .document
            .path()
            .map(Path::to_path_buf)
    }

    /// Show `path` in the File Browser: bring the pane forward and select the
    /// row. Folder Find's *Reveal in File Browser* lands here, as upstream's
    /// `revealInFileBrowser(fileURL:)` does — it switches to the browser
    /// before revealing.
    pub fn reveal_in_file_browser(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.settings.sidebar_pane = SidebarPane::FileBrowser;
        self.file_browser
            .update(cx, |pane, cx| pane.reveal_file(path, cx));
        cx.notify();
    }

    fn render_inspector(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The names are upstream's `InspectorPane.*.label` keys, which is also
        // what its tooltips say; the English side is the key and the table
        // holds the Chinese. The panes are matched on the enum, not the label,
        // so the spelling is free to change with the language.
        let panes = [
            (InspectorPane::Document, "Document Inspector"),
            (InspectorPane::Outline, "Outline"),
            (InspectorPane::Warnings, "Warnings"),
        ];
        let selected = panes
            .iter()
            .position(|(pane, _)| *pane == self.settings.inspector_pane)
            .unwrap_or(0);
        let tabs = panes
            .iter()
            .map(|&(_, label)| Tab::new().label(localization::t(label)))
            .collect::<Vec<_>>();

        let is_outline = self.settings.inspector_pane == InspectorPane::Outline;
        let body = match self.settings.inspector_pane {
            InspectorPane::Document => self.render_document_inspector(window, cx),
            InspectorPane::Outline => self.render_outline(window, cx),
            InspectorPane::Warnings => self.render_warnings(cx),
        };

        v_flex()
            .w(rems(16.))
            .min_w(rems(12.))
            .max_w(rems(26.))
            .h_full()
            .bg(self.page_fill(cx))
            .gap_2()
            .p_2()
            .border_l_1()
            .border_color(cx.theme().border)
            .child(
                TabBar::new("inspector-panes")
                    .segmented()
                    .small()
                    .children(tabs)
                    .selected_index(selected)
                    .on_click(cx.listener(|this, index, _, cx| {
                        this.settings.inspector_pane = match index {
                            1 => InspectorPane::Outline,
                            2 => InspectorPane::Warnings,
                            _ => InspectorPane::Document,
                        };
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("inspector-body")
                    .flex_1()
                    .min_h_0()
                    // The outline is a virtualized list and scrolls itself;
                    // wrapping it in a second scroller would leave the two
                    // fighting over the wheel.
                    .when(!is_outline, |this| this.overflow_y_scroll())
                    .child(body),
            )
    }

    /// The Full Path row, which carries upstream's *Show in Finder* button.
    ///
    /// Upstream draws the path with `truncationMode(.middle)`, a `help` tooltip
    /// and a bordered-circle arrow that reveals the file. GPUI truncates at the
    /// end and a plain `div` carries no tooltip, so those two decorations are
    /// lost; the button is the part that *does* something, and it is kept. It
    /// only appears for a document that has a file, which is when upstream
    /// shows it too.
    fn inspector_full_path(&self, path: Option<&Path>, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = path
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        // A button rather than a plain `div` because only the interactive
        // elements carry a tooltip in this component set — and a tooltip is
        // where the rest of an elided path can be read. Clicking copies it,
        // which is the job upstream's `textSelection(.enabled)` leaves to
        // dragging across the text.
        let elided = subtext_core::textops::middle_elided(&shown, INSPECTOR_PATH_ELISION);
        let path_button = (!shown.is_empty()).then(|| {
            let full = shown.clone();
            Button::new("inspector-path")
                .ghost()
                .xsmall()
                .flex_none()
                .min_w_0()
                .max_w_full()
                .label(elided)
                .tooltip(full.clone())
                .on_click(cx.listener(move |_this, _, _, cx| {
                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(full.clone()));
                }))
        });
        let reveal = path.map(Path::to_path_buf).map(|path| {
            Button::new("inspector-reveal")
                .ghost()
                .xsmall()
                .icon(IconName::CircleArrowRight)
                .tooltip(localization::t("Show in Finder"))
                .on_click(cx.listener(move |_this, _, _, _| reveal_in_file_manager(&path)))
        });

        h_flex()
            .w_full()
            .gap_2()
            .items_start()
            .justify_between()
            .child(
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(localization::t("Full Path")),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .justify_end()
                    .when_some(path_button, |this, button| this.child(button))
                    .when_some(reveal, |this, button| this.child(button)),
            )
    }

    /// The Document inspector — upstream's `DocumentInspectorView`.
    ///
    /// Four `DisclosureGroup`s, each a `Form` of label/value rows:
    ///
    /// ```text
    /// File            Created · Modified · Size · Tags · Permissions · Owner · Full Path
    /// Text Settings   Encoding · Line Endings · Mode
    /// Count           Lines · Characters · Words · Location · Line · Column
    /// Character       Code Point(s) · Name · Block · Category   (only when one character is selected)
    /// ```
    ///
    /// Everything the rows need is read in one pass here, because the buffer and
    /// the selection have to be copied out together anyway.
    fn render_document_inspector(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let Some(document) = self.active_document() else {
            return v_flex().into_any_element();
        };
        let model = &document.document;
        let encoding = FileEncoding::of_document(model.encoding(), model.bom());
        let (text, selection) = {
            let state = document.editor().read(cx);
            (state.value().to_string(), state.selected_range())
        };
        let selected_text = text.get(selection.clone()).unwrap_or_default().to_string();

        // ---- File ---------------------------------------------------------
        let attributes = model.path().and_then(fileattrs::FileAttributes::read);
        let file_rows = {
            let (created, modified) = match &attributes {
                Some(attributes) => (
                    attributes.created.and_then(fileattrs::format_timestamp),
                    attributes.modified.and_then(fileattrs::format_timestamp),
                ),
                None => (None, None),
            };
            let size = attributes
                .as_ref()
                .map(|attributes| format_size(attributes.size, true));
            let permissions = attributes
                .as_ref()
                .map(|attributes| attributes.permissions.formatted());
            let owner = attributes
                .as_ref()
                .and_then(|attributes| attributes.owner.clone());

            v_flex()
                .w_full()
                .gap_1()
                .child(inspector_row(
                    localization::t("Created"),
                    created.unwrap_or_default(),
                    cx,
                ))
                .child(inspector_row(
                    localization::t("Modified"),
                    modified.unwrap_or_default(),
                    cx,
                ))
                .child(inspector_row(
                    localization::t("Size"),
                    size.unwrap_or_default(),
                    cx,
                ))
                .child(inspector_tags_row(
                    attributes
                        .as_ref()
                        .map_or(&[][..], |attributes| &attributes.tags),
                    cx,
                ))
                .child(inspector_row(
                    localization::t("Permissions"),
                    permissions.unwrap_or_default(),
                    cx,
                ))
                .child(inspector_row(
                    localization::t("Owner"),
                    owner.unwrap_or_default(),
                    cx,
                ))
                .child(self.inspector_full_path(model.path(), cx))
        };

        // ---- Text Settings ------------------------------------------------
        let text_settings_rows = v_flex()
            .w_full()
            .gap_1()
            .child(inspector_row(
                localization::t("Encoding"),
                encoding.name(),
                cx,
            ))
            .child(inspector_row(
                localization::t("Line Endings"),
                model.line_ending().to_string(),
                cx,
            ))
            // Upstream's `Mode` is the syntax in force — its `Syntax.Kind` label
            // for a built-in kind, the syntax's own name otherwise. SubText's
            // syntaxes are the same bundles, so the name is the same name.
            .child(inspector_row(
                localization::t("Mode"),
                document.syntax.to_string(),
                cx,
            ));

        // ---- Count --------------------------------------------------------
        // The count is a cache: it is only recomputed when the text changes, so
        // a repaint that merely moved the caret pays nothing for it. The fallback
        // covers the first frame of a document.
        let count = document
            .counts
            .clone()
            .unwrap_or_else(|| charinfo::CharacterCount::of(&text, encoding.encoding));
        let selected = (!selection.is_empty())
            .then(|| charinfo::CharacterCount::of(&selected_text, encoding.encoding));
        let counts = count.counts(selected.as_ref());
        let (line, column, location) = textops::status_position(&text, selection.start);
        let count_rows = {
            let mut rows = v_flex().w_full().gap_1();
            for (label, count) in COUNT_LABELS.iter().zip(counts) {
                rows = rows.child(inspector_row(localization::t(label), count.formatted(), cx));
            }
            // Upstream's counts sit in one `Form.Section` and the positions in
            // a second, so the two groups are separated by the form's own
            // spacing rather than by a rule.
            rows = rows
                .child(inspector_row(
                    localization::t(POSITION_LABELS[0]),
                    location.to_string(),
                    cx,
                ))
                .child(inspector_row(
                    localization::t(POSITION_LABELS[1]),
                    line.to_string(),
                    cx,
                ))
                .child(inspector_row(
                    localization::t(POSITION_LABELS[2]),
                    column.to_string(),
                    cx,
                ));
            rows
        };

        // ---- Character ----------------------------------------------------
        let character = charinfo::CharacterReport::of(&selected_text);
        let character_rows = {
            let mut rows = v_flex().w_full().gap_1();
            if character.is_empty() {
                rows = rows.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(localization::t("Not selected")),
                );
            } else {
                // One code point is labelled in the singular, several in the
                // plural — upstream asks `scalars.count == 1` for the same two
                // strings.
                let label = if character.is_single_scalar() {
                    localization::t("Code Point")
                } else {
                    localization::t("Code Points")
                };
                // Upstream draws each code point in a rounded box: monospaced
                // digits, two points of horizontal padding, and a
                // `RoundedRectangle(cornerRadius: 3.5).strokeBorder(.tertiary)`
                // around it. A selection of several scalars wraps.
                let mut chips = h_flex().flex_wrap().justify_end().gap_x(px(2.)).gap_y_1();
                for point in character.code_points() {
                    chips = chips.child(
                        div()
                            .px(px(2.))
                            .rounded(px(3.5))
                            .border_1()
                            .border_color(cx.theme().border)
                            .font_family(cx.theme().mono_font_family.clone())
                            .child(point.to_string()),
                    );
                }
                rows = rows.child(inspector_wrapping_row(label, chips, cx));
                if character.is_single_scalar() {
                    let scalar = &character.scalars[0];
                    rows = rows
                        .child(inspector_row(
                            localization::t("Name"),
                            scalar.display_name().to_string(),
                            cx,
                        ))
                        .child(inspector_row(
                            localization::t("Block"),
                            scalar.display_block().to_string(),
                            cx,
                        ))
                        .child(inspector_row(
                            localization::t("Category"),
                            scalar.category.to_string(),
                            cx,
                        ));
                }
            }
            rows
        };

        let bodies = [
            file_rows.into_any_element(),
            text_settings_rows.into_any_element(),
            count_rows.into_any_element(),
            character_rows.into_any_element(),
        ];

        let mut sections = v_flex().w_full().gap_1();
        for (index, body) in bodies.into_iter().enumerate() {
            sections = sections.child(self.inspector_section(index, body, window, cx));
        }
        sections.into_any_element()
    }

    /// One `DisclosureGroup` of the Document inspector.
    ///
    /// Upstream styles its sections with `InspectorDisclosureGroupStyle`: a
    /// 12-point semibold label in the secondary colour, and the disclosure
    /// triangle where `DisclosureGroup` puts it, in the leading position.
    /// `Accordion`'s item renders its chevron trailing, so this is built on the
    /// trigger the accordion itself is built on — [`AccordionTrigger`], which is
    /// deliberately unstyled and leaves the icon and the layout to the
    /// application, while keeping the focus, keyboard and accessibility
    /// behaviour of the component.
    ///
    /// The open state is the workspace's, not the element's: this panel is
    /// redrawn on every keystroke, and an element that owned its own state
    /// would spring back open at the next character typed.
    fn inspector_section(
        &self,
        index: usize,
        body: AnyElement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self.inspector_sections[index];
        // The trigger reports the click through a four-argument handler
        // (open, event, window, app), which `Context::listener` — one event
        // argument — cannot wrap. The workspace is reached through a weak
        // handle instead, which is also what keeps the element free of a
        // borrow of the view it is being rendered into.
        let workspace = cx.entity().downgrade();
        let trigger = AccordionTrigger::new(("inspector-section", index))
            .open(open)
            .h_flex()
            .w_full()
            .gap_1()
            .py_1()
            .on_change(move |open, _, _, cx| {
                workspace
                    .update(cx, |this, cx| {
                        this.inspector_sections[index] = open;
                        cx.notify();
                    })
                    .ok();
            })
            .child(
                // A quarter turn from pointing right to pointing down, which is
                // the pair of positions AppKit's triangle has.
                Icon::new(IconName::ChevronRight)
                    .xsmall()
                    .flex_none()
                    .text_color(cx.theme().muted_foreground)
                    .rotate(percentage(if open { 0.25 } else { 0. })),
            )
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(localization::t(INSPECTOR_SECTIONS[index])),
            );

        // Upstream's `DisclosureGroup` animates its content; the collapsed
        // panel settles at exactly zero, and a panel at zero is unmounted so a
        // closed section costs no layout.
        let progress = spring(
            gpui_kit::ElementId::from(("inspector-section-body", index)),
            if open { 1. } else { 0. },
            cx.theme().motion_tokens().spring_control,
            window,
            cx,
        );

        v_flex()
            .w_full()
            .child(trigger)
            .child(
                AccordionPanel::new()
                    .id(("inspector-section-panel", index))
                    .open(open)
                    .w_full()
                    .keep_mounted(progress != 0. || cx.reduce_motion())
                    .child(MotionReveal::new(
                        ("inspector-section-content", index),
                        progress,
                        body,
                    )),
            )
            .into_any_element()
    }

    // ---- the Outline inspector -------------------------------------------

    /// The active document's buffer and where its caret is, in one read.
    ///
    /// The buffer is copied out because the caret's line is counted over it and
    /// the tree's staleness is hashed from it, and both want the same copy.
    fn outline_input(&self, cx: &App) -> Option<(String, usize)> {
        let document = self.documents.get(self.active)?;
        let editor = document.editor().read(cx);
        let text = editor.value().to_string();
        let caret = editor.selected_range().start;
        Some((text, caret))
    }

    /// What a tree built right now would be built from.
    fn outline_source(&self, cx: &App, text: &str) -> Option<OutlineSource> {
        let document = self.documents.get(self.active)?;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut hasher);
        Some(OutlineSource {
            document: document.id,
            syntax: document.syntax.clone(),
            text: hasher.finish(),
            filter: self.outline_filter.read(cx).value().to_string(),
        })
    }

    /// Whether the tree on screen is out of step with the document.
    ///
    /// This is what lets the inspector refresh itself instead of every place
    /// that can change a buffer having to remember to say so — a keystroke, a
    /// new tab, a re-read from disk, a syntax change and a filter edit all
    /// arrive here as the same answer.
    fn outline_is_stale(&self, cx: &App) -> bool {
        match self.outline_input(cx) {
            Some((text, _)) => match self.outline_source(cx, &text) {
                Some(source) => self.outline_built_from.as_ref() != Some(&source),
                None => self.outline_built_from.is_some(),
            },
            None => self.outline_built_from.is_some(),
        }
    }

    /// The id of the row the caret sits in, if any.
    ///
    /// Both directions of the caret/row link go through here, so they cannot
    /// disagree about which row the caret is in — and the same question, asked
    /// by the same rule, is what the two stepping commands step off.
    fn outline_caret_target(&self, caret: usize) -> Option<&str> {
        crate::outline::entry_at(&self.outline_entries, caret).map(|entry| entry.id.as_str())
    }

    /// Whether a rebuild or a selection move is due.
    ///
    /// One read of the buffer answers both, because `EditorState::value()`
    /// materialises the whole rope on every call — checking the two questions
    /// separately would copy the document twice per keystroke.
    fn outline_needs_refresh(&self, cx: &App) -> bool {
        let Some((text, caret)) = self.outline_input(cx) else {
            return self.outline_built_from.is_some();
        };
        let stale = match self.outline_source(cx, &text) {
            Some(source) => self.outline_built_from.as_ref() != Some(&source),
            None => self.outline_built_from.is_some(),
        };
        stale || self.outline_caret_target(caret) != self.outline_selected.as_deref()
    }

    /// Queue a rebuild, if one is due.
    ///
    /// The inspector is a virtualized list, and its items can only be replaced
    /// by an update — which a render must not do. The work is therefore handed
    /// to the end of the effect cycle, and the flag stops a frame that runs
    /// before that queue drains from queueing a second one.
    fn queue_outline_refresh(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.outline_refresh_queued.get() || !self.outline_needs_refresh(cx) {
            return;
        }
        self.outline_refresh_queued.set(true);
        cx.defer_in(window, |this, _window, cx| {
            this.outline_refresh_queued.set(false);
            if this.outline_is_stale(cx) {
                this.refresh_outline(cx);
            }
            this.sync_outline_selection(cx);
        });
    }

    /// Rebuild the tree from the active document, the filter and the expansion
    /// state.
    ///
    /// Upstream's `rebuildOutline` and `rebuildSnapshot`, plus the `onChange`
    /// that follows them and decides what opens by itself, in one pass.
    fn refresh_outline(&mut self, cx: &mut Context<Self>) {
        let Some((text, _)) = self.outline_input(cx) else {
            self.outline_entries.clear();
            self.outline_nodes.clear();
            self.outline_rows = Rc::new(HashMap::new());
            self.outline_built_from = None;
            self.outline_ids.clear();
            self.outline_selected = None;
            self.outline_tree
                .update(cx, |state, cx| state.set_items(Vec::new(), cx));
            return;
        };
        let Some(source) = self.outline_source(cx, &text) else {
            return;
        };

        let entries = match self.syntaxes.by_name(&source.syntax) {
            Some(syntax) => crate::outline::entries(&text, syntax),
            None => Vec::new(),
        };
        let nodes = crate::outline::build_tree(&entries);
        let all_ids = crate::outline::collect_ids(&nodes);
        let filtered = crate::outline::filtered_tree(&nodes, &source.filter);

        // Which rows open by themselves. Upstream: with no filter, keep the
        // rows that are still there and open the ones that are new; with a
        // filter, open everything that *can* open, because a collapsed match
        // would be invisible.
        if source.filter.is_empty() {
            let current: HashSet<&String> = all_ids.iter().collect();
            self.outline_expanded.retain(|id| current.contains(id));
            for id in &all_ids {
                if !self.outline_ids.contains(id) {
                    self.outline_expanded.insert(id.clone());
                }
            }
        } else {
            self.outline_expanded = crate::outline::expandable_ids(&filtered);
        }

        self.outline_rows = Rc::new(crate::outline::row_map(&filtered));
        self.outline_entries = entries;
        self.outline_nodes = filtered;
        self.outline_ids = all_ids;
        self.outline_built_from = Some(source);
        self.push_outline_items(cx);
        self.sync_outline_selection(cx);
    }

    /// Hand the tree its items, with the expansion state applied.
    fn push_outline_items(&mut self, cx: &mut Context<Self>) {
        let items = outline_items(&self.outline_nodes, &self.outline_expanded);
        self.outline_tree
            .update(cx, |state, cx| state.set_items(items, cx));
        self.restore_outline_selection(cx);
    }

    /// Put the tree's selection where the caret says it should be.
    ///
    /// Replacing the items clears the selection, so every rebuild has to
    /// restore it — which is also what upstream does, by calling
    /// `invalidateCurrentItem` straight after the outline is rebuilt.
    fn restore_outline_selection(&mut self, cx: &mut Context<Self>) {
        let index = self.outline_selected.as_ref().and_then(|id| {
            let id: SharedString = id.clone().into();
            self.outline_tree.read(cx).index_of(&id)
        });
        self.outline_tree
            .update(cx, |state, cx| state.set_selected_index(index, cx));
    }

    /// Follow the caret: the row the caret is in becomes the tree's selection.
    ///
    /// CotEditor's `invalidateCurrentItem`. A row inside a collapsed parent has
    /// no entry to select, so nothing happens — upstream does not open the path
    /// to the caret either.
    fn sync_outline_selection(&mut self, cx: &mut Context<Self>) {
        let Some((_, caret)) = self.outline_input(cx) else {
            return;
        };
        let target = self.outline_caret_target(caret).map(str::to_string);
        if target == self.outline_selected {
            return;
        }
        self.outline_selected = target;
        self.restore_outline_selection(cx);
    }

    /// Move the caret to the row the tree just selected.
    ///
    /// CotEditor's `selectItem(id:)`: selecting an outline row puts the
    /// editor's selection on the range the entry describes and scrolls it into
    /// view. A row the caret already sits in is left alone, which is what keeps
    /// the two directions — caret to row, row to caret — from ping-ponging.
    ///
    /// The range rather than the line, because that is what upstream selects:
    /// clicking `fn main` selects `fn main`, not the start of its line. The
    /// caret lands at the *end* of the selection, which is inside the entry,
    /// so the row that was just clicked is still the row the caret is in.
    fn on_outline_row_selected(
        &mut self,
        tree: Entity<TreeState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let selected = tree
            .read(cx)
            .selected_entry()
            .map(|entry| entry.item().id.to_string());
        let Some(id) = selected else {
            return;
        };
        if self.outline_selected.as_deref() == Some(id.as_str()) {
            return;
        }
        let Some(range) = self
            .outline_entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| entry.range.clone())
        else {
            return;
        };
        self.outline_selected = Some(id);
        self.set_selection(range, cx);
        // Upstream's `selectItem(id:)` ends with
        // `centerSelectionInVisibleArea`, so the entry lands in the middle of
        // the view rather than at whichever edge it came in from.
        self.center_selection_when_settled(window, cx);
    }

    /// The pane's title row, with CotEditor's Options menu at its trailing edge.
    fn render_outline_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // A menu item's handler runs on the popup's context, not the
        // workspace's, so it reaches the workspace through a weak handle rather
        // than through `cx.listener`.
        let workspace = cx.entity().downgrade();
        // The saved *Wrap Lines* preference, which the menu shows but cannot
        // act on — see the item's comment below.
        let wraps = self.settings.outline_wraps_lines;

        h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(localization::t("Outline")),
            )
            .child(
                Button::new("outline-options")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Ellipsis)
                    .accessibility_label(localization::t("Options"))
                    .tooltip(localization::t("Options"))
                    .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _window, _cx| {
                        let bigger = workspace.clone();
                        let smaller = workspace.clone();
                        let reset = workspace.clone();
                        menu
                            // Upstream's *Wrap Lines* toggle, shown with the
                            // saved preference and disabled: the rows of a
                            // virtualized list are all one height, so a wrapped
                            // row cannot be laid out. See the Outline section of
                            // `docs/PLAN.md`.
                            .item(
                                PopupMenuItem::new(localization::t("Wrap Lines"))
                                    .checked(wraps)
                                    .disabled(true),
                            )
                            .separator()
                            .label(localization::t("Text Size"))
                            .item(PopupMenuItem::new(localization::t("Bigger")).on_click(
                                move |_, _window, cx| {
                                    bigger
                                        .update(cx, |this, cx| this.bump_outline_font(1.0, cx))
                                        .ok();
                                },
                            ))
                            .item(PopupMenuItem::new(localization::t("Smaller")).on_click(
                                move |_, _window, cx| {
                                    smaller
                                        .update(cx, |this, cx| this.bump_outline_font(-1.0, cx))
                                        .ok();
                                },
                            ))
                            .item(
                                PopupMenuItem::new(localization::t("Reset to Default")).on_click(
                                    move |_, _window, cx| {
                                        reset
                                            .update(cx, |this, cx| {
                                                this.settings.outline_font_size =
                                                    DEFAULT_OUTLINE_FONT_SIZE;
                                                let _ = this.settings.save();
                                                cx.notify();
                                            })
                                            .ok();
                                    },
                                ),
                            )
                    }),
            )
    }

    /// Change the outline's row font size.
    ///
    /// CotEditor's `biggerFont` / `smallerFont`, including the floor: the
    /// smaller size never goes below the small system font size, which is the
    /// default and what *Reset to Default* returns to.
    fn bump_outline_font(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.settings.outline_font_size =
            (self.settings.outline_font_size + delta).max(DEFAULT_OUTLINE_FONT_SIZE);
        let _ = self.settings.save();
        cx.notify();
    }

    /// The outline itself: a virtualized tree, one row per entry.
    fn render_outline_tree(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let rows = self.outline_rows.clone();
        let font_size = self.settings.outline_font_size;
        let highlight = cx.theme().yellow;
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;

        tree(
            &self.outline_tree,
            move |_ix, entry, selected, _window, _cx| {
                let id = entry.item().id.clone();
                let label = entry.item().label.clone();
                let row = rows.get(id.as_ref()).cloned();
                let base = ListItem::new(id)
                    .selected(selected)
                    .w_full()
                    .py_0p5()
                    .px_1()
                    // The outline's own type size is a user setting — Outline's
                    // *Bigger Font* / *Smaller Font* — so it is a pixel value like
                    // the editor's, not part of the interface scale. The row's
                    // *spacing* is rem, which is why an indented row keeps its
                    // proportions when the interface zooms while the text does not.
                    .text_size(px(font_size));

                let Some(row) = row else {
                    return base.child(div().truncate().child(label));
                };

                // A separator is a hairline rather than a label. Upstream draws a
                // thin `Divider`; the rows of a virtualized list are all one height,
                // so the line sits in the middle of a full row instead. One physical
                // pixel is the intent — a rule that scaled with the interface font
                // would stop reading as a rule — so this is a `px` value on purpose,
                // like the settings window's `divider`.
                if row.kind == Some(OutlineKind::Separator) {
                    return base.child(div().w_full().h(px(1.)).bg(border));
                }

                let mut line = h_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .gap_1()
                    // One level of nesting is three quarters of the base font, so
                    // the indent keeps its proportion to the row's own text when
                    // the interface scale changes.
                    .pl(rems(entry.depth() as f32 * OUTLINE_INDENT))
                    // The disclosure control. The tree opens and closes a row on a
                    // click anywhere along it, so this shows the state rather than
                    // being the only way to change it — the one place SubText's
                    // outline behaves differently from upstream's.
                    .child(
                        div()
                            // A fixed lane, so a label does not shift sideways as it
                            // gains or loses a disclosure triangle. Same width as one
                            // indent step, which is what makes the two read as one
                            // system rather than two coincidences.
                            .w(rems(OUTLINE_INDENT))
                            .flex_shrink_0()
                            .when(entry.is_folder(), |this| {
                                this.child(
                                    Icon::new(if entry.is_expanded() {
                                        IconName::ChevronDown
                                    } else {
                                        IconName::ChevronRight
                                    })
                                    .xsmall()
                                    .text_color(muted),
                                )
                            }),
                    );

                // A whitespace indent is drawn as it was captured, which is what
                // upstream's `Text(indent)` does.
                if let Some(indent) = row.indent.as_ref() {
                    line = line.child(div().whitespace_nowrap().child(indent.clone()));
                }

                if let Some(icon) = row.icon() {
                    line = line.child(
                        Icon::new(icon)
                            .xsmall()
                            .flex_shrink_0()
                            .text_color(row.icon_color()),
                    );
                }

                line = line.child(if row.matches.is_empty() {
                    // One element, so a long label truncates with an ellipsis.
                    div().flex_1().min_w_0().truncate().child(label.clone())
                } else {
                    let mut runs = h_flex()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap();
                    for (range, is_match) in
                        crate::outline::highlight_segments(&label, &row.matches)
                    {
                        let text = label.get(range).unwrap_or_default().to_string();
                        runs = runs.child(if is_match {
                            // Upstream's find-highlight: a bright fill with dark
                            // text. The foreground is a near-black literal rather
                            // than `cx.theme().background`, because the fill is a
                            // fixed bright yellow in *both* appearances — a theme
                            // foreground would be light in a dark theme and vanish
                            // into it. See `MATCH_FOREGROUND`.
                            div().bg(highlight).text_color(MATCH_FOREGROUND).child(text)
                        } else {
                            div().child(text)
                        });
                    }
                    runs
                });

                if row.kind.is_some_and(OutlineKind::is_bold) {
                    line = line.font_weight(FontWeight::SEMIBOLD);
                }

                base.child(line)
            },
        )
        .into_any_element()
    }

    /// The Outline pane: title row, tree, filter field.
    fn render_outline(&self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        self.queue_outline_refresh(window, cx);

        let filter = self.outline_filter.read(cx).value().to_string();
        let body = if self.outline_nodes.is_empty() {
            let message = if filter.is_empty() {
                // Not upstream: CotEditor shows a plain empty list here.
                // SubText's placeholder predates this pane's tree and is kept.
                localization::t("No outline items")
            } else {
                localization::t("No Filter Results")
            };
            v_flex()
                .p_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(message),
                )
                .into_any_element()
        } else {
            self.render_outline_tree(cx)
        };

        v_flex()
            .h_full()
            .min_h_0()
            .gap_2()
            .child(self.render_outline_header(cx))
            .child(div().flex_1().min_h_0().child(body))
            .child(Input::new(&self.outline_filter).small().cleanable(true))
            .into_any_element()
    }

    /// The Warnings inspector — upstream's `WarningInspectorView`.
    ///
    /// A `VSplitView` of two panes: the incompatible characters on top and the
    /// inconsistent line endings below, each resizable. They are two scans of
    /// the same buffer answering two different questions — "what would not
    /// survive being saved" and "what is not the line ending the document says
    /// it uses" — and CotEditor keeps them apart rather than merging them into
    /// one list.
    fn render_warnings(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let Some(_) = self.active_document() else {
            return v_flex().into_any_element();
        };

        let mut split = v_resizable("warnings-panes");
        if let Some(panel) = self.render_incompatible_characters(cx) {
            split = split.child(
                resizable_panel()
                    // `resizable_panel().size()` takes pixels, so the design
                    // scale is applied by hand, as in the window's own split.
                    .size(cx.theme().font_size * 9.)
                    .size_range(cx.theme().font_size * 5.0..cx.theme().font_size * 20.)
                    .child(panel),
            );
        }
        split
            .child(resizable_panel().child(self.render_inconsistent_line_endings(cx)))
            .into_any_element()
    }

    /// The *Incompatible Characters* pane.
    ///
    /// `None` while there is nothing to say — the encoding is a Unicode one, so
    /// nothing can be incompatible, or the buffer is empty. Upstream draws the
    /// pane anyway in that case, with its title and "No issues found."; the
    /// title is what tells the reader which of the two lists is which, so it is
    /// drawn either way and only the table is conditional.
    fn render_incompatible_characters(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        let document = self.active_document()?;
        let encoding = document.document.encoding();
        let items = self.incompatible_characters(cx);
        let text = self.active_text(cx).unwrap_or_default();

        let status = if items.is_empty() {
            localization::t("No issues found.").to_string()
        } else {
            localization::tf("Found {} incompatible characters.", &[&items.len()])
        };

        let mut pane = v_flex()
            .gap_2()
            .h_full()
            .min_h_0()
            .child(section_title("Incompatible Characters", cx))
            .child(
                div()
                    .text_sm()
                    .when(items.is_empty(), |this| {
                        this.text_color(cx.theme().muted_foreground)
                    })
                    .child(status),
            );

        if !items.is_empty() {
            // Upstream shows the character, and for one the encoding cannot
            // spell at all Foundation writes `?` in its place. Measured, not
            // guessed: `String.data(using:allowLossyConversion:)` answers U+003F
            // for Shift-JIS, EUC-JP, Latin-1 and CP1252 alike (a probe in
            // `tools/` would be the permanent form of that check). `encoding_rs`
            // marks the same positions with U+FFFD instead, which is the
            // *decoder's* marker — showing it here would put a different glyph
            // in the column than CotEditor puts there.
            let converted = |item: &subtext_core::IncompatibleCharacter| {
                item.converted
                    .clone()
                    .unwrap_or_else(|| "\u{FFFD}".to_string())
                    .replace('\u{FFFD}', "?")
            };
            let _ = encoding;
            let rows: Vec<WarningRow> = items
                .iter()
                .map(|item| {
                    let line = textops::status_position(&text, item.range.start).0;
                    WarningRow {
                        line,
                        // A tab drawn as a tab is a blank cell, so the invisible
                        // ones are spelled as code points, as upstream does.
                        first: character_cell(&item.character),
                        second: converted(item),
                        range: item.range.clone(),
                    }
                })
                .collect();
            pane = pane.child(self.render_warning_table(
                "incompatible",
                WarningTable::Incompatible,
                ["Line", "Character", "Converted"],
                rows,
                self.warnings_sort,
                cx,
            ));
        }

        Some(pane.into_any_element())
    }

    /// The *Inconsistent Line Endings* pane.
    fn render_inconsistent_line_endings(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let Some(document) = self.active_document() else {
            return v_flex().into_any_element();
        };
        let base = document.document.line_ending();
        let text = self.active_text(cx).unwrap_or_default();
        let items = subtext_core::inconsistent_line_endings(&text, base);

        let status = if items.is_empty() {
            localization::t("No issues found.").to_string()
        } else {
            localization::tf(
                "Found {} line endings other than {}.",
                &[&items.len(), &base.abbreviation()],
            )
        };

        let mut pane = v_flex()
            .gap_2()
            .h_full()
            .min_h_0()
            .child(section_title("Inconsistent Line Endings", cx))
            .child(
                div()
                    .text_sm()
                    .when(items.is_empty(), |this| {
                        this.text_color(cx.theme().muted_foreground)
                    })
                    .child(status),
            );

        if !items.is_empty() {
            let rows: Vec<WarningRow> = items
                .iter()
                .map(|(range, ending)| {
                    let line = textops::status_position(&text, range.start).0;
                    WarningRow {
                        line,
                        first: ending.abbreviation().to_string(),
                        second: String::new(),
                        range: range.clone(),
                    }
                })
                .collect();
            pane = pane.child(self.render_warning_table(
                "line-endings",
                WarningTable::LineEndings,
                ["Line", "Line Ending", ""],
                rows,
                self.line_endings_sort,
                cx,
            ));
        }

        pane.into_any_element()
    }

    /// One of the inspector's two tables.
    ///
    /// The stateless `Table` rather than the `DataTable`: upstream's tables can
    /// be sorted by clicking a header, but the rows here are a handful of
    /// offenders in a document that is being written in a legacy encoding, and
    /// what matters for the panel is that the two lists are laid out as tables
    /// at all — three columns, a header, a border. Clicking a row selects the
    /// offender in the editor, which is what upstream's selection does.
    ///
    /// The fourth element of each row is the range to select; the third is
    /// unused by the line-ending table, which has only two columns.
    fn render_warning_table(
        &self,
        id: &'static str,
        table: WarningTable,
        headers: [&'static str; 3],
        mut rows: Vec<WarningRow>,
        sort: Option<(WarningColumn, bool)>,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        if let Some((column, descending)) = sort {
            sort_warning_rows(&mut rows, column, descending);
        }
        let columns = if headers[2].is_empty() { 2 } else { 3 };
        let mut header = TableRow::new();
        for (index, label) in headers.iter().take(columns).enumerate() {
            let column = match index {
                0 => WarningColumn::Line,
                1 => WarningColumn::First,
                _ => WarningColumn::Second,
            };
            // The active column carries its direction: an arrow is the whole
            // difference between "sorted this way" and "not sorted".
            let indicator = match sort {
                Some((active, descending)) if active == column => Some(if descending {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronUp
                }),
                _ => None,
            };
            // Upstream's SwiftUI `Table` compresses its columns and truncates
            // what does not fit. `TableHead` ships a `MIN_CELL_WIDTH` floor,
            // which is what made three columns overflow a narrow inspector and
            // turned the panel into a two-way scroller; refining it back to
            // zero lets the columns share the width instead.
            let mut head = TableHead::new()
                .min_w(px(0.))
                .when(index == 0, |this| this.text_right());
            head = head.child(
                div()
                    .id((id, 1000 + index))
                    .w_full()
                    .min_w_0()
                    .truncate()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.toggle_warning_sort(table, column, cx);
                        }),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .when(index == 0, |this| this.justify_end())
                            .child(localization::t(label))
                            .when_some(indicator, |this, icon| {
                                this.child(
                                    Icon::new(icon)
                                        .xsmall()
                                        .text_color(cx.theme().muted_foreground),
                                )
                            }),
                    ),
            );
            header = header.child(head);
        }

        // A `TableRow` is not an interactive element, so the click lives on the
        // cell contents — one handler per cell, which makes the whole row
        // clickable rather than just its first column.
        let mut body = TableBody::new();
        for (index, row) in rows.into_iter().enumerate() {
            let selected = self.warnings_selected.as_ref() == Some(&row.range);
            let cells = [row.line.to_string(), row.first, row.second];
            let mut table_row = TableRow::new();
            for (column, text) in cells.into_iter().take(columns).enumerate() {
                let range = row.range.clone();
                table_row = table_row.child(
                    TableCell::new().min_w(px(0.)).child(
                        div()
                            .id((id, index * 3 + column))
                            .w_full()
                            .min_w_0()
                            .truncate()
                            .cursor_pointer()
                            .when(column == 0, |this| this.text_right())
                            .when(selected, |this| {
                                this.bg(cx.theme().tokens.table_active).rounded_sm()
                            })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    this.warnings_selected = Some(range.clone());
                                    this.select_range_in_editor(range.clone(), window, cx);
                                    cx.notify();
                                }),
                            )
                            .child(text),
                    ),
                );
            }
            body = body.child(table_row);
        }

        // Upstream compresses the columns rather than scrolling them: a warning
        // whose "Converted" half is off to the side is a warning the user has to
        // go looking for. The cells above give up their minimum width and
        // truncate, so the three columns share whatever the inspector has.
        div()
            .id(id)
            .w_full()
            .min_w_0()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                Table::new()
                    .small()
                    .child(TableHeader::new().child(header))
                    .child(body),
            )
            .into_any_element()
    }

    /// A click on a warnings-table header.
    ///
    /// Same column reverses the direction, another column starts ascending —
    /// SwiftUI's `Table` behaves this way, which is what upstream is.
    fn toggle_warning_sort(
        &mut self,
        table: WarningTable,
        column: WarningColumn,
        cx: &mut Context<Self>,
    ) {
        match table {
            WarningTable::Incompatible => {
                self.warnings_sort = next_sort(self.warnings_sort, column);
            }
            WarningTable::LineEndings => {
                self.line_endings_sort = next_sort(self.line_endings_sort, column);
            }
        }
        cx.notify();
    }

    /// Put the editor's selection on `range` and bring it into view.
    ///
    /// Upstream centres the selection; SubText scrolls it into view, because
    /// `EditorState` has no way to centre a range — the same note the outline's
    /// navigation carries.
    fn select_range_in_editor(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(document) = self.documents.get(self.active) else {
            return;
        };
        let editor = document.editor().clone();
        window.defer(cx, move |window, cx| {
            editor.update(cx, |state, cx| {
                state.set_selected_range(range, cx);
                let _ = window;
            });
        });
    }

    /// The status bar's encoding picker.
    ///
    /// Upstream's `Picker` over `encodingManager.fileEncodings`, with the
    /// document's own file encoding spliced to the top when the list lacks it —
    /// the same rule the Format menu and the settings picker follow, because it
    /// is the same list.
    ///
    /// Choosing one asks whether to convert or reinterpret
    /// ([`ask_changing_encoding`](Self::ask_changing_encoding)); it does not
    /// silently pick one. The menu items go through the same door.
    fn render_encoding_picker(
        &self,
        document: DocumentId,
        encoding: FileEncoding,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut items = FileEncoding::menu_items(&self.settings.encoding_list);
        if !items.iter().flatten().any(|item| *item == encoding) {
            items.insert(0, Some(encoding));
            items.insert(1, None);
        }
        let workspace = cx.entity().downgrade();

        Button::new("status-encoding")
            .ghost()
            .xsmall()
            .label(encoding.name())
            // Upstream draws these with an `NSPopUpButton`, whose bezel carries
            // a ⇕ indicator; without one a bordered-less label in a row of
            // plain numbers reads as text rather than as a control.
            .dropdown_caret(true)
            .accessibility_label(localization::t("Text Encoding"))
            .tooltip(localization::t("Text Encoding"))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _window, _cx| {
                let mut menu = menu;
                for item in items.iter().copied() {
                    let Some(item) = item else {
                        menu = menu.separator();
                        continue;
                    };
                    let workspace = workspace.clone();
                    menu = menu.item(
                        PopupMenuItem::new(item.name())
                            .checked(item == encoding)
                            .on_click(move |_, window, cx| {
                                workspace
                                    .update(cx, |workspace, cx| {
                                        workspace.ask_changing_encoding(document, item, window, cx);
                                    })
                                    .ok();
                            }),
                    );
                }
                // The list is every encoding the platform knows, and recent
                // encodings are pushed on top of it. AppKit's menu scrolls
                // when it outgrows the screen; the widget caps and scrolls
                // only when asked.
                menu.scrollable(true)
            })
            .into_any_element()
    }

    /// The status bar's line-ending picker.
    ///
    /// Upstream's `LineEndingPicker`: an unbordered popup whose selected title is
    /// the abbreviation and whose items are the six endings. It is disabled with
    /// the document, because changing the ending rewrites the buffer.
    ///
    /// Upstream titles the items with the abbreviation and puts the long name in
    /// a tooltip; a GPUI menu item has no tooltip, so the description goes in
    /// the label instead — the same compromise the Format ▸ Line Endings submenu
    /// already makes.
    fn render_line_ending_picker(
        &self,
        current: LineEnding,
        editable: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let workspace = cx.entity().downgrade();

        Button::new("status-line-ending")
            .ghost()
            .xsmall()
            .label(current.abbreviation())
            // Upstream pins this picker to 48pt so the caret does not travel
            // when the abbreviation changes length. A *minimum* says the same
            // for `LF` and still lets `CRLF` grow, where a hard 48pt would
            // clip it — the button's own padding eats the margin.
            .min_w(px(48.))
            .disabled(!editable)
            // Same ⇕ as the encoding picker beside it: both are popup buttons
            // upstream.
            .dropdown_caret(true)
            .accessibility_label(localization::t("Line Endings"))
            .tooltip(localization::t("Line Endings"))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _window, _cx| {
                let mut menu = menu;
                for ending in subtext_core::line_ending::ALL {
                    let workspace = workspace.clone();
                    menu = menu.item(
                        PopupMenuItem::new(format!(
                            "{} ({})",
                            ending.description(),
                            ending.abbreviation()
                        ))
                        .checked(ending == current)
                        .on_click(move |_, window, cx| {
                            workspace
                                .update(cx, |workspace, cx| {
                                    workspace.set_line_ending(ending, window, cx)
                                })
                                .ok();
                        }),
                    );
                }
                menu
            })
            .into_any_element()
    }

    /// Ask whether to convert or reinterpret, then do it.
    ///
    /// Upstream's `Document.askChangingEncoding`: when the document has no file
    /// or holds no text there is nothing to lose, so it just changes; otherwise
    /// it asks with an alert whose buttons are *Convert*, *Reinterpret* and
    /// *Cancel*.
    ///
    /// SubText used to convert silently — from the menu as well as from the
    /// status bar — but upstream's `changeEncoding(_:)` is one action behind
    /// both entry points, and it always asks.
    ///
    /// **One deviation, recorded**: upstream warns about a lossy conversion in a
    /// *second* sheet, whose only extra option is *Change Encoding* — that is,
    /// "do it anyway". The warning is folded into this alert instead, so the
    /// user sees it before choosing rather than after, and there is one surface
    /// rather than two. The characters that cannot survive are the same either
    /// way; the warning is `TextEncoding::encode`'s own error flag, which is what
    /// the write path would hit.
    pub fn ask_changing_encoding(
        &mut self,
        document: DocumentId,
        encoding: FileEncoding,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = self.documents.iter().find(|open| open.id == document) else {
            return;
        };
        let current = FileEncoding::of_document(open.document.encoding(), open.document.bom());
        if current == encoding {
            return;
        }
        // Nothing on disk and nothing typed: there is no text to convert and no
        // interpretation to change, so upstream changes it without asking.
        let nothing_to_lose = open.document.path().is_none() || open.document.text().is_empty();
        if nothing_to_lose {
            self.change_encoding(encoding, window, cx);
            return;
        }

        let lossy = encoding.encoding.encode(open.document.text()).1;
        let name = encoding.name();
        let body = if lossy {
            format!(
                "The document contains characters incompatible with “{name}”. \
                 Incompatible characters are either substituted or removed in saving. \
                 Do you want to convert or reinterpret this document using “{name}”?"
            )
        } else {
            format!("Do you want to convert or reinterpret this document using “{name}”?")
        };

        let workspace = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, window, _| {
            let convert = workspace.clone();
            let reinterpret = workspace.clone();
            dialog
                .title(localization::t("Text encoding change"))
                .w(window.rem_size() * 26.)
                .child(div().text_sm().child(body.clone()))
                .footer(
                    DialogFooter::new()
                        // Escape and the dialog's close button both cancel, and
                        // a dialog dismisses without a callback of its own.
                        .child(
                            Button::new("dialog-cancel")
                                .label(localization::t("Cancel"))
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("encoding-reinterpret")
                                .label(localization::t("Reinterpret"))
                                .on_click(move |_, window, cx| {
                                    reinterpret
                                        .update(cx, |workspace, cx| {
                                            workspace.reinterpret_encoding(
                                                encoding.encoding,
                                                window,
                                                cx,
                                            );
                                        })
                                        .ok();
                                    window.close_dialog(cx);
                                }),
                        )
                        .child(
                            Button::new("encoding-convert")
                                .label(localization::t("Convert"))
                                .primary()
                                .on_click(move |_, window, cx| {
                                    convert
                                        .update(cx, |workspace, cx| {
                                            workspace.change_encoding(encoding, window, cx);
                                        })
                                        .ok();
                                    window.close_dialog(cx);
                                }),
                        ),
                )
                // Enter reaches the dialog's own confirm action; there is no
                // separate one here, and the three buttons say what they do.
                .on_ok(|_, _, _| false)
        });
    }

    /// The navigation bar above one editor pane.
    ///
    /// Upstream's `EditorViewController` is itself a split view whose first item
    /// is this bar, so every pane has its own: *Close Split Editor*, a rule, the
    /// outline navigator, a spacer, and *Split Editor* with its orientation menu
    /// on the context menu. The whole bar is 24 points tall on the window
    /// background with a four-point inset.
    ///
    /// It used to be one bar at the bottom of the window showing the syntax and
    /// the line ending, which is not what upstream's navigation bar is at all —
    /// those two belong to the status bar's pickers.
    fn render_navigation_bar(&self, pane: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(document) = self.active_document() else {
            return div().into_any_element();
        };
        let can_close = document.pane_count() > 1;
        let is_vertical = self.settings.split_view_vertical;

        let (entries, selection) = self.nav_outline(cx);
        // The two buttons are greyed the way upstream's are — by asking the same
        // walk that the commands use, rather than by guessing from the index.
        let can_previous = crate::outline::previous_item(&entries, &selection).is_some();
        let can_next = crate::outline::next_item(&entries, &selection).is_some();

        let workspace = cx.entity().downgrade();
        let close = workspace.clone();
        let split = workspace.clone();
        let orientation = workspace.clone();

        h_flex()
            .w_full()
            .h(rems(1.5))
            .flex_shrink_0()
            // Upstream's bar is an `HStack(spacing: 0)`; every gap in it is a
            // fixed-width frame or a padding, never stack spacing.
            .gap_0()
            .px_1()
            .border_b_1()
            .border_color(cx.theme().border)
            // The navigator is chrome, not page: upstream's `EditorViewController`
            // sits in the window's content view background, which is white below
            // the toolbar and stops at the editor's paper.
            .bg(cx.theme().title_bar)
            .child(
                Button::new("nav-close-split")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    // `frame(width: 18)` upstream, so the divider and the
                    // chevrons land on the same points whatever the icon.
                    .size(px(NAV_BUTTON_WIDTH))
                    // Upstream does not grey this button out when there is no
                    // split to close — it fades it to nothing
                    // (`opacity(canClose ? 1 : 0)`) and leaves it in place, so
                    // the outline navigator beside it does not shift as a
                    // split opens and closes. The disabled flag is still there
                    // because it is what keeps the button out of hit testing
                    // and out of the Tab order.
                    .disabled(!can_close)
                    .opacity(if can_close { 1. } else { 0. })
                    .accessibility_label(localization::t("Close Split Editor"))
                    .tooltip(localization::t("Close split editor"))
                    .on_click(move |_, window, cx| {
                        // Upstream sends the action from the bar's own text view
                        // and the responder chain resolves it to *that* pane.
                        // GPUI has no responder chain, so the pane is named
                        // first and the command then acts on the active one.
                        close
                            .update(cx, |workspace, cx| {
                                workspace.focus_pane(pane, window, cx);
                                workspace.close_split_editor(window, cx);
                            })
                            .ok();
                    }),
            )
            // Upstream lays the divider out whether or not it is visible —
            // `Divider()…opacity(canClose && !items.isEmpty ? 1 : 0)` — so the
            // outline chevrons do not jump when a split opens. Its 7 pt is the
            // 1-pt line plus SwiftUI's 3-pt horizontal padding on each side.
            .child(
                div()
                    .w(px(7.))
                    .h_full()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .opacity(if can_close && !entries.is_empty() {
                        1.
                    } else {
                        0.
                    })
                    .child(div().w(px(1.)).h(rems(1.)).bg(cx.theme().border)),
            )
            .when(!entries.is_empty(), |this| {
                this.child(
                    h_flex()
                        .gap_0()
                        .child(
                            // Upstream turns these chevrons sideways only when the
                            // *text* is laid out vertically — `OutlineNavigator`
                            // watches `textView.layoutOrientation`, not the split's.
                            // GPUI's text engine has no vertical layout, so that
                            // branch cannot be reached and the arrows stay up/down.
                            Button::new("nav-outline-previous")
                                .ghost()
                                .xsmall()
                                .icon(IconName::ChevronUp)
                                .size(px(NAV_BUTTON_WIDTH))
                                .disabled(!can_previous)
                                .accessibility_label(localization::t("Previous Outline Item"))
                                .tooltip(localization::t("Jump to previous outline item"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.select_previous_outline_item(cx)
                                })),
                        )
                        .child(
                            Button::new("nav-outline-next")
                                .ghost()
                                .xsmall()
                                .icon(IconName::ChevronDown)
                                .size(px(NAV_BUTTON_WIDTH))
                                .disabled(!can_next)
                                .accessibility_label(localization::t("Next Outline Item"))
                                .tooltip(localization::t("Jump to next outline item"))
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.select_next_outline_item(cx)),
                                ),
                        )
                        .child(self.render_outline_menu(&entries, selection.clone(), cx)),
                )
            })
            .child(div().flex_1())
            .child(
                Button::new("nav-split")
                    .ghost()
                    .xsmall()
                    .icon(
                        // Upstream draws one symbol and turns it a quarter turn
                        // when the split is vertical. `Icon::rotate` takes a
                        // fraction of a full turn, so this is that same -90° —
                        // as 3/4, because `percentage` refuses a negative value
                        // (and panicked the window open every time the saved
                        // split was vertical).
                        Icon::new(IconName::SquareSplitHorizontal)
                            .rotate(percentage(if is_vertical { 0.75 } else { 0. })),
                    )
                    .accessibility_label(localization::t("Split Editor"))
                    .tooltip(localization::t("Split editor"))
                    .on_click(move |_, window, cx| {
                        split
                            .update(cx, |workspace, cx| {
                                workspace.focus_pane(pane, window, cx);
                                workspace.open_split_editor(window, cx);
                            })
                            .ok();
                    })
                    // Upstream puts the orientation on the button's *context*
                    // menu, so the click still splits.
                    .context_menu(move |menu, _window, _cx| {
                        let orientation = orientation.clone();
                        menu.item(
                            PopupMenuItem::new(if is_vertical {
                                localization::t("Stack Editors Horizontally")
                            } else {
                                localization::t("Stack Editors Vertically")
                            })
                            .on_click(move |_, _, cx| {
                                orientation
                                    .update(cx, |workspace, cx| {
                                        workspace.toggle_split_orientation(cx);
                                    })
                                    .ok();
                            }),
                        )
                    }),
            )
            .into_any_element()
    }

    /// The symbol of an outline kind, drawn the way upstream's SF Symbol is.
    ///
    /// Upstream renders every kind with `.symbolRenderingMode(.hierarchical)`,
    /// so the square of a `*square.fill` symbol gets a tint of the symbol's own
    /// colour behind a full-strength glyph. Lucide only has outline squares, so
    /// the tint is painted behind the glyph instead of into it. `flag.fill` and
    /// `minus` have no square to tint and stay bare.
    fn outline_kind_icon(kind: OutlineKind) -> Icon {
        let icon = Icon::new(kind.icon())
            .xsmall()
            .text_color(kind.color())
            .transform(Transformation::scale(size(
                Self::outline_kind_glyph_scale(kind),
                Self::outline_kind_glyph_scale(kind),
            )));
        if kind.has_tile() {
            icon.bg(kind.color().opacity(OUTLINE_TILE_ALPHA))
                .rounded(px(2.))
        } else {
            icon
        }
    }

    /// How much a kind's glyph shrinks inside its tile.
    ///
    /// An SF Symbol's `*square.fill` glyph is inset from the square by the
    /// symbol's own design: `list.bullet.square.fill` inks about 6.5 × 4.5 pt
    /// inside a 12 pt square, measured from CotEditor's picker at 2×. Lucide
    /// draws at its full 24-unit box, so the same `list` inks 10 × 8 pt — half
    /// again the size of the square it is meant to sit in. The scale is applied
    /// at paint time, so the tile keeps its 12 pt layout size.
    ///
    /// One factor cannot serve every kind because the Lucide glyphs have very
    /// different margins: `dot` inks 2 pt at full size while `tag` and `box`
    /// fill 10 pt. Kinds without a tile — upstream's bare `flag.fill` and
    /// `minus` — keep their full size.
    fn outline_kind_glyph_scale(kind: OutlineKind) -> f32 {
        match kind {
            OutlineKind::Container => 0.65,
            // Lucide's dot is a 2 pt circle; SF's has about a 2.6 pt one.
            OutlineKind::Value => 1.3,
            OutlineKind::Function => 0.7,
            OutlineKind::Title => 0.58,
            OutlineKind::Heading(Some(_)) => 0.65,
            OutlineKind::Heading(None) => 0.62,
            OutlineKind::Mark | OutlineKind::Separator => 1.0,
        }
    }

    /// One row of the outline picker's dropdown.
    ///
    /// Upstream builds each row's `attributedTitle` — the captured whitespace
    /// of a `.string` indent, the kind attachment, a space, then the title —
    /// leaves `.level` nesting to `NSMenuItem.indentationLevel`, and lets
    /// AppKit draw the state column at the row's leading edge. The component's
    /// `PopupMenuItem` draws a check *instead of* an icon and reserves the icon
    /// slot for the whole menu, so the row is an `element` that draws its own
    /// state column. Distances from CotEditor's picker at 2×: 9 pt check ink,
    /// 6 pt from check to tile, 12 pt kind tile, 9 pt per nesting level, 6 pt
    /// from tile to title, 11 pt type. The row pitch cannot follow: every
    /// component menu row is at least 26 pt tall with a 2 pt gap, upstream's
    /// is 24 pt.
    ///
    /// The text inherits the row's `foreground`/`accent_foreground` so it
    /// brightens on hover like every other menu; the kind tile keeps its
    /// colour, which is what the attachment does upstream.
    fn outline_menu_row(entry: OutlineEntry, checked: bool) -> impl IntoElement {
        let level = match &entry.indent {
            Indent::Level(level) => *level,
            // A `.string` indent is whitespace in the title, laid out before
            // the attachment rather than added to it.
            Indent::String(_) => 0,
        };
        let string_indent = match &entry.indent {
            Indent::Level(_) => None,
            Indent::String(string) => Some(string.clone()),
        };

        h_flex()
            .flex_1()
            .items_center()
            // The item's own padding is 8 pt; upstream hangs the check in the
            // menu's leading margin and starts the tile at 24 pt, so the check
            // is pulled left out of the padding by the width it adds to the row.
            .ml(px(-3.))
            .child(
                // The state column is on every row so a check never shifts the
                // tile or the title.
                div().flex_shrink_0().w(px(14.6)).when(checked, |this| {
                    this.child(Icon::new(IconName::Check).with_size(px(9.)))
                }),
            )
            .when(level > 0, |this| {
                this.child(div().flex_shrink_0().w(px(9. * level as f32)))
            })
            .when_some(string_indent, |this, indent| {
                this.child(
                    div()
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .text_size(px(11.))
                        .child(indent),
                )
            })
            .when_some(entry.kind, |this, kind| {
                this.child(Self::outline_kind_icon(kind).mr(px(6.)))
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.))
                    .when(entry.is_bold(), |this| {
                        this.font_weight(FontWeight::SEMIBOLD)
                    })
                    .child(entry.title.clone()),
            )
    }

    /// The outline picker in the navigation bar: every entry, jump on choose.
    ///
    /// Upstream's `OutlinePicker` is a borderless small `NSPopUpButton`. Its
    /// closed label is the selected row's attributed title with the leading
    /// indent trimmed — the kind symbol followed by the entry title — and
    /// AppKit draws the disclosure chevrons at the trailing edge, outside the
    /// label. When the caret sits above the first entry nothing is selected,
    /// and the popup falls back to showing its first item; the menu's check
    /// mark stays on that same item, so it agrees with the label.
    fn render_outline_menu(
        &self,
        entries: &[OutlineEntry],
        selection: Range<usize>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let workspace = cx.entity().downgrade();
        let current = crate::outline::index_of_item(entries, selection.start);
        // `selectItem(at:)` is only called when the caret's entry is found, so
        // a caret above the first entry leaves the popup on item 0. A
        // separator has no title to show, so it is skipped.
        let shown = current.or_else(|| entries.iter().position(|entry| !entry.is_separator()));
        // The menu builder runs after this frame, so the rows are owned rather
        // than borrowed from the entries.
        let rows = entries.to_vec();

        let label = shown.map(|index| {
            let entry = &entries[index];
            h_flex()
                .min_w_0()
                .gap_1p5()
                .when_some(entry.kind, |this, kind| {
                    this.child(Self::outline_kind_icon(kind))
                })
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.))
                        .when(entry.is_bold(), |this| {
                            this.font_weight(FontWeight::SEMIBOLD)
                        })
                        .child(entry.title.clone()),
                )
                .child(
                    // AppKit's disclosure indicator, part of the control rather
                    // than the label, so it never truncates with the title. It
                    // is lighter than the title — labelColor at 85%, #464646 on
                    // white where the title is #262626 — and its two chevrons
                    // ink 5 × 7 pt inside the 16 pt control. Lucide's pair inks
                    // about half a point wider per chevron, so it takes 10 px.
                    Icon::new(IconName::ChevronsUpDown)
                        .with_size(px(10.))
                        .flex_shrink_0()
                        .text_color(cx.theme().foreground.opacity(0.85)),
                )
        });

        Button::new("nav-outline-menu")
            .ghost()
            .xsmall()
            .accessibility_label(localization::t("Outline Menu"))
            .tooltip(localization::t("Outline Menu"))
            // Upstream's frame: the badge starts 12 pt in and the trailing
            // chevrons leave 6 pt. `max_w` stands in for `sizeThatFits`, which
            // caps the picker at whatever the bar offers it.
            .pl(px(12.))
            .pr(px(6.))
            .h(px(18.))
            .max_w(rems(16.))
            .when_some(label, |this, label| this.child(label))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, _cx| {
                let mut menu = menu;
                for (index, entry) in rows.iter().enumerate() {
                    if entry.is_separator() {
                        menu = menu.item(PopupMenuItem::separator());
                        continue;
                    }
                    let workspace = workspace.clone();
                    let range = entry.range.clone();
                    let row = entry.clone();
                    let checked = Some(index) == shown;
                    menu = menu.item(
                        PopupMenuItem::element(move |_, _| {
                            Self::outline_menu_row(row.clone(), checked)
                        })
                        .on_click(move |_, _, cx| {
                            workspace
                                .update(cx, |workspace, cx| {
                                    workspace.set_selection(range.clone(), cx);
                                })
                                .ok();
                        }),
                    );
                }
                menu.max_w(px(640.))
                    .max_h(window.rem_size() * 18.)
                    .scrollable(true)
            })
            .into_any_element()
    }

    /// The outline entries and the selection, for the navigation bar.
    ///
    /// Read from the document's cache when it is warm — which it is on every
    /// frame that follows an edit, because [`Self::sync_menu_gates`] fills it
    /// from a deferred callback. Upstream reads `syntaxController.outlineItems`
    /// the same way: once per edit, and both the picker and the two arrows read
    /// the same list. The cold path extracts without storing, because `render`
    /// must not mutate.
    fn nav_outline(&self, cx: &App) -> (Rc<Vec<OutlineEntry>>, Range<usize>) {
        let selection = self.active_selection(cx);
        let Some(document) = self.active_document() else {
            return (Rc::new(Vec::new()), selection);
        };
        if let Some(outline) = &document.outline {
            return (outline.clone(), selection);
        }
        let text = document.editor().read(cx).value().to_string();
        // A cold cache on a big buffer means the deferred gate check has not
        // run since the last edit. Extracting here would put the whole parse in
        // the middle of a frame — 112 ms for a megabyte of Markdown — so past
        // this size the frame draws without an outline and the deferred check
        // fills the cache for the next one. Below it, extracting is cheap
        // enough that going without would be the worse trade.
        if text.len() > INLINE_OUTLINE_LIMIT {
            return (Rc::new(Vec::new()), selection);
        }
        let entries = match self.syntaxes.by_name(&document.syntax) {
            Some(syntax) => crate::outline::entries(&text, syntax),
            None => Vec::new(),
        };
        (Rc::new(entries), selection)
    }

    /// The status bar, as upstream's `StatusBar` lays it out.
    ///
    /// `[not-editable badge] [counts] … [file size] │ [encoding] │ [line endings]`
    ///
    /// It belongs to the **content** column, not the window: upstream hangs it
    /// off the content split item as a bottom-aligned accessory, so it stops at
    /// the sidebar's edge while the sidebar and the inspector run the full
    /// height of the window. It used to be a bar across the whole window here.
    ///
    /// The six *Status Bar* switches in the Window pane pick which of the six
    /// counts show. Until this rewrite nothing read them, so they were six
    /// switches that changed nothing — the same defect the byte-order-mark
    /// switch had (see `docs/PLAN.md` §8.14).
    /// Take the status bar's counts again if the text changed since last time.
    ///
    /// Counting a megabyte costs 24 ms in release. The status bar is rebuilt on
    /// every repaint — caret moves and the caret's blink included — so the
    /// answer is kept on the document and only thrown away when an edit makes
    /// it wrong.
    fn ensure_status_counts(&mut self, cx: &mut Context<Self>) {
        let index = self.active;
        let Some(document) = self.documents.get(index) else {
            return;
        };
        if document.counts.is_some() {
            return;
        }
        let (text, encoding) = {
            let state = document.editor().read(cx);
            let encoding =
                FileEncoding::of_document(document.document.encoding(), document.document.bom())
                    .encoding;
            (state.value().to_string(), encoding)
        };
        let counts = charinfo::CharacterCount::of(&text, encoding);
        if let Some(document) = self.documents.get_mut(index) {
            document.counts = Some(counts);
        }
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let Some(document) = self.active_document() else {
            return div().into_any_element();
        };
        let encoding =
            FileEncoding::of_document(document.document.encoding(), document.document.bom());
        let line_ending = document.document.line_ending();
        let file_size = document.document.file_size();
        let editable = document.editable;

        let (text, selection) = {
            let state = document.editor().read(cx);
            (state.value().to_string(), state.selected_range())
        };

        let count = charinfo::CharacterCount::of(&text, encoding.encoding);
        // Upstream shows `entire (selected)` while a selection is up, which is
        // the whole reason the counts are worth a glance mid-edit. The rule for
        // that lives with the pair of numbers, in `charinfo::Count`, because
        // the inspector's Count section draws the same three pairs.
        let selected = (!selection.is_empty()).then(|| {
            let slice = text.get(selection.start..selection.end).unwrap_or_default();
            charinfo::CharacterCount::of(slice, encoding.encoding)
        });
        let counts = count.counts(selected.as_ref());
        let (line, column, location) = textops::status_position(&text, selection.start);

        let window = self.settings.window;
        let mut items: Vec<(bool, &str, String)> = vec![
            (
                window.show_status_bar_lines,
                localization::t(COUNT_LABELS[0]),
                counts[0].formatted(),
            ),
            (
                window.show_status_bar_chars,
                localization::t(COUNT_LABELS[1]),
                counts[1].formatted(),
            ),
            (
                window.show_status_bar_words,
                localization::t(COUNT_LABELS[2]),
                counts[2].formatted(),
            ),
            (
                window.show_status_bar_location,
                localization::t(POSITION_LABELS[0]),
                location.to_string(),
            ),
            (
                window.show_status_bar_line,
                localization::t(POSITION_LABELS[1]),
                line.to_string(),
            ),
            (
                window.show_status_bar_column,
                localization::t(POSITION_LABELS[2]),
                column.to_string(),
            ),
        ];
        items.retain(|(shown, _, _)| *shown);

        // SubText's own transient notices share this row. Upstream has no such
        // line — it uses an alert — so the notice *replaces* the counts for the
        // four seconds it lives rather than adding a second lane, which keeps
        // the layout identical to upstream's whenever nothing is being said.
        let notice = self
            .status
            .as_ref()
            .filter(|status| status.at.elapsed() <= STATUS_LIFETIME);

        h_flex()
            .w_full()
            .flex_shrink_0()
            .gap_2()
            .px_3()
            .text_xs()
            // Upstream's content sits in `.frame(height: 18)` with
            // `.padding(.vertical, 7)` on macOS before 27, so the bar is 32pt
            // tall and its content is centred in it. A single fixed height says
            // the same thing without rounding 7 to a token.
            .h(px(32.))
            .border_t_1()
            .border_color(cx.theme().status_bar_border)
            // Upstream's status bar is `.windowBackground` at zero opacity
            // unless the Appearance pane asks for "Opaque", so it shows what
            // is behind it: the system window colour under an opaque window —
            // the reference measures 255 there, not the page's own 250 — and
            // the page at its alpha under a translucent one, where the window
            // colour itself is the page.
            .bg(
                if self.settings.window.prefers_opaque_bar_background || !self.is_translucent() {
                    cx.theme().title_bar
                } else {
                    self.page_fill(cx)
                },
            )
            .when(!editable, |this| {
                this.child(
                    // Upstream's `NotEditableBadge` is a `Label` with
                    // `.labelStyle(.iconOnly)` and a help tooltip: an inert
                    // primary-coloured pencil, no button chrome at all. A
                    // disabled `Button` would say the same thing, but it would
                    // paint at half opacity and read as "disabled" to assistive
                    // technology, so the badge is a plain icon.
                    div()
                        .id("status-not-editable")
                        .aria_label(localization::t("Not editable"))
                        .tooltip(|_, cx| {
                            cx.new(|_| {
                                Tooltip::new(localization::t("The document is not editable."))
                            })
                            .into()
                        })
                        .child(
                            Icon::new(IconName::PenOff)
                                .xsmall()
                                .text_color(cx.theme().foreground),
                        ),
                )
            })
            .child(
                h_flex()
                    // `TruncatingHStack` spaces counts by 8, and the digits are
                    // `.monospacedDigit()` so the numbers stop jittering as they
                    // tick. gpui-kit keeps its `tnum` helper crate-private, so
                    // the feature is spelled out where the row is built.
                    .gap_2()
                    .min_w_0()
                    .truncate()
                    .font_features(tabular_figures())
                    // Upstream paints the row `.secondary` and each *value*
                    // `.primary` inside it, so a count reads "Line: 3" in two
                    // colours rather than one flat grey.
                    .text_color(cx.theme().muted_foreground)
                    .when_some(notice, |this, status| {
                        this.child(div().truncate().child(status.message.clone()))
                    })
                    .when(notice.is_none(), |this| {
                        this.children(items.into_iter().map(|(_, label, value)| {
                            h_flex()
                                .flex_shrink_0()
                                .child(format!("{label}: "))
                                .child(div().text_color(cx.theme().foreground).child(value))
                        }))
                    }),
            )
            .child(div().flex_1())
            .when_some(file_size, |this, size| {
                this.child(
                    // `FileSizeView` is `.fixedSize()` and inherits the primary
                    // foreground — the number is a value, not a label — with
                    // `.help("File size")` over it.
                    div()
                        .id("status-file-size")
                        .flex_shrink_0()
                        .font_features(tabular_figures())
                        .text_color(cx.theme().foreground)
                        .tooltip(|_, cx| {
                            cx.new(|_| Tooltip::new(localization::t("File size")))
                                .into()
                        })
                        .child(format_size(size, false)),
                )
            })
            // `DocumentStatusBar` is its own `HStack(spacing: 4)`: the dividers
            // hug the two pickers at half the row's spacing, which is what makes
            // the pair read as one control group.
            .child(
                h_flex()
                    .gap_1()
                    .flex_shrink_0()
                    .child(div().w(px(1.)).h(rems(0.75)).bg(cx.theme().border))
                    .child(self.render_encoding_picker(document.id, encoding, cx))
                    .child(div().w(px(1.)).h(rems(0.75)).bg(cx.theme().border))
                    .child(self.render_line_ending_picker(line_ending, editable, cx)),
            )
            .into_any_element()
    }

    /// The editor panes of the active document.
    ///
    /// One pane is the document itself. Two or more are stacked inside a
    /// resizable group — vertically by default, side by side when
    /// *Stack Editors …* has been used — with a draggable divider between
    /// each pair, which is what `NSSplitViewController` gives CotEditor.
    ///
    /// Every pane is a wrapper `div` around the editor so that a click can
    /// name the pane it landed in: the editor handles its own caret placement,
    /// and the wrapper's listener does not stop the event, so the click both
    /// focuses the editor and tells the workspace which pane commands now act
    /// on.
    fn render_editor_area(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let Some(document) = self.active_document() else {
            return div().flex_1().into_any_element();
        };

        // Appearance has a font per font type, and a window may override the
        // mode's choice without saving it; `document_font` is the single place
        // that turns those two into a family GPUI will accept.
        let (font_family, base_size, ligatures) = self.document_font(document, cx);
        // Magnification is the window's own multiple on the type size — what
        // Format ▸ Bigger Font changes — not a change to the saved size.
        let text_size = px(base_size * document.font_scale);
        // CotEditor's `lineHeightMultiple` multiplies the font's own line
        // height — `NSLayoutManager.defaultLineHeight(for:)`, its ascent plus
        // descent — not its point size. GPUI's `DefiniteLength::Fraction`
        // multiplies the point size, so a 13-point font at 1.3 came out at
        // 16.9 points instead of the 19.5–20.8 AppKit gives, and the document
        // read as cramped. Resolve the multiple against the metrics here and
        // hand over pixels.
        let line_height = line_height_pixels(
            cx,
            &font_family,
            text_size,
            self.settings.appearance.line_height,
        );
        let document_id = document.id;

        let panes: Vec<gpui_kit::AnyElement> = document
            .editors()
            .enumerate()
            .map(|(pane, editor)| {
                let editor = editor.clone();
                // The drop is handled by the pane the pointer is over, not by
                // the focused one: dragging a file onto the right-hand editor
                // should put it there. The workspace then decides what to
                // insert, and `drop_files` reads the *active* pane's buffer, so
                // the click that a drop begins with has already moved the focus
                // — the same ordering CotEditor relies on.
                let workspace = cx.entity().downgrade();
                v_flex()
                    .id(ElementId::NamedInteger(
                        "editor-pane".into(),
                        (document_id.0 << 8) | pane as u64,
                    ))
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .h_full()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| this.focus_pane(pane, window, cx)),
                    )
                    // A pinch on either pane magnifies the document in front,
                    // which is the window's scale in upstream's
                    // `EditorTextView+Scaling`. Without this the gesture stops
                    // at the editor's scroll view and does nothing at all.
                    .on_pinch(cx.listener(|this, event: &PinchEvent, _window, cx| {
                        this.pinch_zoom(event.delta, cx);
                    }))
                    .on_drop::<ExternalPaths>(move |paths, _, cx| {
                        workspace
                            .update_in(cx, |workspace, window, cx| {
                                workspace.drop_files(paths.0.as_slice(), window, cx);
                            })
                            .ok();
                    })
                    // The navigation bar is per pane, not per window: upstream's
                    // `EditorViewController` is a split view whose first item is
                    // this bar, so each pane carries its own close and split
                    // buttons and its own outline navigator.
                    .when(self.settings.window.show_navigation_bar, |this| {
                        this.child(self.render_navigation_bar(pane, cx))
                    })
                    .child({
                        // The page guide is a vertical hairline at the configured
                        // column. It is painted over the editor from the caret's
                        // own position, so the gutter width never has to be
                        // known: the text origin is the caret minus the measured
                        // prefix before it.
                        let guide = if self.settings.editor.show_page_guide {
                            let guide_editor = editor.clone();
                            let guide_family = font_family.clone();
                            let guide_size: f32 = text_size.into();
                            let guide_column = self.settings.editor.page_guide_column;
                            let guide_tab = self.active_indentation().1;
                            Some(
                                gpui_kit::canvas(
                                    |_, _, _| (),
                                    move |bounds, _, window, cx| {
                                        let state = guide_editor.read(cx);
                                        let Some(x) = Self::page_guide_x(
                                            state,
                                            guide_column,
                                            guide_tab,
                                            &guide_family,
                                            guide_size,
                                            window,
                                        ) else {
                                            return;
                                        };
                                        let x = px(x);
                                        if x < bounds.origin.x
                                            || x > bounds.origin.x + bounds.size.width
                                        {
                                            return;
                                        }
                                        let line = Bounds {
                                            origin: point(x, bounds.origin.y),
                                            size: size(px(1.), bounds.size.height),
                                        };
                                        // CotEditor draws the guide in the text
                                        // colour, not a chrome border.
                                        window.paint_quad(gpui_kit::fill(
                                            line,
                                            cx.theme().foreground,
                                        ));
                                    },
                                )
                                .absolute()
                                .inset_0()
                                .into_any_element(),
                            )
                        } else {
                            None
                        };
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener({
                                    let pane_editor = editor.clone();
                                    move |this, event: &MouseUpEvent, _window, cx| {
                                        if !this.settings.edit.auto_link_detection
                                            || !(event.modifiers.platform
                                                || event.modifiers.control)
                                        {
                                            return;
                                        }
                                        let (text, offset) = {
                                            let state = pane_editor.read(cx);
                                            let (offset, _) =
                                                state.index_for_mouse_position(event.position);
                                            (state.value().to_string(), offset)
                                        };
                                        if let Some(url) = highlighter::url_at_offset(&text, offset)
                                        {
                                            cx.open_url(&url);
                                        }
                                    }
                                }),
                            )
                            .child(
                                // `Editor`, not `Input`: the styled code editor,
                                // whose state carries line numbers, folding and
                                // the highlighter. `Input` only takes an `InputState`.
                                Editor::new(&editor)
                                    .bordered(false)
                                    // The element writes its own flag into the
                                    // state on every frame, so a read-only
                                    // document has to say so here as well.
                                    .readonly(!document.editable)
                                    .p_2()
                                    .flex_1()
                                    .min_h_0()
                                    .font_family(font_family.clone())
                                    .text_size(text_size)
                                    .line_height(line_height)
                                    // Upstream's ligature switch is a font trait
                                    // per font type; off turns the font's `calt`
                                    // feature off.
                                    .when(!ligatures, |this| {
                                        this.font_features(FontFeatures::disable_ligatures())
                                    })
                                    .into_any_element(),
                            )
                            .children(guide)
                            .into_any_element()
                    })
                    .into_any_element()
            })
            .collect();

        if panes.len() < 2 {
            return v_flex()
                .flex_1()
                .h_full()
                .min_w_0()
                .children(panes)
                .into_any_element();
        }

        let group = if self.settings.split_view_vertical {
            h_resizable(document_id.split_group())
        } else {
            v_resizable(document_id.split_group())
        };
        group
            .children(panes.into_iter().map(|pane| resizable_panel().child(pane)))
            .into_any_element()
    }
}

/// The magnification a pinch event asks for, or `None` when it carries none.
///
/// `PinchEvent::delta` is a fraction of the current size — `0.1` means ten
/// percent — so the factor is `1 + delta`. Zero is a no-op, and a non-finite
/// delta would poison the document's accumulated scale for good.
fn pinch_factor(delta: f32) -> Option<f32> {
    (delta.is_finite() && delta != 0.0).then_some(1.0 + delta)
}

/// The drawn line height for `font`, in pixels.
///
/// CotEditor's Appearance setting is a multiple of the font's *default line
/// height*, which AppKit takes from the font's ascent and descent. GPUI has no
/// "natural line height" of its own — a `Fraction` line height multiplies the
/// point size — so the natural height is read from the text system and the
/// multiple applied here. A font whose metrics this platform cannot report
/// falls back to the point size, which is the old behaviour rather than zero.
fn line_height_pixels(
    cx: &App,
    family: &str,
    font_size: gpui_kit::Pixels,
    multiple: f32,
) -> gpui_kit::Pixels {
    let text_system = cx.text_system();
    let font = Font {
        family: family.to_owned().into(),
        ..Font::default()
    };
    let font_id = text_system.resolve_font(&font);
    // Platforms disagree on the sign of `descent` — Apple reports the distance
    // below the baseline, the headless one reports a negative value — and only
    // the distance matters here.
    let natural =
        text_system.ascent(font_id, font_size) + text_system.descent(font_id, font_size).abs();
    px(scaled_line_height(
        f32::from(natural),
        f32::from(font_size),
        multiple,
    ))
}

/// Apply CotEditor's `lineHeightMultiple` to a font's natural line height.
fn scaled_line_height(natural: f32, font_size: f32, multiple: f32) -> f32 {
    let natural = if natural.is_finite() && natural > 0.0 {
        natural.max(font_size)
    } else {
        font_size
    };
    let multiple = if multiple.is_finite() {
        multiple.clamp(0.1, 10.0)
    } else {
        1.3
    };
    (natural * multiple).round()
}

/// Fixes every digit at one advance width.
///
/// The status bar's counts and file size update on every keystroke, and
/// proportional digits make the row twitch as they change. Upstream does this
/// with `.monospacedDigit()`, which is the `tnum` OpenType feature. gpui-kit
/// has the same helper, but it is crate-private, so the feature is named here.
fn tabular_figures() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]))
}

/// A byte count as a file size, the way the platform's `ByteCountFormatStyle`
/// does with `style: .file`.
///
/// Decimal units — 1 kB is 1000 bytes — but the unit is chosen by the
/// thresholds below rather than by a power of ten: the platform promotes a
/// notch early, so that the number never rounds up to `1,000`. The fraction
/// digits are per unit (none for kB, one for MB, two from GB up), not per
/// magnitude, and rounding is decimal half-to-even: 1.15 MB prints as `1.2 MB`,
/// which a binary multiply-and-round would miss by a hair.
///
/// `includes_actual_byte_count` is the *document inspector*'s style: it appends
/// the exact count in parentheses, grouped like any other count. The status bar
/// shows the scaled number without it. The two also differ at zero, because the
/// inspector spelling leaves `spellsOutZero` at its default — the inspector
/// reads `Zero kB` (`0 kB` in Chinese), the status bar `0 bytes` (`0字节`).
pub fn format_size(bytes: u64, includes_actual_byte_count: bool) -> String {
    // (unit, smallest byte count that selects it, fraction digits). Both
    // columns are measured against Foundation rather than derived: each
    // threshold is the point where the previous unit would round to 1,000, and
    // `PB` is the largest unit the style has — above it the number keeps
    // growing and gets grouped instead.
    const UNITS: [(&str, u64, u32); 5] = [
        ("kB", 999, 0),
        ("MB", 999_499, 1),
        ("GB", 999_949_999, 2),
        ("TB", 999_994_999_999, 2),
        ("PB", 999_994_999_999_999, 2),
    ];
    const SCALES: [u64; 5] = [
        1_000,
        1_000_000,
        1_000_000_000,
        1_000_000_000_000,
        1_000_000_000_000_000,
    ];
    // CotEditor's Chinese status bar reads 58字节, with no space; English says
    // "58 bytes". The kB and above units are spelled the same in both, which is
    // why only the byte word is translated.
    let english = localization::language() == localization::Language::English;
    let separator = if english { " " } else { "" };

    if bytes == 0 {
        if includes_actual_byte_count {
            // `spellsOutZero` is on at the inspector's default; English spells
            // the word, Chinese falls back to the number.
            return if english {
                "Zero kB".to_string()
            } else {
                "0 kB".to_string()
            };
        }
        return format!("0{separator}{}", localization::t("bytes"));
    }

    let unit = UNITS
        .iter()
        .zip(SCALES)
        .rposition(|((_, threshold, _), _)| bytes >= *threshold);
    let scaled = match unit {
        Some(index) => {
            let (unit, _, decimals) = UNITS[index];
            rendered_size(bytes, SCALES[index], decimals, unit)
        }
        None => format!("{bytes}{separator}{}", byte_label(bytes, english)),
    };

    if !includes_actual_byte_count {
        return scaled;
    }
    // The inspector's exact count is grouped too, and its parentheses are the
    // locale's: ASCII in English, full-width in Chinese, with no space before
    // the opening one.
    let actual = format!(
        "{}{separator}{}",
        grouped(u128::from(bytes)),
        byte_label(bytes, english)
    );
    if english {
        format!("{scaled} ({actual})")
    } else {
        format!("{scaled}（{actual}）")
    }
}

/// The word after a count of bytes: singular in English at exactly one, the
/// translated plural everywhere else.
fn byte_label(value: u64, english: bool) -> &'static str {
    if english && value == 1 {
        "byte"
    } else {
        localization::t("bytes")
    }
}

/// `bytes` in `unit`, rounded half-to-even to `decimals` places, trailing zeros
/// trimmed and the integer part grouped.
fn rendered_size(bytes: u64, scale: u64, decimals: u32, unit: &str) -> String {
    // Round in integers: `bytes * 10^decimals / scale`, rounded to a whole
    // number. Multiplying a ratio of `f64`s and rounding it would lose the
    // exact ties Foundation rounds (1.15 MB is not representable in binary).
    let places = 10u128.pow(decimals);
    let numerator = u128::from(bytes) * places;
    let divisor = u128::from(scale);
    let mut quotient = numerator / divisor;
    let remainder = numerator % divisor;
    match (remainder * 2).cmp(&divisor) {
        // More than half, or exactly half with an odd digit to round up from.
        std::cmp::Ordering::Greater => quotient += 1,
        std::cmp::Ordering::Equal if quotient % 2 == 1 => quotient += 1,
        _ => {}
    }

    let whole = quotient / places;
    let fraction = quotient % places;
    let mut text = grouped(whole);
    if fraction > 0 {
        // Zero-padded, then trimmed: 2.00 GB prints as `2 GB`, 1.10 as `1.1`.
        let digits = format!("{fraction:0width$}", width = decimals as usize);
        text.push('.');
        text.push_str(digits.trim_end_matches('0'));
    }
    text.push(' ');
    text.push_str(unit);
    text
}

/// A count with a comma every three digits, the way Foundation groups both the
/// exact byte count and a size that has outgrown `PB`.
fn grouped(value: u128) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.char_indices() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// The heading over one of the Warnings inspector's two lists.
///
/// Upstream draws both as 12-point semibold text in the secondary colour —
/// the same style the Document inspector's four sections use, and the reason
/// the two lists read as two things rather than one.
/// A pane's heading.
///
/// Translated here rather than at each call site: the label is always a drawn
/// heading, never an identity something matches on, so every caller wants the
/// same answer.
fn section_title(label: &'static str, cx: &App) -> impl IntoElement {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().muted_foreground)
        .child(localization::t(label))
}

/// One `LabeledContent` row of the Document inspector.
///
/// Upstream pairs a label with its value inside a grouped `Form`, which puts
/// the label in a leading column and the value against the trailing edge. This
/// is that pair. The label never shrinks, so it is never the half that gets
/// cut off; the value takes what is left and truncates, which is what keeps a
/// long full path from pushing its own label out of a 12-rem pane.
fn inspector_row(
    label: impl Into<SharedString>,
    value: impl IntoElement,
    cx: &App,
) -> impl IntoElement {
    h_flex()
        .w_full()
        .gap_3()
        .items_start()
        .justify_between()
        .child(
            div()
                .flex_shrink_0()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(label.into()),
        )
        .child(div().min_w_0().text_xs().truncate().child(value))
}

/// A serif face for the character the inspector draws large.
///
/// Upstream asks AppKit for the system font with `.serif` design, which is
/// *New York* on macOS. GPUI takes a family name rather than a design, so this
/// names the face each platform ships: New York where it exists, Georgia on
/// Windows, DejaVu Serif on the rest. A machine that has none of them falls
/// back to the interface font — which is what this was before.
fn serif_family() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "New York"
    }
    #[cfg(target_os = "windows")]
    {
        "Georgia"
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        "DejaVu Serif"
    }
}

/// A labelled row whose value wraps instead of truncating.
///
/// The inspector's rows are one line each, which is what the File and Count
/// sections want. The code points are a row of chips that has to break when the
/// selection has more scalars than fit — upstream puts them in a
/// `WrappingHStack`, so this is the same shape without the truncation.
fn inspector_wrapping_row(
    label: impl Into<SharedString>,
    value: impl IntoElement,
    cx: &App,
) -> impl IntoElement {
    h_flex()
        .w_full()
        .gap_3()
        .items_start()
        .justify_between()
        .child(
            div()
                .flex_shrink_0()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(label.into()),
        )
        .child(div().min_w_0().text_xs().child(value))
}

/// The File section's *Tags* row.
///
/// Upstream right-aligns a **wrapping** stack of colour dot + name pairs
/// (`WrappingHStack(alignment: .trailing, horizontalSpacing: 7)`), and draws an
/// en dash in the tertiary colour when the file has none. The dot is a filled
/// circle at 82% opacity with a ring of its own colour — or, for a tag with no
/// colour, a hollow circle ringed in the secondary colour.
fn inspector_tags_row(tags: &[fileattrs::FinderTag], cx: &App) -> impl IntoElement {
    let value: gpui_kit::AnyElement = if tags.is_empty() {
        div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child("–")
            .into_any_element()
    } else {
        let mut list = h_flex()
            .flex_wrap()
            .justify_end()
            // Upstream's `horizontalSpacing: 7` and the 4 points between a dot
            // and its name.
            .gap_x(rems(0.4375))
            .gap_y_1();
        for tag in tags {
            let dot = match tag.color.rgb() {
                Some((red, green, blue)) => {
                    let colour = gpui_kit::Rgba {
                        r: red as f32 / 255.,
                        g: green as f32 / 255.,
                        b: blue as f32 / 255.,
                        a: 0.82,
                    };
                    let colour: gpui_kit::Hsla = colour.into();
                    div()
                        .w(px(9.))
                        .h(px(9.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(colour)
                        .border_1()
                        .border_color(colour)
                }
                None => div()
                    .w(px(9.))
                    .h(px(9.))
                    .flex_shrink_0()
                    .rounded_full()
                    .border_1()
                    .border_color(cx.theme().muted_foreground),
            };
            list = list.child(
                h_flex()
                    .items_center()
                    .gap_1()
                    .child(dot)
                    .child(div().text_xs().child(tag.name.clone())),
            );
        }
        list.into_any_element()
    };

    h_flex()
        .w_full()
        .gap_3()
        .items_start()
        .justify_between()
        .child(
            div()
                .flex_shrink_0()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(localization::t("Tags")),
        )
        .child(div().min_w_0().child(value))
}

/// Hand `path` to the platform's file manager, with the file selected.
///
/// Upstream calls `NSWorkspace.activateFileViewerSelecting`, which is the same
/// idea on each of the three systems and a one-line command on each of them
/// too. Failure is ignored: the worst case is that nothing comes to the front.
fn reveal_in_file_manager(path: &Path) {
    let (program, arguments) = if cfg!(target_os = "macos") {
        ("open", vec![std::ffi::OsString::from("-R"), path.into()])
    } else if cfg!(target_os = "windows") {
        (
            "explorer",
            vec![std::ffi::OsString::from(format!(
                "/select,{}",
                path.display()
            ))],
        )
    } else {
        // The desktop environments have no "select this file" switch; opening
        // the containing folder is the closest thing that is not a dependency.
        let folder = path.parent().unwrap_or(path);
        ("xdg-open", vec![folder.into()])
    };
    let _ = std::process::Command::new(program).args(arguments).spawn();
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_status_counts(cx);
        let title = self
            .active_document()
            .map_or_else(|| "SubText".to_string(), |document| document.title());
        window.set_window_title(&title);

        // The page is painted once per region — here for the gaps, and by the
        // editor, the sidebar, the inspector and the tinted status bar for
        // their own areas. When the window is translucent the root draws
        // nothing: painting the page here *and* in the children would
        // composite the same colour twice and leave the desktop at
        // `1 - (1-a)^2` instead of `a`.
        let page = if self.is_translucent() {
            hsla(0., 0., 0., 0.)
        } else {
            cx.theme().background
        };
        let mut root = v_flex()
            .size_full()
            .bg(page)
            .text_color(cx.theme().foreground)
            // Escape dismisses the Inspect Character popover. The capture phase
            // is the only place the workspace can see that key: the popover
            // deliberately does not take focus — upstream's does not either, and
            // a popover that stole the caret would end the edit it is meant to
            // describe — so the editor would otherwise be first in line.
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if let Some(panel) = &this.unicode_input
                    && panel.input.focus_handle(cx).is_focused(window)
                {
                    if event.keystroke.key == "escape" {
                        this.dismiss_unicode_input(window, cx);
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                    return;
                }
                // The completion popup takes the keys a list needs, and lets
                // everything else through: typing another character has to
                // reach the editor, because that is what re-filters the list.
                if this.completion.is_some() {
                    match event.keystroke.key.as_str() {
                        "up" => {
                            this.move_completion(false, cx);
                            window.prevent_default();
                            return;
                        }
                        "down" => {
                            this.move_completion(true, cx);
                            window.prevent_default();
                            return;
                        }
                        "enter" | "tab" => {
                            this.apply_completion(window, cx);
                            window.prevent_default();
                            return;
                        }
                        "escape" => {
                            this.cancel_completion(cx);
                            window.prevent_default();
                            return;
                        }
                        // A horizontal move abandons the list and moves the
                        // caret, which is AppKit's "treat as cancelled"
                        // movement — so the key is *not* taken from the editor.
                        "left" | "right" | "home" | "end" => this.cancel_completion(cx),
                        _ => {}
                    }
                }
                // The customization palette has no dialog to close itself, and
                // it never takes focus — the editor keeps the caret — so this
                // capture phase is the only place Escape and Return reach it.
                // Return is Done because Done is the sheet's default button,
                // which is how AppKit's palette answers the key too.
                if this.toolbar_sheet.is_some()
                    && matches!(event.keystroke.key.as_str(), "escape" | "enter")
                {
                    this.close_toolbar_sheet(cx);
                    window.prevent_default();
                    return;
                }
                if this.inspect_character.is_some() && event.keystroke.key == "escape" {
                    this.inspect_character = None;
                    window.prevent_default();
                    cx.notify();
                }
            }));

        // The window's first row is one strip, not two: upstream's document
        // window is a `fullSizeContentView` with a unified toolbar, so the
        // traffic lights, the document name and the toolbar share a single
        // title bar. `TitleBar` is the same arrangement — it reserves the
        // controls' corner, draws the bar's background and border, and owns
        // dragging and double-click — so the toolbar goes inside it instead of
        // under it. The name is drawn here because the native title is hidden;
        // it is a label, not a field, since renaming belongs to File ▸ Rename.
        // `TitleBar`'s own background is `title_bar` blended a little against
        // `background`; that gradient belongs to a window whose page and chrome
        // are the same colour. CotEditor's are not — the bar is `title_bar`,
        // which `project_theme` resolves to the system's window background
        // (white, 255, measured on the reference) over a page of the theme's
        // own 250 — so the blend is dropped and the token used directly.
        let mut title_bar = TitleBar::new().bg(cx.theme().title_bar).child(
            div()
                .flex_shrink_0()
                .truncate()
                .text_sm()
                // Upstream's window title is set in the system's semibold
                // face (`DocumentWindowController` styles the title text
                // field); the regular weight reads as a label, not a title.
                .font_semibold()
                .child(SharedString::from(title)),
        );
        // With the toolbar hidden the strip is still the window's drag region,
        // which is what upstream's `titleVisibility` window keeps too.
        if self.settings.window.show_toolbar {
            // The bar has to grow for a caption under each glyph. AppKit does
            // the same thing: `NSToolbar` with `displayMode = .iconAndLabel`
            // is taller than the icon-only bar, and the window's content view
            // starts below whichever one is showing.
            title_bar = title_bar.h(rems(
                self.settings.window.toolbar_display_mode.title_bar_height(),
            ));
            title_bar = title_bar.child(self.render_toolbar(window, cx));
        }
        root = root.child(title_bar);

        if self.settings.window.show_tab_bar && self.documents.len() > 1 {
            root = root.child(self.render_tab_bar(cx));
        }

        let editor_area = self.render_editor_area(cx);

        // The middle row is a split group, not three fixed-width columns:
        // upstream's `WindowContentViewController` is an `NSSplitViewController`
        // whose sidebar and inspector items are both draggable and whose split
        // view autosaves its position, and a sidebar the user cannot widen is a
        // sidebar that cannot show a long file name. The widths come from the
        // settings and go back there when a drag ends, which is what the
        // autosave name does upstream.
        //
        // The group's element id carries which panes are showing. `ResizableState`
        // keys its sizes by group id *and panel position*, so a single id for all
        // four configurations would hand the sidebar's width to whatever pane
        // moved into slot 0 when the sidebar is hidden — the editor would come
        // back at fifteen rem. One id per configuration gives each its own sizes,
        // and each starts from the widths in the settings.
        let sidebar = self.settings.window.show_sidebar;
        let inspector = self.settings.window.show_inspector;
        // `resizable_panel().size()` takes `impl Into<Pixels>`, not a `Length`,
        // so the design scale is applied by hand here the way `Dialog::w` does.
        // Recomputing each frame is what keeps a dragged width honest when the
        // interface scale changes.
        let rem = window.rem_size().as_f32();
        let mut panels = Vec::new();
        if sidebar {
            panels.push(
                resizable_panel()
                    .size(px(self.settings.window.sidebar_width * rem))
                    .size_range(px(SIDEBAR_MIN_WIDTH * rem)..px(SIDEBAR_MAX_WIDTH * rem))
                    // Fixed rather than growing: the document takes the surplus
                    // when the window widens, which is what upstream's sidebar
                    // item does and what keeps the reading column the widest
                    // thing on screen.
                    .flex_none()
                    .child(self.render_sidebar(cx)),
            );
        }
        // The content column is the editor *and* the status bar: upstream hangs
        // the bar off the content split item as a bottom-aligned accessory, so
        // it spans the document and stops at the sidebar's edge, while the
        // sidebar and the inspector run the full height of the window. A bar
        // across the whole window would put it under them too, which is what
        // this used to do.
        // The advanced counter's capsule floats over the text, which is where
        // upstream puts it — a `DraggableHostingView` pinned to the top-right
        // of the editor, over the text rather than beside it. `relative()` is
        // what makes the `absolute()` capsule inside it measure against this
        // column rather than against the window.
        //
        // The panel's own root is a *row* flex (`flex().flex_grow_1().size_full()`),
        // so its child has to be told to take the width. Without `w_full` a
        // column shrink-wraps to the widest thing inside it — the status bar's
        // run of counters and pickers — and the bar, the navigation bar and the
        // current-line highlight all stop at that width instead of reaching the
        // inspector's edge.
        let count_capsule = self.render_count_capsule(window.rem_size(), cx);
        panels.push(
            resizable_panel().child(
                v_flex()
                    .relative()
                    .w_full()
                    .min_w_0()
                    .h_full()
                    .min_h_0()
                    .child(editor_area)
                    .when(self.settings.window.show_status_bar, |this| {
                        this.child(self.render_status_bar(cx))
                    })
                    .children(count_capsule),
            ),
        );
        if inspector {
            panels.push(
                resizable_panel()
                    .size(px(self.settings.window.inspector_width * rem))
                    .size_range(px(INSPECTOR_MIN_WIDTH * rem)..px(INSPECTOR_MAX_WIDTH * rem))
                    .flex_none()
                    .child(self.render_inspector(window, cx)),
            );
        }

        let group = h_resizable(middle_group_id(sidebar, inspector))
            .children(panels)
            .on_resize({
                let workspace = cx.entity().downgrade();
                move |state, _, cx| {
                    // Read the resolved widths and release the borrow before
                    // touching the workspace: `sizes()` hands back a slice of
                    // the state we are about to notify through.
                    //
                    // Rem comes from the theme's base font, which is what the
                    // Component Root hands the window as its rem size; an effect
                    // has no window to ask.
                    let rem = cx.theme().font_size.as_f32();
                    let (sidebar_width, inspector_width) = {
                        let state = state.read(cx);
                        let sizes = state.sizes();
                        (
                            sizes.first().map(|size| size.as_f32() / rem),
                            sizes.last().map(|size| size.as_f32() / rem),
                        )
                    };
                    workspace
                        .update(cx, |workspace, _| {
                            // `sizes()` is positional, so the first entry is the
                            // sidebar only when the sidebar is showing and the
                            // last is the inspector only when it is. Writing a
                            // width for a hidden pane would be writing the
                            // editor's.
                            //
                            // Clamped on the way in as well as by the panel's
                            // own range: the value is about to become a file on
                            // disk, and a hand-edited one must not come back as
                            // a sidebar wider than the window.
                            let window = &mut workspace.settings.window;
                            if let Some(width) = sidebar.then_some(sidebar_width).flatten() {
                                window.sidebar_width =
                                    width.clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
                            }
                            if let Some(width) = inspector.then_some(inspector_width).flatten() {
                                window.inspector_width =
                                    width.clamp(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH);
                            }
                            let _ = workspace.settings.save();
                        })
                        .ok();
                }
            });

        // The group fills the row it is given; the wrapper is what asks for the
        // remaining height, because `ResizablePanelGroup` is not `Styled` and so
        // cannot take `flex_1()` itself.
        root = root.child(div().flex_1().min_h_0().child(group));

        // No navigation bar and no status bar here: upstream puts the status bar
        // inside the content column (above) and the navigation bar inside each
        // editor pane (`render_editor_area`). A bar at this level would span the
        // sidebar and the inspector as well, which neither of upstream's does.
        //
        // The Inspect Character popover is the last child, so it is laid out
        // after everything it points at and painted over it. Upstream's is
        // `.semitransient`: the first click outside dismisses it, and that
        // click does not reach what is underneath. The full-size element behind
        // the popover is that dismissal.
        // The completion popup, on the same layer and for the same reason: it
        // is anchored to a rectangle in the editor and has to be painted over
        // it. It is added first so the Inspect Character popover, if both were
        // somehow up, would be the one on top.
        if let Some(completion) = self.render_completion(window.rem_size(), cx) {
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    // A click anywhere else dismisses it, as a popup's overlay
                    // does. The list itself is a later child, so it is on top.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.cancel_completion(cx)),
                    )
                    .child(completion),
            );
        }

        if let Some(panel) = self.render_unicode_input(window, cx) {
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .child(div().absolute().inset_0().occlude().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| this.dismiss_unicode_input(window, cx)),
                    ))
                    .child(panel),
            );
        }

        if let Some(popover) = self.render_inspect_character(window.rem_size(), cx) {
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .child(div().absolute().inset_0().occlude().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.inspect_character = None;
                            cx.notify();
                        }),
                    ))
                    .child(popover),
            );
        }

        // The Customize Toolbar palette, drawn over the window instead of in a
        // `Dialog`. Upstream's palette is a sheet pinned under the title bar, and
        // the *real* toolbar stays a drop target while it is open — that is the
        // whole gesture, drag a tile from the sheet into the toolbar. A `Dialog`
        // here occludes the entire window (gpui-component's dialog layer has no
        // switch to turn that off), so the toolbar underneath could never receive
        // a drop. An in-tree absolute overlay occludes only its own panel and
        // leaves everything above it live.
        //
        // Padding is the sheet's own content margin, measured off the capture:
        // 29 points on each side for the captions, the preview strip and the
        // footer. The 524-point tile block is not inset by it — the block is
        // centred in the 558-point content area, so it keeps the absolute
        // position it had when the padding was 16. Vertically the top is 16
        // points and the bottom 20: the capture's card runs 10 points longer
        // than ours did for the same content. See `PALETTE_WIDTH`.
        //
        // No border. AppKit's sheet is defined by its shadow alone: sampled
        // across the reference capture, the surround runs 250 and ramps down
        // through 238 to a single 209 edge pixel before the 251 sheet begins —
        // there is no repeated hairline, and the darkest value belongs to the
        // shadow. `border_1()` drew a crisp neutral-200 (223) line on all four
        // sides instead, which read as a framed panel rather than a sheet.
        // `shadow_lg()` already produces the ramp on its own, so the edge is
        // left to it.
        //
        // The fill is `sheet_fill`, not `popover` or `background`. The first
        // tried was `popover` — white in light mode — which made the sheet the
        // same tone as the window chrome above it and five levels *lighter*
        // than the editor page it covers. The second, `background`, is whatever
        // a `.cottheme` sets its paper to, so a sheet filled with it sat on its
        // own shadow with no step at all. A fresh capture of the reference put
        // the sheet at 240-242 against a 251 page, i.e. darker; `muted` is the
        // token that keeps that ordering (and reverses it in dark mode, where
        // a floating surface is the lighter one). `sheet_fill` carries the
        // reasoning; the strip below derives its two steps from it.
        if let Some(sheet) = &self.toolbar_sheet {
            let top = if self.settings.window.show_toolbar {
                rems(self.settings.window.toolbar_display_mode.title_bar_height())
            } else {
                rems(0.)
            };
            // The palette is about 640 points tall: five rows of tiles, the
            // default-set strip and the footer. The overlay hangs from the
            // title bar, so in a short window the footer — and with it *Done*,
            // the only way out besides Escape — ended up below the viewport,
            // painted nowhere and clickable nowhere. Cap the card to what the
            // window can show and let the sheet scroll inside it; the footer
            // then sits at the bottom of the scroll rather than at a negative
            // y. The sheet is capped rather than the window grown because the
            // window's size is the user's, and AppKit's own customization
            // palette likewise scrolls instead of refusing to open.
            let rem = window.rem_size();
            let visible = window.viewport_size().height - top.to_pixels(rem) - rem;
            root = root.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .top(top)
                    .flex()
                    .justify_center()
                    .child(
                        v_flex()
                            .w(window.rem_size() * PALETTE_WIDTH)
                            .max_h(visible)
                            .px(rems(1.8125))
                            .pt(rems(1.))
                            .pb(rems(1.25))
                            .rounded_lg()
                            .shadow_lg()
                            .bg(sheet_fill(cx))
                            .occlude()
                            // Top padding plus bottom padding, so the card
                            // never touches the window edge it is measured
                            // against.
                            .child(
                                div()
                                    .id("toolbar-sheet-scroll")
                                    .max_h(visible - rem * 2.25)
                                    .overflow_y_scroll()
                                    .child(sheet.clone()),
                            ),
                    ),
            );
        }

        root
    }
}

impl Workspace {
    pub fn themes(&self) -> &ThemeManager {
        &self.themes
    }

    pub fn syntaxes(&self) -> &SyntaxManager {
        &self.syntaxes
    }

    pub fn document_count(&self) -> usize {
        self.documents.len()
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    /// The workspace handle, for views that need to talk back to it.
    pub fn weak(cx: &Context<Self>) -> WeakEntity<Self> {
        cx.entity().downgrade()
    }

    /// The folder the active document lives in.
    ///
    /// CotEditor's Folder Find searches the document's folder because a folder
    /// opened as a document *is* the document. SubText has no directory
    /// documents, so the folder of the file on screen is the same answer for
    /// every document that has one — and an unsaved document has none.
    pub fn active_directory(&self) -> Option<PathBuf> {
        self.active_document()?
            .document
            .path()
            .and_then(|path| path.parent())
            .map(PathBuf::from)
    }

    /// Open a file and put the caret on `range` in it.
    ///
    /// Used by Folder Find: clicking a match opens its file and selects the
    /// hit, so the result list doubles as a jump list. The selection is only
    /// moved when the file actually became the active document — a result in a
    /// file that cannot be opened leaves the current document alone.
    pub fn open_and_select(
        &mut self,
        path: PathBuf,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_path(path.clone(), window, cx);
        let arrived = self
            .active_document()
            .is_some_and(|document| document.document.path() == Some(path.as_path()));
        if arrived {
            self.set_selection(range.clone(), cx);
            // Upstream's folder find flashes the hit it jumped to, the same
            // mark a find step leaves.
            self.flash_find_indicator(range, cx);
        }
    }
}

/// Turn the filtered tree into the items the `Tree` component renders.
///
/// The tree keeps its expansion state in the items themselves, and the
/// workspace mirrors it from the `Expanded` / `Collapsed` events. A rebuild
/// therefore has to hand the state back with the items, or replacing them would
/// close the whole outline every time a keystroke lands.
fn outline_items(nodes: &[FilteredNode], expanded: &HashSet<String>) -> Vec<TreeItem> {
    nodes
        .iter()
        .map(|node| outline_item(node, expanded))
        .collect()
}

fn outline_item(node: &FilteredNode, expanded: &HashSet<String>) -> TreeItem {
    // A separator carries its id like any other row, so it can be scrolled to
    // and reasoned about by id; its label is empty because it is drawn as a
    // hairline rather than as text.
    TreeItem::new(node.entry.id.clone(), node.entry.title.clone())
        .children(
            node.children
                .iter()
                .map(|child| outline_item(child, expanded)),
        )
        .expanded(expanded.contains(&node.entry.id))
}

/// An `Rgba` as the eight-bit channels an RTF colour table takes.
fn rgb_of_rgba(rgba: gpui_kit::Rgba) -> subtext_core::richtext::Rgb {
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    subtext_core::richtext::Rgb {
        red: channel(rgba.r),
        green: channel(rgba.g),
        blue: channel(rgba.b),
    }
}

/// The same for a `.cottheme` colour, which is already eight-bit.
fn rgb_of_theme(color: subtext_theme::Rgba) -> subtext_core::richtext::Rgb {
    subtext_core::richtext::Rgb {
        red: color.r,
        green: color.g,
        blue: color.b,
    }
}

/// The same for a colour the highlighter hands out, which is an `Hsla`.
fn rgb_of(color: gpui_kit::Hsla) -> subtext_core::richtext::Rgb {
    rgb_of_rgba(color.to_rgb())
}

/// Put styled text on the pasteboard, falling back to plain text.
///
/// `Ok(true)` means the RTF flavour was written. `Ok(false)` means this platform
/// has no way to write one and `plain` went to the clipboard instead — the
/// caller says so, because silently copying less than asked is the kind of quiet
/// difference this project writes gaps about.
///
/// The RTF goes through `osascript` because GPUI's `ClipboardEntry` has three
/// variants — string, image, file paths — and styled text is none of them.
/// `StandardAdditions`' `set the clipboard to` is the only call that writes a
/// pasteboard type the framework does not model, and it needs no automation
/// permission of its own.
fn put_rich_text_on_the_pasteboard(rtf: &str, plain: &str, cx: &mut App) -> std::io::Result<bool> {
    // Only the macOS writer reads `rtf`; everywhere else the parameter is
    // there for the callers to keep passing their one argument list.
    #[cfg(not(target_os = "macos"))]
    let _ = rtf;
    #[cfg(target_os = "macos")]
    {
        let path = std::env::temp_dir().join(format!("subtext-{}.rtf", std::process::id()));
        std::fs::write(&path, rtf)?;
        // `«class RTF »` is the four-character code with a trailing space; the
        // path sits inside a quoted literal, which is enough because a
        // temporary directory does not contain a double quote.
        // A record, not a bare value: that is what makes StandardAdditions
        // write the plain-text flavours alongside the RTF. Upstream gets the
        // same set because it writes an `NSAttributedString`; without it,
        // pasting into a target that only takes text would find nothing.
        let script = format!(
            "set the clipboard to {{«class RTF »:(read (POSIX file \"{}\") as «class RTF »), \
             string:\"{}\"}}",
            path.display(),
            crate::applescript::escape(plain)
        );
        let written = matches!(
            std::process::Command::new("osascript")
                .arg("-e")
                .arg(&script)
                .status(),
            Ok(status) if status.success()
        );
        let _ = std::fs::remove_file(&path);
        if written {
            return Ok(true);
        }
    }
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(plain.to_string()));
    Ok(false)
}

/// The smallest a document window may be made.
///
/// CotEditor's document windows open at 720 × 480 and the storyboard enforces
/// that as their minimum; every window SubText opens for a document uses the
/// same floor. A function rather than a `const` because `gpui_kit::size` is
/// not a `const fn`.
/// Whether opening a file should make a new window instead of a tab, per the
/// Window pane's *Open documents in tabs* option: only *Never* (Manual) does,
/// and only when the current window already holds a document.
fn should_open_in_new_window(tabbing: WindowTabbing, has_documents: bool) -> bool {
    tabbing == WindowTabbing::Manual && has_documents
}

pub(crate) fn document_window_min_size() -> gpui_kit::Size<gpui_kit::Pixels> {
    gpui_kit::size(px(720.), px(480.))
}

/// Give an opened window its size.
///
/// CotEditor does this in two layers as it creates a document window: AppKit
/// restores the frame autosaved under "Document", and then `windowWidth` /
/// `windowHeight` from the Window pane override one dimension each. A pane
/// field that says "Auto" — and upstream counts any value ≤ 0 as Auto, not
/// only an empty one — leaves that dimension as the autosaved frame had it.
/// GPUI opens a window at a platform-chosen size and then offers
/// [`Window::resize`], so both layers are applied to the opened window here.
///
/// A size below [`document_window_min_size`] is raised to it, because `resize`
/// goes straight to the platform and not every platform re-applies the minimum
/// itself.
pub(crate) fn resize_window_to_saved_size(
    window: &mut Window,
    options: &crate::settings::WindowOptions,
    last_size: Option<[f32; 2]>,
) {
    let current = window.viewport_size();
    let minimum = document_window_min_size();
    // The remembered size is the content size, which is what `resize` takes,
    // so it can be used as-is; a dimension the file cannot vouch for falls
    // back to the size the window manager chose.
    let remembered = last_size.unwrap_or([0., 0.]);
    let base_width = if remembered[0] > 0. {
        px(remembered[0])
    } else {
        current.width
    };
    let base_height = if remembered[1] > 0. {
        px(remembered[1])
    } else {
        current.height
    };
    let width = options
        .window_width
        .filter(|width| *width > 0.)
        .map_or(base_width, |width| px(width as f32))
        .max(minimum.width);
    let height = options
        .window_height
        .filter(|height| *height > 0.)
        .map_or(base_height, |height| px(height as f32))
        .max(minimum.height);
    if width != current.width || height != current.height {
        window.resize(gpui_kit::size(width, height));
    }
}

/// Load every `.cotsyntax` bundle the resource directory offers.
///
/// A user's own bundle with the same name wins, so a customised `Rust.cotsyntax`
/// in the support directory overrides the shipped one without a rebuild —
/// the same override contract CotEditor has.
pub fn load_syntaxes(resources: Option<&crate::resources::Resources>) -> SyntaxManager {
    let mut all: Vec<Syntax> = Vec::new();
    if let Some(resources) = resources
        && let Ok(manager) = SyntaxManager::load_from_directory(resources.syntaxes())
    {
        all.extend(manager.all().iter().cloned());
    }
    let user = crate::resources::user_syntax_directory();
    if user.is_dir()
        && let Ok(manager) = SyntaxManager::load_from_directory(&user)
    {
        all.extend(manager.all().iter().cloned());
    }
    if all.is_empty() {
        all.push(Syntax::plain_text());
    }
    SyntaxManager::from_syntaxes(all)
}

/// Load every `.cottheme` the resource directory offers, falling back to the
/// two built-in palettes.
pub fn load_themes(resources: Option<&crate::resources::Resources>) -> ThemeManager {
    let mut themes: Vec<Theme> = Vec::new();
    if let Some(resources) = resources
        && let Ok(manager) = ThemeManager::load_from_directory(resources.themes())
    {
        themes.extend(manager.all().iter().cloned());
    }
    let user = crate::resources::user_theme_directory();
    if user.is_dir()
        && let Ok(manager) = ThemeManager::load_from_directory(&user)
    {
        for theme in manager.all() {
            themes.retain(|existing| existing.name != theme.name);
            themes.push(theme.clone());
        }
    }
    if themes.is_empty() {
        return ThemeManager::builtin();
    }
    ThemeManager::from_themes(themes)
}

/// Which pane takes the focus once `closing` is removed from a split of
/// `count` panes.
///
/// CotEditor's rule, from `closeSplitTextView`: the pane *before* the one that
/// closed, or the last pane when the first one closed. The answer indexes the
/// panes that are left, which is what makes the two cases asymmetric — closing
/// the first pane of four hands the focus to the fourth, which slides down to
/// third place.
///
/// `count` is the pane count *before* the removal, so it must be at least 2;
/// anything less keeps the single pane there is.
fn successor_pane(closing: usize, count: usize) -> usize {
    if count < 2 {
        return 0;
    }
    if closing == 0 { count - 2 } else { closing - 1 }
}

/// The pane the focus moves to when cycling a split of `count` panes.
///
/// CotEditor's `focusNextSplitEditor` wraps in both directions, so ⇧⌃` from the
/// first pane lands on the last.
fn cycled_pane(current: usize, count: usize, forward: bool) -> usize {
    if count == 0 {
        return 0;
    }
    if forward {
        (current + 1) % count
    } else {
        (current + count - 1) % count
    }
}

/// Open every panel once, in order, and quit.
///
/// A manual smoke for the surfaces that no unit test can reach: a panic in a
/// sheet, a settings pane or an inspector would otherwise only show up when a
/// user clicks it. `SUBTEXT_PANEL_SWEEP=1` runs it at launch (debug builds
/// only); the log line per panel is the evidence, and the exit status is the
/// gate.
///
/// ```text
/// SUBTEXT_PANEL_SWEEP=1 HOME=/tmp/smoke ./target/debug/subtext a.txt
/// ```
impl Workspace {
    #[cfg(debug_assertions)]
    pub fn panel_sweep(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            for step in 0..24u32 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(250))
                    .await;
                let done = this.update_in(cx, |workspace, window, cx| {
                    workspace.open_panel(step, window, cx);
                    eprintln!("panel sweep: step {step} ok");
                    window.close_dialog(cx);
                });
                if done.is_err() {
                    eprintln!("panel sweep: step {step} FAILED — the workspace is gone");
                    let _ = this.update_in(cx, |_, _, cx| cx.quit());
                    return;
                }
            }
            eprintln!("panel sweep: 24 of 24 opened");
            let _ = this.update_in(cx, |_, _, cx| cx.quit());
        })
        .detach();
    }

    /// Open one of the sweep's panels and stay there.
    ///
    /// The sweep answers "does it crash"; this answers "does it look right",
    /// which needs the window on screen long enough to be photographed.
    ///
    /// ```text
    /// SUBTEXT_PANEL_PEEK=8 HOME=/tmp/peek ./target/debug/subtext a.txt
    /// ```
    #[cfg(debug_assertions)]
    pub fn panel_peek(&mut self, step: u32, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(400))
                .await;
            let _ = this.update_in(cx, |workspace, window, cx| {
                workspace.open_panel(step, window, cx);
                eprintln!("panel peek: step {step} open");
            });
        })
        .detach();
    }

    /// Open panel number `step`. Shared by the sweep and the peek.
    #[cfg(debug_assertions)]
    fn open_panel(&mut self, step: u32, window: &mut Window, cx: &mut Context<Self>) {
        match step {
            0 => self.surround_sheet(window, cx),
            1 => self.color_code_dialog(window, cx),
            2 => self.multiple_replace_dialog(window, cx),
            3 => self.show_inspector(InspectorPane::Warnings, cx),
            4 => self.show_inspector(InspectorPane::Document, cx),
            5 => self.show_inspector(InspectorPane::Outline, cx),
            6 => self.show_find(true, window, cx),
            7..=15 => {
                let pane = match step - 7 {
                    0 => SettingsPane::General,
                    1 => SettingsPane::Appearance,
                    2 => SettingsPane::Window,
                    3 => SettingsPane::Edit,
                    4 => SettingsPane::Mode,
                    5 => SettingsPane::Format,
                    6 => SettingsPane::Snippets,
                    7 => SettingsPane::Shortcuts,
                    _ => SettingsPane::Integration,
                };
                self.show_settings_pane(pane, cx);
            }
            16 => self.show_about(cx),
            17 => self.show_console(cx),
            18 => {
                self.settings.window.show_sidebar = true;
                self.settings.sidebar_pane = SidebarPane::FolderFind;
                cx.notify();
            }
            19 => {
                // Show it too, not just select it: the sweep runs step 18 first
                // so it could assume the sidebar was open, but `panel_peek`
                // opens one step on its own and showed nothing.
                self.settings.window.show_sidebar = true;
                self.settings.sidebar_pane = SidebarPane::FileBrowser;
                cx.notify();
            }
            // Not a panel, but a whole document the command builds.
            20 => self.create_bug_report(window, cx),
            // The floating command bar — a panel over this window. It is the
            // one step whose pass says the least: the panel is a floating
            // `NSPanel`, and one of those stays off screen while the app is
            // inactive, so this sweep can only prove it was built without
            // panicking. Photographing it needs the app in front — see
            // `docs/PLAN.md` §22.23.
            21 => self.show_quick_actions(window, cx),
            // The toolbar customization palette: a dialog over this window,
            // like the other sheets.
            22 => self.customize_toolbar(window, cx),
            // The Donation panel, which is a window of its own.
            23 => self.show_donation(cx),
            _ => {}
        }
    }
}

/// The height of one toolbar item's capsule, in points.
///
/// Every measurement in this block comes from a 2× capture of CotEditor's
/// window: an item is a 37-point capsule that sits 7.5 points below the top of
/// the window, which is what makes the icon-only strip 52 points tall. It is
/// the same number as an AppKit `.toolbar` bezel and the same number the
/// caption band is measured against, so the three move together.
const TOOLBAR_ITEM_HEIGHT: f32 = 37.;

/// The corner radius that turns the capsule into a circle or a pill: exactly
/// half its height, which is what AppKit's `NSBezelStyleToolbar` draws.
const TOOLBAR_ITEM_RADIUS: f32 = TOOLBAR_ITEM_HEIGHT / 2.;

/// The distance from the top of the window to the top of an item's capsule.
const TOOLBAR_TOP_INSET: f32 = 7.5;

/// The glyph size inside a capsule, in points. Upstream's toolbar items draw
/// their SF Symbol at the same size the system uses for a toolbar image; a
/// `Button`'s own `.icon()` cannot be used here because it derives the glyph
/// from the button's *height* — 0.75 of it — which at 37 points would be a
/// 27.75-point glyph, far too large.
const TOOLBAR_GLYPH_SIZE: f32 = 16.;

/// The width of a glyph-only capsule: square, so it is a circle.
const TOOLBAR_ICON_WIDTH: f32 = TOOLBAR_ITEM_HEIGHT;

/// The distance between two adjacent toolbar items, and the one between a
/// capsule and the caption under it.
///
/// The item gap is AppKit's toolbar-item spacing in the reference, which draws
/// 13 pixels of paper between two capsules' fills at 2×. The fills are the
/// capsule minus a half point of antialiasing at each edge, so the boxes sit 6
/// points apart; 7 drew 15 pixels and pushed every item a point right of the
/// reference's. The caption gap is the remainder of the 4.5 points between the
/// bottom of the capsule and the top of the label's ink: the label's line box
/// already leaves 4 points above the ink, so the box itself starts half a point
/// down.
const TOOLBAR_ITEM_GAP: f32 = 6.;
const TOOLBAR_CAPTION_GAP: f32 = 0.5;

/// The bar's trailing inset, in rem — 13 points at the default rem size.
///
/// It is the distance from the last item's box to the window's edge, and it is
/// also what the inspector half of the bar subtracts from its own width: the
/// tail is laid out from the divider to the edge, so a row that spans
/// `inspector width − trailing inset` and is pinned to the right puts the
/// tracking separator exactly on the divider between content and inspector.
///
/// The reference window's toggle capsule ends 13.5 points from the edge at 2×,
/// i.e. its layout box ends at 13. Ours drew at 12.5 with a 12-point inset, so
/// the box is 13 and the antialiased drawn edge lands on the reference's pixel.
const TOOLBAR_TRAILING_PADDING_REMS: f32 = 0.8125;

/// AppKit draws a toolbar label at 11 points, not at the 12 `text_xs` uses.
const TOOLBAR_CAPTION_SIZE: f32 = 11.;

/// How much of the bar's white a caption's ink covers.
///
/// AppKit sets a toolbar label in the system's secondary label colour, not in
/// the document theme's text colour. A controlled probe — three bordered items
/// with the captions 缩进, 注释 and Find, all enabled and in the active window —
/// read every caption at 125 against the bar's 255, i.e. 51 % of black whatever
/// the script. Black at 0.51 over white renders exactly that, and the live
/// toolbar measures 125 too, so this value is both derived and confirmed.
const TOOLBAR_CAPTION_INK: f32 = 0.51;

/// How much of the bar's white a disabled item's picture and caption cover.
///
/// AppKit leaves the bezel alone when an item is unavailable: a probe showing
/// the same bordered item enabled and disabled side by side — captured by
/// window id, then measured per pixel — read the capsule's fill and its
/// hairline identical in both states, and so did a group's capsule. What drops
/// is the ink inside it: the picture went from black to 182–185 over the
/// capsule's 250, and the caption from 125 to 197 over the bar's 255 — 27 % and
/// 23 % of black. The value below splits the two, which is well inside a
/// rendering step at 2×.
const TOOLBAR_DISABLED_INK: f32 = 0.25;

/// The alpha of the inspector tracking separator's outline.
///
/// The outline exists only while the toolbar is being customized, and only
/// there does the reference draw it. Its stroke measures RGB 197; black at
/// this alpha over the bar's white is 197, which is how the value was
/// calibrated (0.19 rendered 210 and 0.23 rendered 200).
const TOOLBAR_TRACKING_STROKE: f32 = 0.226;

/// The horizontal padding of a capsule whose picture is a word rather than a
/// glyph. Half the difference between the 43-point `textformat` item and its
/// 28-point picture.
const TOOLBAR_PICTURE_PADDING: f32 = 7.5;

/// The size of the stacked up/down chevron in the syntax pop-up.
const TOOLBAR_POPUP_CHEVRON_SIZE: f32 = 12.;

/// The font size the syntax pop-up's title is set at.
///
/// An `NSPopUpButton` titles itself at the system font size — 13 points — not
/// at the 14 a `Button`'s `.small()` resolves to. Measured off the active
/// reference window at 2×: the pop-up is 283 pixels (141.5 points) wide and
/// its "Markdown" title inks 121 pixels, which is 13 points and not 14.
const TOOLBAR_POPUP_TEXT_SIZE: f32 = 13.;

/// Everything the syntax pop-up spends besides its widest name.
///
/// The reference pop-up is 141.5 points wide while its widest item,
/// "reStructuredText" set at 13 points, is about 101 — so 40.5 points go to
/// the two 12-point end paddings, the two one-point borders, the gap and the
/// 12-point stacked chevron between them. `NSPopUpButton` reports the widest
/// item as its intrinsic width, which is exactly what this reproduces: the
/// control keeps one width while the document's syntax changes.
const TOOLBAR_POPUP_CHROME: f32 = 40.5;

/// The width of one half of a split item — the tab-style item's action half and
/// its menu half — and of a segment's pill, which is inset inside a wider cell.
const TOOLBAR_SPLIT_ACTION_WIDTH: f32 = 38.;
const TOOLBAR_SPLIT_MENU_WIDTH: f32 = 26.;

/// The chevron in a split item's menu half. Smaller than a toolbar glyph
/// because it marks the half rather than standing for the command.
const TOOLBAR_CARET_SIZE: f32 = 14.;

/// One half of a group is a 28-point stadium inset inside its cell.
///
/// The two kinds of group differ by a point: AppKit draws a momentary half 32
/// points across and a `selectOne` half 33, on the same 2.5-point margin either
/// side. With the capsule's one-point border that makes a 76-point capsule for
/// a momentary pair and 78 for a `selectOne` one, which is what Accessibility
/// reports for both apps and what a 2× capture draws (152 vs 156 pixels). The
/// chosen pill of a `selectOne` pair covers 66 pixels — 33 points — sampled at
/// the capsule's centre row so the rounded ends cannot narrow the run; the same
/// row of a momentary pair has no pill, only the two glyphs.
const TOOLBAR_SEGMENT_WIDTH: f32 = 32.;
const TOOLBAR_SELECT_SEGMENT_WIDTH: f32 = 33.;
const TOOLBAR_SEGMENT_HEIGHT: f32 = 28.;
const TOOLBAR_SEGMENT_INSET: f32 = 2.5;

/// The hairline AppKit draws between the halves of a group while neither is
/// chosen: 1 × 20 points, centred, at a fifth of the way from the fill to the
/// ink. A chosen half is a pill that covers the seam, so the line is drawn only
/// for pairs that have no selection.
const TOOLBAR_SEGMENT_DIVIDER_WIDTH: f32 = 1.;
const TOOLBAR_SEGMENT_DIVIDER_HEIGHT: f32 = 20.;
const TOOLBAR_SEGMENT_DIVIDER: f32 = 0.22;

/// How much of the way from the bar's colour to the ink each toolbar fill goes.
///
/// These are not theme tokens: AppKit's bezel is drawn from the ink with alpha,
/// so it lands on the same grey in every appearance. Measured off the *active*
/// reference window at 2× — the whole strip dims in a non-key window, which is
/// what made an earlier pass read these a step dark: the bar is 255, the
/// capsule fill 249 and its hairline 220. Over white that is 6/255 and 35/255.
/// A chosen half over the capsule reads a further 8% toward the ink, and a
/// half under the pointer about 10% off the bar.
const TOOLBAR_BEZEL_FILL: f32 = 0.024;
const TOOLBAR_BEZEL_EDGE: f32 = 0.137;
const TOOLBAR_BEZEL_HOVER: f32 = 0.10;
const TOOLBAR_SEGMENT_FILL: f32 = 0.08;
const TOOLBAR_SEGMENT_HOVER: f32 = 0.05;

/// The ink AppKit paints window chrome with.
///
/// An `NSToolbarItem`'s image, a group's segment glyphs and the syntax pop-up's
/// title are all tinted with `NSColor.labelColor` — the system's dynamic
/// black/white — not with the document theme's text colour. Measured on the
/// active reference window at 2×, every toolbar glyph and the pop-up title ink
/// pure black (0), while Anura's `#2b2b2b`, which is what the `.cottheme` gives
/// the *page*, would ink 43. The same rule covers the badge and text the
/// navigation bar adds above the editor.
fn toolbar_ink(cx: &App) -> Hsla {
    if cx.theme().is_dark() {
        Hsla::white()
    } else {
        Hsla::black()
    }
}

/// The capsule every toolbar item is drawn in.
///
/// CotEditor's toolbar is the AppKit `.toolbar` bezel: a fill a twentieth of
/// the way from the bar's colour to the ink, a half-point hairline a sixth of
/// the way, and a fully rounded corner — a circle for an icon item, a pill for
/// one that carries text. AppKit draws that hairline inside the frame's edge:
/// captured at 2×, the reference bezel is one device pixel (`217`) between the
/// bar (`255`) and the fill (`242`), where a full point would cover two. The
/// kit's `outline()` bezel is white with its own
/// hover that measures the same as this fill, so hover on it is invisible;
/// the fill and the hover are painted here instead, through a custom variant,
/// because a caller's `.hover()` on a `Button` collides with the one the
/// button installs itself (`elements/div.rs`'s `hover` asserts it is unset).
fn toolbar_bezel(id: &'static str, ink: Hsla, cx: &App) -> Button {
    Button::new(id)
        .custom(
            ButtonCustomVariant::new(cx)
                // Only reached where the caller's own `.bg()` is not: the
                // hover and pressed fills, and the hairline's colour in those
                // states, which the button repaints from `color`.
                .color(ink.opacity(TOOLBAR_BEZEL_EDGE))
                .hover(ink.opacity(TOOLBAR_BEZEL_HOVER))
                .active(ink.opacity(TOOLBAR_SEGMENT_FILL))
                .foreground(ink),
        )
        .small()
        .h(px(TOOLBAR_ITEM_HEIGHT))
        .rounded(px(TOOLBAR_ITEM_RADIUS))
        .bg(ink.opacity(TOOLBAR_BEZEL_FILL))
        .border(px(0.5))
        .border_color(ink.opacity(TOOLBAR_BEZEL_EDGE))
}

/// One capsule around both halves of an `NSToolbarItemGroup`.
///
/// The capsule is 37 points tall — a half-point hairline around a 36-point
/// interior. Its width comes from the halves and their [`ToolbarGroupKind`]
/// cells; the chosen half is drawn as a stadium inside the capsule rather than
/// as a tall button filling it. The half-point padding below restores the
/// point of inset the hairline used to take up, so every group keeps the
/// width AppKit reports (76 points for a pair of icon cells, 78 for one with a
/// selected pill).
fn toolbar_group(
    id: &'static str,
    ink: Hsla,
    kind: ToolbarGroupKind,
    first: Button,
    second: Button,
) -> gpui_kit::Stateful<Div> {
    let mut group = h_flex()
        .id(id)
        .flex_none()
        .h(px(TOOLBAR_ITEM_HEIGHT))
        .items_center()
        .px(px(0.5))
        .rounded(px(TOOLBAR_ITEM_RADIUS))
        .bg(ink.opacity(TOOLBAR_BEZEL_FILL))
        .border(px(0.5))
        .border_color(ink.opacity(TOOLBAR_BEZEL_EDGE))
        .child(first);
    if kind.draws_divider() {
        group = group.child(
            div()
                .flex_none()
                .w(px(TOOLBAR_SEGMENT_DIVIDER_WIDTH))
                .h(px(TOOLBAR_SEGMENT_DIVIDER_HEIGHT))
                .mx(px(-TOOLBAR_SEGMENT_DIVIDER_WIDTH / 2.))
                .bg(ink.opacity(TOOLBAR_SEGMENT_DIVIDER)),
        );
    }
    group.child(second)
}

/// How an `NSToolbarItemGroup` chooses among its halves.
///
/// This is AppKit's selection mode, and it fixes two things the toolbar
/// cannot derive from the item: how wide each half is (see
/// [`TOOLBAR_SEGMENT_WIDTH`]) and whether the hairline between the halves is
/// drawn. A momentary group has no chosen half, so nothing covers the seam and
/// the line stays visible; a `selectOne` group always has one, and its pill
/// covers the line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ToolbarGroupKind {
    Momentary,
    SelectOne,
}

impl ToolbarGroupKind {
    /// The width of one half's stadium. The margin either side is
    /// [`TOOLBAR_SEGMENT_INSET`] in both kinds.
    fn segment_width(self) -> f32 {
        match self {
            Self::Momentary => TOOLBAR_SEGMENT_WIDTH,
            Self::SelectOne => TOOLBAR_SELECT_SEGMENT_WIDTH,
        }
    }

    /// The hairline AppKit puts between the halves when neither is chosen:
    /// 1 × 20 points, centred, at a fifth of the way from the fill to the ink.
    /// It overlaps the shared gutter rather than widening the capsule, which is
    /// why it carries negative margins.
    fn draws_divider(self) -> bool {
        self == Self::Momentary
    }
}

/// One half of a group: a 28-point stadium, transparent until it is chosen.
///
/// The width comes from the group's kind (see [`TOOLBAR_SEGMENT_WIDTH`]). The
/// selected state is the pressed fill rather than a second colour, which is
/// how AppKit's `selectOne` group draws the chosen half; a chosen half also
/// drops its hover, so pressing it does not read as a different selection.
fn toolbar_segment(
    id: &'static str,
    ink: Hsla,
    selected: bool,
    kind: ToolbarGroupKind,
    cx: &App,
) -> Button {
    Button::new(id)
        .custom(
            ButtonCustomVariant::new(cx)
                .hover(ink.opacity(TOOLBAR_SEGMENT_HOVER))
                .active(ink.opacity(TOOLBAR_SEGMENT_FILL))
                .foreground(ink),
        )
        .small()
        .h(px(TOOLBAR_SEGMENT_HEIGHT))
        .w(px(kind.segment_width()))
        .mx(px(TOOLBAR_SEGMENT_INSET))
        .px_0()
        .rounded(px(TOOLBAR_SEGMENT_HEIGHT / 2.))
        .selected(selected)
}

/// A toolbar glyph at the size a toolbar draws one.
///
/// A child of the button, never `.icon()`: a child is drawn at the size asked
/// for, while the builder's icon size is derived from the button's height.
fn toolbar_glyph(icon: IconName) -> AnyElement {
    Icon::new(icon)
        .with_size(px(TOOLBAR_GLYPH_SIZE))
        .into_any_element()
}

/// Draw a toolbar command in the representation the user chose.
///
/// The caption is [`ToolbarItemId::label`], which is upstream's
/// `Toolbar.*.label` — the exact text `NSToolbar` draws in its text modes.
/// It doubles as the accessible name, so what a screen reader announces and
/// what the bar shows cannot drift apart.
///
/// The button is always the picture. In the two text modes the caption is the
/// one `render_toolbar_item` stacks *under* the capsule, the way AppKit draws
/// it; putting the words inside the button as well would show them twice and
/// would not be the label-only bar AppKit actually produces.
fn toolbar_command_button(
    id: &'static str,
    item: ToolbarItemId,
    icon: IconName,
    mode: ToolbarDisplayMode,
    cx: &App,
) -> Button {
    toolbar_picture_button(id, item, toolbar_glyph(icon), mode, cx)
}

/// The same button with a picture other than a Lucide glyph.
///
/// Upstream gives a palette tile and its toolbar item the *same* `NSImage`,
/// varying it only through `stateImages`, so any item whose art is drawn in
/// `toolbar.rs` must take its picture from there rather than redraw it here.
fn toolbar_picture_button(
    id: &'static str,
    item: ToolbarItemId,
    picture: AnyElement,
    mode: ToolbarDisplayMode,
    cx: &App,
) -> Button {
    let label = localization::t(item.label());
    let button = toolbar_bezel(id, toolbar_ink(cx), cx).accessibility_label(label);
    match mode {
        // Every mode draws the picture: AppKit's label-only bar is its
        // icon-and-label bar, with the caption under the capsule rather than
        // inside it. `mode` stays in the signature because the caller has it
        // and because a future AppKit may separate the two again.
        ToolbarDisplayMode::IconOnly
        | ToolbarDisplayMode::IconAndText
        | ToolbarDisplayMode::TextOnly => button.w(px(TOOLBAR_ICON_WIDTH)).px_0().child(picture),
    }
}

/// How wide `text` is when set at `font_size` in the interface font.
///
/// The pop-up's width has to come from the text itself: upstream asks
/// `NSPopUpButton` for its intrinsic width, which is measured from the menu's
/// widest title. `layout_line` is the same measurement the text renderer will
/// use for the label, so the two cannot disagree about where the title ends.
fn toolbar_text_width(text: &str, font_size: f32, window: &Window, cx: &App) -> f32 {
    if text.is_empty() {
        return 0.;
    }
    let run = TextRun {
        len: text.len(),
        font: Font {
            family: cx.theme().font_family.clone(),
            ..Font::default()
        },
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(
        window
            .text_system()
            .layout_line(text, px(font_size), &[run], None)
            .width,
    )
}

/// The syntax pop-up's width: its widest item plus the capsule's chrome.
///
/// This is the rule `NSPopUpButton` follows, and the one
/// `updateSyntaxPopUpButtonWidth` relies on — the pop-up is as wide as
/// "reStructuredText" in every document, not as wide as the syntax that is
/// currently selected.
fn toolbar_popup_width<'a>(names: impl Iterator<Item = &'a str>, window: &Window, cx: &App) -> f32 {
    let widest = names
        .map(|name| toolbar_text_width(name, TOOLBAR_POPUP_TEXT_SIZE, window, cx))
        .fold(0., f32::max);
    widest + TOOLBAR_POPUP_CHROME
}

/// The picture an item shows, falling back to its Lucide glyph.
///
/// `on` selects the state picture the way AppKit's `stateImages` does — the
/// palette always draws the off picture, so a glyph that changes with its
/// command changes only here.
fn toolbar_art(item: ToolbarItemId, on: bool) -> AnyElement {
    symbol_glyph(item, on).unwrap_or_else(|| toolbar_glyph(item.icon()))
}

/// A command whose picture comes from `toolbar.rs` and changes with its state.
fn toolbar_symbol_button(
    id: &'static str,
    item: ToolbarItemId,
    on: bool,
    mode: ToolbarDisplayMode,
    cx: &App,
) -> Button {
    toolbar_picture_button(id, item, toolbar_art(item, on), mode, cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pinch is a relative magnification: `0.1` is ten percent in, and the
    /// events that carry no scale are dropped instead of being applied as 1.
    #[test]
    fn a_pinch_delta_is_a_relative_magnification() {
        let factor = pinch_factor(0.1).expect("a positive delta");
        assert!((factor - 1.1).abs() < f32::EPSILON);
        assert_eq!(pinch_factor(-0.25), Some(0.75));
        assert_eq!(pinch_factor(0.0), None);
        assert_eq!(pinch_factor(f32::NAN), None);
        assert_eq!(pinch_factor(f32::INFINITY), None);
    }

    /// The Appearance setting multiplies the font's own line height, the way
    /// CotEditor's `lineHeightMultiple` does — not its point size.
    #[test]
    fn hanging_indent_setting_selects_the_wrapping_indent() {
        use gpui_kit::base::input::WrappingIndent;

        let mut settings = crate::settings::Settings::default();
        // On by default: upstream's `enablesHangingIndent` is `true`.
        assert!(settings.window.enables_hanging_indent);
        assert_eq!(
            Workspace::wrapping_indent_for(&settings),
            WrappingIndent::Hanging(settings.window.hanging_indent_width.round() as u32)
        );
        settings.window.enables_hanging_indent = false;
        assert_eq!(
            Workspace::wrapping_indent_for(&settings),
            WrappingIndent::None
        );
        settings.window.enables_hanging_indent = true;
        assert_eq!(
            Workspace::wrapping_indent_for(&settings),
            WrappingIndent::Hanging(settings.window.hanging_indent_width.round() as u32)
        );
        settings.window.hanging_indent_width = 6.0;
        assert_eq!(
            Workspace::wrapping_indent_for(&settings),
            WrappingIndent::Hanging(6)
        );
    }

    #[test]
    fn the_line_height_multiple_is_taken_from_the_font_metrics() {
        // Menlo at 13 points: ascent 12.07 + descent 3.07, and CotEditor's
        // default 1.3 therefore draws rows 19.5 points apart, not 16.9.
        assert_eq!(scaled_line_height(15.14, 13.0, 1.3), 20.0);
        // A font whose metrics the platform cannot report keeps the old
        // point-size behaviour instead of collapsing to zero.
        assert_eq!(scaled_line_height(0.0, 13.0, 1.3), 17.0);
        assert_eq!(scaled_line_height(f32::NAN, 13.0, 1.3), 17.0);
        // A broken multiple falls back to CotEditor's default rather than
        // painting unbounded rows.
        assert_eq!(scaled_line_height(15.14, 13.0, f32::NAN), 20.0);
        assert_eq!(scaled_line_height(15.14, 13.0, 100.0), 151.0);
    }

    /// The walk a fresh Select Column run starts with at `cursor`, over the
    /// rows of unwrapped, unfolded text.
    fn walk_at(text: &str, cursor: usize) -> (VisualRows<'static>, ColumnWalk) {
        let rows = VisualRows::logical_lines(text);
        let row = rows.row_of(text, cursor);
        let row_start = rows.span(text, row).map_or(0, |span| span.start);
        let walk = ColumnWalk {
            document: DocumentId(1),
            column: textops::display_column(&text[row_start..], cursor - row_start, 4),
            top: row,
            bottom: row,
            top_offset: cursor,
            bottom_offset: cursor,
        };
        (rows, walk)
    }

    /// `ByteCountFormatStyle`'s `.file` style, read off Foundation rather than
    /// derived: the unit has its own number of fraction digits, a unit is
    /// promoted before the old one would print `1,000`, and ties round to even.
    #[test]
    fn only_never_tabbing_opens_a_second_document_in_a_new_window() {
        use crate::settings::WindowTabbing;
        assert!(should_open_in_new_window(WindowTabbing::Manual, true));
        // With no document yet, even Never opens into this window.
        assert!(!should_open_in_new_window(WindowTabbing::Manual, false));
        for other in [
            WindowTabbing::RespectSystem,
            WindowTabbing::InFullScreen,
            WindowTabbing::Always,
        ] {
            assert!(!should_open_in_new_window(other, true));
        }
    }

    #[test]
    fn sizes_are_formatted_the_way_foundation_formats_them() {
        let _english = localization::pin(localization::Language::English);
        let cases = [
            (0, "0 bytes"),
            (1, "1 byte"),
            (58, "58 bytes"),
            (998, "998 bytes"),
            (999, "1 kB"),
            (4_500, "4 kB"),
            (5_500, "6 kB"),
            (999_498, "999 kB"),
            (999_499, "1 MB"),
            (999_949_998, "999.9 MB"),
            (999_949_999, "1 GB"),
            (999_994_999_998, "999.99 GB"),
            (999_994_999_999, "1 TB"),
            (1_234_567, "1.2 MB"),
            (12_345_678, "12.3 MB"),
            (123_456_789, "123.5 MB"),
            (1_234_567_890, "1.23 GB"),
            (12_345_678_901, "12.35 GB"),
            (123_456_789_012, "123.46 GB"),
            (1_234_567_890_123, "1.23 TB"),
            (9_007_199_254_740_993, "9.01 PB"),
            // Half-to-even, then a trailing zero is trimmed: .05 goes down to
            // `1`, .25 stays at `.2`, .15 and .35 round up.
            (1_050_000, "1 MB"),
            (1_150_000, "1.2 MB"),
            (1_250_000, "1.2 MB"),
            (1_350_000, "1.4 MB"),
        ];
        for (bytes, expected) in cases {
            assert_eq!(format_size(bytes, false), expected, "{bytes} bytes");
        }
    }

    /// The document inspector's variant: the exact count in parentheses, and
    /// the platform's default `spellsOutZero`, which the status bar turns off.
    #[test]
    fn the_inspector_adds_the_exact_count_and_spells_out_zero() {
        let _english = localization::pin(localization::Language::English);
        assert_eq!(format_size(0, true), "Zero kB");
        assert_eq!(format_size(1, true), "1 byte (1 byte)");
        assert_eq!(format_size(66_000, true), "66 kB (66,000 bytes)");
        assert_eq!(format_size(1_234_567, true), "1.2 MB (1,234,567 bytes)");
    }

    #[test]
    fn sizes_speak_chinese_without_a_space_before_the_unit() {
        let _chinese = localization::pin(localization::Language::Chinese);
        assert_eq!(format_size(0, false), "0字节");
        assert_eq!(format_size(1, false), "1字节");
        assert_eq!(format_size(58, false), "58字节");
        assert_eq!(format_size(66_000, false), "66 kB");
        assert_eq!(format_size(0, true), "0 kB");
        assert_eq!(format_size(1, true), "1字节（1字节）");
        assert_eq!(format_size(66_000, true), "66 kB（66,000字节）");
    }

    #[test]
    fn column_selection_steps_down_at_the_same_column() {
        let text = "alpha\nbeta\ngamma";
        // Caret after "al".
        let (rows, walk) = walk_at(text, 2);
        let (offset, walk) = column_target(text, &rows, walk, 4, false).expect("one line down");
        assert_eq!(offset, 8, "line two, column two: 6 + 2");
        assert_eq!((walk.top, walk.bottom), (0, 1));

        // A second press grows from the new bottom, not from the caret it
        // started with.
        let (offset, walk) = column_target(text, &rows, walk, 4, false).expect("another line down");
        assert_eq!(offset, 13, "line three, column two: 11 + 2");
        assert_eq!((walk.top, walk.bottom), (0, 2));

        assert_eq!(
            column_target(text, &rows, walk, 4, false),
            None,
            "no fourth line"
        );
    }

    #[test]
    fn column_selection_steps_up_and_stops_at_the_top() {
        let text = "alpha\nbeta\ngamma";
        let (rows, walk) = walk_at(text, 8);
        let (offset, walk) = column_target(text, &rows, walk, 4, true).expect("one line up");
        assert_eq!(offset, 2, "line one, column two");
        assert_eq!((walk.top, walk.bottom), (0, 1));

        assert_eq!(
            column_target(text, &rows, walk, 4, true),
            None,
            "no line above"
        );
    }

    /// The instance highlight finds every occurrence of the selected text but
    /// the selection itself, left to right.
    #[test]
    fn instance_ranges_skip_the_selection_and_find_every_occurrence() {
        let text = "let x = x + x;";
        // The first "x" (byte 4) is the selection; the other two are instances.
        assert_eq!(
            Workspace::instance_ranges(text, &(4..5)),
            vec![8..9, 12..13]
        );
        // A selection that occurs only once has no other instance.
        assert!(Workspace::instance_ranges(text, &(0..3)).is_empty());
    }

    #[test]
    fn column_selection_clamps_to_a_shorter_line() {
        let text = "abcdef\nxy\n";
        let (rows, walk) = walk_at(text, 4);
        let (offset, walk) = column_target(text, &rows, walk, 4, false).expect("one line down");
        assert_eq!(offset, 9, "the end of \"xy\", not past the newline");
        assert_eq!(walk.bottom, 1);
    }

    #[test]
    fn column_selection_uses_display_columns() {
        // Two wide glyphs are four columns, so the caret after them lines up
        // with the fourth character of the Latin line — not with its second,
        // which is where a character count used to put it.
        let text = "🐱🐱x\nabcd\n";
        let (rows, walk) = walk_at(text, 8);
        let (offset, _) = column_target(text, &rows, walk, 4, false).expect("one line down");
        assert_eq!(offset, 14, "four display columns into \"abcd\": 10 + 4");
    }

    #[test]
    fn column_selection_expands_tabs_to_their_stop() {
        // The caret after a tab is at display column four, so the caret added
        // on the next line takes four characters of it.
        let text = "\tab\nabcdef\n";
        let (rows, walk) = walk_at(text, 1);
        let (offset, _) = column_target(text, &rows, walk, 4, false).expect("one line down");
        assert_eq!(offset, 8, "line two at column four: 4 + 4");
    }

    /// A soft-wrapped paragraph is several rows, so stepping down stays inside
    /// it instead of jumping to the next paragraph.
    #[test]
    fn column_selection_steps_through_the_rows_of_a_wrapped_line() {
        // The second row of a wrapped line starts at byte 6; the third at 12.
        let text = "abcdefghijklmnop";
        let rows = VisualRows::Spans(vec![0..6, 6..12, 12..16]);
        let (offset, walk) = column_target(
            text,
            &rows,
            ColumnWalk {
                document: DocumentId(1),
                column: 2,
                top: 0,
                bottom: 0,
                top_offset: 2,
                bottom_offset: 2,
            },
            4,
            false,
        )
        .expect("one row down");
        assert_eq!(offset, 8, "the second row, two columns in: 6 + 2");
        assert_eq!((walk.top, walk.bottom), (0, 1));

        let (offset, walk) = column_target(text, &rows, walk, 4, false).expect("another row down");
        assert_eq!(offset, 14, "the third row, two columns in: 12 + 2");
        assert_eq!((walk.top, walk.bottom), (0, 2));

        assert_eq!(
            column_target(text, &rows, walk, 4, false),
            None,
            "the last row is the bottom"
        );
    }

    /// A fold paints one row for the whole region, so the walk crosses it in a
    /// single step and lands on the text the row shows.
    #[test]
    fn column_selection_treats_a_fold_as_one_row() {
        // "bbb" and "ccc" folded into the row that starts the region: the map
        // paints two rows where there are four lines.
        let text = "aaa\nbbb\nccc\nddd";
        let rows = VisualRows::Spans(vec![0..3, 8..11]);
        let (offset, walk) = column_target(
            text,
            &rows,
            ColumnWalk {
                document: DocumentId(1),
                column: 1,
                top: 0,
                bottom: 0,
                top_offset: 1,
                bottom_offset: 1,
            },
            4,
            false,
        )
        .expect("one row down");
        assert_eq!(offset, 9, "the row below the fold, one column in: 8 + 1");
        assert_eq!(walk.bottom, 1);
        assert_eq!(
            column_target(text, &rows, walk, 4, false),
            None,
            "the fold is the last row"
        );
    }

    /// Before the first layout the display map has no rows; the walk falls
    /// back to logical lines rather than doing nothing.
    #[test]
    fn visual_rows_fall_back_to_logical_lines() {
        let text = "alpha\nbeta\ngamma";
        let rows = VisualRows::logical_lines(text);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows.span(text, 0), Some(0..5));
        assert_eq!(rows.span(text, 1), Some(6..10));
        assert_eq!(rows.span(text, 2), Some(11..16));
        assert_eq!(rows.span(text, 3), None);
        assert_eq!(rows.row_of(text, 0), 0);
        assert_eq!(rows.row_of(text, 5), 0, "the newline belongs to its line");
        assert_eq!(rows.row_of(text, 6), 1);
        assert_eq!(rows.row_of(text, 16), 2);
        assert_eq!(
            rows.row_of(text, 99),
            2,
            "a caret past the end stays on the last row"
        );
    }

    #[test]
    fn dragging_the_capsule_moves_it_with_the_pointer() {
        // The capsule hugs the top-right corner, so the two deltas work in
        // opposite senses: right is an inset, down is an offset.
        let start = (0., 0.);
        let after = drag_capsule_offset(start, (100., 100.), (140., 70.));
        assert_eq!(after, (-40., -30.));
        // Each step accumulates, so two steps equal one longer drag.
        let step = drag_capsule_offset(after, (140., 70.), (150., 90.));
        assert_eq!(step, (-50., -10.));
        assert_eq!(drag_capsule_offset(start, (100., 100.), (150., 90.)), step);
        // Dragging back to where it started leaves it where it started.
        assert_eq!(drag_capsule_offset(step, (150., 90.), (100., 100.)), start);
    }

    fn warning_row(line: usize, first: &str, second: &str) -> WarningRow {
        WarningRow {
            line,
            first: first.to_string(),
            second: second.to_string(),
            range: 0..0,
        }
    }

    #[test]
    fn the_line_column_sorts_as_a_number_not_a_string() {
        // The trap this guards: "10" < "2" as text, so a string sort would put
        // the tenth line before the second.
        let mut rows = vec![
            warning_row(10, "b", ""),
            warning_row(2, "a", ""),
            warning_row(1, "c", ""),
        ];
        sort_warning_rows(&mut rows, WarningColumn::Line, false);
        assert_eq!(
            rows.iter().map(|row| row.line).collect::<Vec<_>>(),
            vec![1, 2, 10]
        );

        sort_warning_rows(&mut rows, WarningColumn::Line, true);
        assert_eq!(
            rows.iter().map(|row| row.line).collect::<Vec<_>>(),
            vec![10, 2, 1]
        );
    }

    #[test]
    fn the_character_and_converted_columns_sort_by_their_own_text() {
        let mut rows = vec![
            warning_row(1, "~", "—"),
            warning_row(2, "a", "\u{FFFD}"),
            warning_row(3, "Z", "z"),
        ];
        sort_warning_rows(&mut rows, WarningColumn::First, false);
        // Upper case sorts before lower case, as `Character`'s `<` does.
        assert_eq!(
            rows.iter()
                .map(|row| row.first.as_str())
                .collect::<Vec<_>>(),
            vec!["Z", "a", "~"]
        );

        sort_warning_rows(&mut rows, WarningColumn::Second, false);
        assert_eq!(
            rows.iter()
                .map(|row| row.second.as_str())
                .collect::<Vec<_>>(),
            vec!["z", "—", "\u{FFFD}"]
        );
    }

    #[test]
    fn sorting_is_stable_so_equal_keys_keep_document_order() {
        let mut rows = vec![
            warning_row(5, "same", ""),
            warning_row(9, "same", ""),
            warning_row(1, "same", ""),
        ];
        sort_warning_rows(&mut rows, WarningColumn::First, false);
        assert_eq!(
            rows.iter().map(|row| row.line).collect::<Vec<_>>(),
            vec![5, 9, 1]
        );
    }

    #[test]
    fn a_header_click_starts_ascending_and_then_reverses() {
        // Nothing sorted yet: the first click sorts the column, ascending.
        let first = next_sort(None, WarningColumn::Line);
        assert_eq!(first, Some((WarningColumn::Line, false)));
        // Clicking the same header again reverses it, and again restores it.
        let second = next_sort(first, WarningColumn::Line);
        assert_eq!(second, Some((WarningColumn::Line, true)));
        assert_eq!(next_sort(second, WarningColumn::Line), first);
        // A different header starts over at ascending rather than inheriting
        // the previous column's direction.
        assert_eq!(
            next_sort(second, WarningColumn::First),
            Some((WarningColumn::First, false))
        );
    }

    #[test]
    fn invisible_characters_are_cells_of_code_points() {
        // A tab and a space drawn as themselves are empty cells; upstream
        // prints the code point instead so the row says what it is.
        assert_eq!(character_cell("\t"), "U+0009");
        assert_eq!(character_cell(" "), "U+0020");
        assert_eq!(character_cell("\u{A0}"), "U+00A0");
        assert_eq!(character_cell("\u{2028}"), "U+2028");
        // A visible character is its own cell.
        assert_eq!(character_cell("~"), "~");
        assert_eq!(character_cell("€"), "€");
    }

    /// Closing the first pane is the case upstream gets wrong-looking on
    /// purpose: the focus lands on the *last* pane, not the second.
    #[test]
    fn closing_the_first_pane_hands_the_focus_to_the_last() {
        assert_eq!(successor_pane(0, 4), 2);
        assert_eq!(successor_pane(0, 3), 1);
        assert_eq!(successor_pane(0, 2), 0);
    }

    /// Any other pane hands the focus to the one before it, whose index does
    /// not move when the closed pane is removed.
    #[test]
    fn closing_another_pane_hands_the_focus_to_the_one_before_it() {
        assert_eq!(successor_pane(1, 4), 0);
        assert_eq!(successor_pane(2, 4), 1);
        assert_eq!(successor_pane(3, 4), 2);
    }

    /// There is nothing to hand the focus to below two panes; the caller
    /// refuses to close in that case, and the rule must not underflow if it
    /// ever did.
    #[test]
    fn a_single_pane_keeps_the_focus() {
        assert_eq!(successor_pane(0, 1), 0);
        assert_eq!(successor_pane(0, 0), 0);
    }

    /// Cycling wraps at both ends, so neither key is a dead end.
    #[test]
    fn cycling_editors_wraps_around() {
        assert_eq!(cycled_pane(0, 3, true), 1);
        assert_eq!(cycled_pane(2, 3, true), 0);
        assert_eq!(cycled_pane(0, 3, false), 2);
        assert_eq!(cycled_pane(2, 3, false), 1);
    }

    /// Cycling is only reached with a real split, but a zero count must not
    /// divide by zero if the rule is ever reused elsewhere.
    #[test]
    fn cycling_no_editors_is_harmless() {
        assert_eq!(cycled_pane(0, 0, true), 0);
        assert_eq!(cycled_pane(0, 0, false), 0);
    }

    // ---- the outline's bridge to the tree --------------------------------

    fn node(id: &str, title: &str, children: Vec<FilteredNode>) -> FilteredNode {
        FilteredNode {
            entry: OutlineEntry {
                id: id.to_string(),
                title: title.to_string(),
                range: 0..1,
                indent: crate::outline::Indent::Level(0),
                kind: Some(OutlineKind::Function),
            },
            children,
            matches: Vec::new(),
        }
    }

    /// The items carry the ids the workspace looks rows up by, and the
    /// expansion state the mirror holds. A rebuild that dropped the latter
    /// would close the whole outline on every keystroke.
    #[test]
    fn outline_items_carry_the_expansion_state() {
        let nodes = vec![node(
            "parent",
            "Parent",
            vec![node("child", "Child", Vec::new())],
        )];
        let expanded = HashSet::from(["parent".to_string()]);

        let items = outline_items(&nodes, &expanded);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id.as_ref(), "parent");
        assert_eq!(items[0].label.as_ref(), "Parent");
        assert!(items[0].is_folder());
        assert!(items[0].is_expanded());
        assert_eq!(items[0].children[0].id.as_ref(), "child");
        assert!(!items[0].children[0].is_expanded());
    }

    /// An id the mirror does not know is closed — which is what makes a row
    /// the user just closed stay closed across the next rebuild.
    #[test]
    fn a_folder_outside_the_mirror_is_collapsed() {
        let nodes = vec![node(
            "parent",
            "Parent",
            vec![node("child", "Child", Vec::new())],
        )];
        let items = outline_items(&nodes, &HashSet::new());
        assert!(items[0].is_folder());
        assert!(!items[0].is_expanded());
    }

    /// A leaf has nothing to expand, so the mirror's opinion of it does not
    /// change how it is handed over.
    #[test]
    fn a_leaf_is_never_a_folder() {
        let items = outline_items(&[node("leaf", "Leaf", Vec::new())], &HashSet::new());
        assert!(!items[0].is_folder());
    }
}
