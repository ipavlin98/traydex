use std::ops::Range;
use windows::Win32::{
    Foundation::{POINT, RECT},
    UI::WindowsAndMessaging::*,
};

pub(super) fn region(point: POINT, title: i32, leading: Range<i32>, trailing: i32) -> u32 {
    if point.y < title && !leading.contains(&point.x) && point.x < trailing { HTCAPTION } else { HTCLIENT }
}

pub(super) fn edge_code(left: i32, top: i32, right: i32, bottom: i32, grip: i32, corner: i32) -> Option<u32> {
    let near = |d: i32, limit: i32| d < limit;
    let code = match (near(left, grip), near(right, grip), near(top, grip), near(bottom, grip)) {
        (false, false, false, false) => return None,
        _ if near(left, corner) && near(top, corner) => HTTOPLEFT,
        _ if near(right, corner) && near(top, corner) => HTTOPRIGHT,
        _ if near(left, corner) && near(bottom, corner) => HTBOTTOMLEFT,
        _ if near(right, corner) && near(bottom, corner) => HTBOTTOMRIGHT,
        (_, _, true, _) => HTTOP,
        (_, _, _, true) => HTBOTTOM,
        _ => return None,
    };
    Some(code)
}

pub(super) fn edge(start: i32, end: i32, low: i32, high: i32, threshold: i32) -> i32 {
    if (start - low).abs() <= threshold {
        low - start
    } else if (end - high).abs() <= threshold {
        high - end
    } else {
        0
    }
}

pub(super) fn stretch(
    start: RECT,
    edge: u32,
    (dx, dy): (i32, i32),
    work: impl FnOnce(&RECT) -> Option<RECT>,
    threshold: i32,
    (min_width, min_height): (i32, i32),
) -> RECT {
    let left = matches!(edge, WMSZ_LEFT | WMSZ_TOPLEFT | WMSZ_BOTTOMLEFT);
    let right = matches!(edge, WMSZ_RIGHT | WMSZ_TOPRIGHT | WMSZ_BOTTOMRIGHT);
    let top = matches!(edge, WMSZ_TOP | WMSZ_TOPLEFT | WMSZ_TOPRIGHT);
    let bottom = matches!(edge, WMSZ_BOTTOM | WMSZ_BOTTOMLEFT | WMSZ_BOTTOMRIGHT);
    let mut next = RECT {
        left: start.left + if left { dx } else { 0 },
        right: start.right + if right { dx } else { 0 },
        top: start.top + if top { dy } else { 0 },
        bottom: start.bottom + if bottom { dy } else { 0 },
    };
    let work = work(&next);
    let snap = |from: &mut i32, to: &mut i32, lo: bool, hi: bool, limits: Option<(i32, i32)>, min: i32| {
        if let Some((w_lo, w_hi)) = limits {
            if lo && (w_lo - *from).abs() <= threshold {
                *from = w_lo;
            }
            if hi && (w_hi - *to).abs() <= threshold {
                *to = w_hi;
            }
        }
        if *to - *from < min {
            if lo {
                *from = *to - min;
            } else {
                *to = *from + min;
            }
        }
    };
    snap(&mut next.left, &mut next.right, left, right, work.map(|w| (w.left, w.right)), min_width);
    snap(&mut next.top, &mut next.bottom, top, bottom, work.map(|w| (w.top, w.bottom)), min_height);
    next
}

pub(super) fn beside(cursor: POINT, work: RECT, (width, height): (i32, i32), gap: i32) -> (i32, i32) {
    let right = cursor.x + gap;
    let left = cursor.x - gap - width;
    let x = if right + width <= work.right {
        right
    } else if left >= work.left {
        left
    } else if cursor.x - work.left > work.right - cursor.x {
        work.left
    } else {
        (work.right - width).max(work.left)
    };
    let y = (cursor.y - height / 2).min(work.bottom - height).max(work.top);
    (x, y)
}

pub(super) fn anchored(start: i32, end: i32, low: i32, high: i32, size: i32) -> i32 {
    let tolerance = 2;
    let at_low = (start - low).abs() <= tolerance;
    let at_high = (end - high).abs() <= tolerance;
    let keep_high = at_high || (!at_low && (start + end) / 2 > (low + high) / 2);
    if keep_high { end - size } else { start }
}
