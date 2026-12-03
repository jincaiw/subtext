//! The **Find & Replace** panel — a window of its own.
//!
//! CotEditor's `FindPanelController` is an `NSPanel`: a floating utility window
//! titled *Find & Replace*, not a bar inside the document window. That is why
//! its content is a vertical split of three parts — the two fields, the result
//! list, and the buttons — with the result list collapsed until something is
//! found; a bar in the window's chrome has no room for any of that.
//!
//! # What this panel does not own
//!
//! Nothing. The query and the replacement are the *workspace's* `InputState`s
//! and the matches are its `FindState`, because every find command in the menu
//! works on them too and there must not be two answers to "what is being
//! searched for". The panel reads them through its weak handle and sends its
//! buttons back through the same door.
//!
//! # Why the buttons go through the document window
//!
//! A command that edits the buffer has to be deferred onto the window that owns
//! the editor: `Window::defer` schedules work on the window it was called on,
//! and this panel is a different window. The panel therefore asks the workspace
//! for the document window's handle and runs the command *there*, which is also
//! what makes the editor's own event cycle see the change.

use std::ops::Range;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _, DropdownButton},
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputState},
    menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem},
    popover::Popover,
    table::{Column, ColumnSort, DataTable, TableDelegate, TableState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, App, AppContext as _, Context, ElementId, Entity, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, TestSupportExt as _, WeakEntity,
    Window, div, hsla, px, rems,
};

use subtext_core::findresult::CELL_HEAD_OFFSET;
use subtext_core::truncate_head_with_ranges;

use crate::localization;
use crate::settings::FIND_HISTORY_LIMIT;
use crate::workspace::Workspace;

/// How tall the two text fields are.
///
/// Upstream's `.frame(minHeight: 44)` — 44 points, which is 2.75 rem at the
/// default root size.
const FIELD_HEIGHT: f32 = 2.75;

/// How wide the result table's line-number lane is, in points.
///
/// Upstream gives the `Line` column `width(ideal: 30, max: 64)` points — a
/// narrow lane rather than an equal share of the table. The DataTable's columns
/// are fixed-pixel, so the ideal is what ships: a width would only be widened
/// by hand here, and the upstream ideal is what the default layout shows.
const LINE_COLUMN_WIDTH: f32 = 30.;
/// The lane's upper bound, upstream's `max: 64`.
const LINE_COLUMN_MAX_WIDTH: f32 = 64.;

/// How much slack the matched-text column keeps inside the viewport, in
/// points: the viewport's own 1-point border on each side.
const CELL_HORIZONTAL_SLACK: f32 = 2.;

/// How tall the result table may get before it scrolls, in rem.
///
/// Upstream's result view opens at 200 points (`defaultResultViewHeight`) and
/// the split view then lets the user drag it. 12.5 rem is 200 at the default
/// base size, and it is a maximum rather than a fixed height so a short list
/// does not leave a hole under itself.
const RESULT_TABLE_MAX_HEIGHT: f32 = 12.5;

/// How wide the result message may get before it truncates.
///
/// Upstream reserves exactly the message's own width as the text field's
/// trailing inset, so a long message does not run under the typed query. A
/// maximum is the same protection with a bound the layout can rely on.
const MESSAGE_MAX_WIDTH: f32 = 14.;

/// The **Find & Replace** panel.
///
/// The panel view owns the result table's component state
/// (`Entity<TableState<_>>`): a table state must be created in its own entity's
/// context, and the panel window is the only place that context exists. The
/// table is a *view* of the workspace's find data — the delegate reads the
/// workspace live through its weak handle, so rows, selection and sort order
/// each have exactly one owner.
pub struct FindPanel {
    workspace: WeakEntity<Workspace>,
    table: Entity<TableState<FindResultTable>>,
    /// Keeps the blur subscription alive: it is what clears the workspace's
    /// *results focused* flag when the keyboard focus leaves the table.
    _results_blur: Option<Subscription>,
}

impl FindPanel {
    pub fn new(
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let table =
            cx.new(|cx| TableState::new(FindResultTable::new(workspace.clone()), window, cx));
        // While the table has the keyboard focus, ⌘C and the standard Text
        // Size commands belong to it rather than to the editor. A blur on this
        // handle is the moment that stops being true.
        let blur = {
            let focus = table.focus_handle(cx);
            let workspace = workspace.clone();
            Some(cx.on_blur(&focus, window, move |_, _, cx| {
                if let Some(workspace) = workspace.upgrade() {
                    workspace.update(cx, |workspace, cx| workspace.focus_find_results(false, cx));
                }
            }))
        };
        Self {
            workspace,
            table,
            _results_blur: blur,
        }
    }

    /// The `?` trigger and quick-reference popover for the regex syntax —
    /// upstream's `HelpLink` + `detachablePopover` pair. The popover manages
    /// its own open state and closes on an outside click.
    fn regex_reference_button(&self) -> impl IntoElement {
        Popover::new("regex-reference")
            .trigger(
                Button::new("regex-reference-trigger")
                    .ghost()
                    .compact()
                    .icon(gpui_kit::assets::IconName::CircleQuestionMark)
                    .accessibility_label(localization::t("Show quick reference"))
                    .tooltip(localization::t(
                        "Show quick reference for regular expression syntax.",
                    )),
            )
            .content(|_, _, cx| {
                // The panel window is short, and a GPUI overlay cannot leave
                // its window the way upstream's detachable popover can — so
                // the reference scrolls inside the panel instead, and its full
                // height is reached by making the window taller.
                div()
                    .id("regex-reference-scroll")
                    .max_h(rems(9.))
                    .overflow_y_scroll()
                    .child(regular_expression_reference(cx))
            })
    }

    /// The `⋯` trigger for the advanced find options — upstream's
    /// *Advanced options* button and its `FindSettingsView` popover.
    fn advanced_options_button(&self) -> impl IntoElement {
        let workspace = self.workspace.clone();
        Popover::new("find-advanced")
            .trigger(
                Button::new("find-advanced-trigger")
                    .ghost()
                    .compact()
                    .icon(gpui_kit::assets::IconName::CircleEllipsis)
                    .accessibility_label(localization::t("Advanced options"))
                    .tooltip(localization::t("Show advanced options")),
            )
            .content(move |_, _, cx| {
                // Same window-bound limit as the quick reference.
                div()
                    .id("find-advanced-scroll")
                    .max_h(rems(9.))
                    .overflow_y_scroll()
                    .child(advanced_find_options(&workspace, cx))
            })
    }

    /// Run a command on the document window.
    ///
    /// `None` while the document window has gone — the panel is a satellite of
    /// it, and every one of its buttons acts on the document.
    fn on_document(
        &self,
        cx: &mut Context<Self>,
        command: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
    ) {
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        let Some(handle) = workspace.read(cx).document_window() else {
            return;
        };
        // The window handle gives an `AnyView`, not the workspace, so the
        // workspace is reached through its own weak handle — and `update` on
        // *that* is what hands the command a `Context<Workspace>`.
        let weak = workspace.downgrade();
        handle
            .update(cx, move |_, window, cx| {
                weak.update(cx, |workspace, cx| command(workspace, window, cx))
                    .ok();
            })
            .ok();
    }
}

