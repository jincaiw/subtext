//! # SubText
//!
//! A cross-platform plain-text editor built on [GPUI Kit], and a faithful
//! reimplementation of [CotEditor].
//!
//! CotEditor is a Cocoa document application: one `NSWindow` per document, an
//! `NSMenu` built in a storyboard, an `@objc` selector on `NSResponder` for
//! every command, and `.cotsyntax` / `.cottheme` bundles on disk for the
//! language rules and the palette. SubText keeps everything a user can see or
//! press — the menus, the shortcuts, the syntax rules, the themes, the
//! inspectors — and swaps the framework underneath.
//!
//! | CotEditor | SubText |
//! | --------- | ------- |
//! | AppKit `NSTextView` | `gpui-base`'s editor state |
//! | `Main.storyboard` `NSMenu` | [`menu`], generated from `resources/menu.json` |
//! | `@objc` selectors on `NSResponder` | [`actions`], one type per command |
//! | `keyEquivalent` in the storyboard | [`keymap`], same table, same shortcuts |
//! | `.cotsyntax` regex + tree-sitter | [`subtext_syntax`], the same bundles |
//! | `.cottheme` | [`subtext_theme`], the same files |
//!
//! ## Where the behaviour lives
//!
//! [`workspace`] owns the documents and the chrome; [`dispatch`] is the single
//! place a command name turns into behaviour; [`bridge`] is what connects the
//! typed actions to it. Nothing else decides what a command does.
//!
//! [GPUI Kit]: https://github.com/longbridge/gpui-kit
//! [CotEditor]: https://github.com/coteditor/CotEditor

pub mod actions;
#[cfg(any(target_os = "macos", test))]
pub(crate) mod apple_events;
pub(crate) mod applescript;
pub mod bridge;
pub mod color_sheet;
pub mod column_editor_sheet;
pub mod command_bar;
pub mod command_line;
pub mod command_line_tool;
pub mod console;
pub mod count_panel;
pub mod dialog_escape;
pub mod dialogs;
pub mod dispatch;
pub mod encoding_list_sheet;
pub mod file_browser;
pub mod find_panel;
pub mod folder_find;
pub mod fonts;
pub mod github;
pub mod highlighter;
pub mod http;
pub mod keymap;
pub mod localization;
pub mod menu;
#[cfg(test)]
mod menu_contract;
pub mod menus;
pub mod multiple_replace_sheet;
pub mod outline;
pub mod printing;
pub mod resources;
pub mod rmate;
pub mod scripts;
pub mod settings;
pub mod settings_window;
pub mod sharing;
pub mod snippet_pane;
pub mod snippets;
pub mod sort_sheet;
pub mod speech;
pub mod spelling;
pub mod startup;
pub mod substitutions;
pub mod surround_sheet;
pub mod text_commands;
pub mod text_commands_upstream;
pub mod toolbar;
pub mod update;
pub mod workspace;

use std::path::PathBuf;

use gpui_kit::{App, AppContext as _, WindowOptions};

use settings::Settings;
use workspace::Workspace;

pub use workspace::{load_syntaxes, load_themes};

/// The operating system GPUI thinks this build runs on.
///
/// `Keystroke::parse_with_os` needs one to resolve `secondary-`, and the two
/// places that ask — the Snippets pane's shortcut field and the key map's own
/// tests — have no `App` to read it from. The answer is the same `cfg!` the key
/// map is generated with, so the two cannot disagree about what `secondary`
/// means.
pub(crate) fn host_os() -> gpui_kit::OperatingSystem {
    if cfg!(target_os = "macos") {
        gpui_kit::OperatingSystem::Mac
    } else if cfg!(target_os = "windows") {
        gpui_kit::OperatingSystem::Windows
    } else {
        gpui_kit::OperatingSystem::Linux
    }
}

