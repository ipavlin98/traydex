use super::widgets::icon;
use crate::icons::motion;
use gpui::{prelude::*, *};
use std::time::Duration;

const DRAW: Duration = Duration::from_millis(320);
const TURN: Duration = Duration::from_millis(160);
const HALF_TURN: f32 = 0.5;

pub(super) fn drawn(glyph: Svg, id: impl Into<ElementId>, name: &'static str, animated: bool) -> AnyElement {
    if !animated {
        return glyph.into_any_element();
    }
    glyph
        .with_animation(id, Animation::new(DRAW), move |glyph, progress| glyph.path(motion::path(name, progress)))
        .into_any_element()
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
