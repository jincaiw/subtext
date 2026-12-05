//! The application's persisted preferences.
//!
//! CotEditor's settings window has nine panes down the left, in this order:
//! General, Appearance, Window, Edit, Mode, Format, Snippets, Shortcuts and
//! Integration. SubText keeps that shape — the same nine panes, the same
//! labels, the same grouping of controls inside each pane — because a
//! preference the user knows by position should not move.
//!
//! Everything here round-trips through a JSON file in the user's config
//! directory. A few of CotEditor's switches control behaviour that only the
//! system text engine has (`Text replacement`, `Check spelling while typing`).
//! Those are modelled anyway so the pane reads the same, and the ones SubText
//! cannot honour are rendered disabled with a note rather than quietly faked.
//!
//! Field names follow CotEditor's `@AppStorage` keys, lower-cased and
//! snake-cased, so that a value can be traced back to its upstream origin
//! without a lookup table.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use subtext_core::charinfo::{CharacterCountOptions, CharacterUnit};
use subtext_core::encoding::{DetectionOptions, EncodingList, FileEncoding, TextEncoding};
use subtext_core::filedrop::FileDropItem;
use subtext_core::folderfind::FileScope;
use subtext_core::line_ending::LineEnding;
use subtext_core::snippets::Snippet;
use subtext_core::textops::Normalization;

/// Which pane of the settings window is showing.
///
/// The order of `ALL` is the order of the rail, and it matches
/// `SettingsPane.swift` in the upstream project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SettingsPane {
    #[default]
    General,
    Appearance,
    Window,
    Edit,
    Mode,
    Format,
    Snippets,
    Shortcuts,
    Integration,
}

impl SettingsPane {
    pub const ALL: [SettingsPane; 9] = [
        SettingsPane::General,
        SettingsPane::Appearance,
        SettingsPane::Window,
        SettingsPane::Edit,
        SettingsPane::Mode,
        SettingsPane::Format,
        SettingsPane::Snippets,
        SettingsPane::Shortcuts,
        SettingsPane::Integration,
    ];

    /// The localized label CotEditor shows in the rail.
    pub fn title(self) -> &'static str {
        match self {
            SettingsPane::General => "General",
            SettingsPane::Appearance => "Appearance",
            SettingsPane::Window => "Window",
            SettingsPane::Edit => "Edit",
            SettingsPane::Mode => "Mode",
            SettingsPane::Format => "Format",
            SettingsPane::Snippets => "Snippets",
            SettingsPane::Shortcuts => "Shortcuts",
            SettingsPane::Integration => "Integration",
        }
    }

    /// The symbol name CotEditor uses for the pane's rail icon.
    ///
    /// Kept as the upstream SF Symbol name so the two rails can be compared
    /// item by item; `icon_for` maps each one to the closest icon the icon set
    /// actually ships.
    pub fn symbol(self) -> &'static str {
        match self {
            SettingsPane::General => "gearshape",
            SettingsPane::Appearance => "eyeglasses",
            SettingsPane::Window => "uiwindow.split.2x1",
            SettingsPane::Edit => "square.and.pencil",
            SettingsPane::Mode => "switch.2",
            SettingsPane::Format => "text.document",
            SettingsPane::Snippets => "text.viewfinder",
            SettingsPane::Shortcuts => "keyboard",
            SettingsPane::Integration => "apple.terminal.fill",
        }
    }

    /// A one-line explanation of what the pane is for.
    pub fn summary(self) -> &'static str {
        match self {
            SettingsPane::General => "Startup, saving and updates.",
            SettingsPane::Appearance => "Fonts, line height and editor opacity.",
            SettingsPane::Window => "Window size, tabs, and what the editor shows.",
            SettingsPane::Edit => "Indentation, whitespace and content parsing.",
            SettingsPane::Mode => "Per-syntax editing behaviour.",
            SettingsPane::Format => "Default line endings, encoding and syntax.",
            SettingsPane::Snippets => "Text inserted by commands and shortcuts.",
            SettingsPane::Shortcuts => "Every menu command's key equivalent.",
            SettingsPane::Integration => "The command-line tool and remote editing.",
        }
    }
}

/// What to do when the application launches with nothing else open.
///
/// CotEditor calls this `NoDocumentOnLaunchOption`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NoDocumentOnLaunchOption {
    /// Open a blank document, which is what CotEditor does out of the box.
    #[default]
    CreateNewDocument,
    ShowOpenDialog,
    DoNothing,
}

impl NoDocumentOnLaunchOption {
    pub const ALL: [NoDocumentOnLaunchOption; 3] = [
        NoDocumentOnLaunchOption::CreateNewDocument,
        NoDocumentOnLaunchOption::ShowOpenDialog,
        NoDocumentOnLaunchOption::DoNothing,
    ];

    pub fn label(self) -> &'static str {
        match self {
            NoDocumentOnLaunchOption::CreateNewDocument => "Create New Document",
            NoDocumentOnLaunchOption::ShowOpenDialog => "Show Open Dialog",
            NoDocumentOnLaunchOption::DoNothing => "Do Nothing",
        }
    }
}

/// How to resolve a file that changed on disk while it was open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DocumentConflictOption {
    /// CotEditor's default: the open buffer wins.
    #[default]
    KeepOpenVersion,
    AskHowToResolve,
    UpdateToModifiedVersion,
}

impl DocumentConflictOption {
    pub const ALL: [DocumentConflictOption; 3] = [
        DocumentConflictOption::KeepOpenVersion,
        DocumentConflictOption::AskHowToResolve,
        DocumentConflictOption::UpdateToModifiedVersion,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DocumentConflictOption::KeepOpenVersion => "Keep SubText's version",
            DocumentConflictOption::AskHowToResolve => "Ask how to resolve",
            DocumentConflictOption::UpdateToModifiedVersion => "Update to modified version",
        }
    }
}

/// Which of the two fonts a document is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FontType {
    #[default]
    Standard,
    Monospaced,
}

/// The document appearance, mirroring `AppearanceMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DocumentAppearance {
    #[default]
    System,
    Light,
    Dark,
}

impl DocumentAppearance {
    pub const ALL: [DocumentAppearance; 3] = [
        DocumentAppearance::System,
        DocumentAppearance::Light,
        DocumentAppearance::Dark,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DocumentAppearance::System => "System",
            DocumentAppearance::Light => "Light",
            DocumentAppearance::Dark => "Dark",
        }
    }

    /// The component theme mode this preference asks for, given whether the
    /// theme in force is dark. `System` follows the theme (the previous
    /// behaviour); `Light`/`Dark` force the chrome. CotEditor's Appearance
    /// pane, which was a switch that did nothing.
    pub fn theme_mode(self, theme_is_dark: bool) -> gpui_kit::component::ThemeMode {
        use gpui_kit::component::ThemeMode;
        match self {
            DocumentAppearance::Light => ThemeMode::Light,
            DocumentAppearance::Dark => ThemeMode::Dark,
            DocumentAppearance::System => {
                if theme_is_dark {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                }
            }
        }
    }
}

/// How new windows decide whether to open documents in tabs.
///
/// Mirrors `NSWindow.UserTabbingPreference`; `-1` upstream means "respect the
/// system setting", which `RespectSystem` expresses directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WindowTabbing {
    #[default]
    RespectSystem,
    Manual,
    InFullScreen,
    Always,
}

impl WindowTabbing {
    pub const ALL: [WindowTabbing; 4] = [
        WindowTabbing::RespectSystem,
        WindowTabbing::Manual,
        WindowTabbing::InFullScreen,
        WindowTabbing::Always,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WindowTabbing::RespectSystem => "Respect System Setting",
            // `NSWindow.UserTabbingPreference`'s own labels, which the Window
            // pane shows as menu items after the system-setting entry.
            WindowTabbing::Manual => "Never",
            WindowTabbing::InFullScreen => "Automatically",
            WindowTabbing::Always => "Always",
        }
    }
}

/// The writing direction CotEditor lays the text out in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WritingDirection {
    #[default]
    LeftToRight,
    RightToLeft,
}

/// What appears in the editor's gutter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorOptions {
    pub show_line_numbers: bool,
    pub show_invisibles: bool,
    /// Line endings, drawn as `¶`-like marks.
    pub show_invisible_new_line: bool,
    pub show_invisible_tab: bool,
    pub show_invisible_space: bool,
    /// Other whitespace: non-breaking space, ideographic space and friends.
    pub show_invisible_whitespaces: bool,
    /// Other control characters.
    pub show_invisible_control: bool,
    pub show_indent_guides: bool,
    pub show_page_guide: bool,
    /// The column the page guide is drawn at.
    pub page_guide_column: usize,
    pub wrap_lines: bool,
    pub highlight_current_line: bool,
}

impl Default for EditorOptions {
    fn default() -> Self {
        Self::coteditor_defaults()
    }
}

impl EditorOptions {
    /// CotEditor's defaults for a new document.
    pub fn coteditor_defaults() -> Self {
        Self {
            show_line_numbers: true,
            show_invisibles: false,
            show_invisible_new_line: true,
            show_invisible_tab: true,
            show_invisible_space: false,
            show_invisible_whitespaces: true,
            show_invisible_control: true,
            show_indent_guides: false,
            show_page_guide: false,
            page_guide_column: 80,
            wrap_lines: true,
            highlight_current_line: false,
        }
    }
}

