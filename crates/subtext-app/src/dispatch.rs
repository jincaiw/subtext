//! Turning menu and key-binding actions into behaviour.
//!
//! Every action declared in [`crate::actions`] lands here, reached through
//! [`crate::bridge`]. The command's name is the last segment of its action
//! path, which keeps this file readable next to `resources/menu.json` — the
//! table the menu bar itself is generated from.
//!
//! A command that is not implemented yet says so in the status bar rather than
//! doing nothing silently. An editor that swallows a keystroke is worse than
//! one that admits the gap: the user cannot tell a missing feature from a
//! broken one.

use gpui_kit::base::input as engine;
use gpui_kit::{Action, Context, Window};

use subtext_core::textops;

use crate::localization;
use crate::settings::{InspectorPane, SettingsPane, SidebarPane};
use crate::workspace::{ScrollKind, Workspace};

impl Workspace {
    /// Run a command the way the menu item that carries it would.
    ///
    /// The menu bar names most of its commands at compile time, and those are
    /// run by name — the vocabulary [`Workspace::dispatch`] speaks. The items it
    /// builds at runtime cannot be: a syntax, a theme, an encoding, a snippet and
    /// a script each carry the value they stand for in their action, so they are
    /// run through [`crate::bridge::perform`], which is the one place that knows
    /// both vocabularies.
    ///
    /// The Quick Actions bar is the caller. It holds the action a menu item
    /// carries and has to run it in the window it was opened from, which is why
    /// it comes here rather than dispatching the action: a global handler picks a
    /// workspace out of a registry, and that is not the same window when more
    /// than one is open.
    pub fn perform(&mut self, action: &dyn Action, window: &mut Window, cx: &mut Context<Self>) {
        if crate::bridge::perform(action, self, window, cx) {
            return;
        }
        self.dispatch(crate::bridge::name_of(action), window, cx);
    }

    /// Hand a command to the text engine's own action, as a keystroke would.
    ///
    /// `window.dispatch_action` resolves the focus when the deferred dispatch
    /// runs, not now, so this follows the keyboard focus wherever it has moved
    /// to — the document, a find field, a settings text box. That is the
    /// responder-chain behaviour the menu bar has upstream, and the reason the
    /// command cannot be run against `self.editor()` directly.
    fn send_to_text_engine(
        action: impl Action + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.dispatch_action(Box::new(action), cx);
    }

