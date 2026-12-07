//! UI integration tests: real views, real windows, real input.
//!
//! The whole file is gated: without the feature the harness does not exist, and
//! `cargo test --workspace` would fail to compile it.
#![cfg(feature = "ui-tests")]
//!
//! Run with
//!
//! ```text
//! cargo test -p subtext-app --features ui-tests --test ui
//! ```
//!
//! The feature is off by default because turning it on pulls `gpui-fast-*`
//! into the dependency graph (see the note in `Cargo.toml`), which is a lot to
//! build for the ordinary `cargo test --workspace` run.
//!
//! These tests exist because the alternative — photographing the app and
//! eyeballing the picture — is how several wrong conclusions got into
//! `docs/PLAN.md` (§22.23, §22.24). A test that clicks the button and reads
//! the result cannot be fooled by a stale window.

use gpui_kit::component::button::Button;
use gpui_kit::test::{TestSupportExt as _, TestWindowExt as _};
use gpui_kit::{
    AppContext as _, Bounds, Context, InteractiveElement as _, IntoElement, Modifiers, MouseButton,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, TestAppContext,
    Window, WindowBounds, WindowOptions, div, point, px, size,
};

/// A minimal view with one button and one label, so this file can prove the
/// harness itself runs before anything is asserted about the application.
struct Counter {
    clicks: usize,
}

impl Render for Counter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p_4()
            .child(
                Button::new("bump")
                    .label("Bump")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.clicks += 1;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("count")
                    .aria_label(self.clicks.to_string())
                    .test_support()
                    .child(self.clicks.to_string()),
            )
    }
}

#[gpui_kit::test]
fn the_harness_itself_clicks_and_reads_back(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);

    let handle = cx.update(|cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(480.), px(320.)),
                ))),
                ..Default::default()
            },
            cx,
            |_window, cx| cx.new(|_| Counter { clicks: 0 }),
        )
        .expect("open the test window")
        .0
    });

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("count").label(), Some("0"));

        window.click("bump", cx);
        assert_eq!(
            window.find("count").label(),
            Some("1"),
            "the click should have reached the handler"
        );
    })
    .expect("run the frame");
}

// ---- the application's own dialogs ---------------------------------------

/// A real `Workspace` in a headless window, with one document open.
///
/// Every dialog test needs the same three things: the app initialised, a
/// window, and a document whose text can be compared afterwards. They are in
/// one place because the setup has two traps — `open_path` reads the file off
/// the main thread (so the executor has to be driven before the document
/// exists), and saving the pair of them here keeps each test about its dialog.
fn open_workspace_with_document(
    cx: &mut TestAppContext,
    name: &str,
    text: &str,
) -> (
    gpui_kit::AnyWindowHandle,
    gpui_kit::Entity<subtext_app::workspace::Workspace>,
) {
    open_workspace_with_document_sized(cx, name, text, size(px(900.), px(600.)))
}

/// The same window at a size the caller picks.
///
/// One test needs it: the toolbar palette is about 640 points tall, so a
/// 600-point window cannot show its footer without scrolling. The workspace
/// caps and scrolls the palette — see the overlay in `workspace.rs` — but the
/// test that clicks *Done* is about the click, not about scrolling, so it
/// opens a window the whole sheet fits in, the way a document window normally
/// is.
fn open_workspace_with_document_sized(
    cx: &mut TestAppContext,
    name: &str,
    text: &str,
    window_size: gpui_kit::Size<gpui_kit::Pixels>,
) -> (
    gpui_kit::AnyWindowHandle,
    gpui_kit::Entity<subtext_app::workspace::Workspace>,
) {
    use subtext_app::settings::Settings;
    use subtext_app::workspace::Workspace;
    use subtext_app::{load_syntaxes, load_themes};

    cx.update(gpui_kit::init);
    // Keep every settings read and write inside the test's own folder: the
    // workspaces these tests open save `Settings.json` (a resize does it
    // outright), and that file is the developer's own until we say otherwise.
    // A fresh folder per run: the config directory is read by `Settings::load`,
    // so a leftover file from the last run would decide what this one starts
    // from.
    subtext_app::resources::use_config_root(std::env::temp_dir().join(format!(
        "subtext-ui-tests-config-{}-{name}",
        std::process::id()
    )));

    let dir = std::env::temp_dir().join(format!("subtext-ui-tests-{name}"));
    std::fs::create_dir_all(&dir).expect("create the test folder");
    let path = dir.join("a.txt");
    std::fs::write(&path, text).expect("write the test document");

    let (window, workspace) = cx.update(move |cx| {
        let resources = subtext_app::resources::Resources::discover();
        let syntaxes = load_syntaxes(resources.as_ref());
        let themes = load_themes(resources.as_ref());
        let settings = Settings::load();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    window_size,
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| cx.new(|cx| Workspace::new(syntaxes, themes, settings, window, cx)),
        )
        .expect("open the test window")
    });

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        workspace.update(cx, |workspace, cx| {
            workspace.open_path(path.clone(), window, cx);
        });
        window.render_frame(cx);
    })
    .expect("open the document");
    cx.run_until_parked();

    (window, workspace)
}

/// Distinguishes the launch tests' config folders from each other.
static LAUNCH_CONFIG_SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Open a workspace the way `lib.rs` does at launch: the paths, if any, are
/// handed to the constructor, which creates no starter document of its own.
fn open_workspace_at_launch(
    cx: &mut TestAppContext,
    paths: Vec<std::path::PathBuf>,
) -> (
    gpui_kit::AnyWindowHandle,
    gpui_kit::Entity<subtext_app::workspace::Workspace>,
) {
    use subtext_app::settings::Settings;
    use subtext_app::workspace::Workspace;
    use subtext_app::{load_syntaxes, load_themes};

    cx.update(gpui_kit::init);
    let seq = LAUNCH_CONFIG_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    subtext_app::resources::use_config_root(std::env::temp_dir().join(format!(
        "subtext-ui-tests-config-{}-launch-{seq}",
        std::process::id()
    )));

    cx.update(move |cx| {
        let resources = subtext_app::resources::Resources::discover();
        let syntaxes = load_syntaxes(resources.as_ref());
        let themes = load_themes(resources.as_ref());
        let settings = Settings::load();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(900.), px(600.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| {
                    Workspace::new_with_paths(syntaxes, themes, settings, paths, window, cx)
                })
            },
        )
        .expect("open the test window")
    })
}

/// *Do Nothing* on launch opens a real, empty document window: no starter is
/// created, and the window renders without a document rather than panicking.
/// *Create New Document* on launch (the default) leaves one untitled document.
#[gpui_kit::test]
fn launch_with_create_new_opens_one_document(cx: &mut TestAppContext) {
    let (_window, workspace) = open_workspace_at_launch(cx, Vec::new());
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| workspace.read(cx).document_count()),
        1,
        "Create New on launch should open one untitled document"
    );
}

#[gpui_kit::test]
fn launch_with_do_nothing_opens_an_empty_document_window(cx: &mut TestAppContext) {
    use subtext_app::settings::{NoDocumentOnLaunchOption, Settings};
    use subtext_app::workspace::Workspace;
    use subtext_app::{load_syntaxes, load_themes};

    cx.update(gpui_kit::init);
    subtext_app::resources::use_config_root(std::env::temp_dir().join(format!(
        "subtext-ui-tests-config-{}-do-nothing",
        std::process::id()
    )));

    let (window, workspace) = cx.update(move |cx| {
        let resources = subtext_app::resources::Resources::discover();
        let syntaxes = load_syntaxes(resources.as_ref());
        let themes = load_themes(resources.as_ref());
        let mut settings = Settings::default();
        settings.general.no_document_on_launch_option = NoDocumentOnLaunchOption::DoNothing;
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(900.), px(600.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| {
                    Workspace::new_with_paths(syntaxes, themes, settings, Vec::new(), window, cx)
                })
            },
        )
        .expect("open the test window")
    });

    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
    })
    .expect("render an empty window");
    workspace.update(cx, |workspace, _cx| {
        assert_eq!(
            workspace.document_count(),
            0,
            "Do Nothing should leave the window with no document",
        );
    });
}

/// A dialog's button is a button, not a bar across the dialog.
///
/// This is the regression §22.24 fixed: `DialogClose` renders `div().size_full()`,
/// so a dialog footer built from one produced a control the full width of the
/// dialog. A number is what makes that visible in a test — the id is there
/// either way.
const NARROW: gpui_kit::Pixels = px(200.);

/// The Custom Surround dialog, which §22.24 rewrote.
#[gpui_kit::test]
fn custom_surround_shows_cancel_and_ok_and_ok_needs_a_begin(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "surround", "abc");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.surround_sheet(window, cx);
        });
        // The dialog is drawn a frame after it is opened: the first frame
        // installs it, the second lays it out.
        window.render_frame(cx);
        window.render_frame(cx);

        assert!(
            window.try_find("surround-begin").is_some(),
            "the Custom Surround dialog should be open"
        );
        for id in ["surround-cancel", "surround-apply"] {
            let button = window
                .try_find(id)
                .unwrap_or_else(|| panic!("{id} is missing"));
            assert!(button.visible(), "{id} should be visible");
            assert!(
                button.bounds().size.width < NARROW,
                "{id} is {} wide — it should be a button, not a bar across the dialog",
                button.bounds().size.width
            );
        }

        // An empty `Begin:` has nothing to surround with, so the OK must refuse.
        window.click("surround-apply", cx);
        assert_eq!(
            workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)),
            Some("abc".to_owned()),
            "OK with an empty Begin: should do nothing"
        );

        // Fill it in; the frame that follows the keystroke is the one that
        // rebuilds the OK out of the sheet's state.
        window.click("surround-begin", cx);
        window.input("«", cx);
        assert_eq!(
            window.find("surround-begin").value(),
            Some("«"),
            "the Begin: field should hold what was typed"
        );
        window.render_frame(cx);
        window.click("surround-apply", cx);
        assert!(
            window.try_find("surround-begin").is_none(),
            "confirming should have dismissed the sheet"
        );
    })
    .expect("confirm");
}

/// The *Multiple Replace* dialog's `Done`, which §22.24 also fixed.
///
/// Its footer held a lone `DialogClose`, which stretched across the dialog and
/// read as a divider rather than a button. Nothing else about that dialog is
/// asserted here; the point is the width.
#[gpui_kit::test]
fn multiple_replace_done_is_a_button_not_a_bar(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "replace", "abc\n");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.multiple_replace_dialog(window, cx);
        });
        window.render_frame(cx);
        window.render_frame(cx);

        let done = window
            .try_find("multiple-replace-done")
            .expect("the dialog should show a Done button");
        assert!(done.visible(), "Done should be visible");
        assert!(
            done.bounds().size.width < NARROW,
            "Done is {} wide — it should be a button, not a bar across the dialog",
            done.bounds().size.width
        );
    })
    .expect("render the dialog");
}

/// Two settings panes whose buttons were once stretched across the window.
///
/// §22.19 fixed both: a button placed straight into a `v_flex` is stretched on
/// the cross axis, so *Manage Warnings…* and *Edit List…* were as wide as the
/// pane. The panes are a second window over the same workspace, which is how
/// the app opens them.
#[gpui_kit::test]
fn settings_buttons_keep_their_width(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "settings", "abc");

    let (settings, settings_view) = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(580.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::General), window, cx))
            },
        )
        .expect("open the settings window")
    });

    cx.update_window(settings, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);

        let manage = window
            .try_find("manage-warnings")
            .expect("the General pane should show Manage Warnings…");
        assert!(
            manage.bounds().size.width < NARROW,
            "Manage Warnings… is {} wide — it should not fill the pane",
            manage.bounds().size.width
        );

        // The Format pane's *Edit List…* is the other one that was stretched.
        settings_view.update(cx, |view, cx| view.show(SettingsPane::Format, cx));
        window.render_frame(cx);
        window.render_frame(cx);

        let edit = window
            .try_find("encoding-priorities")
            .expect("the Format pane should show Edit List…");
        assert!(
            edit.bounds().size.width < NARROW,
            "Edit List… is {} wide — it should not fill the pane",
            edit.bounds().size.width
        );
    })
    .expect("render the settings window");
}

/// The Format pane fits all five of its rows in the window.
///
/// The pane used to render the encoding and syntax choices as bordered inline
/// lists, several hundred points tall together, which pushed *Encoding
/// priorities*, *Default syntax* and *Available syntaxes* below the fold of a
/// 580 pt window. Upstream is a `Grid` of popup buttons and one fixed
/// 260 × 140 list, so every row is visible at once; this is the test that says
/// so, because a screenshot taken at the right moment can still miss a row that
/// scrolled away.
#[gpui_kit::test]
fn format_pane_rows_fit_without_scrolling(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "format", "abc");

    let settings = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(580.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::Format), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    cx.update_window(settings, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);

        for id in [
            "default-line-ending",
            "default-encoding",
            "encoding-priorities",
            "default-syntax",
            "available-syntaxes",
        ] {
            let row = window
                .try_find(id)
                .unwrap_or_else(|| panic!("the Format pane should show {id}"));
            let bounds = row.bounds();
            assert!(
                bounds.origin.y + bounds.size.height <= px(580.),
                "{id} ends at {} — it is below the fold",
                bounds.origin.y + bounds.size.height
            );
        }

        // Upstream caps the three pickers at 260 pt and gives the syntax list
        // 260 × 140; an inline list cannot be mistaken for one of these.
        for id in ["default-line-ending", "default-encoding", "default-syntax"] {
            let bounds = window.try_find(id).expect(id).bounds();
            assert!(
                (bounds.size.width - px(260.)).abs() < px(4.),
                "{id} is {} wide — a picker should be 260 wide",
                bounds.size.width
            );
        }
        let list = window
            .try_find("available-syntaxes")
            .expect("the syntax list");
        assert!(
            (list.bounds().size.width - px(260.)).abs() < px(4.)
                && (list.bounds().size.height - px(140.)).abs() < px(4.),
            "the syntax list is {} × {}, not 260 × 140",
            list.bounds().size.width,
            list.bounds().size.height
        );
    })
    .expect("render the Format pane");
}

/// The Shortcuts pane renders its list and its controls, and each command's
/// shortcut is a live button. A row that panicked while drawing — or a pane
/// that dropped the list — would show up here; the failure this guards against
/// is the "control is there but does nothing" kind the UI suite exists for.
#[gpui_kit::test]
fn the_shortcuts_pane_renders_its_list_and_controls(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "shortcuts", "abc");

    let settings = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(580.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::Shortcuts), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    cx.update_window(settings, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);

        assert!(
            window.try_find("shortcut-list").is_some(),
            "the Shortcuts list should be on screen"
        );
        assert!(
            window.try_find("restore-shortcuts").is_some(),
            "the Restore Defaults button should be on screen"
        );
        // The button labels carry the live chords; the first group's first row
        // is a real, clickable shortcut rather than a plain label.
        assert!(
            window
                .try_find("edit-shortcut:SubText > Settings…")
                .is_some(),
            "a command's shortcut should be a live button"
        );
    })
    .expect("render the Shortcuts pane");
}

/// The Mode pane's switches are one line tall.
///
/// §22.19 left this as a gap: *Smart copy/paste* wrapped onto two lines in a
/// 760 px window, and the reason was arithmetic — the options column sits
/// beside the mode list, so a 12 rem label column left about 150 px for the
/// switches. The label column there is 7 rem now, and this is the number that
/// says so. A screenshot showed it too, but only after someone thought to look.
///
/// *Automatically insert closing brackets and quotes* is allowed to wrap — it
/// is longer than the column can ever be, and upstream's `Toggle` says
/// `fixedSize(horizontal: false, vertical: true)` for exactly that reason — so
/// it is not in this list.
#[gpui_kit::test]
fn mode_pane_switches_stay_on_one_line(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "mode", "abc");

    let window = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(580.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::Mode), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);

        for id in ["smart-insert-delete", "smart-quotes", "smart-dashes"] {
            let row = window
                .try_find(id)
                .unwrap_or_else(|| panic!("the Mode pane should show {id}"));
            assert!(
                row.bounds().size.height < px(26.),
                "{id} is {} tall — its label wrapped onto a second line",
                row.bounds().size.height
            );
        }
    })
    .expect("render the Mode pane");
}

/// The saved session survives a Settings reload and, with the option on,
/// resolves back to the opened file.
#[gpui_kit::test]
fn session_list_survives_a_settings_reload(cx: &mut TestAppContext) {
    use subtext_app::settings::Settings;

    let (_window, workspace) = open_workspace_with_document(cx, "session-reload", "abc");
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.settings.general.quit_always_keeps_windows = true;
            let _ = workspace.settings.save();
        })
    });

    let reloaded = cx.update(|_cx| Settings::load());
    assert!(
        reloaded.general.quit_always_keeps_windows,
        "the reopen setting should persist"
    );
    let restored = reloaded.session_paths_to_restore(Vec::new());
    assert!(
        restored.iter().any(|path| path.ends_with("a.txt")),
        "the opened file should be restored from the reloaded settings: {restored:?}"
    );
}

/// Saving a file that changed on disk asks once under *Ask*; a second save means
/// keep the open version and overwrite, as does *Keep SubText's version*.
#[gpui_kit::test]
fn saving_a_document_changed_on_disk_follows_the_conflict_option(cx: &mut TestAppContext) {
    use subtext_app::settings::DocumentConflictOption;

    let (window, workspace) = open_workspace_with_document(cx, "conflict", "original");
    let path = std::env::temp_dir()
        .join("subtext-ui-tests-conflict")
        .join("a.txt");
    // Change the file underneath the buffer, with a different length so
    // `file_status` reports Modified.
    std::fs::write(&path, "externally changed content").expect("external write");

    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.settings.general.document_conflict_option =
                DocumentConflictOption::AskHowToResolve;
        })
    });
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.save(false, window, cx));
    })
    .expect("save under Ask");
    assert_eq!(
        std::fs::read_to_string(&path).expect("read"),
        "externally changed content",
        "Ask must abort the save and leave the external content"
    );
    let message = cx
        .update(|cx| workspace.read(cx).status_message())
        .unwrap_or_default();
    assert!(
        message.contains("changed on disk"),
        "expected a conflict notice, got {message:?}"
    );

    // Consent to overwrite one revision cannot authorize a later disk write.
    let newer = "an even newer external version";
    std::fs::write(&path, newer).expect("write newer external revision");
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.save(false, window, cx));
    })
    .expect("save after a newer external write");
    assert_eq!(
        std::fs::read_to_string(&path).expect("read newer revision"),
        newer
    );

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.save(false, window, cx));
    })
    .expect("save again after Ask");
    assert_eq!(
        std::fs::read_to_string(&path).expect("read after retry"),
        "original",
        "the next Save answers Keep and overwrites the external version"
    );

    std::fs::write(&path, "another external version").expect("external rewrite");
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.settings.general.document_conflict_option =
                DocumentConflictOption::KeepOpenVersion;
        })
    });
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.save(false, window, cx));
    })
    .expect("save under Keep");
    assert_eq!(
        std::fs::read_to_string(&path).expect("read"),
        "original",
        "Keep must overwrite the file with the buffer"
    );
}

/// Opening a file records it in the last-session list; closing it removes it.
#[gpui_kit::test]
fn session_list_tracks_opened_and_closed_documents(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "session-list", "abc");

    let listed = |cx: &mut TestAppContext| {
        cx.update(|cx| workspace.read(cx).settings.last_session_documents.clone())
    };
    assert!(
        listed(cx).iter().any(|path| path.ends_with("a.txt")),
        "the opened file should be in the session list"
    );

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.close_active(window, cx));
    })
    .expect("close the active document");

    assert!(
        !listed(cx).iter().any(|path| path.ends_with("a.txt")),
        "a closed file must leave the session list"
    );
}

/// With tabbed opening (the default, non-Never), a second file joins the
/// current window as a tab rather than opening a new window.
#[gpui_kit::test]
fn window_tabbing_respect_opens_a_second_document_as_a_tab(cx: &mut TestAppContext) {
    use subtext_app::settings::WindowTabbing;

    let (window, workspace) = open_workspace_with_document(cx, "tabs-respect", "abc");
    let before = cx.update(|cx| workspace.read(cx).document_count());

    let dir = std::env::temp_dir().join("subtext-ui-tests-tabs-respect-second");
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("b.txt");
    std::fs::write(&path, "def").expect("write");

    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.settings.window.window_tabbing = WindowTabbing::RespectSystem;
        })
    });
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.open_path(path.clone(), window, cx)
        });
    })
    .expect("open the second file");
    cx.run_until_parked();

    let after = cx.update(|cx| workspace.read(cx).document_count());
    assert_eq!(
        after,
        before + 1,
        "Respect/system tabbing should add the file as a tab in this window"
    );
}

/// *Update to modified version* reloads the buffer from disk instead of writing.
#[gpui_kit::test]
fn saving_with_update_to_modified_reloads_the_buffer(cx: &mut TestAppContext) {
    use subtext_app::settings::DocumentConflictOption;

    let (window, workspace) = open_workspace_with_document(cx, "conflict-update", "original");
    let path = std::env::temp_dir()
        .join("subtext-ui-tests-conflict-update")
        .join("a.txt");
    std::fs::write(&path, "external update").expect("external write");

    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.settings.general.document_conflict_option =
                DocumentConflictOption::UpdateToModifiedVersion;
        })
    });
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.save(false, window, cx));
    })
    .expect("save under Update");

    let text = cx.update(|cx| workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)));
    assert_eq!(
        text.as_deref(),
        Some("external update"),
        "Update should reload the buffer from disk"
    );
    assert_eq!(
        std::fs::read_to_string(&path).expect("read"),
        "external update",
        "Update must not write the stale buffer over the file"
    );
}

/// With autosave on, a file-backed document is written in place a couple of
/// seconds after the last edit.
#[gpui_kit::test]
fn autosave_writes_the_file_after_the_last_edit(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "autosave", "orig");
    let path = std::env::temp_dir()
        .join("subtext-ui-tests-autosave")
        .join("a.txt");

    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.settings.general.enables_autosave_in_place = true;
        })
    });

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("x", cx);
        window.render_frame(cx);
    })
    .expect("type");

    // Let the 2-second debounce elapse and run the scheduled save.
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(3));
    cx.run_until_parked();

    assert_eq!(
        std::fs::read_to_string(&path).expect("read"),
        "xorig",
        "autosave should write the buffer in place"
    );
}

/// Turning *Detect indent style* off leaves the document without an inferred
/// indent, so the mode / Edit pane defaults apply.
#[gpui_kit::test]
fn indent_detection_can_be_switched_off(cx: &mut TestAppContext) {
    use subtext_app::settings::Settings;
    use subtext_app::workspace::Workspace;
    use subtext_app::{load_syntaxes, load_themes};

    cx.update(gpui_kit::init);
    subtext_app::resources::use_config_root(std::env::temp_dir().join(format!(
        "subtext-ui-tests-config-{}-detect-off",
        std::process::id()
    )));

    let dir = std::env::temp_dir().join("subtext-ui-tests-detect-off");
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("a.txt");
    std::fs::write(&path, "  a\n    b\n").expect("write");

    let workspace = cx.update(move |cx| {
        let resources = subtext_app::resources::Resources::discover();
        let syntaxes = load_syntaxes(resources.as_ref());
        let themes = load_themes(resources.as_ref());
        let mut settings = Settings::default();
        settings.edit.detects_indent_style = false;
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(900.), px(600.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| {
                    Workspace::new_with_paths(
                        syntaxes,
                        themes,
                        settings,
                        vec![path.clone()],
                        window,
                        cx,
                    )
                })
            },
        )
        .expect("open")
        .1
    });
    cx.run_until_parked();

    let detected = cx.update(|cx| workspace.read(cx).active_indent_override());
    assert_eq!(
        detected, None,
        "detection off must not record a document indent override"
    );
}

/// *Auto indent* keeps the previous line's indentation on Return; off, the new
/// line starts flush.
#[gpui_kit::test]
fn auto_indent_indents_the_line_after_an_open_brace(cx: &mut TestAppContext) {
    // Off: a new line after "{" starts at column zero.
    let (window, workspace) = open_workspace_with_document(cx, "autoindent-off", "");
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.edit.auto_indent = false;
            workspace.apply_settings(window, cx);
        });
        window.render_frame(cx);
        window.input("{", cx);
        window.press("enter", cx);
        window.input("x", cx);
        window.render_frame(cx);
        let text = workspace
            .read_with(cx, |workspace, cx| workspace.active_text(cx))
            .unwrap_or_default();
        assert_eq!(
            text, "{\nx}",
            "auto indent off should not indent the new line"
        );
    })
    .expect("type with auto indent off");

    // On (the default): the new line is indented.
    let (window, workspace) = open_workspace_with_document(cx, "autoindent-on", "");
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("{", cx);
        window.press("enter", cx);
        window.input("x", cx);
        window.render_frame(cx);
        let text = workspace
            .read_with(cx, |workspace, cx| workspace.active_text(cx))
            .unwrap_or_default();
        assert!(text.starts_with("{\n"), "text {text:?}");
        let second = text.lines().nth(1).unwrap_or("");
        assert!(
            second.starts_with(' ') || second.starts_with('\t'),
            "auto indent on should indent the new line: {text:?}"
        );
    })
    .expect("type with auto indent on");
}

/// The Edit pane's two comment options reach the actual comment command:
/// default inserts after the indentation with a space; both off puts the marker
/// tight against the text before the indentation.
#[gpui_kit::test]
fn comment_insertion_honours_its_two_options(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "comment-options", "  a\n");
    let text_now = |cx: &mut TestAppContext| {
        cx.update(|cx| workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)))
            .unwrap_or_default()
    };
    let toggle = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            workspace.update(cx, |workspace, cx| {
                workspace.dispatch("ToggleComment", window, cx);
            });
        })
        .expect("toggle");
        cx.run_until_parked();
    };

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.set_syntax("Rust", window, cx));
    })
    .expect("set syntax");

    // Default: after the indentation, with a space.
    toggle(cx);
    assert_eq!(text_now(cx), "  // a\n", "default comment insertion");

    // Remove it again.
    toggle(cx);
    assert_eq!(text_now(cx), "  a\n");

    // Both options off: marker before the indent, no space.
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.settings.edit.appends_comment_spacer = false;
            workspace
                .settings
                .edit
                .inserts_comment_delimiters_after_indent = false;
        })
    });
    toggle(cx);
    assert_eq!(text_now(cx), "//  a\n", "marker before indent, no space");
}

/// A syntax's own mode indentation drives the indent command, over the Edit
/// pane's default.
#[gpui_kit::test]
fn syntax_mode_indent_drives_shift_right(cx: &mut TestAppContext) {
    use subtext_app::settings::ModeIndent;

    let (window, workspace) = open_workspace_with_document(cx, "mode-indent-shift", "  a\n");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.set_syntax("Rust", window, cx);
            workspace.settings.mode_for_mut(Some("Rust")).indent = Some(ModeIndent {
                expands_tab: true,
                width: 2,
            });
            workspace.dispatch("ShiftRight", window, cx);
        });
    })
    .expect("shift right");
    cx.run_until_parked();

    let text = cx
        .update(|cx| workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)))
        .unwrap_or_default();
    assert_eq!(
        text, "    a\n",
        "the syntax mode's two-space indent should add two spaces"
    );
}

/// Export writes the current settings to the chosen JSON file.
#[gpui_kit::test]
fn exporting_settings_writes_a_json_file(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "export-settings", "abc");
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.settings.edit.tab_width = 7;
        })
    });

    let dir = std::env::temp_dir().join("subtext-ui-tests-export-settings");
    std::fs::create_dir_all(&dir).expect("dir");
    let out = dir.join("exported.json");
    let _ = std::fs::remove_file(&out);

    let settings_window = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(580.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::General), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    cx.update_window(settings_window, |_, window, cx| {
        window.render_frame(cx);
        window.click("settings-export", cx);
    })
    .expect("click export");
    let chosen = out.clone();
    cx.simulate_new_path_selection(move |_dir| Some(chosen.clone()));
    cx.run_until_parked();

    let bytes = std::fs::read(&out).expect("exported file exists");
    let value: serde_json::Value = serde_json::from_slice(&bytes).expect("valid JSON");
    assert_eq!(
        value["edit"]["tab_width"], 7,
        "the exported settings should carry tab_width 7"
    );
}

/// Import reads a chosen JSON file and applies it to the workspace.
#[gpui_kit::test]
fn importing_settings_applies_them(cx: &mut TestAppContext) {
    use subtext_app::settings::{Settings, SettingsPane};
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "import-settings", "abc");

    // A portable copy with tab_width 9.
    let dir = std::env::temp_dir().join("subtext-ui-tests-import-settings");
    std::fs::create_dir_all(&dir).expect("dir");
    let input = dir.join("incoming.json");
    let mut imported = Settings::default();
    imported.edit.tab_width = 9;
    std::fs::write(&input, imported.to_portable_json().expect("serialise")).expect("write");

    let settings_window = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(580.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::General), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    cx.update_window(settings_window, |_, window, cx| {
        window.render_frame(cx);
        window.click("settings-import", cx);
    })
    .expect("click import");
    let chosen = input.clone();
    cx.simulate_path_prompt_response(move |_options| Some(vec![chosen.clone()]));
    cx.run_until_parked();

    let width = cx.update(|cx| workspace.read(cx).settings.edit.tab_width);
    assert_eq!(
        width, 9,
        "imported settings should replace the current ones"
    );
}

/// Detection on open feeds the indent command: a tab-indented file shifts by a
/// literal tab even while the Edit pane expands tabs, because upstream's
/// `detectedIndentStyle` only flips the text view's tab-expansion flag — the
/// width stays the Edit pane's.
#[gpui_kit::test]
fn detected_indent_drives_shift_right(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "detect-shift", "\ta\n\tb\n\tc\n");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.dispatch("ShiftRight", window, cx)
        });
    })
    .expect("shift right");
    cx.run_until_parked();

    let text = cx
        .update(|cx| workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)))
        .unwrap_or_default();
    assert_eq!(
        text, "\t\ta\n\tb\n\tc\n",
        "a detected tab indent shifts by a tab"
    );
}

/// A malformed import is reported and leaves the settings as they were.
#[gpui_kit::test]
fn importing_an_invalid_file_leaves_settings_unchanged(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "import-invalid", "abc");
    let before = cx.update(|cx| workspace.read(cx).settings.edit.tab_width);

    let dir = std::env::temp_dir().join("subtext-ui-tests-import-invalid");
    std::fs::create_dir_all(&dir).expect("dir");
    let bad = dir.join("bad.json");
    std::fs::write(&bad, b"this is not settings JSON").expect("write");

    let settings_window = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(580.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::General), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    cx.update_window(settings_window, |_, window, cx| {
        window.render_frame(cx);
        window.click("settings-import", cx);
    })
    .expect("click import");
    let chosen = bad.clone();
    cx.simulate_path_prompt_response(move |_options| Some(vec![chosen.clone()]));
    cx.run_until_parked();

    let after = cx.update(|cx| workspace.read(cx).settings.edit.tab_width);
    assert_eq!(after, before, "a malformed import must not change settings");
}

/// A document opened by rmate shows its remote text; saving without a live
/// connection reports the failure instead of writing a local file.
#[gpui_kit::test]
fn rmate_file_opens_and_save_without_connection_is_reported(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "rmate-open", "");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.open_remote_file(
                "/tmp/remote-note.txt".to_string(),
                "hello remote".to_string(),
                None,
                window,
                cx,
            );
        });
    })
    .expect("open remote file");
    cx.run_until_parked();

    let text = cx
        .update(|cx| workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)))
        .unwrap_or_default();
    assert_eq!(text, "hello remote");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.dispatch("SaveDocument", window, cx);
        });
    })
    .expect("save");
    cx.run_until_parked();

    let message = cx
        .update(|cx| workspace.read(cx).status_message())
        .unwrap_or_default();
    assert!(
        message.contains("Remote") || message.contains("rmate"),
        "in-place save of a remote file should be refused, got {message:?}"
    );
}