/// Which chrome is visible around the editor.
///
/// No `Eq`: the saved window size and the hanging indent are floats.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowOptions {
    pub show_tab_bar: bool,
    pub show_toolbar: bool,
    /// How the toolbar draws its items — glyphs, glyphs with labels, or labels.
    pub toolbar_display_mode: crate::toolbar::ToolbarDisplayMode,
    pub show_sidebar: bool,
    pub show_inspector: bool,
    pub show_navigation_bar: bool,
    pub show_status_bar: bool,
    pub keep_on_top: bool,

    /// Open documents in tabs rather than separate windows.
    pub window_tabbing: WindowTabbing,
    /// The saved window width in points. `None` means "fit the content".
    pub window_width: Option<f64>,
    pub window_height: Option<f64>,

    /// How wide the sidebar is, in rem.
    ///
    /// CotEditor's sidebar is an `NSSplitViewItem` the user drags, and the split
    /// view autosaves its position — this is that position, and it is the third
    /// of the three constraints the design guides ask of a major region (the
    /// other two are [`SIDEBAR_MIN_WIDTH`] and [`SIDEBAR_MAX_WIDTH`]). Rem
    /// rather than points because the interface scale moves it.
    pub sidebar_width: f32,
    /// How wide the inspector is, in rem. See [`Self::sidebar_width`].
    pub inspector_width: f32,

    /// A tinted status bar follows the editor; an opaque one does not.
    pub prefers_opaque_bar_background: bool,
    /// Draw a hanging indent on wrapped lines.
    pub enables_hanging_indent: bool,
    pub hanging_indent_width: f32,
    pub writing_direction: WritingDirection,
    /// How much blank space the editor keeps below the last line, as a
    /// fraction of the visible height.
    ///
    /// CotEditor's `overscrollRate` (`0...1` in 0.1 steps, off by default).
    /// Applied in rows, because that is the unit GPUI's editor takes; see
    /// `Workspace::overscroll_rows`.
    pub overscroll_rate: f64,

    /// Which fields the status bar shows.
    pub show_status_bar_lines: bool,
    pub show_status_bar_chars: bool,
    pub show_status_bar_words: bool,
    pub show_status_bar_location: bool,
    pub show_status_bar_line: bool,
    pub show_status_bar_column: bool,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self::coteditor_defaults()
    }
}

impl WindowOptions {
    pub fn coteditor_defaults() -> Self {
        Self {
            show_tab_bar: true,
            show_toolbar: true,
            // Upstream never sets `NSToolbar.displayMode`, so AppKit's
            // `.iconAndLabel` is what a CotEditor window opens with.
            toolbar_display_mode: crate::toolbar::ToolbarDisplayMode::IconAndText,
            show_sidebar: false,
            show_inspector: false,
            show_navigation_bar: true,
            show_status_bar: true,
            keep_on_top: false,
            window_tabbing: WindowTabbing::default(),
            window_width: None,
            window_height: None,
            sidebar_width: SIDEBAR_DEFAULT_WIDTH,
            inspector_width: INSPECTOR_DEFAULT_WIDTH,
            prefers_opaque_bar_background: false,
            enables_hanging_indent: true,
            hanging_indent_width: 2.0,
            writing_direction: WritingDirection::default(),
            // Upstream's default is 0: the last line can rest against the
            // bottom of the editor, with no blank overscroll below it.
            overscroll_rate: 0.0,
            show_status_bar_lines: true,
            show_status_bar_chars: true,
            // Upstream hides the word count and the column by default
            // (`DefaultSettings.swift`), leaving the row to the four numbers a
            // reader looks at while typing: lines, characters, location, line.
            show_status_bar_words: false,
            show_status_bar_location: true,
            show_status_bar_line: true,
            show_status_bar_column: false,
        }
    }
}

/// Editing behaviour: indentation, whitespace and content parsing.
///
/// The field names follow the Edit pane's `@AppStorage` keys.
///
/// No `Eq`: the delay is a float, and claiming exact equality on one would be
/// a promise the type cannot keep.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditOptions {
    /// Prefer spaces over tabs when indenting.
    pub auto_expand_tab: bool,
    /// How wide one indentation step is, in columns.
    pub tab_width: usize,
    /// Read the indentation style off the document when it opens.
    pub detects_indent_style: bool,
    /// Keep the previous line's indentation when Return is pressed.
    pub auto_indent: bool,
    /// Tab indents the selection instead of replacing it.
    pub indent_with_tab_key: bool,

    pub auto_trims_trailing_whitespace: bool,
    pub trims_whitespace_only_lines: bool,

    pub inserts_comment_delimiters_after_indent: bool,
    pub appends_comment_spacer: bool,

    pub auto_link_detection: bool,
    pub highlight_braces: bool,
    pub highlight_selection_instance: bool,
    /// How long to wait before highlighting every instance, in seconds.
    pub selection_instance_highlight_delay: f32,

    /// The mark half of the default file encoding.
    ///
    /// CotEditor's `saveUTF8BOM`, and it has **no control of its own**: the
    /// Format pane's *Default text encoding* picker selects a `FileEncoding`,
    /// and picking *Unicode (UTF-8) with BOM* sets this. Read through
    /// [`Settings::default_file_encoding`] rather than directly, so a stored
    /// flag can never disagree with the codec it belongs to.
    pub save_utf8_bom: bool,
}

impl Default for EditOptions {
    fn default() -> Self {
        Self::coteditor_defaults()
    }
}

impl EditOptions {
    pub fn coteditor_defaults() -> Self {
        Self {
            auto_expand_tab: false,
            tab_width: 4,
            detects_indent_style: true,
            auto_indent: true,
            indent_with_tab_key: false,
            auto_trims_trailing_whitespace: false,
            trims_whitespace_only_lines: false,
            inserts_comment_delimiters_after_indent: true,
            appends_comment_spacer: true,
            auto_link_detection: false,
            highlight_braces: true,
            highlight_selection_instance: true,
            selection_instance_highlight_delay: 0.5,
            save_utf8_bom: false,
        }
    }
}

/// Startup, saving and update behaviour — the General pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralOptions {
    /// Reopen the documents that were open when the app last quit.
    pub quit_always_keeps_windows: bool,
    pub no_document_on_launch_option: NoDocumentOnLaunchOption,
    /// Save in place with versions, rather than asking.
    pub enables_autosave_in_place: bool,
    pub document_conflict_option: DocumentConflictOption,
    /// Ask before opening a file whose line endings are mixed.
    pub suppresses_inconsistent_line_ending_alert: bool,
    pub enable_automatic_update_checks: bool,
    pub checks_updates_for_beta: bool,
    /// When the last update check *finished*, in seconds since the Unix epoch.
    ///
    /// This is Sparkle's `SULastCheckTime`, kept for the same reason: a daily
    /// automatic check has to survive the application being restarted, and the
    /// settings file is the only thing here that outlives a launch. `None` —
    /// never checked, including every settings file written before this
    /// existed — is due immediately.
    pub last_update_check: Option<u64>,
}

impl Default for GeneralOptions {
    fn default() -> Self {
        Self::coteditor_defaults()
    }
}

impl GeneralOptions {
    pub fn coteditor_defaults() -> Self {
        Self {
            quit_always_keeps_windows: true,
            no_document_on_launch_option: NoDocumentOnLaunchOption::default(),
            enables_autosave_in_place: true,
            document_conflict_option: DocumentConflictOption::default(),
            suppresses_inconsistent_line_ending_alert: false,
            enable_automatic_update_checks: true,
            checks_updates_for_beta: false,
            last_update_check: None,
        }
    }
}

/// Fonts, line height and opacity — the Appearance pane.
///
/// No `Eq`: the sizes, the line height and the opacity are floats.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceOptions {
    /// The font used for prose documents.
    pub standard_font_family: Option<String>,
    pub standard_font_size: f32,
    pub standard_antialias: bool,
    pub standard_ligature: bool,

    /// The font used for code documents.
    pub monospaced_font_family: Option<String>,
    pub monospaced_font_size: f32,
    pub monospaced_antialias: bool,
    pub monospaced_ligature: bool,

    /// The line height as a multiple of the font's own.
    pub line_height: f32,
    pub document_appearance: DocumentAppearance,
    /// `1.0` is opaque; the slider bottoms out at `0.2`, as upstream does.
    pub window_alpha: f32,
}

impl Default for AppearanceOptions {
    fn default() -> Self {
        Self::coteditor_defaults()
    }
}

impl AppearanceOptions {
    /// The range CotEditor's opacity slider spans.
    pub const WINDOW_ALPHA_RANGE: std::ops::RangeInclusive<f32> = 0.2..=1.0;

    pub fn coteditor_defaults() -> Self {
        Self {
            standard_font_family: None,
            standard_font_size: 13.0,
            standard_antialias: true,
            // `DefaultSettings.swift`'s `.ligature: true` — the standard font
            // ligates out of the box; the monospaced one does not.
            standard_ligature: true,
            monospaced_font_family: None,
            monospaced_font_size: 13.0,
            monospaced_antialias: true,
            monospaced_ligature: false,
            // `DefaultSettings.swift`'s `.lineHeight: 1.3`.
            line_height: 1.3,
            document_appearance: DocumentAppearance::default(),
            window_alpha: 1.0,
        }
    }
}

