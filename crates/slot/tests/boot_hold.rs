use std::time::Duration;

use slot::boot_hold::{hold, level_at, remaining, start, MIN_FADE, MIN_SHOWN};

#[test]
fn a_quick_boot_keeps_the_logo_up_for_the_minimum() {
    assert_eq!(remaining(Duration::from_millis(500)), MIN_SHOWN - Duration::from_millis(500));
}

#[test]
fn a_slow_boot_still_fades_in() {
    assert_eq!(remaining(MIN_SHOWN * 3), MIN_FADE);
}

#[test]
fn the_fade_runs_from_the_bootloader_level_to_the_setting() {
    assert_eq!(level_at(2.0, 8.0, 0.0), 2.0);
    assert_eq!(level_at(2.0, 8.0, 1.0), 8.0);
    let mid = level_at(2.0, 8.0, 0.5);
    assert!(mid > 5.0 && mid < 8.0, "eased: past halfway at half time, got {mid}");
    assert_eq!(level_at(8.0, 3.0, 1.0), 3.0, "fades down too");
}

#[test]
fn holding_fades_then_lands_on_the_setting() {
    start(1.0);
    let mut seen = Vec::new();
    hold(MIN_SHOWN, 7, |level| seen.push(level));
    let (last, fade) = seen.split_last().unwrap();
    assert_eq!(*last, None, "ends on the exact step");
    assert!(!fade.is_empty());
    let levels: Vec<f32> = fade.iter().map(|l| l.unwrap()).collect();
    assert!(levels.windows(2).all(|w| w[0] <= w[1]), "only ever brightens: {levels:?}");
    assert!(levels.iter().all(|&l| (1.0..=7.0).contains(&l)));
    let mut again = 0;
    hold(MIN_SHOWN, 7, |_| again += 1);
    assert_eq!(again, 0, "a hold only happens once");
}