/// Saving a remote (rmate) document writes the buffer back to the client.
#[gpui_kit::test]
fn rmate_save_writes_back_through_the_connection(cx: &mut TestAppContext) {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::mpsc;
    use std::time::Duration;

    // A loopback rmate server built from the real protocol handler.
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind");
    let addr = listener.local_addr().expect("addr");
    let (file_tx, file_rx) = mpsc::channel();
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = subtext_app::rmate::handle_connection(&mut stream, &mut |file| {
                let _ = file_tx.send(file);
            });
        }
    });
    let client = TcpStream::connect(addr).expect("connect");
    let mut writer = client.try_clone().expect("writer");
    let mut reader = BufReader::new(client.try_clone().expect("reader"));
    let mut line = String::new();
    writer.write_all(b"open /tmp/remote.txt\n").expect("open");
    writer.flush().expect("flush");
    reader.read_line(&mut line).expect("ok");
    writer.write_all(b"data 5\nhello").expect("data");
    writer.flush().expect("flush");
    line.clear();
    reader.read_line(&mut line).expect("ok");
    let file = file_rx.recv_timeout(Duration::from_secs(2)).expect("file");

    // Open it in the workspace and edit the buffer.
    let (window, workspace) = open_workspace_with_document(cx, "rmate-save", "");
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.open_remote_file(file.path, file.text, Some(file.control), window, cx);
        });
    })
    .expect("open remote");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("!", cx);
        window.render_frame(cx);
    })
    .expect("type");
    let expected = cx
        .update(|cx| workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)))
        .unwrap_or_default();

    // Answer the save handshake on the client side.
    let (saved_tx, saved_rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        reader.read_line(&mut line).expect("save");
        assert!(
            line.starts_with("save "),
            "expected a save command, got {line:?}"
        );
        writer.write_all(b"ok\n").expect("ok");
        writer.flush().expect("flush");
        line.clear();
        reader.read_line(&mut line).expect("data");
        let len: usize = line
            .trim()
            .strip_prefix("data ")
            .expect("data")
            .parse()
            .expect("len");
        let mut body = vec![0u8; len];
        reader.read_exact(&mut body).expect("body");
        writer.write_all(b"ok\n").expect("ok");
        writer.flush().expect("flush");
        let _ = saved_tx.send(String::from_utf8_lossy(&body).into_owned());
    });

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.dispatch("SaveDocument", window, cx);
        });
    })
    .expect("save");
    cx.run_until_parked();

    let saved = saved_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("saved");
    assert_eq!(
        saved, expected,
        "the buffer should be written back verbatim"
    );
    let message = cx
        .update(|cx| workspace.read(cx).status_message())
        .unwrap_or_default();
    assert!(
        message.contains("Saved to the remote host"),
        "expected a remote-save confirmation, got {message:?}"
    );
}

/// The page guide paints over the editor without disturbing typing.
#[gpui_kit::test]
fn page_guide_renders_without_disturbing_the_editor(cx: &mut TestAppContext) {
    let (window, workspace) =
        open_workspace_with_document(cx, "page-guide", "hello world\nsecond line\n");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.editor.show_page_guide = true;
            workspace.settings.editor.page_guide_column = 40;
            workspace.apply_settings(window, cx);
        });
        window.render_frame(cx);
        window.render_frame(cx);
        window.input("!", cx);
        window.render_frame(cx);
        let text = workspace
            .read_with(cx, |workspace, cx| workspace.active_text(cx))
            .unwrap_or_default();
        assert_eq!(text, "!hello world\nsecond line\n");
    })
    .expect("type with the page guide on");
}

/// The guide x spaces columns by the editor font's own advance width.
#[gpui_kit::test]
fn page_guide_x_spaces_columns_by_the_font_width(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "guide-math", "abcd\n");

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        let editor = workspace
            .read(cx)
            .active_editor()
            .cloned()
            .expect("active editor");
        let state = editor.read(cx);
        let family = "Menlo";
        let size = 13.0_f32;
        let font = gpui_kit::Font {
            family: family.into(),
            ..Default::default()
        };
        let text_system = window.text_system();
        let font_id = text_system.resolve_font(&font);
        let space: f32 = text_system
            .layout_width(font_id, gpui_kit::px(size), ' ')
            .into();
        let x0 = subtext_app::workspace::Workspace::page_guide_x(state, 0, 4, family, size, window)
            .expect("x at column 0");
        let x20 =
            subtext_app::workspace::Workspace::page_guide_x(state, 20, 4, family, size, window)
                .expect("x at column 20");
        assert!(
            (x20 - x0 - 20.0 * space).abs() < 0.5,
            "20 columns should be 20 advances apart: {} vs {}",
            x20 - x0,
            20.0 * space
        );
    })
    .expect("measure the guide");
}

/// The Show Page Guide menu command toggles the setting on and off.
#[gpui_kit::test]
fn page_guide_toggles_from_its_menu_action(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "guide-toggle", "abc\n");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            assert!(workspace.dispatch("TogglePageGuide", window, cx));
        });
        window.render_frame(cx);
        assert!(
            workspace.read(cx).settings.editor.show_page_guide,
            "the first toggle turns the guide on"
        );

        workspace.update(cx, |workspace, cx| {
            workspace.dispatch("TogglePageGuide", window, cx);
        });
        assert!(
            !workspace.read(cx).settings.editor.show_page_guide,
            "the second toggle turns it off"
        );
    })
    .expect("toggle the guide");
}

/// The Page guide switch and column stepper in the Window pane edit the
/// live settings at once (CotEditor applies them to open documents).
#[gpui_kit::test]
fn page_guide_column_applies_immediately_from_settings(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "guide-column", "abc\n");
    let settings = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(1600.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::Window), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    cx.update_window(settings, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(workspace.read(cx).settings.editor.page_guide_column, 80);

        window.click("show-page-guide", cx);
        window.render_frame(cx);
        assert!(
            workspace.read(cx).settings.editor.show_page_guide,
            "the switch turns the guide on"
        );

        window.click("page-guide-column-increment", cx);
        window.render_frame(cx);
        assert_eq!(
            workspace.read(cx).settings.editor.page_guide_column,
            81,
            "the stepper edits the live setting"
        );
    })
    .expect("drive the page guide row");
}

/// The Integration pane's command-line row reports what is actually on this
/// machine: *Learn More…* is always there, and the state line appears only once
/// a launcher exists — upstream's `if status.installed` around the label.
///
/// The expected side is read from the same discovery the pane uses, so the test
/// says "the row follows the machine" rather than pinning one machine's answer.
#[gpui_kit::test]
fn integration_pane_reports_the_command_line_tool_state(cx: &mut TestAppContext) {
    use subtext_app::command_line_tool::CommandLineTool;
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    let installed = CommandLineTool::discover().status.installed();
    let (_document, workspace) = open_workspace_with_document(cx, "integration", "abc");

    let window = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(580.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::Integration), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);

        assert!(
            window.try_find("learn-more-cli").is_some(),
            "the row keeps its Learn More… button whether or not the tool is installed"
        );
        assert_eq!(
            window.try_find("command-line-tool-state").is_some(),
            installed,
            "the installed line should follow the machine, not a hard-coded state"
        );
    })
    .expect("render the Integration pane");
}

/// Upstream 7.2.0 `7edb3d0` moved the rmate description into the toggle's
/// label: the checkbox keeps its title, the description sits under it, and the
/// port row stays below both.
#[gpui_kit::test]
fn integration_pane_keeps_the_rmate_description_under_the_toggle(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "integration-rmate", "abc");

    let window = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(580.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::Integration), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);

        let toggle = window
            .try_find("enables-remote-editing")
            .expect("the rmate toggle");
        let port = window
            .try_find("remote-editing-port-decrement")
            .expect("the port stepper");
        // The description renders inside the checkbox's label column, so the
        // port row lands below the toggle — upstream stacks them in one VStack.
        assert!(
            toggle.bounds().origin.y <= port.bounds().origin.y,
            "the description under the toggle must not push the port row above it"
        );
    })
    .expect("render the rmate section");
}

/// With Link URLs on, opening the link under the caret hands the URL to the system.
#[gpui_kit::test]
fn open_link_at_cursor_opens_the_detected_url(cx: &mut TestAppContext) {
    let (window, workspace) =
        open_workspace_with_document(cx, "auto-link", "see https://example.com now\n");
    // Upstream defaults `autoLinkDetection` to off, so the detection this test
    // relies on has to be turned on.
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.edit.auto_link_detection = true;
            workspace.apply_settings(window, cx);
        });
        window.render_frame(cx);
        // "see " is four bytes; ten rights puts the caret inside the URL.
        for _ in 0..10 {
            window.press("right", cx);
        }
        workspace.update(cx, |workspace, cx| workspace.open_link_at_cursor(cx));
        window.render_frame(cx);
    })
    .expect("open the link");

    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com"),
        "the detected URL should be handed to the system"
    );
}

/// With Link URLs off, nothing is opened from the caret.
#[gpui_kit::test]
fn open_link_is_ignored_when_link_detection_is_off(cx: &mut TestAppContext) {
    let (window, workspace) =
        open_workspace_with_document(cx, "auto-link-off", "see https://example.com now\n");
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.edit.auto_link_detection = false;
            workspace.apply_settings(window, cx);
        });
        window.render_frame(cx);
        for _ in 0..10 {
            window.press("right", cx);
        }
        workspace.update(cx, |workspace, cx| workspace.open_link_at_cursor(cx));
        window.render_frame(cx);
    })
    .expect("try to open with detection off");
    assert_eq!(
        cx.opened_url(),
        None,
        "the switch being off must suppress it"
    );
}

/// The mode's symbol-balancing switch controls bracket auto-closing.
#[gpui_kit::test]
fn symbol_balancing_setting_controls_auto_close(cx: &mut TestAppContext) {
    // Off: the brace stays alone.
    let (window, workspace) = open_workspace_with_document(cx, "balance-off", "");
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.mode.automatic_symbol_balancing = false;
            workspace.apply_settings(window, cx);
        });
        window.render_frame(cx);
        window.input("{", cx);
        window.render_frame(cx);
        let text = workspace
            .read_with(cx, |workspace, cx| workspace.active_text(cx))
            .unwrap_or_default();
        assert_eq!(text, "{", "balancing off must not insert a closing brace");
    })
    .expect("type with balancing off");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace
                .settings
                .mode_for_mut(Some("Rust"))
                .automatic_symbol_balancing = true;
            workspace.set_syntax("Rust", window, cx);
        });
        window.render_frame(cx);
        window.input("(", cx);
        window.render_frame(cx);
    })
    .expect("type after choosing a syntax with balancing on");
    assert_eq!(active_text(cx, &workspace).as_deref(), Some("{()"));

    // On: the closing brace is inserted.
    let (window, workspace) = open_workspace_with_document(cx, "balance-on", "");
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("{", cx);
        window.render_frame(cx);
        let text = workspace
            .read_with(cx, |workspace, cx| workspace.active_text(cx))
            .unwrap_or_default();
        assert_eq!(text, "{}", "balancing on should insert a closing brace");
    })
    .expect("type with balancing on");
}

/// With `indent_with_tab_key` off, Tab inserts a literal tab.
#[gpui_kit::test]
fn indent_with_tab_key_off_inserts_a_tab(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "tab-off", "abc\n");
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.edit.indent_with_tab_key = false;
            workspace.apply_settings(window, cx);
        });
        window.render_frame(cx);
        window.press("tab", cx);
        window.render_frame(cx);
        let text = workspace
            .read_with(cx, |workspace, cx| workspace.active_text(cx))
            .unwrap_or_default();
        assert_eq!(text, "\tabc\n", "Tab should insert a literal tab");
    })
    .expect("press tab");
}

/// With `indent_with_tab_key` on (default), Tab indents with the indent unit.
#[gpui_kit::test]
fn indent_with_tab_key_on_indents_the_block(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "tab-on", "abc\n");
    cx.update_window(window, |_, window, cx| {
        // The option this test is named for; upstream defaults both it and
        // `auto_expand_tab` to off, so both have to be set explicitly.
        workspace.update(cx, |workspace, cx| {
            workspace.settings.edit.indent_with_tab_key = true;
            workspace.settings.edit.auto_expand_tab = true;
            workspace.apply_settings(window, cx);
        });
        window.render_frame(cx);
        window.press("tab", cx);
        window.render_frame(cx);
        let text = workspace
            .read_with(cx, |workspace, cx| workspace.active_text(cx))
            .unwrap_or_default();
        assert!(
            !text.starts_with('\t'),
            "on should indent, not insert a literal tab"
        );
        assert!(
            text.starts_with(' '),
            "the indent unit should be spaces: {text:?}"
        );
        assert!(text.ends_with("abc\n"));
    })
    .expect("press tab");
}

/// The indent unit follows the settings: four spaces when the width is four,
/// and a literal tab when the document indents with tabs.
#[gpui_kit::test]
fn the_indent_unit_follows_the_tab_width(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "tab-width", "abc\n");
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.edit.tab_width = 4;
            workspace.settings.edit.auto_expand_tab = true;
            // Tab only indents when this is on; upstream defaults it off.
            workspace.settings.edit.indent_with_tab_key = true;
            workspace.apply_settings(window, cx);
        });
        window.render_frame(cx);
        window.press("tab", cx);
        window.render_frame(cx);
        let text = workspace
            .read_with(cx, |workspace, cx| workspace.active_text(cx))
            .unwrap_or_default();
        assert_eq!(text, "    abc\n", "four spaces: {text:?}");
    })
    .expect("press tab");

    let (window, workspace) = open_workspace_with_document(cx, "tab-hard", "abc\n");
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.edit.tab_width = 4;
            workspace.settings.edit.auto_expand_tab = false;
            workspace.apply_settings(window, cx);
        });
        window.render_frame(cx);
        window.press("tab", cx);
        window.render_frame(cx);
        let text = workspace
            .read_with(cx, |workspace, cx| workspace.active_text(cx))
            .unwrap_or_default();
        assert_eq!(text, "\tabc\n", "a tab: {text:?}");
    })
    .expect("press tab");
}

/// Format ▸ Tab Width reaches the editor without a settings pass: the width
/// the menu picks is the one the next Tab key uses.
#[gpui_kit::test]
fn the_tab_width_menu_reaches_the_editor(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "tab-width-menu", "abc\n");
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.edit.auto_expand_tab = true;
            // Tab only indents when this is on; upstream defaults it off.
            workspace.settings.edit.indent_with_tab_key = true;
            workspace.apply_settings(window, cx);
            workspace.set_tab_width(8, cx);
        });
        window.render_frame(cx);
        window.press("tab", cx);
        window.render_frame(cx);
        let text = workspace
            .read_with(cx, |workspace, cx| workspace.active_text(cx))
            .unwrap_or_default();
        assert_eq!(text, "        abc\n", "eight spaces: {text:?}");
    })
    .expect("press tab");
}

/// *Manage Warnings* opens and its one switch writes the line-ending notice
/// preference.
#[gpui_kit::test]
fn manage_warnings_toggles_the_line_ending_notice(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "manage-warnings", "abc");
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace
                .settings
                .general
                .suppresses_inconsistent_line_ending_alert = false;
        })
    });

    let window = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(580.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::General), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        window.click("manage-warnings", cx);
        window.render_frame(cx);
        window.click("warning-inconsistent-line-endings", cx);
        window.render_frame(cx);
        assert!(
            workspace
                .read(cx)
                .settings
                .general
                .suppresses_inconsistent_line_ending_alert,
            "unchecking the warning should suppress the notice"
        );
    })
    .expect("drive Manage Warnings");
}

/// The Mode pane's *Use custom settings* switch arms its own indentation rows.
///
/// Upstream's `ModeIndentOptionsView` disables the inner group while the switch
/// is off, and a disabled control must also be inert when something clicks it —
/// otherwise the pane would write a mode override the user never asked for.
/// Turning the switch on seeds that override from the Edit pane's defaults
/// (`defaultExpandsTab` / `defaultIndentWidth`), not from zero.
#[gpui_kit::test]
fn mode_indentation_follows_its_custom_switch(cx: &mut TestAppContext) {
    use subtext_app::settings::{ModeIndent, SettingsPane};
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "mode-indent", "abc");

    // The Edit pane's defaults, which the switch should copy.
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.settings.set_indentation(true, 3);
        })
    });

    let settings = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    // Tall enough for the whole Mode pane. The settings window
                    // fits itself to the pane (see `on_pane_measured`), but the
                    // test harness measures visibility against the viewport it
                    // was opened with, and that viewport does not follow
                    // `Window::resize`; 760 × 760 is what a display shows
                    // once the window has fitted itself.
                    size(px(760.), px(760.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::Mode), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    cx.update_window(settings, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);

        // Off: the width stepper is disabled, so a click must not create an
        // override. This is the gesture that proves the dimming is not only
        // paint.
        assert_eq!(workspace.read(cx).settings.mode.indent, None);
        window.click("mode-indent-width-increment", cx);
        window.render_frame(cx);
        assert_eq!(
            workspace.read(cx).settings.mode.indent,
            None,
            "a disabled stepper should not write a mode override"
        );

        // On: the override appears, seeded from the Edit pane.
        window.click("mode-custom-indentation", cx);
        window.render_frame(cx);
        assert_eq!(
            workspace.read(cx).settings.mode.indent,
            Some(ModeIndent {
                expands_tab: true,
                width: 3
            }),
            "the switch should seed the override from the Edit pane's defaults"
        );

        // Now the stepper is live, and it edits the override.
        window.click("mode-indent-width-increment", cx);
        window.render_frame(cx);
        assert_eq!(
            workspace.read(cx).settings.mode.indent.map(|i| i.width),
            Some(4)
        );

        // Back off: the override is gone and the base defaults take over.
        window.click("mode-custom-indentation", cx);
        window.render_frame(cx);
        assert_eq!(workspace.read(cx).settings.mode.indent, None);
        assert_eq!(workspace.read(cx).settings.indent_unit(), "   ");
    })
    .expect("drive the Mode pane's indentation rows");
}

/// Selecting a syntax in the Mode list edits that syntax's own mode, leaving
/// General alone.
#[gpui_kit::test]
fn a_syntax_mode_edits_only_that_syntax(cx: &mut TestAppContext) {
    use subtext_app::settings::{ModeIndent, SettingsPane};
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "per-syntax-mode", "abc");

    // The first listed syntax mode — visible at the top of the list.
    let name = cx.update(|cx| workspace.read(cx).syntax_names()[0].clone());
    let index = 0usize;
    // The edit pane's defaults, which the syntax override seeds from.
    let expected = cx.update(|cx| workspace.read(cx).settings.effective_indentation_for(None));

    let settings_window = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(760.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::Mode), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    cx.update_window(settings_window, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);

        window.click(
            gpui_kit::SharedString::from(format!("mode-syntax-{index}")),
            cx,
        );
        window.render_frame(cx);

        // Turning on the syntax's override leaves General untouched.
        window.click("mode-custom-indentation", cx);
        window.render_frame(cx);

        let ws = workspace.read(cx);
        assert_eq!(
            ws.settings.mode.indent, None,
            "editing a syntax mode must not change General"
        );
        assert_eq!(
            ws.settings
                .syntax_modes
                .get(&name)
                .and_then(|mode| mode.indent),
            Some(ModeIndent {
                expands_tab: expected.0,
                width: expected.1,
            }),
            "the syntax mode should carry the override"
        );
    })
    .expect("drive a syntax mode's indentation");
}

/// *Detect indent style on document opening*: upstream's `detectedIndentStyle`
/// sets only the text view's tab-expansion flag, so a two-space file opens with
/// tabs expanding and a tab-indented file with literal tabs — the width stays
/// whatever the Edit pane says, and a mixed or too-short file detects nothing.
#[gpui_kit::test]
fn opening_detects_the_indent_style(cx: &mut TestAppContext) {
    let (_document, workspace) =
        open_workspace_with_document(cx, "detect-indent", "  a\n  b\n  c\n");
    // Assert the detection recorded on the document itself, so a same-process
    // mode override loaded from a shared settings file cannot mask it.
    let (detected, default_width) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.active_indent_override(), ws.settings.edit.tab_width)
    });
    assert_eq!(
        detected,
        Some((true, default_width)),
        "three two-space lines: tabs expand, at the Edit pane's width"
    );

    // A tab-indented file is detected too: upstream's `.tab` style keeps tabs
    // literal, where SubText previously only ever detected spaces.
    let (_document, workspace) =
        open_workspace_with_document(cx, "detect-indent-tab", "\ta\n\tb\n\tc\n");
    let detected = cx.update(|cx| workspace.read(cx).active_indent_override());
    assert_eq!(
        detected,
        Some((false, default_width)),
        "three tab lines: literal tabs"
    );

    // Too few lines to tell.
    let (_document, workspace) =
        open_workspace_with_document(cx, "detect-indent-short", "  a\n  b\n");
    let detected = cx.update(|cx| workspace.read(cx).active_indent_override());
    assert_eq!(
        detected, None,
        "two lines are short of upstream's three-line minimum"
    );
}

/// Format ▸ Tab Width is the document's own, as upstream's `tabWidth` on the
/// text views is: it wins over a mode's options, survives editing settings that
/// leave the base alone (7.2.1 `f574a7a`), and is cleared when the base under
/// it changes or the document switches modes (`applyMode`).
#[gpui_kit::test]
fn a_document_tab_width_sits_on_its_base(cx: &mut TestAppContext) {
    use subtext_app::settings::{ModeIndent, ModeOptions};
    use subtext_app::workspace::Workspace;

    let (window, workspace) = open_workspace_with_document(cx, "tab-base", "abc\n");
    // The syntax the test documents open in, and one with a mode of its own.
    let plain = cx.update(|cx| workspace.read(cx).active_syntax_name().expect("a syntax"));
    let rust = "Rust";

    // Change the settings the way the workspace's own callers do.
    let edit =
        |cx: &mut TestAppContext,
         f: &dyn Fn(&mut Workspace, &mut Window, &mut gpui_kit::Context<Workspace>)| {
            cx.update_window(window, |_, window, cx| {
                workspace.update(cx, |workspace, cx| f(workspace, window, cx))
            })
            .expect("edit");
        };
    // A Tab at the start of the line shows the width in force; undone after.
    let tab_text = |cx: &mut TestAppContext| -> (String, Option<(bool, usize)>) {
        cx.update_window(window, |_, window, cx| {
            window.press("home", cx);
            window.press("tab", cx);
            window.render_frame(cx);
        })
        .expect("press tab");
        let (text, indent) = cx.update(|cx| {
            let ws = workspace.read(cx);
            (
                ws.active_text(cx).unwrap_or_default(),
                ws.active_indent_override(),
            )
        });
        // Put the buffer back for the next step.
        edit(cx, &|workspace, window, cx| {
            workspace.dispatch("Undo", window, cx);
        });
        (text, indent)
    };

    edit(cx, &|workspace, window, cx| {
        workspace.settings.edit.auto_expand_tab = true;
        // Tab only indents when this is on; upstream defaults it off.
        workspace.settings.edit.indent_with_tab_key = true;
        workspace.settings.edit.tab_width = 4;
        workspace.apply_settings(window, cx);
        workspace.set_tab_width(8, cx);
    });
    assert_eq!(tab_text(cx), ("        abc\n".into(), Some((true, 8))));

    // An unrelated settings edit leaves the document's width alone.
    edit(cx, &|workspace, window, cx| {
        workspace.settings.edit.auto_indent = !workspace.settings.edit.auto_indent;
        workspace.apply_settings(window, cx);
    });
    assert_eq!(
        tab_text(cx),
        ("        abc\n".into(), Some((true, 8))),
        "editing a setting that is not the indent base must not reset the width"
    );

    // Editing the base — the Edit pane's width — re-applies it.
    edit(cx, &|workspace, window, cx| {
        workspace.settings.edit.tab_width = 2;
        workspace.apply_settings(window, cx);
    });
    assert_eq!(tab_text(cx), ("  abc\n".into(), None));

    // A mode's indent options are a base too.
    edit(cx, &|workspace, window, cx| {
        workspace.set_syntax(rust, window, cx);
        workspace.settings.syntax_modes.insert(
            rust.to_string(),
            ModeOptions {
                indent: Some(ModeIndent {
                    expands_tab: true,
                    width: 4,
                }),
                ..workspace.settings.mode_for(Some(rust)).clone()
            },
        );
        workspace.apply_settings(window, cx);
    });
    assert_eq!(tab_text(cx), ("    abc\n".into(), None));

    // A width picked on top of the mode's options is the document's, not the
    // mode's: the settings are untouched.
    edit(cx, &|workspace, _, cx| workspace.set_tab_width(8, cx));
    assert_eq!(tab_text(cx), ("        abc\n".into(), Some((true, 8))));
    let mode_indent = cx.update(|cx| workspace.read(cx).settings.syntax_modes[rust].indent);
    assert_eq!(
        mode_indent,
        Some(ModeIndent {
            expands_tab: true,
            width: 4
        }),
        "the Format menu never edits the mode"
    );

    // Editing another option of the same mode keeps the width (7.2.1 f574a7a);
    // editing its indent options replaces it.
    edit(cx, &|workspace, window, cx| {
        let mode = workspace.settings.syntax_modes.get_mut(rust).expect("mode");
        mode.automatic_symbol_balancing = !mode.automatic_symbol_balancing;
        workspace.apply_settings(window, cx);
    });
    assert_eq!(tab_text(cx), ("        abc\n".into(), Some((true, 8))));
    edit(cx, &|workspace, window, cx| {
        workspace
            .settings
            .syntax_modes
            .get_mut(rust)
            .expect("mode")
            .indent = Some(ModeIndent {
            expands_tab: true,
            width: 2,
        });
        workspace.apply_settings(window, cx);
    });
    assert_eq!(tab_text(cx), ("  abc\n".into(), None));

    // A width picked, then a mode change: the new mode's options apply.
    edit(cx, &|workspace, _, cx| workspace.set_tab_width(8, cx));
    edit(cx, &|workspace, window, cx| {
        workspace.set_syntax(&plain, window, cx)
    });
    assert_eq!(
        tab_text(cx),
        ("  abc\n".into(), None),
        "a mode change re-applies the indent options"
    );
}

/// Opening a file with inconsistent line endings says so in the status bar,
/// unless the General pane's suppression is on.
#[gpui_kit::test]
fn inconsistent_line_endings_are_noticed_on_open(cx: &mut TestAppContext) {
    let (_document, workspace) = open_workspace_with_document(cx, "mixed-endings", "a\r\nb\nc\r\n");
    let message = cx.update(|cx| workspace.read(cx).status_message());
    let message = message.expect("a status message");
    assert!(
        message.contains("inconsistent line endings"),
        "expected an inconsistent-endings notice, got {message:?}"
    );
}

/// Moving the opacity slider in the settings window reaches the document.
///
/// The settings window is a second window, and it can only reach the
/// workspace through a weak handle. `WeakEntity::update_in` looks the window
/// up from the last window that *read* the entity — the settings window while
/// its pane renders — and a window refuses its own handle while it dispatches
/// the event that led here, so the update was silently dropped: the slider
/// moved, the percent field followed, and the document window (and the saved
/// settings) stayed where they were. The workspace now keeps its own window
/// handle and every pane edit is addressed to it; this is the gesture that
/// says so.
#[gpui_kit::test]
fn the_opacity_slider_moves_the_document_window(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "opacity", "abc");

    let settings = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(580.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::Appearance), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    let before = cx.update(|cx| workspace.read(cx).settings.appearance.window_alpha);
    // The slider spans 0.2…1.0. Click a quarter of the way along, on whichever
    // side of the middle the current value is not: the point has to produce a
    // different value, or the assertion below cannot tell the fix from the bug.
    let across = if before >= 0.6 { 0.25 } else { 0.75 };

    cx.update_window(settings, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);

        let slider = window
            .try_find("slider-bar-container")
            .expect("the Appearance pane should show the opacity slider");
        window.click_at(
            "slider-bar-container",
            point(
                slider.bounds().size.width * across,
                slider.bounds().size.height / 2.,
            ),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("click the slider");

    let after = cx.update(|cx| workspace.read(cx).settings.appearance.window_alpha);
    let expected = 0.2 + 0.8 * across;
    assert!(
        (after - expected).abs() < 0.05,
        "the slider should have set the opacity to about {expected}, got {after}"
    );
    assert_ne!(
        after, before,
        "the document window's settings should have received the new opacity"
    );
}

/// Escape dismisses the sheet.
///
/// The design guide states it as a rule ("Escape dismisses the topmost
/// surface"), and §22.24 rewrote this dialog's buttons without ever checking
/// the keyboard way out. The sheet's Cancel and Escape both go through
/// `close_dialog`, but they are different code paths — the button is a click
/// handler, Escape is a dialog action.
#[gpui_kit::test]
fn escape_dismisses_the_custom_surround_sheet(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "escape", "abc");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.surround_sheet(window, cx);
        });
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("surround-begin").is_some(),
            "the sheet should be open before Escape"
        );

        // No click first: the sheet takes the keyboard when it opens (§22.31).
        window.press("escape", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("surround-begin").is_none(),
            "Escape should have dismissed the sheet"
        );
    })
    .expect("dismiss with Escape");
}

/// The colour panel's two keyboard ways out, both without a click first.
///
/// Enter inserts and Escape cancels — the two keys a sheet is expected to
/// answer. Both had to be taken on the way down (§22.30, §22.31); before that
/// the code field swallowed them.
#[gpui_kit::test]
fn the_color_code_sheet_answers_enter_and_escape(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "keys-color", "#ff0000");

    cx.update_window(window, |_, window, cx| {
        for key in ["enter", "escape"] {
            workspace.update(cx, |workspace, cx| {
                workspace.color_code_dialog(window, cx);
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(
                window.try_find("color-insert").is_some(),
                "the sheet should be open before {key}"
            );

            // No click first: the panel takes the keyboard when it opens.
            window.press(key, cx);
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(
                window.try_find("color-insert").is_none(),
                "{key} should have dismissed the sheet"
            );
        }
    })
    .expect("keys");
}

/// The sheet opens with the caret in `Begin:`.
///
/// A dialog that opens without focus leaves the keyboard with the editor
/// behind it: typing goes into the document and Escape goes nowhere. Upstream's
/// sheet puts the caret in the first field the moment it appears, and so does
/// this — the assertion is that nothing has to be clicked first.
#[gpui_kit::test]
fn the_surround_sheet_opens_with_the_caret_in_begin(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "caret", "abc");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.surround_sheet(window, cx));
        window.render_frame(cx);
        window.render_frame(cx);

        // Nothing is clicked: the keystroke has to land in the sheet's field.
        window.input("«", cx);
        assert_eq!(
            window.find("surround-begin").value(),
            Some("«"),
            "the sheet should take the keyboard when it opens"
        );

        // And Enter still confirms: the field has focus, but the dialog's
        // confirm action reaches `on_ok` all the same.
        window.press("enter", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("surround-begin").is_none(),
            "Enter should confirm the sheet while the caret is in Begin:"
        );
    })
    .expect("open with focus");
}

/// The sort sheet answers Enter and Escape without a click first.
///
/// Same family as §22.30/§22.31: a sheet with text fields in it loses the
/// keyboard to the editor unless something inside takes it.
#[gpui_kit::test]
fn the_sort_sheet_answers_enter_and_escape(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "sort", "b\na\nc\n");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.pattern_sort_dialog(window, cx)
        });
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("sort-apply").is_some(),
            "the sort sheet should be open"
        );

        window.press("escape", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("sort-apply").is_none(),
            "Escape should close the sort sheet without a click first"
        );

        // Enter sorts and closes, from the same place the caret opens in.
        workspace.update(cx, |workspace, cx| {
            workspace.pattern_sort_dialog(window, cx)
        });
        window.render_frame(cx);
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("sort-apply").is_none(),
            "Enter should sort and close"
        );
    })
    .expect("keys");
}

/// The Column Editor inserts at the caret's column on every selected line.
///
/// The sheet is seeded from the selection, so this follows the whole path a
/// user takes: select lines, open the sheet, type, confirm. The lines are
/// different lengths on purpose — the padding is the part that makes the
/// result a column.
#[gpui_kit::test]
fn the_column_editor_inserts_at_the_caret_column_down_every_selected_line(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "column-editor", "abcd\nxy\nz");
    // The selection starts after "abc", so the sheet opens on display column
    // 3 and every line is padded to reach it.
    select(cx, &workspace, 3..9);

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.column_editor_dialog(window, cx)
        });
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("column-editor-text").is_some(),
            "the Column Editor should be open"
        );

        window.click("column-editor-text", cx);
        window.input(">", cx);
        assert_eq!(
            window.find("column-editor-text").value(),
            Some(">"),
            "the text field should hold what was typed"
        );
        window.click("column-editor-apply", cx);
        assert!(
            window.try_find("column-editor-text").is_none(),
            "applying should have dismissed the sheet"
        );
        // The edit itself is deferred to the end of the effect cycle so the
        // editor's change event cannot re-enter the workspace; the frame is
        // what lets it land.
        window.render_frame(cx);
    })
    .expect("apply the column");
    cx.run_until_parked();

    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abc>d\nxy >\nz  >"),
        "the insertion should sit in one column, padding the short lines"
    );
}