impl Render for FindPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Upstream titles the panel's window itself, and it is the window's own
        // title bar that offers the close button.
        window.set_window_title(localization::t("Find & Replace"));
        let Some(workspace) = self.workspace.upgrade() else {
            return div().into_any_element();
        };
        let (query, replacement) = workspace.read(cx).find_fields();
        let (regex, case_sensitive, in_selection) = {
            let workspace = workspace.read(cx);
            let settings = &workspace.settings;
            (
                settings.find_regex,
                settings.find_case_sensitive,
                settings.find_in_selection,
            )
        };
        let (count, current, error) = workspace.read(cx).find_status();
        let results_open = workspace.read(cx).find_results().1;

        // Upstream's `FindPanelFieldAccessoryView` draws the result message at
        // the *trailing edge of the find field*, and draws nothing at all while
        // the field is empty. A row of its own would be a row upstream does not
        // have, and would push the buttons down by its height.
        let message = if query.read(cx).value().is_empty() {
            None
        } else {
            result_message(count, current, error.as_deref())
        };
        // The replacement field's own message: only a *replace* action's
        // result, and only while the field still holds the text it ran with —
        // upstream clears it in `onChange(of: replacementString)`.
        //
        // An *empty* replacement is still a result: replacing with nothing is
        // how text is deleted, and upstream draws "12 replaced" over an empty
        // field (§22.71). Only the clear button goes away with the text.
        let replacement_value = replacement.read(cx).value().to_string();
        let replace_message = workspace
            .read(cx)
            .replace_result_message()
            .filter(|(_, text)| *text == replacement_value)
            .map(|(count, _)| (localization::tf("{} replaced", &[&count]), false));

        v_flex()
            .size_full()
            .gap_2()
            .p_4()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            // Escape closes the bar, as it closes a sheet (§22.30). It has to be
            // taken on the way down: the query field holds the caret from the
            // moment the bar opens, and would swallow the key otherwise.
            .capture_key_down({
                let query = query.clone();
                let replacement = replacement.clone();
                let workspace = workspace.clone();
                move |event: &gpui_kit::KeyDownEvent, window, cx| {
                    match event.keystroke.key.as_str() {
                        "escape" => window.remove_window(),
                        // Return in the find field is *find next*, as it is
                        // upstream. Taken here rather than on the field so that
                        // Return in the replacement field keeps its own
                        // meaning.
                        "enter" if query.read(cx).focus_handle(cx).is_focused(window) => {
                            workspace.update(cx, |workspace, cx| workspace.find_step(true, cx));
                        }
                        // Return in *Replace with* replaces the current match
                        // and moves on, the same as the button beside it.
                        "enter" if replacement.read(cx).focus_handle(cx).is_focused(window) => {
                            workspace.update(cx, |workspace, cx| {
                                workspace.replace_and_find_next(window, cx)
                            });
                        }
                        _ => {}
                    }
                }
            })
            .child(self.render_field(&query, message, FindField::Query, window, cx))
            .child(self.render_field(
                &replacement,
                replace_message,
                FindField::Replacement,
                window,
                cx,
            ))
            .child(options_row(
                self.workspace.clone(),
                regex,
                case_sensitive,
                in_selection,
                self.regex_reference_button().into_any_element(),
                self.advanced_options_button().into_any_element(),
            ))
            // Upstream's panel is a three-part vertical split — the fields, the
            // result list, the buttons — and the middle part is collapsed until
            // *Find All* finds something. The result item is the one that
            // flexes: upstream's split grows by the same 200 points and the
            // item fills them.
            .when(results_open, |this| {
                this.child(
                    div()
                        .w_full()
                        .flex_1()
                        .min_h_0()
                        .max_h(rems(RESULT_TABLE_MAX_HEIGHT))
                        .child(self.render_results(window, cx)),
                )
            })
            .child(self.render_buttons(cx))
            .into_any_element()
    }
}

impl FindPanel {
    /// Give the window the height its sections need.
    ///
    /// The workspace knows the number (`find_panel_height`) and normally applies
    /// it through the panel's window handle — which cannot work when *the panel
    /// itself* is the one asking: a click on *Find All* runs inside this
    /// window's own update, and a window cannot be re-entered while it is being
    /// updated. `handle.update` returns an error there and the resize is lost,
    /// leaving the result section zero height. Pressing the button then looks
    /// like it did nothing but count the matches.
    ///
    /// Called from the handlers that open or close the section, where this
    /// window is already the one being updated, so `window.resize` is legal.
    fn reconcile_panel_height(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        let target = workspace.read(cx).find_panel_height();
        let size = window.bounds().size;
        if (size.height.as_f32() - target).abs() > 0.5 {
            window.resize(gpui_kit::size(size.width, px(target)));
        }
    }

