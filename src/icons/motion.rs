pub const FRAMES: u32 = 24;
const PREFIX: &str = "motion:";
const CHECK_LENGTH: f32 = 20.53;
const RING_LENGTH: f32 = 56.55;
const BAR_LENGTH: f32 = 5.5;

pub fn path(name: &str, progress: f32) -> String {
    let frame = (progress.clamp(0., 1.) * FRAMES as f32).round() as u32;
    if frame == FRAMES { name.to_string() } else { format!("{PREFIX}{name}:{frame}") }
}

pub fn frame(path: &str) -> Option<(&str, String)> {
    let (name, frame) = path.strip_prefix(PREFIX)?.rsplit_once(':')?;
    let frame: u32 = frame.parse().ok()?;
    Some((name, shape(name, frame as f32 / FRAMES as f32)?))
}

fn ease(progress: f32) -> f32 {
    1. - (1. - progress.clamp(0., 1.)).powi(3)
}

fn dash(length: f32, total: f32) -> String {
    if length < 0.05 { "stroke-opacity='0'".to_string() } else { format!("stroke-dasharray='{length:.2} {total}'") }
}

fn shape(name: &str, progress: f32) -> Option<String> {
    Some(match name {
        "check" => format!("<path d='m5 12 5 5 9-10' {}/>", dash(CHECK_LENGTH * ease(progress), CHECK_LENGTH)),
        "alert" => {
            let ring = dash(RING_LENGTH * ease(progress / 0.7), RING_LENGTH);
            let bar = dash(BAR_LENGTH * ease((progress - 0.45) / 0.4), BAR_LENGTH);
            let dot = if progress >= 0.85 { "<path d='M12 16.5h.01'/>" } else { "" };
            format!(
                "<circle cx='12' cy='12' r='9' transform='rotate(-90 12 12)' {ring}/><path d='M12 7.5v5.5' {bar}/>{dot}"
            )
        }
        _ => return None,
    })
}