    /// Run the command named `name` (the last segment of the action's path).
    ///
    /// Returns `true` when the command was recognised. An unrecognised name is
    /// reported rather than ignored, so a typo in the generated table shows up
    /// as a message instead of as a dead menu item.
    pub fn dispatch(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        use textops::{CaseTransform, WidthTransform};

        match name {
            // ---- application ------------------------------------------
            "NoOp" => {}
            "ShowSettingsWindow" => self.toggle_settings(cx),
            "Terminate" => cx.quit(),
            "ShowAboutPanel" => self.show_about(cx),
            // Upstream's What's New panel is a page of the new features in this
            // version; the release notes for that same version are the same
            // text, so the page it links to is the honest equivalent.
            "ShowWhatsNew" => cx.open_url(RELEASES_URL),
            // Sparkle's item, which CotEditor's updater inserts into the
            // application menu. A manual check ignores the daily interval and
            // the automatic-check switch — asking for it is the consent — but
            // it does read the beta channel, which is a choice about *what* to
            // offer rather than *when* to look.
            "CheckForUpdates" => self.check_for_updates(false, cx),
            "ShowDonationWindow" => self.show_donation(cx),
            "Hide" => cx.hide(),
            "HideOtherApplications" => cx.hide_other_apps(),
            "UnhideAllApplications" => cx.unhide_other_apps(),

            // ---- files ------------------------------------------------
            // CotEditor's File ▸ New opens a document window of its own, and
            // New Window does the same after forcing manual tabbing. With no
            // system tab bar to force, both commands are the same here; *New
            // Tab* is the one that stays in this window.
            "NewDocument" | "NewDocumentAsWindow" => self.open_new_window(window, cx),
            "NewDocumentAsTab" => self.new_tab(window, cx),
            "OpenDocument" => self.open_dialog(window, cx),
            "ClearRecentDocuments" => self.clear_recent(cx),
            "PerformClose" => self.close_active(window, cx),
            "SaveDocument" => self.save(false, window, cx),
            "SaveDocumentAs" => self.save(true, window, cx),
            "RevertDocumentToSaved" => self.revert(window, cx),
            "ShowInFinder" => self.show_in_finder(cx),
            "CopyPath" => self.copy_path(cx),
            "ShareDocument" => self.share_document(cx),
            // CotEditor prints through AppKit's `NSPrintOperation` and lays the
            // pages out in a `PrintTextView`. GPUI exposes neither a print panel
            // nor a page-layout model, so `crate::printing` builds the AppKit
            // side itself: an off-screen text view in the editor's font, the
            // system's page geometry, and the system's print panel.
            "RunPageLayout" => self.page_setup(cx),
            "PrintDocument" => self.print_document(cx),

            // ---- editing ----------------------------------------------
            // The Find All result table owns Copy while it holds the keyboard
            // focus — upstream's `.copyable` puts the selected rows on the
            // pasteboard — and the editor keeps the text engine's behaviour
            // everywhere else.
            "Copy" if self.find_results_focused() => self.copy_find_results(cx),
            // The menu items carry this crate's actions, while the editor
            // listens for the text engine's own — a menu command that arrived
            // here is one the engine has not seen, and saying "handled by the
            // text engine" would leave Edit ▸ Undo doing nothing. Sending the
            // matching engine action back down the focus path is what makes
            // the menu run the same code a keystroke does, and it lands in a
            // focused text field as readily as in the document.
            "Undo" => Self::send_to_text_engine(engine::Undo, window, cx),
            "Redo" => Self::send_to_text_engine(engine::Redo, window, cx),
            "Cut" => Self::send_to_text_engine(engine::Cut, window, cx),
            "Copy" => Self::send_to_text_engine(engine::Copy, window, cx),
            "Paste" => Self::send_to_text_engine(engine::Paste, window, cx),
            "SelectAll" => Self::send_to_text_engine(engine::SelectAll, window, cx),
            // Paste as plain text: the engine's paste already inserts the
            // clipboard's string, so the only thing to drop is the metadata
            // a rich paste would read — which SubText never reads either.
            "PasteAsIs" => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.insert_text(&text, window, cx);
                }
            }
            // The one clipboard command the text engine cannot do: it needs the
            // syntax colours, which the engine does not know about.
            "CopyWithStyle" => self.copy_as_rich_text(cx),
            // The menu's own ⌘⌫, which AppKit's text view does not bind: it
            // deletes backwards, exactly as `delete:` does upstream.
            "Delete" => self.delete_backward(window, cx),
            "MoveToBeginningOfPreviousParagraph" => self.move_to_previous_paragraph(window, cx),
            "MoveToEndOfNextParagraph" => self.move_to_next_paragraph_end(window, cx),
            "SelectWord" => self.select_word(cx),
            "SelectParagraph" => self.select_line(cx),
            "SelectEnclosingSymbols" => self.select_enclosing_symbols(cx),
            "SplitSelectionByLines" => self.split_selection_by_lines(cx),
            "InputBackSlash" => self.insert_text("\\", window, cx),
            "InputYenMark" => self.insert_text("¥", window, cx),
            // CotEditor's version asks TextKit for the visual row above or
            // below and adds an insertion point at the same glyph column.
            // SubText has no public visual-row API, so the walk is over
            // logical lines and character columns (§22.54).
            "SelectColumnUp" => self.select_column(true, cx),
            "SelectColumnDown" => self.select_column(false, cx),
            "ShowColumnEditor" => self.column_editor_dialog(window, cx),
            "Complete" => self.complete(window, cx),
            "ShowUnicodeInputPanel" => self.show_unicode_input(window, cx),

