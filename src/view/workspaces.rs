use super::widgets::{measure_weighted, switch};
use super::*;
use crate::input::TextInput;
use crate::shelf::{WorkspaceHover, WorkspacePanel};
use crate::store::{Workspace, WorkspaceId, WorkspaceRemoval};

const TRIGGER_WIDTH: f32 = 144.;
const MENU_WIDTH: f32 = 280.;
const DIALOG_INNER: f32 = MENU_WIDTH - space::XL * 2.;
const VISIBLE_ROWS: f32 = 7.;
const ROW: f32 = size::CHIP;
const DOT: f32 = space::XS;
const OPTION: &str = "workspace-row";
const RENAME_ZONE: &str = "workspace-rename-zone";
const DELETE_ZONE: &str = "workspace-delete-zone";
const INLINE_NAME_LIMIT: usize = 32;

fn main_label(store: &store::Store) -> String {
    let name = store.workspace_name(WorkspaceId::MAIN).unwrap_or(tr().workspace_main);
    if name.chars().count() <= INLINE_NAME_LIMIT {
        return name.to_owned();
    }
    let short: String = name.chars().take(INLINE_NAME_LIMIT).collect();
    format!("{}…", gpui::cut_before_ellipsis(&short))
}

fn delete_title(window: &Window, name: &str) -> (String, bool) {
    let template = tr().workspace_delete_title;
    let full = fill(template, name);
    if measure_weighted(window, &full, text::BODY, FontWeight::SEMIBOLD) <= DIALOG_INNER {
        return (full, false);
    }
    let chars: Vec<char> = name.chars().collect();
    let (mut lo, mut hi) = (1, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let prefix: String = chars.get(..mid).unwrap_or_default().iter().collect();
        let candidate = fill(template, format!("{}…", gpui::cut_before_ellipsis(&prefix)));
        if measure_weighted(window, &candidate, text::BODY, FontWeight::SEMIBOLD) <= DIALOG_INNER {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let prefix: String = chars.get(..lo).unwrap_or_default().iter().collect();
    (fill(template, format!("{}…", gpui::cut_before_ellipsis(&prefix))), true)
}

impl Shelf {
    pub(super) fn workspace_trigger(&self, t: Theme, window: &Window, cx: &mut Context<Self>) -> Div {
        let panel = self.workspace_panel();
        let open = panel.is_some();
        let name = self.store().workspace_name(self.store().workspace()).unwrap_or(tr().workspace_main);
        let label = SharedString::from(name.to_owned());
        let current = measure(window, name, text::BODY);
        let mut tip = if current > TRIGGER_WIDTH { Tip::plain(label.clone()) } else { Tip::plain(tr().workspaces) };
        if self.store().workspaces().len() > 1 {
            tip = tip.line(Tip::muted(tr().workspace_scroll));
        }
        let drag_over = self.session().workspace_hover() == Some(WorkspaceHover::Trigger);
        let color = if open || drag_over { t.text } else { t.muted };
        let regions = self.regions().clone();
        let trigger = div()
            .id("workspace")
            .marked("workspace")
            .relative()
            .h_full()
            .flex()
            .items_center()
            .line_height(rem(line::BODY))
            .text_color(color)
            .hover(move |s| s.text_color(t.text))
            .cursor_pointer()
            .on_click(cx.safe_listener(|shelf, _, window, cx| shelf.toggle_workspaces(window, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.safe_listener(|shelf, _, _, cx| {
                    cx.stop_propagation();
                    shelf.toggle_page(Page::Shelf, cx);
                }),
            )
            .on_scroll_wheel(cx.safe_listener(Shelf::scroll_workspace))
            .when(!open, |d| d.tooltip(hint(t, tip)))
            .child(div().min_w_0().truncate().child(label))
            .child(tiles::probe(move |bounds| regions.set_workspace_trigger(bounds)));
        div()
            .relative()
            .h_full()
            .min_w_0()
            .max_w(rem(TRIGGER_WIDTH))
            .child(trigger)
            .when_some(panel, |d, panel| d.child(self.workspace_popup(t, panel, window, cx)))
    }

    fn workspace_popup(&self, t: Theme, panel: &WorkspacePanel, window: &Window, cx: &mut Context<Self>) -> Div {
        let drag_anchor = match panel {
            WorkspacePanel::List { drag_anchor, .. } => *drag_anchor,
            WorkspacePanel::Name { .. } | WorkspacePanel::Delete { .. } => None,
        };
        let content = match panel {
            WorkspacePanel::List { scroll, chosen, .. } => self.workspace_rows(t, *chosen, scroll, window, cx),
            WorkspacePanel::Name { target, input, .. } => self.workspace_form(t, *target, input, cx),
            WorkspacePanel::Delete { id, contents } => self.workspace_confirmation(t, *id, *contents, window, cx),
        };
        let regions = self.regions().clone();
        let popup = div()
            .id("workspace-menu")
            .marked("workspace-menu")
            .relative()
            .w(rem(MENU_WIDTH))
            .rounded(rem(radius::LARGE))
            .border_1()
            .border_color(t.border_strong)
            .bg(t.surface)
            .occlude()
            .on_mouse_down_out(cx.safe_listener(|shelf, _, _, cx| shelf.dismiss_menu(cx)))
            .child(content)
            .child(tiles::probe(move |bounds| regions.set_workspace_menu(bounds)));
        div()
            .absolute()
            .map(|d| match drag_anchor {
                Some(offset) => d.left(offset),
                None => d.left_full(),
            })
            .ml(rem(space::S))
            .top(rem(space::XL))
            .child(
                deferred(
                    anchored().anchor(gpui::Anchor::TopLeft).snap_to_window_with_margin(px(space::XS)).child(popup),
                )
                .with_priority(1),
            )
    }

    fn workspace_rows(
        &self,
        t: Theme,
        chosen: Option<WorkspaceId>,
        scroll: &ScrollHandle,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let rows = self.store().workspaces().iter().map(|space| self.workspace_row(t, space, chosen, window, cx));
        let list = div()
            .id("workspace-list")
            .marked("workspace-list")
            .max_h(rem(VISIBLE_ROWS * ROW))
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(scroll)
            .children(rows);
        let drag_lit = self.session().workspace_hover() == Some(WorkspaceHover::New);
        let regions = self.regions().clone();
        let add = div()
            .id("workspace-new")
            .marked("workspace-new")
            .relative()
            .h(rem(ROW))
            .flex()
            .items_center()
            .px(rem(space::M))
            .gap(rem(space::M))
            .rounded(rem(radius::SMALL))
            .text_color(t.muted)
            .cursor_pointer()
            .when(drag_lit, |d| d.bg(t.hover).text_color(t.text))
            .hover(move |s| s.bg(t.hover).text_color(t.text))
            .child(tiles::probe(move |bounds| regions.set_workspace_new(bounds)))
            .child(icon("plus", t.accent_text, glyph::S))
            .child(tr().workspace_new)
            .on_click(cx.safe_listener(|shelf, _, window, cx| shelf.name_workspace(None, window, cx)));
        div()
            .flex()
            .flex_col()
            .p(rem(space::XS))
            .gap(rem(space::XS))
            .child(list)
            .child(div().h(px(size::HAIRLINE)).bg(t.border))
            .child(add)
    }

    fn workspace_row(
        &self,
        t: Theme,
        space: &Workspace,
        chosen: Option<WorkspaceId>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let id = space.id();
        let current = id == self.store().workspace();
        let drag_lit = self.session().workspace_hover() == Some(WorkspaceHover::Row(id));
        let key_lit = chosen == Some(id);
        let lit = key_lit || drag_lit;
        let pointer = chosen.is_none() && !drag_lit;
        let mark = SharedString::from(format!("workspace-pick:{id}"));
        let label = SharedString::from(space.name().to_owned());
        let indicator =
            div().size(rem(glyph::S)).flex_shrink_0().flex().items_center().justify_center().child(if current {
                icon("check", t.accent_text, glyph::S).into_any_element()
            } else {
                div()
                    .size(rem(DOT))
                    .rounded_full()
                    .bg(if lit { t.faint } else { t.border_strong })
                    .when(pointer, |d| d.group_hover(OPTION, move |s| s.bg(t.faint)))
                    .into_any_element()
            });
        let tools = if id.is_main() { size::BUTTON } else { size::BUTTON * 2. };
        let text_room = MENU_WIDTH - space::XS * 2. - space::M * 3. - space::XS - glyph::S - tools;
        let clipped = measure(window, space.name(), text::BODY) > text_room;
        let tip = if id.is_main() {
            Some(if clipped {
                Tip::plain(label.clone()).line(Tip::muted(tr().workspace_template))
            } else {
                Tip::plain(tr().workspace_template)
            })
        } else if clipped {
            Some(Tip::plain(label.clone()))
        } else {
            None
        };
        let text = div()
            .id(SharedString::from(format!("workspace-text:{id}")))
            .flex_1()
            .min_w_0()
            .truncate()
            .child(label)
            .when_some(tip, |d, tip| d.tooltip(hint(t, tip)));
        let lead = div().flex_1().min_w_0().flex().items_center().gap(rem(space::M)).child(indicator).child(text);
        let regions = self.regions().clone();
        div()
            .id(mark.clone())
            .marked(mark)
            .relative()
            .group(OPTION)
            .h(rem(ROW))
            .flex_shrink_0()
            .pl(rem(space::M))
            .flex()
            .items_center()
            .gap(rem(space::XS))
            .rounded(rem(radius::SMALL))
            .text_color(if current || lit { t.text } else { t.muted })
            .cursor_pointer()
            .when(lit, |d| d.bg(t.hover))
            .when(pointer, |d| d.hover(move |s| s.bg(t.hover).text_color(t.text)))
            .child(lead)
            .child(self.workspace_tools(t, id, key_lit, pointer, cx))
            .child(tiles::probe(move |bounds| regions.add_workspace_row(bounds, id)))
            .on_mouse_move(cx.safe_listener(|shelf, _, _, cx| shelf.workspace_pointer_moved(cx)))
            .on_click(cx.safe_listener(move |shelf, _, window, cx| shelf.switch_workspace(id, window, cx)))
    }

    fn workspace_tools(
        &self,
        t: Theme,
        id: WorkspaceId,
        lit: bool,
        pointer: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let rename = SharedString::from(format!("workspace-rename:{id}"));
        let delete = SharedString::from(format!("workspace-delete:{id}"));
        let rename_right = if id.is_main() { space::XS } else { 0. };
        div()
            .id(SharedString::from(format!("workspace-tools:{id}")))
            .h_full()
            .flex()
            .flex_shrink_0()
            .items_center()
            .when(!lit, |d| d.invisible())
            .when(pointer, |d| d.group_hover(OPTION, |s| s.visible()))
            .child(
                workspace_tool(
                    t,
                    rename.clone(),
                    RENAME_ZONE,
                    "rename",
                    tr().workspace_rename,
                    (space::XS, rename_right),
                )
                .marked(rename)
                .on_click(cx.safe_listener(move |shelf, _, window, cx| {
                    cx.stop_propagation();
                    shelf.name_workspace(Some(id), window, cx);
                })),
            )
            .when(!id.is_main(), |d| {
                d.child(
                    workspace_tool(t, delete.clone(), DELETE_ZONE, "trash", tr().workspace_delete, (0., space::XS))
                        .marked(delete)
                        .on_click(cx.safe_listener(move |shelf, _, _, cx| {
                            cx.stop_propagation();
                            shelf.ask_delete_workspace(id, cx);
                        })),
                )
            })
    }

    fn workspace_form(
        &self,
        t: Theme,
        target: Option<WorkspaceId>,
        input: &Entity<TextInput>,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = input.read(cx).text();
        let ready = self.store().workspace_name_available(name, target);
        let title = if target.is_some() { tr().workspace_rename } else { tr().workspace_new };
        let action = if target.is_some() { tr().save } else { tr().workspace_create };
        let save = text_button(t, "workspace-save", action, Look::primary_when(ready))
            .marked("workspace-save")
            .when(ready, |d| d.on_click(cx.safe_listener(|shelf, _, window, cx| shelf.submit_workspace(window, cx))));
        let duplicate = !ready && !name.trim().is_empty();
        workspace_dialog(t, title, None)
            .child(div().marked("workspace-name").child(input.clone()))
            .when(duplicate, |d| d.child(workspace_detail(t.danger, tr().workspace_duplicate)))
            .when(!duplicate && target.is_none(), |d| {
                d.child(workspace_detail(t.muted, fill(tr().workspace_copy, main_label(self.store()))))
            })
            .child(workspace_buttons(t, save, cx))
    }

    fn workspace_confirmation(
        &self,
        t: Theme,
        id: WorkspaceId,
        contents: WorkspaceRemoval,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = self.store().workspace_name(id).unwrap_or_default();
        let (title, clipped) = delete_title(window, name);
        let has_contents = self.workspace_has_contents(id);
        let delete_contents = contents == WorkspaceRemoval::Delete;
        let loses_files = delete_contents
            && !self.store().settings().recycle
            && self.store().items_in(id).iter().any(Item::only_in_storage);
        let next = if delete_contents { WorkspaceRemoval::Move } else { WorkspaceRemoval::Delete };
        let (detail_color, detail): (Rgba, SharedString) = if !has_contents {
            (t.muted, tr().workspace_tiles_gone.into())
        } else if !delete_contents {
            (t.muted, fill(tr().workspace_move, main_label(self.store())).into())
        } else if loses_files {
            (t.danger, tr().remove_confirm.into())
        } else {
            (t.muted, tr().workspace_delete_all.into())
        };
        let delete = text_button(t, "workspace-confirm", tr().delete, Look::Danger)
            .marked("workspace-confirm")
            .on_click(cx.safe_listener(|shelf, _, window, cx| shelf.delete_workspace(window, cx)));
        workspace_dialog(t, title, clipped.then(|| name.to_owned()))
            .when(has_contents, |d| {
                d.child(
                    div()
                        .id("workspace-removal")
                        .marked("workspace-removal")
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(rem(space::M))
                        .cursor_pointer()
                        .on_click(cx.safe_listener(move |shelf, _, _, cx| shelf.set_workspace_removal(next, cx)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(rem(text::SMALL))
                                .line_height(rem(line::SMALL))
                                .child(tr().workspace_delete_contents),
                        )
                        .child(switch(t, "workspace-delete-contents", delete_contents, self.animation_effects())),
                )
            })
            .child(workspace_detail(detail_color, detail))
            .child(workspace_buttons(t, delete, cx))
    }
}

fn workspace_tool(
    t: Theme,
    id: SharedString,
    zone: &'static str,
    name: &'static str,
    tip: &'static str,
    (left, right): (f32, f32),
) -> Stateful<Div> {
    div()
        .id(id)
        .group(zone)
        .h_full()
        .pl(rem(left))
        .pr(rem(right))
        .flex()
        .flex_shrink_0()
        .items_center()
        .cursor_pointer()
        .tooltip(hint(t, tip))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .id("face")
                .size(rem(size::BUTTON))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(rem(radius::SMALL))
                .group_hover(zone, move |s| s.bg(t.bg))
                .child(icon(name, t.muted, glyph::M)),
        )
}

fn workspace_dialog(t: Theme, title: impl Into<SharedString>, tip: Option<String>) -> Div {
    div().px(rem(space::XL)).pt(rem(space::M)).pb(rem(space::XL)).flex().flex_col().gap(rem(space::M)).child(
        div()
            .id("workspace-heading")
            .marked("workspace-heading")
            .min_w_0()
            .truncate()
            .line_height(rem(line::BODY))
            .font_weight(FontWeight::SEMIBOLD)
            .child(title.into())
            .when_some(tip, |d, tip| d.tooltip(hint(t, tip))),
    )
}

fn workspace_detail(color: Rgba, text: impl Into<SharedString>) -> Div {
    div()
        .marked("workspace-detail")
        .text_size(rem(text::SMALL))
        .line_height(rem(line::SMALL))
        .text_color(color)
        .child(text.into())
}

fn workspace_buttons(t: Theme, action: Stateful<Div>, cx: &mut Context<Shelf>) -> Div {
    div()
        .marked("workspace-buttons")
        .flex()
        .gap(rem(space::S))
        .child(
            text_button(t, "workspace-cancel", tr().cancel, Look::Plain)
                .marked("workspace-cancel")
                .on_click(cx.safe_listener(|shelf, _, window, cx| shelf.cancel_workspace_edit(window, cx))),
        )
        .child(action)
}
