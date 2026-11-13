//! Holding the boot logo: keep the bootloader's logo up for a minimum time, and fade the
//! backlight from where the bootloader left it to the player's brightness instead of jumping.
//!
//! The device loop sets `start` before the frontend boots; `App::set_power` then leaves the
//! backlight where it is, and `hold` fades it and waits before the first frame replaces the logo.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The logo stays at least this long after slot starts.
pub const MIN_SHOWN: Duration = Duration::from_millis(2000);
/// The fade never takes less than this, even when booting took longer than `MIN_SHOWN`.
pub const MIN_FADE: Duration = Duration::from_millis(500);

static FROM: Mutex<Option<f32>> = Mutex::new(None);

/// Hold the backlight at `level` (in steps) until `hold` fades it.
pub fn start(level: f32) {
    *FROM.lock().unwrap_or_else(|e| e.into_inner()) = Some(level);
}

/// The level to hold the backlight at, while a hold is pending.
pub fn held() -> Option<f32> {
    *FROM.lock().unwrap_or_else(|e| e.into_inner())
}

fn take() -> Option<f32> {
    FROM.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// How long to keep the logo up from now, given how long slot has been running.
pub fn remaining(running: Duration) -> Duration {
    MIN_SHOWN.saturating_sub(running).max(MIN_FADE)
}

/// Backlight level `t` (0..=1) of the way from `from` to `to`, eased so it settles gently.
pub fn level_at(from: f32, to: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - t) * (1.0 - t);
    from + (to - from) * eased
}

/// Fade from the held level to `to` over the rest of the hold, calling `set` on the way,
/// then once more with exactly `to`. Does nothing if no hold was started.
pub fn hold(running: Duration, to: u8, mut set: impl FnMut(Option<f32>)) {
    let Some(from) = take() else {
        return;
    };
    let span = remaining(running);
    let began = Instant::now();
    loop {
        let t = began.elapsed().as_secs_f32() / span.as_secs_f32();
        if t >= 1.0 {
            break;
        }
        set(Some(level_at(from, f32::from(to), t)));
        std::thread::sleep(Duration::from_millis(16));
    }
    set(None);
}
