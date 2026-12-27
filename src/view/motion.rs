use super::widgets::icon;
use crate::icons::motion;
use gpui::{prelude::*, *};
use std::time::Duration;

const DRAW: Duration = Duration::from_millis(320);
const TURN: Duration = Duration::from_millis(160);
const HALF_TURN: f32 = 0.5;
const FADE: SpringConfig = SpringConfig::new(1600., 80., 1.);

pub(super) fn drawn(glyph: Svg, id: impl Into<ElementId>, name: &'static str, animated: bool) -> AnyElement {
    if !animated {
        return glyph.into_any_element();
    }
    glyph
        .with_animation(id, Animation::new(DRAW), move |glyph, progress| glyph.path(motion::path(name, progress)))
        .into_any_element()
}

fn follow<E: IntoElement + 'static>(
    element: E,
    id: &'static str,
    active: bool,
    animated: bool,
    apply: impl FnOnce(E, f32) -> E + 'static,
) -> impl IntoElement {
    let playback = if animated { SpringPlayback::Running } else { SpringPlayback::Completed };
    let spring = SpringAnimation::new(FADE).to(if active { 1. } else { 0. }).playback(playback);
    element.with_spring(id, spring, move |element, level: f32| apply(element, level.clamp(0., 1.)))
}

pub(super) fn faded_in<E: Styled + IntoElement + 'static>(
    element: E,
    id: &'static str,
    shown: bool,
    animated: bool,
) -> impl IntoElement {
    follow(element, id, shown, animated, |element, level| element.opacity(level))
}

pub(super) fn tinted(
    glyph: Svg,
    id: &'static str,
    active: bool,
    (rest, lit): (Rgba, Rgba),
    animated: bool,
) -> impl IntoElement {
    follow(glyph, id, active, animated, move |glyph, level| {
        glyph.text_color(rest.blend(Rgba { a: lit.a * level, ..lit }))
    })
}

pub(super) fn chevron(id: &'static str, open: bool, color: Rgba, size: f32, animated: bool) -> AnyElement {
    let glyph = icon("chevron", color, size);
    if !open {
        return glyph.into_any_element();
    }
    let turned = |glyph: Svg, progress: f32| {
        glyph.with_transformation(Transformation::rotate(percentage(HALF_TURN * progress)))
    };
    if !animated {
        return turned(glyph, 1.).into_any_element();
    }
    glyph.with_animation(id, Animation::new(TURN).with_easing(ease_out_quint()), turned).into_any_element()
}