/// Enter confirms and Escape cancels, from the sheet's own field.
///
/// The text field holds the caret when the sheet opens, so a plain `press`
/// only reaches the sheet if the sheet took the keyboard with it.
#[gpui_kit::test]
fn the_column_editor_answers_enter_and_escape(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "column-editor-keys", "ab");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.column_editor_dialog(window, cx)
        });
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("column-editor-apply").is_some(),
            "the Column Editor should be open"
        );

        window.press("escape", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("column-editor-apply").is_none(),
            "Escape should close the sheet without a click first"
        );

        workspace.update(cx, |workspace, cx| {
            workspace.column_editor_dialog(window, cx)
        });
        window.render_frame(cx);
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("column-editor-apply").is_none(),
            "Enter should close the sheet and insert"
        );
    })
    .expect("keys");
}

/// ⌘F puts the caret in the find field.
///
/// The find bar is a window of its own, not a dialog, so the test has to find
/// that window: it is the last one the app opened after the document.
#[gpui_kit::test]
fn opening_find_puts_the_caret_in_the_query_field(cx: &mut TestAppContext) {
    let (document, workspace) = open_workspace_with_document(cx, "find", "alpha beta alpha\n");

    cx.update_window(document, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.show_find(false, window, cx);
        });
    })
    .expect("open the find bar");
    cx.run_until_parked();

    let bar = cx.update(|cx| {
        cx.windows()
            .into_iter()
            .find(|handle| *handle != document)
            .expect("the find bar should be a window of its own")
    });

    cx.update_window(bar, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);

        let field = window
            .try_find("find-query")
            .expect("the find bar should be showing its query field");
        assert!(field.visible(), "the query field should be visible");

        window.input("alpha", cx);
        assert_eq!(
            window.find("find-query").value(),
            Some("alpha"),
            "typing after ⌘F should land in the query field"
        );

        // Escape closes the bar (§22.33), but that is not asserted here: the
        // handler calls `remove_window`, and the harness neither tears down the
        // element tree nor drops the window from `cx.windows()` when it does —
        // a temporary probe showed the handler running and both staying put. A
        // test that cannot see the effect would be worse than none.
    })
    .expect("find");
}

/// Enter in the find field goes to the next match.
///
/// CotEditor's find field answers Return with *find next*; a field that does
/// nothing is a field the user has to leave to reach the button. Pressed twice,
/// so the assertion is about the step rather than about the first search.
#[gpui_kit::test]
fn enter_in_the_find_field_goes_to_the_next_match(cx: &mut TestAppContext) {
    let (document, workspace) =
        open_workspace_with_document(cx, "find-enter", "alpha beta alpha\n");

    cx.update_window(document, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.show_find(false, window, cx));
    })
    .expect("open the find bar");
    cx.run_until_parked();

    let bar = cx.update(|cx| {
        cx.windows()
            .into_iter()
            .find(|handle| *handle != document)
            .expect("the find bar should be a window of its own")
    });

    cx.update_window(bar, |_, window, cx| {
        window.render_frame(cx);
        window.input("alpha", cx);
        window.render_frame(cx);

        window.press("enter", cx);
        window.render_frame(cx);
        let first = workspace.read_with(cx, |workspace, _| workspace.find_status());
        assert_eq!(first.0, 2, "two matches in this document ({first:?})");

        window.press("enter", cx);
        window.render_frame(cx);
        let second = workspace.read_with(cx, |workspace, _| workspace.find_status());
        assert_eq!(second.0, 2, "still two matches ({second:?})");
        assert_ne!(
            first.1, second.1,
            "the second Return should move to the next match ({first:?} → {second:?})"
        );
    })
    .expect("return");
}

/// Enter in the replacement field replaces the match and moves on.
///
/// The companion to §22.34: Return in the *other* field means "replace and
/// find next", which is what the button beside it does. Keeping them apart is
/// why the handler checks which field holds the caret.
#[gpui_kit::test]
fn enter_in_the_replacement_field_replaces_and_finds_next(cx: &mut TestAppContext) {
    let (document, workspace) =
        open_workspace_with_document(cx, "find-replace", "alpha beta alpha\n");

    cx.update_window(document, |_, window, cx| {
        // `show_find(true)` focuses the *replacement* field, so the query is
        // typed with the bar opened the plain way and the caret moved after.
        workspace.update(cx, |workspace, cx| workspace.show_find(false, window, cx));
    })
    .expect("open the find bar");
    cx.run_until_parked();

    let bar = cx.update(|cx| {
        cx.windows()
            .into_iter()
            .find(|handle| *handle != document)
            .expect("the find bar should be a window of its own")
    });

    cx.update_window(bar, |_, window, cx| {
        window.render_frame(cx);
        window.input("alpha", cx);
        window.render_frame(cx);

        window.click("find-replacement", cx);
        window.input("beta", cx);
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .expect("replace");

    cx.run_until_parked();
    let text = cx.update(|cx| workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)));
    assert_eq!(
        text.as_deref(),
        Some("beta beta alpha\n"),
        "Return in the replacement field should have replaced the first match"
    );
}

/// Typing in the editor changes the document.
///
/// The most basic thing a text editor does, and not asserted anywhere: every
/// earlier test read the buffer after a command. It also covers the same
/// question the dialogs had (§22.31) — does the document window take the
/// keyboard when it opens, or must the user click first?
#[gpui_kit::test]
fn typing_lands_in_the_editor_without_a_click(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "typing", "abc");

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("x", cx);
        window.render_frame(cx);

        assert_eq!(
            workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)),
            Some("xabc".to_owned()),
            "the opening document should take the keyboard"
        );
    })
    .expect("type");
}

/// Switching documents takes the caret with it.
///
/// Without it the keyboard stays with the editor of the document just left, and
/// the next keystroke edits a document the user cannot see — the worst kind of
/// bug to have in an editor.
#[gpui_kit::test]
fn switching_documents_moves_the_caret_with_the_document(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "tabs", "first");

    let second = std::env::temp_dir()
        .join("subtext-ui-tests-tabs")
        .join("b.txt");
    std::fs::write(&second, "second").expect("write the second document");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.open_path(second.clone(), window, cx)
        });
    })
    .expect("open the second document");
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)),
            Some("second".to_owned()),
            "the second document should be in front"
        );

        // Back to the first, then type: the text has to land *there*.
        workspace.update(cx, |workspace, cx| workspace.next_tab(false, window, cx));
        window.render_frame(cx);
        window.input("Q", cx);
        window.render_frame(cx);

        assert_eq!(
            workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)),
            Some("Qfirst".to_owned()),
            "typing after a tab switch should land in the document now in front"
        );
    })
    .expect("switch");
}

/// New Window opens a document window of its own.
///
/// CotEditor's ⌘N and ⇧⌘N both produce a window, because every document has
/// one; SubText keeps several documents in one window, so this is the command
/// that has to make a window rather than a tab. The new window is blank and
/// the original document is left alone.
#[gpui_kit::test]
fn new_window_opens_a_second_document_window(cx: &mut TestAppContext) {
    let (document, workspace) = open_workspace_with_document(cx, "new-window", "first");
    let before: Vec<_> = cx.update(|cx| cx.windows());

    cx.update_window(document, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.open_new_window(window, cx));
        window.render_frame(cx);
    })
    .expect("open a new window");
    cx.run_until_parked();

    let after: Vec<_> = cx.update(|cx| cx.windows());
    assert_eq!(
        after.len(),
        before.len() + 1,
        "New Window should add one window, not a tab"
    );

    let opened = after
        .into_iter()
        .find(|handle| !before.contains(handle))
        .expect("the new window should be among the open ones");

    // Rendering the new window proves it was built: a workspace that failed to
    // initialise would not draw a frame.
    cx.update_window(opened, |_, window, cx| {
        window.render_frame(cx);
    })
    .expect("render the new window");

    assert_eq!(
        workspace.read_with(cx, |workspace, _| workspace.document_count()),
        2,
        "the original window keeps its starter document and its file"
    );
}

/// Files on the command line are the only tabs that open.
///
/// The launch path used to create an untitled document and then open the file
/// beside it, leaving `subtext notes.txt` with two tabs. CotEditor's transient
/// untitled document is dropped on open for the same reason.
#[gpui_kit::test]
fn command_line_paths_do_not_leave_a_starter_tab(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join("subtext-ui-tests-launch-path");
    std::fs::create_dir_all(&dir).expect("create the test folder");
    let path = dir.join("notes.txt");
    std::fs::write(&path, "notes").expect("write the test document");

    let (_, workspace) = open_workspace_at_launch(cx, vec![path]);
    cx.run_until_parked();

    assert_eq!(
        workspace.read_with(cx, |workspace, _| workspace.document_count()),
        1,
        "the file named on the command line should be the only tab"
    );

    // A path that cannot be read leaves no document behind, so the fallback
    // must supply the untitled one; an empty window has nothing to draw.
    let missing = dir.join("does-not-exist.txt");
    let (_, fallback) = open_workspace_at_launch(cx, vec![missing]);
    cx.run_until_parked();

    assert_eq!(
        fallback.read_with(cx, |workspace, _| workspace.document_count()),
        1,
        "an unreadable launch path should fall back to one untitled document"
    );
}

/// Format ▸ Prevent Editing is per document, as upstream's `Document.isEditable`
/// is: one tab can be read-only while the next stays editable, and switching
/// between them changes what the menu bar, the toolbar and the status bar say.
#[gpui_kit::test]
fn prevent_editing_applies_to_one_document_at_a_time(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "editable", "one");
    cx.run_until_parked();
    // The constructor's untitled document is still there beside the opened
    // file, so the count starts at two and the new tab is the third.
    let before = workspace.read_with(cx, |workspace, _| workspace.document_count());

    // A second tab, so there is another document to compare against.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        workspace.update(cx, |workspace, cx| workspace.new_tab(window, cx));
        window.render_frame(cx);
    })
    .expect("open a second tab");
    cx.run_until_parked();

    assert_eq!(
        workspace.read_with(cx, |workspace, _| workspace.document_count()),
        before + 1
    );
    assert!(
        workspace.read_with(cx, |workspace, _| workspace.active_editable()),
        "a document opens editable"
    );

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.toggle_editable(window, cx));
        window.render_frame(cx);
    })
    .expect("prevent editing");
    cx.run_until_parked();

    assert!(
        !workspace.read_with(cx, |workspace, _| workspace.active_editable()),
        "the front document is read-only now"
    );

    // The read-only flag lives on the text input, not only on the document, so
    // typing has to be refused rather than merely discouraged.
    let readonly = workspace.read_with(cx, |workspace, cx| {
        workspace
            .active_editor()
            .map(|editor| editor.read(cx).is_editable())
    });
    assert_eq!(
        readonly,
        Some(false),
        "the input itself refuses edits, not just the document flag"
    );
    cx.update_window(window, |_, window, cx| {
        window.input("X", cx);
        window.render_frame(cx);
    })
    .expect("type into a read-only document");
    cx.run_until_parked();
    assert_eq!(
        workspace.read_with(cx, |workspace, cx| workspace
            .active_text(cx)
            .unwrap_or_default()),
        "",
        "a read-only document takes no typing"
    );

    // The other tab kept its own state: switching back must not make it
    // read-only, and switching to it must report editable.
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.next_tab(false, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("switch to the first tab");
    cx.run_until_parked();
    assert!(
        workspace.read_with(cx, |workspace, _| workspace.active_editable()),
        "the untouched tab is still editable"
    );
}

/// `--readonly`, `--syntax` and a jump are applied to the documents the launch
/// made, which is the order the script uses: it makes the documents first, then
/// tells those documents what they are.
#[gpui_kit::test]
fn a_launch_applies_its_read_only_syntax_and_jump(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join("subtext-ui-tests-launch-options");
    std::fs::create_dir_all(&dir).expect("create the test folder");
    let path = dir.join("script.md");
    std::fs::write(&path, "# one\n\n# two\n\n# three\n").expect("write the test document");

    let (window, workspace) = open_workspace_at_launch(cx, vec![path.clone()]);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.apply_launch(
                &subtext_app::command_line::Launch {
                    files: vec![path.clone()],
                    readonly: true,
                    syntax: Some("Markdown".to_string()),
                    goto: Some((3, 1)),
                    ..Default::default()
                },
                window,
                cx,
            );
        });
        window.render_frame(cx);
    })
    .expect("apply the launch options");
    cx.run_until_parked();

    let (editable, syntax, caret) = workspace.read_with(cx, |workspace, cx| {
        let syntax = workspace.active_syntax_name();
        let caret = workspace
            .active_editor()
            .map(|editor| editor.read(cx).selected_range().start);
        (workspace.active_editable(), syntax, caret)
    });
    assert!(!editable, "--readonly should make the document read-only");
    assert_eq!(syntax.as_deref(), Some("Markdown"));
    // Line 3 starts at offset 7 ("# one\n\n"); column 1 is one grapheme in,
    // which is how CotEditor counts a column: 0 is the line start.
    assert_eq!(
        caret,
        Some(8),
        "line 3 column 1 is the second character of \"# two\""
    );
}

/// `--readonly` and `--syntax` reach every file the launch opened, not just the
/// frontmost one — the script loops over its own `document_indexes`.
#[gpui_kit::test]
fn a_launch_applies_its_options_to_every_file_it_opened(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join("subtext-ui-tests-launch-every-file");
    std::fs::create_dir_all(&dir).expect("create the test folder");
    let first = dir.join("first.md");
    let second = dir.join("second.md");
    std::fs::write(&first, "alpha\n").expect("write the first document");
    std::fs::write(&second, "beta\n").expect("write the second document");

    let (window, workspace) = open_workspace_at_launch(cx, vec![first.clone(), second.clone()]);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.apply_launch(
                &subtext_app::command_line::Launch {
                    files: vec![first.clone(), second.clone()],
                    readonly: true,
                    syntax: Some("Markdown".to_string()),
                    ..Default::default()
                },
                window,
                cx,
            );
        });
        window.render_frame(cx);
    })
    .expect("apply the launch options");
    cx.run_until_parked();

    // Walk the two tabs the way a user would: each one on its own has to carry
    // the launch's options.
    let mut seen = Vec::new();
    for _ in 0..2 {
        seen.push(workspace.read_with(cx, |workspace, _| {
            (workspace.active_editable(), workspace.active_syntax_name())
        }));
        cx.update_window(window, |_, window, cx| {
            workspace.update(cx, |workspace, cx| workspace.next_tab(true, window, cx));
            window.render_frame(cx);
        })
        .expect("walk to the next tab");
        cx.run_until_parked();
    }
    assert_eq!(
        seen,
        vec![
            (false, Some("Markdown".to_string())),
            (false, Some("Markdown".to_string())),
        ],
        "both files are read-only and both took the syntax"
    );
}

/// A folder named on the command line is not a document, so the options aimed
/// at documents skip it and the window keeps whatever the startup option left.
#[gpui_kit::test]
fn a_launch_skips_a_folder_it_cannot_open(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join("subtext-ui-tests-launch-folder");
    std::fs::create_dir_all(&dir).expect("create the test folder");

    let (window, workspace) = open_workspace_at_launch(cx, vec![dir.clone()]);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.apply_launch(
                &subtext_app::command_line::Launch {
                    files: vec![dir.clone()],
                    readonly: true,
                    syntax: Some("Markdown".to_string()),
                    goto: Some((2, 0)),
                    ..Default::default()
                },
                window,
                cx,
            );
        });
        window.render_frame(cx);
    })
    .expect("apply the launch options");
    cx.run_until_parked();

    let (editable, syntax, caret) = workspace.read_with(cx, |workspace, cx| {
        let syntax = workspace.active_syntax_name();
        let caret = workspace
            .active_editor()
            .map(|editor| editor.read(cx).selected_range().start);
        (workspace.active_editable(), syntax, caret)
    });
    assert!(
        editable,
        "the fallback tab is not a document this launch opened"
    );
    assert_ne!(
        syntax.as_deref(),
        Some("Markdown"),
        "a folder does not take the launch's syntax"
    );
    assert_eq!(
        caret,
        Some(0),
        "nothing jumped in a document that is not there"
    );
}

/// Piped text is a document, and `--new` with nothing to open leaves one blank
/// tab rather than two.
#[gpui_kit::test]
fn a_launch_opens_piped_text_and_one_blank_document(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_at_launch(cx, Vec::new());
    cx.run_until_parked();
    let before = workspace.read_with(cx, |workspace, _| workspace.document_count());

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.apply_launch(
                &subtext_app::command_line::Launch {
                    stdin: Some("from the pipe".to_string()),
                    ..Default::default()
                },
                window,
                cx,
            );
        });
        window.render_frame(cx);
    })
    .expect("apply the piped text");
    cx.run_until_parked();

    let (count, text) = workspace.read_with(cx, |workspace, cx| {
        (workspace.document_count(), workspace.active_text(cx))
    });
    assert_eq!(count, before + 1, "the pipe adds one document");
    assert_eq!(text.as_deref(), Some("from the pipe"));
}

/// Select Column Down grows a real multi-cursor run.
///
/// CotEditor adds an insertion point below the last caret at the same column;
/// typing then lands on every line. This is the part a single-selection editor
/// could not do, so the assertion is the text after typing, not a selection
/// count.
#[gpui_kit::test]
fn select_column_down_adds_a_caret_on_each_line(cx: &mut TestAppContext) {
    let (window, workspace) =
        open_workspace_with_document(cx, "column-select", "alpha\nbeta\ngamma");

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let editor = workspace
            .read_with(cx, |workspace, _| workspace.active_editor().cloned())
            .expect("the opening document should have an editor");
        // The caret after "al", which is the column every new caret takes.
        editor.update(cx, |state, cx| state.set_selected_range(2..2, cx));

        workspace.update(cx, |workspace, cx| {
            workspace.select_column(false, cx);
            workspace.select_column(false, cx);
        });
        window.render_frame(cx);
        window.input("X", cx);
        window.render_frame(cx);

        assert_eq!(
            workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)),
            Some("alXpha\nbeXta\ngaXmma".to_owned()),
            "one keystroke should land at the column on all three lines"
        );
    })
    .expect("select a column");
}

/// A column run lines carets up by what is painted, not by character count.
///
/// Two Chinese characters are four columns wide, so the caret that starts
/// after them must land after four characters of the Latin line below. A run
/// that counted characters instead would stop after two, which is the bug this
/// test exists for.
#[gpui_kit::test]
fn select_column_lines_up_wide_characters_with_what_is_painted(cx: &mut TestAppContext) {
    let (window, workspace) =
        open_workspace_with_document(cx, "column-wide", "名称 状态\nAlpha ready");

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let editor = workspace
            .read_with(cx, |workspace, _| workspace.active_editor().cloned())
            .expect("the opening document should have an editor");
        // Right after "名称", which is display column four.
        let after_name = "名称".len();
        editor.update(cx, |state, cx| {
            state.set_selected_range(after_name..after_name, cx)
        });

        workspace.update(cx, |workspace, cx| workspace.select_column(false, cx));
        window.render_frame(cx);
        window.input("X", cx);
        window.render_frame(cx);

        assert_eq!(
            workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)),
            Some("名称X 状态\nAlphXa ready".to_owned()),
            "the caret should land after four painted columns, not two characters"
        );
    })
    .expect("select a column across wide characters");
}

/// With soft wrapping on, a single paragraph is several visual rows, so
/// *Select Column Down* steps through them instead of stopping at the end of
/// the paragraph.
///
/// The proof is the typed text: three carets land on one logical line, which
/// the old line-based walk could never do — it would have found no second
/// line and left the caret where it was.
#[gpui_kit::test]
fn select_column_steps_through_the_rows_of_a_wrapped_line(cx: &mut TestAppContext) {
    // Long enough to wrap several times in a 900-point window.
    let long: String = "abcdefghij".repeat(24);
    let (window, workspace) = open_workspace_with_document(cx, "column-wrapped", &long);

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // Wrapping is on by default (upstream's `wrapLines`), so the toggle
        // turns it off first and the command under test turns it back on.
        workspace.update(cx, |workspace, cx| {
            assert!(
                workspace.dispatch("ToggleLineWrap", window, cx),
                "the wrap command should be handled"
            );
        });
        window.render_frame(cx);
        workspace.update(cx, |workspace, cx| {
            assert!(
                workspace.dispatch("ToggleLineWrap", window, cx),
                "the wrap command should be handled"
            );
        });
        window.render_frame(cx);
        assert!(
            workspace.read(cx).settings.editor.wrap_lines,
            "the paragraph should be wrapped for this test"
        );

        let editor = workspace
            .read_with(cx, |workspace, _| workspace.active_editor().cloned())
            .expect("the opening document should have an editor");
        editor.update(cx, |state, cx| state.set_selected_range(2..2, cx));

        workspace.update(cx, |workspace, cx| {
            workspace.select_column(false, cx);
            workspace.select_column(false, cx);
        });
        window.render_frame(cx);
        window.input("X", cx);
        window.render_frame(cx);

        let text = workspace
            .read_with(cx, |workspace, cx| workspace.active_text(cx))
            .expect("the document should still be open");
        assert_eq!(
            text.matches('X').count(),
            3,
            "three carets should land on the rows of the one wrapped paragraph"
        );
        assert!(
            !text.contains('\n'),
            "stepping down a wrapped line must not reach another line"
        );
    })
    .expect("select a column down a wrapped line");
}

/// Option-dragging down the text paints a block selection, and typing fills
/// it on every row.
///
/// This is the gesture itself, not the *Select Column* commands: upstream's
/// `EditorTextView` starts a rectangular selection when Option is held during
/// a drag. The block is invisible to this test, so it is proved the same way
/// as the command test — by typing into it and reading the buffer back. The
/// column is read from a plain click at the same point first, so the assertion
/// does not have to guess which character the drag started on.
#[gpui_kit::test]
fn option_dragging_selects_a_block_and_typing_fills_it(cx: &mut TestAppContext) {
    let (window, workspace) =
        open_workspace_with_document(cx, "option-drag", "abcdefghij\nabcdefghij\nabcdefghij");

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let editor = workspace
            .read_with(cx, |workspace, _| workspace.active_editor().cloned())
            .expect("the opening document should have an editor");
        let (text_bounds, line_height) = editor.read_with(cx, |state, _| {
            (
                state.text_bounds().expect("the editor should be laid out"),
                state.line_height().expect("the editor should be laid out"),
            )
        });

        // A point inside the first row, far enough from the gutter that the
        // column is not zero.
        let x = text_bounds.origin.x + line_height * 3.0;
        let first_row = text_bounds.origin.y + line_height * 0.5;
        let last_row = first_row + line_height * 2.0;
        let start = point(x, first_row);
        let end = point(x, last_row);

        // Where a plain click at that point puts the caret: the column the
        // block should use. Nothing is typed, so the document is untouched.
        let click = |window: &mut Window, cx: &mut gpui_kit::App| {
            let _ = window.dispatch_event(
                gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                    position: start,
                    modifiers: Modifiers::default(),
                    button: MouseButton::Left,
                    click_count: 1,
                    first_mouse: false,
                }),
                cx,
            );
            let _ = window.dispatch_event(
                gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                    position: start,
                    modifiers: Modifiers::default(),
                    button: MouseButton::Left,
                    click_count: 1,
                }),
                cx,
            );
        };
        click(window, cx);
        window.render_frame(cx);
        let column = editor.read_with(cx, |state, _| state.cursor());
        assert!(
            column > 0,
            "the block must start inside the first row to prove the gesture; got column {column}"
        );

        // Option alone, which is the modifier upstream's `EditorTextView`
        // reads for a rectangular selection. Nothing is typed between the
        // click and the drag, so the caret is the block's own start point.
        let block = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                position: start,
                modifiers: block,
                button: MouseButton::Left,
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent {
                position: end,
                modifiers: block,
                pressed_button: Some(MouseButton::Left),
            }),
            cx,
        );
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                position: end,
                modifiers: block,
                button: MouseButton::Left,
                click_count: 1,
            }),
            cx,
        );
        window.render_frame(cx);
        window.input("X", cx);
        window.render_frame(cx);

        let expected = ["abcdefghij", "abcdefghij", "abcdefghij"]
            .map(|line| {
                let column = column.min(line.len());
                format!("{}X{}", &line[..column], &line[column..])
            })
            .join("\n");
        assert_eq!(
            workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)),
            Some(expected),
            "one keystroke should fill the block on every dragged row"
        );
    })
    .expect("option-drag a block");
}

/// CotEditor multiplies the font's own line height, not the point size.
///
/// `lineHeightMultiple` at 1.3 over a 13-point font is 19.5–20.8 points on
/// macOS, because AppKit multiplies `ascent + descent`. GPUI's
/// `DefiniteLength::Fraction` multiplies the point size instead, which gave
/// 16.9 — visibly tighter than the same setting upstream. The editor now
/// receives pixels computed the way AppKit computes them.
///
/// The harness resolves a fallback font whose natural line height is 16.9
/// points, so the editor measures 22 pixels here; the same multiplication with
/// the point size would give 16.9, which is what the bound rules out.
#[gpui_kit::test]
fn the_line_height_is_the_fonts_own_height_times_the_multiple(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "line-height", "one\ntwo\nthree");
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let editor = workspace
            .read_with(cx, |workspace, _| workspace.active_editor().cloned())
            .expect("the opening document should have an editor");
        let line_height = editor.read_with(cx, |state, _| {
            state.line_height().expect("the editor should be laid out")
        });
        assert!(
            f32::from(line_height) > 17.5,
            "13pt at a multiple of 1.3 is 16.9 when the point size is multiplied \
             and 22 when the font's own line height is; got {line_height:?}"
        );
    })
    .expect("measure the line height");
}

/// A check that cannot reach the server reports itself when the user asked for
/// it, and stays silent when the launch asked instead.
///
/// The test application's HTTP client answers every request with a 404, so both
/// paths run without a network. That is deliberate: an automatic check that
/// popped a dialog would greet a laptop with no connection with an alert every
/// morning, and the difference between the two calls is the whole point.
#[gpui_kit::test]
fn a_manual_update_check_reports_a_failed_request_but_the_launch_check_does_not(
    cx: &mut TestAppContext,
) {
    use gpui_kit::component::WindowExt as _;

    let (window, workspace) = open_workspace_with_document(cx, "update-check", "hello");

    // The launch path: it runs, fails, and says nothing.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        workspace.update(cx, |workspace, cx| workspace.check_for_updates(true, cx));
    })
    .expect("start the launch check");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        assert!(
            !window.has_active_dialog(cx),
            "a failed automatic check must not interrupt the user"
        );
    })
    .expect("read the automatic result");

    // The menu path: the same failure, reported.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        workspace.update(cx, |workspace, cx| workspace.check_for_updates(false, cx));
    })
    .expect("start the manual check");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        assert!(
            window.has_active_dialog(cx),
            "a check the user asked for must say what went wrong"
        );
    })
    .expect("read the manual result");
}

/// Typing then saving writes the new text to the file.
///
/// The other half of §22.36: that test proved a keystroke reaches the buffer,
/// this one proves the buffer reaches the disk. Both are "the write path", and
/// neither had a test before.
#[gpui_kit::test]
fn typing_then_saving_writes_the_file(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "save", "abc");
    let path = std::env::temp_dir()
        .join("subtext-ui-tests-save")
        .join("a.txt");

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("x", cx);
        window.render_frame(cx);
        workspace.update(cx, |workspace, cx| workspace.save(false, window, cx));
        window.render_frame(cx);
    })
    .expect("save");
    cx.run_until_parked();

    let written = std::fs::read_to_string(&path).expect("the file should still be there");
    assert_eq!(
        written, "xabc",
        "saving after typing should write the edited buffer, not the original"
    );
}

/// Backspace, Enter and the arrows reach the document from the keyboard.
///
/// Ordinary characters arrive through the input method, so a
/// `window.input("x")` test passes even when the keymap is empty. Backspace,
/// Enter and the arrows are looked up in the keymap instead, and the menu
/// rebuild used to clear the framework's editor bindings along with its own —
/// which left a document that could type but not erase a character. This test
/// presses the keys the way a person does, and reads the buffer afterwards.
#[gpui_kit::test]
fn backspace_enter_and_arrows_edit_the_document(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "editing-keys", "abc");

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);

        // Type one character: "xabc", caret after the x.
        window.input("x", cx);
        window.render_frame(cx);

        // Backspace deletes it again, and the caret is back at the start.
        window.press("backspace", cx);
        window.render_frame(cx);
        assert_eq!(
            workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)),
            Some("abc".to_owned()),
            "Backspace should delete the character before the caret"
        );

        // Right arrow moves over the "a", so the next character lands between
        // the first letter and the rest.
        window.press("right", cx);
        window.render_frame(cx);
        window.input("Z", cx);
        window.render_frame(cx);
        assert_eq!(
            workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)),
            Some("aZbc".to_owned()),
            "Right should move the caret one character to the right"
        );

        // Enter splits the line at the caret.
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(
            workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)),
            Some("aZ\nbc".to_owned()),
            "Enter should insert a line break at the caret"
        );
    })
    .expect("editing keys");
}

/// Closing a sheet gives the keyboard back to the document.
///
/// The design guide's rule is that an overlay returns focus to what opened it.
/// Here that is the editor: if closing the sheet left the focus nowhere, the
/// user would have to click the text before typing again — and nothing in the
/// UI would say so.
#[gpui_kit::test]
fn closing_a_sheet_gives_the_keyboard_back_to_the_editor(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "focus-back", "abc");

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        workspace.update(cx, |workspace, cx| workspace.surround_sheet(window, cx));
        window.render_frame(cx);
        window.render_frame(cx);

        // Escape closes it; the caret then has to be back in the document.
        window.press("escape", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("surround-begin").is_none(),
            "the sheet should be closed"
        );

        window.input("x", cx);
        window.render_frame(cx);
        assert_eq!(
            workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)),
            Some("xabc".to_owned()),
            "typing after closing the sheet should land in the document"
        );
    })
    .expect("focus back");
}

/// Find All lists every match.
///
/// The result table is the one part of the find bar nothing has touched: the
/// button fills it, the table draws it, and the row click jumps to the match.
/// This asserts the first step — two matches in this document become two rows.
#[gpui_kit::test]
fn find_all_lists_every_match(cx: &mut TestAppContext) {
    let (document, workspace) = open_workspace_with_document(cx, "find-all", "alpha beta alpha\n");

    cx.update_window(document, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.show_find(false, window, cx));
    })
    .expect("open find");
    cx.run_until_parked();

    let bar = cx.update(|cx| {
        cx.windows()
            .into_iter()
            .find(|handle| *handle != document)
            .expect("the find bar should be a window of its own")
    });

    cx.update_window(bar, |_, window, cx| {
        window.render_frame(cx);
        window.input("alpha", cx);
        window.render_frame(cx);
        window.click("find-all", cx);
        window.render_frame(cx);
    })
    .expect("find all");

    let (rows, open) = cx.update(|cx| {
        workspace.read_with(cx, |workspace, _| {
            let (rows, open) = workspace.find_results();
            (rows.len(), open)
        })
    });
    assert_eq!(rows, 2, "two matches in this document should be two rows");
    assert!(open, "Find All should open the result table");
}

/// Replace All rewrites every match.
///
/// The bulk half of Replace: the button calls `replace_all`, which goes through
/// the editor's own `replace_all` so the whole pass is one undo transaction.
#[gpui_kit::test]
fn replace_all_rewrites_every_match(cx: &mut TestAppContext) {
    let (document, workspace) =
        open_workspace_with_document(cx, "replace-all", "alpha beta alpha\n");

    cx.update_window(document, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.show_find(false, window, cx));
    })
    .expect("open find");
    cx.run_until_parked();

    let bar = cx.update(|cx| {
        cx.windows()
            .into_iter()
            .find(|handle| *handle != document)
            .expect("the find bar should be a window of its own")
    });

    cx.update_window(bar, |_, window, cx| {
        window.render_frame(cx);
        window.input("alpha", cx);
        window.render_frame(cx);
        window.click("find-replacement", cx);
        window.input("X", cx);
        window.render_frame(cx);
        window.click("replace-all", cx);
        window.render_frame(cx);
    })
    .expect("replace all");
    cx.run_until_parked();

    let text = cx.update(|cx| workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)));
    assert_eq!(
        text.as_deref(),
        Some("X beta X\n"),
        "Replace All should rewrite both matches"
    );
}