/// Keep the opacity inside the range the slider offers, at slider precision.
///
/// The Appearance pane writes the value through here, and so does the workspace
/// when it applies it to the window — a `settings.json` hand-edited to `0.05`
/// would otherwise make the window nearly invisible with no way back through
/// the pane that clamps what *it* writes.
pub fn clamp_window_alpha(alpha: f32) -> f32 {
    let range = AppearanceOptions::WINDOW_ALPHA_RANGE;
    // NaN would survive `clamp` as NaN and paint a background GPUI cannot
    // parse. A file with a broken float is not worth taking the window down for.
    if !alpha.is_finite() {
        return 1.0;
    }
    let alpha = alpha.clamp(*range.start(), *range.end());
    (alpha * 100.0).round() / 100.0
}

/// A mode's own indentation, overriding the Edit pane's defaults.
///
/// Upstream's `ModeOptions.IndentOptions?`: `None` means the mode follows
/// *Settings › Edit › Indentation*, and the Mode pane's *Use custom settings*
/// switch is what fills it in — seeded from the Edit pane's values, never from
/// zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModeIndent {
    /// Whether a tab press inserts spaces. Upstream's `expandsTab`.
    pub expands_tab: bool,
    /// The width of one indentation step, clamped to the 1–99 the stepper allows.
    pub width: usize,
}

impl Default for ModeIndent {
    /// The Edit pane's defaults, so a hand-written `"indent": {}` still means
    /// "spaces, four wide" rather than a tab of width zero.
    fn default() -> Self {
        Self {
            expands_tab: true,
            width: 4,
        }
    }
}

/// The per-syntax editing behaviour shown in the Mode pane.
///
/// CotEditor keeps one of these per syntax and one per syntax *kind*. SubText
/// models the kind-level defaults; per-syntax overrides arrive with the syntax
/// editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModeOptions {
    pub font_type: FontType,
    pub smart_insert_delete: bool,
    pub automatic_quote_substitution: bool,
    pub automatic_dash_substitution: bool,
    pub automatic_text_replacement: bool,
    pub automatic_period_substitution: bool,
    pub automatic_symbol_balancing: bool,
    pub continuous_spell_checking: bool,
    pub grammar_checking: bool,
    pub automatic_spelling_correction: bool,
    pub completion_standard_words: bool,
    pub completion_document_words: bool,
    pub completion_syntax_words: bool,
    pub automatic_completion: bool,
    /// The mode's own indentation, or `None` to follow the Edit pane.
    pub indent: Option<ModeIndent>,
}

impl Default for ModeOptions {
    fn default() -> Self {
        Self {
            font_type: FontType::default(),
            smart_insert_delete: false,
            automatic_quote_substitution: false,
            automatic_dash_substitution: false,
            automatic_text_replacement: false,
            automatic_period_substitution: false,
            // gpui's editor auto-closes brackets by default; keep that unless the
            // user turns the mode's *Symbol balancing* off.
            automatic_symbol_balancing: true,
            continuous_spell_checking: false,
            grammar_checking: false,
            automatic_spelling_correction: false,
            completion_standard_words: false,
            completion_document_words: false,
            completion_syntax_words: false,
            automatic_completion: false,
            indent: None,
        }
    }
}

/// The sidebar's selected pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SidebarPane {
    #[default]
    FileBrowser,
    FolderFind,
}

/// The inspector's selected pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum InspectorPane {
    #[default]
    Document,
    Outline,
    Warnings,
}

/// The Outline inspector's row font size before the user changes it.
///
/// CotEditor's `NSFont.smallSystemFontSize`, which is 11 points on macOS and is
/// also the floor its *Smaller* command stops at.
pub const DEFAULT_OUTLINE_FONT_SIZE: f32 = 11.0;

/// The *Find All* result table's font size before the user changes it.
///
/// Upstream's `findResultViewFontSize`, also `NSFont.smallSystemFontSize` — 11
/// points, and the floor its *Smaller* command stops at.
pub const DEFAULT_FIND_RESULT_FONT_SIZE: f32 = 11.0;

/// How many entries each find-panel history keeps, latest last.
///
/// Upstream's `TextFinderSettings.maximumRecents`.
pub const FIND_HISTORY_LIMIT: usize = 20;

/// The sidebar's three width constraints, in rem.
///
/// The minimum is where a file name and its icon still fit, the default is what
/// the column has always been, and the maximum is where it would start to crowd
/// out the document it is there to serve. Upstream's `NSSplitViewItem` takes the
/// same three from the sidebar view's own constraints; its *inspector* item is
/// given only a minimum (200 points), which is why the inspector's floor is the
/// larger of the two — it holds a table, not a list.
pub const SIDEBAR_MIN_WIDTH: f32 = 11.0;
pub const SIDEBAR_DEFAULT_WIDTH: f32 = 15.0;
pub const SIDEBAR_MAX_WIDTH: f32 = 24.0;