    /// The **Find All** result list: the middle section of upstream's split.
    ///
    /// Upstream's `FindPanelResultView` is a `⌃` collapse button and a bold
    /// `Found N matches in “name.”` on one line, `Find text: query` on the
    /// next, and then a bordered two-column table — the line number, right
    /// aligned in a narrow lane, and the matched line with each capture group
    /// painted in the decomposed highlighter colours.
    fn render_results(&self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let Some(workspace) = self.workspace.upgrade() else {
            return div().into_any_element();
        };
        let (rows, _) = workspace.read(cx).find_results();
        let count = rows.len();
        let document = workspace.read(cx).document_name();
        let (query, _) = workspace.read(cx).find_fields();
        let query = query.read(cx).value().to_string();
        let font_size = workspace.read(cx).find_result_font_size();

        // The DataTable's columns are fixed-pixel, so the matched-text lane is
        // sized to what the viewport leaves after the line lane. Recomputing it
        // per render is what keeps the column trailing the window's edge the
        // way SwiftUI's last column does.
        let viewport_width = window.bounds().size.width;
        let matched_width = (viewport_width
            - px(2. * 16.)      // the panel's own horizontal padding
            - px(LINE_COLUMN_WIDTH)
            - px(2.)            // the viewport's border
            - px(CELL_HORIZONTAL_SLACK))
        .max(px(120.));
        self.table.update(cx, |table, cx| {
            table.delegate_mut().font_size = px(font_size);
            table.delegate_mut().matched_column_width = matched_width;
            // The table is a live view of the workspace's rows; this refresh is
            // the bridge that replays a workspace change into the table's own
            // render cycle.
            table.refresh(cx);
        });
        let focus_handle = self.table.focus_handle(cx);
        let keyboard_table = self.table.clone();

        let stop = self.workspace.clone();
        v_flex()
            .size_full()
            .gap_1()
            .child(
                h_flex()
                    .flex_none()
                    .w_full()
                    .gap_2()
                    .items_center()
                    .child(
                        Button::new("find-result-close")
                            .ghost()
                            .compact()
                            .icon(gpui_kit::assets::IconName::ChevronUp)
                            .accessibility_label(localization::t("Close"))
                            .tooltip(localization::t("Close find result."))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.on_document(cx, |workspace, _, cx| {
                                    workspace.close_find_results(cx);
                                });
                                // And shrink back, or the panel keeps the height
                                // the section no longer needs.
                                this.reconcile_panel_height(window, cx);
                            })),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .truncate()
                            // Upstream's `.unknown` is the fallback for a window
                            // whose document has gone; this section cannot be
                            // open without one, so the fallback would be a
                            // spelling of "never" rather than a state a reader
                            // meets.
                            .child(localization::tf(
                                "Found {1} matches in “{2}.”",
                                &[&count, &document],
                            )),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .text_sm()
                    .truncate()
                    .child(localization::tf("Find text: {}", &[&query])),
            )
            .child(
                // The table is the section's scroll owner: the split item is
                // bounded, so a long match list scrolls inside the table's own
                // virtual list rather than growing the window.
                div()
                    .id("find-result-table")
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .border_1()
                    .border_color(cx.theme().border)
                    .overflow_hidden()
                    .track_focus(&focus_handle)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            // A click on the table makes it the keyboard target —
                            // the same responder hand-off AppKit does for free.
                            this.table.focus_handle(cx).focus(window, cx);
                            if let Some(workspace) = this.workspace.upgrade() {
                                workspace.update(cx, |workspace, cx| {
                                    workspace.focus_find_results(true, cx)
                                });
                            }
                        }),
                    )
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                        let key = event.keystroke.key.as_str();
                        let modifiers = event.keystroke.modifiers;
                        let Some(workspace) = this.workspace.upgrade() else {
                            return;
                        };
                        // ⌘C copies the selected rows, upstream's `.copyable`.
                        if key == "c" && (modifiers.platform || modifiers.control) {
                            workspace.update(cx, |workspace, cx| workspace.copy_find_results(cx));
                            cx.stop_propagation();
                            return;
                        }
                        let count = workspace.read(cx).find_results().0.len();
                        if count == 0 {
                            return;
                        }
                        // The keyboard row is the anchor row: the one a
                        // shift-extension measures from.
                        let anchor = workspace
                            .read(cx)
                            .selected_find_result_ranges()
                            .first()
                            .cloned();
                        let anchor_ix = anchor.and_then(|anchor| {
                            workspace
                                .read(cx)
                                .find_results()
                                .0
                                .iter()
                                .position(|row| row.range == anchor)
                        });
                        let target = match key {
                            "up" => Some(anchor_ix.map_or(count - 1, |ix| ix.saturating_sub(1))),
                            "down" => Some(anchor_ix.map_or(0, |ix| (ix + 1).min(count - 1))),
                            "home" => Some(0),
                            "end" => Some(count - 1),
                            _ => None,
                        };
                        if let Some(target) = target {
                            workspace.update(cx, |workspace, cx| {
                                workspace.select_find_result_index(target, modifiers.shift, cx)
                            });
                            keyboard_table.update(cx, |table, cx| table.scroll_to_row(target, cx));
                            cx.stop_propagation();
                        }
                    }))
                    // Upstream's table context menu is the Text Size menu; the
                    // same three commands are also on the standard Text Size
                    // menu items.
                    .context_menu(move |menu, window, cx| {
                        let bigger = stop.clone();
                        let smaller = stop.clone();
                        let reset = stop.clone();
                        let size_menu = PopupMenu::build(window, cx, move |menu, _, _| {
                            menu.item(PopupMenuItem::new(localization::t("Bigger")).on_click(
                                move |_, _, cx| {
                                    bigger
                                        .update(cx, |workspace, cx| {
                                            workspace.step_find_result_font_size(true, cx);
                                        })
                                        .ok();
                                },
                            ))
                            .item(PopupMenuItem::new(localization::t("Smaller")).on_click(
                                move |_, _, cx| {
                                    smaller
                                        .update(cx, |workspace, cx| {
                                            workspace.step_find_result_font_size(false, cx);
                                        })
                                        .ok();
                                },
                            ))
                            .separator()
                            .item(
                                PopupMenuItem::new(localization::t("Reset to Default")).on_click(
                                    move |_, _, cx| {
                                        reset
                                            .update(cx, |workspace, cx| {
                                                workspace.reset_find_result_font_size(cx);
                                            })
                                            .ok();
                                    },
                                ),
                            )
                        });
                        menu.item(PopupMenuItem::submenu(
                            localization::t("Text Size"),
                            size_menu,
                        ))
                    })
                    .child(
                        DataTable::new(&self.table)
                            .small()
                            .stripe(true)
                            .bordered(false),
                    ),
            )
            .into_any_element()
    }
}

/// The state behind the result table.
///
/// The delegate owns no data: rows, selection and the display order all live in
/// the workspace, and every read goes through the weak handle. What it does
/// hold is the two things only the panel window knows — the matched-text
/// column's pixel width and the table's font size — which the panel pushes in
/// on each render.
pub struct FindResultTable {
    workspace: WeakEntity<Workspace>,
    matched_column_width: gpui_kit::Pixels,
    font_size: gpui_kit::Pixels,
}

impl FindResultTable {
    fn new(workspace: WeakEntity<Workspace>) -> Self {
        Self {
            workspace,
            matched_column_width: px(120.),
            font_size: px(11.),
        }
    }
}

impl TableDelegate for FindResultTable {
    fn columns_count(&self, _: &App) -> usize {
        2
    }

    fn rows_count(&self, cx: &App) -> usize {
        self.workspace
            .upgrade()
            .map_or(0, |workspace| workspace.read(cx).find_results().0.len())
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        match col_ix {
            // Upstream's `TableColumn(..., value: \.range.location)` is the
            // only sortable column; the matched-text column carries no value
            // keypath and so does not sort.
            0 => Column::new("line", localization::t("Line"))
                .width(px(LINE_COLUMN_WIDTH))
                .min_width(px(LINE_COLUMN_WIDTH))
                .max_width(px(LINE_COLUMN_MAX_WIDTH))
                .text_right()
                .sortable(),
            _ => Column::new("matched-text", localization::t("Matched Text"))
                .width(self.matched_column_width)
                .min_width(px(120.)),
        }
    }

    /// The component's trailing spacer column defaults to 12 points, which
    /// would leave a visible gap after the matched-text column; upstream's
    /// last column runs to the table's edge, so the spacer collapses here.
    fn render_last_empty_col(
        &mut self,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        h_flex().w_0().h_full().flex_shrink_0()
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(workspace) = self.workspace.upgrade() else {
            return div().into_any_element();
        };
        let Some(row) = workspace.read(cx).find_results().0.get(row_ix) else {
            return div().into_any_element();
        };
        let row = row.clone();
        let selected = workspace
            .read(cx)
            .selected_find_result_ranges()
            .contains(&row.range);
        let font_size = self.font_size;
        match col_ix {
            0 => result_cell(self.workspace.clone(), row.range, font_size, cx)
                .w_full()
                .h_full()
                .flex()
                .items_center()
                .justify_end()
                .pr_2()
                .when(selected, |cell| cell.bg(cx.theme().tokens.table_active))
                .child(row.line_number.to_string())
                // A row is drawn by the delegate, so this id is the only way
                // anything could point at one. Note that the row still has to
                // be laid out to exist: see §22.41.
                .id(ElementId::Name(format!("find-result-{row_ix}-line").into()))
                .test_support()
                .into_any_element(),
            _ => {
                let colors = highlighter_colors(row.capture_ranges.len());
                let (displayed, capture_ranges) = truncate_head_with_ranges(
                    &row.line,
                    row.inline_location,
                    CELL_HEAD_OFFSET,
                    &row.capture_ranges,
                );
                result_cell(self.workspace.clone(), row.range, font_size, cx)
                    .w_full()
                    .h_full()
                    .min_w_0()
                    .pl_2()
                    .overflow_hidden()
                    .when(selected, |cell| cell.bg(cx.theme().tokens.table_active))
                    .child(render_highlighted_line(
                        &displayed,
                        &capture_ranges,
                        &colors,
                        font_size,
                    ))
                    .id(ElementId::Name(format!("find-result-{row_ix}-text").into()))
                    .test_support()
                    .into_any_element()
            }
        }
    }

