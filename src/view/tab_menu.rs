use super::widgets::{disabled_button, inset, switch};
use super::*;
use crate::store::{Expiry, Sort};

const ROW: f32 = size::CONTROL;
const GLYPH_BUTTON: &str = "glyph-button";

type Step = fn(&mut Shelf, Filter, bool, &mut Context<Shelf>);
type Reset = fn(&mut Shelf, Filter, &mut Context<Shelf>);

struct Stepper {
    id: &'static str,
    label: &'static str,
    value: &'static str,
    width: f32,
    back: bool,
    forward: bool,
    step: Step,
    reset: Option<Reset>,
}

fn sort_label(sort: Sort) -> &'static str {
    match sort {
        Sort::New => tr().sort_new,
        Sort::Name => tr().sort_name,
        Sort::Size => tr().sort_size,
    }
}

fn expiry_label(expiry: Expiry) -> &'static str {
    match expiry {
        Expiry::Never => tr().expiry_never,
        Expiry::Day => tr().expiry_day,
        Expiry::Week => tr().expiry_week,
        Expiry::Month => tr().expiry_month,
    }
}

fn glyph_button(t: Theme, id: SharedString, name: &'static str, tip: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .group(GLYPH_BUTTON)
        .size(rem(size::BUTTON))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .tooltip(hint(t, tip))
        .child(icon(name, t.muted, glyph::M).group_hover(GLYPH_BUTTON, move |s| s.text_color(t.text)))
}

fn row(label: &'static str) -> Div {
    div().h(rem(ROW)).flex().items_center().justify_between().gap(rem(space::X3L)).child(label)
}

impl Shelf {
    pub(super) fn tab_menu(&self, t: Theme, filter: Filter, window: &Window, cx: &mut Context<Self>) -> Div {
        let pinned = self.store().pinned_tab() == Some(filter);
        let labels = Sort::ALL.map(sort_label).into_iter().chain(Expiry::ALL.map(expiry_label));
        let width = labels.map(|label| measure(window, label, text::SMALL)).fold(0., f32::max).ceil();
        let sorting = self.store().tab_sort(filter);
        let sort = Stepper {
            id: "tab-sort",
            label: tr().tab_sort,
            value: sort_label(sorting),
            width,
            back: true,
            forward: true,
            step: Shelf::step_tab_sort,
            reset: (sorting != Sort::default()).then_some(Shelf::reset_tab_sort),
        };
        let expiry = self.store().tab_expiry(filter);
        let expires = Stepper {
            id: "tab-expiry",
            label: tr().tab_expiry,
            value: expiry_label(expiry),
            width,
            back: expiry.step(false).is_some(),
            forward: expiry.step(true).is_some(),
            step: Shelf::step_tab_expiry,
            reset: (expiry != Expiry::default()).then_some(Shelf::reset_tab_expiry),
        };
        let due = self.store().expired().len();
        let menu = div()
            .id("tab-menu")
            .marked("tab-menu")
            .py(rem(space::XS))
            .px(rem(space::XL))
            .flex()
            .flex_col()
            .rounded(rem(radius::LARGE))
            .border_1()
            .border_color(t.border_strong)
            .bg(t.surface)
            .whitespace_nowrap()
            .text_size(rem(text::SMALL))
            .text_color(t.text)
            .occlude()
            .on_mouse_down_out(cx.safe_listener(|shelf, _, _, cx| shelf.dismiss_menu(cx)))
            .child(
                row(tr().tab_first).child(
                    switch(t, "tab-first", pinned)
                        .on_click(cx.safe_listener(move |shelf, _, _, cx| shelf.toggle_tab_pin(filter, cx))),
                ),
            )
            .child(div().h(px(size::HAIRLINE)).mx(rem(space::XS - space::XL)).my(rem(space::XS)).bg(t.border))
            .child(self.stepper(t, filter, sort, cx))
            .when(filter != Filter::Notes, |d| {
                d.child(self.stepper(t, filter, expires, cx)).when(due > 0, |d| {
                    d.child(
                        div()
                            .marked("tab-expiry-due")
                            .pb(rem(space::XS))
                            .text_size(rem(text::CAPTION))
                            .line_height(rem(line::CAPTION))
                            .text_color(t.muted)
                            .child(fill(tr().expiry_due, due)),
                    )
                })
            });
        div().absolute().top_full().left_0().mt(rem(space::M)).child(
            deferred(anchored().anchor(gpui::Anchor::TopLeft).snap_to_window_with_margin(px(space::XS)).child(menu))
                .with_priority(1),
        )
    }

    fn stepper(&self, t: Theme, filter: Filter, stepper: Stepper, cx: &mut Context<Self>) -> Div {
        let Stepper { id, label, value, width, back, forward, step, reset } = stepper;
        let arrow = |next: bool, enabled: bool, cx: &mut Context<Self>| {
            let (side, glyph, tip) = if next {
                ("next", "chevron-right", tr().next)
            } else {
                ("previous", "chevron-left", tr().previous)
            };
            let id = SharedString::from(format!("{id}-{side}"));
            let button = if enabled {
                glyph_button(t, id.clone(), glyph, tip)
                    .on_click(cx.safe_listener(move |shelf, _, _, cx| step(shelf, filter, next, cx)))
            } else {
                disabled_button(t, id.clone(), glyph)
            };
            button.marked(id)
        };
        let restore = reset.map(|reset| {
            let id = SharedString::from(format!("{id}-reset"));
            icon_button(t, id.clone(), "reset", tr().shortcut_reset, false)
                .marked(id)
                .on_click(cx.safe_listener(move |shelf, _, _, cx| reset(shelf, filter, cx)))
        });
        let edge = (size::BUTTON - glyph::M) / 2. + inset("chevron-left", glyph::M);
        let control = div()
            .id(id)
            .flex()
            .items_center()
            .mr(rem(-edge))
            .on_scroll_wheel(cx.safe_listener(move |shelf, event: &ScrollWheelEvent, _, cx| {
                cx.stop_propagation();
                if let Some(next) = shelf.wheel_step(event) {
                    step(shelf, filter, next, cx);
                }
            }))
            .child(div().size(rem(size::BUTTON)).flex_shrink_0().children(restore))
            .child(arrow(false, back, cx))
            .child(div().marked(format!("{id}-value")).w(rem(width)).text_center().child(value))
            .child(arrow(true, forward, cx));
        row(label).child(control)
    }
}