/// The inspector's three width constraints, in rem. See [`SIDEBAR_MIN_WIDTH`].
pub const INSPECTOR_MIN_WIDTH: f32 = 12.0;
pub const INSPECTOR_DEFAULT_WIDTH: f32 = 16.0;
pub const INSPECTOR_MAX_WIDTH: f32 = 26.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub general: GeneralOptions,
    pub appearance: AppearanceOptions,
    pub editor: EditorOptions,
    pub edit: EditOptions,
    pub mode: ModeOptions,

    /// Per-syntax mode overrides, keyed by syntax name. A language present here
    /// uses this `ModeOptions` instead of the General `mode`.
    #[serde(default)]
    pub syntax_modes: std::collections::BTreeMap<String, ModeOptions>,
    pub window: WindowOptions,
    pub sidebar_pane: SidebarPane,
    pub inspector_pane: InspectorPane,

    /// The language the interface is drawn in.
    ///
    /// CotEditor takes its language from the system (`AppleLanguages`); SubText
    /// makes it a preference instead, because a reader whose system is in
    /// English may still want the editor in Chinese, and because switching it
    /// from the General pane is the only way to see the change without a
    /// restart. Defaults to Chinese — see [`crate::localization`].
    pub language: crate::localization::Language,

    /// The document toolbar's items, in the order they are drawn.
    ///
    /// CotEditor's `NSToolbar` autosaves its configuration under the toolbar's
    /// identifier; this is that configuration as data, spelled with upstream's
    /// item identifiers. The default is its text-document toolbar — syntax, a
    /// flexible space, the inspector toggle — not the old row of file commands,
    /// which upstream does not put there.
    pub toolbar_items: Vec<crate::toolbar::ToolbarItemId>,

    /// The theme applied to the editor. `None` means "follow the system".
    pub theme: Option<String>,

    /// Per-command shortcut overrides, keyed by the command's menu path
    /// (`"File > Save"`), valued by the platform keystroke the user recorded
    /// (e.g. `"ctrl-shift-s"`). A command absent from the map keeps its
    /// CotEditor default. CotEditor 7.2's Shortcuts-pane customization.
    pub command_shortcuts: std::collections::BTreeMap<String, String>,

    /// Per-command overrides for the *text editing commands* — the cursor
    /// movement, selection, deletion and scrolling keys no menu item carries.
    /// Keyed by the command's leaf name (the one [`crate::text_commands::TEXT_SHORTCUTS`]
    /// lists, e.g. `"Delete to End of Paragraph"`), valued by the platform
    /// keystroke, or by `""` to disable the command outright. A command absent
    /// from the map keeps its default. Upstream 7.2's `TextKeyBindingMap`.
    pub text_editing_shortcuts: std::collections::BTreeMap<String, String>,

    /// Mirrors the indentation in force; kept so callers that think in terms of
    /// the document's indentation need not know which pane owns the value.
    ///
    /// "In force" is the point: a mode with its own [`ModeIndent`] overrides
    /// the Edit pane, so these follow [`Settings::effective_indentation`], not
    /// `edit` directly. [`Settings::sync_indentation`] is the only writer.
    pub tab_width: usize,
    pub uses_spaces_for_indentation: bool,
    pub auto_expand_tabs: bool,

    pub default_encoding: String,
    pub default_line_ending: LineEnding,
    pub default_syntax: Option<String>,
    /// The syntaxes the user asked to hide from the Format ▸ Syntax menu.
    ///
    /// CotEditor's *Customize Syntax Menu*, moved from its Format settings pane
    /// onto the syntax list itself here. A hidden syntax still works for a
    /// document that names it; only its menu entry goes. Names, not offsets, so
    /// a syntax this build no longer ships simply stops matching.
    pub hidden_syntaxes: Vec<String>,
    /// The syntaxes the user has switched to lately, most recent first.
    ///
    /// Upstream keeps `recentSyntaxNames` (up to `maximumRecentSyntaxCount`,
    /// default 6) and shows them as a *Recently Used* section at the top of the
    /// Format ▸ Syntax menu. A syntax in use is never hidden, even when it is
    /// also on `hidden_syntaxes`.
    pub recent_syntaxes: Vec<String>,
    /// Honour the encoding declared in the file rather than guessing.
    pub refer_to_encoding_tag: bool,

    /// The encoding priority list: what the Text Encoding menus offer, and the
    /// order the detector tries encodings in.
    ///
    /// CotEditor's `encodingList`, and the reason its Format pane has an
    /// *Edit List…* button at all — the list is the user's, and both the menu
    /// and the detector work from it rather than from a fixed registry. Stored
    /// as identifiers, with `null` for a separator.
    ///
    /// Upstream keeps this in `UserDefaults` beside the rest of its
    /// preferences, so it belongs in this file rather than in one of its own.
    pub encoding_list: EncodingList,

    /// Continue a find from the other end of the document.
    pub find_wrap_around: bool,
    /// Interpret `\n` and friends in the find field.
    pub find_escape_sequences: bool,
    pub find_regex: bool,
    pub find_case_sensitive: bool,
    pub find_distinguish_characters_strictly: bool,
    pub find_ignore_diacritics: bool,
    pub find_ignore_width: bool,
    pub find_whole_word: bool,
    /// Search only inside the selection — upstream's *In Selection*.
    ///
    /// It narrows the scope the searcher is given rather than the pattern, so
    /// the matches that come back are still offsets into the whole buffer and
    /// the editor's selection of them needs no translation.
    pub find_in_selection: bool,
    /// The *Find All* result table's text size, in points.
    ///
    /// Upstream's `findResultViewFontSize`, whose only controls are the result
    /// view's context menu (*Bigger* / *Smaller* / *Reset to Default*) and the
    /// standard Text Size menu commands. It is a plain point size rather than a
    /// rem multiple because that is what upstream stores, and because the table
    /// is the one surface the user is expected to zoom independently of the
    /// rest of the panel.
    pub find_result_font_size: f32,

    /// Keep searching as the query is typed — upstream's
    /// `findSearchesIncrementally`, default on.
    pub find_searches_incrementally: bool,
    /// Let `.` match line separators — upstream's `findRegexIsSingleline`.
    pub find_regex_is_singleline: bool,
    /// Let `^` and `$` match line boundaries — upstream's
    /// `findRegexIsMultiline`, default on.
    pub find_regex_is_multiline: bool,
    /// Unescape `\n` and friends in the replacement text before a regex
    /// replacement runs — upstream's `findRegexUnescapesReplacementString`,
    /// default on.
    pub find_regex_unescapes_replacement: bool,

    /// The find panel's last frame, `[x, y, width, height]` — upstream's
    /// `windowFrameAutosaveName = "Find Panel"`. The panel reopens where the
    /// user left it.
    pub find_panel_frame: Option<[f32; 4]>,

    /// The last content size of a document window, `[width, height]`.
    ///
    /// Upstream gives every document window `windowFrameAutosaveName =
    /// "Document"`, so AppKit reopens the next one at the size the user left
    /// the last one at; the Window pane's *Width* / *Height* fields then
    /// override whichever dimension is not set to Auto. This is that autosaved
    /// frame reduced to the two numbers SubText can apply. The position is left
    /// to the platform: GPUI has no `set_position`, and its
    /// `WindowOptions::window_bounds` is only read at creation, in a frame
    /// convention that would nudge every launch by the title-bar height.
    ///
    /// Content size rather than frame size because that is what
    /// [`Window::resize`](gpui_kit::Window::resize) sets and what the Window
    /// pane's two fields mean.
    pub document_window_size: Option<[f32; 2]>,

    /// The recent find strings, latest last — upstream's `findHistory`.
    ///
    /// The two history menus in the find panel read these; a find or replace
    /// action appends to them (deduplicated, at most [`FIND_HISTORY_LIMIT`]
    /// entries) the same way upstream appends to `UserDefaults`.
    pub find_history: Vec<String>,
    /// Recent scalars inserted from the Unicode code-point panel.
    pub unicode_history: Vec<char>,
    /// The recent replacement strings, latest last — upstream's `replaceHistory`.
    pub replace_history: Vec<String>,

    /// Accept `rmate` connections from a remote host.
    pub enables_remote_editing: bool,
    pub remote_editing_port: u16,

    /// The notation the *Edit Color Code* panel writes colour codes in.
    ///
    /// The number is CotEditor's `ColorCodeType` raw value, kept rather than
    /// translated so the two applications agree on what is stored; see
    /// [`subtext_core::colorcode::ColorCodeType::from_raw_value`].
    pub color_code_type: i32,

    /// The most recently opened documents, newest first.
    pub recent_documents: Vec<PathBuf>,

    /// The file-backed documents open when the app last ran, for
    /// *Reopen windows from last session*. Untitled documents are not kept —
    /// there is no file to reopen.
    pub last_session_documents: Vec<PathBuf>,

    /// Whether the File Browser lists hidden files.
    ///
    /// CotEditor's `fileBrowserShowsHiddenFiles`, whose default is `false`.
    pub file_browser_shows_hidden_files: bool,
    /// The File Browser's expanded folders, as `/`-separated paths relative
    /// to the browsed folder.
    ///
    /// Upstream autosaves the outline's expansion under the name
    /// `FileBrowserOutlineView`, storing each item as its path relative to
    /// the folder — which is why one list serves every folder the browser
    /// points at. SubText stores the same shape in the settings file.
    pub file_browser_expanded_items: Vec<String>,

    /// Folder Find's *Text / Regular Expression* menu.
    ///
    /// CotEditor keeps the four switches below in `UserDefaults` and restores
    /// them between launches, so the pane reopens on the mode the user left it
    /// in. Unlike the find bar, folder find is **case sensitive** by default —
    /// hence the doubly negated key, which is upstream's own spelling.
    pub folder_find_uses_regular_expression: bool,
    /// Upstream's `folderFindIgnoresCase`.
    pub folder_find_ignores_case: bool,
    pub folder_find_includes_hidden_files: bool,
    pub folder_find_includes_other_file_types: bool,

    /// Whether the split editors sit side by side rather than one above the
    /// other.
    ///
    /// CotEditor's `splitViewVertical`, which names the *divider*: a vertical
    /// divider separates panes that sit left and right. Like upstream's, it is
    /// not in the Settings window — the View menu's *Stack Editors …* item and
    /// the navigation bar's button are the only way to change it, and the
    /// choice is remembered for the next launch.
    pub split_view_vertical: bool,

    /// Whether the Outline inspector wraps long labels.
    ///
    /// CotEditor's `outlineViewWrapsLines`. Kept, and shown in the pane's
    /// Options menu, but it has no effect here: the inspector is a virtualized
    /// list, and every row of one must be the same height. See the Outline
    /// section of `docs/PLAN.md` for the deviation.
    pub outline_wraps_lines: bool,
    /// The Outline inspector's row font size, in points.
    ///
    /// CotEditor's `outlineViewFontSize`, whose default is
    /// `NSFont.smallSystemFontSize` — 11 points on macOS.
    pub outline_font_size: f32,

    /// The unnamed file scope the *File Scope* menu last held.
    pub folder_find_scope: Option<FileScope>,
    /// Named scopes, keyed by name — upstream's `folderFindSavedScopes`.
    pub folder_find_saved_scopes: BTreeMap<String, FileScope>,

    /// The snippets behind *Text > Insert Snippet*, in menu order.
    ///
    /// CotEditor keeps these in `UserDefaults` under `snippets`, which is the
    /// same store as the rest of its preferences, so they belong in this file
    /// rather than in one of their own. The order is the user's: the submenu
    /// lists them in the order the settings table shows them, and a snippet's
    /// position in that table is the only thing that decides which of two
    /// snippets sharing a shortcut wins.
    pub snippets: Vec<Snippet>,

    /// The file-drop definitions behind the Snippets pane's second tab.
    ///
    /// CotEditor keeps these in `UserDefaults` under `fileDropArray`, as
    /// dictionaries of strings. SubText stores the same four fields as typed
    /// JSON, and — one deliberate difference — always writes the list out
    /// rather than deleting it when it happens to equal the shipped defaults.
    /// Upstream's trick of storing nothing in that case is what lets its
    /// *Restore Defaults* button know whether it has anything to restore; here
    /// the button simply puts [`FileDropItem::defaults`] back, which needs no
    /// bookkeeping and survives a hand-edited file.
    ///
    /// The order is the user's, and it is the order that decides which item
    /// answers when two of them match the same file.
    pub file_drop: Vec<FileDropItem>,

    /// The pair the last *Custom…* surround used.
    ///
    /// CotEditor keeps these in `UserDefaults` under `beginCustomSurroundString`
    /// and `endCustomSurroundString`, and the sheet opens on them. Only the
    /// strings are kept — the command itself is one-shot, so there is nothing
    /// else to remember.
    pub custom_surround_begin: String,
    pub custom_surround_end: String,

    /// How the *Advanced Character Count* counts, and what it counts.
    ///
    /// CotEditor keeps all seven in `UserDefaults` under `count…` keys and its
    /// options panel reads and writes them one for one; SubText keeps the same
    /// seven, so the panel is a straight projection of them.
    pub count_unit: CharacterUnit,
    /// The *Normalization* checkbox. The form is kept beside it rather than
    /// inside it, so turning the checkbox off and on again restores the form.
    pub count_normalizes: bool,
    pub count_normalization_form: Normalization,
    pub count_ignores_newlines: bool,
    pub count_ignores_whitespaces: bool,
    pub count_treats_consecutive_whitespace_as_single: bool,
    /// The encoding the byte unit reads, as an identifier — the same shape
    /// [`Self::default_encoding`] uses.
    pub count_encoding: String,
}