    fn perform_sort(
        &mut self,
        col_ix: usize,
        sort: ColumnSort,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) {
        if col_ix != 0 {
            return;
        }
        let descending = matches!(sort, ColumnSort::Descending);
        if let Some(workspace) = self.workspace.upgrade() {
            workspace.update(cx, |workspace, cx| {
                workspace.sort_find_results(descending, cx)
            });
        }
    }
}

/// One result cell: the text with a modifier-aware click that reports the row's
/// match to the workspace, where the selection set lives.
///
/// The handler sits on the cell because the DataTable consumes row clicks
/// itself and never surfaces the event's modifiers; a plain `⌘`/`⇧` click has
/// to be read at the element that was actually hit.
fn result_cell(
    workspace: WeakEntity<Workspace>,
    range: Range<usize>,
    font_size: gpui_kit::Pixels,
    cx: &mut Context<TableState<FindResultTable>>,
) -> gpui_kit::Div {
    div().text_size(font_size).cursor_pointer().on_mouse_down(
        MouseButton::Left,
        cx.listener(move |_, event: &gpui_kit::MouseDownEvent, _, cx| {
            let range = range.clone();
            workspace
                .update(cx, |workspace, cx| {
                    workspace.select_find_result_range(range, event.modifiers, cx)
                })
                .ok();
        }),
    )
}

/// The matched line's cell content: the displayed fragment with each capture
/// group painted in its decomposed highlighter colour — group 0 included, the
/// way upstream builds the attributed line string.
///
/// Where groups overlap, the finest participating group wins: upstream adds
/// the background attributes in group order, so a later group replaces the
/// earlier one's colour on the range they share.
fn render_highlighted_line(
    displayed: &str,
    capture_ranges: &[Option<Range<usize>>],
    colors: &[gpui_kit::Hsla],
    font_size: gpui_kit::Pixels,
) -> gpui_kit::AnyElement {
    let owner = capture_owners(displayed.len(), capture_ranges);

    let mut content = h_flex().min_w_0().items_center().gap_0();
    let mut cursor = 0;
    while cursor < displayed.len() {
        let Some(group) = owner[cursor] else {
            // One plain run up to the next painted byte.
            let run_end = owner[cursor..]
                .iter()
                .position(|slot| slot.is_some())
                .map_or(displayed.len(), |offset| cursor + offset);
            if let Some(text) = displayed.get(cursor..run_end) {
                content = content.child(div().text_size(font_size).child(text.to_string()));
            }
            cursor = run_end;
            continue;
        };
        let run_end = cursor
            + owner[cursor..]
                .iter()
                .take_while(|slot| **slot == Some(group))
                .count();
        if let Some(text) = displayed.get(cursor..run_end) {
            content = content.child(
                div()
                    .text_size(font_size)
                    .bg(colors[group % colors.len()])
                    .child(text.to_string()),
            );
        }
        cursor = run_end;
    }
    div()
        .w_full()
        .min_w_0()
        .truncate()
        .child(content)
        .into_any_element()
}

/// The owning group per byte of the displayed fragment — `None` where no
/// capture paints. Later (finer) groups overwrite earlier ones, matching the
/// attribute-stack order upstream adds them in.
fn capture_owners(
    displayed_len: usize,
    capture_ranges: &[Option<Range<usize>>],
) -> Vec<Option<usize>> {
    let mut owner: Vec<Option<usize>> = vec![None; displayed_len];
    for (capture_ix, capture) in capture_ranges.iter().enumerate() {
        let Some(range) = capture.as_ref() else {
            continue;
        };
        let end = range.end.min(displayed_len);
        for slot in owner.iter_mut().take(end).skip(range.start) {
            *slot = Some(capture_ix);
        }
    }
    owner
}

/// How opaque the capture-group paints are: upstream's
/// `textHighlighterColor` is the accent colour `withAlphaComponent(0.4)`.
const HIGHLIGHTER_ALPHA: f32 = 0.4;

/// The base colour the capture sequence decomposes, as calibrated HSB.
///
/// Upstream decomposes the *system accent colour* (`NSColor.accent` from
/// WFColorCode); macOS exposes no system-accent colour to GPUI, so SubText
/// fixes the sequence to the measured default accent blue —
/// `controlAccentColor` in the genericRGB space reads
/// `hue 0.6085, saturation 0.9591, brightness 0.9984`. Following a user's
/// customised accent is out of reach and is recorded in FEATURE-MATRIX.
const HIGHLIGHTER_BASE: (f32, f32, f32) = (0.6085, 0.9591, 0.9984);

/// The per-capture-group background colours — upstream's
/// `NSColor.textHighlighterColor.decompose(into: numberOfCaptureGroups + 1)`.
///
/// The decomposition walks the hue wheel in even steps from the base colour,
/// holding saturation and brightness. This is data produced by the upstream
/// algorithm rather than a theme role, and it is the third of the
/// colour-literal exceptions recorded in FEATURE-MATRIX.
fn highlighter_colors(groups: usize) -> Vec<gpui_kit::Hsla> {
    let groups = groups.max(1);
    let (hue, saturation, brightness) = HIGHLIGHTER_BASE;
    (0..groups)
        .map(|index| {
            let hue = (hue + index as f32 / groups as f32) % 1.0;
            let (saturation, lightness) = hsb_components_to_hsl(saturation, brightness);
            hsla(hue, saturation, lightness, HIGHLIGHTER_ALPHA)
        })
        .collect()
}

/// HSB → HSL's saturation/lightness pair, keeping hue.
fn hsb_components_to_hsl(saturation: f32, brightness: f32) -> (f32, f32) {
    let lightness = brightness * (1. - saturation / 2.);
    let denominator = 1. - (2. * lightness - 1.).abs();
    let saturation = if denominator <= 0. {
        0.
    } else {
        brightness * saturation / denominator
    };
    (saturation, lightness)
}

/// The selection model behind the result table's clicks and arrow keys.
///
/// A plain click selects that one row; ⇧ grows the selection to the
/// display-order span from the anchor; ⌘ toggles the row in the set. The
/// anchor — the row extensions measure from — is returned so the caller can
/// keep it with the set. `visible` is the current display order and every
/// index into it is a row position.
pub(crate) fn apply_row_selection(
    selected: &[Range<usize>],
    anchor: Option<usize>,
    target: usize,
    shift: bool,
    command: bool,
    visible: &[Range<usize>],
) -> (Vec<Range<usize>>, Option<usize>) {
    if shift && let Some(anchor) = anchor {
        let (lo, hi) = if anchor <= target {
            (anchor, target)
        } else {
            (target, anchor)
        };
        return (visible[lo..=hi].to_vec(), Some(anchor));
    }
    if command {
        let mut next = selected.to_vec();
        let row = &visible[target];
        if let Some(position) = next.iter().position(|range| range == row) {
            next.remove(position);
        } else {
            next.push((*row).clone());
        }
        return (next, Some(target));
    }
    (vec![visible[target].clone()], Some(target))
}