            // ---- spelling and substitutions ---------------------------
            "CheckSpelling" => self.check_spelling(cx),
            "ToggleContinuousSpellChecking" => self.toggle_continuous_spell_checking(cx),
            "ShowGuessPanel" => self.show_guess_panel(window, cx),
            // The four *Substitutions* switches are `NSTextView` flags in AppKit;
            // GPUI's editor has the same four, so these flip the mode option and
            // push it into every pane.
            "ToggleAutomaticQuoteSubstitution" => self.toggle_substitution(
                crate::workspace::SubstitutionToggle::SmartQuotes,
                window,
                cx,
            ),
            "ToggleAutomaticDashSubstitution" => self.toggle_substitution(
                crate::workspace::SubstitutionToggle::SmartDashes,
                window,
                cx,
            ),
            "ToggleAutomaticTextReplacement" => self.toggle_substitution(
                crate::workspace::SubstitutionToggle::TextReplacement,
                window,
                cx,
            ),
            "ToggleSmartInsertDelete" => self.toggle_substitution(
                crate::workspace::SubstitutionToggle::SmartInsertDelete,
                window,
                cx,
            ),
            // AppKit's *Show Substitutions* opens `NSTextView`'s own substitutions
            // panel, which GPUI has no equivalent of — but the panel only holds
            // the four switches, and this project's Edit settings pane holds the
            // same four for the same mode options. Opening that pane is the same
            // function through a different surface.
            "OrderFrontSubstitutionsPanel" => {
                self.show_settings_pane(crate::settings::SettingsPane::Edit, cx)
            }
            // The switch itself is a mode option; the correction runs from the
            // change notification (see `correct_spelling_automatically`).
            "ToggleAutomaticSpellingCorrection" => self.toggle_substitution(
                crate::workspace::SubstitutionToggle::AutomaticSpellingCorrection,
                window,
                cx,
            ),
            "ToggleGrammarChecking" => self.notice(
                localization::t(
                    "Grammar checking needs a grammar panel, which GPUI's text system does not provide",
                ),
                cx,
            ),
            "StartSpeaking" => self.start_speaking(cx),
            "StopSpeaking" => self.stop_speaking(cx),
            "StraightenQuotesInSelection" => self.straighten_quotes(window, cx),
            "ReplaceQuotesInSelection" => self.replace_quotes(window, cx),
            "ReplaceDashesInSelection" => self.replace_dashes(window, cx),
            "ReplaceTextInSelection" => self.replace_text(window, cx),