/// Start the application.
///
/// Files named on the command line are opened in the first window, which is
/// what `open -a CotEditor foo.txt` does on macOS and what every editor does
/// on the other two platforms.
pub fn run(launch: command_line::Launch) {
    run_inner(false, launch);
}

/// Start the application and print what the launch found first.
///
/// `subtext --diagnose` is the command the README asks a Linux user to run
/// when the window does not appear: it names the display environment, the
/// system and the log file, then starts normally — the log then has GPUI's own
/// adapter list and the reason the window could not open. Diagnostics go to
/// stdout so `subtext --diagnose > report.txt 2>&1` captures everything.
pub fn diagnose() {
    run_inner(true, command_line::Launch::default());
}

fn run_inner(diagnose: bool, launch: command_line::Launch) {
    // Before `application()`: constructing the platform connects to the
    // display server, and a failure there panics before any window or callback
    // exists. The logger and the panic hook are what make that failure visible
    // when the binary was started from a desktop icon.
    startup::install(diagnose);
    if diagnose {
        print!("{}", startup::report());
        use std::io::Write as _;
        let _ = std::io::stdout().flush();
    }
    // GPUI would start headless — a live process with no window — when the
    // launcher passed no display. Report that instead of leaving the user with
    // an icon that appears to do nothing.
    if let Some(problem) = startup::display_problem() {
        startup::fatal(&startup::summary_text(), &problem);
    }

    // The files the command line named, already separated from the options by
    // `command_line::parse`. Nothing is restored from the last session when a
    // launch asks for a specific document — a piped-in text or `--new` — which
    // is the script's rule too: the launch is the whole request.
    let named = launch.files.clone();
    let explicit = !named.is_empty() || launch.stdin.is_some() || launch.new_document;

    gpui_kit::application()
        // The full Lucide catalog, so the toolbar and the inspectors are not
        // limited to the component library's default subset.
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            // Before anything can ask for a URL: the platform's default client
            // refuses every request on desktop, so the update check would fail
            // with "No HttpClient available" no matter what the network says.
            http::install(cx);

            // The Apple event door, on the main thread inside the run loop that
            // dispatches it. Doing this here rather than at `main` matters: the
            // handler must exist before a script can call it, and the main
            // thread is the only one the manager answers on. The module exists
            // only on macOS (and in tests), so the call is gated rather than
            // relying on `install()`'s non-macOS stub — `cfg!` would still
            // type-check a call to a module that is not there.
            #[cfg(target_os = "macos")]
            if !apple_events::install() {
                log::warn!("scripting: no Apple event handler installed (not the main thread?)");
            }

            let resources = resources::Resources::discover();
            let syntaxes = load_syntaxes(resources.as_ref());
            let themes = load_themes(resources.as_ref());
            let settings = Settings::load();
            // The interface language, before anything is drawn. The menu bar
            // is built below, so setting it here is what makes the very first
            // frame read in the language the user last chose.
            localization::set_language(settings.language);

            // The console exists for the life of the process: a script's
            // standard error is written to it whether or not its window is
            // open, so it has to exist before the first script can run.
            console::ConsoleHandle::init(cx);

            // The highlighter factory has to be in place before the first
            // editor is built, or the first document would open unhighlighted.
            // It is keyed by language name and holds its own copy of the
            // syntax list, so the workspace keeps the manager for lookups.
            highlighter::install_factory(std::sync::Arc::new(syntaxes.all().to_vec()), cx);

            // CotEditor applies the saved theme at launch; so does the editor,
            // which means the component layer has to be told as well as the
            // text. With nothing saved the default theme is the one in force,
            // and it has to reach the component layer too — the document pane
            // paints from there, so skipping it leaves the editor black on
            // white whatever the CotEditor theme says.
            let theme = settings
                .theme
                .as_deref()
                .and_then(|name| themes.by_name(name))
                .cloned()
                .unwrap_or_else(|| themes.default_theme().clone());
            let mode = settings
                .appearance
                .document_appearance
                .theme_mode(theme.is_dark());
            gpui_kit::component::Theme::change(mode, None, cx);
            highlighter::project_theme(
                &theme,
                settings::clamp_window_alpha(settings.appearance.window_alpha),
                settings.editor.highlight_current_line,
                cx,
            );

            bridge::install(cx);
            // The keymap and the menu bar, with the saved snippets already in
            // them. The workspace rebuilds both as documents come and go; this is
            // what gives the application a menu before any window exists.
            //
            // No document is open yet, so the submenus that follow one are filled
            // with items that cannot be chosen — which is what they would be in
            // CotEditor with every document closed.
            let menu_state = menus::MenuState {
                document: None,
                gates: menus::MenuGates::default(),
                theme: settings
                    .theme
                    .clone()
                    .unwrap_or_else(|| themes.default_theme().name.clone()),
                syntaxes: syntaxes
                    .all()
                    .iter()
                    .map(|syntax| syntax.name.clone())
                    .collect(),
                hidden_syntaxes: settings.hidden_syntaxes.clone(),
                command_shortcuts: settings.command_shortcuts.clone(),
                text_editing_shortcuts: settings.text_editing_shortcuts.clone(),
                themes: themes
                    .all()
                    .iter()
                    .map(|theme| theme.name.clone())
                    .collect(),
                encoding_list: settings.encoding_list.clone(),
                snippets: settings.snippets.clone(),
                // The user's scripts, read before the first window exists so
                // that the Script menu is theirs from the first frame.
                scripts: scripts::scan(),
                // And the documents they have opened before, for the same
                // reason: File ▸ Open Recent is a list the bar has to carry from
                // the first frame, not one it grows into.
                recent_documents: settings.recent_documents.clone(),
            };
            menus::install(cx, &menu_state);

            // Reopen the last session's files when asked and nothing was named
            // on the command line; an explicit path always wins.
            let paths = if explicit {
                named.clone()
            } else {
                settings.session_paths_to_restore(named.clone())
            };
            let open_dialog_on_launch = paths.is_empty()
                && !explicit
                && matches!(
                    settings.general.no_document_on_launch_option,
                    crate::settings::NoDocumentOnLaunchOption::ShowOpenDialog
                );
            open_main_window(
                cx,
                syntaxes,
                themes,
                settings,
                paths,
                open_dialog_on_launch,
                launch,
            );
        });
}

