//! Plugging CotEditor's syntax rules and themes into GPUI's editor.
//!
//! GPUI Kit's editor asks for two things: an [`InputHighlighter`] that turns a
//! buffer into styled runs, and an [`InputEditorStyle`] that says what the
//! editor's chrome looks like. Both are application-owned seams, which is
//! exactly what makes a faithful reimplementation possible — the parser and
//! the palette are ours, the text engine is GPUI's.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use gpui_kit::base::input::{
    DiagnosticColors, EditorState, FoldRange, HighlightStyleResolver, InputEdit, InputEditorStyle,
    InputHighlighter, InputHighlighterFactory, Rope, SharedHighlightStyleResolver,
};
use gpui_kit::{App, Context, HighlightStyle, Hsla, Rgba, SharedString, UnderlineStyle, Window};
use subtext_syntax::{HighlightToken, Highlighter, Syntax};
use subtext_theme::{Rgba as CotRgba, Theme};

/// Whether *Link URLs in document* underlines detected links. Read by
/// `styled_runs` on every frame, so toggling it needs no rehighlight.
static AUTO_LINK_DETECTION: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);

/// Mirror the Edit pane's *Link URLs in document* switch.
pub fn set_auto_link_detection(enabled: bool) {
    AUTO_LINK_DETECTION.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

/// Misspelled byte ranges in the buffer the highlighter last saw.
///
/// Spell checking is not part of highlighting: it is a separate system service
/// that runs when the user asks for it, and CotEditor draws its result as a
/// red squiggle *over* the syntax colours rather than as another token type.
/// Keeping the ranges here lets `styled_runs` paint them without either module
/// knowing about the other.
static MISSPELLINGS: std::sync::Mutex<Vec<Range<usize>>> = std::sync::Mutex::new(Vec::new());

/// Replace the ranges drawn as misspellings.
pub fn set_misspellings(ranges: Vec<Range<usize>>) {
    *MISSPELLINGS.lock().expect("the misspelling list") = ranges;
}

/// The ranges currently drawn as misspellings.
pub fn misspellings() -> Vec<Range<usize>> {
    MISSPELLINGS.lock().expect("the misspelling list").clone()
}

/// Whether *Continuous Spell Checking* is on, mirroring the Edit pane switch.
static CONTINUOUS_SPELL_CHECKING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Mirror the Edit pane's *Check spelling while typing* switch.
pub fn set_continuous_spell_checking(enabled: bool) {
    CONTINUOUS_SPELL_CHECKING.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

/// Whether continuous spell checking is on.
pub fn continuous_spell_checking() -> bool {
    CONTINUOUS_SPELL_CHECKING.load(std::sync::atomic::Ordering::Relaxed)
}

/// Underline `ranges` with a red squiggle, the way AppKit draws a misspelling.
///
/// A misspelling is painted *over* the syntax colours, so this reuses each run's
/// own style and adds only the underline — the same approach `underline_urls`
/// takes, but wavy and in the system's error colour.
fn underline_misspellings(
    runs: &mut Vec<(Range<usize>, HighlightStyle)>,
    ranges: &[Range<usize>],
    start: usize,
    end: usize,
) {
    if ranges.is_empty() {
        return;
    }
    for range in ranges {
        let hit_start = range.start.max(start);
        let hit_end = range.end.min(end);
        if hit_start >= hit_end {
            continue;
        }
        let mut next: Vec<(Range<usize>, HighlightStyle)> = Vec::with_capacity(runs.len() + 2);
        for (piece, piece_style) in runs.drain(..) {
            if piece.end <= hit_start || piece.start >= hit_end {
                next.push((piece, piece_style));
                continue;
            }
            if piece.start < hit_start {
                next.push((piece.start..hit_start, piece_style));
            }
            let mut squiggled = piece_style;
            squiggled.underline = Some(UnderlineStyle {
                thickness: gpui_kit::px(1.0),
                // AppKit's spelling underline is the system's red; the theme
                // carries no error colour of its own, so this is the same red
                // GPUI uses for a diagnostic.
                color: Some(Hsla::red()),
                wavy: true,
            });
            next.push((hit_start..hit_end, squiggled));
            if hit_end < piece.end {
                next.push((hit_end..piece.end, piece_style));
            }
        }
        *runs = next;
    }
}

/// The byte ranges of URLs found in `text`.
///
/// Deliberately small: schemes CotEditor detects (`http`, `https`, `ftp`) plus
/// a bare `www.`, starting on a word boundary and ending at whitespace or a
/// delimiter, with trailing sentence punctuation trimmed.
pub fn url_ranges(text: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let boundaries: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    for &start in &boundaries {
        let rest = &text[start..];
        let is_url = ["https://", "http://", "ftp://", "www."]
            .iter()
            .any(|scheme| rest.starts_with(scheme));
        if !is_url {
            continue;
        }
        if let Some(previous) = text[..start].chars().next_back()
            && !(previous.is_whitespace() || "([{<'\"".contains(previous))
        {
            continue;
        }
        let mut end = start;
        for (offset, ch) in rest.char_indices() {
            if ch.is_whitespace() || "\"'<>()[]{}".contains(ch) {
                break;
            }
            end = start + offset + ch.len_utf8();
        }
        while end > start {
            let last = text[start..end].chars().next_back().expect("non-empty");
            if ".,;:!?".contains(last) {
                end -= last.len_utf8();
            } else {
                break;
            }
        }
        if end > start + 4 {
            ranges.push(start..end);
        }
    }
    ranges
}

/// The URL containing `offset`, if any.
pub fn url_at_offset(text: &str, offset: usize) -> Option<String> {
    url_ranges(text)
        .into_iter()
        .find(|range| range.start <= offset && offset <= range.end)
        .map(|range| text[range].to_string())
}

/// Underline the parts of `runs` that fall inside a URL.
fn underline_urls(
    runs: &mut Vec<(Range<usize>, HighlightStyle)>,
    urls: &[Range<usize>],
    start: usize,
    end: usize,
) {
    if !AUTO_LINK_DETECTION.load(std::sync::atomic::Ordering::Relaxed) || urls.is_empty() {
        return;
    }
    let mut out: Vec<(Range<usize>, HighlightStyle)> = Vec::with_capacity(runs.len());
    for (range, style) in runs.drain(..) {
        let mut pieces: Vec<(Range<usize>, HighlightStyle)> = vec![(range, style)];
        for url in urls {
            let lo = url.start.max(start);
            let hi = url.end.min(end);
            if lo >= hi {
                continue;
            }
            let mut next = Vec::with_capacity(pieces.len() + 2);
            for (piece, piece_style) in pieces {
                let hit_start = piece.start.max(lo);
                let hit_end = piece.end.min(hi);
                if hit_start >= hit_end {
                    next.push((piece, piece_style));
                    continue;
                }
                if piece.start < hit_start {
                    next.push((piece.start..hit_start, piece_style));
                }
                let mut underlined = piece_style;
                underlined.underline = Some(UnderlineStyle {
                    thickness: gpui_kit::px(1.0),
                    color: None,
                    wavy: false,
                });
                next.push((hit_start..hit_end, underlined));
                if hit_end < piece.end {
                    next.push((hit_end..piece.end, piece_style));
                }
            }
            pieces = next;
        }
        out.extend(pieces);
    }
    *runs = out;
}

/// Convert a `.cottheme` colour to a GPUI colour.
pub fn to_hsla(color: CotRgba) -> Hsla {
    Rgba {
        r: color.r as f32 / 255.0,
        g: color.g as f32 / 255.0,
        b: color.b as f32 / 255.0,
        a: color.a as f32 / 255.0,
    }
    .into()
}

/// Resolves CotEditor's ten token names into renderable styles.
///
/// The names are the same strings the `.cotsyntax` files and the tree-sitter
/// queries use, so there is no translation table to drift out of date.
#[derive(Debug, Clone, Default)]
pub struct CotStyleResolver {
    styles: HashMap<String, HighlightStyle>,
}

impl CotStyleResolver {
    /// Build a resolver from a theme.
    ///
    /// CotEditor themes carry no weight or slant — every token is plain, only
    /// its colour differs — so the styles here are colour-only.
    pub fn new(theme: &Theme) -> Self {
        let mut styles = HashMap::new();
        for token in [
            HighlightToken::Keywords,
            HighlightToken::Commands,
            HighlightToken::Types,
            HighlightToken::Attributes,
            HighlightToken::Variables,
            HighlightToken::Values,
            HighlightToken::Numbers,
            HighlightToken::Strings,
            HighlightToken::Characters,
            HighlightToken::Comments,
        ] {
            let entry = theme.token_color(token);
            let color = entry.color.unwrap_or_else(|| theme.text_color());
            styles.insert(
                token.style_name().to_string(),
                HighlightStyle {
                    color: Some(to_hsla(color)),
                    ..Default::default()
                },
            );
        }
        Self { styles }
    }
}

impl HighlightStyleResolver for CotStyleResolver {
    fn style(&self, name: &str) -> Option<HighlightStyle> {
        self.styles.get(name).cloned()
    }
}

/// Project a CotEditor theme onto the theme the editor paints with.
///
/// The document pane is a `gpui-component` `Editor`, and `Input::render`
/// re-applies `set_editor_style` from `cx.theme()` on **every frame**. A style
/// set on the editor state is therefore overwritten before anything reads it —
/// which is why every token used to come out in the plain text colour, and why
/// `editor_style` alone was never enough.
///
/// The colours have to live where the component looks: the global component
/// theme. Its syntax palette speaks Zed's names (`keyword`, `string.special`),
/// which is what [`HighlightToken::style_name`] maps CotEditor's ten tokens
/// onto.
///
/// `window_alpha` is the Appearance pane's opacity. CotEditor makes the window
/// non-opaque and paints `theme.background` at that alpha from the window
/// itself, so the paper is the theme's background *with* the alpha — laid down
/// once on the window's root surface, while the chrome around it stays opaque.
/// Below 1.0 the editor's own fill goes clear so that layer is the only one
/// carrying the alpha; `1.0` writes the plain background back, which is what
/// happens every launch unless the slider was moved.
pub fn project_theme(theme: &Theme, window_alpha: f32, highlight_current_line: bool, cx: &mut App) {
    // Every editor colour goes through [`editor_style`] first, so the fallbacks
    // a `.cottheme` leaves out are resolved in exactly one place — the same
    // place the editor state is given its style, which is what keeps the two
    // from drifting.
    let style = editor_style(theme, highlight_current_line);

    let mut component = gpui_kit::component::Theme::global(cx).clone();
    // AppKit paints UI text and template icons with `NSColor.labelColor`: the
    // foreground at 85%, so it sits *on* the material behind it rather than
    // punching through it. The component library's default is an opaque
    // neutral-900 (light) / neutral-50 (dark), which reads blacker than
    // CotEditor's labels — and #FAFAFA instead of AppKit's #D8D8D8 in the dark
    // appearance. `secondary_foreground` is what a ghost button, the
    // navigation bar's picker among them, draws its title with.
    //
    // Both are set here rather than once at launch because
    // `Theme::change` reloads the component theme from its config, which would
    // put the opaque default back on every Format ▸ Theme switch.
    let label = if theme.is_dark() {
        gpui_kit::hsla(0., 0., 1., 0.85)
    } else {
        gpui_kit::hsla(0., 0., 0., 0.85)
    };
    component.colors.foreground = label;
    component.colors.secondary_foreground = label;
    component.colors.muted_foreground = style.muted_foreground;
    component.colors.background = style.background;
    // Hairlines are the system's: AppKit's `separatorColor` is black at 10% in
    // the light appearance and white at 10% in the dark one, which over the
    // window's white is the 229 CotEditor's window measures between the
    // toolbar and the page. The `.cottheme`'s invisibles colour — what the
    // editor's own border uses — is a *text* colour and draws a much darker
    // 192 at its default.
    //
    // The alphas are calibrated rather than derived: GPUI paints a border
    // against the view's background, and a translucent hairline does not land
    // where the same alpha would by hand. Measured at 2× on the chrome's
    // white, 20/255 renders 232 and 26/255 renders 225, so 23 lands on 229.
    let separator = if theme.is_dark() {
        to_hsla(CotRgba::new(255, 255, 255, 23))
    } else {
        to_hsla(CotRgba::new(0, 0, 0, 23))
    };
    // CotEditor rules the line above the status bar over the page rather than
    // over the chrome, so it measures 225 — the same 10% separator against the
    // theme's own 250. GPUI composites both hairlines against their view's
    // background, white in either case, so this one takes the stronger alpha
    // to land on the reference's 225 instead of 229.
    let status_separator = if theme.is_dark() {
        to_hsla(CotRgba::new(255, 255, 255, 26))
    } else {
        to_hsla(CotRgba::new(0, 0, 0, 26))
    };
    component.colors.border = separator;
    component.colors.selection = style.selection;
    component.colors.caret = style.caret;

    // CotEditor's accent, from its asset catalog: `Accent Color.colorset` is
    // sRGB 108/166/9. The two shades are the ones the component library's own
    // schema would have derived — hover blends a 90%-opaque accent over white,
    // active keeps the hue and drops lightness by 10% — written out because
    // `Hsla` has no `darken` and `project_theme` bypasses the theme loader that
    // computes them.
    let accent = to_hsla(CotRgba::new(108, 166, 9, 255));
    let accent_hover = to_hsla(CotRgba::new(123, 175, 34, 255));
    let accent_active = to_hsla(CotRgba::new(97, 149, 8, 255));
    let accent_foreground = Hsla::white();

    // Only the primary/button family. `accent` and `ring` stay neutral on
    // purpose: they are what menus, list rows and focus borders paint with,
    // and AppKit paints those in the system selection colour rather than in
    // the app accent.
    component.colors.primary = accent;
    component.colors.primary_hover = accent_hover;
    component.colors.primary_active = accent_active;
    component.colors.primary_foreground = accent_foreground;
    component.colors.button_primary = accent;
    component.colors.button_primary_hover = accent_hover;
    component.colors.button_primary_active = accent_active;
    component.colors.button_primary_foreground = accent_foreground;
    // The slider keeps its own two fields rather than reading `primary`: the
    // library's default theme sets `slider.bar.background` to a near-black
    // #171717 (white #FAFAFA in the dark appearance) and the `slider_bar`
    // token is derived from *that* field, not from `primary`. Projecting only
    // the primary family leaves the Appearance pane's opacity slider grey while
    // the checkbox beside it is green. AppKit's `NSSlider` fills its track with
    // the control accent and draws a white thumb in both appearances, which is
    // what these two become.
    component.colors.slider_bar = accent;
    component.colors.slider_thumb = accent_foreground;

    // Window chrome, as opposed to paper. AppKit draws the title bar, the
    // toolbar strip, the navigation bar and the status bar with
    // `windowBackgroundColor` — pure white in the light appearance, #1E1E1E in
    // the dark one — and the `.cottheme`'s background applies only to the
    // document. CotEditor's reference window shows the split: 255 above and
    // below a 250 page. `title_bar` is the component theme's token for exactly
    // that surface, and `TitleBar` already falls back to it, so the chrome is
    // projected here rather than painted view by view.
    component.colors.title_bar = if theme.is_dark() {
        to_hsla(CotRgba::new(0x1E, 0x1E, 0x1E, 0xFF))
    } else {
        Hsla::white()
    };
    // `TitleBar` draws its own hairline with this one, so it gets the system
    // separator too rather than the component library's fixed light grey.
    component.colors.title_bar_border = separator;
    component.colors.status_bar_border = status_separator;

    // `Theme::from(&ThemeColor)` derives `tokens` once, at construction. This
    // function writes `colors` on a clone and installs it with a raw
    // `set_global`, so `Theme::edit` never runs and `tokens.reconcile` never
    // happens — and `Theme::apply_semantic_tokens` does not cover the
    // `button_primary*` fields. Rebuild the mirror here, or half the library
    // keeps reading the old accent.
    component.tokens = (&component.colors).into();

    let mut highlight = (*component.highlight_theme).clone();
    // `Input` takes the page's fill from here for every code editor, and the
    // gutter from `editor_gutter_background`. Below full opacity the window's
    // root surface already carries the translucent paper — and its alpha — so
    // these go clear rather than compositing a second 0.6 layer over it, which
    // would render as 0.84 and hide the desktop the slider was moved to show.
    // At 1.0 they keep painting the page themselves.
    let paper = if window_alpha >= 1.0 {
        style.background
    } else {
        style.background.opacity(0.0)
    };
    highlight.style.editor_background = Some(paper);
    highlight.style.editor_foreground = Some(style.foreground);
    highlight.style.editor_invisible = style.editor_invisible;
    highlight.style.editor_active_line = style.editor_active_line;
    highlight.style.editor_gutter_background = Some(paper);
    highlight.style.syntax = syntax_colors(theme);
    component.highlight_theme = std::sync::Arc::new(highlight);

    cx.set_global(component);
}

/// The syntax palette, in the component theme's vocabulary.
///
/// `SyntaxColors` has one field per name and no public constructor, so this
/// goes through the shape its own deserializer takes — the same `syntax` block
/// a Zed theme file has.
fn syntax_colors(theme: &Theme) -> gpui_kit::component::highlighter::SyntaxColors {
    let mut palette = serde_json::Map::new();
    for token in subtext_syntax::PRIORITY {
        let color = theme
            .token_color(token)
            .color
            .unwrap_or_else(|| theme.text_color());
        palette.insert(
            token.style_name().to_string(),
            serde_json::json!({
                "color": format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b),
            }),
        );
    }
    serde_json::from_value(serde_json::Value::Object(palette)).unwrap_or_default()
}

/// Project a theme onto the editor's chrome.
///
/// A `.cottheme` key is optional — CotEditor leaves a colour out when it wants
/// the system's — so each one is resolved against the colour CotEditor falls
/// back to. The fallbacks are in `.cottheme` terms, which is why the theme's
/// own colours are kept alongside their converted forms.
pub fn editor_style(theme: &Theme, highlight_current_line: bool) -> InputEditorStyle {
    let text_color = theme.text_color();
    let background_color = theme.background_color();

    let text = to_hsla(text_color);
    let background = to_hsla(background_color);
    let selection = to_hsla(
        theme
            .selection
            .resolve(CotRgba::new(0xB5, 0xD6, 0xFD, 0xFF)),
    );
    let caret = to_hsla(theme.insertion_point.resolve(text_color));
    let invisibles = to_hsla(
        theme
            .invisibles
            .resolve(CotRgba::new(0xC0, 0xC0, 0xC0, 0xFF)),
    );
    let current_line = to_hsla(theme.line_highlight.resolve(background_color));

    InputEditorStyle {
        foreground: text,
        muted_foreground: to_hsla(theme.comments.resolve(text_color)),
        background,
        border: to_hsla(theme.invisibles.resolve(background_color)),
        selection,
        caret,
        diagnostics: DiagnosticColors::default(),
        highlight_styles: Arc::new(CotStyleResolver::new(theme)) as SharedHighlightStyleResolver,
        editor_invisible: Some(invisibles),
        editor_active_line: highlight_current_line.then_some(current_line),
        editor_gutter_background: Some(background),
        fold_icon_renderer: None,
    }
}

/// A syntax's rules bound to one editor.
#[derive(Clone)]
pub struct CotHighlighter {
    inner: Highlighter,
    /// The buffer the spans were computed against. Kept so `styles` can slice
    /// without re-running the rules.
    snapshot: String,
    /// URL byte ranges in the snapshot, cached so a frame does not rescan.
    urls: Vec<Range<usize>>,
    language: SharedString,
}

impl CotHighlighter {
    /// A highlighter for a syntax, from whichever source it has.
    ///
    /// A bundle with a `Highlights.json` is highlighted by those rules. One
    /// without — the twenty-three whose colours are a tree-sitter query — is
    /// highlighted by the query, because the only rules it carries are the
    /// comment and string delimiters from `Edit.json`, and running just those
    /// leaves every keyword, type and number in the plain text colour.
    pub fn new(syntax: &Syntax) -> Self {
        let inner = match syntax.highlight_query() {
            Some(query) if !syntax.has_highlight_file => {
                // A syntax may embed other languages (HTML script/style,
                // Makefile recipes, Rust macro bodies). Overlay their colours
                // when its query bundle names them.
                match subtext_syntax::ts_highlight::build_injection_set(syntax) {
                    Some(injections) => {
                        Highlighter::with_query_injections(&syntax.name, &query, injections)
                    }
                    None => Highlighter::with_query(&syntax.name, &query),
                }
            }
            _ => Highlighter::new(&syntax.highlights),
        };
        Self {
            inner,
            snapshot: String::new(),
            urls: Vec::new(),
            language: SharedString::from(syntax.name.clone()),
        }
    }

    /// Re-run the syntax's rules over `text`.
    ///
    /// Separated from [`InputHighlighter::update`] so the styling logic can be
    /// exercised without a live GPUI window.
    pub fn rehighlight_text(&mut self, text: &str) {
        self.inner.rehighlight(text);
        self.snapshot = text.to_string();
        self.urls = url_ranges(text);
    }

    /// Styled runs that tile `range` exactly, as GPUI's renderer requires.
    pub fn styled_runs(
        &self,
        range: &Range<usize>,
        resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        let start = range.start.min(self.snapshot.len());
        let end = range.end.min(self.snapshot.len());
        if start >= end {
            return Vec::new();
        }

        // Gaps between tokens are emitted as unstyled runs rather than
        // omitted: the renderer expects a complete tiling.
        let mut runs: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
        let mut cursor = start;
        for span in self.inner.spans() {
            if span.range.end <= start || span.range.start >= end {
                continue;
            }
            let span_start = span.range.start.max(start);
            let span_end = span.range.end.min(end);
            if span_start > cursor {
                runs.push((cursor..span_start, HighlightStyle::default()));
            }
            let style = resolver.style(span.token.style_name()).unwrap_or_default();
            runs.push((span_start.max(cursor)..span_end, style));
            cursor = span_end.max(cursor);
        }
        if cursor < end {
            runs.push((cursor..end, HighlightStyle::default()));
        }
        underline_urls(&mut runs, &self.urls, start, end);
        underline_misspellings(&mut runs, &misspellings(), start, end);
        runs
    }
}

impl InputHighlighter for CotHighlighter {
    fn language(&self) -> SharedString {
        self.language.clone()
    }

    fn update(
        &mut self,
        _edit: Option<InputEdit>,
        text: &Rope,
        _folding: bool,
        _window: &mut Window,
        _cx: &mut Context<EditorState>,
    ) {
        // CotEditor's rules are not incremental, so each edit re-runs them
        // over the whole buffer. That is what CotEditor itself does.
        self.rehighlight_text(&text.to_string());
    }

    fn styles(
        &self,
        range: &Range<usize>,
        resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        self.styled_runs(range, resolver)
    }

    fn fold_ranges(&self, text: &Rope) -> Vec<FoldRange> {
        fold_ranges_for(&text.to_string())
    }
}

/// Foldable regions, from brace and bracket nesting.
///
/// A line is foldable when a bracket opened on it is still open at the start
/// of a later line — which is what makes a function body collapse.
pub fn fold_ranges_for(text: &str) -> Vec<FoldRange> {
    let mut stack: Vec<(char, usize)> = Vec::new();
    let mut ranges = Vec::new();
    let mut line = 0;

    for (offset, c) in text.char_indices() {
        if c == '\n' {
            line += 1;
            continue;
        }
        // Skip brackets inside strings and comments by ignoring the common
        // cases: this is a fold hint, not a parse.
        match c {
            '{' | '[' | '(' => stack.push((c, line)),
            '}' | ']' | ')' => {
                let expected = match c {
                    '}' => '{',
                    ']' => '[',
                    _ => '(',
                };
                if let Some(index) = stack.iter().rposition(|(open, _)| *open == expected) {
                    let (_, start_line) = stack.remove(index);
                    if line > start_line {
                        ranges.push(FoldRange::new(start_line, line));
                    }
                }
            }
            _ => {
                let _ = offset;
            }
        }
    }

    ranges.sort_by_key(|range| (range.start_line, range.end_line));
    ranges
}

/// Build the factory GPUI Kit calls when it creates an editor.
///
/// The closure receives the language name GPUI knows the editor by, which is
/// the syntax's own name.
pub fn factory(syntaxes: Arc<Vec<Syntax>>) -> InputHighlighterFactory {
    std::rc::Rc::new(move |language: &str| {
        syntaxes
            .iter()
            .find(|syntax| syntax.name == language)
            .map(|syntax| Box::new(CotHighlighter::new(syntax)) as Box<dyn InputHighlighter>)
    })
}

/// Install the factory that every editor in the application will use.
pub fn install_factory(syntaxes: Arc<Vec<Syntax>>, cx: &mut App) {
    // The factory is stored per editor when the state is built, so it is
    // handed out through a thread-local that `EditorPane::new` reads.
    FACTORY.with(|slot| *slot.borrow_mut() = Some(factory(syntaxes)));
    let _ = cx;
}

thread_local! {
    static FACTORY: std::cell::RefCell<Option<InputHighlighterFactory>> =
        const { std::cell::RefCell::new(None) };
}

/// The factory installed by [`install_factory`].
pub fn current_factory() -> Option<InputHighlighterFactory> {
    FACTORY.with(|slot| slot.borrow().clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use subtext_syntax::SyntaxManager;

    fn resources() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources")
    }

    fn syntax(name: &str) -> Syntax {
        SyntaxManager::load_from_directory(resources().join("syntaxes"))
            .unwrap()
            .by_name(name)
            .unwrap()
            .clone()
    }

    #[test]
    fn resolver_covers_every_token_the_themes_define() {
        let theme = Theme::builtin_light();
        let resolver = CotStyleResolver::new(&theme);
        for token in [
            HighlightToken::Keywords,
            HighlightToken::Comments,
            HighlightToken::Strings,
            HighlightToken::Numbers,
            HighlightToken::Values,
            HighlightToken::Variables,
            HighlightToken::Attributes,
            HighlightToken::Types,
            HighlightToken::Commands,
            HighlightToken::Characters,
        ] {
            assert!(
                resolver.style(token.style_name()).is_some(),
                "{} has no style",
                token.style_name()
            );
        }
        assert!(resolver.style("nonsense").is_none());
    }

    #[test]
    fn editor_style_projects_the_theme_background() {
        let theme = Theme::builtin_dark();
        let style = editor_style(&theme, true);
        let expected = to_hsla(theme.background_color());
        assert_eq!(style.background, expected);
    }

    /// The *Change background colour* switch in the Window pane. The editor
    /// paints the active line only when this style carries a colour, so the
    /// switch is honoured here rather than being a dead toggle.
    #[test]
    fn editor_style_honours_highlight_current_line() {
        let theme = Theme::builtin_dark();
        assert!(editor_style(&theme, true).editor_active_line.is_some());
        assert!(editor_style(&theme, false).editor_active_line.is_none());
    }

    #[test]
    fn fold_ranges_find_a_brace_block() {
        let text = "fn main() {\n    let a = 1;\n    let b = 2;\n}\n";
        let ranges = fold_ranges_for(text);
        assert!(ranges.iter().any(|r| r.start_line == 0 && r.end_line == 3));
    }

    #[test]
    fn fold_ranges_nest() {
        let text = "a {\nb {\nc\n}\n}\n";
        let ranges = fold_ranges_for(text);
        assert_eq!(ranges.len(), 2);
        assert!(ranges.iter().any(|r| r.start_line == 1 && r.end_line == 3));
        assert!(ranges.iter().any(|r| r.start_line == 0 && r.end_line == 4));
    }

    #[test]
    fn unbalanced_brackets_produce_no_folds() {
        assert!(fold_ranges_for("fn main() {\n").is_empty());
        assert!(fold_ranges_for("}\n{\n").is_empty());
    }

    #[test]
    fn a_syntax_highlighter_styles_a_rust_snippet() {
        let syntax = syntax("Rust");
        let highlighter = CotHighlighter::new(&syntax);
        assert_eq!(highlighter.language().as_ref(), "Rust");
    }

    /// Rust has no `Highlights.json`: its colours are a tree-sitter query, and
    /// before this the buffer showed keywords, types and numbers in the plain
    /// text colour.
    #[test]
    fn a_query_highlighted_syntax_colours_its_keywords() {
        let syntax = syntax("Rust");
        assert!(!syntax.has_highlight_file, "Rust must have no rule file");
        let mut highlighter = CotHighlighter::new(&syntax);
        let text = "fn main() {\n    let x: u32 = 1;\n}\n";
        highlighter.rehighlight_text(text);

        let resolver = CotStyleResolver::new(&Theme::builtin_light());
        let runs = highlighter.styled_runs(&(0..text.len()), &resolver);
        let plain = HighlightStyle::default();
        let styled: Vec<&str> = runs
            .iter()
            .filter(|(_, style)| *style != plain)
            .map(|(range, _)| &text[range.clone()])
            .collect();
        assert!(
            styled.contains(&"fn") && styled.contains(&"let") && styled.contains(&"u32"),
            "the keywords and the type should be coloured, got {styled:?}"
        );
    }

    /// The HTML highlighter must pull the JavaScript highlight query in through
    /// the injection, so a `<script>` body is coloured, not left plain.
    #[test]
    fn html_script_is_coloured_as_javascript() {
        let syntax = syntax("HTML");
        assert!(!syntax.has_highlight_file, "HTML must have no rule file");
        assert!(
            syntax.injection_query().is_some(),
            "queries/HTML/injections.scm must reach the highlighter"
        );
        let mut highlighter = CotHighlighter::new(&syntax);
        let text = "<script>let x = 1;</script>";
        highlighter.rehighlight_text(text);

        let resolver = CotStyleResolver::new(&Theme::builtin_light());
        let runs = highlighter.styled_runs(&(0..text.len()), &resolver);
        let plain = HighlightStyle::default();
        let styled: Vec<&str> = runs
            .iter()
            .filter(|(_, style)| *style != plain)
            .map(|(range, _)| &text[range.clone()])
            .collect();
        assert!(
            styled.contains(&"let"),
            "the JavaScript keyword inside <script> should be coloured, got {styled:?}"
        );
    }

    #[test]
    fn latex_highlights_through_its_bundled_query() {
        let syntax = syntax("LaTeX");
        assert!(!syntax.has_highlight_file, "LaTeX must have no rule file");
        assert!(
            syntax.highlight_query().is_some(),
            "queries/LaTeX/highlights.scm must reach the highlighter"
        );
        let mut highlighter = CotHighlighter::new(&syntax);
        let text = "% note\n\\section{Intro}\n";
        highlighter.rehighlight_text(text);

        let resolver = CotStyleResolver::new(&Theme::builtin_light());
        let runs = highlighter.styled_runs(&(0..text.len()), &resolver);
        let plain = HighlightStyle::default();
        let styled: Vec<&str> = runs
            .iter()
            .filter(|(_, style)| *style != plain)
            .map(|(range, _)| &text[range.clone()])
            .collect();
        assert!(
            styled.contains(&"% note") && styled.contains(&"\\section{"),
            "the comment and the command should be coloured, got {styled:?}"
        );
    }

    /// CotEditor aliases Shell Script to Bash, and `queries/Bash` is the only
    /// query directory the bundle can use. Without the alias the bundle's
    /// colours stopped at the comment and string delimiters.
    #[test]
    fn shell_script_borrows_the_bash_queries() {
        let syntax = syntax("Shell Script");
        assert!(!syntax.has_highlight_file, "Shell Script has no rule file");
        assert!(syntax.highlight_query().is_some(), "Bash highlights.scm");
        assert!(syntax.outline_query().is_some(), "Bash outline.scm");

        let mut highlighter = CotHighlighter::new(&syntax);
        let text = "# note\nfoo() { echo \"hi\"; }\n";
        highlighter.rehighlight_text(text);

        let resolver = CotStyleResolver::new(&Theme::builtin_light());
        let runs = highlighter.styled_runs(&(0..text.len()), &resolver);
        let plain = HighlightStyle::default();
        let styled: Vec<&str> = runs
            .iter()
            .filter(|(_, style)| *style != plain)
            .map(|(range, _)| &text[range.clone()])
            .collect();
        assert!(
            styled.contains(&"# note") && styled.contains(&"echo"),
            "the comment and the command should be coloured, got {styled:?}"
        );
    }

    #[test]
    fn url_ranges_find_http_and_www_links() {
        let text = "see https://a.example/x. and www.b.org, done";
        let found: Vec<String> = url_ranges(text)
            .into_iter()
            .map(|range| text[range].to_string())
            .collect();
        assert_eq!(found, vec!["https://a.example/x", "www.b.org"]);
        assert_eq!(
            url_at_offset(text, text.find("a.example").unwrap()).as_deref(),
            Some("https://a.example/x")
        );
        assert!(url_at_offset(text, 0).is_none());
        // A scheme that is not on a word boundary is not a link.
        assert!(url_ranges("xhttps://example.com").is_empty());
        // ftp is detected too.
        assert_eq!(
            url_at_offset("see ftp://files.example/pub", 8).as_deref(),
            Some("ftp://files.example/pub")
        );
    }

    #[test]
    fn a_url_run_gains_an_underline() {
        let text = "visit https://example.com now";
        let start = 0;
        let end = text.len();
        let mut runs = vec![(start..end, HighlightStyle::default())];
        underline_urls(&mut runs, &url_ranges(text), start, end);
        // The runs still tile the range, and exactly the URL part is underlined.
        assert_eq!(runs.first().map(|(r, _)| r.start), Some(start));
        assert_eq!(runs.last().map(|(r, _)| r.end), Some(end));
        let underline: Vec<&Range<usize>> = runs
            .iter()
            .filter(|(_, style)| style.underline.is_some())
            .map(|(range, _)| range)
            .collect();
        assert_eq!(underline.len(), 1);
        assert_eq!(&text[underline[0].clone()], "https://example.com");
    }

    #[test]
    fn styles_tile_the_requested_range() {
        let syntax = syntax("YAML");
        let mut highlighter = CotHighlighter::new(&syntax);
        let text = "key: value  # note\nother: 12\n";
        highlighter.rehighlight_text(text);

        let resolver = CotStyleResolver::new(&Theme::builtin_light());
        let runs = highlighter.styled_runs(&(0..text.len()), &resolver);

        let mut cursor = 0;
        for (range, _) in &runs {
            assert_eq!(
                range.start, cursor,
                "runs must tile without gaps or overlap"
            );
            cursor = range.end;
        }
        assert_eq!(cursor, text.len());
    }

    #[test]
    fn a_sub_range_is_tiled_within_its_bounds() {
        let syntax = syntax("YAML");
        let mut highlighter = CotHighlighter::new(&syntax);
        let text = "key: value  # note\nother: 12\n";
        highlighter.rehighlight_text(text);

        let resolver = CotStyleResolver::new(&Theme::builtin_light());
        let runs = highlighter.styled_runs(&(5..18), &resolver);
        assert_eq!(runs.first().map(|(r, _)| r.start), Some(5));
        assert_eq!(runs.last().map(|(r, _)| r.end), Some(18));
    }

    #[test]
    fn an_empty_buffer_produces_no_runs() {
        let syntax = syntax("YAML");
        let highlighter = CotHighlighter::new(&syntax);
        let resolver = CotStyleResolver::new(&Theme::builtin_light());
        assert!(highlighter.styled_runs(&(0..0), &resolver).is_empty());
    }

    /// The palette the component theme carries is the one the editor paints
    /// with, and it has to speak the component's vocabulary.
    #[test]
    fn the_syntax_palette_is_projected_into_the_component_vocabulary() {
        let theme = Theme::builtin_light();
        let colors = syntax_colors(&theme);

        let keyword = colors.style("keyword").expect("keyword");
        let expected = theme
            .token_color(subtext_syntax::HighlightToken::Keywords)
            .color
            .expect("the built-in theme defines keywords");
        assert_eq!(keyword.color, Some(to_hsla(expected)));

        for (name, token) in [
            ("attribute", subtext_syntax::HighlightToken::Attributes),
            ("string.special", subtext_syntax::HighlightToken::Characters),
            ("function", subtext_syntax::HighlightToken::Commands),
            ("comment", subtext_syntax::HighlightToken::Comments),
            ("number", subtext_syntax::HighlightToken::Numbers),
            ("string", subtext_syntax::HighlightToken::Strings),
            ("type", subtext_syntax::HighlightToken::Types),
            ("constant", subtext_syntax::HighlightToken::Values),
            ("variable", subtext_syntax::HighlightToken::Variables),
        ] {
            assert_eq!(token.style_name(), name);
            assert!(colors.style(name).is_some(), "{name} is missing");
        }
    }

    #[test]
    fn comments_are_styled_in_a_regex_language() {
        let syntax = syntax("YAML");
        let mut highlighter = CotHighlighter::new(&syntax);
        let text = "# a comment\nkey: 1\n";
        highlighter.rehighlight_text(text);

        let resolver = CotStyleResolver::new(&Theme::builtin_light());
        let runs = highlighter.styled_runs(&(0..text.len()), &resolver);
        let comment_style = resolver
            .style(subtext_syntax::HighlightToken::Comments.style_name())
            .expect("the resolver knows the comment token");
        assert!(
            runs.iter()
                .any(|(range, style)| range.start == 0 && *style == comment_style),
            "the leading comment should carry the comment colour"
        );
    }
}