            // ---- format ------------------------------------------------
            "RecolorAll" => {
                self.rehighlight(cx);
                self.notice(localization::t("Syntax analysis reset"), cx)
            }
            // Upstream's `showEncodingsListEditor`: the settings window's Format
            // pane, and then the encoding list editor over it. The list is what
            // the Encoding menu is built from and what detection works through,
            // so the menu bar is rebuilt by the dialog's OK rather than here.
            "CustomizeEncodings" => self.show_encoding_list_editor(cx),
            "OpenScriptsFolder" => self.open_scripts_folder(cx),
            "MakeFontStandard" => self.set_font_standard(cx),
            "MakeFontMonospaced" => self.set_font_monospaced(cx),
            // Upstream's result view receives the standard Text Size commands
            // through `.onCommand` while it holds the focus, ahead of the text
            // view; the same three commands sit on its context menu.
            "BiggerFont" if self.find_results_focused() => {
                self.step_find_result_font_size(true, cx)
            }
            "SmallerFont" if self.find_results_focused() => {
                self.step_find_result_font_size(false, cx)
            }
            "ResetFont" if self.find_results_focused() => self.reset_find_result_font_size(cx),
            "BiggerFont" => self.scale_font(1.1, cx),
            "SmallerFont" => self.scale_font(1.0 / 1.1, cx),
            "ResetFont" => self.reset_font(cx),
            // AppKit's *Show Fonts* opens `NSFontManager`'s font panel, which GPUI
            // has no equivalent of. The panel's job is to choose a family and a
            // size, and this project's Appearance settings pane does exactly that
            // — the same two fields the panel would write — so this opens it.
            "OrderFrontFontPanel" => {
                self.show_settings_pane(crate::settings::SettingsPane::Appearance, cx)
            }
            "ToggleAntialias" => self.toggle_antialias(cx),
            "ToggleLigatures" => self.toggle_ligatures(cx),
            "ChangeTabWidth" | "CustomizeTabWidth" => self.cycle_tab_width(cx),
            "ToggleAutoTabExpand" => self.toggle_auto_expand_tabs(cx),
            "ToggleInvisibleChars" => self.update_editor_options(window, cx, |options| {
                options.show_invisibles = !options.show_invisibles
            }),
            "ToggleIndentGuides" => self.update_editor_options(window, cx, |options| {
                options.show_indent_guides = !options.show_indent_guides
            }),
            "TogglePageGuide" => self.update_editor_options(window, cx, |options| {
                options.show_page_guide = !options.show_page_guide
            }),
            "ToggleLineWrap" => self.update_editor_options(window, cx, |options| {
                options.wrap_lines = !options.wrap_lines
            }),
            "ToggleEditable" => self.toggle_editable(window, cx),
            // CotEditor sets `NSTextView.baseWritingDirection`. gpui-base carries
            // the same idea as `BaseWritingDirection` (added in the fork for this
            // project), so the direction is a real setting rather than a notice.
            "MakeWritingDirectionLeftToRight" => {
                self.set_writing_direction(crate::settings::WritingDirection::LeftToRight, cx)
            }
            "MakeWritingDirectionRightToLeft" => {
                self.set_writing_direction(crate::settings::WritingDirection::RightToLeft, cx)
            }
            // Vertical layout is still out of reach: the editor shapes text
            // horizontally and has no vertical orientation to switch to.
            // Upstream's *Horizontal* clears a flag, so the answer here is that the
            // text already is horizontal: nothing to do, and nothing to apologise
            // for. Only the vertical request is out of reach — GPUI's text engine
            // shapes and draws horizontally, with no orientation to switch.
            "MakeLayoutOrientationHorizontal" => {
                self.set_status(localization::t("Text is laid out horizontally"), cx)
            }
            "MakeLayoutOrientationVertical" => self.notice(
                localization::t("GPUI's text engine cannot lay out vertical text"),
                cx,
            ),

            // ---- view --------------------------------------------------
            "ToggleTabBar" => {
                self.update_window_options(cx, |window| window.show_tab_bar = !window.show_tab_bar)
            }
            "ToggleToolbarShown" => {
                self.update_window_options(cx, |window| window.show_toolbar = !window.show_toolbar)
            }
            "RunToolbarCustomizationPalette" => self.customize_toolbar(window, cx),
            "ShowQuickActions" => self.show_quick_actions(window, cx),
            "ShowFileBrowser" => self.show_sidebar(SidebarPane::FileBrowser, cx),
            "ShowFolderFinder" => self.show_sidebar(SidebarPane::FolderFind, cx),
            "ToggleSidebar" => {
                self.update_window_options(cx, |window| window.show_sidebar = !window.show_sidebar)
            }
            "ToggleInspector" => self
                .update_window_options(cx, |window| window.show_inspector = !window.show_inspector),
            "ShowDocumentInspector" => self.show_inspector(InspectorPane::Document, cx),
            "ShowOutlineInspector" => self.show_inspector(InspectorPane::Outline, cx),
            "ShowWarningsInspector" => self.show_inspector(InspectorPane::Warnings, cx),
            "ToggleNavigationBar" => self.update_window_options(cx, |window| {
                window.show_navigation_bar = !window.show_navigation_bar
            }),
            "ToggleLineNumber" => self.update_editor_options(window, cx, |options| {
                options.show_line_numbers = !options.show_line_numbers
            }),
            "ToggleStatusBar" => self.update_window_options(cx, |window| {
                window.show_status_bar = !window.show_status_bar
            }),
            "FocusNextEditor" => self.focus_next_editor(true, window, cx),
            "FocusPreviousEditor" => self.focus_next_editor(false, window, cx),
            "OpenSplitTextView" => self.open_split_editor(window, cx),
            "CloseSplitTextView" => self.close_split_editor(window, cx),
            "ToggleSplitOrientation" => self.toggle_split_orientation(cx),
            "ToggleFullScreen" => window.toggle_fullscreen(),
            "ToggleKeepOnTop" => {
                self.update_window_options(cx, |window| window.keep_on_top = !window.keep_on_top)
            }