fn open_main_window(
    cx: &mut App,
    syntaxes: subtext_syntax::SyntaxManager,
    themes: subtext_theme::ThemeManager,
    settings: Settings,
    paths: Vec<PathBuf>,
    open_dialog_on_launch: bool,
    launch: command_line::Launch,
) {
    // Upstream's document window has no title bar of its own: the toolbar is
    // drawn *in* the title bar row, with the traffic lights at its left and the
    // file name centred, which is what `NSWindowStyleMaskFullSizeContentView`
    // gives an AppKit window. `TitleBar::window_options` is the same style mask
    // for GPUI — a transparent, hidden title, the controls inset by nine points
    // — and `app_owns_titlebar_drag` hands dragging to the `TitleBar` this
    // window renders, rather than letting AppKit also treat the row as a move
    // region (which would delay every click in it by the double-click timeout).
    // The saved window size, read before `settings` is moved into the
    // constructor: the pane's dimensions and the size the last document window
    // was left at.
    let saved_size = settings.window;
    let last_size = settings.document_window_size;
    // The Appearance pane's editor opacity, applied to the window itself: an
    // opaque window draws a backing store the page cannot show through, which
    // is the difference between a translucent window and a white one.
    let window_alpha = settings::clamp_window_alpha(settings.appearance.window_alpha);

    let options = WindowOptions {
        window_min_size: Some(workspace::document_window_min_size()),
        window_background: workspace::Workspace::window_appearance(window_alpha),
        // `-g` starts the editor without taking the front: the window opens
        // behind whatever the user was doing, which is what the script's
        // `launch(background:)` asks AppKit for.
        focus: !launch.background,
        ..gpui_kit::component::TitleBar::window_options()
    };

    // What the launch adds to the window beyond its files. The constructor
    // opens the paths, so a document that comes from the command line rather
    // than a path — piped text, or `--new` with nothing to open — has to be
    // made here, in the same closure, or the window would draw a frame with
    // the wrong document in it.
    // The window's copy: the launch is still needed below for `-w`.
    let for_window = launch.clone();
    let opened = gpui_kit::open_window(options, cx, move |window, cx| {
        // Files named on the command line are opened by the constructor, not
        // after it: a starter document created here would sit beside them as a
        // second, unwanted tab.
        let workspace =
            cx.new(|cx| Workspace::new_with_paths(syntaxes, themes, settings, paths, window, cx));
        workspace.update(cx, |workspace, cx| {
            workspace.apply_launch(&for_window, window, cx);
        });
        bridge::register(workspace.downgrade(), window.window_handle(), cx);
        workspace
    });

    let (handle, workspace) = match opened {
        Ok(opened) => opened,
        // A desktop launch has no terminal, and returning from the callback
        // leaves the process in an event loop with no window — the exact
        // "clicking the icon does nothing" report. Say why, then exit.
        Err(error) => startup::fatal(
            &startup::summary_text(),
            &format!("could not open the main window: {error}"),
        ),
    };

    // `-w` keeps the process alive until this window closes, which is what lets
    // `subtext -w notes.txt` behave like `$EDITOR`: the caller waits for the
    // file to be closed. The platform already quits when the last window goes
    // on Windows and Linux; macOS deliberately keeps the application running,
    // so the wait has to be stated. `cx.quit()` is the same call the Quit item
    // makes, so unsaved work still asks.
    if launch.wait {
        let window_id = handle.window_id();
        cx.on_window_closed(move |cx, closed| {
            if closed == window_id {
                cx.quit();
            }
        })
        .detach();
    }

    // The saved size, applied to the window that just opened: by the time the
    // first frame is drawn it already has the size the user left it at.
    let _ = handle.update(cx, |_, window, _| {
        workspace::resize_window_to_saved_size(window, &saved_size, last_size);
    });

    // *Show Open Dialog* on launch: the window opens empty and asks for a file.
    if open_dialog_on_launch {
        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |workspace, cx| workspace.open_dialog(window, cx));
        });
    }

    // The daily update check, started where the application starts rather than
    // in the workspace constructor: `Workspace::new_with_paths` is also what
    // every UI test builds, and a test must not reach the network. The check
    // itself is throttled against the settings file, so launching twice in one
    // day asks GitHub once — the same schedule Sparkle keeps.
    workspace.update(cx, |workspace, cx| workspace.check_for_updates(true, cx));

    // A manual smoke for the panels no test can reach; see
    // `Workspace::panel_sweep`. `SUBTEXT_PANEL_PEEK=<n>` opens panel n and
    // stays there, so a screenshot can be taken; `SUBTEXT_PANEL_SWEEP=1` opens
    // all of them and quits. Both are debug-only.
    #[cfg(debug_assertions)]
    {
        let peek = std::env::var("SUBTEXT_PANEL_PEEK")
            .ok()
            .and_then(|value| value.parse::<u32>().ok());
        let sweep = std::env::var_os("SUBTEXT_PANEL_SWEEP").is_some();
        if peek.is_some() || sweep {
            let _ = handle.update(cx, move |_, _window, cx| {
                workspace.update(cx, |workspace, cx| match peek {
                    Some(step) => workspace.panel_peek(step, cx),
                    None => workspace.panel_sweep(cx),
                });
            });
        }
    }

    #[cfg(not(debug_assertions))]
    let _ = (handle, workspace);
}