/// Which of the panel's two fields a history menu (or a fill action) speaks to.
///
/// Public because [`Workspace::set_find_field`] takes one; the menus are this
/// module's UI, but filling a field is a workspace action.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FindField {
    Query,
    Replacement,
}

/// Append `value` to a find-panel history: deduplicated, latest last, capped at
/// [`FIND_HISTORY_LIMIT`] entries — upstream's `Collection.appendUnique`,
/// which `TextFinderSettings.appendHistory` wraps. An empty value is the
/// caller's business: upstream guards it there, and so does ours.
pub(crate) fn append_unique_history(mut history: Vec<String>, value: String) -> Vec<String> {
    history.retain(|entry| *entry != value);
    history.push(value);
    if history.len() > FIND_HISTORY_LIMIT {
        history.drain(..history.len() - FIND_HISTORY_LIMIT);
    }
    history
}

// The regular-expression quick reference, entry for entry upstream's
// `RegularExpressionReferenceView.Definition` tables. It is data, not prose —
// the panel's help popover renders these tables verbatim.
const REGEX_CHARACTERS: &[(&str, &str)] = &[
    (".", "any character"),
    (r"\R", "new line character"),
    (r"\t", "tab character"),
    (r"\w", "word character"),
    (r"\s", "whitespace character"),
    (r"\S", "non-whitespace character"),
    (r"\d", "decimal number"),
    ("[A-Z]", "any character in range A to Z"),
    ("[^A-Z]", "any character not in range A to Z"),
];
const REGEX_ANCHORS: &[(&str, &str)] = &[
    ("^", "beginning of the line"),
    ("$", "end of the line"),
    (r"\b", "word boundary"),
];
const REGEX_QUANTIFIERS: &[(&str, &str)] = &[
    ("?", "1 or 0 times"),
    ("*", "0 or more times"),
    ("+", "1 or more times"),
    ("{n,m}", "at least n but not more than m times"),
    ("{n,}", "at least n times"),
    ("{,n}", "at least 0 but not more than n times"),
    ("{n}", "n times"),
];
const REGEX_EXTENDED_GROUPS: &[(&str, &str)] =
    &[("(?=subexp)", "look-ahead"), ("(?<=subexp)", "look-behind")];
const REGEX_BACK_REFERENCE: &[(&str, &str)] = &[("$1", "first match")];

/// One titled group of the reference — upstream's `DefinitionList`: a
/// semibold secondary heading over a term/description list.
fn definition_list(
    title: &'static str,
    definitions: &[(&'static str, &'static str)],
    cx: &App,
) -> gpui_kit::Div {
    let mut list = v_flex().gap_1().min_w(rems(12.5)).child(
        div()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().secondary)
            .child(localization::t(title).to_string()),
    );
    for (term, description) in definitions {
        list = list.child(
            h_flex()
                .gap_2()
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(term.to_string()),
                )
                .child(div().child(localization::t(description).to_string())),
        );
    }
    list
}

/// The reference panel's content — upstream's `RegularExpressionReferenceView`:
/// a two-column layout of five definition groups, then the engine note with
/// its ICU link.
fn regular_expression_reference(cx: &App) -> gpui_kit::AnyElement {
    let icu_url = "https://unicode-org.github.io/icu/userguide/strings/regexp.html";
    let secondary = cx.theme().secondary;
    v_flex()
        .gap_3()
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .child(localization::t("Basic Regular Expression Syntax")),
        )
        .child(
            h_flex()
                .items_start()
                .gap_3()
                .child(
                    v_flex()
                        .gap_3()
                        .child(definition_list("Characters", REGEX_CHARACTERS, cx))
                        .child(definition_list("Anchors", REGEX_ANCHORS, cx)),
                )
                .child(
                    // A one-physical-pixel divider between the two columns.
                    div().w(px(1.)).h_full().bg(cx.theme().border),
                )
                .child(
                    v_flex()
                        .gap_3()
                        .child(definition_list("Quantifiers", REGEX_QUANTIFIERS, cx))
                        .child(definition_list(
                            "Extended Groups",
                            REGEX_EXTENDED_GROUPS,
                            cx,
                        ))
                        .child(definition_list("Back Reference", REGEX_BACK_REFERENCE, cx)),
                ),
        )
        .child({
            // The sentence wraps a link, so it cannot be one `t()` call. English
            // puts a space on either side of the link and Chinese puts none:
            // the two fragments are translated separately and the spaces are
            // added here, where the language is known.
            let spaced = localization::language() == localization::Language::English;
            let before = if spaced {
                "The syntax conforms to "
            } else {
                localization::t("The syntax conforms to")
            };
            let after = if spaced {
                " specifications."
            } else {
                localization::t("specifications.")
            };
            h_flex()
                .justify_end()
                .text_color(secondary)
                .child(before)
                .child(
                    gpui_kit::base::Link::new("regex-icu-link")
                        .href(icu_url)
                        .child(localization::t("ICU Regular Expressions")),
                )
                .child(after)
        })
        .into_any_element()
}

