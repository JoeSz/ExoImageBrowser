// How far the mouse wheel was turned, in whole notches, whatever the system makes of one. The same counting as in ExoImageViewer (src/app.rs there):
// under Wayland a wheel with a fine resolution sends one notch in eight pieces, and every one of them was a picture further (joe, 2026-12-31).

use std::time::{Duration, Instant};

/// Smaller values come from a touchpad.
const LEAST: f32 = 10.0;
/// After this pause a new turn begins.
const PAUSE: Duration = Duration::from_millis(300);

/// What Slint gives for one notch: 60 on Windows and macOS. Qt gives 120 on Wayland, on X11 a whole notch is 15 (libinput), with an older driver 120.
pub fn notch(delta: f32) -> f32 {
    notch_of(delta, cfg!(target_os = "linux"), std::env::var_os("WAYLAND_DISPLAY").is_some())
}

fn notch_of(delta: f32, linux: bool, wayland: bool) -> f32 {
    match linux {
        false => 60.0,
        true if !wayland && (LEAST..60.0).contains(&delta.abs()) => 15.0,
        true => 120.0,
    }
}

/// Turns the events of the wheel into whole steps.
#[derive(Debug, Default)]
pub struct Wheel {
    sum: f32,
    /// Those of this turn that were given already.
    done: i32,
    last: Option<Instant>,
}

impl Wheel {
    /// The steps that this event brings; up is positive. A turn gives its first step at once, the next ones as the notches come together, however many
    /// pieces they are sent in. The small values of a touchpad have to make half a notch first.
    pub fn add(&mut self, delta: f32, notch: f32, now: Instant) -> i32 {
        let pause = self.last.is_none_or(|last| now.duration_since(last) > PAUSE);
        if pause || self.sum * delta < 0.0 {
            (self.sum, self.done) = (0.0, 0);
        }
        self.last = Some(now);
        self.sum += delta;
        let mut steps = (self.sum / notch).round() as i32;
        if steps == 0 && delta.abs() >= LEAST {
            steps = delta.signum() as i32;
        }
        // (Never back within a turn: the first step may have come before its notch was full.)
        let new = if delta < 0.0 { (steps - self.done).min(0) } else { (steps - self.done).max(0) };
        self.done += new;
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The steps of these events, 10 ms after each other.
    fn steps(wheel: &mut Wheel, start: Instant, events: &[f32], notch: f32) -> i32 {
        let times = (0..).map(|n| start + Duration::from_millis(n * 10));
        events.iter().zip(times).map(|(delta, now)| wheel.add(*delta, notch, now)).sum()
    }

    #[test]
    fn one_notch_is_one_step() {
        let start = Instant::now();
        let later = |ms| start + Duration::from_millis(ms);
        let mut wheel = Wheel::default();
        // Wayland: in eight pieces, and in one; then three notches in one go, and back.
        assert_eq!(steps(&mut wheel, start, &[-15.0; 8], 120.0), -1);
        assert_eq!(steps(&mut wheel, later(1000), &[-120.0], 120.0), -1);
        assert_eq!(steps(&mut wheel, later(2000), &[-15.0; 24], 120.0), -3);
        assert_eq!(steps(&mut wheel, later(2240), &[15.0; 8], 120.0), 1);
        // The first piece counts at once.
        assert_eq!(wheel.add(15.0, 120.0, later(5000)), 1);
        // X11 and Windows: every event is a notch.
        assert_eq!(steps(&mut wheel, later(6000), &[-15.0; 4], 15.0), -4);
        assert_eq!(steps(&mut wheel, later(7000), &[60.0; 2], 60.0), 2);
        // A touchpad: nothing until half a notch has come together.
        assert_eq!(steps(&mut wheel, later(8000), &[4.0; 14], 120.0), 0);
        assert_eq!(steps(&mut wheel, later(9000), &[4.0; 30], 120.0), 1);
    }

    #[test]
    fn what_a_notch_is() {
        assert_eq!((notch_of(60.0, false, false), notch_of(15.0, true, false)), (60.0, 15.0));
        assert_eq!((notch_of(120.0, true, false), notch_of(-15.0, true, true)), (120.0, 120.0));
    }
}
