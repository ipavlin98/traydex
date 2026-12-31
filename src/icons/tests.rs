use super::*;

fn load(name: &str) -> Option<String> {
    Assets.load(name).expect("load").map(|bytes| String::from_utf8(bytes.into_owned()).expect("utf8"))
}

#[test]
fn named_shapes_become_svg() {
    let svg = load("folder").expect("folder");
    assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
    assert!(svg.contains("stroke='white'"));
    assert!(load("brand").expect("brand").contains("viewBox='8 8 48 48'"));
    assert!(load("no-such-icon").is_none());
    let inline = "<svg xmlns='http://www.w3.org/2000/svg'><path d='M1 1h2'/></svg>";
    assert_eq!(load(inline).as_deref(), Some(inline), "a plugin icon comes as its own markup");
    assert!(Assets.list("").expect("list").is_empty());
}

#[test]
fn progress_ring_reflects_percent() {
    let empty = load("ring-0").expect("ring");
    assert!(empty.contains("stroke-opacity='0'"));
    let full = load("ring-100").expect("ring");
    let over = load("ring-250").expect("ring");
    assert_eq!(full, over);
    assert!(!full.contains("stroke-opacity"));
    let half = load("ring-50").expect("ring");
    let length = std::f32::consts::TAU * RING_RADIUS;
    assert!(half.contains(&format!("stroke-dasharray='{:.2} {length:.2}'", length / 2.)));
    assert!(load("ring-track").expect("track").contains(&format!("r='{RING_RADIUS}'")));
    assert!(load("ring-").is_none());
    assert!(load("ring-x").is_none());
    assert!(load("ring--5").is_none());
}

fn mask(svg: &str) -> Vec<u8> {
    mask_at(svg, 20)
}

fn mask_at(svg: &str, device: i32) -> Vec<u8> {
    let side = gpui::DevicePixels(device * 2);
    gpui::svg_icon_mask(svg.as_bytes(), gpui::size(side, side)).expect("rasterized").1
}

fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.abs_diff(*y) <= 8)
}

#[test]
fn notice_icons_draw_in_from_nothing_to_the_resting_icon() {
    let empty = mask("<svg xmlns='http://www.w3.org/2000/svg' width='24' height='24'/>");
    for name in ["check", "alert"] {
        let first = load(&motion::path(name, 0.)).expect("first frame");
        assert!(same(&mask(&first), &empty), "{name} starts from an empty frame");
        let middle = load(&motion::path(name, 0.5)).expect("middle frame");
        assert!(!same(&mask(&middle), &empty), "{name} is partly drawn in the middle");
        let resting = mask(&load(name).expect("resting icon"));
        assert!(!same(&mask(&middle), &resting), "{name} isn't complete in the middle");
        let late = load("motion:NAME:24".replace("NAME", name).as_str()).expect("complete frame");
        assert!(same(&mask(&late), &resting), "{name} ends as the resting icon");
        assert_eq!(motion::path(name, 1.), name);
    }
    assert!(load("motion:settings:3").is_none());
}

fn moved(name: &str, device: i32) -> Option<i32> {
    let plain = mask_at(&stroked(shape(name).expect("a line icon"), 0.), device);
    let shown = mask_at(&load(name).expect("icon"), device);
    let side = device as usize * 2;
    (-2..=2).find(|pixels: &i32| {
        shown.iter().enumerate().all(|(at, alpha)| {
            let from = (at % side) as i32 - pixels * 2;
            let source = usize::try_from(from).ok().filter(|x| *x < side).map(|x| at / side * side + x);
            source.and_then(|source| plain.get(source)).copied().unwrap_or(0).abs_diff(*alpha) <= 2
        })
    })
}

#[test]
fn centering_moves_icons_sideways_by_whole_pixels_and_keeps_their_shape() {
    for device in [12, 14, 15, 16, 18, 20, 21, 24, 30, 36, 40] {
        for name in ["chevron", "folder", "zap", "puzzle", "note", "drop", "upload", "pin", "plus", "loader"] {
            assert!(moved(name, device).is_some(), "{name} changed its shape or height at {device} px");
        }
    }
}

#[test]
fn only_shapes_read_by_their_mass_move_toward_their_tip() {
    assert_eq!(moved("chevron-left", 20), Some(-1));
    assert_eq!(moved("chevron-right", 20), Some(1));
    for name in ["chevron", "folder", "drop", "upload", "pin", "plus", "close", "loader"] {
        assert_eq!(moved(name, 20), Some(0), "{name} stays in place");
    }
}
