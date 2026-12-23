use super::*;
use crate::store::Meta;
use crate::view::items::fitted_detail;

const WIDTH: f32 = 348.;
const BADGE: f32 = size::ROW_BADGE;
const LEAD: f32 = BADGE + space::M;

#[derive(Clone)]
pub(in crate::view) struct ItemHint {
    pub theme: Theme,
    pub picture: Option<ImageSource>,
    pub icon: &'static str,
    pub title: Tip,
    pub meta: Option<Meta>,
    pub keys: Option<Tip>,
}

impl Render for ItemHint {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let limit = WIDTH.min(units(window.viewport_size().width, window) - 2. * space::XS);
        let room = limit - HINT_FRAME;
        let (title_width, title) = hint_lines(t, &self.title, 0, room - LEAD, window);
        let detail = self.meta.as_ref().map(|meta| fitted_detail(meta, HINT_TEXT, room - LEAD, window));
        let detail_width = detail.as_ref().map_or(0., |detail| measure(window, detail, HINT_TEXT));
        let keys = self.keys.as_ref().map(|keys| hint_lines(t, keys, 1, room, window));
        let keys_width = keys.as_ref().map_or(0., |(width, _)| *width);
        let widest = keys_width.max(LEAD + title_width.max(detail_width));
        let detail = detail.filter(|detail| !detail.is_empty()).map(|detail| {
            div()
                .marked("hint-detail")
                .whitespace_nowrap()
                .text_color(t.muted)
                .when(detail_width > room - LEAD, |d| d.truncate())
                .child(detail)
        });
        hint_frame(t, widest, limit, window)
            .py(rem(HINT_PADDING))
            .gap(rem(space::S))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rem(space::M))
                    .child(picture_badge(t, self.picture.clone(), self.icon, BADGE).marked("hint-badge"))
                    .child(
                        div().flex_1().min_w_0().flex().flex_col().gap(rem(space::X2S)).child(title).children(detail),
                    ),
            )
            .children(keys.map(|(_, lines)| lines))
    }
}