impl FindPanel {
    /// One of the panel's two text fields.
    ///
    /// `message` is the result line upstream draws at the field's trailing edge
    /// — `None` while the field is empty, which is when upstream's accessory
    /// view is not drawn either. The clear button is part of that same
    /// accessory: `[message] [Clear]`, in that order.
    ///
    /// Upstream strokes the field with the separator colour at 7 points and
    /// gives it an *exterior* focus ring. The component's own input would draw
    /// a second box inside that one, so its appearance is turned off and the
    /// ring is drawn here instead — one box, as upstream has one.
    fn render_field(
        &self,
        state: &Entity<InputState>,
        message: Option<(String, bool)>,
        history: FindField,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let danger = cx.theme().danger;
        let muted = cx.theme().muted_foreground;
        let border = if state.read(cx).focus_handle(cx).is_focused(window) {
            cx.theme().ring
        } else {
            cx.theme().border
        };
        // The clear button belongs to the text, not to the message: upstream's
        // accessory view keeps the result on an empty field and drops only the
        // button (§22.71).
        let has_text = !state.read(cx).value().is_empty();
        let state = state.clone();
        let histories = self
            .workspace
            .upgrade()
            .map(|workspace| {
                let settings = &workspace.read(cx).settings;
                match history {
                    FindField::Query => &settings.find_history,
                    FindField::Replacement => &settings.replace_history,
                }
                .clone()
            })
            .unwrap_or_default();
        let workspace = self.workspace.clone();
        let (menu_title, clear_title) = match history {
            FindField::Query => (
                localization::t("Recent Searches"),
                localization::t("Clear Recent Searches"),
            ),
            FindField::Replacement => (
                localization::t("Recent Replacements"),
                localization::t("Clear Recent Replacements"),
            ),
        };

        div()
            .relative()
            .h(rems(FIELD_HEIGHT))
            .w_full()
            .rounded(px(7.))
            .border_1()
            .border_color(border)
            .overflow_hidden()
            .child(
                // The text area keeps clear of the two overlays — upstream's
                // `FindPanelTextClipView` narrows the text the same way:
                // 32 points leading for the history button, 24 trailing for
                // the clear one. (The replacement field's message then adds
                // its own trailing inset through `Input::suffix`, which is
                // upstream's `contentInsets` layering on top.)
                div().w_full().h_full().pl(px(32.)).pr(px(24.)).child(
                    Input::new(&state)
                        .id(match history {
                            FindField::Query => "find-query",
                            FindField::Replacement => "find-replacement",
                        })
                        .appearance(false)
                        .w_full()
                        .h_full()
                        .when_some(message, |input, (text, is_error)| {
                            input.suffix(
                                h_flex()
                                    .gap_1()
                                    .items_center()
                                    .child(
                                        div()
                                            // One id per field: both fields
                                            // can carry a message at once, and
                                            // a shared id would be ambiguous to
                                            // the test tree. The label is the
                                            // message itself, so a screen reader
                                            // reads what the field reports.
                                            .id(match history {
                                                FindField::Query => "find-query-result",
                                                FindField::Replacement => "find-replacement-result",
                                            })
                                            .aria_label(text.clone())
                                            .test_support()
                                            .max_w(rems(MESSAGE_MAX_WIDTH))
                                            .truncate()
                                            .text_sm()
                                            .text_color(if is_error { danger } else { muted })
                                            .child(text),
                                    )
                                    .when(has_text, |this| {
                                        this.child(
                                            Button::new("find-clear")
                                                .ghost()
                                                .compact()
                                                .icon(gpui_kit::assets::IconName::CircleX)
                                                .accessibility_label(localization::t("Clear"))
                                                .tooltip(localization::t("Clear the field."))
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        state.update(cx, |state, cx| {
                                                            state.set_value("", window, cx);
                                                        });
                                                        if let Some(workspace) =
                                                            this.workspace.upgrade()
                                                        {
                                                            workspace.update(
                                                                cx,
                                                                |workspace, cx| {
                                                                    workspace.refresh_matches(cx);
                                                                },
                                                            );
                                                        }
                                                    },
                                                )),
                                        )
                                    }),
                            )
                        }),
                ),
            )
            .child(
                // Upstream overlays the history menu at the field's top-leading
                // corner — an icon-only `Menu`, 34 points of its own.
                div().absolute().top_1().left_1().child(
                    Button::new(("find-history", history as usize))
                        .ghost()
                        .compact()
                        .icon(match history {
                            FindField::Query => gpui_kit::assets::IconName::Search,
                            FindField::Replacement => gpui_kit::assets::IconName::Pencil,
                        })
                        .accessibility_label(menu_title)
                        .tooltip(menu_title)
                        .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                            let mut menu = menu;
                            if !histories.is_empty() {
                                menu = menu.item(PopupMenuItem::label(menu_title));
                                for entry in &histories {
                                    // Entries past 64 characters show truncated
                                    // with an ellipsis, upstream's title rule.
                                    let shown: String = if entry.chars().count() <= 64 {
                                        entry.clone()
                                    } else {
                                        let head: String = entry.chars().take(64).collect();
                                        format!("{head}…")
                                    };
                                    let workspace = workspace.clone();
                                    let value = entry.clone();
                                    menu = menu.item(PopupMenuItem::new(shown).on_click(
                                        move |_, window, cx| {
                                            workspace
                                                .update(cx, |workspace, cx| {
                                                    workspace.set_find_field(
                                                        history,
                                                        value.clone(),
                                                        window,
                                                        cx,
                                                    )
                                                })
                                                .ok();
                                        },
                                    ));
                                }
                                menu = menu.separator();
                            }
                            let workspace = workspace.clone();
                            menu.item(
                                PopupMenuItem::new(clear_title)
                                    .disabled(histories.is_empty())
                                    .on_click(move |_, _, cx| {
                                        match history {
                                            FindField::Query => workspace
                                                .update(cx, |workspace, cx| {
                                                    workspace.clear_find_history(cx)
                                                })
                                                .ok(),
                                            FindField::Replacement => workspace
                                                .update(cx, |workspace, cx| {
                                                    workspace.clear_replace_history(cx)
                                                })
                                                .ok(),
                                        };
                                    }),
                            )
                        }),
                ),
            )
    }

    /// The button row: `[Find All ▾] [Replace All] … [Replace] [◀|▶]`.
    fn render_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let menu_workspace = self.workspace.clone();
        h_flex()
            .w_full()
            .gap_2()
            .items_center()
            .child(
                // Upstream's *Find All* is a menu with a primary action: the
                // click finds, the chevron offers the two other ways of using
                // the same matches.
                DropdownButton::new("find-all-dropdown")
                    .button(
                        Button::new("find-all")
                            .small()
                            .label(localization::t("Find All"))
                            .tooltip(localization::t("Find and list all matches."))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.on_document(cx, |workspace, _window, cx| {
                                    workspace.find_all(cx)
                                });
                                // The section just opened; the window has to
                                // grow to show it (§22.41).
                                this.reconcile_panel_height(window, cx);
                            })),
                    )
                    .dropdown_menu(move |menu, _, _| {
                        let highlight = menu_workspace.clone();
                        menu.item(
                            PopupMenuItem::new(localization::t("Highlight All")).on_click(
                                move |_, _, cx| {
                                    highlight
                                        .update(cx, |workspace, cx| workspace.highlight_all(cx))
                                        .ok();
                                },
                            ),
                        )
                        .item({
                            // Upstream's `selectAllMatches`: every match becomes
                            // a selection, which the editor can hold several of.
                            let select = menu_workspace.clone();
                            PopupMenuItem::new(localization::t("Select All")).on_click(
                                move |_, _, cx| {
                                    select
                                        .update(cx, |workspace, cx| {
                                            workspace.select_all_find_matches(cx)
                                        })
                                        .ok();
                                },
                            )
                        })
                    }),
            )
            .child(
                Button::new("replace-all")
                    .small()
                    .label(localization::t("Replace All"))
                    .tooltip(localization::t("Replace all matches with the replacement text."))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.on_document(cx, |workspace, window, cx| {
                            workspace.replace_all(window, cx)
                        });
                    })),
            )
            .child(div().flex_1())
            .child(
                Button::new("replace")
                    .small()
                    .label(localization::t("Replace"))
                    .tooltip(localization::t("Replace the current selection with the replacement text, then find the next match."))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.on_document(cx, |workspace, window, cx| {
                            workspace.replace_and_find_next(window, cx)
                        });
                    })),
            )
            // Upstream's `ControlGroup` of two icon-only buttons, 70 points
            // wide between them.
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        Button::new("find-previous")
                            .small()
                            .icon(gpui_kit::assets::IconName::ChevronLeft)
                            .accessibility_label(localization::t("Find Previous"))
                            .tooltip(localization::t("Find previous match."))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.on_document(cx, |workspace, _window, cx| {
                                    workspace.find_step(false, cx)
                                });
                            })),
                    )
                    .child(
                        Button::new("find-next")
                            .small()
                            .icon(gpui_kit::assets::IconName::ChevronRight)
                            .accessibility_label(localization::t("Find Next"))
                            .tooltip(localization::t("Find next match."))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.on_document(cx, |workspace, _window, cx| {
                                    workspace.find_step(true, cx)
                                });
                            })),
                    ),
            )
    }
}