            // ---- text --------------------------------------------------
            "ToggleComment" => {
                let options = self.comment_options();
                self.text_op(window, cx, move |text, selection, delimiters| {
                    textops::toggle_comment_with(text, selection, delimiters, options)
                })
            }
            "InlineCommentOut" => {
                let options = self.comment_options();
                self.text_op(window, cx, move |text, selection, delimiters| {
                    let inline = textops::CommentDelimiters {
                        inline: delimiters.inline.clone(),
                        block: None,
                    };
                    textops::toggle_comment_with(text, selection, &inline, options)
                })
            }
            "BlockCommentOut" => {
                let options = self.comment_options();
                self.text_op(window, cx, move |text, selection, delimiters| {
                    let block = textops::CommentDelimiters {
                        inline: None,
                        block: delimiters.block.clone(),
                    };
                    textops::toggle_comment_with(text, selection, &block, options)
                })
            }
            "Uncomment" => {
                let options = self.comment_options();
                self.text_op(window, cx, move |text, selection, delimiters| {
                    // Uncomment is Toggle Comment applied to already-commented
                    // lines, which is exactly what the toggle does.
                    textops::toggle_comment_with(text, selection, delimiters, options)
                })
            }
            "ShiftRight" => {
                let indent = self.indent_unit_for_active();
                self.text_op(window, cx, move |text, selection, _| {
                    textops::shift_right(text, selection, &indent)
                })
            }
            "ShiftLeft" => {
                let indent = self.indent_unit_for_active();
                self.text_op(window, cx, move |text, selection, _| {
                    textops::shift_left(text, selection, &indent)
                })
            }
            "ConvertIndentationToSpaces" => {
                let width = self.settings.tab_width;
                self.text_op(window, cx, move |text, selection, _| {
                    textops::convert_indentation_to_spaces(text, selection, width)
                })
            }
            "ConvertIndentationToTabs" => {
                let width = self.settings.tab_width;
                self.text_op(window, cx, move |text, selection, _| {
                    textops::convert_indentation_to_tabs(text, selection, width)
                })
            }
            "SurroundSelectionWithSingleQuotes" => self.surround(window, cx, "'", "'"),
            "SurroundSelectionWithDoubleQuotes" => self.surround(window, cx, "\"", "\""),
            "SurroundSelectionWithParentheses" => self.surround(window, cx, "(", ")"),
            "SurroundSelectionWithBraces" => self.surround(window, cx, "{", "}"),
            "SurroundSelectionWithSquareBrackets" => self.surround(window, cx, "[", "]"),
            "SurroundSelection" => self.surround_sheet(window, cx),
            "TrimTrailingWhitespace" => self.text_op(window, cx, |text, selection, _| {
                textops::trim_trailing_whitespace(text, selection)
            }),
            "MoveLineUp" => self.text_op(window, cx, |text, selection, _| {
                textops::move_lines(text, selection, true)
            }),
            "MoveLineDown" => self.text_op(window, cx, |text, selection, _| {
                textops::move_lines(text, selection, false)
            }),
            "SortLinesAscending" => self.text_op(window, cx, |text, selection, _| {
                textops::sort_lines(
                    text,
                    selection,
                    &textops::SortKey::EntireLine,
                    &textops::SortOptions::whole_line(),
                )
            }),
            "PatternSort" => self.pattern_sort_dialog(window, cx),
            "ReverseLines" => self.text_op(window, cx, |text, selection, _| {
                textops::reverse_lines(text, selection)
            }),
            "ShuffleLines" => self.text_op(window, cx, |text, selection, _| {
                textops::shuffle_lines(text, selection, pseudo_random)
            }),
            "DeleteDuplicateLine" => self.text_op(window, cx, |text, selection, _| {
                textops::delete_duplicate_lines(text, selection, false)
            }),
            "DuplicateLine" => self.text_op(window, cx, |text, selection, _| {
                textops::duplicate_lines(text, selection)
            }),
            "DeleteLine" => self.text_op(window, cx, |text, selection, _| {
                textops::delete_lines(text, selection)
            }),
            "ScrollLineUp" => self.scroll_editor(ScrollKind::LineUp, cx),
            "ScrollLineDown" => self.scroll_editor(ScrollKind::LineDown, cx),
            "ScrollPageUp" => self.scroll_editor(ScrollKind::PageUp, cx),
            "ScrollPageDown" => self.scroll_editor(ScrollKind::PageDown, cx),
            "ScrollToBeginningOfDocument" => self.scroll_editor(ScrollKind::ToBeginning, cx),
            "ScrollToEndOfDocument" => self.scroll_editor(ScrollKind::ToEnd, cx),
            "Transpose" => self.text_op(window, cx, |text, selection, _| {
                textops::transpose(text, selection)
            }),
            "JoinLines" => self.text_op(window, cx, |text, selection, _| {
                textops::join_lines(text, selection)
            }),
            "UppercaseWord" => self.text_op(window, cx, |text, selection, _| {
                textops::transform_case(text, selection, CaseTransform::Upper)
            }),
            "LowercaseWord" => self.text_op(window, cx, |text, selection, _| {
                textops::transform_case(text, selection, CaseTransform::Lower)
            }),
            "CapitalizeWord" => self.text_op(window, cx, |text, selection, _| {
                textops::transform_case(text, selection, CaseTransform::Capitalize)
            }),
            "ExchangeFullwidth" => self.text_op(window, cx, |text, selection, _| {
                textops::transform_width(text, selection, WidthTransform::Full)
            }),
            "ExchangeHalfwidth" => self.text_op(window, cx, |text, selection, _| {
                textops::transform_width(text, selection, WidthTransform::Half)
            }),
            "ExchangeFullwidthRoman" => self.text_op(window, cx, |text, selection, _| {
                textops::transform_width(text, selection, WidthTransform::FullAlphanumeric)
            }),
            "ExchangeHalfwidthRoman" => self.text_op(window, cx, |text, selection, _| {
                textops::transform_width(text, selection, WidthTransform::HalfAlphanumeric)
            }),
            "EncodeUrl" => self.text_op(window, cx, |text, selection, _| {
                textops::url_encode(text, selection)
            }),
            "DecodeUrl" => self.text_op(window, cx, |text, selection, _| {
                textops::url_decode(text, selection)
            }),
            "ShowSelectionInfo" => self.inspect_selection(cx),
            "ToggleAdvancedCounter" => self.advanced_counter(window, cx),
            "EditColorCode" => self.color_code_dialog(window, cx),
            "ShowSnippetEditor" => self.show_settings_pane(SettingsPane::Snippets, cx),

