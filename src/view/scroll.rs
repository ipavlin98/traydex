use crate::design::scaled;
use crate::glide::Glide;
use gpui::{
    Along, App, Axis, DispatchPhase, Entity, HitboxBehavior, IntoElement, ScrollHandle, ScrollWheelEvent,
    Styled, Window, canvas, px,
};

const MIN_SPEED: f32 = 320.;

pub(super) fn glide(id: &'static str, handle: ScrollHandle) -> impl IntoElement {
    glide_with(Axis::Vertical, handle, kept(id))
}

pub(super) fn glide_sideways(id: &'static str, handle: ScrollHandle) -> impl IntoElement {
    glide_with(Axis::Horizontal, handle, kept(id))
}

pub(super) fn glide_lane(handle: ScrollHandle, state: Entity<Glide>) -> impl IntoElement {
    glide_with(Axis::Horizontal, handle, move |_, _| state)
}

fn kept(id: &'static str) -> impl FnOnce(&mut Window, &mut App) -> Entity<Glide> {
    move |window, cx| window.use_keyed_state(id, cx, |_, _| Glide::default())
}

fn glide_with(
    axis: Axis,
    handle: ScrollHandle,
    state: impl FnOnce(&mut Window, &mut App) -> Entity<Glide> + 'static,
) -> impl IntoElement {
    let listened = handle.clone();
    canvas(
        move |bounds, window, cx| {
            let state = state(window, cx);
            let speed = f32::from(scaled(MIN_SPEED, window));
            let now = cx.background_executor().now();
            let offset = handle.offset();
            let (next, moving) =
                state.update(cx, |glide, _| (glide.step(offset.along(axis), now, speed), glide.moving()));
            if let Some(next) = next {
                handle.set_offset(offset.apply_along(axis, |_| next));
            }
            if moving {
                window.request_animation_frame();
            }
            (window.insert_hitbox(bounds, HitboxBehavior::Normal), state)
        },
        move |_, (hitbox, state), window, _| {
            let view = window.current_view();
            let line = window.line_height();
            window.on_mouse_event(move |event: &ScrollWheelEvent, phase, window, cx| {
                let max = listened.max_offset().along(axis);
                if phase != DispatchPhase::Capture || !hitbox.should_handle_scroll(window) || max <= px(0.) {
                    return;
                }
                cx.stop_propagation();
                let turned = event.delta.pixel_delta(line);
                let delta = if axis == Axis::Horizontal && turned.x != px(0.) { turned.x } else { turned.y };
                state.update(cx, |glide, _| glide.wheel(listened.offset().along(axis), max, delta));
                cx.notify(view);
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