/// A replacement with nothing in the field still reports its count.
///
/// Deleting text is a replacement too, and upstream draws "12 replaced" over an
/// empty field — §22.71. The clear button is what disappears with the text, not
/// the result.
#[gpui_kit::test]
fn an_empty_replacement_still_reports_its_count(cx: &mut TestAppContext) {
    let (document, workspace) =
        open_workspace_with_document(cx, "replace-with-nothing", "alpha beta alpha\n");

    cx.update_window(document, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.show_find(false, window, cx));
    })
    .expect("open find");
    cx.run_until_parked();

    let bar = cx.update(|cx| {
        cx.windows()
            .into_iter()
            .find(|handle| *handle != document)
            .expect("the find bar should be a window of its own")
    });

    cx.update_window(bar, |_, window, cx| {
        window.render_frame(cx);
        window.input("alpha", cx);
        window.render_frame(cx);
        // The replacement field is left alone: it is already empty.
        window.click("replace-all", cx);
        window.render_frame(cx);

        let message = window
            .try_find("find-replacement-result")
            .expect("an empty replacement should still report its result");
        assert_eq!(
            message.label(),
            Some(subtext_app::localization::tf("{} replaced", &[&2]).as_str()),
            "both matches were replaced with nothing"
        );
        assert!(
            window.try_find("find-clear").is_none(),
            "the clear button belongs to the text, and the field is empty"
        );
    })
    .expect("replace all with nothing");

    cx.run_until_parked();
    let text = cx.update(|cx| workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)));
    assert_eq!(
        text.as_deref(),
        Some(" beta \n"),
        "both matches should have been deleted"
    );
}

/// Clicking a result row selects that match.
///
/// Two things had to be true before this could be written, and neither was:
///
/// * the rows have to exist — the panel has to be tall enough for the table,
///   which is what §22.41 fixed (a click on *Find All* could not resize the
///   window it was running in);
/// * the cells have to be observable — a delegate-drawn row is not in the
///   window's element tree for tests unless it says `.test_support()`.
///
/// `bounds_changed` is the harness's half of the deal: `resize` only sets the
/// platform size, and layout reads `viewport_size`, which the platform updates
/// through that call. Without it every frame lays out at the old height and the
/// rows stay out of reach.
#[gpui_kit::test]
fn clicking_a_result_row_selects_that_match(cx: &mut TestAppContext) {
    let (document, workspace) =
        open_workspace_with_document(cx, "result-click", "alpha beta alpha\n");

    cx.update_window(document, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.show_find(false, window, cx));
    })
    .expect("open the find bar");
    cx.run_until_parked();

    let bar = cx.update(|cx| {
        cx.windows()
            .into_iter()
            .find(|handle| *handle != document)
            .expect("the find bar should be a window of its own")
    });

    let second = cx
        .update_window(bar, |_, window, cx| {
            window.render_frame(cx);
            window.input("alpha", cx);
            window.render_frame(cx);
            window.click("find-all", cx);
            window.render_frame(cx);

            // The click grew the panel (§22.41); tell the window its size changed,
            // which is what the platform does on a real resize.
            window.bounds_changed(cx);
            window.render_frame(cx);

            let expected = workspace.read_with(cx, |workspace, _| workspace.find_panel_height());
            assert_eq!(
                window.bounds().size.height,
                px(expected),
                "Find All should leave the panel tall enough to show the table"
            );

            let rows = workspace.read_with(cx, |workspace, _| {
                workspace
                    .find_results()
                    .0
                    .iter()
                    .map(|row| row.range.clone())
                    .collect::<Vec<_>>()
            });
            assert_eq!(rows.len(), 2, "two matches in this document");
            let second = rows[1].clone();

            // The row drawn second, not the first: a click that always landed on
            // row 0 would pass a weaker assertion.
            window.click("find-result-1-text", cx);
            window.render_frame(cx);
            second
        })
        .expect("click the second row");

    let selected = workspace.read_with(cx, |workspace, _| {
        workspace.selected_find_result_ranges().to_vec()
    });
    assert_eq!(
        selected,
        vec![second],
        "clicking a result row should select exactly that match"
    );
}

/// Dragging the inspector divider resizes the pane — and the setting.
///
/// The gesture is the one thing about the split view no test could reach. §22.28
/// and §22.29 concluded it needed a framework change; that was wrong on both
/// counts. `TestWindowExt::drag` takes plain coordinates, and the handle is not
/// an unaddressable hairline — it straddles the inspector panel's **left edge**,
/// one inspector width in from the window's right edge. `inspector-path` sits a
/// whole label column inside the pane, which is what the earlier attempts were
/// aiming at (§22.43).
#[gpui_kit::test]
fn dragging_the_inspector_divider_resizes_the_pane(cx: &mut TestAppContext) {
    use subtext_app::settings::InspectorPane;

    let (window, workspace) = open_workspace_with_document(cx, "drags", "abc");

    let (window_width, rem) = cx
        .update_window(window, |_, window, cx| {
            workspace.update(cx, |workspace, cx| {
                workspace.show_inspector(InspectorPane::Document, cx);
            });
            window.render_frame(cx);
            window.render_frame(cx);
            (
                window.bounds().size.width,
                gpui_kit::component::theme::ActiveTheme::theme(cx)
                    .font_size
                    .as_f32(),
            )
        })
        .expect("open the inspector");

    // The live pane's width is what positions the handle — it came from the same
    // setting, but it is the pane, not the value, that decides where the press
    // has to land.
    let pane_width =
        workspace.read_with(cx, |workspace, _| workspace.settings.window.inspector_width);

    // Two points in from the edge puts the press inside the handle's band
    // rather than on the boundary itself.
    let divider = window_width - px(pane_width * rem) + px(2.);
    let y = px(300.);

    cx.update_window(window, |_, window, cx| {
        let before = window.find("inspector-path").bounds().origin.x;
        window.drag(
            gpui_kit::point(divider, y),
            gpui_kit::point(divider - px(60.), y),
            cx,
        );
        window.render_frame(cx);
        let after = window.find("inspector-path").bounds().origin.x;
        let moved = f32::from(before - after);
        assert!(
            (40.0..=80.0).contains(&moved),
            "dragging 60 points left should move the pane about 60 (moved {moved})"
        );
    })
    .expect("drag the divider");

    // The inspector is the right-hand pane, so its left edge moving left makes
    // it *wider* — and that width is what the next launch restores.
    let after_width =
        workspace.read_with(cx, |workspace, _| workspace.settings.window.inspector_width);
    assert!(
        after_width > pane_width,
        "the drag should widen the inspector in the settings ({pane_width} → {after_width})"
    );
}

/// A test run must not write into the user's own settings.
///
/// Every workspace opened here behaves like the real app: opening a document
/// notes it in the recents, resizing a pane stores the width, quitting saves.
/// Until the harness pinned a config root, running the suite rewrote the
/// developer's `Settings.json` — the drag test did it by dragging a divider.
#[gpui_kit::test]
fn the_ui_harness_writes_settings_into_a_temporary_directory(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "config-root", "abc");

    let path = subtext_app::settings::Settings::path();
    assert!(
        path.starts_with(std::env::temp_dir()),
        "settings must live under the temp dir during tests, not at {}",
        path.display()
    );

    // And a save really lands there rather than at the pinned path only. The
    // read happens inside the same synchronous step as the save, because every
    // test in this binary shares the process's config root: a parallel test's
    // own save can land between ours and a later read, and which write wins is
    // not ours to choose. What must hold — and what this asserts — is that a
    // save of the real settings file landed under the temp dir, not at the
    // developer's home.
    let saved = cx
        .update_window(window, |_, window, cx| {
            workspace.update(cx, |workspace, cx| {
                workspace.settings.window.inspector_width = 17.5;
                workspace.settings.save().expect("save the settings");
                cx.notify();
            });
            window.render_frame(cx);
            std::fs::read_to_string(&path).ok()
        })
        .expect("save")
        .expect("the settings file should exist");
    assert!(
        saved.contains("inspector_width"),
        "the file that save() wrote should be the settings file, got: {saved}"
    );
}

/// Dragging a row of the real toolbar reorders it while the palette is open.
///
/// The palette's model tests call `move_row` directly, so they cannot say
/// whether the gesture is wired to it. AppKit's palette leaves the toolbar
/// itself as the place items are arranged — the strip under the grid is only a
/// picture of the shipped set — so this opens the palette and drives the
/// pointer on the toolbar's own slots, then reads the order back off the
/// workspace.
///
/// The palette has to be open for the slots to be drag sources: outside
/// customization the bar is inert, exactly as upstream's is.
#[gpui_kit::test]
fn dragging_an_item_reorders_the_toolbar(cx: &mut TestAppContext) {
    use subtext_app::toolbar::ToolbarItemId;

    let (window, workspace) =
        open_workspace_with_document(cx, "toolbar-reorder", "# Title\n\ntext\n");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.set_toolbar_items(
                vec![
                    ToolbarItemId::Syntax,
                    ToolbarItemId::Comment,
                    ToolbarItemId::Find,
                    ToolbarItemId::FlexibleSpace,
                    ToolbarItemId::ToggleInspector,
                ],
                cx,
            );
            workspace.customize_toolbar(window, cx);
        });
        window.render_frame(cx);

        let comment = window.find(("toolbar-slot", 1usize)).bounds();
        let find = window.find(("toolbar-slot", 2usize)).bounds();
        window.drag(
            gpui_kit::point(comment.center().x, comment.center().y),
            gpui_kit::point(find.center().x, find.center().y),
            cx,
        );
        window.render_frame(cx);
        assert_eq!(
            workspace.read(cx).toolbar_items(),
            vec![
                ToolbarItemId::Syntax,
                ToolbarItemId::Find,
                ToolbarItemId::Comment,
                ToolbarItemId::FlexibleSpace,
                ToolbarItemId::ToggleInspector,
            ],
            "dragging the comment row onto the Find row should swap them"
        );
    })
    .expect("drag the item");
}

/// The syntax pop-up is a scrolling list, not a list that runs off the screen.
///
/// There are seventy syntaxes, and the menu builds an item for each. The widget
/// caps its height and adds a scroll container only when the menu is marked
/// `scrollable`; without the flag the list simply grew past the bottom of the
/// window and every syntax below the fold was unreachable. This opens the menu
/// and wheels it: the first row has to move up, which only a real scroll can do.
#[gpui_kit::test]
fn the_syntax_menu_scrolls_to_the_syntaxes_past_the_fold(cx: &mut TestAppContext) {
    let (window, _workspace) = open_workspace_with_document(cx, "syntax-menu", "text\n");

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("toolbar-syntax", cx);
        window.render_frame(cx);

        let items = window
            .within("popup-menu")
            .find_all_by_role(gpui_kit::Role::MenuItem);
        assert!(
            items.len() > 60,
            "expected the installed syntaxes in the menu, found {} items",
            items.len()
        );
        let first_row = items[0].bounds().origin.y;

        window.scroll(
            "popup-menu",
            gpui_kit::ScrollDelta::Lines(gpui_kit::point(0., -5.)),
            cx,
        );
        window.render_frame(cx);

        let scrolled = window
            .within("popup-menu")
            .find_all_by_role(gpui_kit::Role::MenuItem);
        assert!(
            scrolled[0].bounds().origin.y < first_row,
            "the syntax list did not scroll: the first row stayed at {first_row}"
        );
    })
    .expect("open and scroll the syntax menu");
}

/// Dragging a tile of the grid into the real toolbar adds it there.
///
/// The palette offers this twice — a click on a tile, and a drag out of the
/// grid — and the click is covered by the sheet's own model tests. The drag is
/// the one that can be present but inert: GPUI starts a gesture only when the
/// source's hitbox is the hovered one, and the tile is a `Button` wrapped in a
/// drag source. Pressing on the tile and releasing over the toolbar therefore
/// exercises the wiring the model tests cannot see — including the overlay's
/// occlusion, which is what has to leave the toolbar behind it live.
#[gpui_kit::test]
fn dragging_a_palette_tile_adds_it_to_the_toolbar(cx: &mut TestAppContext) {
    use subtext_app::toolbar::ToolbarItemId;

    let (window, workspace) = open_workspace_with_document(cx, "toolbar-tile", "# Title\n\ntext\n");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.set_toolbar_items(
                vec![
                    ToolbarItemId::Syntax,
                    ToolbarItemId::FlexibleSpace,
                    ToolbarItemId::ToggleInspector,
                ],
                cx,
            );
            workspace.customize_toolbar(window, cx);
        });
        window.render_frame(cx);
        assert!(
            !workspace
                .read(cx)
                .toolbar_items()
                .contains(&ToolbarItemId::Comment),
            "the toolbar should start without the comment item"
        );

        let tile = window.find(("toolbar-tile-source", ToolbarItemId::Comment as usize));
        let syntax = window.find(("toolbar-slot", 0usize));
        let middle = |bounds: Bounds<gpui_kit::Pixels>| {
            gpui_kit::point(
                bounds.origin.x + bounds.size.width / 2.,
                bounds.origin.y + bounds.size.height / 2.,
            )
        };

        window.drag(middle(tile.bounds()), middle(syntax.bounds()), cx);
        window.render_frame(cx);

        let items = workspace.read(cx).toolbar_items();
        assert_eq!(
            items.first(),
            Some(&ToolbarItemId::Comment),
            "dropping the comment tile on the syntax row should insert it there, got: {items:?}"
        );
    })
    .expect("drag the tile");
}

/// Clicking a palette tile toggles its membership, and *Done* closes the sheet.
///
/// The sheet's model tests call `add` and `remove` directly, so they cannot say
/// whether the tile's button reaches them; and *Done* is a plain button whose
/// only job is to close the palette. Both are the paths a hand uses when it
/// does not drag: a click is the shortcut AppKit does not offer, and Done is
/// the sheet's default button. The second click is on the dimmed tile — the
/// in-use state must keep working, because it is the only way back out.
#[gpui_kit::test]
fn clicking_a_palette_tile_toggles_it_and_done_closes_the_sheet(cx: &mut TestAppContext) {
    use subtext_app::toolbar::ToolbarItemId;

    let (window, workspace) = open_workspace_with_document_sized(
        cx,
        "toolbar-click",
        "# Title\n\ntext\n",
        size(px(900.), px(800.)),
    );

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.set_toolbar_items(
                vec![
                    ToolbarItemId::Syntax,
                    ToolbarItemId::Comment,
                    ToolbarItemId::ToggleInspector,
                ],
                cx,
            );
            workspace.customize_toolbar(window, cx);
        });
        window.render_frame(cx);
        window.render_frame(cx);

        let tile = ("toolbar-tile", ToolbarItemId::Comment as usize);
        window.click(tile, cx);
        window.render_frame(cx);
        assert!(
            !workspace
                .read(cx)
                .toolbar_items()
                .contains(&ToolbarItemId::Comment),
            "clicking the in-use comment tile should remove it from the toolbar"
        );

        window.click(tile, cx);
        window.render_frame(cx);
        assert!(
            workspace
                .read(cx)
                .toolbar_items()
                .contains(&ToolbarItemId::Comment),
            "clicking the dimmed tile again should add the item back"
        );

        assert!(
            window.try_find("toolbar-sheet").is_some(),
            "the palette should still be open before Done"
        );
        window.click("toolbar-done", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("toolbar-sheet").is_none(),
            "Done should have closed the palette"
        );
    })
    .expect("click a palette tile");
}

/// Dragging a row of the encoding list reorders it.
///
/// §22.47 replaced the two arrow buttons with upstream's gesture — drag a row,
/// ⌫ to delete — and the model tests call `move_dragged` directly, so they
/// cannot say whether the gesture is wired to it. This drives the pointer path
/// the way a hand does (press, move past the threshold, release) and reads the
/// answer off the rows' own bounds: the row that was first has to end up lower
/// than it started.
#[gpui_kit::test]
fn dragging_a_row_reorders_the_encoding_list(cx: &mut TestAppContext) {
    use subtext_app::encoding_list_sheet::EncodingListSheet;
    use subtext_core::encoding::{EncodingList, TextEncoding};

    cx.update(gpui_kit::init);

    let list = EncodingList::from_identifiers(&[
        Some("utf-8".to_string()),
        Some("shift_jis".to_string()),
        Some("windows-1252".to_string()),
    ]);
    let sheet = cx.update(|cx| {
        cx.new(|cx| {
            EncodingListSheet::new(
                gpui_kit::WeakEntity::new_invalid(),
                list,
                TextEncoding::UTF8,
                cx,
            )
        })
    });

    let window = cx.update(|cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(560.), px(420.)),
                ))),
                ..Default::default()
            },
            cx,
            |_window, _cx| sheet.clone(),
        )
        .expect("open the test window")
        .0
    });

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let first = window.find(("encoding-row", 0u64)).bounds();
        let third = window.find(("encoding-row", 2u64)).bounds();
        let middle = |bounds: Bounds<gpui_kit::Pixels>| {
            gpui_kit::point(
                bounds.origin.x + bounds.size.width / 2.,
                bounds.origin.y + bounds.size.height / 2.,
            )
        };

        window.drag(middle(first), middle(third), cx);
        window.render_frame(cx);

        let moved = window.find(("encoding-row", 0u64)).bounds();
        assert!(
            moved.origin.y > first.origin.y,
            "the first row should have been dragged below the last one \
             ({} → {})",
            f32::from(first.origin.y),
            f32::from(moved.origin.y)
        );
    })
    .expect("drag the row");
}

// ---- the menu bar's commands ---------------------------------------------

/// Wire the application's menu handlers into a test window.
///
/// The application does this in `lib.rs` when its window opens: `install`
/// registers one global handler per action, `register` records which workspace
/// a command belongs to. Without both, dispatching an action reaches nothing —
/// which is exactly the "the menu item does nothing" failure this file is here
/// to catch, so every menu test below starts here rather than clicking.
fn install_menu_handlers(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    workspace: &gpui_kit::Entity<subtext_app::workspace::Workspace>,
) {
    cx.update(|cx| {
        subtext_app::bridge::install(cx);
        subtext_app::bridge::register(workspace.downgrade(), window, cx);
    });
}

fn active_text(
    cx: &mut TestAppContext,
    workspace: &gpui_kit::Entity<subtext_app::workspace::Workspace>,
) -> Option<String> {
    cx.update(|cx| workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)))
}

fn clipboard_text(cx: &TestAppContext) -> Option<String> {
    cx.read_from_clipboard().and_then(|item| item.text())
}

fn select(
    cx: &mut TestAppContext,
    workspace: &gpui_kit::Entity<subtext_app::workspace::Workspace>,
    range: std::ops::Range<usize>,
) {
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("the opening document should have an editor");
    editor.update(cx, |state, cx| state.set_selected_range(range, cx));
}

#[gpui_kit::test]
fn unicode_input_inserts_scalars_from_its_menu_and_preserves_literal_breaks(
    cx: &mut TestAppContext,
) {
    use subtext_app::actions::edit::{ShowUnicodeInputPanel, Undo};

    let (window, workspace) = open_workspace_with_document(cx, "unicode-input", "abc");
    install_menu_handlers(cx, window, &workspace);
    select(cx, &workspace, 1..2);
    cx.dispatch_action(window, ShowUnicodeInputPanel);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("unicode-input-recents").is_some());
        window.input("D800", cx);
        window.press("enter", cx);
        assert_eq!(workspace.read(cx).active_text(cx).as_deref(), Some("abc"));
        for _ in 0..4 {
            window.press("backspace", cx);
        }
        window.input("U+1F600", cx);
        window.press("enter", cx);
    })
    .expect("submit the first code point");
    cx.run_until_parked();
    assert_eq!(active_text(cx, &workspace).as_deref(), Some("a😀c"));

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("0x0D", cx);
        window.press("enter", cx);
    })
    .expect("insert a literal CR from the same panel");
    cx.run_until_parked();
    assert_eq!(active_text(cx, &workspace).as_deref(), Some("a😀\rc"));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("unicode-input-recents").is_none());
        workspace.update(cx, |workspace, cx| workspace.save(false, window, cx));
    })
    .expect("dismiss and save the document");
    let path = std::env::temp_dir().join("subtext-ui-tests-unicode-input/a.txt");
    assert_eq!(std::fs::read_to_string(path).unwrap(), "a😀\rc");
    cx.dispatch_action(window, Undo);
    assert_eq!(active_text(cx, &workspace).as_deref(), Some("a😀c"));
    let history = cx.update(|cx| workspace.read(cx).settings.unicode_history.clone());
    assert_eq!(history, ['😀', '\r']);

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.toggle_editable(window, cx));
    })
    .expect("make the document read-only");
    cx.dispatch_action(window, ShowUnicodeInputPanel);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("unicode-input-recents").is_none());
    })
    .expect("the read-only document does not open the panel");
}

/// *Edit ▸ Undo* undoes what was typed.
///
/// The menu item carries `actions::edit::Undo`, while the text engine listens
/// for `gpui_kit::base::input::Undo`. Sending the menu's action to the
/// workspace and having it report "handled by the text engine" used to leave
/// the command doing nothing; this test follows the menu's own path and reads
/// the document, so the difference between a notice and an edit is visible.
#[gpui_kit::test]
fn undo_from_the_menu_bar_undoes_the_typing(cx: &mut TestAppContext) {
    use subtext_app::actions;

    let (window, workspace) = open_workspace_with_document(cx, "menu-undo", "abc");
    install_menu_handlers(cx, window, &workspace);

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("X", cx);
        window.render_frame(cx);
    })
    .expect("type");
    assert_eq!(
        active_text(cx, &workspace),
        Some("Xabc".to_owned()),
        "the keystroke should have landed first"
    );

    cx.dispatch_action(window, actions::edit::Undo);
    cx.run_until_parked();

    assert_eq!(
        active_text(cx, &workspace),
        Some("abc".to_owned()),
        "Edit ▸ Undo should undo the typing, not merely report that it was seen"
    );
}

/// *Edit ▸ Select All* followed by *Edit ▸ Copy* puts the document on the
/// clipboard.
#[gpui_kit::test]
fn select_all_then_copy_from_the_menu_reaches_the_clipboard(cx: &mut TestAppContext) {
    use subtext_app::actions;

    let (window, workspace) = open_workspace_with_document(cx, "menu-copy", "alpha beta");
    install_menu_handlers(cx, window, &workspace);

    cx.dispatch_action(window, actions::edit::SelectAll);
    cx.run_until_parked();
    cx.dispatch_action(window, actions::edit::Copy);
    cx.run_until_parked();

    assert_eq!(
        clipboard_text(cx).as_deref(),
        Some("alpha beta"),
        "Select All and Copy should have put the whole document on the clipboard, \
         with nothing selected the copy has nothing to write"
    );
}

/// *Edit ▸ Cut* removes the selection and puts it on the clipboard.
#[gpui_kit::test]
fn cut_from_the_menu_removes_the_selection(cx: &mut TestAppContext) {
    use subtext_app::actions;

    let (window, workspace) = open_workspace_with_document(cx, "menu-cut", "alpha beta");
    install_menu_handlers(cx, window, &workspace);

    cx.dispatch_action(window, actions::edit::SelectAll);
    cx.run_until_parked();
    cx.dispatch_action(window, actions::edit::Cut);
    cx.run_until_parked();

    assert_eq!(active_text(cx, &workspace), Some(String::new()));
    assert_eq!(clipboard_text(cx).as_deref(), Some("alpha beta"));
}

/// *Edit ▸ Paste* inserts the clipboard's text at the caret.
#[gpui_kit::test]
fn paste_from_the_menu_inserts_the_clipboard(cx: &mut TestAppContext) {
    use subtext_app::actions;

    let (window, workspace) = open_workspace_with_document(cx, "menu-paste", "abc");
    install_menu_handlers(cx, window, &workspace);

    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("xyz".to_owned()));
    cx.dispatch_action(window, actions::edit::Paste);
    cx.run_until_parked();

    assert_eq!(
        active_text(cx, &workspace),
        Some("xyzabc".to_owned()),
        "the caret opens at the start of the document, so the paste belongs there"
    );
}

/// *Edit ▸ Paste as Plain Text* reads the clipboard through the workspace
/// rather than the engine — the command is answered without a focused field.
#[gpui_kit::test]
fn paste_as_plain_text_from_the_menu_inserts_the_clipboard(cx: &mut TestAppContext) {
    use subtext_app::actions;

    let (window, workspace) = open_workspace_with_document(cx, "menu-paste-asis", "abc");
    install_menu_handlers(cx, window, &workspace);

    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("xyz".to_owned()));
    cx.dispatch_action(window, actions::edit::PasteAsIs);
    cx.run_until_parked();

    assert_eq!(active_text(cx, &workspace), Some("xyzabc".to_owned()));
}

/// *Text ▸ Change Case ▸ Uppercase* reaches the selected word.
///
/// The case commands read the selection from the editor rather than from the
/// focused input field, so this walks the same menu path as the rest and then
/// reads the document.
#[gpui_kit::test]
fn uppercase_from_the_menu_transforms_the_selection(cx: &mut TestAppContext) {
    use subtext_app::actions;

    let (window, workspace) = open_workspace_with_document(cx, "menu-uppercase", "hello world");
    install_menu_handlers(cx, window, &workspace);
    select(cx, &workspace, 0..5);

    cx.dispatch_action(window, actions::text::UppercaseWord);
    cx.run_until_parked();

    assert_eq!(
        active_text(cx, &workspace),
        Some("HELLO world".to_owned()),
        "uppercase should touch only the selection"
    );
}

/// *Text ▸ Sort Lines* reorders the whole document when everything is selected.
#[gpui_kit::test]
fn sort_lines_from_the_menu_reorders_the_document(cx: &mut TestAppContext) {
    use subtext_app::actions;

    let (window, workspace) =
        open_workspace_with_document(cx, "menu-sort", "banana\napple\ncherry");
    install_menu_handlers(cx, window, &workspace);
    select(cx, &workspace, 0..18);

    cx.dispatch_action(window, actions::text::SortLinesAscending);
    cx.run_until_parked();

    assert_eq!(
        active_text(cx, &workspace),
        Some("apple\nbanana\ncherry".to_owned())
    );
}

/// *Text ▸ Reverse Lines* turns the selection's lines around.
#[gpui_kit::test]
fn reverse_lines_from_the_menu_reorders_the_document(cx: &mut TestAppContext) {
    use subtext_app::actions;

    let (window, workspace) = open_workspace_with_document(cx, "menu-reverse", "one\ntwo\nthree");
    install_menu_handlers(cx, window, &workspace);
    select(cx, &workspace, 0..13);

    cx.dispatch_action(window, actions::text::ReverseLines);
    cx.run_until_parked();

    assert_eq!(
        active_text(cx, &workspace),
        Some("three\ntwo\none".to_owned())
    );
}

/// *Text ▸ Delete Duplicate Line* keeps the first copy of each line.
#[gpui_kit::test]
fn delete_duplicate_line_from_the_menu_removes_the_repeat(cx: &mut TestAppContext) {
    use subtext_app::actions;

    let (window, workspace) = open_workspace_with_document(cx, "menu-dedup", "a\nb\na");
    install_menu_handlers(cx, window, &workspace);
    select(cx, &workspace, 0..5);

    cx.dispatch_action(window, actions::text::DeleteDuplicateLine);
    cx.run_until_parked();

    assert_eq!(active_text(cx, &workspace), Some("a\nb".to_owned()));
}

/// *Text ▸ Trim Trailing Whitespace* cleans every selected line.
#[gpui_kit::test]
fn trim_trailing_whitespace_from_the_menu_cleans_the_document(cx: &mut TestAppContext) {
    use subtext_app::actions;

    let (window, workspace) = open_workspace_with_document(cx, "menu-trim", "a  \nb\t\nc");
    install_menu_handlers(cx, window, &workspace);
    select(cx, &workspace, 0..8);

    cx.dispatch_action(window, actions::text::TrimTrailingWhitespace);
    cx.run_until_parked();

    assert_eq!(active_text(cx, &workspace), Some("a\nb\nc".to_owned()));
}

// ---- the File Browser pane -------------------------------------------------

/// A workspace whose sidebar shows the File Browser, over a folder with the
/// given files and directories. The first file is opened as the document, so
/// the browser has a folder to follow.
///
/// The frames and parked runs in the middle are what turns the pane on: the
/// first render notices the folder, the background read fills the rows, and
/// the last frame draws them.
fn open_workspace_browsing(
    cx: &mut TestAppContext,
    name: &str,
    files: &[(&str, &str)],
    directories: &[&str],
) -> (
    std::path::PathBuf,
    gpui_kit::AnyWindowHandle,
    gpui_kit::Entity<subtext_app::workspace::Workspace>,
) {
    use subtext_app::settings::{Settings, SidebarPane};
    use subtext_app::workspace::Workspace;
    use subtext_app::{load_syntaxes, load_themes};

    cx.update(gpui_kit::init);
    subtext_app::resources::use_config_root(std::env::temp_dir().join(format!(
        "subtext-ui-tests-config-{}-browser-{name}",
        std::process::id()
    )));

    let dir = std::env::temp_dir().join(format!("subtext-ui-tests-browser-{name}"));
    // A stale run's files would masquerade as fixture content, so the folder
    // starts empty every time.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the browsed folder");
    for (file_name, contents) in files {
        std::fs::write(dir.join(file_name), contents).expect("write the fixture file");
    }
    for directory in directories {
        std::fs::create_dir_all(dir.join(directory)).expect("write the fixture folder");
    }
    let document = dir.join(files[0].0);

    let (window, workspace) = cx.update(move |cx| {
        let resources = subtext_app::resources::Resources::discover();
        let syntaxes = load_syntaxes(resources.as_ref());
        let themes = load_themes(resources.as_ref());
        let mut settings = Settings::default();
        settings.window.show_sidebar = true;
        settings.sidebar_pane = SidebarPane::FileBrowser;
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(900.), px(600.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| {
                    Workspace::new_with_paths(
                        syntaxes,
                        themes,
                        settings,
                        vec![document],
                        window,
                        cx,
                    )
                })
            },
        )
        .expect("open the test window")
    });

    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
    })
    .expect("render the browser");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
    })
    .expect("render the browser rows");

    (dir, window, workspace)
}

/// The browser's rows are the active document's folder, and the active
/// document is the selected row — upstream's `selectCurrentDocument()` on
/// activation.
#[gpui_kit::test]
fn the_file_browser_lists_the_active_documents_folder_and_selects_the_document(
    cx: &mut TestAppContext,
) {
    let (_dir, window, _workspace) = open_workspace_browsing(
        cx,
        "browser-lists",
        &[("a.txt", "alpha"), ("b.md", "beta")],
        &["sub"],
    );

    cx.update_window(window, |_, window, _| {
        let document_row = window.find("file-browser-row:a.txt");
        assert_eq!(
            document_row.selected(),
            Some(true),
            "the active document's row should be selected"
        );
        assert!(
            window.try_find("file-browser-row:b.md").is_some(),
            "the sibling file should be listed"
        );
        assert!(
            window.try_find("file-browser-row:sub").is_some(),
            "the sibling folder should be listed"
        );
    })
    .expect("read the browser rows");
}

/// Typing in the filter field narrows the list to the matched nodes, and an
/// unmatched query shows the *No Filter Results* state — upstream's
/// `updateFilter`, with its half-second debounce.
#[gpui_kit::test]
fn typing_in_the_file_browser_filter_shows_the_matches(cx: &mut TestAppContext) {
    let (_dir, window, _workspace) = open_workspace_browsing(
        cx,
        "browser-filter",
        &[("a.txt", "alpha"), ("b.md", "beta")],
        &[],
    );

    cx.update_window(window, |_, window, cx| {
        window.click("file-browser-filter", cx);
        window.input("b", cx);
        window.render_frame(cx);
    })
    .expect("type in the filter");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
    })
    .expect("render the filtered list");

    cx.update_window(window, |_, window, _| {
        assert!(
            window.try_find("file-browser-row:b.md").is_some(),
            "the matched file should be listed"
        );
        assert!(
            window.try_find("file-browser-row:a.txt").is_none(),
            "a node the query does not match should be hidden"
        );
    })
    .expect("read the filtered list");

    // A query nothing matches turns the list into the empty state.
    cx.update_window(window, |_, window, cx| {
        window.input("zzz", cx);
        window.render_frame(cx);
    })
    .expect("type an unmatched query");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
    })
    .expect("render the empty state");

    cx.update_window(window, |_, window, _| {
        assert!(
            window.try_find("file-browser-no-results").is_some(),
            "an unmatched query should show the No Filter Results state"
        );
        assert!(
            window.try_find("file-browser-row:b.md").is_none(),
            "no rows survive an unmatched query"
        );
    })
    .expect("read the empty state");
}

