use super::super::widgets::{
    Finder, Look, Marked, edge_reach, highlighted, hint, icon, measure, section, text_button, unmatched,
    zoned_row_button,
};
use super::group;
use crate::design::{glyph, line, rem, size, space, text};
use crate::i18n::tr;
use crate::shelf::{SafeListener, Shelf};
use crate::theme::Theme;
use gpui::{prelude::*, *};
use std::path::Path;

const WATCHED_HEIGHT: f32 = size::BUTTON + space::S * 2.;
const WATCHED_BUTTON_REACH: Edges<f32> = edge_reach(WATCHED_HEIGHT, space::XS, space::L);
const WATCHED_CHROME: f32 =
    space::PAGE * 2. + size::HAIRLINE * 2. + space::L * 2. + space::M * 2. + glyph::S + size::BUTTON;

struct Row<'a> {
    window: &'a Window,
    room: f32,
    last: usize,
    missed: bool,
}

impl Shelf {
    pub(super) fn folders_section(
        &self,
        t: Theme,
        window: &Window,
        width: f32,
        query: Finder,
        cx: &mut Context<Self>,
    ) -> Div {
        let found = query.locate(tr().watch_folders, tr().watch_folders_hint);
        let missed = found.is_none();
        let highlight = query.highlight(!missed);
        let (title, detail) = found.unwrap_or_default();
        let watched = self.store().watched();
        let header = div()
            .relative()
            .when(missed, unmatched)
            .children(query.hit(!missed))
            .pt(rem(space::XS))
            .flex()
            .items_center()
            .justify_between()
            .gap(rem(space::APART))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(rem(space::SUBTITLE))
                    .child(highlighted(t, tr().watch_folders, &title, highlight))
                    .child(div().text_size(rem(text::SMALL)).text_color(t.muted).child(highlighted(
                        t,
                        tr().watch_folders_hint,
                        &detail,
                        highlight,
                    ))),
            )
            .child(
                text_button(t, "watch-folder", tr().watch_add, Look::Plain)
                    .marked("watch-folder")
                    .on_click(cx.safe_listener(|shelf, _, _, cx| shelf.watch_folder(cx))),
            );
        let list = (!watched.is_empty()).then(|| {
            let row = Row { window, room: width - WATCHED_CHROME, last: watched.len() - 1, missed };
            group(t).children(
                watched.iter().enumerate().map(|(index, entry)| self.watched_row(t, index, entry.path(), &row, cx)),
            )
        });
        section(t, tr().section_folders).child(div().flex().flex_col().gap(rem(space::M)).child(header).children(list))
    }

    fn watched_row(
        &self,
        t: Theme,
        index: usize,
        folder: &Path,
        row: &Row,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let full = folder.display().to_string();
        let open = full.clone();
        let target = folder.to_path_buf();
        let clipped = measure(row.window, &full, text::SMALL) > row.room;
        div()
            .id(("watched-folder", index))
            .marked(format!("watched:{index}"))
            .when(row.missed, unmatched)
            .px(rem(space::L))
            .py(rem(space::S))
            .flex()
            .items_center()
            .gap(rem(space::M))
            .when(index < row.last, |d| d.border_b_1().border_color(t.border))
            .text_size(rem(text::SMALL))
            .line_height(rem(line::SMALL))
            .cursor_pointer()
            .hover(move |s| s.bg(t.hover))
            .when(clipped, |d| d.tooltip(hint(t, full.clone())))
            .on_click(cx.safe_listener(move |shelf, _, _, _| shelf.open_link(open.clone())))
            .child(icon("folder", t.muted, glyph::S))
            .child(div().flex_1().min_w_0().truncate().child(full))
            .child(
                zoned_row_button(t, ("unwatch", index), "close", tr().watch_remove, WATCHED_BUTTON_REACH)
                    .marked(format!("unwatch:{index}"))
                    .on_click(cx.safe_listener(move |shelf, _, _, cx| {
                        cx.stop_propagation();
                        shelf.unwatch_folder(&target, cx);
                    })),
            )
    }
}