impl Default for Settings {
    fn default() -> Self {
        let edit = EditOptions::coteditor_defaults();
        Self {
            general: GeneralOptions::coteditor_defaults(),
            appearance: AppearanceOptions::coteditor_defaults(),
            editor: EditorOptions::coteditor_defaults(),
            edit,
            mode: ModeOptions::default(),
            syntax_modes: std::collections::BTreeMap::new(),
            window: WindowOptions::coteditor_defaults(),
            sidebar_pane: SidebarPane::default(),
            inspector_pane: InspectorPane::default(),
            language: crate::localization::Language::default(),
            toolbar_items: crate::toolbar::ToolbarItemId::DEFAULT.to_vec(),
            theme: None,
            command_shortcuts: std::collections::BTreeMap::new(),
            text_editing_shortcuts: std::collections::BTreeMap::new(),
            tab_width: edit.tab_width,
            uses_spaces_for_indentation: edit.auto_expand_tab,
            auto_expand_tabs: edit.auto_expand_tab,
            default_encoding: TextEncoding::UTF8.identifier().to_string(),
            default_line_ending: LineEnding::LF,
            default_syntax: None,
            hidden_syntaxes: Vec::new(),
            recent_syntaxes: Vec::new(),
            refer_to_encoding_tag: true,
            // Upstream's `DefaultSettings.encodings`, which is the menu's
            // groups with a separator between each pair.
            encoding_list: EncodingList::defaults(),
            find_wrap_around: true,
            find_escape_sequences: false,
            find_regex: false,
            find_case_sensitive: false,
            find_distinguish_characters_strictly: false,
            find_ignore_diacritics: false,
            find_ignore_width: false,
            find_whole_word: false,
            find_in_selection: false,
            find_result_font_size: DEFAULT_FIND_RESULT_FONT_SIZE,
            // Upstream's defaults for the advanced find options.
            find_searches_incrementally: true,
            find_regex_is_singleline: false,
            find_regex_is_multiline: true,
            find_regex_unescapes_replacement: true,
            find_panel_frame: None,
            document_window_size: None,
            find_history: Vec::new(),
            unicode_history: Vec::new(),
            replace_history: Vec::new(),
            enables_remote_editing: false,
            remote_editing_port: 52698,
            // CotEditor's `colorCodeType` default is `1`, which is `Hex`.
            color_code_type: subtext_core::colorcode::ColorCodeType::default().raw_value(),
            recent_documents: Vec::new(),
            last_session_documents: Vec::new(),
            // CotEditor's `fileBrowserShowsHiddenFiles` default is `false`.
            file_browser_shows_hidden_files: false,
            file_browser_expanded_items: Vec::new(),
            folder_find_uses_regular_expression: false,
            // CotEditor's `folderFindIgnoresCase` default is `false`, so the
            // folder pane starts case sensitive.
            folder_find_ignores_case: false,
            folder_find_includes_hidden_files: false,
            folder_find_includes_other_file_types: false,
            // CotEditor's `splitViewVertical` default is `false`: a fresh
            // window stacks its editors one above the other.
            split_view_vertical: false,
            // CotEditor's `outlineViewWrapsLines` is `false`, and its
            // `outlineViewFontSize` is `NSFont.smallSystemFontSize`.
            outline_wraps_lines: false,
            outline_font_size: DEFAULT_OUTLINE_FONT_SIZE,
            folder_find_scope: None,
            folder_find_saved_scopes: BTreeMap::new(),
            // CotEditor ships no snippets of its own, and neither does
            // SubText: the submenu holds only *Edit Snippets…* until one is
            // made.
            snippets: Vec::new(),
            // The file-drop list is the exception: CotEditor ships six, and a
            // fresh SubText drops a picture into Markdown as an image for the
            // same reason a fresh CotEditor does.
            file_drop: FileDropItem::defaults(),
            // CotEditor has no default pair — the sheet opens on two empty
            // fields the first time.
            custom_surround_begin: String::new(),
            custom_surround_end: String::new(),
            // CotEditor's own defaults for the seven count options.
            count_unit: CharacterUnit::GraphemeCluster,
            count_normalizes: false,
            count_normalization_form: Normalization::Nfc,
            count_ignores_newlines: false,
            count_ignores_whitespaces: false,
            count_treats_consecutive_whitespace_as_single: false,
            count_encoding: "utf-8".to_string(),
        }
    }
}

impl Settings {
    /// The documents to open at launch: the command line wins; otherwise, when
    /// *Reopen windows from last session* is on, the files from last time that
    /// still exist.
    pub fn session_paths_to_restore(&self, cli: Vec<PathBuf>) -> Vec<PathBuf> {
        if !cli.is_empty() {
            return cli;
        }
        if !self.general.quit_always_keeps_windows {
            return Vec::new();
        }
        self.last_session_documents
            .iter()
            .filter(|path| path.exists())
            .cloned()
            .collect()
    }

    /// Serialise the settings for the General pane's *Export…* — a portable
    /// JSON copy the user can keep or move to another Mac, as CotEditor's
    /// settings export does.
    pub fn to_portable_json(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec_pretty(self)
    }

    /// Parse a settings file chosen by *Import…*.
    pub fn from_portable_json(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(bytes)
    }

    /// The encoding new documents are created with.
    pub fn encoding(&self) -> TextEncoding {
        self.default_file_encoding().encoding
    }

    /// The *file* encoding new documents are created with: the codec **and**
    /// whether it is written with a byte-order mark.
    ///
    /// Upstream stores the two halves separately — `encoding` and
    /// `saveUTF8BOM` — and composes them in `EncodingManager.defaultEncoding`,
    /// which is what this does. The halves are separate because the mark is a
    /// property of the file rather than a second codec; they are read together
    /// because the picker that sets them selects a `FileEncoding`, and a
    /// document created from *Unicode (UTF-8) with BOM* must be written with the
    /// mark.
    ///
    /// The `with_utf8_bom` half is guarded by the codec, which is
    /// [`FileEncoding`]'s own invariant: upstream's getter reads
    /// `withBOM = (availableEncoding == .utf8) && saveUTF8BOM`, so a stored
    /// flag cannot leak onto an encoding that has no such mark.
    pub fn default_file_encoding(&self) -> FileEncoding {
        let encoding =
            TextEncoding::from_identifier(&self.default_encoding).unwrap_or(TextEncoding::UTF8);
        FileEncoding {
            encoding,
            with_utf8_bom: encoding == TextEncoding::UTF8 && self.edit.save_utf8_bom,
        }
    }

    /// The advanced counter's options, as the seven settings describe them.
    ///
    /// Upstream's `UserDefaults.characterCountOptions`. The normalization form
    /// is only passed on while the checkbox is on, which is what makes the
    /// checkbox mean "do not normalize" rather than "normalize to the default
    /// form" — the chosen form stays in the settings either way.
    pub fn count_options(&self) -> CharacterCountOptions {
        CharacterCountOptions {
            unit: self.count_unit,
            normalization_form: self
                .count_normalizes
                .then_some(self.count_normalization_form),
            ignores_newlines: self.count_ignores_newlines,
            ignores_whitespaces: self.count_ignores_whitespaces,
            treats_consecutive_whitespace_as_single: self
                .count_treats_consecutive_whitespace_as_single,
            encoding: TextEncoding::from_identifier(&self.count_encoding)
                .unwrap_or(TextEncoding::UTF8),
        }
    }

    /// Set both halves of the default file encoding at once.
    ///
    /// One door, because the picker selects one thing: writing them from two
    /// places is how a settings file ends up claiming "UTF-8 without a mark"
    /// while `save_utf8_bom` says otherwise.
    pub fn set_default_file_encoding(&mut self, encoding: FileEncoding) {
        self.default_encoding = encoding.encoding.identifier().to_string();
        self.edit.save_utf8_bom = encoding.with_utf8_bom;
    }

    /// The encodings the detector may try, in the order the list puts them.
    ///
    /// A `Vec` rather than the iterator [`EncodingList::encodings`] hands back,
    /// because [`DetectionOptions`] borrows a slice and that borrow has to
    /// outlive the call — so the caller owns this and hands the borrow on.
    pub fn detection_candidates(&self) -> Vec<TextEncoding> {
        self.encoding_list.encodings().collect()
    }