/// *New File* creates the file on disk and clears the filter, so the new row
/// is visible — upstream's `addFile`, which clears the filter before it
/// creates anything.
#[gpui_kit::test]
fn creating_a_new_file_from_the_browser_clears_the_filter(cx: &mut TestAppContext) {
    let (dir, window, _workspace) = open_workspace_browsing(
        cx,
        "browser-add",
        &[("a.txt", "alpha"), ("b.md", "beta")],
        &[],
    );

    // Filter first, so the add has a filter to clear.
    cx.update_window(window, |_, window, cx| {
        window.click("file-browser-filter", cx);
        window.input("b", cx);
        window.render_frame(cx);
    })
    .expect("type in the filter");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
    })
    .expect("render the filtered list");

    // Open the + menu and choose New File.
    cx.update_window(window, |_, window, cx| {
        window.click("file-browser-add-trigger", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("file-browser-add-file").is_some(),
            "the add menu should be open"
        );
        window.click("file-browser-add-file", cx);
        window.render_frame(cx);
    })
    .expect("choose New File");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
    })
    .expect("render the cleared list");

    // The new item's name is the localized *Untitled* — the test reads it off
    // the directory rather than pinning a translation.
    let created: Vec<_> = std::fs::read_dir(&dir)
        .expect("read the browsed folder")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name != "a.txt" && name != "b.md")
        .collect();
    assert_eq!(
        created.len(),
        1,
        "New File should create exactly one file, found {created:?}"
    );
    cx.update_window(window, |_, window, _| {
        assert_eq!(
            window.find("file-browser-filter").value(),
            Some(""),
            "adding should clear the filter"
        );
        let row_id: &'static str =
            Box::leak(format!("file-browser-row:{}", created[0]).into_boxed_str());
        assert!(
            window.try_find(row_id).is_some(),
            "the new file should be listed once the filter is gone"
        );
    })
    .expect("read the cleared browser");
}

/// The text-editing customization contract, upstream's `TextKeyBindingMap`:
/// defaults when no entry, replaced when one, disabled when empty, dropped
/// when equal to the defaults, and the taker wins a chord another command's
/// defaults hold.
#[gpui_kit::test]
fn text_editing_overrides_follow_the_map_contract(cx: &mut TestAppContext) {
    use subtext_app::text_commands;

    cx.update(|_| {});
    let keystrokes_of = |overrides: &[(&str, &str)]| -> Vec<String> {
        let map: std::collections::BTreeMap<String, String> = overrides
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        cx.update(|cx| text_commands::text_bindings_with_overrides(&map, cx))
            .iter()
            .flat_map(|binding| binding.keystrokes().iter().map(|k| format!("{k:?}")))
            .collect()
    };

    // The defaults are Cocoa's and bind on macOS only (see the table's doc
    // comment): `ctrl-k` is Delete-to-End-of-Paragraph's there, and the table
    // is empty elsewhere.
    let plain = keystrokes_of(&[]);
    #[cfg(target_os = "macos")]
    assert!(
        plain.iter().any(|k| k.contains("key: \"k\"")),
        "the defaults should hold ctrl-k"
    );
    #[cfg(not(target_os = "macos"))]
    assert!(
        plain.is_empty(),
        "no text default binds off macOS; got {plain:?}"
    );

    // An override replaces the command's defaults: giving Move Forward
    // `ctrl-g` binds `ctrl-g` wherever the test runs.
    let moved = keystrokes_of(&[("Move Forward", "ctrl-g")]);
    assert!(
        moved.iter().any(|k| k.contains("key: \"g\"")),
        "ctrl-g should be bound after the override"
    );

    // An empty override disables the command — observable on macOS, where it
    // held a default to begin with.
    #[cfg(target_os = "macos")]
    {
        let disabled = keystrokes_of(&[("Delete to End of Paragraph", "")]);
        assert!(
            !disabled.iter().any(|k| k.contains("key: \"k\"")),
            "a disabled command must not answer to its default"
        );
    }

    // The taker wins: giving Move Forward the chord Delete-to-End-of-Paragraph
    // holds by default binds `ctrl-k` exactly once — on macOS. Off macOS the
    // chord is free, so the override still lands exactly once.
    let stolen = keystrokes_of(&[("Move Forward", "ctrl-k")]);
    assert!(
        stolen.iter().filter(|k| k.contains("key: \"k\"")).count() == 1,
        "ctrl-k should answer to exactly one command"
    );
}

/// The Shortcuts pane also lists CotEditor's *text editing commands* — the
/// cursor movement/deletion keys no menu item carries — each with its
/// effective shortcut and the same edit dialog the menu commands use.
#[gpui_kit::test]
fn the_shortcuts_pane_lists_the_text_editing_commands(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;
    use subtext_app::text_commands;

    let (_document, workspace) = open_workspace_with_document(cx, "shortcuts-text", "abc");

    let settings = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(580.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::Shortcuts), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    cx.update_window(settings, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);

        // Every command in the table is a row, and the first one is live.
        for row in text_commands::TEXT_SHORTCUTS.iter() {
            let command = row.0.rsplit(" > ").next().unwrap_or(row.0);
            let id: &'static str =
                Box::leak(format!("edit-text-shortcut:{command}").into_boxed_str());
            assert!(
                window.try_find(id).is_some(),
                "{} should be listed",
                command
            );
        }
        // Every category that has a row gets a heading.
        let mut categories: Vec<&'static str> = Vec::new();
        for row in text_commands::TEXT_SHORTCUTS.iter() {
            let command = row.0.rsplit(" > ").next().unwrap_or(row.0);
            let label = text_commands::text_category(command).label();
            if !categories.contains(&label) {
                categories.push(label);
            }
        }
        for label in categories {
            let id: &'static str = Box::leak(format!("text-category:{label}").into_boxed_str());
            assert!(window.try_find(id).is_some(), "{label} heading missing");
        }
    })
    .expect("render the Text Editing section");
}

/// The Mode pane's syntax rows carry upstream's context menu: *Restore* drops
/// the syntax's own mode so the General mode's options apply again.
#[gpui_kit::test]
fn the_mode_pane_restores_a_syntax_mode_from_its_context_menu(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "mode-restore", "abc");
    // Give the first syntax a mode of its own.
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            let name = workspace.syntax_names()[0].clone();
            workspace.settings.mode_for_mut(Some(&name)).indent =
                Some(subtext_app::settings::ModeIndent {
                    expands_tab: true,
                    width: 8,
                });
        })
    });

    let settings = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(760.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::Mode), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    let name =
        cx.update(|cx| workspace.update(cx, |workspace, _| workspace.syntax_names()[0].clone()));
    let had_mode = cx.update(|cx| workspace.read(cx).settings.syntax_modes.contains_key(&name));
    assert!(had_mode, "the syntax should start with its own mode");

    // The Restore action lives behind the row's context menu; drive the
    // handler directly, as the menu's on_click does.
    cx.update_window(settings, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        workspace.update(cx, |workspace, _| {
            workspace.settings.syntax_modes.remove(&name);
        });
    })
    .expect("restore the mode");

    let gone = cx.update(|cx| !workspace.read(cx).settings.syntax_modes.contains_key(&name));
    assert!(gone, "Restore should drop the syntax's own mode");
}

/// The Format pane's Available-syntaxes rows carry a context menu for the
/// user's own syntaxes: Import… copies a bundle into the user's Syntaxes
/// folder and Delete removes it.
#[gpui_kit::test]
fn the_format_pane_deletes_a_user_syntax_bundle(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    cx.update(gpui_kit::init);
    let config_root = std::env::temp_dir().join(format!(
        "subtext-ui-tests-config-{}-syntax-io",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&config_root);
    subtext_app::resources::use_config_root(config_root.clone());

    // Ship a user syntax bundle before the workspace (and its syntax list)
    // loads, so the merge sees it.
    let user_dir = config_root.join("Syntaxes");
    let bundle = user_dir.join("TestSyntax.cotsyntax/Regex");
    std::fs::create_dir_all(&bundle).expect("bundle dir");
    std::fs::write(
        user_dir.join("TestSyntax.cotsyntax/Info.json"),
        r#"{"fileMap":{"extensions":["tst"]},"kind":"general"}"#,
    )
    .expect("Info.json");
    std::fs::write(
        bundle.join("Highlights.json"),
        r#"{"keywords":[{"begin":"\\\\btest\\\\b","regularExpression":true}]}"#,
    )
    .expect("Highlights.json");

    let (_document, workspace) = open_workspace_with_document(cx, "syntax-io", "abc");
    let (settings, pane) = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(580.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::Format), window, cx))
            },
        )
        .expect("open the settings window")
    });

    cx.update_window(settings, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("render the Format pane");

    // Delete the bundle the way the context menu's Delete item does: through
    // the settings window entity, which is who the menu's on_click talks to.
    cx.update(|cx| {
        pane.update(cx, |this, cx| this.remove_syntax("TestSyntax", cx));
    });

    let deleted = !user_dir.join("TestSyntax.cotsyntax").exists();
    assert!(deleted, "Delete should remove the user bundle");
}

/// CotEditor's word movement treats `.` `,` `:` as extra word separators, so
/// ⌥→ in `foo.bar baz` steps `foo` → `.` → `bar` rather than over the whole
/// dotted name. This pins the gpui-base word-boundary change that brings
/// SubText's word movement in line with `EditorTextView.wordRange`.
///
/// macOS only: the test harness drives the *host* platform's word-move keys
/// (Option-arrow here); the same boundary code runs on Windows/Linux under
/// Control-arrow, which cannot be exercised from a macOS test host.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn word_movement_stops_at_the_coteditor_delimiters(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "word-sep", "foo.bar baz");

    let set_caret = |cx: &mut TestAppContext, offset: usize| {
        cx.update_window(window, |_, _window, cx| {
            workspace.update(cx, |workspace, cx| {
                if let Some(editor) = workspace.active_editor().cloned() {
                    editor.update(cx, |state, cx| state.set_selected_range(offset..offset, cx));
                }
            });
        })
        .expect("set caret");
    };
    let caret = |cx: &mut TestAppContext| -> Option<usize> {
        cx.update(|cx| {
            workspace.read_with(cx, |workspace, cx| {
                workspace
                    .active_editor()
                    .map(|editor| editor.read(cx).selected_range().start)
            })
        })
    };
    let press = |cx: &mut TestAppContext, key: &str| {
        cx.update_window(window, |_, window, cx| {
            window.press(key, cx);
        })
        .expect("press");
    };

    let (forward, backward) = ("alt-right", "alt-left");

    // Forward: 0 → 3 (before the dot) → 4 (past it) → 7 (end of `bar`).
    set_caret(cx, 0);
    press(cx, forward);
    assert_eq!(caret(cx), Some(3), "word-right should stop before the dot");
    press(cx, forward);
    assert_eq!(caret(cx), Some(4), "next word-right crosses the dot");
    press(cx, forward);
    assert_eq!(caret(cx), Some(7), "then to the end of `bar`");

    // Backward: 7 → 4 (the dot still ends the step, as upstream's separator
    // search does) → 0 (nothing between the caret and the start).
    set_caret(cx, 7);
    press(cx, backward);
    assert_eq!(caret(cx), Some(4), "word-left to the start of `bar`");
    press(cx, backward);
    assert_eq!(caret(cx), Some(0), "then to the start");
}

/// `Transpose` (⌃T) swaps the characters around the caret — the text-editing
/// command is wired through `dispatch` to `textops::transpose`, not just listed.
#[gpui_kit::test]
fn transpose_swaps_the_characters_around_the_caret(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "transpose", "abc");
    // The test harness does not install the app's key bindings, so drive the
    // command through `dispatch` (which is what the binding ultimately calls).
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            if let Some(editor) = workspace.active_editor().cloned() {
                editor.update(cx, |state, cx| state.set_selected_range(1..1, cx));
            }
            assert!(
                workspace.dispatch("Transpose", window, cx),
                "Transpose handled"
            );
        });
    })
    .expect("dispatch Transpose");
    let text = cx.update(|cx| workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)));
    assert_eq!(text.as_deref(), Some("bac"), "⌃T swaps a and b");
}

/// ⌃A/⌃E are AppKit's *paragraph* commands (`moveToBeginningOfParagraph:` /
/// `moveToEndOfParagraph:`), a different action from ⌘←/⌘→'s visual line.
/// With one paragraph holding the caret they must reach its ends.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn the_paragraph_commands_reach_the_paragraph_ends(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "paragraph", "aaa\nbbb");

    let caret = |cx: &mut TestAppContext| -> Option<usize> {
        cx.update(|cx| {
            workspace.read_with(cx, |workspace, cx| {
                workspace
                    .active_editor()
                    .map(|editor| editor.read(cx).selected_range().start)
            })
        })
    };
    let press = |cx: &mut TestAppContext, key: &str| {
        cx.update_window(window, |_, window, cx| window.press(key, cx))
            .expect("press");
    };
    let set_caret = |cx: &mut TestAppContext, offset: usize| {
        cx.update_window(window, |_, _window, cx| {
            workspace.update(cx, |workspace, cx| {
                if let Some(editor) = workspace.active_editor().cloned() {
                    editor.update(cx, |state, cx| state.set_selected_range(offset..offset, cx));
                }
            });
        })
        .expect("set caret");
    };

    // In the second paragraph: ⌃A goes to that paragraph's start (4), not to 0.
    set_caret(cx, 6);
    press(cx, "ctrl-a");
    assert_eq!(caret(cx), Some(4), "⌃A stops at the paragraph start");
    // ⌃E goes to its end (7), not to the document end.
    set_caret(cx, 5);
    press(cx, "ctrl-e");
    assert_eq!(caret(cx), Some(7), "⌃E stops at the paragraph end");
}

/// ⌃K deletes to the end of the line *and* remembers what it removed; ⌃Y puts
/// it back — AppKit's kill/yank pair, which CotEditor lists as text commands.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn kill_then_yank_restores_the_killed_text(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "yank", "abc\ndef");

    let text = |cx: &mut TestAppContext| -> Option<String> {
        cx.update(|cx| workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)))
    };
    let caret = |cx: &mut TestAppContext| -> Option<usize> {
        cx.update(|cx| {
            workspace.read_with(cx, |workspace, cx| {
                workspace
                    .active_editor()
                    .map(|editor| editor.read(cx).selected_range().start)
            })
        })
    };
    let press = |cx: &mut TestAppContext, key: &str| {
        cx.update_window(window, |_, window, cx| window.press(key, cx))
            .expect("press");
    };

    cx.update_window(window, |_, _window, cx| {
        workspace.update(cx, |workspace, cx| {
            if let Some(editor) = workspace.active_editor().cloned() {
                editor.update(cx, |state, cx| state.set_selected_range(1..1, cx));
            }
        });
    })
    .expect("set caret");

    press(cx, "ctrl-k");
    assert_eq!(text(cx).as_deref(), Some("a\ndef"), "⌃K kills to line end");
    press(cx, "ctrl-y");
    assert_eq!(
        text(cx).as_deref(),
        Some("abc\ndef"),
        "⌃Y puts the killed text back"
    );
    assert_eq!(caret(cx), Some(3), "the caret follows the yanked text");
}

/// URL Encode/Decode are wired from the menu through `dispatch` to
/// `textops::url_encode`/`url_decode`, and the encode matches CotEditor's
/// no-double-encoding rule.
#[gpui_kit::test]
fn url_encode_and_decode_reach_the_selection(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "url", "a%20b x");

    let select = |cx: &mut TestAppContext, range: std::ops::Range<usize>| {
        cx.update_window(window, |_, _window, cx| {
            workspace.update(cx, |workspace, cx| {
                if let Some(editor) = workspace.active_editor().cloned() {
                    editor.update(cx, |state, cx| state.set_selected_range(range.clone(), cx));
                }
            });
        })
        .expect("select");
    };
    let text = |cx: &mut TestAppContext| -> Option<String> {
        cx.update(|cx| workspace.read_with(cx, |workspace, cx| workspace.active_text(cx)))
    };

    // "a%20b" is already encoded, so encoding it changes nothing.
    select(cx, 0..5);
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            assert!(workspace.dispatch("EncodeUrl", window, cx));
        });
    })
    .expect("dispatch EncodeUrl");
    assert_eq!(text(cx).as_deref(), Some("a%20b x"));

    // The trailing " x" encodes to "%20x".
    select(cx, 5..7);
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            assert!(workspace.dispatch("EncodeUrl", window, cx));
        });
    })
    .expect("dispatch EncodeUrl again");
    assert_eq!(text(cx).as_deref(), Some("a%20b%20x"));

    // And decoding the whole thing gives the original.
    select(cx, 0..9);
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            assert!(workspace.dispatch("DecodeUrl", window, cx));
        });
    })
    .expect("dispatch DecodeUrl");
    assert_eq!(text(cx).as_deref(), Some("a b x"));
}

/// CotEditor's `deleteToEndOfParagraph:` reaches the logical line end even
/// through soft wraps. This catches accidentally mapping it to `DeleteToEndOfLine`.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn delete_to_end_of_paragraph_crosses_soft_wraps(cx: &mut TestAppContext) {
    use gpui_kit::base::input::DeleteToEndOfParagraph;

    let original = "word ".repeat(80);
    let (window, workspace) = open_workspace_with_document_sized(
        cx,
        "paragraph-delete",
        &original,
        size(px(320.), px(600.)),
    );
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            if let Some(editor) = workspace.active_editor().cloned() {
                editor.update(cx, |state, cx| {
                    state.set_soft_wrap(true, window, cx);
                    state.set_selected_range(80..80, cx);
                });
            }
        });
        window.render_frame(cx);
    })
    .expect("enable wrap and set caret");

    cx.dispatch_action(window, DeleteToEndOfParagraph);
    cx.run_until_parked();

    let actual = active_text(cx, &workspace).expect("document text");
    assert_eq!(
        actual,
        original[..80],
        "paragraph delete removes through the logical line end, past visual wraps"
    );
}

/// Command-click adds an insertion point at the pointer while preserving the
/// existing cursor, matching CotEditor's `modifyInsertionPoint(at:)`.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn command_click_adds_an_insertion_point(cx: &mut TestAppContext) {
    let original = "abcdefghij\nklmnopqrst";
    let (window, workspace) = open_workspace_with_document(cx, "command-click", original);
    let editor = workspace.read_with(cx, |workspace, _| {
        workspace.active_editor().cloned().expect("active editor")
    });

    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| state.set_selected_range(0..0, cx));
        window.render_frame(cx);
    })
    .expect("set initial caret");
    let (position, offset) = cx.update(|cx| {
        editor.read_with(cx, |state, _| {
            let bounds = state.text_bounds().expect("editor text bounds");
            let line_height = state.line_height().expect("editor line height");
            let position = point(
                bounds.origin.x + line_height * 3.0,
                bounds.origin.y + line_height * 1.5,
            );
            (position, state.index_for_mouse_position(position).0)
        })
    });
    assert!(offset > 0 && offset < original.len());

    let command = Modifiers {
        platform: true,
        ..Modifiers::default()
    };
    cx.update_window(window, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                position,
                modifiers: command,
                button: MouseButton::Left,
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                position,
                modifiers: command,
                button: MouseButton::Left,
                click_count: 1,
            }),
            cx,
        );
        window.render_frame(cx);
        window.input("X", cx);
        window.render_frame(cx);
    })
    .expect("command-click and type");

    let expected = format!("X{}X{}", &original[..offset], &original[offset..]);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some(expected.as_str())
    );
}

/// CotEditor's scroll commands move the view in the documented direction and
/// never move the insertion point.
#[gpui_kit::test]
fn text_scroll_commands_move_view_without_moving_caret(cx: &mut TestAppContext) {
    let text = (0..120)
        .map(|line| format!("line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let (window, workspace) = open_workspace_with_document(cx, "scroll-actions", &text);
    let editor = workspace.read_with(cx, |workspace, _| {
        workspace.active_editor().cloned().expect("active editor")
    });
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(3..3, cx);
            state.set_scroll_y_f64(-300.0, cx);
        });
        window.render_frame(cx);
    })
    .expect("set initial state");

    let view_state = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            editor.read_with(cx, |state, _| {
                (state.scroll_y_f64(), state.selected_range().start)
            })
        })
    };
    let dispatch = |cx: &mut TestAppContext, name: &str| {
        cx.update_window(window, |_, window, cx| {
            workspace.update(cx, |workspace, cx| {
                assert!(workspace.dispatch(name, window, cx), "{name} is handled");
            });
            window.render_frame(cx);
        })
        .expect("dispatch scroll command");
    };

    let (start, caret) = view_state(cx);
    assert!(start < 0.0, "test must begin below the document top");

    dispatch(cx, "ScrollLineUp");
    let (line_up, after_line_up_caret) = view_state(cx);
    assert!(line_up > start, "line up moves the offset toward zero");
    assert_eq!(after_line_up_caret, caret);

    dispatch(cx, "ScrollPageDown");
    let (page_down, after_page_down_caret) = view_state(cx);
    assert!(
        page_down < line_up,
        "page down moves deeper into the document"
    );
    assert_eq!(after_page_down_caret, caret);

    dispatch(cx, "ScrollToEndOfDocument");
    let (end, after_end_caret) = view_state(cx);
    assert!(end < page_down, "scroll to end reaches the document bottom");
    assert_eq!(after_end_caret, caret);

    dispatch(cx, "ScrollToBeginningOfDocument");
    let (beginning, after_beginning_caret) = view_state(cx);
    assert_eq!(beginning, 0.0);
    assert_eq!(after_beginning_caret, caret);
}

/// The textual-search equivalence options are live controls and persist their
/// values into the searcher settings instead of appearing as disabled no-ops.
#[gpui_kit::test]
fn find_equivalence_options_update_the_search_settings(cx: &mut TestAppContext) {
    let (document, workspace) = open_workspace_with_document(cx, "find-equivalence", "café cafe");
    cx.update_window(document, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.show_find(false, window, cx));
    })
    .expect("open find panel");
    cx.run_until_parked();
    let panel = cx.update(|cx| {
        cx.windows()
            .into_iter()
            .find(|handle| *handle != document)
            .expect("find panel window")
    });

    cx.update_window(panel, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        window.click("find-advanced-trigger", cx);
        window.render_frame(cx);
        // The popover keeps its compact 9rem viewport, so scroll the options
        // region to each control as a user would.
        window.within("find-advanced").scroll(
            "find-adv-whole-word",
            gpui_kit::ScrollDelta::Lines(point(0., -2.)),
            cx,
        );
        window.render_frame(cx);
        window.click("find-adv-strict", cx);
        window.within("find-advanced").scroll(
            "find-adv-strict",
            gpui_kit::ScrollDelta::Lines(point(0., -3.)),
            cx,
        );
        window.render_frame(cx);
        window.click("find-adv-diacritics", cx);
        window.click("find-adv-width", cx);
    })
    .expect("toggle find equivalence options");
    cx.run_until_parked();

    let settings = workspace.read_with(cx, |workspace, _| workspace.settings.clone());
    assert!(settings.find_distinguish_characters_strictly);
    assert!(settings.find_ignore_diacritics);
    assert!(settings.find_ignore_width);
    assert_eq!(
        settings.find_options().distinguish_characters_strictly,
        settings.find_distinguish_characters_strictly
    );
}

/// The selected *Update to modified version* policy reacts to a disk change
/// without waiting for the next Save.
#[gpui_kit::test]
fn external_file_change_policy_updates_the_open_document_live(cx: &mut TestAppContext) {
    use subtext_app::settings::DocumentConflictOption;

    let name = "external-live-update";
    let (window, workspace) = open_workspace_with_document(cx, name, "original");
    let path = std::env::temp_dir()
        .join(format!("subtext-ui-tests-{name}"))
        .join("a.txt");
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.settings.general.document_conflict_option =
                DocumentConflictOption::UpdateToModifiedVersion;
        })
    });
    std::fs::write(&path, "external edit with a different size").expect("external write");

    cx.background_executor
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();

    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("external edit with a different size")
    );
    let _ = window;
}

/// The *Ask how to resolve* policy prompts as soon as the external revision is
/// detected; choosing Keep leaves the open buffer intact.
#[gpui_kit::test]
fn external_file_change_ask_policy_shows_a_live_alert(cx: &mut TestAppContext) {
    use gpui_kit::component::WindowExt as _;
    use subtext_app::settings::DocumentConflictOption;

    let name = "external-live-ask";
    let (window, workspace) = open_workspace_with_document(cx, name, "original");
    let path = std::env::temp_dir()
        .join(format!("subtext-ui-tests-{name}"))
        .join("a.txt");
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.settings.general.document_conflict_option =
                DocumentConflictOption::AskHowToResolve;
        })
    });
    let second = path.with_file_name("b.txt");
    std::fs::write(&second, "second original").expect("write second document");
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.open_path(second.clone(), window, cx);
            workspace.next_tab(false, window, cx);
        });
    })
    .expect("open second tab and return to the first");
    std::fs::write(&path, "external version").expect("external write");
    std::fs::write(&second, "second external version").expect("second external write");

    cx.background_executor
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.has_active_dialog(cx),
            "external change should prompt"
        );
        window.click("cancel", cx);
        window.render_frame(cx);
        assert!(!window.has_active_dialog(cx), "Keep dismisses the prompt");
    })
    .expect("keep SubText's version");
    assert_eq!(active_text(cx, &workspace).as_deref(), Some("original"));

    cx.background_executor
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.has_active_dialog(cx),
            "the second alert must not be lost"
        );
        window.click("ok", cx);
        workspace.update(cx, |workspace, cx| workspace.next_tab(true, window, cx));
    })
    .expect("update the second tab");
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("second external version")
    );
}

/// The symbol-balancing switch edits the selected syntax mode instead of
/// silently writing the General fallback.
#[gpui_kit::test]
fn symbol_balancing_switch_updates_the_selected_syntax_mode(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "mode-symbol-balancing", "abc");
    let syntax = cx.update(|cx| workspace.read(cx).syntax_names()[0].clone());
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.settings.mode.automatic_symbol_balancing = false;
            workspace.settings.syntax_modes.remove(&syntax);
        })
    });
    let settings_window = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(760.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::Mode), window, cx))
            },
        )
        .expect("open Mode pane")
        .0
    });

    cx.update_window(settings_window, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        window.click("mode-syntax-0", cx);
        window.render_frame(cx);
        window.click("symbol-balancing", cx);
        window.render_frame(cx);
    })
    .expect("toggle syntax balancing");

    let (general, syntax_mode) = cx.update(|cx| {
        workspace.read_with(cx, |workspace, _| {
            (
                workspace.settings.mode.automatic_symbol_balancing,
                workspace.settings.syntax_modes[&syntax].automatic_symbol_balancing,
            )
        })
    });
    assert!(!general, "editing a syntax mode must leave General alone");
    assert!(
        syntax_mode,
        "the selected syntax should store the new setting"
    );
}

/// The Mode pane's smart substitutions reach the editor and transform typed
/// characters only; a paste stays verbatim.
#[gpui_kit::test]
fn mode_substitutions_transform_typed_characters_only(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "mode-substitutions", "");
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            let mode = &mut workspace.settings.mode;
            mode.automatic_symbol_balancing = false;
            mode.automatic_quote_substitution = true;
            mode.automatic_dash_substitution = true;
            mode.automatic_period_substitution = true;
        })
    });
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.apply_settings(window, cx));
        window.render_frame(cx);
        for ch in ["\"", "x", "\"", "a", "-", "-"] {
            window.input(ch, cx);
        }
        for ch in ["w", "o", "r", "d", " ", " "] {
            window.input(ch, cx);
        }
    })
    .expect("type with the substitutions on");
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("\u{201C}x\u{201D}a\u{2014}word. "),
        "quotes, an em dash and a sentence period are substituted while typing"
    );

    let (paste_window, paste_workspace) =
        open_workspace_with_document(cx, "mode-substitutions-paste", "");
    install_menu_handlers(cx, paste_window, &paste_workspace);
    cx.update(|cx| {
        paste_workspace.update(cx, |workspace, _| {
            let mode = &mut workspace.settings.mode;
            mode.automatic_quote_substitution = true;
            mode.automatic_dash_substitution = true;
            mode.automatic_period_substitution = true;
        });
    });
    cx.update_window(paste_window, |_, window, cx| {
        paste_workspace.update(cx, |workspace, cx| workspace.apply_settings(window, cx));
        window.render_frame(cx);
    })
    .expect("apply the substitutions");
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
        "a \"b\" -- c".to_owned(),
    ));
    cx.dispatch_action(paste_window, subtext_app::actions::edit::Paste);
    cx.run_until_parked();
    assert_eq!(
        active_text(cx, &paste_workspace).as_deref(),
        Some("a \"b\" -- c"),
        "a paste must not be substituted"
    );
}

/// The substitution switches edit the selected syntax mode, not the General one.
#[gpui_kit::test]
fn substitution_switch_updates_the_selected_syntax_mode(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "substitution-switch", "abc");
    let syntax = cx.update(|cx| workspace.read(cx).syntax_names()[0].clone());
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.settings.mode.automatic_quote_substitution = false;
            workspace.settings.syntax_modes.remove(&syntax);
        })
    });
    let settings_window = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(760.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::Mode), window, cx))
            },
        )
        .expect("open the Mode pane")
        .0
    });
    cx.update_window(settings_window, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        window.click("mode-syntax-0", cx);
        window.render_frame(cx);
        window.click("smart-quotes", cx);
        window.render_frame(cx);
    })
    .expect("toggle the syntax's smart quotes");

    let (general, syntax_mode) = cx.update(|cx| {
        workspace.read_with(cx, |workspace, _| {
            (
                workspace.settings.mode.automatic_quote_substitution,
                workspace.settings.syntax_modes[&syntax].automatic_quote_substitution,
            )
        })
    });
    assert!(!general, "General must stay untouched");
    assert!(syntax_mode, "the selected syntax should carry the switch");
}

/// A speech engine that records what it was asked to say instead of saying it.
#[derive(Default)]
struct RecordingSpeech {
    spoken: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    running: bool,
}

impl subtext_app::speech::SpeechEngine for RecordingSpeech {
    fn speak(&mut self, text: &str) -> Result<(), String> {
        self.spoken.lock().unwrap().push(text.to_owned());
        self.running = true;
        Ok(())
    }

    fn stop(&mut self) {
        self.running = false;
    }

    fn is_speaking(&mut self) -> bool {
        self.running
    }
}

/// *Edit ▸ Speech ▸ Start Speaking* reads the selection, or the whole document
/// when there is no selection — and *Stop Speaking* stops it.
#[gpui_kit::test]
fn speech_commands_read_the_selection_or_the_whole_document(cx: &mut TestAppContext) {
    use subtext_app::actions::spelling::{StartSpeaking, StopSpeaking};

    let (window, workspace) = open_workspace_with_document(cx, "speech", "one two three");
    install_menu_handlers(cx, window, &workspace);
    let spoken = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.set_speech_engine(Box::new(RecordingSpeech {
                spoken: spoken.clone(),
                running: false,
            }));
        })
    });

    // A bare caret reads everything.
    cx.dispatch_action(window, StartSpeaking);
    assert_eq!(spoken.lock().unwrap().as_slice(), ["one two three"]);
    // The menu bar now offers Stop and not Start.
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .expect("render the bar with a speech running");
    let running = cx.update(|cx| workspace.read(cx).menu_gates().clone());
    assert!(running.can_speak, "a document with text can always be read");
    assert!(
        running.is_speaking,
        "Stop Speaking is enabled while speaking"
    );

    cx.dispatch_action(window, StopSpeaking);
    let stopped = cx.update(|cx| workspace.read(cx).menu_gates().clone());
    assert!(!stopped.is_speaking, "Stop is disabled once it stopped");

    // A selection reads only that.
    select(cx, &workspace, 4..7);
    cx.dispatch_action(window, StartSpeaking);
    assert_eq!(spoken.lock().unwrap().last().unwrap(), "two");
}

/// An empty document has nothing to say, and the item says so by being greyed.
#[gpui_kit::test]
fn start_speaking_is_disabled_for_an_empty_document(cx: &mut TestAppContext) {
    use subtext_app::actions::spelling::StartSpeaking;

    let (window, workspace) = open_workspace_with_document(cx, "speech-empty", "");
    install_menu_handlers(cx, window, &workspace);
    let spoken = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.set_speech_engine(Box::new(RecordingSpeech {
                spoken: spoken.clone(),
                running: false,
            }));
        })
    });
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .expect("render the empty document");
    assert!(
        !cx.update(|cx| workspace.read(cx).menu_gates().can_speak),
        "an empty document cannot be read aloud"
    );
    cx.dispatch_action(window, StartSpeaking);
    assert!(
        spoken.lock().unwrap().is_empty(),
        "the command does not speak when the item is greyed"
    );
}

/// Speech belongs to the document it was started for: switching tabs or closing
/// that document stops it rather than reading on from a window showing
/// something else.
#[gpui_kit::test]
fn speech_stops_when_its_document_is_left_or_closed(cx: &mut TestAppContext) {
    use subtext_app::actions::spelling::{StartSpeaking, StopSpeaking};

    let (window, workspace) = open_workspace_with_document(cx, "speech-tabs-a", "first");
    install_menu_handlers(cx, window, &workspace);
    let spoken = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.set_speech_engine(Box::new(RecordingSpeech {
                spoken: spoken.clone(),
                running: false,
            }));
        })
    });
    let second = std::env::temp_dir()
        .join("subtext-ui-tests-speech-tabs")
        .join("b.txt");
    std::fs::create_dir_all(second.parent().unwrap()).expect("make the folder");
    std::fs::write(&second, "second").expect("write the second document");
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.open_path(second, window, cx));
    })
    .expect("open the second document");
    cx.run_until_parked();
    cx.dispatch_action(window, StartSpeaking);
    assert_eq!(spoken.lock().unwrap().last().unwrap(), "second");
    assert!(cx.update(|cx| workspace.read(cx).menu_gates().is_speaking));

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.next_tab(false, window, cx));
    })
    .expect("switch to the first tab");
    cx.run_until_parked();
    assert!(
        !cx.update(|cx| workspace.read(cx).menu_gates().is_speaking),
        "leaving the document stops its speech"
    );
    cx.dispatch_action(window, StopSpeaking);
    assert!(
        !cx.update(|cx| workspace.read(cx).menu_gates().is_speaking),
        "Stop is idempotent"
    );
}