            // ---- find --------------------------------------------------
            "PerformTextFinderAction" => self.show_find(false, window, cx),
            "ShowReplaceInterface" => self.show_find(true, window, cx),
            "FindNext" => self.find_step(true, cx),
            "FindPrevious" => self.find_step(false, cx),
            "FindAll" | "SelectAllFindMatches" => self.find_all(cx),
            "UseSelectionForFind" => self.use_selection_for_find(window, cx),
            "UseSelectionForReplace" => self.use_selection_for_replace(window, cx),
            "CenterSelectionInVisibleArea" => self.center_selection(cx),
            "ReplaceAndFindNext" => self.replace_and_find_next(window, cx),
            "ReplaceAll" => self.replace_all(window, cx),
            "ShowMultipleReplace" => self.multiple_replace_dialog(window, cx),
            "HighlightAll" => self.highlight_all(cx),
            "RemoveHighlights" => self.clear_highlights(cx),
            "OpenOutlineMenu" => self.show_inspector(InspectorPane::Outline, cx),
            "SelectPrevItemOfOutlineMenu" => self.select_previous_outline_item(cx),
            "SelectNextItemOfOutlineMenu" => self.select_next_outline_item(cx),
            "GotoLocation" => self.goto_dialog(window, cx),

            // ---- window ------------------------------------------------
            "PerformMiniaturize" => window.minimize_window(),
            "PerformZoom" => window.zoom_window(),
            // AppKit's "Bring All to Front": activate this application, which
            // raises its windows together. GPUI keeps no z-order list to walk,
            // so activating is the part of it there is to do.
            "ArrangeInFront" => cx.activate(true),
            "ShowConsolePanel" => self.show_console(cx),
            // Upstream's `write to console` scripting command: a script prints a
            // line into the console and the reader sees it there. The text is not
            // carried by `dispatch`, so this opens the console and says so; the
            // argument path is what `apple_events` supplies once the event carries
            // one, and the two are joined in `dispatch_script_command`.
            "WriteToConsole" => self.show_console(cx),