    /// What the detector is allowed to try, as the settings have it.
    ///
    /// The list and the *Refer to encoding declaration* switch travel together
    /// because they are the two things upstream's `DetectionOptions` carries
    /// that SubText has settings for. The lifetime is the candidates' rather
    /// than the settings', so the borrow ends where the vector does.
    pub fn detection_options<'a>(&self, candidates: &'a [TextEncoding]) -> DetectionOptions<'a> {
        DetectionOptions {
            candidates,
            respects_declaration: self.refer_to_encoding_tag,
        }
    }

    /// The indentation in force: the mode's own if it has one, the Edit pane's
    /// otherwise.
    ///
    /// This is upstream's `applyIndentOptions`: a document whose mode carries an
    /// `IndentOptions` ignores the two global defaults while it is open.
    /// Returns `(expands_tab, width)`.
    pub fn effective_indentation(&self) -> (bool, usize) {
        match self.mode.indent {
            Some(indent) => (indent.expands_tab, indent.width.clamp(1, 99)),
            None => (self.edit.auto_expand_tab, self.edit.tab_width.clamp(1, 99)),
        }
    }

    /// The whitespace one indentation step is made of.
    pub fn indent_unit(&self) -> String {
        let (uses_spaces, width) = self.effective_indentation();
        if uses_spaces {
            " ".repeat(width)
        } else {
            "\t".to_string()
        }
    }

    /// The mode a document with `syntax` uses: its own configured mode if any,
    /// the General `mode` otherwise.
    pub fn mode_for(&self, syntax: Option<&str>) -> &ModeOptions {
        syntax
            .and_then(|name| self.syntax_modes.get(name))
            .unwrap_or(&self.mode)
    }

    /// The mutable form of [`Self::mode_for`]; creating an entry copies the
    /// General mode so a new mode starts from the current defaults.
    pub fn mode_for_mut(&mut self, syntax: Option<&str>) -> &mut ModeOptions {
        match syntax {
            Some(name) => {
                let base = self.mode;
                self.syntax_modes.entry(name.to_string()).or_insert(base)
            }
            None => &mut self.mode,
        }
    }

    /// The indentation in force for a document with `syntax`: its mode's own if
    /// it has one, the Edit pane's otherwise.
    pub fn effective_indentation_for(&self, syntax: Option<&str>) -> (bool, usize) {
        match self.mode_for(syntax).indent {
            Some(indent) => (indent.expands_tab, indent.width.clamp(1, 99)),
            None => (self.edit.auto_expand_tab, self.edit.tab_width.clamp(1, 99)),
        }
    }

    /// The indentation a document with `syntax` lays its text out with: the
    /// document's own (detection or the Format menu) when it has one, otherwise
    /// [`Self::effective_indentation_for`].
    ///
    /// Upstream keeps the document's `tabWidth` / `isAutomaticTabExpansionEnabled`
    /// on its text views, so they sit above the mode's options — the opposite of
    /// the settings window's precedence, which edits the base itself.
    pub fn indentation_for(
        &self,
        syntax: Option<&str>,
        indent_override: Option<(bool, usize)>,
    ) -> (bool, usize) {
        match indent_override {
            Some((uses_spaces, width)) => (uses_spaces, width.clamp(1, 99)),
            None => self.effective_indentation_for(syntax),
        }
    }

    /// The whitespace one indentation step is made of, for `syntax`.
    pub fn indent_unit_for(&self, syntax: Option<&str>) -> String {
        let (uses_spaces, width) = self.effective_indentation_for(syntax);
        if uses_spaces {
            " ".repeat(width)
        } else {
            "\t".to_string()
        }
    }

    /// Change `syntax`'s indentation: the mode's override when it has one, the
    /// Edit pane otherwise.
    pub fn set_effective_indentation_for(
        &mut self,
        syntax: Option<&str>,
        uses_spaces: bool,
        tab_width: usize,
    ) {
        let width = tab_width.clamp(1, 99);
        if self.mode_for(syntax).indent.is_some() {
            if let Some(indent) = &mut self.mode_for_mut(syntax).indent {
                indent.expands_tab = uses_spaces;
                indent.width = width;
            }
        } else {
            self.edit.auto_expand_tab = uses_spaces;
            self.edit.tab_width = width;
        }
        self.sync_indentation();
    }

    /// The options the find bar should start from.
    pub fn find_options(&self) -> subtext_core::FindOptions {
        subtext_core::FindOptions {
            regex: self.find_regex,
            case_sensitive: self.find_case_sensitive,
            distinguish_characters_strictly: self.find_distinguish_characters_strictly,
            ignore_diacritics: self.find_ignore_diacritics,
            ignore_width: self.find_ignore_width,
            whole_word: self.find_whole_word,
            wrap_around: self.find_wrap_around,
            escape_sequences: self.find_escape_sequences,
            in_selection: false,
            singleline: self.find_regex_is_singleline,
            multiline: self.find_regex_is_multiline,
        }
    }

    /// Set the Edit pane's indentation defaults.
    ///
    /// This is where *Settings › Edit › Indentation* writes. A mode's custom
    /// values are deliberately left alone: they are an override, not a second
    /// copy of the same number, and unchecking the mode's switch should restore
    /// whatever the user last chose here.
    pub fn set_indentation(&mut self, uses_spaces: bool, tab_width: usize) {
        self.edit.auto_expand_tab = uses_spaces;
        self.edit.tab_width = tab_width.clamp(1, 99);
        self.sync_indentation();
    }

    /// Change the indentation the editor actually uses.
    ///
    /// The Format menu's *Tab Width* and *Expand Tabs* commands act on the
    /// document, which in SubText means the effective indentation. When a mode
    /// overrides it, the mode's copy is what they edit; otherwise the Edit
    /// pane's. Writing the Edit pane here while a mode overrode it would make
    /// the command look like it did nothing.
    pub fn set_effective_indentation(&mut self, uses_spaces: bool, tab_width: usize) {
        let width = tab_width.clamp(1, 99);
        if let Some(indent) = &mut self.mode.indent {
            indent.expands_tab = uses_spaces;
            indent.width = width;
        } else {
            self.edit.auto_expand_tab = uses_spaces;
            self.edit.tab_width = width;
        }
        self.sync_indentation();
    }

    /// Bring the three mirrors back into agreement with the effective value.
    pub fn sync_indentation(&mut self) {
        let (uses_spaces, width) = self.effective_indentation();
        self.uses_spaces_for_indentation = uses_spaces;
        self.auto_expand_tabs = uses_spaces;
        self.tab_width = width;
    }

    /// Where the settings file lives.
    pub fn path() -> PathBuf {
        crate::resources::config_directory().join("Settings.json")
    }

    /// Read the settings, falling back to the defaults.
    ///
    /// A corrupt file is not fatal: the user gets a working editor and their
    /// broken file is left alone rather than silently overwritten.
    ///
    /// That fallback is why **every** options struct carries its own
    /// `#[serde(default)]`, not just [`Settings`]. The container-level one only
    /// covers a missing *top-level* key; a nested object that is present but
    /// incomplete — a file written by a build with fewer fields, or by one with
    /// more — would otherwise fail to deserialize, and this method would quietly
    /// return the defaults, discarding every setting the user ever made, while
    /// leaving the file on disk so they never learn why. The same is true in
    /// reverse: adding a field to one of these structs must not make the files
    /// already on disk unreadable.
    pub fn load() -> Self {
        let path = Self::path();
        let Ok(bytes) = std::fs::read(&path) else {
            return Self::default();
        };
        let Ok(mut settings) = serde_json::from_slice::<Self>(&bytes) else {
            return Self::default();
        };
        settings.adopt_legacy_font(&bytes);
        // The mirrors are persisted, so a file written before a mode had an
        // indent override — or edited by hand — can name a width the effective
        // value no longer agrees with. Re-derive instead of trusting them.
        settings.sync_indentation();
        settings
    }

    /// Move the document font out of the two fields an older build wrote at the
    /// top level and into the Appearance pane's, which now own it.
    ///
    /// Until this build `font_family` and `font_size` were the only record of
    /// the standard font, and nothing else read them. Serde ignores keys it
    /// does not know, so a file written then still parses — but without this
    /// pass the face the user chose would silently revert to the theme's on the
    /// first launch of the new build.
    ///
    /// Two guards keep the adoption honest. The appearance section wins where
    /// it already names the key, so a file written by this build is never
    /// touched. And the legacy key has to be *present*: `font_size` used to
    /// default to `tab_width + 9`, so treating a missing one as a choice would
    /// resize every document that never set it.
    fn adopt_legacy_font(&mut self, bytes: &[u8]) {
        let Ok(raw) = serde_json::from_slice::<serde_json::Value>(bytes) else {
            return;
        };
        let Some(object) = raw.as_object() else {
            return;
        };
        let appearance = object.get("appearance").and_then(|value| value.as_object());
        let appearance_names =
            |key: &str| appearance.is_some_and(|section| section.contains_key(key));

        if !appearance_names("standard_font_family")
            && let Some(family) = object.get("font_family").and_then(|value| value.as_str())
            && !family.is_empty()
        {
            self.appearance.standard_font_family = Some(family.to_string());
        }
        if !appearance_names("standard_font_size")
            && let Some(size) = object.get("font_size").and_then(|value| value.as_f64())
        {
            let size = size as f32;
            // The old field was unbounded; a hand-edited file could name a
            // size no font has. The Appearance pane's range is 1–100.
            if size.is_finite() && (1.0..=100.0).contains(&size) {
                self.appearance.standard_font_size = size;
            }
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_vec_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(path, json)
    }

    /// Record a document in the recent list, newest first and de-duplicated.
    pub fn note_recent(&mut self, path: &std::path::Path) {
        self.recent_documents.retain(|existing| existing != path);
        self.recent_documents.insert(0, path.to_path_buf());
        self.recent_documents.truncate(20);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A settings file that names one nested field keeps every other field.
    ///
    /// This is the forward-compatibility contract: a file written by an earlier
    /// build lacks whatever fields a later build added, and a file written by a
    /// *later* build lacks nothing but must still be readable here. Both work
    /// only if each nested object has its own `#[serde(default)]` — the one on
    /// [`Settings`] covers a missing top-level key, not a missing key inside a
    /// present nested object. Without it a partial nested object fails to
    /// deserialize, [`Settings::load`] falls back to `Self::default()`, and
    /// **every setting the user ever made is silently discarded** while the
    /// file is left on disk, so they never find out why.
    #[test]
    fn a_partial_nested_object_keeps_the_other_settings() {
        let json = br#"{
            "window": { "show_sidebar": true },
            "find_result_font_size": 18.0,
            "encoding_list": ["utf-8"]
        }"#;

        let settings: Settings = serde_json::from_slice(json).expect("a partial file must parse");

        assert!(settings.window.show_sidebar, "the named field was dropped");
        assert_eq!(
            settings.find_result_font_size, 18.0,
            "a sibling top-level field was dropped"
        );
        assert_eq!(
            settings.window.show_toolbar,
            WindowOptions::default().show_toolbar,
            "an unnamed field in the same object did not take its default"
        );
        assert_eq!(
            settings.window.sidebar_width, SIDEBAR_DEFAULT_WIDTH,
            "a field this build added has no default"
        );
        assert_eq!(
            settings.encoding_list.identifiers(),
            EncodingList::from_identifiers(&[Some("utf-8")]).identifiers()
        );
        assert_eq!(
            settings.toolbar_items,
            crate::toolbar::ToolbarItemId::DEFAULT,
            "a file written before the toolbar setting existed must get the shipped toolbar"
        );
    }

    /// A file this build wrote reads back unchanged, which is the other half of
    /// the contract.
    #[test]
    fn the_defaults_round_trip() {
        let json = serde_json::to_vec(&Settings::default()).expect("serializable");
        let back: Settings = serde_json::from_slice(&json).expect("a complete file must parse");
        assert_eq!(back, Settings::default());
    }

    /// The default *file* encoding is the two halves the Format picker sets in
    /// one gesture.
    ///
    /// Upstream keeps `encoding` and `saveUTF8BOM` in separate defaults and
    /// composes them in `EncodingManager.defaultEncoding`; the composition is
    /// where the guard lives, because a settings file can be hand-edited into
    /// claiming a mark on a codec that has no such thing.
    #[test]
    fn the_default_file_encoding_pairs_the_codec_with_its_mark() {
        let mut settings = Settings::default();
        assert_eq!(
            settings.default_file_encoding(),
            FileEncoding::of(TextEncoding::UTF8)
        );

        settings.set_default_file_encoding(FileEncoding::utf8_with_bom());
        assert_eq!(
            settings.default_file_encoding(),
            FileEncoding::utf8_with_bom()
        );
        assert!(settings.edit.save_utf8_bom, "the mark half was not written");
        assert_eq!(settings.encoding(), TextEncoding::UTF8);

        // Picking another codec clears the mark: only UTF-8 has this one.
        let shift_jis = TextEncoding::from_identifier("shift_jis").expect("registered");
        settings.set_default_file_encoding(FileEncoding::of(shift_jis));
        assert!(
            !settings.edit.save_utf8_bom,
            "the mark leaked onto another codec"
        );
        assert_eq!(
            settings.default_file_encoding(),
            FileEncoding::of(shift_jis)
        );

        // …and a file that claims otherwise anyway is read with the mark
        // dropped, which is upstream's `withBOM = (availableEncoding == .utf8)
        // && saveUTF8BOM`.
        settings.edit.save_utf8_bom = true;
        assert_eq!(
            settings.default_file_encoding(),
            FileEncoding::of(shift_jis),
            "a stray flag was honoured on a codec that cannot carry a mark"
        );
    }

    #[test]
    fn every_pane_has_a_title_and_a_symbol() {
        assert_eq!(SettingsPane::ALL.len(), 9);
        for pane in SettingsPane::ALL {
            assert!(!pane.title().is_empty(), "{pane:?} has no title");
            assert!(!pane.symbol().is_empty(), "{pane:?} has no symbol");
            assert!(!pane.summary().is_empty(), "{pane:?} has no summary");
        }
        assert_eq!(SettingsPane::Shortcuts.title(), "Shortcuts");
        assert_eq!(SettingsPane::ALL[3], SettingsPane::Edit);
        assert_eq!(SettingsPane::ALL[8], SettingsPane::Integration);
    }

    /// The default encoding is stored as a spelling, not as an index, so a
    /// settings file outlives the list it was written against. Aligning the
    /// registry with upstream's took six encodings out of the menu and merged
    /// four more away; every spelling a build before that could have written
    /// still has to name the encoding it named.
    #[test]
    fn a_default_encoding_the_menu_no_longer_lists_still_resolves() {
        let mut settings = Settings::default();

        // Six entries left the menu for the unlisted tier.
        for (spelling, name) in [
            ("koi8-r", "Cyrillic (KOI8-R)"),
            ("koi8-u", "Ukrainian (KOI8-U)"),
            ("windows-1254", "Turkish (Windows Latin 5)"),
            ("windows-1257", "Baltic (Windows)"),
            ("windows-1258", "Vietnamese (Windows)"),
            ("gbk", "Chinese (GBK)"),
        ] {
            settings.default_encoding = spelling.to_string();
            assert_eq!(settings.encoding().name, name, "{spelling} was lost");
        }

        // Four identifiers were merged into the entry that survived; one of them
        // is not a WHATWG label, so it goes through the alias table.
        for (spelling, name) in [
            ("windows-latin-2", "Central European (Windows Latin 2)"),
            ("iso-8859-2", "Central European (ISO Latin 2)"),
            ("iso-8859-4", "Central European (ISO Latin 4)"),
            ("iso-8859-9", "Turkish (ISO Latin 5)"),
        ] {
            settings.default_encoding = spelling.to_string();
            assert_eq!(settings.encoding().name, name, "{spelling} was lost");
        }

        // And the fallback still stands for a spelling that names nothing.
        settings.default_encoding = "no-such-encoding".to_string();
        assert_eq!(settings.encoding(), TextEncoding::UTF8);
    }

    /// Every default upstream declares is the default this crate ships.
    ///
    /// The table comes from `DefaultSettings.swift` via `tools/snapshot-defaults.py`.
    /// This is what makes "our defaults match CotEditor's" checked: before it
    /// existed, eleven had drifted, and the tests that mentioned them asserted
    /// the drifted values, so nothing failed.
    #[test]
    fn the_defaults_match_upstream() {
        use crate::settings_upstream::UPSTREAM_DEFAULTS;

        fn snake(name: &str) -> String {
            let mut out = String::new();
            for (index, ch) in name.chars().enumerate() {
                if ch.is_uppercase() && index > 0 {
                    out.push('_');
                }
                out.extend(ch.to_lowercase());
            }
            out
        }

        let settings = Settings::default();
        let mut checked = 0;
        let mut problems = Vec::new();
        for (key, value) in UPSTREAM_DEFAULTS {
            let field = snake(key);
            // The value this crate holds for that upstream key, when it models
            // it as a plain boolean.
            let ours: Option<bool> = match field.as_str() {
                "quit_always_keeps_windows" => Some(settings.general.quit_always_keeps_windows),
                "enables_autosave_in_place" => Some(settings.general.enables_autosave_in_place),
                "suppresses_inconsistent_line_ending_alert" => {
                    Some(settings.general.suppresses_inconsistent_line_ending_alert)
                }
                "checks_updates_for_beta" => Some(settings.general.checks_updates_for_beta),
                "show_line_numbers" => Some(settings.editor.show_line_numbers),
                "show_invisibles" => Some(settings.editor.show_invisibles),
                "show_invisible_new_line" => Some(settings.editor.show_invisible_new_line),
                "show_invisible_tab" => Some(settings.editor.show_invisible_tab),
                "show_invisible_space" => Some(settings.editor.show_invisible_space),
                "show_invisible_whitespaces" => Some(settings.editor.show_invisible_whitespaces),
                "show_invisible_control" => Some(settings.editor.show_invisible_control),
                "show_indent_guides" => Some(settings.editor.show_indent_guides),
                "show_page_guide" => Some(settings.editor.show_page_guide),
                "highlight_current_line" => Some(settings.editor.highlight_current_line),
                "wrap_lines" => Some(settings.editor.wrap_lines),
                "enables_hanging_indent" => Some(settings.window.enables_hanging_indent),
                "auto_expand_tab" => Some(settings.edit.auto_expand_tab),
                "detects_indent_style" => Some(settings.edit.detects_indent_style),
                "auto_indent" => Some(settings.edit.auto_indent),
                "indent_with_tab_key" => Some(settings.edit.indent_with_tab_key),
                "auto_trims_trailing_whitespace" => {
                    Some(settings.edit.auto_trims_trailing_whitespace)
                }
                "trims_whitespace_only_lines" => Some(settings.edit.trims_whitespace_only_lines),
                "inserts_comment_delimiters_after_indent" => {
                    Some(settings.edit.inserts_comment_delimiters_after_indent)
                }
                "appends_comment_spacer" => Some(settings.edit.appends_comment_spacer),
                "auto_link_detection" => Some(settings.edit.auto_link_detection),
                "highlight_braces" => Some(settings.edit.highlight_braces),
                "highlight_selection_instance" => Some(settings.edit.highlight_selection_instance),
                _ => None,
            };
            let Some(ours) = ours else { continue };
            checked += 1;
            let expected = *value == "true";
            if ours != expected {
                problems.push(format!("{key}: upstream {value}, ours {ours}"));
            }
        }
        assert!(
            problems.is_empty(),
            "defaults drifted from CotEditor's:\n  {}",
            problems.join("\n  ")
        );
        // A checker that silently matches nothing passes everything.
        assert!(
            checked >= 25,
            "only {checked} defaults were compared; the mapping lost its keys"
        );
    }

    #[test]
    fn defaults_match_coteditor() {
        let settings = Settings::default();
        assert_eq!(settings.tab_width, 4);
        // `autoExpandTab` is false upstream, so a fresh document indents with
        // tabs until the user says otherwise.
        assert!(!settings.uses_spaces_for_indentation);
        assert_eq!(settings.default_line_ending, LineEnding::LF);
        assert!(settings.window.show_tab_bar);
        assert!(!settings.window.show_sidebar);
        assert!(settings.editor.show_line_numbers);
        // Upstream's `wrapLines` default is `true`; this test used to assert the
        // opposite, so it was guarding a wrong value rather than catching one.
        assert!(settings.editor.wrap_lines);
        assert_eq!(settings.editor.page_guide_column, 80);
        // The invisible-character defaults, likewise taken from
        // `DefaultSettings.swift`: spaces off, the other two on.
        assert!(!settings.editor.show_invisible_space);
        assert!(settings.editor.show_invisible_whitespaces);
        assert!(settings.editor.show_invisible_control);
        assert!(!settings.editor.highlight_current_line);
        // Edit pane.
        assert!(!settings.edit.auto_expand_tab);
        assert!(!settings.edit.indent_with_tab_key);
        assert!(!settings.edit.auto_link_detection);
        assert!(settings.window.enables_hanging_indent);
        // General pane.
        assert!(settings.general.quit_always_keeps_windows);
        assert!(settings.general.enables_autosave_in_place);
        assert_eq!(settings.appearance.line_height, 1.3);
        assert_eq!(settings.appearance.window_alpha, 1.0);
        assert_eq!(
            settings.general.no_document_on_launch_option,
            NoDocumentOnLaunchOption::CreateNewDocument
        );
        assert_eq!(settings.window.window_tabbing, WindowTabbing::RespectSystem);
    }

    #[test]
    fn indentation_is_written_through_one_door() {
        let mut settings = Settings::default();
        settings.set_indentation(false, 8);

        assert!(!settings.edit.auto_expand_tab);
        assert_eq!(settings.edit.tab_width, 8);
        assert!(!settings.uses_spaces_for_indentation);
        assert!(!settings.auto_expand_tabs);
        assert_eq!(settings.tab_width, 8);
        assert_eq!(settings.indent_unit(), "\t");

        // Out-of-range widths are clamped rather than stored.
        settings.set_indentation(true, 0);
        assert_eq!(settings.edit.tab_width, 1);
        settings.set_indentation(true, 1000);
        assert_eq!(settings.edit.tab_width, 99);
    }

    #[test]
    fn indent_unit_follows_the_spaces_setting() {
        let mut settings = Settings::default();
        // Upstream's `autoExpandTab: false` means the default unit is a tab.
        assert_eq!(settings.indent_unit(), "\t");
        settings.set_indentation(true, 4);
        assert_eq!(settings.indent_unit(), "    ");
    }

    #[test]
    fn a_mode_indent_override_wins_until_it_is_removed() {
        let mut settings = Settings::default();
        settings.set_indentation(true, 2);
        assert_eq!(settings.indent_unit(), "  ");

        settings.mode.indent = Some(ModeIndent {
            expands_tab: false,
            width: 8,
        });
        settings.sync_indentation();
        assert_eq!(settings.indent_unit(), "\t");
        assert_eq!(settings.tab_width, 8);

        // The Format menu edits what is in force — the override — and leaves
        // the Edit pane's defaults for when the override is removed.
        settings.set_effective_indentation(true, 4);
        assert_eq!(settings.indent_unit(), "    ");
        assert_eq!(settings.edit.tab_width, 2);

        settings.mode.indent = None;
        settings.sync_indentation();
        assert_eq!(settings.indent_unit(), "  ");
    }

    #[test]
    fn a_hand_written_mode_indent_section_gets_sane_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"mode": {"indent": {}}}"#).unwrap();
        assert_eq!(
            settings.mode.indent,
            Some(ModeIndent {
                expands_tab: true,
                width: 4
            })
        );
    }

    /// The General pane's *Export…* and *Import…* are a round trip through the
    /// portable JSON, so a copy imported on another machine is the same settings.
    #[test]
    fn per_syntax_mode_overrides_indentation_and_font() {
        let mut settings = Settings::default();
        let general_font = settings.mode.font_type;
        // No entry yet: the syntax falls back to the General mode.
        assert_eq!(settings.mode_for(Some("Swift")).font_type, general_font);
        // Editing the syntax's mode creates an isolated override.
        settings.mode_for_mut(Some("Swift")).font_type = FontType::Monospaced;
        settings.mode_for_mut(Some("Swift")).indent = Some(ModeIndent {
            expands_tab: false,
            width: 8,
        });
        assert_eq!(
            settings.mode_for(Some("Swift")).font_type,
            FontType::Monospaced
        );
        assert_eq!(
            settings.effective_indentation_for(Some("Swift")),
            (false, 8)
        );
        assert_eq!(settings.indent_unit_for(Some("Swift")), "\t");
        // The General mode is untouched.
        assert_eq!(settings.mode_for(None).font_type, general_font);
        assert_eq!(settings.mode_for(Some("Rust")).font_type, general_font);
    }

    #[test]
    fn session_restore_honours_the_setting_and_the_cli() {
        let mut settings = Settings::default();
        let existing = std::env::current_exe().expect("a current exe");
        settings.last_session_documents = vec![existing.clone(), PathBuf::from("/no/such/file")];
        // On by default — upstream's `quitAlwaysKeepsWindows` is `true` — and
        // only files that still exist are restored.
        assert_eq!(
            settings.session_paths_to_restore(Vec::new()),
            vec![existing.clone()]
        );
        settings.general.quit_always_keeps_windows = false;
        assert!(settings.session_paths_to_restore(Vec::new()).is_empty());
        settings.general.quit_always_keeps_windows = true;
        // A path on the command line wins over the session.
        let cli = vec![PathBuf::from("on-the-command-line.txt")];
        assert_eq!(settings.session_paths_to_restore(cli.clone()), cli);
    }

    #[test]
    fn document_appearance_maps_to_a_theme_mode() {
        use gpui_kit::component::ThemeMode;
        assert_eq!(DocumentAppearance::Light.theme_mode(true), ThemeMode::Light);
        assert_eq!(DocumentAppearance::Dark.theme_mode(false), ThemeMode::Dark);
        assert_eq!(DocumentAppearance::System.theme_mode(true), ThemeMode::Dark);
        assert_eq!(
            DocumentAppearance::System.theme_mode(false),
            ThemeMode::Light
        );
    }

    #[test]
    fn portable_settings_json_round_trips() {
        let mut settings = Settings::default();
        settings.edit.tab_width = 8;
        settings
            .command_shortcuts
            .insert("File > Save".into(), "ctrl-shift-s".into());
        let bytes = settings.to_portable_json().expect("serialisable");
        let restored = Settings::from_portable_json(&bytes).expect("parses");
        assert_eq!(restored, settings);
    }

    #[test]
    fn settings_round_trip_through_json() {
        let mut settings = Settings {
            find_result_font_size: 15.5,
            ..Settings::default()
        };
        settings.window.show_sidebar = true;
        settings.appearance.line_height = 1.4;
        settings.recent_documents.push(PathBuf::from("/tmp/a.txt"));
        settings.hidden_syntaxes.push("Ruby".into());
        settings
            .command_shortcuts
            .insert("File > Save".into(), "ctrl-shift-s".into());

        let json = serde_json::to_vec(&settings).unwrap();
        let restored: Settings = serde_json::from_slice(&json).unwrap();
        assert_eq!(restored, settings);
    }

    #[test]
    fn a_partial_settings_file_keeps_defaults_for_missing_keys() {
        let settings: Settings = serde_json::from_str(r#"{"tab_width": 8}"#).unwrap();
        assert_eq!(settings.tab_width, 8);
        assert_eq!(
            settings.find_result_font_size,
            Settings::default().find_result_font_size
        );
        assert_eq!(settings.appearance.window_alpha, 1.0);
    }

    /// A file from the build that kept the document font at the top level is
    /// read into the Appearance pane's fields, and a file from this build is
    /// left alone.
    ///
    /// Both halves matter. The first is a user's chosen face surviving the
    /// upgrade; the second is the upgrade not undoing a change they made in the
    /// Appearance pane since.
    #[test]
    fn the_legacy_top_level_font_is_adopted_once() {
        let legacy = br#"{"font_family": "Menlo", "font_size": 14.0}"#;
        let mut settings: Settings = serde_json::from_slice(legacy).unwrap();
        settings.adopt_legacy_font(legacy);
        assert_eq!(
            settings.appearance.standard_font_family.as_deref(),
            Some("Menlo")
        );
        assert_eq!(settings.appearance.standard_font_size, 14.0);

        // The Appearance pane's own key wins, whichever order the two appear in.
        let both = br#"{
            "font_family": "Menlo",
            "font_size": 14.0,
            "appearance": { "standard_font_family": "Helvetica", "standard_font_size": 18.0 }
        }"#;
        let mut settings: Settings = serde_json::from_slice(both).unwrap();
        settings.adopt_legacy_font(both);
        assert_eq!(
            settings.appearance.standard_font_family.as_deref(),
            Some("Helvetica")
        );
        assert_eq!(settings.appearance.standard_font_size, 18.0);

        // A missing legacy key is not a choice: `font_size` used to be derived
        // from the tab width, so adopting a default would resize documents.
        let bare = br#"{"tab_width": 8}"#;
        let mut settings: Settings = serde_json::from_slice(bare).unwrap();
        settings.adopt_legacy_font(bare);
        assert_eq!(settings.appearance.standard_font_family, None);
        assert_eq!(settings.appearance.standard_font_size, 13.0);
    }

    #[test]
    fn recent_documents_are_deduplicated_and_capped() {
        let mut settings = Settings::default();
        settings.note_recent(std::path::Path::new("/tmp/a"));
        settings.note_recent(std::path::Path::new("/tmp/b"));
        settings.note_recent(std::path::Path::new("/tmp/a"));
        assert_eq!(settings.recent_documents[0], PathBuf::from("/tmp/a"));
        assert_eq!(settings.recent_documents.len(), 2);

        for index in 0..40 {
            settings.note_recent(&PathBuf::from(format!("/tmp/file-{index}")));
        }
        assert_eq!(settings.recent_documents.len(), 20);
    }
}