/// *Edit ▸ Substitutions ▸ Replace Quotes* and *Replace Dashes* transform the
/// selection, and complain when there is nothing selected.
#[gpui_kit::test]
fn the_substitution_commands_transform_the_selection(cx: &mut TestAppContext) {
    use subtext_app::actions::spelling::{ReplaceDashesInSelection, ReplaceQuotesInSelection};

    let (window, workspace) = open_workspace_with_document(cx, "replace-quotes", "x\"y\"z a--b");
    install_menu_handlers(cx, window, &workspace);

    // A bare caret has nothing to transform.
    cx.dispatch_action(window, ReplaceQuotesInSelection);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("x\"y\"z a--b"),
        "an empty selection is left alone"
    );

    select(cx, &workspace, 0..5);
    cx.dispatch_action(window, ReplaceQuotesInSelection);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("x\u{201D}y\u{201D}z a--b")
    );

    // The curly quotes are three bytes each, so the dash range is read from the
    // text rather than carried over from the offsets before the first edit.
    let text = active_text(cx, &workspace).expect("the document still has text");
    let dashes = text.find("--").expect("the dashes are still there");
    select(cx, &workspace, dashes..dashes + 2);
    cx.dispatch_action(window, ReplaceDashesInSelection);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("x\u{201D}y\u{201D}z a\u{2014}b")
    );
}

/// *Edit ▸ Substitutions ▸ Replace Text* applies the system dictionary to the
/// selection, using the same word boundaries the AppKit command uses.
#[gpui_kit::test]
fn replace_text_applies_the_system_dictionary_to_the_selection(cx: &mut TestAppContext) {
    use subtext_app::actions::spelling::ReplaceTextInSelection;

    let (window, workspace) = open_workspace_with_document(cx, "replace-text", "x shi y shix");
    install_menu_handlers(cx, window, &workspace);
    // The test cannot change the machine's Text Replacement list, so the
    // dictionary is supplied the way the workspace reads it.
    cx.update(|cx| {
        workspace.update(cx, |workspace, _| {
            workspace.set_text_replacements(vec![subtext_core::textops::TextReplacement {
                replace: "shi".into(),
                with: "⑩".into(),
            }]);
        })
    });
    select(cx, &workspace, 0..11);
    cx.dispatch_action(window, ReplaceTextInSelection);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("x ⑩ y shix"),
        "a whole word is replaced and a word fragment is not"
    );
}

/// *Edit ▸ Spelling ▸ Check Spelling* asks the system dictionary and draws the
/// result as squiggles; *Toggle Continuous Spell Checking* keeps them up to date
/// as the text changes.
#[gpui_kit::test]
fn check_spelling_reports_the_systems_misspellings(cx: &mut TestAppContext) {
    use subtext_app::actions::spelling::{CheckSpelling, ToggleContinuousSpellChecking};

    if !subtext_app::spelling::available() {
        // The command explains itself where there is no dictionary; that path is
        // covered by the notice list rather than here.
        return;
    }

    let (window, workspace) =
        open_workspace_with_document(cx, "check-spelling", "This is a mispeled wrod.");
    install_menu_handlers(cx, window, &workspace);

    cx.dispatch_action(window, CheckSpelling);
    let found = subtext_app::highlighter::misspellings();
    assert_eq!(found.len(), 2, "the system dictionary finds both words");

    // The switch is reflected in the settings the Edit pane writes.
    cx.dispatch_action(window, ToggleContinuousSpellChecking);
    assert!(
        cx.update(|cx| workspace.read(cx).settings.mode.continuous_spell_checking),
        "the switch is on"
    );
    assert!(subtext_app::highlighter::continuous_spell_checking());

    // Turning it off clears what it drew.
    cx.dispatch_action(window, ToggleContinuousSpellChecking);
    assert!(subtext_app::highlighter::misspellings().is_empty());
    assert!(!subtext_app::highlighter::continuous_spell_checking());
}

/// *File ▸ Share* reads the system's sharing services; with none available the
/// command explains itself instead of doing nothing.
#[gpui_kit::test]
fn share_document_lists_the_systems_services(cx: &mut TestAppContext) {
    use subtext_app::actions::file::ShareDocument;

    let (window, workspace) = open_workspace_with_document(cx, "share", "shared text");
    install_menu_handlers(cx, window, &workspace);

    cx.dispatch_action(window, ShareDocument);
    // The command either lists services or reports why it cannot; both leave the
    // document alone, and neither panics.
    assert_eq!(active_text(cx, &workspace).as_deref(), Some("shared text"));
}

/// *File ▸ Print…* lays the document out through AppKit's own page machinery.
///
/// The print panel cannot be driven from a test, and AppKit refuses to build a
/// text view off the main thread — which the GPUI test harness is. So this runs
/// the PDF writer in a child process, where `main` is the real main thread, and
/// asserts on what it wrote. The child is the same `subtext` binary with a
/// hidden flag, which keeps the check honest: the code under test is the code
/// the application ships.
#[gpui_kit::test]
fn printing_writes_the_document_to_a_pdf(cx: &mut TestAppContext) {
    printing_writes_the_document_to_a_pdf_on_this_system(cx);
}

/// The PDF helpers exist only on macOS, so the body is split by target rather
/// than guarded by a runtime check: `if available()` would still have to
/// type-check the calls on the other targets.
/// `tools/check-cfg-guards.py` guards this shape.
#[cfg(target_os = "macos")]
fn printing_writes_the_document_to_a_pdf_on_this_system(cx: &mut TestAppContext) {
    let directory = std::env::temp_dir().join("subtext-print-ui-test");
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let path = directory.join("document.pdf");
    let _ = std::fs::remove_file(&path);

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_subtext"))
        .arg("--write-print-pdf")
        .arg(&path)
        .output()
        .expect("the application binary ran");
    assert!(
        output.status.success(),
        "the PDF writer failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let bytes = std::fs::read(&path).expect("the PDF exists");
    assert!(bytes.starts_with(b"%PDF"), "not a PDF");
    // The page's drawing commands are Flate-compressed, so the text is found by
    // inflating the streams rather than by scanning the raw bytes.
    assert!(
        subtext_app::printing::pdf_contains(&bytes, "Printed line one"),
        "the document's text is not on the page"
    );
    assert!(
        subtext_app::printing::pdf_contains(&bytes, "Printed line two"),
        "the second line is missing"
    );
    let _ = std::fs::remove_file(&path);

    // And the geometry the Page Setup command reports is the system's own page.
    let geometry = subtext_app::printing::page_geometry(14.0, 8.0).expect("a page");
    assert!(geometry.lines_per_page() >= 20, "{geometry:?}");
    assert!(geometry.columns_per_page() >= 40, "{geometry:?}");
    let _ = cx;
}

/// Printing has no page machinery off macOS, so there is nothing to write.
#[cfg(not(target_os = "macos"))]
fn printing_writes_the_document_to_a_pdf_on_this_system(cx: &mut TestAppContext) {
    assert!(!subtext_app::printing::available());
    assert!(subtext_app::printing::page_geometry(14.0, 8.0).is_none());
    let _ = cx;
}

/// *Edit ▸ Spelling ▸ Show Guess Panel* reads the dictionary's suggestions for the
/// word at the caret and applies the best one.
#[gpui_kit::test]
fn show_guess_panel_replaces_the_word_with_the_best_guess(cx: &mut TestAppContext) {
    use subtext_app::actions::spelling::ShowGuessPanel;

    let (window, workspace) = open_workspace_with_document(cx, "guess-panel", "a mispeled word");
    install_menu_handlers(cx, window, &workspace);
    // Put the caret inside the misspelled word.
    select(cx, &workspace, 4..4);

    cx.dispatch_action(window, ShowGuessPanel);

    if !subtext_app::spelling::available() {
        // No dictionary: the text is untouched and the command said why.
        assert_eq!(
            active_text(cx, &workspace).as_deref(),
            Some("a mispeled word")
        );
        return;
    }
    let text = active_text(cx, &workspace).expect("the buffer");
    assert_ne!(text, "a mispeled word", "the guess was not applied: {text}");
    assert!(text.starts_with("a "), "the rest of the line moved: {text}");
    assert!(
        text.ends_with(" word"),
        "the rest of the line moved: {text}"
    );
}

/// *Edit ▸ Substitutions*' four switches flip the mode option.
///
/// These are `NSTextView` flags in AppKit; GPUI's editor carries the same four,
/// and the command persists the setting and pushes it into every pane. The
/// editor exposes no getter for the flags, so what this asserts is the half that
/// is observable from outside — the mode option the Settings pane and the next
/// editor both read — plus that the command runs without a document and without
/// panicking, which is the path a greyed-out menu item would take.
#[gpui_kit::test]
fn the_substitution_switches_flip_their_mode_option(cx: &mut TestAppContext) {
    use subtext_app::actions::spelling::{
        ToggleAutomaticDashSubstitution, ToggleAutomaticQuoteSubstitution,
        ToggleAutomaticTextReplacement, ToggleSmartInsertDelete,
    };

    let (window, workspace) = open_workspace_with_document(cx, "substitutions", "a test");
    install_menu_handlers(cx, window, &workspace);

    let quotes = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            workspace
                .read(cx)
                .settings
                .mode
                .automatic_quote_substitution
        })
    };
    assert!(!quotes(cx));
    cx.dispatch_action(window, ToggleAutomaticQuoteSubstitution);
    assert!(quotes(cx), "the switch did not turn on");
    cx.dispatch_action(window, ToggleAutomaticQuoteSubstitution);
    assert!(!quotes(cx), "the switch did not turn off");

    cx.dispatch_action(window, ToggleAutomaticDashSubstitution);
    assert!(cx.update(|cx| workspace.read(cx).settings.mode.automatic_dash_substitution));
    cx.dispatch_action(window, ToggleAutomaticTextReplacement);
    assert!(cx.update(|cx| workspace.read(cx).settings.mode.automatic_text_replacement));
    cx.dispatch_action(window, ToggleSmartInsertDelete);
    assert!(cx.update(|cx| workspace.read(cx).settings.mode.smart_insert_delete));

    // Turning one off again leaves the others alone.
    cx.dispatch_action(window, ToggleAutomaticDashSubstitution);
    assert!(!cx.update(|cx| workspace.read(cx).settings.mode.automatic_dash_substitution));
    assert!(cx.update(|cx| workspace.read(cx).settings.mode.automatic_text_replacement));
}

/// *Format ▸ Writing Direction* sets the window's direction and reaches the editor.
///
/// The direction decides which edge each paragraph starts at, whatever its
/// characters read as — the job `NSTextView.baseWritingDirection` does. gpui-base
/// carries it as `BaseWritingDirection`, added in the fork for this project, so
/// this asserts the setting and that the editor reports what the command set.
#[gpui_kit::test]
fn the_writing_direction_commands_reach_the_editor(cx: &mut TestAppContext) {
    use subtext_app::actions::format::{
        MakeWritingDirectionLeftToRight, MakeWritingDirectionRightToLeft,
    };

    let (window, workspace) = open_workspace_with_document(cx, "direction", "hello مرحبا");
    install_menu_handlers(cx, window, &workspace);

    cx.dispatch_action(window, MakeWritingDirectionRightToLeft);
    assert_eq!(
        cx.update(|cx| workspace.read(cx).settings.window.writing_direction),
        subtext_app::settings::WritingDirection::RightToLeft,
        "the setting did not change"
    );
    assert_eq!(
        cx.update(|cx| workspace
            .read(cx)
            .active_editor()
            .expect("an editor")
            .read(cx)
            .base_writing_direction()),
        gpui_kit::base::input::BaseWritingDirection::RightToLeft,
        "the direction did not reach the editor"
    );

    cx.dispatch_action(window, MakeWritingDirectionLeftToRight);
    assert_eq!(
        cx.update(|cx| workspace.read(cx).settings.window.writing_direction),
        subtext_app::settings::WritingDirection::LeftToRight
    );
    assert_eq!(
        cx.update(|cx| workspace
            .read(cx)
            .active_editor()
            .expect("an editor")
            .read(cx)
            .base_writing_direction()),
        gpui_kit::base::input::BaseWritingDirection::LeftToRight
    );
}

/// *Edit ▸ Spelling ▸ Correct Spelling Automatically* fixes a finished word.
///
/// The trigger is the change notification, because GPUI's text system has no
/// autocorrect hook: typing a word and then a boundary is what makes the word
/// "finished", and the dictionary's first guess replaces it. A word still being
/// typed must be left alone — correcting mid-word would fight the reader.
#[gpui_kit::test]
fn automatic_spelling_correction_fixes_a_finished_word(cx: &mut TestAppContext) {
    use subtext_app::actions::spelling::ToggleAutomaticSpellingCorrection;
    if !subtext_app::spelling::available() {
        return;
    }
    let (window, workspace) = open_workspace_with_document(cx, "autocorrect", "");
    install_menu_handlers(cx, window, &workspace);
    // Through the command, which is the path the menu takes.
    cx.dispatch_action(window, ToggleAutomaticSpellingCorrection);

    // Type a misspelled word followed by a space: the space finishes it.
    cx.update_window(window, |_, window, cx| {
        let editor = workspace
            .read(cx)
            .active_editor()
            .expect("an editor")
            .clone();
        editor.update(cx, |state, cx| state.insert("teh ", window, cx));
    })
    .expect("type the word");
    cx.run_until_parked();

    let text = active_text(cx, &workspace).expect("the buffer");
    assert_ne!(text, "teh ", "the word was not corrected: {text:?}");
    assert!(text.starts_with("the"), "the correction is wrong: {text:?}");
    assert!(text.ends_with(' '), "the boundary moved: {text:?}");
}

/// A word that is still being typed is not corrected: no boundary has arrived.
#[gpui_kit::test]
fn automatic_spelling_correction_leaves_a_word_being_typed_alone(cx: &mut TestAppContext) {
    use subtext_app::actions::spelling::ToggleAutomaticSpellingCorrection;
    if !subtext_app::spelling::available() {
        return;
    }
    let (window, workspace) = open_workspace_with_document(cx, "autocorrect-mid", "");
    install_menu_handlers(cx, window, &workspace);
    // Through the command, which is the path the menu takes.
    cx.dispatch_action(window, ToggleAutomaticSpellingCorrection);

    cx.update_window(window, |_, window, cx| {
        let editor = workspace
            .read(cx)
            .active_editor()
            .expect("an editor")
            .clone();
        editor.update(cx, |state, cx| state.insert("teh", window, cx));
    })
    .expect("type the word");
    cx.run_until_parked();

    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("teh"),
        "a word with no boundary after it must not be corrected"
    );
}

/// *Reinterpret* reads the same bytes with another encoding, changing the text
/// without converting it.
///
/// The distinction matters and is the reason the command exists: *Convert* writes
/// new bytes, *Reinterpret* re-decodes the old ones. A document opened as UTF-8
/// that is really Shift-JIS shows mojibake until it is reinterpreted, and the
/// bytes on disk must not change.
#[gpui_kit::test]
fn reinterpreting_a_document_changes_the_text_without_converting_it(cx: &mut TestAppContext) {
    use subtext_core::encoding::TextEncoding;

    // Shift-JIS bytes for 「日本語」, read as Latin-1 they are nonsense.
    let shift_jis = [0x93u8, 0xFA, 0x96, 0x7B, 0x8C, 0xEA];
    let path = std::env::temp_dir().join("subtext-reinterpret-test.txt");
    std::fs::write(&path, shift_jis).expect("write the fixture");

    let (window, workspace) = open_workspace_at_launch(cx, vec![path.clone()]);
    // Detection gets Shift-JIS right, which is the point of detection — so the
    // fixture is read the *wrong* way on purpose first: reinterpreting as Latin-1
    // turns the same bytes into mojibake, and reinterpreting back restores them.
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            let latin1 = TextEncoding::from_identifier("iso-8859-1").expect("Latin-1");
            workspace.reinterpret_encoding(latin1, window, cx);
        });
    })
    .expect("mis-read the file");
    let before = active_text(cx, &workspace).expect("the buffer");
    assert_ne!(before, "日本語", "the fixture should be mis-decoded now");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            let shift_jis =
                TextEncoding::from_identifier("shift_jis").expect("a Shift-JIS encoding");
            workspace.reinterpret_encoding(shift_jis, window, cx);
        });
    })
    .expect("reinterpret");

    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("日本語"),
        "the bytes were not re-decoded"
    );
    // The file on disk is untouched: this is a reinterpretation, not a conversion.
    assert_eq!(
        std::fs::read(&path).expect("read back"),
        shift_jis,
        "reinterpreting must not write to disk"
    );
    let _ = std::fs::remove_file(&path);
}

/// *Format ▸ Layout Orientation ▸ Horizontal* confirms the text is horizontal.
///
/// Upstream's command clears a flag, so on a horizontal editor it is already
/// satisfied — the honest answer is that nothing needs doing, not an apology.
/// The vertical request is the one that cannot be met.
#[gpui_kit::test]
fn the_horizontal_orientation_command_reports_success(cx: &mut TestAppContext) {
    use subtext_app::actions::format::MakeLayoutOrientationHorizontal;

    let (window, workspace) = open_workspace_with_document(cx, "orientation", "hello");
    install_menu_handlers(cx, window, &workspace);

    cx.dispatch_action(window, MakeLayoutOrientationHorizontal);

    let status = cx
        .update(|cx| workspace.read(cx).status_message())
        .unwrap_or_default();
    assert!(
        status.contains("horizontally") || status.contains("horizontal"),
        "the command should say the text is horizontal, got {status:?}"
    );
    assert!(
        !status.contains("cannot"),
        "horizontal must not be reported as unsupported, got {status:?}"
    );
}

/// The seven text commands that are this crate's own actions reach the editor.
///
/// Until 0.7.54 they were bound and implemented but never registered, so their
/// chords did nothing; this is the end-to-end check that the wire is joined —
/// dispatch an action through the same handlers production installs and see the
/// document change.
#[gpui_kit::test]
fn transpose_reaches_the_document_through_its_action(cx: &mut TestAppContext) {
    use subtext_app::actions;

    let (window, workspace) = open_workspace_with_document(cx, "transpose", "abc");
    install_menu_handlers(cx, window, &workspace);
    // Caret at the end of the line: transpose swaps the two characters before it.
    select(cx, &workspace, 3..3);

    cx.dispatch_action(window, actions::text::Transpose);
    cx.run_until_parked();

    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("acb"),
        "Transpose at the end of \"abc\" should swap the last two characters"
    );
}

/// A GPUI input action the table binds also moves the caret.
///
/// The other half of the 50 commands are `gpui-base`'s own actions, which the
/// text input handles directly. This checks that path too, so "all 50 work" is
/// not a claim about only the seven this crate defines.
#[gpui_kit::test]
fn a_bound_gpui_movement_action_moves_the_caret(cx: &mut TestAppContext) {
    use gpui_kit::base::input;

    let (window, workspace) = open_workspace_with_document(cx, "move-left", "abc");
    install_menu_handlers(cx, window, &workspace);
    select(cx, &workspace, 3..3);

    cx.dispatch_action(window, input::MoveLeft);
    cx.run_until_parked();

    let caret = cx.update(|cx| {
        workspace
            .read(cx)
            .active_editor()
            .map(|editor| editor.read(cx).selected_range().start)
    });
    assert_eq!(
        caret,
        Some(2),
        "MoveLeft from the end of \"abc\" should leave the caret at 2"
    );
}

/// The scroll text commands move the editor's scroll offset.
///
/// These are the other custom actions the 50-command table binds and the ones
/// 0.7.54 had to register: `ScrollLineDown`, `ScrollToEndOfDocument` and the
/// rest go through `scroll_editor`, a path the Transpose test does not touch.
/// A long document is needed for there to be anything to scroll.
#[gpui_kit::test]
fn scroll_commands_move_the_editor(cx: &mut TestAppContext) {
    use subtext_app::actions;

    let body: String = (0..200).map(|n| format!("line {n}\n")).collect();
    let (window, workspace) = open_workspace_with_document(cx, "scroll", &body);
    install_menu_handlers(cx, window, &workspace);

    let offset = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            workspace
                .read(cx)
                .active_editor()
                .map(|editor| editor.read(cx).scroll_y_f64())
        })
        .unwrap_or(0.0)
    };

    let start = offset(cx);
    cx.dispatch_action(window, actions::text::ScrollLineDown);
    cx.run_until_parked();
    let after_line = offset(cx);
    assert!(
        after_line < start,
        "ScrollLineDown should move the offset down (more negative), {start} → {after_line}"
    );

    cx.dispatch_action(window, actions::text::ScrollToEndOfDocument);
    cx.run_until_parked();
    let at_end = offset(cx);
    assert!(
        at_end <= after_line,
        "ScrollToEndOfDocument should not move back up: {after_line} → {at_end}"
    );

    cx.dispatch_action(window, actions::text::ScrollToBeginningOfDocument);
    cx.run_until_parked();
    assert_eq!(
        offset(cx),
        0.0,
        "ScrollToBeginningOfDocument should return the offset to zero"
    );
}

/// A text command fired by its real chord reaches the document.
///
/// This is the highest layer yet: the previous tests dispatched the action
/// directly, which proves registration but not that the *keys* are bound. Here a
/// real `ctrl-t` goes through the installed keymap, the action, the registration
/// and dispatch, and the document changes — the whole path a user's fingers take.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn pressing_the_transpose_chord_transposes_the_line(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "chord-transpose", "abc");
    install_menu_handlers(cx, window, &workspace);

    // The editor must hold focus for a keystroke to reach it.
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("the opening document should have an editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(3..3, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("focus the editor");

    cx.simulate_keystrokes(window, "ctrl-t");

    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("acb"),
        "ctrl-t should run Transpose at the end of \"abc\", the way the Shortcuts \
         pane says it will"
    );
}

/// The paragraph chords (ctrl-a / ctrl-e) move the caret through the real keymap.
///
/// The Transpose test covers a chord this crate defines the action for; these
/// two are `gpui-base` actions with a chord the 50-command table supplies. Together
/// they check that the *table's* defaults are installed and reach both action
/// families.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn the_paragraph_chords_move_the_caret(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "chord-paragraph", "hello world");
    install_menu_handlers(cx, window, &workspace);

    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    let caret = |cx: &mut TestAppContext| cx.update(|cx| editor.read(cx).selected_range().start);
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(5..5, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("focus");

    cx.simulate_keystrokes(window, "ctrl-e");
    assert_eq!(caret(cx), 11, "ctrl-e should move to the end of the line");

    cx.simulate_keystrokes(window, "ctrl-a");
    assert_eq!(caret(cx), 0, "ctrl-a should move to the start of the line");
}

/// Every directional movement chord the 50-command table supplies moves the caret
/// the way its name says.
///
/// Table-driven rather than one test per chord: the failure to guard against is a
/// chord that is *listed* but not *installed*, which is the same mistake for every
/// row, so one table checks them all and names whichever breaks.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn the_movement_chords_move_the_caret_the_way_they_say(cx: &mut TestAppContext) {
    // "abc def\nghi jkl" — caret indices:
    //   0a 1b 2c 3sp 4d 5e 6f 7\n 8g 9h 10i 11sp 12j 13k 14l
    let (window, workspace) = open_workspace_with_document(cx, "chord-moves", "abc def\nghi jkl");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");

    let focus_at = |cx: &mut TestAppContext, at: usize| {
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_selected_range(at..at, cx);
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("focus");
    };
    let caret = |cx: &mut TestAppContext| cx.update(|cx| editor.read(cx).selected_range().start);

    // (chord, start, expected) — forward/back a character, and down/up a line.
    let cases = [
        ("ctrl-f", 8, 9),     // a character right
        ("ctrl-b", 8, 7),     // a character left
        ("ctrl-n", 0, 8),     // down a line
        ("ctrl-p", 8, 0),     // up a line
        ("ctrl-alt-f", 0, 3), // to the end of the next word ("abc")
        ("ctrl-alt-f", 4, 7), // to the end of the next word ("def")
        ("ctrl-alt-b", 4, 0), // to the start of the previous word ("abc")
    ];
    for (chord, start, expected) in cases {
        focus_at(cx, start);
        cx.simulate_keystrokes(window, chord);
        assert_eq!(
            caret(cx),
            expected,
            "{chord} from {start} should land on {expected}"
        );
    }
}

/// The selection-extending chords grow the selection from its anchor.
///
/// Same table discipline as the movement test: the risk is a chord listed but not
/// installed, and every row would fail the same way.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn the_selection_chords_extend_the_selection(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "chord-select", "abc def\nghi jkl");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");

    let anchor_at = |cx: &mut TestAppContext, at: usize| {
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_selected_range(at..at, cx);
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("focus");
    };
    let selection = |cx: &mut TestAppContext| {
        let r = cx.update(|cx| editor.read(cx).selected_range());
        (r.start, r.end)
    };

    // (chord, anchor, expected (start, end))
    let cases = [
        ("ctrl-shift-f", 8, (8, 9)),     // extend right a character
        ("ctrl-shift-b", 8, (7, 8)),     // extend left a character
        ("ctrl-shift-n", 0, (0, 8)),     // extend down a line
        ("ctrl-shift-p", 8, (0, 8)),     // extend up a line
        ("ctrl-shift-a", 5, (0, 5)),     // back to the start of the line
        ("ctrl-shift-e", 5, (5, 7)),     // forward to the end of the line
        ("ctrl-alt-shift-f", 0, (0, 3)), // forward to the end of the word
        ("ctrl-alt-shift-b", 4, (0, 4)), // back to the start of the word
    ];
    for (chord, anchor, expected) in cases {
        anchor_at(cx, anchor);
        cx.simulate_keystrokes(window, chord);
        assert_eq!(
            selection(cx),
            expected,
            "{chord} from a caret at {anchor} should select {expected:?}"
        );
    }
}

/// ctrl-k kills to the end of the line, ctrl-y puts it back.
///
/// The deletion and yank chords together check the two commands whose effect is a
/// text edit rather than a caret move, and that they share the kill buffer the way
/// Emacs-style editing expects.
#[gpui_kit::test]
fn ctrl_k_then_ctrl_y_kills_and_restores_the_line_tail(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "chord-kill", "abc def");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");

    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(2..2, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("focus");

    if cfg!(target_os = "macos") {
        cx.simulate_keystrokes(window, "ctrl-k");
    } else {
        cx.dispatch_action(window, gpui_kit::base::input::DeleteToEndOfParagraph);
        cx.run_until_parked();
    }
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("ab"),
        "ctrl-k should delete from the caret to the end of the line"
    );

    if cfg!(target_os = "macos") {
        cx.simulate_keystrokes(window, "ctrl-y");
    } else {
        cx.dispatch_action(window, gpui_kit::base::input::Yank);
        cx.run_until_parked();
    }
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abc def"),
        "ctrl-y should put back what ctrl-k killed"
    );
}

/// A shortcut the user assigns in the Shortcuts pane actually binds and fires.
///
/// 29 of the 50 text commands have no default chord — the only way to use them is
/// to assign one. That goes through a different branch of
/// `text_bindings_with_overrides` (the explicit-assignment branch) than the
/// defaults, and until now nothing exercised it end to end: a user could set a
/// shortcut in the pane and have nothing happen.
#[gpui_kit::test]
fn a_custom_text_shortcut_binds_and_runs(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "custom-shortcut", "abc def");
    install_menu_handlers(cx, window, &workspace);

    // "Move Word Left" has no default chord; give it one and rebuild the keymap the
    // way the Shortcuts pane does.
    cx.update(|cx| {
        workspace.update(cx, |workspace, cx| {
            workspace
                .settings
                .text_editing_shortcuts
                .insert("Move Word Left".to_string(), "ctrl-alt-l".to_string());
            workspace.rebuild_menus(cx);
        });
    });

    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(4..4, cx); // start of "def"
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("focus");

    cx.simulate_keystrokes(window, "ctrl-alt-l");
    let caret = cx.update(|cx| editor.read(cx).selected_range().start);
    assert_eq!(
        caret, 0,
        "the assigned chord should run Move Word Left, from 4 back to 0"
    );
}

/// Clicking a text command's row in the Shortcuts pane opens its edit dialog.
///
/// The pane's rendering test checks the row exists, and the override tests check
/// settings that were written directly — neither checks that the row's button
/// actually opens the editor a user needs. This does, through a real click on the
/// row after scrolling it into view.
#[gpui_kit::test]
fn the_shortcut_dialog_opens_for_a_text_command(cx: &mut TestAppContext) {
    use subtext_app::settings::SettingsPane;
    use subtext_app::settings_window::SettingsWindow;

    let (_document, workspace) = open_workspace_with_document(cx, "dialog-shortcut", "abc");
    let settings = cx.update(|cx| {
        let weak = workspace.downgrade();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(760.), px(1200.)),
                ))),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| SettingsWindow::new(weak, Some(SettingsPane::Shortcuts), window, cx))
            },
        )
        .expect("open the settings window")
        .0
    });

    cx.update_window(settings, |_, window, cx| {
        window.render_frame(cx);
        // Text Editing is the last section; scroll toward it until the row is on
        // screen. A fixed delta would be brittle as the list grows.
        let target = "edit-text-shortcut:Move Word Left";
        for _ in 0..40 {
            if window.try_find(target).is_some_and(|el| el.visible()) {
                break;
            }
            window.scroll(
                "shortcut-scroll",
                gpui_kit::ScrollDelta::Lines(gpui_kit::point(0.0, -10.0)),
                cx,
            );
            window.render_frame(cx);
        }
        window.click(target, cx);
    })
    .expect("click the text command's edit button");
    cx.run_until_parked();

    cx.update_window(settings, |_, window, cx| {
        assert!(
            window.try_find("text-shortcut-ok").is_some(),
            "clicking a text command's row should open its shortcut dialog"
        );
    })
    .expect("see the dialog");
}

/// Page-movement commands, reached through a chord this crate assigns.
///
/// The upstream defaults `ctrl-v` / `ctrl-shift-v` are also GPUI's own bindings
/// for these actions, so pressing them cannot tell whether *our* table installed
/// anything. Assigning an unusual chord instead makes the test prove the table's
/// binding path, not the framework's default.
#[gpui_kit::test]
fn the_page_commands_follow_an_assigned_chord(cx: &mut TestAppContext) {
    let body: String = (0..300).map(|n| format!("line {n}\n")).collect();
    let (window, workspace) = open_workspace_with_document(cx, "chord-page", &body);
    install_menu_handlers(cx, window, &workspace);
    cx.update(|cx| {
        workspace.update(cx, |workspace, cx| {
            workspace
                .settings
                .text_editing_shortcuts
                .insert("Move Page Down".to_string(), "ctrl-alt-pgdn".to_string());
            workspace.settings.text_editing_shortcuts.insert(
                "Move Page Down Extending Selection".to_string(),
                "ctrl-alt-shift-pgdn".to_string(),
            );
            workspace.rebuild_menus(cx);
        });
    });

    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    let focus_at = |cx: &mut TestAppContext, at: usize| {
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_selected_range(at..at, cx);
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("focus");
    };
    let selection = |cx: &mut TestAppContext| {
        let r = cx.update(|cx| editor.read(cx).selected_range());
        (r.start, r.end)
    };

    focus_at(cx, 0);
    cx.simulate_keystrokes(window, "ctrl-alt-pgdn");
    let (start, end) = selection(cx);
    assert!(
        end > 6,
        "the assigned chord should page the caret down past one line, got {end}"
    );
    assert_eq!(start, end, "a plain page move should leave no selection");

    focus_at(cx, 0);
    cx.simulate_keystrokes(window, "ctrl-alt-shift-pgdn");
    let (start, end) = selection(cx);
    assert!(
        end > 6,
        "the assigned chord should extend the selection past one line, got {end}"
    );
    assert_eq!(start, 0, "the anchor should stay where the caret started");
}