            // ---- help --------------------------------------------------
            // Upstream's `openHelpAnchor:` opens a page of the help book by
            // anchor — the Help menu and Release Notes both point here. A plain
            // executable has no help book, so the same destination is the
            // documentation the project actually keeps, which is the `docs`
            // directory of the repository.
            "ShowHelp" | "OpenHelpAnchor" => cx.open_url(DOCS_URL),
            // Not a framework limitation: gpui runs `[NSApp run]`, so an Apple
            // event handler would be reached. What is missing is the dictionary
            // itself — upstream's `.sdef` declares 8 classes, 23 commands and 31
            // properties, and every one of those commands already has an
            // implementation here. Saying "GPUI cannot" would be the wrong reason.
            // Upstream opens the application bundle in Script Editor, which
            // shows its scripting dictionary (`SubText.sdef`, shipped since
            // 0.7.44). Open the sdef directly: a bundle path from `current_exe`
            // is unreliable when running outside a packaged app, and the sdef
            // is what the command actually wants to show.
            "OpenAppleScriptDictionary" => {
                match crate::resources::Resources::discover() {
                    Some(resources) => {
                        let sdef = resources.root.join("SubText.sdef");
                        if sdef.is_file() {
                            cx.open_url(&sdef.to_string_lossy());
                        } else {
                            self.notice(localization::t("The scripting dictionary is not installed"), cx);
                        }
                    }
                    None => self.notice(
                        localization::t("The scripting dictionary is not installed"),
                        cx,
                    ),
                }
            }
            "OpenWebSite" => cx.open_url(PROJECT_URL),
            "ReportBug" => cx.open_url(ISSUES_URL),
            // Not a link: upstream opens a *new untitled document* holding the
            // template with the environment filled in.
            "CreateBugReport" => self.create_bug_report(window, cx),

            other => {
                self.notice(localization::tf("{} is not implemented yet", &[&other]), cx);
                return false;
            }
        }
        true
    }
}

/// Where SubText lives.
///
/// Upstream's commands point at coteditor.com and its issue tracker. These are
/// the same four destinations for this project — the version, the system and
/// the report all belong to SubText, so a link to the upstream tracker would
/// send a SubText bug to the wrong place.
const PROJECT_URL: &str = "https://github.com/jincaiw/subtext";
const ISSUES_URL: &str = "https://github.com/jincaiw/subtext/issues";
const RELEASES_URL: &str = crate::update::RELEASES_URL;
pub(crate) const DOCS_URL: &str = "https://github.com/jincaiw/subtext/tree/main/docs";

/// A deterministic stand-in for a random source, so `Shuffle Lines` is
/// reproducible in tests and needs no `rand` dependency.
fn pseudo_random(bound: usize) -> usize {
    use std::cell::Cell;
    thread_local! {
        static STATE: Cell<u64> = const { Cell::new(0x9E3779B97F4A7C15) };
    }
    if bound == 0 {
        return 0;
    }
    STATE.with(|state| {
        let mut value = state.get();
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        state.set(value);
        (value % bound as u64) as usize
    })
}
