use super::Veil;
use std::time::{Duration, Instant};

const MS: Duration = Duration::from_millis(1);

#[test]
fn a_short_job_never_shows_its_controls() {
    for animated in [true, false] {
        let start = Instant::now();
        let mut veil = Veil::hidden(start);
        assert_eq!(veil.follow(true, animated, start).0, 0.);
        assert_eq!(veil.follow(true, animated, start + MS * 190).0, 0.);
        assert_eq!(veil.follow(false, animated, start + MS * 195), (0., false), "nothing was shown, nothing to fade");
        assert_eq!(veil.follow(false, animated, start + MS * 400), (0., false));
    }
}

#[test]
fn controls_that_appeared_stay_long_enough_and_then_leave() {
    for animated in [true, false] {
        let start = Instant::now();
        let mut veil = Veil::hidden(start);
        veil.follow(true, animated, start);
        veil.follow(true, animated, start + MS * 250);
        let (level, moving) = veil.follow(false, animated, start + MS * 590);
        assert_eq!(level, 1., "the job ended, but its controls have been visible for less than 0.4 s");
        assert!(moving, "frames go on until the controls leave");
        veil.follow(false, animated, start + MS * 610);
        assert_eq!(veil.follow(false, animated, start + MS * 800), (0., false));
    }
}