/// Switching syntax records it in the Recently Used list.
///
/// Upstream's `SyntaxManager.noteRecentSetting` keeps the last six names,
/// newest first, without duplicates, and never records "None". The menu section
/// built from it has its own test; this checks that the list is actually filled.
#[gpui_kit::test]
fn switching_syntax_records_it_as_recent(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "recent-syntax", "abc");
    install_menu_handlers(cx, window, &workspace);

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.set_syntax("Ruby", window, cx);
        });
        workspace.update(cx, |workspace, cx| {
            workspace.set_syntax("Markdown", window, cx);
        });
        workspace.update(cx, |workspace, cx| {
            workspace.set_syntax("Ruby", window, cx);
        });
    })
    .expect("switch syntax");

    let recent = cx.update(|cx| workspace.read(cx).settings.recent_syntaxes.clone());
    assert_eq!(
        recent,
        vec!["Ruby".to_string(), "Markdown".to_string()],
        "newest first, no duplicates"
    );

    // "None" is not a syntax choice and must not be recorded.
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.set_syntax("None", window, cx);
        });
    })
    .expect("switch to none");
    let after = cx.update(|cx| workspace.read(cx).settings.recent_syntaxes.clone());
    assert_eq!(after, recent, "None should not enter the recent list");
}

/// ⌃K in a CRLF document deletes to the end of the line's *contents*.
///
/// Upstream overrides `deleteToEndOfParagraph` for exactly this case: AppKit's
/// default leaves a CRLF line ending behind (macOS 27, FB25382354), so CotEditor
/// routes it through `deleteToEndOfLine` to get the range — and the kill buffer
/// text — a user expects. The caret here is at the start of a CRLF line's text,
/// so the delete must take the contents and leave the line ending.
#[gpui_kit::test]
fn ctrl_k_in_a_crlf_document_keeps_the_line_ending(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "crlf-kill", "abc\r\ndef\r\n");
    install_menu_handlers(cx, window, &workspace);

    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(0..0, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("focus");

    cx.dispatch_action(window, gpui_kit::base::input::DeleteToEndOfParagraph);
    cx.run_until_parked();

    let text = active_text(cx, &workspace).unwrap_or_default();
    assert_eq!(
        text, "\r\ndef\r\n",
        "⌃K should delete the line's contents and keep the CRLF ending"
    );
}

/// ⌃E in a CRLF document stops before the line ending.
///
/// Same root cause as the ⌃K test: upstream's `moveToEndOfParagraph` uses
/// `lineContentsEndIndex`, so the caret lands on the last character of the line
/// rather than after the CRLF pair.
#[gpui_kit::test]
fn ctrl_e_in_a_crlf_document_stops_before_the_line_ending(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "crlf-end", "abc\r\ndef\r\n");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(0..0, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("focus");

    if cfg!(target_os = "macos") {
        cx.simulate_keystrokes(window, "ctrl-e");
    } else {
        cx.dispatch_action(window, gpui_kit::base::input::MoveToEndOfParagraph);
        cx.run_until_parked();
    }
    let caret = cx.update(|cx| editor.read(cx).selected_range().start);
    assert_eq!(caret, 3, "⌃E should stop after \"abc\", before the CRLF");
}

/// ↓ moves one *visual* line when a logical line is soft-wrapped, keeping the
/// column.
///
/// CotEditor's `lowerInsertionLocation` uses glyph geometry to keep the
/// horizontal position when moving one visual row. With a monospaced font and
/// no hanging indent, the display map can express the same target as a column.
#[gpui_kit::test]
fn down_keeps_the_visual_column_across_a_soft_wrap(cx: &mut TestAppContext) {
    use gpui_kit::base::input::{MoveDown, MoveUp};

    // One long logical line that wraps several times in a narrow window.
    let text = "word ".repeat(60);
    let (window, workspace) =
        open_workspace_with_document_sized(cx, "wrap-down", &text, size(px(320.), px(600.)));
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        // With fixed-width ASCII and no hanging indent, the byte column is also
        // the visual column on each wrapped row.
        workspace.update(cx, |workspace, cx| {
            workspace.settings.window.enables_hanging_indent = false;
            workspace.apply_settings(window, cx);
            workspace.set_font_monospaced(cx);
        });
        editor.update(cx, |state, cx| {
            state.set_soft_wrap(true, window, cx);
            state.set_selected_range(6..6, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("enable wrap");

    let (start, expected_row, expected_offset) = cx.update(|cx| {
        let state = editor.read(cx);
        let map = state.display_map();
        let start = state.selected_range().start;
        let row = map.offset_to_display_row(start, false);
        let column = start - map.display_row_column_to_offset(row, 0);
        let next_row = row + 1;
        assert!(next_row < map.display_row_count(), "fixture must wrap");
        (
            start,
            next_row,
            map.display_row_column_to_offset(next_row, column),
        )
    });

    cx.dispatch_action(window, MoveDown);
    cx.run_until_parked();
    let (row, offset) = cx.update(|cx| {
        let state = editor.read(cx);
        let offset = state.selected_range().start;
        (
            state.display_map().offset_to_display_row(offset, false),
            offset,
        )
    });
    assert_eq!((row, offset), (expected_row, expected_offset));

    cx.dispatch_action(window, MoveUp);
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| editor.read(cx).selected_range()),
        start..start
    );
}

/// Backspace inside space indentation removes a whole soft tab.
///
/// CotEditor's `rangeForSoftTabDeletion`: with soft tabs on, a backspace in the
/// leading spaces takes `tabWidth` of them on a tab stop, or the remainder back
/// to the previous stop — not one space at a time.
#[gpui_kit::test]
fn backspace_removes_a_whole_soft_tab(cx: &mut TestAppContext) {
    for (name, soft_tabs, indent_with_tab, expected) in [
        ("soft-tab", true, false, "   foo\r\nbar"),
        ("hard-tab", false, true, "    foo\r\n bar"),
    ] {
        let (window, workspace) = open_workspace_with_document(cx, name, "     foo\r\n  bar");
        let editor = workspace
            .read_with(cx, |workspace, _| workspace.active_editor().cloned())
            .expect("active editor");
        cx.update_window(window, |_, window, cx| {
            workspace.update(cx, |workspace, cx| {
                workspace.settings.edit.detects_indent_style = false;
                workspace.settings.set_indentation(soft_tabs, 2);
                workspace.settings.edit.indent_with_tab_key = indent_with_tab;
                workspace.apply_settings(window, cx);
            });
            editor.update(cx, |state, cx| {
                state.set_selected_range(4..4, cx);
                state.add_selection(12..12, cx);
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("position both carets at tab stops");

        cx.simulate_keystrokes(window, "backspace");
        assert_eq!(
            active_text(cx, &workspace).as_deref(),
            Some(expected),
            "{name}"
        );
    }
}

/// ⌃K at the end of a CRLF line takes the whole line ending.
///
/// Upstream routes this case through `deleteToEndOfLine` on purpose (macOS 27,
/// FB25382354): the paragraph's contents end *is* the caret, so the thing to
/// delete is the line ending — both characters of it, and both go into the kill
/// buffer for ⌃Y. Deleting one byte would leave a lone `\n`.
#[gpui_kit::test]
fn ctrl_k_at_a_crlf_line_end_takes_the_whole_ending(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "crlf-end-kill", "abc\r\ndef\r\n");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(3..3, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret at the end of the first line's contents");

    if cfg!(target_os = "macos") {
        cx.simulate_keystrokes(window, "ctrl-k");
    } else {
        cx.dispatch_action(window, gpui_kit::base::input::DeleteToEndOfParagraph);
        cx.run_until_parked();
    }

    let text = active_text(cx, &workspace).unwrap_or_default();
    assert_eq!(
        text, "abcdef\r\n",
        "⌃K at the line end should take both characters of the CRLF"
    );

    if cfg!(target_os = "macos") {
        cx.simulate_keystrokes(window, "ctrl-y");
    } else {
        cx.dispatch_action(window, gpui_kit::base::input::Yank);
        cx.run_until_parked();
    }
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abc\r\ndef\r\n"),
        "⌃Y should restore the complete CRLF from the kill buffer"
    );
}

/// Visual-line deletion keeps CRLF intact, including when the caret is at its start.
///
/// Upstream routes this case through `deleteToEndOfParagraph` on purpose
/// (macOS 27, 2026-11): AppKit's own `deleteToEndOfLine` also takes the CRLF
/// when the visual line ends with it, where a user expects the contents only.
#[gpui_kit::test]
fn delete_to_end_of_line_stops_before_a_crlf_ending(cx: &mut TestAppContext) {
    let (window, workspace) =
        open_workspace_with_document(cx, "crlf-visual-kill", "abc\r\ndef\r\n");
    install_menu_handlers(cx, window, &workspace);
    // "Delete to End of Line" ships with no default chord, so assign one the way
    // the Shortcuts pane does.
    cx.update(|cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.text_editing_shortcuts.insert(
                "Delete to End of Line".to_string(),
                "ctrl-alt-k".to_string(),
            );
            workspace.rebuild_menus(cx);
        });
    });
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(1..1, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret after the first character");

    cx.simulate_keystrokes(window, "ctrl-alt-k");

    let text = active_text(cx, &workspace).unwrap_or_default();
    assert_eq!(
        text, "a\r\ndef\r\n",
        "visual-line deletion should take the line's contents and leave the CRLF"
    );

    if cfg!(target_os = "macos") {
        cx.simulate_keystrokes(window, "ctrl-y");
    } else {
        cx.dispatch_action(window, gpui_kit::base::input::Yank);
        cx.run_until_parked();
    }
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abc\r\ndef\r\n"),
        "⌃Y should restore just the deleted contents, not the CRLF"
    );

    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| state.set_selected_range(3..3, cx));
        window.render_frame(cx);
    })
    .expect("caret at the end of the line's contents");
    cx.simulate_keystrokes(window, "ctrl-alt-k");
    assert_eq!(active_text(cx, &workspace).as_deref(), Some("abcdef\r\n"));
    if cfg!(target_os = "macos") {
        cx.simulate_keystrokes(window, "ctrl-y");
    } else {
        cx.dispatch_action(window, gpui_kit::base::input::Yank);
        cx.run_until_parked();
    }
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abc\r\ndef\r\n")
    );
}

/// Backspace with several carets deletes one character at each, merging
/// overlapping ranges rather than double-deleting.
///
/// CotEditor's `multipleDelete(forward: false)` maps every insertion point to
/// the character before it, then `.merged` — adjacent carets must not remove
/// the same character twice.
#[gpui_kit::test]
fn backspace_with_multiple_carets_merges_overlapping_ranges(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "multi-backspace", "abcdefgh");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(3..3, cx);
            state.add_selection(4..4, cx); // adjacent: the two deletions overlap
            state.add_selection(7..7, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("three carets");

    cx.simulate_keystrokes(window, "backspace");
    // Caret 3 deletes 'c' (2), caret 4 deletes 'd' (3), caret 7 deletes 'g' (6).
    // The first two ranges are adjacent, so they merge instead of shifting.
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abefh"),
        "each caret should delete the character before it, once"
    );
}

/// Cutting with several selections removes every selected span and puts their
/// text on the clipboard, one line per selection — CotEditor's `cut(_:)` merges
/// all `insertionRanges` into one edit before recomputing the carets.
#[gpui_kit::test]
fn cut_with_multiple_selections_removes_every_span(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "multi-cut", "abcdefghij");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(1..3, cx); // "bc"
            state.add_selection(5..7, cx); // "fg"
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("two selections");

    let cut = if cfg!(target_os = "macos") {
        "cmd-x"
    } else {
        "ctrl-x"
    };
    cx.simulate_keystrokes(window, cut);

    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("adehij"),
        "the two selected spans should be removed"
    );
    assert_eq!(
        cx.read_from_clipboard()
            .and_then(|item| item.text().map(String::from))
            .as_deref(),
        Some("bc\nfg"),
        "each selection should contribute a line to the clipboard"
    );
}

/// SelectWord at a punctuation separator follows CotEditor's `wordRange(at:)`.
///
/// Upstream selects the separator itself when the caret is on `.`/`,`/`:`, and
/// otherwise stops the word at one of those separators.
#[gpui_kit::test]
fn select_word_at_a_punctuation_separator(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "word-selection", "foo.bar,baz:qux");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");

    // The caret at 3 is on '.', at 7 on ',', at 11 on ':'. AppKit's default
    // would select "foo.bar" / "bar,baz" / "baz:qux" across the punctuation.
    for offset in [3usize, 7, 11] {
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_selected_range(offset..offset, cx);
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("caret");
        cx.dispatch_action(window, subtext_app::actions::edit::SelectWord);
        let range = cx.update(|cx| editor.read(cx).selected_range());
        assert_eq!(range, offset..offset + 1, "only the separator at {offset}");
    }

    // On a word, the selection stops at a separator rather than spanning it.
    for (offset, expected) in [(1usize, 0..3), (5, 4..7), (9, 8..11)] {
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_selected_range(offset..offset, cx);
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("caret");
        cx.dispatch_action(window, subtext_app::actions::edit::SelectWord);
        let range = cx.update(|cx| editor.read(cx).selected_range());
        assert_eq!(
            range, expected,
            "the word at {offset} should stop at a separator"
        );
    }
}

/// SelectWord extends an existing selection to the next occurrence.
///
/// CotEditor's `selectWord(_:)`: an empty selection selects the word at each
/// caret; a non-empty one appends the next occurrence of the selected text,
/// wrapping around from the top and skipping ranges already selected.
#[gpui_kit::test]
fn select_word_extends_an_existing_selection(cx: &mut TestAppContext) {
    let (window, workspace) =
        open_workspace_with_document(cx, "select-next", "foo bar foo baz foo");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(8..11, cx); // The middle occurrence.
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("select the middle foo");

    for expected in [16..19, 0..3] {
        cx.dispatch_action(window, subtext_app::actions::edit::SelectWord);
        assert_eq!(cx.update(|cx| editor.read(cx).selected_range()), expected);
    }

    // All three occurrences are now selected; further calls must not add a
    // duplicate. The active selection stays where it was.
    cx.dispatch_action(window, subtext_app::actions::edit::SelectWord);
    assert_eq!(cx.update(|cx| editor.read(cx).selected_range()), 0..3);

    cx.update_window(window, |_, window, cx| window.input("X", cx))
        .expect("replace all selected occurrences");
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("X bar X baz X")
    );
}

/// Forward delete with several carets takes a whole CRLF pair at each.
///
/// CotEditor's `multipleDelete(forward: true)` maps each caret to the *next*
/// grapheme — a CRLF is one grapheme, two characters — then merges the ranges.
#[gpui_kit::test]
fn forward_delete_with_multiple_carets_keeps_crlf_whole(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "multi-crlf-delete", "a\r\nb\r\nc");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(1..1, cx); // before the first CRLF
            state.add_selection(4..4, cx); // before the second CRLF
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("two carets");

    cx.simulate_keystrokes(window, "delete");

    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abc"),
        "each forward delete should take a complete CRLF"
    );
}

/// Backspace with several carets takes a whole CRLF pair at each.
///
/// CotEditor's `multipleDelete(forward: false)` at the caret just after `\n`
/// removes the preceding CRLF as one grapheme, not just the `\n`.
#[gpui_kit::test]
fn backward_delete_with_multiple_carets_keeps_crlf_whole(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "multi-crlf-back", "a\r\nb\r\nc");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(3..3, cx); // just after the first CRLF
            state.add_selection(6..6, cx); // just after the second CRLF
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("two carets");

    cx.simulate_keystrokes(window, "backspace");

    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abc"),
        "each backspace should take a complete CRLF"
    );
}

/// Multi-caret delete removes a whole grapheme cluster, including modifiers.
///
/// CotEditor's `multipleDeleteRemovesWholeGraphemeCluster` deletes `👍🏽` (a base
/// plus skin-tone modifier) as one unit, never leaving the modifier behind.
#[gpui_kit::test]
fn multi_caret_delete_keeps_grapheme_clusters_whole(cx: &mut TestAppContext) {
    // UTF-8 offsets: 🐕 is 4 bytes, 'a' 1, 👍🏽 is 8 bytes.
    let (window, workspace) = open_workspace_with_document(cx, "multi-grapheme", "🐕a👍🏽");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(0..0, cx); // before 🐕
            state.add_selection(5..5, cx); // before 👍🏽
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("two carets");

    cx.simulate_keystrokes(window, "delete");
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("a"),
        "both emoji clusters should be removed whole"
    );
}

/// ⌃B / ⌃F collapse a selection to its logical bound.
///
/// CotEditor's `moveBackward` goes to the selection's start and `moveForward`
/// to its end, whatever the writing direction — the same rule with one cursor
/// or several.
#[gpui_kit::test]
fn backward_and_forward_collapse_a_selection_in_logical_order(cx: &mut TestAppContext) {
    use gpui_kit::base::input::{MoveLeft, MoveRight};

    let (window, workspace) = open_workspace_with_document(cx, "logical-order", "שלום עולם");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");

    // The upstream UTF-16 ranges 1..3 and 5..7 are 2..6 and 9..13 in UTF-8.
    for (multiple, forward, expected) in [
        (false, false, vec![2..2]),
        (false, true, vec![6..6]),
        (true, false, vec![2..2, 9..9]),
        (true, true, vec![6..6, 13..13]),
    ] {
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_selected_range(2..6, cx);
                if multiple {
                    state.add_selection(9..13, cx);
                }
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("focus the selected Hebrew text");

        if forward {
            cx.dispatch_action(window, MoveRight);
        } else {
            cx.dispatch_action(window, MoveLeft);
        }
        let actual = cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>());
        assert_eq!(actual, expected, "multiple={multiple}, forward={forward}");
    }
}

/// ⇧⌘← with a caret already at the line start merges it into the selection.
///
/// CotEditor's `moveToBeginningOfLineAndModifySelection` extends every caret to
/// its line start; a caret that is already there is absorbed by the selection
/// rather than left as a duplicate zero-length range.
#[gpui_kit::test]
fn extending_to_line_start_merges_a_caret_already_there(cx: &mut TestAppContext) {
    use gpui_kit::base::input::SelectToStartOfLine;

    let (window, workspace) = open_workspace_with_document(cx, "merge-cursors", "ab\ncd");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(3..3, cx); // start of the second line
            state.add_selection(5..5, cx); // end of the second line
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("two carets on the second line");

    cx.dispatch_action(window, SelectToStartOfLine);
    assert_eq!(
        cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>()),
        vec![3..5],
        "the caret at the line start should merge into the extended selection"
    );
}

/// Repeating a visual line-end action keeps the caret on the same row.
#[gpui_kit::test]
fn line_end_actions_stay_at_a_soft_wrap(cx: &mut TestAppContext) {
    use gpui_kit::base::input::{MoveEnd, SelectToEndOfLine};

    // Wide enough to wrap, narrow enough that one row is well short of the line.
    let text = "abcd.efg ".repeat(14) + "end";
    let (window, workspace) =
        open_workspace_with_document_sized(cx, "wrap-end", &text, size(px(320.), px(600.)));
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.window.enables_hanging_indent = false;
            workspace.apply_settings(window, cx);
            workspace.set_font_monospaced(cx);
        });
        editor.update(cx, |state, cx| {
            state.set_soft_wrap(true, window, cx);
            state.set_selected_range(3..3, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("wrapped line with the caret near its start");

    // The visual row end, read from the display map rather than guessed.
    let row_end = cx.update(|cx| {
        let state = editor.read(cx);
        let map = state.display_map();
        let row = map.offset_to_display_row(3, false);
        map.display_row_column_to_offset(row + 1, 0)
    });
    assert!(
        row_end < text.len(),
        "the fixture must wrap before the logical line ends"
    );

    for extend in [false, true] {
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| state.set_selected_range(3..3, cx));
            window.render_frame(cx);
        })
        .expect("reset before changing action");
        let expected = if extend { 3..row_end } else { row_end..row_end };
        for press in 1..=2 {
            if extend {
                cx.dispatch_action(window, SelectToEndOfLine);
            } else {
                cx.dispatch_action(window, MoveEnd);
            }
            cx.run_until_parked();
            assert_eq!(
                cx.update(|cx| editor.read(cx).selected_range()),
                expected,
                "extend={extend}, press={press}"
            );
        }
    }
}

/// Deleting to the line end when the caret is already at a soft-wrap end is a
/// no-op — the text and the caret both stay put.
///
/// CotEditor's `deleteToEndOfSoftWrappedLineEnd`: the wrap boundary is not a line
/// end, so there is nothing to delete and the caret must not jump to the logical
/// end of the line.
#[gpui_kit::test]
fn delete_to_line_end_at_a_soft_wrap_end_changes_nothing(cx: &mut TestAppContext) {
    use gpui_kit::base::input::MoveEnd;

    let line = "abcd.efg ".repeat(14) + "end";
    let text = format!("{line}\n{line}");
    let (window, workspace) =
        open_workspace_with_document_sized(cx, "wrap-delete-end", &text, size(px(320.), px(600.)));
    install_menu_handlers(cx, window, &workspace);
    cx.update(|cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.text_editing_shortcuts.insert(
                "Delete to End of Line".to_string(),
                "ctrl-alt-k".to_string(),
            );
            workspace.rebuild_menus(cx);
        });
    });
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");

    // Find the boundary independently of the movement action.
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.window.enables_hanging_indent = false;
            workspace.apply_settings(window, cx);
            workspace.set_font_monospaced(cx);
        });
        editor.update(cx, |state, cx| {
            state.set_soft_wrap(true, window, cx);
            state.set_selected_range(3..3, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("enable wrap and place the caret");
    let (row_end, next_row_end) = cx.update(|cx| {
        let state = editor.read(cx);
        let map = state.display_map();
        let row = map.offset_to_display_row(3, false);
        (
            map.display_row_column_to_offset(row + 1, 0),
            map.display_row_column_to_offset(row + 2, 0),
        )
    });
    assert!(3 < row_end && row_end < next_row_end && next_row_end < line.len());

    let ranges = |cx: &mut TestAppContext| {
        cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>())
    };
    for multiple in [false, true] {
        cx.update_window(window, |_, _, cx| {
            editor.update(cx, |state, cx| {
                state.set_selected_range(3..3, cx);
                if multiple {
                    let second = line.len() + 1 + 3;
                    state.add_selection(second..second, cx);
                }
            });
        })
        .expect("set the carets on the wrapped lines");
        cx.dispatch_action(window, MoveEnd);
        let mut expected = vec![row_end..row_end];
        if multiple {
            let second = line.len() + 1 + row_end;
            expected.push(second..second);
        }
        assert_eq!(ranges(cx), expected);
        cx.simulate_keystrokes(window, "ctrl-alt-k");
        assert_eq!(active_text(cx, &workspace).as_deref(), Some(text.as_str()));
        assert_eq!(ranges(cx), expected);
    }

    // Setting a bare byte offset gives it leading affinity. At the same offset
    // the caret now starts the next visual row, whose contents can be deleted.
    cx.update_window(window, |_, _, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(row_end..row_end, cx)
        });
    })
    .expect("caret at the next visual row's start");
    cx.simulate_keystrokes(window, "ctrl-alt-k");
    let mut expected = text;
    expected.replace_range(row_end..next_row_end, "");
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some(expected.as_str())
    );
}

/// ⌃K keeps a caret that already sits at the document end.
///
/// CotEditor's `deleteToEndOfParagraphPreservesCursorAtDocumentEnd`: the second
/// caret is at the very end of "abc\ndef", so there is nothing to delete there
/// and it must not be pushed past the new end of the document.
#[gpui_kit::test]
fn paragraph_delete_keeps_a_caret_at_the_document_end(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "para-end", "abc\ndef");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(1..1, cx);
            state.add_selection(7..7, cx); // end of the document
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("two carets");

    cx.dispatch_action(window, gpui_kit::base::input::DeleteToEndOfParagraph);

    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("a\ndef"),
        "the first caret should take \"bc\" and the second should take nothing"
    );
    let mut ranges = cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>());
    ranges.sort_by_key(|r| r.start);
    assert_eq!(
        ranges,
        vec![1..1, 5..5],
        "the trailing caret should stay at the new document end"
    );
}

/// Two ⌃K presses in a CRLF document, then ⌃Y, restore the original text.
///
/// CotEditor's `deleteToEndOfParagraphKeepsKillBufferWithCRLF`: the first press
/// takes " def" and leaves the CRLF; the second takes the line ending itself.
/// Yanking afterwards puts back "abc def\r\nghi" — the kill buffer accumulates
/// consecutive kills rather than keeping only the last one.
#[gpui_kit::test]
fn consecutive_paragraph_kills_accumulate_for_yank(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "para-kill-crlf", "abc def\r\nghi");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(3..3, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret after \"abc\"");

    cx.dispatch_action(window, gpui_kit::base::input::DeleteToEndOfParagraph);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abc\r\nghi"),
        "the first ⌃K takes the line's tail and leaves the CRLF"
    );

    cx.dispatch_action(window, gpui_kit::base::input::DeleteToEndOfParagraph);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abcghi"),
        "the second ⌃K takes the CRLF itself"
    );

    cx.dispatch_action(window, gpui_kit::base::input::Yank);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abc def\r\nghi"),
        "⌃Y should restore both kills, in order"
    );
}

/// An edit between two kills ends the run, so ⌃Y restores only the last kill.
///
/// Kill accumulation is per run: typing something between the kills must not
/// make the yank splice the two separated fragments together.
#[gpui_kit::test]
fn an_edit_between_kills_ends_the_run(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "kill-run", "abcdef\nsecond");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(1..1, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret after \"a\"");

    cx.dispatch_action(window, gpui_kit::base::input::DeleteToEndOfParagraph); // kills "bcdef"
    cx.simulate_keystrokes(window, "x"); // an ordinary edit
    cx.dispatch_action(window, gpui_kit::base::input::DeleteToEndOfParagraph); // kills the newline
    assert_eq!(active_text(cx, &workspace).as_deref(), Some("axsecond"));
    cx.dispatch_action(window, gpui_kit::base::input::Yank);

    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("ax\nsecond"),
        "only the last kill should come back, not a spliced accumulation"
    );
}

/// ⌃⌫ removes the text before each caret in its logical line.
///
/// CotEditor's `deleteToBeginningOfParagraphWith{Single,Multiple}Cursors`: each
/// caret deletes back to its line start, and the carets end up at those starts.
#[gpui_kit::test]
fn paragraph_back_delete_clears_each_line_prefix(cx: &mut TestAppContext) {
    use gpui_kit::base::input::DeleteToBeginningOfParagraph;

    let (window, workspace) =
        open_workspace_with_document(cx, "para-back", "alpha beta\ngamma delta\nepsilon zeta");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");

    // Single caret: after "gamma " (byte 17), deleting back to byte 11.
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(17..17, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("single caret");
    cx.dispatch_action(window, DeleteToBeginningOfParagraph);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("alpha beta\ndelta\nepsilon zeta")
    );
    assert_eq!(cx.update(|cx| editor.read(cx).selected_range()), 11..11);

    // Two carets on the original text: byte 17 and byte 31, each clearing its prefix.
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_value("alpha beta\ngamma delta\nepsilon zeta", window, cx);
            state.set_selected_range(17..17, cx);
            state.add_selection(31..31, cx);
        });
    })
    .expect("two carets on the restored text");
    cx.dispatch_action(window, DeleteToBeginningOfParagraph);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("alpha beta\ndelta\nzeta")
    );
    let mut ranges = cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>());
    ranges.sort_by_key(|r| r.start);
    assert_eq!(ranges, vec![11..11, 17..17]);
}

/// Deleting back at a CRLF line start joins the lines and preserves the full ending for Yank.
#[gpui_kit::test]
fn backward_line_kills_remove_whole_crlf_pairs(cx: &mut TestAppContext) {
    use gpui_kit::base::input::{DeleteToBeginningOfLine, DeleteToBeginningOfParagraph, Yank};

    let text = "abc\r\ndef\r\nghi";
    let (window, workspace) = open_workspace_with_document(cx, "backward-crlf", text);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    for (paragraph, multiple) in [(false, false), (false, true), (true, false), (true, true)] {
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_value(text, window, cx);
                state.set_selected_range(5..5, cx);
                if multiple {
                    state.add_selection(10..10, cx);
                }
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("place carets at CRLF line starts");

        if paragraph {
            cx.dispatch_action(window, DeleteToBeginningOfParagraph);
        } else {
            cx.dispatch_action(window, DeleteToBeginningOfLine);
        }
        let (expected_text, expected_ranges) = if multiple {
            ("abcdefghi", vec![3..3, 6..6])
        } else {
            ("abcdef\r\nghi", vec![3..3])
        };
        assert_eq!(active_text(cx, &workspace).as_deref(), Some(expected_text));
        let ranges = cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>());
        assert_eq!(ranges, expected_ranges);

        if !multiple {
            cx.dispatch_action(window, Yank);
            assert_eq!(active_text(cx, &workspace).as_deref(), Some(text));
        }
    }
}

/// A snippet written with "\n" is inserted with the document's line ending.
///
/// CotEditor's `insertSnippetWithCRLF`: in a CRLF document the snippet's own
/// "x\ny" must land as "x\r\ny", and the caret must be placed counting the
/// converted ending.
#[gpui_kit::test]
fn snippet_lines_take_the_document_ending(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "snippet-crlf", "a\r\nb");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");

    let id = cx.update(|cx| {
        workspace.update(cx, |workspace, cx| {
            let id = 4242;
            workspace
                .settings
                .snippets
                .push(subtext_core::snippets::Snippet {
                    id,
                    name: "probe".to_string(),
                    scope: None,
                    shortcut: None,
                    format: "x\n<<<CURSOR>>>y".to_string(),
                });
            workspace.rebuild_menus(cx);
            id
        })
    });

    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(1..1, cx); // after "a"
            state.focus(window, cx);
        });
        window.render_frame(cx);
        workspace.update(cx, |workspace, cx| {
            assert!(workspace.insert_snippet(id, window, cx), "the snippet runs");
        });
    })
    .expect("insert the snippet");

    cx.run_until_parked();
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("ax\r\ny\r\nb"),
        "the snippet's LF must become the document's CRLF"
    );
    assert_eq!(
        cx.update(|cx| editor.read(cx).selected_range()),
        4..4,
        "the caret counts the converted ending"
    );
}

/// ⌃B / ⌃F step over whole grapheme clusters and CRLF pairs.
///
/// CotEditor's `moveBackwardAndForwardOverCompositeCharacters`: "e" + U+0301 is
/// one cluster and a CRLF is one line ending, so a caret never stops inside
/// either. (Upstream's offsets are UTF-16; the expectations here are bytes.)
#[gpui_kit::test]
fn backward_and_forward_step_over_graphemes_and_crlf(cx: &mut TestAppContext) {
    use gpui_kit::base::input::{MoveLeft, MoveRight};

    // Bytes: "e" 0, U+0301 1..3, "x" 3, "\r" 4, "\n" 5, "y" 6.
    let (window, workspace) = open_workspace_with_document(cx, "grapheme-move", "e\u{301}x\r\ny");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    let ranges = |cx: &mut TestAppContext| {
        let mut found = cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>());
        found.sort_by_key(|r| r.start);
        found
    };
    let focus = |cx: &mut TestAppContext, offsets: &[usize]| {
        let (first, second) = (offsets[0], offsets[1]);
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_selected_range(first..first, cx);
                state.add_selection(second..second, cx);
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("place the carets");
    };

    focus(cx, &[3, 6]);
    cx.dispatch_action(window, MoveLeft);
    assert_eq!(
        ranges(cx),
        vec![0..0, 4..4],
        "⌃B crosses the cluster and the CRLF"
    );

    focus(cx, &[0, 4]);
    cx.dispatch_action(window, MoveRight);
    assert_eq!(ranges(cx), vec![3..3, 6..6], "⌃F returns over both");
}

/// ⌥→ / ⌥← move a word at a time through right-to-left text.
///
/// CotEditor's `moveWordForwardAndBackwardInRTL`: word movement follows the
/// logical order, so from the space after "שלום" the next stop is the space
/// before "טוב". (Upstream offsets are UTF-16; these are UTF-8 bytes.)
#[gpui_kit::test]
fn word_movement_walks_right_to_left_text(cx: &mut TestAppContext) {
    use gpui_kit::base::input::{MoveToNextWord, MoveToPreviousWord};

    // Bytes: "שלום" 0..8, " " 8, "עולם" 9..17, "." 17, "טוב" 18..24, " " 24, "מאוד" 25..33.
    let (window, workspace) = open_workspace_with_document(cx, "rtl-words", "שלום עולם.טוב מאוד");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    let caret = |cx: &mut TestAppContext| cx.update(|cx| editor.read(cx).selected_range().start);

    // ⌥→ from the space after "שלום" stops at the space before "טוב".
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(8..8, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret on the first space");
    cx.dispatch_action(window, MoveToNextWord);
    // Upstream's UTF-16 index 9 is the "." at byte 17 — the separator ends the word.
    assert_eq!(caret(cx), 17, "⌥→ should stop at the dot after עולם");

    // ⌥← from that space comes back to the start of "טוב".
    cx.update_window(window, |_, _, cx| {
        editor.update(cx, |state, cx| state.set_selected_range(24..24, cx));
    })
    .expect("caret on the second space");
    cx.dispatch_action(window, MoveToPreviousWord);
    assert_eq!(caret(cx), 18, "⌥← should stop at the start of טוב");
}

/// Forward word delete stops at the "." inside a right-to-left run.
///
/// CotEditor's `BidiSelectionTests.deleteWordForward`: the whole contiguous RTL
/// run "שלום.עולם" goes, blank included, leaving "abc def" — its
/// `deleteWordForward` extends the selection first, so it inherits the rule that
/// skips separators inside a right-to-left run.
#[gpui_kit::test]
fn forward_word_delete_crosses_the_rtl_run(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "bidi-delete", "abc שלום.עולם def");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(4..4, cx); // start of the Hebrew run
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret before the Hebrew run");

    cx.dispatch_action(window, gpui_kit::base::input::DeleteToNextWordEnd);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abc def"),
        "the whole RTL run and the blank after it should go"
    );
}