/// The advanced find options popover — upstream's `FindSettingsView`: an
/// untitled pair (*Wrap search around*, *Search incrementally*), then the
/// *Textual Search* and *Regular Expression Search* sections.
///
/// Textual searches support strict character matching, diacritic folding and
/// width folding. Unicode TR#29 word-boundary matching remains disabled with
/// its specific reason, rather than suggesting the regex engine supports it.
fn advanced_find_options(workspace: &WeakEntity<Workspace>, cx: &App) -> gpui_kit::AnyElement {
    let Some(workspace_entity) = workspace.upgrade() else {
        return div().into_any_element();
    };
    let settings = &workspace_entity.read(cx).settings;
    let wrap = settings.find_wrap_around;
    let incremental = settings.find_searches_incrementally;
    let whole_word = settings.find_whole_word;
    let strict = settings.find_distinguish_characters_strictly;
    let ignore_diacritics = settings.find_ignore_diacritics;
    let ignore_width = settings.find_ignore_width;
    let singleline = settings.find_regex_is_singleline;
    let multiline = settings.find_regex_is_multiline;
    let unescape = settings.find_regex_unescapes_replacement;
    let weak = workspace.clone();

    let header = |title: &'static str| {
        div()
            .font_weight(FontWeight::SEMIBOLD)
            .child(title.to_string())
    };
    v_flex()
        .w(rems(17.))
        .gap_3()
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().secondary)
                .child(localization::t("Advanced Find Options")),
        )
        .child(
            v_flex()
                .gap_2()
                .child(
                    advanced_toggle(
                        "find-adv-wrap",
                        localization::t("Wrap search around"),
                        wrap,
                        "",
                        weak.clone(),
                        |workspace, on| workspace.settings.find_wrap_around = on,
                    ),
                )
                .child(
                    advanced_toggle(
                        "find-adv-incremental",
                        localization::t("Search incrementally"),
                        incremental,
                        "",
                        weak.clone(),
                        |workspace, on| {
                            workspace.settings.find_searches_incrementally = on
                        },
                    ),
                ),
        )
        .child(
            v_flex()
                .gap_2()
                .child(header(localization::t("Textual Search")))
                .child(advanced_toggle(
                    "find-adv-whole-word",
                    localization::t("Match only whole words"),
                    whole_word,
                    localization::t("Restrict search results to whole words."),
                    weak.clone(),
                        |workspace, on| workspace.settings.find_whole_word = on,
                ))
                .child(advanced_toggle(
                    "find-adv-strict",
                    localization::t("Distinguish characters strictly"),
                    strict,
                    localization::t("Exact character-by-character equivalence."),
                    weak.clone(),
                    |workspace, on| {
                        workspace.settings.find_distinguish_characters_strictly = on
                    },
                ))
                .child(advanced_toggle(
                    "find-adv-diacritics",
                    localization::t("Ignore diacritical marks"),
                    ignore_diacritics,
                    localization::t("Search ignores diacritical marks (for example, ö = o)."),
                    weak.clone(),
                    |workspace, on| workspace.settings.find_ignore_diacritics = on,
                ))
                .child(advanced_toggle(
                    "find-adv-width",
                    localization::t("Ignore width differences"),
                    ignore_width,
                    localization::t(
                        "Search ignores width differences in character forms (for example, ａ = a).",
                    ),
                    weak.clone(),
                    |workspace, on| workspace.settings.find_ignore_width = on,
                )),
        )
        .child(
            v_flex()
                .gap_2()
                .child(header(localization::t("Regular Expression Search")))
                .child(advanced_toggle(
                    "find-adv-singleline",
                    localization::t("Dot matches line separators"),
                    singleline,
                    localization::t(
                        "Allow . to match any character, including newline characters (singleline).",
                    ),
                    weak.clone(),
                    |workspace, on| {
                        workspace.settings.find_regex_is_singleline = on
                    },
                ))
                .child(advanced_toggle(
                    "find-adv-multiline",
                    localization::t("Anchors match lines"),
                    multiline,
                    localization::t("Allow ^ and $ to match the start and end of lines (multiline)."),
                    weak.clone(),
                    |workspace, on| {
                        workspace.settings.find_regex_is_multiline = on
                    },
                ))
                .child(disabled_toggle(
                    "find-adv-boundaries",
                    localization::t("Use Unicode word boundaries"),
                    localization::t(
                        "The engine's \\b is already Unicode-aware; TR#29 boundaries are not implemented.",
                    ),
                ))
                .child(advanced_toggle(
                    "find-adv-unescape",
                    localization::t("Unescape replacement text"),
                    unescape,
                    localization::t("Unescape metacharacters with backslash in replacement text."),
                    weak.clone(),
                    |workspace, on| {
                        workspace.settings.find_regex_unescapes_replacement = on
                    },
                )),
        )
        .into_any_element()
}

/// One live advanced-options switch: upstream's `Toggle` + `.help`, which
/// writes the setting through and persists it.
fn advanced_toggle(
    id: &'static str,
    label: &'static str,
    checked: bool,
    tooltip: &'static str,
    workspace: WeakEntity<Workspace>,
    field: fn(&mut Workspace, bool),
) -> Checkbox {
    let checkbox = Checkbox::new(id).checked(checked).label(label);
    let checkbox = if tooltip.is_empty() {
        checkbox
    } else {
        checkbox.tooltip(tooltip)
    };
    checkbox.on_click(move |checked, _, cx| {
        let checked = *checked;
        workspace
            .update(cx, |workspace, cx| {
                field(workspace, checked);
                let _ = workspace.settings.save();
                workspace.refresh_matches(cx);
                cx.notify();
            })
            .ok();
    })
}

/// One switch whose full behavior still depends on Unicode word-boundary
/// rules this engine does not implement.
fn disabled_toggle(id: &'static str, label: &'static str, tooltip: &'static str) -> Checkbox {
    Checkbox::new(id)
        .checked(false)
        .label(label)
        .disabled(true)
        .tooltip(tooltip)
}

/// The short result message, spelled the way upstream's `FindResult` spells it.
///
/// `positionMessage` wins over `message` while one match is current — and it is
/// `index/count`, *not* "index of count". The second field of the pair says
/// whether the text is an error, which is drawn in the danger colour.
fn result_message(count: usize, current: usize, error: Option<&str>) -> Option<(String, bool)> {
    match error {
        Some(error) => Some((error.to_string(), true)),
        None if count > 0 && current > 0 => Some((format!("{current}/{count}"), false)),
        None if count > 0 => Some((localization::tf("{} matches", &[&count]), false)),
        None => None,
    }
}

/// The row of switches between the fields and the buttons. `regex_reference`
/// is the quick-reference popover trigger upstream places right after the
/// *Regular Expression* switch (its `HelpLink`); `advanced_options` is the
/// `⋯` trigger at the row's trailing end.
fn options_row(
    workspace: WeakEntity<Workspace>,
    regex: bool,
    case_sensitive: bool,
    in_selection: bool,
    regex_reference: gpui_kit::AnyElement,
    advanced_options: gpui_kit::AnyElement,
) -> impl IntoElement {
    let switch =
        |id: &'static str, label: &'static str, checked: bool, field: fn(&mut Workspace, bool)| {
            let workspace = workspace.clone();
            Checkbox::new(id)
                .checked(checked)
                .label(label)
                .on_click(move |checked, _, cx| {
                    let checked = *checked;
                    workspace
                        .update(cx, |workspace, cx| {
                            field(workspace, checked);
                            let _ = workspace.settings.save();
                            workspace.refresh_matches(cx);
                        })
                        .ok();
                })
        };

    h_flex()
        .w_full()
        .gap_4()
        .items_center()
        .child(switch(
            "find-regex",
            localization::t("Regular Expression"),
            regex,
            |workspace, on| {
                workspace.settings.find_regex = on;
            },
        ))
        .child(regex_reference)
        .child(switch(
            "find-case",
            localization::t("Ignore Case"),
            !case_sensitive,
            |workspace, on| {
                workspace.settings.find_case_sensitive = !on;
            },
        ))
        .child(switch(
            "find-in-selection",
            localization::t("In Selection"),
            in_selection,
            |workspace, on| {
                workspace.settings.find_in_selection = on;
            },
        ))
        .child(div().flex_1())
        .child(advanced_options)
}

