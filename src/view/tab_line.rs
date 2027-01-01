use super::colors::snapped;
use super::motion::{GLIDE, stretched};
use super::*;

pub(super) fn guide(
    t: Theme,
    scroll: ScrollHandle,
    active: Option<usize>,
    line: usize,
    animated: bool,
) -> impl IntoElement {
    let buttons = lane_edges(&scroll);
    canvas(
        move |rail, window, cx| {
            let rail = snapped(rail, window);
            let tab = snapped(scroll.bounds_for_item(active?)?, window);
            let area = snapped(scroll.bounds(), window);
            let left = f32::from(tab.left() - area.left());
            let right = f32::from(tab.right() - area.left());
            let (left, right) = stretched(("tab-line", line), (left, right), GLIDE, animated, window, cx);
            let origin = area.left() + px(design::snap(scroll.offset().x.into(), window.scale_factor()));
            let start = (origin + px(left)).max(area.left());
            let end = (origin + px(right)).min(area.right());
            let line = Bounds::from_corners(point(start, rail.top()), point(end, rail.bottom()));
            (end > start).then_some((line, area, lane_edges(&scroll)))
        },
        move |rail, indicator, window, _| {
            let rail = snapped(rail, window);
            window.paint_quad(gpui::fill(rail, t.border));
            let Some((line, area, hidden)) = indicator else {
                return;
            };
            window.paint_smooth_quad(gpui::fill(line, t.text));
            window.with_content_mask(Some(ContentMask::new(line)), |window| {
                for ((edge, button), hidden) in Edge::BOTH.into_iter().zip(buttons).zip(hidden) {
                    if button || hidden {
                        let [solid, shade] = cover(window, area, edge, button, (rail.top(), rail.size.height));
                        window.paint_quad(gpui::fill(solid, t.border));
                        window.paint_quad(gpui::fill(shade, fade(t.border, fade_angle(edge))));
                    }
                }
            });
        },
    )
    .absolute()
    .left_0()
    .right_0()
    .bottom_0()
    .h(px(size::HAIRLINE))
}