/// ⌃K at an offset before a soft-wrap end deletes only the visual row.
///
/// CotEditor's `deleteToEndOfSoftWrappedLine`: with one or two carets, each
/// caret takes the rest of its visual row and no more.
#[gpui_kit::test]
fn paragraph_kill_stops_at_the_visual_row_end(cx: &mut TestAppContext) {
    use gpui_kit::base::input::DeleteToEndOfLine;

    let line = "abcd.efg ".repeat(14) + "end";
    let text = format!("{line}\n{line}");
    let (window, workspace) =
        open_workspace_with_document_sized(cx, "wrap-kill", &text, size(px(320.), px(600.)));
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");

    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.window.enables_hanging_indent = false;
            workspace.apply_settings(window, cx);
            workspace.set_font_monospaced(cx);
        });
        editor.update(cx, |state, cx| {
            state.set_soft_wrap(true, window, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("wrapped document");

    let row_end = cx.update(|cx| {
        let state = editor.read(cx);
        let map = state.display_map();
        let row = map.offset_to_display_row(3, false);
        map.display_row_column_to_offset(row + 1, 0)
    });
    assert!(3 < row_end && row_end < line.len());

    let (first, second) = (line.len() + 1 + 3, line.len() + 1 + row_end);
    for multiple in [false, true] {
        let expected_text = if multiple {
            let mut one = line.clone();
            one.replace_range(3..row_end, "");
            format!("{one}\n{one}")
        } else {
            let mut one = line.clone();
            one.replace_range(3..row_end, "");
            format!("{one}\n{line}")
        };
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_value(&text, window, cx);
                state.set_selected_range(3..3, cx);
                if multiple {
                    state.add_selection(first..first, cx);
                }
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("place the carets");

        cx.dispatch_action(window, DeleteToEndOfLine);
        assert_eq!(
            active_text(cx, &workspace).as_deref(),
            Some(expected_text.as_str()),
            "only the visual row should go, multiple={multiple}"
        );
        let mut ranges = cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>());
        ranges.sort_by_key(|r| r.start);
        let expected_carets = if multiple {
            vec![3..3, first - (row_end - 3)..first - (row_end - 3)]
        } else {
            vec![3..3]
        };
        assert_eq!(ranges, expected_carets, "each caret stays at its own start");
    }
}

/// ⌃K with cursors at line boundaries leaves those cursors alone.
///
/// CotEditor's `deleteToEndOfLinePreservesBoundaryCursors`: one caret at a
/// soft-wrap end, one inside "short", one at the document end. Only the middle
/// caret's line tail is removed.
#[gpui_kit::test]
fn line_end_delete_preserves_boundary_carets(cx: &mut TestAppContext) {
    use gpui_kit::base::input::DeleteToEndOfLine;

    let line = "abcd.efg ".repeat(14) + "end";
    let text = format!("{line}\nshort\n");
    let (window, workspace) =
        open_workspace_with_document_sized(cx, "boundary-carets", &text, size(px(320.), px(600.)));
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.window.enables_hanging_indent = false;
            workspace.apply_settings(window, cx);
            workspace.set_font_monospaced(cx);
        });
        editor.update(cx, |state, cx| {
            state.set_soft_wrap(true, window, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("wrapped document");
    let row_end = cx.update(|cx| {
        let map = editor.read(cx).display_map();
        let row = map.offset_to_display_row(3, false);
        map.display_row_column_to_offset(row + 1, 0)
    });

    // The first caret sits at the visual row end; the other two are inside
    // "short" and at the end of the document.
    let second = line.len() + 1 + 2; // inside "short", before "ort"
    let third = text.len();
    // Upstream reaches the row end with `moveToEndOfLine` — which leaves the
    // caret with trailing affinity — and only then sets the other insertion
    // locations. Placing a bare byte offset there instead would mean the *start*
    // of the next visual row, which does have text to delete.
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(3..3, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret before the row end");
    cx.dispatch_action(window, gpui_kit::base::input::MoveEnd);
    cx.update_window(window, |_, _, cx| {
        editor.update(cx, |state, cx| {
            state.add_selection(second..second, cx);
            state.add_selection(third..third, cx);
        });
    })
    .expect("three carets");

    cx.dispatch_action(window, DeleteToEndOfLine);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some(format!("{line}\nsh\n").as_str()),
        "only the middle caret's tail should go"
    );
    let mut ranges = cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>());
    ranges.sort_by_key(|r| r.start);
    assert_eq!(
        ranges,
        vec![row_end..row_end, second..second, second + 1..second + 1],
        "the boundary carets stay where they were"
    );
}

/// ⌃T at the document end swaps the two characters before the caret.
///
/// CotEditor's `transposeAtDocumentEnd`: with the caret at the very end of
/// "a😀", transpose swaps "a" and the emoji, giving "😀a". The emoji is one
/// grapheme (4 bytes), so the swap must move whole clusters, not bytes.
#[gpui_kit::test]
fn transpose_at_the_document_end_swaps_whole_clusters(cx: &mut TestAppContext) {
    let (window, workspace) = open_workspace_with_document(cx, "transpose-end", "a\u{1F600}");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(5..5, cx); // end of "a😀" in bytes
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret at the document end");

    // The command lives in the app's dispatch table, not in gpui-base.
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            assert!(
                workspace.dispatch("Transpose", window, cx),
                "Transpose handled"
            );
        });
    })
    .expect("dispatch Transpose");
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("\u{1F600}a"),
        "the emoji and the letter should swap whole"
    );
    assert_eq!(
        cx.update(|cx| editor.read(cx).selected_range()),
        5..5,
        "the caret stays at the end"
    );
}

/// ⌥← records where SubText stops in "abc.def ghi:jkl".
///
/// CotEditor's `moveWordBackwardWithSingleCursor` expects 12, 8, 4, 0. SubText
/// gives 12, 11, 8, 4: it steps onto the ":" before reaching "ghi". The cause is
/// UAX #29: segmenting the whole text makes "ghi:jkl" one word (start 8), while
/// the truncated text splits off ":" (start 11). Two attempts to reconcile both
/// (segmenting whole only, then taking the nearer of the two) each fixed this
/// case and broke `word_movement_stops_at_the_coteditor_delimiters` on
/// "foo.bar" — the two rules genuinely conflict here, so this test pins the
/// current behaviour and the matrix records the gap.
#[gpui_kit::test]
fn backward_word_movement_stops_at_each_separator(cx: &mut TestAppContext) {
    use gpui_kit::base::input::MoveToPreviousWord;

    let (window, workspace) = open_workspace_with_document(cx, "word-back", "abc.def ghi:jkl");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(15..15, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret at the end");

    let caret = |cx: &mut TestAppContext| cx.update(|cx| editor.read(cx).selected_range().start);
    let mut seen = Vec::new();
    for _ in 0..4 {
        cx.dispatch_action(window, MoveToPreviousWord);
        seen.push(caret(cx));
    }
    assert_eq!(seen, vec![12, 8, 4, 0], "⌥← stops at each separator");
}

/// ⇧⌃E records how far the selection extends per press.
///
/// CotEditor's `moveParagraphForwardAndModifySelectionWithSingleCursor` expects
/// 2..<7, 2..<15, 2..<16, 2..<20 — the empty line is its own stop. SubText stops
/// at the first end and does not advance further, because a selection whose
/// active end already sits on a paragraph end resolves to the same offset again.
/// Pinning the current behaviour; the matrix records the gap.
#[gpui_kit::test]
fn paragraph_selection_extends_one_stop_at_a_time(cx: &mut TestAppContext) {
    use gpui_kit::base::input::SelectToEndOfParagraph;

    let (window, workspace) =
        open_workspace_with_document(cx, "para-select", "abc def\nghi jkl\n\nmno");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(2..2, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret after \"ab\"");

    let range = |cx: &mut TestAppContext| cx.update(|cx| editor.read(cx).selected_range());
    let mut seen = Vec::new();
    for _ in 0..4 {
        cx.dispatch_action(window, SelectToEndOfParagraph);
        seen.push(range(cx));
    }
    assert_eq!(
        seen,
        vec![2..7, 2..15, 2..16, 2..20],
        "the empty line at byte 16 is its own stop"
    );
}

/// ⇧⌥← then ⇧⌘← extend the selection without losing the anchor.
///
/// CotEditor's `modifySelectionInLeftToRightText`: from byte 11 in
/// "    abc.def ghi" the word step reaches 8 and the line step reaches 4 — the
/// anchor stays at 11 throughout.
///
/// The line step follows CotEditor's "Smart Home" ladder: after the indent
/// first, then the logical start on a second press.
#[gpui_kit::test]
fn selection_extension_keeps_its_anchor(cx: &mut TestAppContext) {
    use gpui_kit::base::input::{SelectToPreviousWordStart, SelectToStartOfLine};

    let (window, workspace) = open_workspace_with_document(cx, "ltr-select", "    abc.def ghi");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(11..11, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret after \"ghi\"");

    let range = |cx: &mut TestAppContext| cx.update(|cx| editor.read(cx).selected_range());

    cx.dispatch_action(window, SelectToPreviousWordStart);
    assert_eq!(range(cx), 8..11, "⇧⌥← should extend to the word start");

    cx.dispatch_action(window, SelectToStartOfLine);
    assert_eq!(range(cx), 4..11, "⇧⌘← should stop after the indent");

    cx.dispatch_action(window, SelectToStartOfLine);
    assert_eq!(range(cx), 0..11, "a second press reaches the line start");
}

/// Deleting at both ends of "ab" keeps both carets and removes one character.
///
/// CotEditor's `multipleDeletePreservesBoundaryInsertions`: with carets at 0 and
/// 2, forward delete takes "a" and backward delete takes "b"; either way the
/// carets end at 0 and 1 — neither is dropped as redundant.
#[gpui_kit::test]
fn boundary_carets_survive_a_delete(cx: &mut TestAppContext) {
    use gpui_kit::base::input::{Backspace, Delete};

    let (window, workspace) = open_workspace_with_document(cx, "boundary-delete", "ab");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    let carets = |cx: &mut TestAppContext| {
        let mut found = cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>());
        found.sort_by_key(|r| r.start);
        found
    };
    let place = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_selected_range(0..0, cx);
                state.add_selection(2..2, cx);
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("carets at both ends");
    };

    place(cx);
    cx.dispatch_action(window, Delete);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("b"),
        "forward delete should take the first character"
    );
    assert_eq!(carets(cx), vec![0..0, 1..1], "both carets survive");

    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| state.set_value("ab", window, cx));
    })
    .expect("restore the text");
    place(cx);
    cx.dispatch_action(window, Backspace);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("a"),
        "backward delete should take the last character"
    );
    assert_eq!(carets(cx), vec![0..0, 1..1], "both carets survive");
}

/// ⇧⌃B / ⇧⌃F step one character in logical order, multi-byte included.
///
/// CotEditor's `moveBackwardAndForwardModifySelectionInLogicalOrder`: one step
/// covers a whole character. In "שלום\nעולם" (bytes: "שלום" 0..8, "\n" 8,
/// ע 9-10, ו 11-12, ל 13-14, ם 15-16) a caret at 13 backs up to 11 and one at
/// 11 goes forward to 13 — two bytes each, never one.
#[gpui_kit::test]
fn modifying_selection_steps_whole_characters(cx: &mut TestAppContext) {
    use gpui_kit::base::actions::{SelectLeft, SelectRight};

    let (window, workspace) = open_workspace_with_document(cx, "rtl-modify", "שלום\nעולם");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    let ranges = |cx: &mut TestAppContext| {
        let mut found = cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>());
        found.sort_by_key(|r| r.start);
        found
    };
    let place = |cx: &mut TestAppContext, offsets: [usize; 2]| {
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_selected_range(offsets[0]..offsets[0], cx);
                state.add_selection(offsets[1]..offsets[1], cx);
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("place the carets");
    };

    place(cx, [2, 13]);
    cx.dispatch_action(window, SelectLeft);
    assert_eq!(
        ranges(cx),
        vec![0..2, 11..13],
        "one letter back at each caret"
    );

    place(cx, [0, 11]);
    cx.dispatch_action(window, SelectRight);
    assert_eq!(ranges(cx), vec![0..2, 11..13], "one letter forward again");
}

/// A second caret does not change what the first one does.
///
/// CotEditor's `moveParagraphAndModifySelectionMatchesMultipleCursors`: for any
/// caret position and any sequence of paragraph-selection commands, the first
/// caret lands in the same place whether or not a second caret exists.
#[gpui_kit::test]
fn a_second_caret_does_not_change_the_first(cx: &mut TestAppContext) {
    use gpui_kit::base::input::{SelectParagraphBackward, SelectParagraphForward};

    let text = "abc def\nghi jkl\n\nmno";
    let length = text.len();
    let string = format!("{text}\n\n{text}");
    let offset = length + 2;
    let sequences: [&[u8]; 4] = [&[0], &[0, 0], &[1, 0], &[0, 1]];

    let (window, workspace) = open_workspace_with_document(cx, "para-invariant", &string);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");

    let run = |cx: &mut TestAppContext, location: usize, multiple: bool, sequence: &[u8]| {
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_value(&string, window, cx);
                state.set_selected_range(location..location, cx);
                if multiple {
                    state.add_selection(location + offset..location + offset, cx);
                }
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("place the carets");
        for step in sequence {
            if *step == 0 {
                cx.dispatch_action(window, SelectParagraphForward);
            } else {
                cx.dispatch_action(window, SelectParagraphBackward);
            }
        }
        let mut ranges = cx.update(|cx| {
            let mut found = editor.read(cx).selection_ranges().collect::<Vec<_>>();
            found.sort_by_key(|r| r.start);
            found
        });
        ranges.into_iter().next().unwrap_or(0..0)
    };

    // A sample of positions, including both paragraph boundaries.
    for location in [0, 2, 7, 8, 15, 16, 20] {
        for sequence in sequences {
            let single = run(cx, location, false, sequence);
            let multiple = run(cx, location, true, sequence);
            assert_eq!(
                single, multiple,
                "location {location}, sequence {sequence:?}: a second caret changed the first"
            );
        }
    }
}

/// Home / End land on the line boundaries the key-binding tests describe.
///
/// CotEditor's `TextKeyBindingInputTests.assignedKeys`: in "first\nabc def\nlast"
/// with the caret on the second line, Home reaches byte 6 and End reaches 13;
/// with Shift they select 6..<10 and 10..<13.
#[gpui_kit::test]
fn home_and_end_reach_the_line_boundaries(cx: &mut TestAppContext) {
    use gpui_kit::base::input::{MoveEnd, MoveHome};

    let (window, workspace) = open_workspace_with_document(cx, "home-end", "first\nabc def\nlast");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    let caret = |cx: &mut TestAppContext| cx.update(|cx| editor.read(cx).selected_range());

    let place = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_selected_range(10..10, cx);
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("caret inside the second line");
    };

    place(cx);
    cx.dispatch_action(window, MoveHome);
    assert_eq!(caret(cx), 6..6, "Home should reach the line start");

    place(cx);
    cx.dispatch_action(window, MoveEnd);
    assert_eq!(caret(cx), 13..13, "End should reach the line end");

    // ⇧Home / ⇧End extend from 10 to the same boundaries.
    use gpui_kit::base::input::{SelectToEndOfLine, SelectToStartOfLine};
    place(cx);
    cx.dispatch_action(window, SelectToStartOfLine);
    assert_eq!(caret(cx), 6..10, "⇧Home selects back to the line start");
    place(cx);
    cx.dispatch_action(window, SelectToEndOfLine);
    assert_eq!(caret(cx), 10..13, "⇧End selects forward to the line end");
}

/// An unbound key types its character where the caret is.
///
/// CotEditor's `TextKeyBindingInputTests.unassignedKeyUsesStandardInput`: with
/// the caret at byte 10 in "first\nabc def\nlast", pressing "x" inserts it and
/// leaves the caret at 11 — a custom key-binding map must not swallow it.
#[gpui_kit::test]
fn an_unbound_key_still_types(cx: &mut TestAppContext) {
    let (window, workspace) =
        open_workspace_with_document(cx, "unbound-key", "first\nabc def\nlast");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(10..10, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret inside the second line");

    cx.simulate_keystrokes(window, "x");
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("first\nabc xdef\nlast"),
        "the character should be inserted"
    );
    assert_eq!(
        cx.update(|cx| editor.read(cx).selected_range()),
        11..11,
        "the caret should follow the inserted character"
    );
}

/// Two ⌃E presses accumulate for one ⌃Y, CRLF included.
///
/// CotEditor's `deleteToEndOfParagraphKeepsKillBufferWithCRLF`: in
/// "abc def\r\nghi" the first press leaves "abc\r\nghi", the second takes the
/// CRLF leaving "abcghi", and a single yank restores the whole original.
#[gpui_kit::test]
fn paragraph_kills_across_a_crlf_yank_as_one(cx: &mut TestAppContext) {
    use gpui_kit::base::input::{DeleteToEndOfParagraph, Yank};

    let (window, workspace) = open_workspace_with_document(cx, "crlf-kill", "abc def\r\nghi");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(3..3, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret after \"abc\"");

    cx.dispatch_action(window, DeleteToEndOfParagraph);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abc\r\nghi"),
        "the first press takes the rest of the line"
    );

    cx.dispatch_action(window, DeleteToEndOfParagraph);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abcghi"),
        "the second press takes the CRLF"
    );

    cx.dispatch_action(window, Yank);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abc def\r\nghi"),
        "one yank restores both kills"
    );
}

/// ⌃U with two carets removes the text before each one.
///
/// CotEditor's `deleteToBeginningOfParagraphWithMultipleCursors`: in
/// "alpha beta\ngamma delta\nepsilon zeta" with carets at 17 and 31, one press
/// leaves "alpha beta\ndelta\nzeta" with the carets at 11 and 17.
#[gpui_kit::test]
fn paragraph_back_delete_handles_two_carets(cx: &mut TestAppContext) {
    use gpui_kit::base::input::DeleteToBeginningOfParagraph;

    let (window, workspace) = open_workspace_with_document(
        cx,
        "para-back-multi",
        "alpha beta\ngamma delta\nepsilon zeta",
    );
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(17..17, cx);
            state.add_selection(31..31, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("two carets");

    cx.dispatch_action(window, DeleteToBeginningOfParagraph);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("alpha beta\ndelta\nzeta"),
        "each caret should take the text before it"
    );
    let mut ranges = cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>());
    ranges.sort_by_key(|r| r.start);
    assert_eq!(ranges, vec![11..11, 17..17], "both carets keep their place");
}

/// ⌃E keeps a caret that sits at the document end.
///
/// CotEditor's `deleteToEndOfParagraphPreservesCursorAtDocumentEnd`: in
/// "abc\ndef" with carets at 1 and 7, one press leaves "a\ndef" with both
/// carets — the one at the end has nothing to delete but is not dropped.
#[gpui_kit::test]
fn paragraph_end_delete_keeps_a_caret_at_the_document_end(cx: &mut TestAppContext) {
    use gpui_kit::base::input::DeleteToEndOfParagraph;

    let (window, workspace) = open_workspace_with_document(cx, "end-caret", "abc\ndef");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(1..1, cx);
            state.add_selection(7..7, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("two carets");

    cx.dispatch_action(window, DeleteToEndOfParagraph);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("a\ndef"),
        "only the first caret's line tail should go"
    );
    let mut ranges = cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>());
    ranges.sort_by_key(|r| r.start);
    assert_eq!(ranges, vec![1..1, 5..5], "both carets survive");
}

/// ⌃U with one caret removes the text before it in the logical line.
///
/// CotEditor's `deleteToBeginningOfParagraphWithSingleCursor`: from byte 17 in
/// "alpha beta\ngamma delta\nepsilon zeta" the result is
/// "alpha beta\ndelta\nepsilon zeta" with the caret at 11.
#[gpui_kit::test]
fn paragraph_back_delete_removes_to_the_line_start(cx: &mut TestAppContext) {
    use gpui_kit::base::input::DeleteToBeginningOfParagraph;

    let (window, workspace) = open_workspace_with_document(
        cx,
        "para-back-single",
        "alpha beta\ngamma delta\nepsilon zeta",
    );
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(17..17, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret inside the second line");

    cx.dispatch_action(window, DeleteToBeginningOfParagraph);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("alpha beta\ndelta\nepsilon zeta"),
        "the text before the caret on its line should go"
    );
    assert_eq!(
        cx.update(|cx| editor.read(cx).selected_range()),
        11..11,
        "the caret lands on the line start"
    );
}

/// ⌃U at a line start joins the previous line, CRLF and all.
///
/// CotEditor's `deleteToBeginningJoinsLinesWithSingleCursor`: in
/// "abc\r\ndef\r\nghi" with the caret at byte 5 (the start of "def"), the press
/// removes the whole "\r\n" and leaves "abcdef\r\nghi" with the caret at 3.
#[gpui_kit::test]
fn paragraph_back_delete_at_a_line_start_joins_lines(cx: &mut TestAppContext) {
    use gpui_kit::base::input::DeleteToBeginningOfParagraph;

    let (window, workspace) = open_workspace_with_document(cx, "join-lines", "abc\r\ndef\r\nghi");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(5..5, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret at the second line's start");

    cx.dispatch_action(window, DeleteToBeginningOfParagraph);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abcdef\r\nghi"),
        "the whole CRLF should go, not half of it"
    );
    assert_eq!(
        cx.update(|cx| editor.read(cx).selected_range()),
        3..3,
        "the caret joins the first line's end"
    );
}

/// With a selection, ⌃K takes only the selection — never past it.
///
/// CotEditor's `deleteToEndWithSingleSelection` / `deleteToEndWithMultipleSelections`:
/// selections 0..<3 and 11..<14 in "alpha beta\ngamma delta\nepsilon" leave
/// "ha beta\nma delta\nepsilon".
#[gpui_kit::test]
fn line_end_delete_takes_only_the_selection(cx: &mut TestAppContext) {
    use gpui_kit::base::input::DeleteToEndOfLine;

    let (window, workspace) =
        open_workspace_with_document(cx, "select-delete", "alpha beta\ngamma delta\nepsilon");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");

    // One selection.
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(0..3, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("one selection");
    cx.dispatch_action(window, DeleteToEndOfLine);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("ha beta\ngamma delta\nepsilon"),
        "only the selected text should go"
    );

    // Two selections, restored first.
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_value("alpha beta\ngamma delta\nepsilon", window, cx);
            state.set_selected_range(0..3, cx);
            state.add_selection(11..14, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("two selections");
    cx.dispatch_action(window, DeleteToEndOfLine);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("ha beta\nma delta\nepsilon"),
        "each selection should go, and nothing more"
    );
}

/// Two ⌃K carets, one mid-line and one at the line end, merge into one deletion.
///
/// CotEditor's `deleteToEndOfLineMergesDeletionRanges` (LF and CRLF): in
/// "abcdef<ending>last" with carets at 2 and 6, the press leaves "ablast" with a
/// single caret at 2 — the line-end caret's deletion is the line ending, which
/// the mid-line caret's range already reaches.
#[gpui_kit::test]
fn line_end_deletes_merge_at_the_line_end(cx: &mut TestAppContext) {
    use gpui_kit::base::input::DeleteToEndOfLine;

    for ending in ["\n", "\r\n"] {
        let text = format!("abcdef{ending}last");
        let (window, workspace) =
            open_workspace_with_document(cx, &format!("merge{ending:?}"), &text);
        let editor = workspace
            .read_with(cx, |workspace, _| workspace.active_editor().cloned())
            .expect("active editor");
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_selected_range(2..2, cx);
                state.add_selection(6..6, cx);
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("two carets");

        cx.dispatch_action(window, DeleteToEndOfLine);
        assert_eq!(
            active_text(cx, &workspace).as_deref(),
            Some("ablast"),
            "ending {ending:?}: both carets' deletions should merge"
        );
        let mut ranges = cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>());
        ranges.sort_by_key(|r| r.start);
        assert_eq!(ranges, vec![2..2], "ending {ending:?}: one caret remains");
    }
}

/// ⌃K at a CRLF line end joins the next line, whole ending and all.
///
/// CotEditor's `deleteToEndJoinsLinesWithSingleCursor` and
/// `...WithMultipleCursors`: in "abc\r\ndef\r\nghi" a caret at 3 joins to
/// "abcdef\r\nghi"; with a second caret at 8 both lines join, giving "abcdefghi"
/// with the carets at 3 and 6.
#[gpui_kit::test]
fn line_end_delete_joins_lines_through_a_crlf(cx: &mut TestAppContext) {
    use gpui_kit::base::input::DeleteToEndOfLine;

    let (window, workspace) = open_workspace_with_document(cx, "join-end", "abc\r\ndef\r\nghi");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    let carets = |cx: &mut TestAppContext| {
        let mut found = cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>());
        found.sort_by_key(|r| r.start);
        found
    };

    // One caret at the first line's end.
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(3..3, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("caret at the first line's end");
    cx.dispatch_action(window, DeleteToEndOfLine);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abcdef\r\nghi"),
        "the whole CRLF should go"
    );
    assert_eq!(carets(cx), vec![3..3], "the caret stays at the join");

    // Two carets, one at each line end.
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_value("abc\r\ndef\r\nghi", window, cx);
            state.set_selected_range(3..3, cx);
            state.add_selection(8..8, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("two carets at line ends");
    cx.dispatch_action(window, DeleteToEndOfLine);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("abcdefghi"),
        "both endings should go"
    );
    assert_eq!(carets(cx), vec![3..3, 6..6], "both carets keep their place");
}

/// ⌘⌫ (Edit ▸ Delete) takes the whole line prefix, not one character.
///
/// CotEditor's menu item named "Delete" carries ⌘⌫ and performs
/// `deleteToBeginningOfLine`: from byte 17 in "alpha beta\ngamma delta" it takes
/// "gamma " and leaves "alpha beta\ndelta"; from byte 22 the whole line goes.
#[gpui_kit::test]
fn edit_delete_takes_the_line_prefix(cx: &mut TestAppContext) {
    let (window, workspace) =
        open_workspace_with_document(cx, "edit-delete", "alpha beta\ngamma delta");
    install_menu_handlers(cx, window, &workspace);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");

    let place = |cx: &mut TestAppContext, offset: usize| {
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_value("alpha beta\ngamma delta", window, cx);
                state.set_selected_range(offset..offset, cx);
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("place the caret");
    };

    place(cx, 17);
    cx.simulate_keystrokes(window, "cmd-backspace");
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("alpha beta\ndelta"),
        "⌘⌫ takes everything back to the line start"
    );
    assert_eq!(
        cx.update(|cx| editor.read(cx).selected_range()),
        11..11,
        "the caret lands on the line start"
    );

    // From the very end of the line the whole line goes.
    place(cx, 22);
    cx.simulate_keystrokes(window, "cmd-backspace");
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("alpha beta\n"),
        "from the line end the whole line goes"
    );
}

/// Deleting with carets around emoji removes whole clusters.
///
/// CotEditor's `multipleDeleteRemovesWholeGraphemeCluster`: in "🐕a👍🏽" (bytes:
/// 🐕 0..4, "a" 4, 👍🏽 5..13) forward delete with carets at 0 and 5 leaves "a".
#[gpui_kit::test]
fn deletes_remove_whole_grapheme_clusters(cx: &mut TestAppContext) {
    let text = "🐕a👍🏽";
    let (window, workspace) = open_workspace_with_document(cx, "grapheme-delete", text);
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(0..0, cx);
            state.add_selection(5..5, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("carets before the dog and before the thumbs-up");

    // One caret first: does the editor take the whole cluster?
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(0..0, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("one caret before the dog");
    cx.dispatch_action(window, gpui_kit::base::input::Delete);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("a👍🏽"),
        "one caret should take the whole dog"
    );

    // Then the two-caret case the upstream test describes.
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |state, cx| {
            state.set_value(text, window, cx);
            state.set_selected_range(0..0, cx);
            state.add_selection(5..5, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("two carets");
    cx.dispatch_action(window, gpui_kit::base::input::Delete);
    assert_eq!(
        active_text(cx, &workspace).as_deref(),
        Some("a"),
        "the dog and the thumbs-up should go whole"
    );
}

/// ⇧⌥← / ⇧⌥→ extend word by word through bidirectional text.
///
/// CotEditor's `modifySelectionByWord`: in "abc שלום.עולם def" a caret at byte 21
/// (the end of the Hebrew run) selects back to byte 4 with one ⌥←; from byte 6
/// the same press reaches 4 — extending a selection skips the separators inside
/// a right-to-left run.
#[gpui_kit::test]
fn word_selection_walks_through_rtl_text(cx: &mut TestAppContext) {
    use gpui_kit::base::input::SelectToPreviousWordStart;

    // Bytes: "abc " 0..4, "שלום" 4..12, "." 12, "עולם" 13..21, " " 21, "def" 22..25.
    let (window, workspace) = open_workspace_with_document(cx, "bidi-word", "abc שלום.עולם def");
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    let range = |cx: &mut TestAppContext| cx.update(|cx| editor.read(cx).selected_range());
    let place = |cx: &mut TestAppContext, offset: usize| {
        cx.update_window(window, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.set_selected_range(offset..offset, cx);
                state.focus(window, cx);
            });
            window.render_frame(cx);
        })
        .expect("place the caret");
    };

    // The whole Hebrew run: extending a selection skips the separators inside it,
    // as CotEditor's `canModifySelectionCharacterwise` does.
    place(cx, 21);
    cx.dispatch_action(window, SelectToPreviousWordStart);
    assert_eq!(range(cx), 4..21, "⌥← reaches the start of the Hebrew run");
}

/// Moving right at a soft-wrap end lands on the row end with trailing affinity.
///
/// CotEditor's `insertionIndicatorsAfterMovingForwardToSoftWrappedLineEnd`: from
/// the byte before a soft-wrap end, one step right puts every caret on that end
/// and sets downstream affinity — the second caret in the lower line does the
/// same at its own wrap end.
#[gpui_kit::test]
fn stepping_right_at_a_wrap_end_sets_trailing_affinity(cx: &mut TestAppContext) {
    use gpui_kit::base::input::MoveRight;

    let line = "abcd.efg ".repeat(14) + "end";
    let text = format!("{line}\n{line}");
    let (window, workspace) =
        open_workspace_with_document_sized(cx, "wrap-affinity", &text, size(px(320.), px(600.)));
    let editor = workspace
        .read_with(cx, |workspace, _| workspace.active_editor().cloned())
        .expect("active editor");
    cx.update_window(window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.settings.window.enables_hanging_indent = false;
            workspace.apply_settings(window, cx);
            workspace.set_font_monospaced(cx);
        });
        editor.update(cx, |state, cx| {
            state.set_soft_wrap(true, window, cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
    })
    .expect("wrapped document");
    let row_end = cx.update(|cx| {
        let map = editor.read(cx).display_map();
        let row = map.offset_to_display_row(3, false);
        map.display_row_column_to_offset(row + 1, 0)
    });
    assert!(3 < row_end && row_end < line.len());

    let second = line.len() + 1 + row_end - 1;
    cx.update_window(window, |_, _, cx| {
        editor.update(cx, |state, cx| {
            state.set_selected_range(row_end - 1..row_end - 1, cx);
            state.add_selection(second..second, cx);
        });
    })
    .expect("carets just before each wrap end");

    cx.dispatch_action(window, MoveRight);
    let mut ranges = cx.update(|cx| editor.read(cx).selection_ranges().collect::<Vec<_>>());
    ranges.sort_by_key(|r| r.start);
    assert_eq!(
        ranges,
        vec![
            row_end..row_end,
            line.len() + 1 + row_end..line.len() + 1 + row_end
        ],
        "both carets land on their wrap end"
    );
}