#[cfg(test)]
mod tests {
    use super::{
        append_unique_history, apply_row_selection, highlighter_colors, hsb_components_to_hsl,
        result_message,
    };
    use crate::localization;
    use crate::settings::FIND_HISTORY_LIMIT;

    #[test]
    fn a_plain_click_selects_one_row_and_moves_the_anchor() {
        let visible = vec![0..5, 11..16, 20..24];
        let (selected, anchor) = apply_row_selection(&[], None, 1, false, false, &visible);
        assert_eq!(selected, vec![11..16]);
        assert_eq!(anchor, Some(1));
    }

    #[test]
    fn a_shift_click_selects_the_display_order_span_from_the_anchor() {
        let visible = vec![0..5, 11..16, 20..24];
        let (selected, anchor) = apply_row_selection(
            std::slice::from_ref(&(0..5)),
            Some(0),
            2,
            true,
            false,
            &visible,
        );
        assert_eq!(selected, vec![0..5, 11..16, 20..24]);
        // The anchor stays where the extension started from.
        assert_eq!(anchor, Some(0));
    }

    #[test]
    fn a_backwards_shift_click_extends_upwards_from_the_anchor() {
        let visible = vec![0..5, 11..16, 20..24];
        let (selected, anchor) = apply_row_selection(
            std::slice::from_ref(&(20..24)),
            Some(2),
            0,
            true,
            false,
            &visible,
        );
        assert_eq!(selected, visible);
        assert_eq!(anchor, Some(2));
    }

    #[test]
    fn a_command_click_toggles_a_row_in_the_set() {
        let visible = vec![0..5, 11..16, 20..24];
        let (selected, anchor) =
            apply_row_selection(&[0..5, 11..16], Some(0), 1, false, true, &visible);
        assert_eq!(selected, vec![0..5]);
        assert_eq!(anchor, Some(1));

        let (selected, anchor) = apply_row_selection(&selected, anchor, 1, false, true, &visible);
        assert_eq!(selected, vec![0..5, 11..16]);
        assert_eq!(anchor, Some(1));
    }

    #[test]
    fn a_shift_click_without_an_anchor_behaves_like_a_plain_click() {
        let visible = vec![0..5, 11..16];
        let (selected, anchor) = apply_row_selection(&[], None, 1, true, false, &visible);
        assert_eq!(selected, vec![11..16]);
        assert_eq!(anchor, Some(1));
    }

    #[test]
    fn the_highlighter_sequence_walks_the_hue_wheel_from_the_base() {
        let one = highlighter_colors(1);
        assert_eq!(one.len(), 1);
        assert!((one[0].h - 0.6085).abs() < 1e-4);
        assert_eq!(one[0].a, 0.4);

        // The hue steps by one nth of the wheel; saturation and brightness are
        // held, so every entry decodes to the same HSL pair.
        let four = highlighter_colors(4);
        let (base_hue, saturation, brightness) = (0.6085_f32, 0.9591, 0.9984);
        let (s, l) = hsb_components_to_hsl(saturation, brightness);
        for (index, color) in four.iter().enumerate() {
            let expected_hue = (base_hue + index as f32 / 4.) % 1.;
            assert!((color.h - expected_hue).abs() < 1e-4);
            assert!((color.s - s).abs() < 1e-4);
            assert!((color.l - l).abs() < 1e-4);
            assert_eq!(color.a, 0.4);
        }
    }

    #[test]
    fn appending_to_a_history_deduplicates_moves_to_the_end_and_caps() {
        let history = append_unique_history(Vec::new(), "a".into());
        let history = append_unique_history(history, "b".into());
        assert_eq!(history, vec!["a", "b"]);

        // A repeat moves the entry to the end rather than being ignored.
        let history = append_unique_history(history, "a".into());
        assert_eq!(history, vec!["b", "a"]);

        let mut history = (0..FIND_HISTORY_LIMIT as u32)
            .map(|n| n.to_string())
            .collect::<Vec<_>>();
        history = append_unique_history(history, "new".into());
        assert_eq!(history.len(), FIND_HISTORY_LIMIT);
        assert_eq!(history.first().unwrap(), "1");
        assert_eq!(history.last().unwrap(), "new");
    }

    #[test]
    fn overlapping_groups_paint_with_the_finest_participating_group() {
        // Upstream adds the background attributes in group order, so on the
        // range a finer group shares with group 0 the finer colour wins —
        // "alpha" inside "alpha-123" is group 1's colour, not group 0's.
        use super::capture_owners;
        let owners = capture_owners(9, &[Some(0..9), Some(0..5), Some(5..6), Some(6..9)]);
        assert_eq!(
            owners,
            vec![
                Some(1),
                Some(1),
                Some(1),
                Some(1),
                Some(1),
                Some(2),
                Some(3),
                Some(3),
                Some(3)
            ]
        );
    }

    #[test]
    fn a_group_that_participated_but_fell_out_of_the_fragment_paints_nothing() {
        use super::capture_owners;
        // The third group matched past the fragment's end, and the second did
        // not participate at all.
        let owners = capture_owners(5, &[Some(0..5), Some(0..5), None, Some(8..10)]);
        assert_eq!(owners, vec![Some(1), Some(1), Some(1), Some(1), Some(1)]);
    }

    #[test]
    fn the_hsb_to_hsl_conversion_matches_the_decomposition_output() {
        // The colours the table paints are the conversion's own output of the
        // measured base: a strongly saturated, very light blue.
        let (s, l) = hsb_components_to_hsl(0.9591, 0.9984);
        assert!(s > 0.9 && s <= 1.0);
        assert!((l - 0.9984 * (1. - 0.9591 / 2.)).abs() < 1e-4);
    }

    #[test]
    fn a_current_match_is_reported_as_a_position_not_a_phrase() {
        // Upstream: `"\(index)/\(count)"`. "2 of 3" would be a different string
        // in the same place, and the two are not interchangeable.
        assert_eq!(result_message(3, 2, None), Some(("2/3".to_string(), false)));
    }

    #[test]
    fn a_count_with_no_current_match_is_a_plain_count() {
        // The sentence is translated as a whole, so the language is pinned here
        // rather than left to whatever ran before.
        let _language = localization::pin(localization::Language::English);
        assert_eq!(
            result_message(3, 0, None),
            Some(("3 matches".to_string(), false))
        );
    }

    #[test]
    fn nothing_found_and_nothing_asked_for_are_both_silent() {
        assert_eq!(result_message(0, 0, None), None);
    }

    #[test]
    fn an_error_replaces_the_count_and_is_marked_as_one() {
        assert_eq!(
            result_message(0, 0, Some("Invalid regular expression")),
            Some(("Invalid regular expression".to_string(), true))
        );
    }
}
