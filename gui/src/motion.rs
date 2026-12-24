//! Motion tokens, adapted from the GPUI panel's `motion.rs` (`0589e46`).
//!
//! GPUI routed hover/press through `gpui_kit` transitions and springs,
//! which consult the desktop reduced-motion flag. Rune bakes that in
//! differently: kit components (Button, Switch, kit Slider) animate with
//! the theme's motion springs and honour reduced motion internally, and
//! `El::motion` takes a `rune::Spring`. So this module keeps
//! the GPUI panel's *timings* as documented constants and maps each role
//! to the nearest upstream spring:
//!
//! - feedback (hover/press, GPUI 120 ms CSS ease) -> `SNAP` (0.25 s spring)
//! - view switch (GPUI 180 ms fade) -> `SETTLE` (0.3 s spring)
//! - gauge glide (GPUI 280 ms spring) -> `GLIDE` (0.32 s spring); the kit
//!   Slider and the bars' fills move with it because fills are layout
//!   values animated by the element's spring.

use std::time::Duration;

/// Hover and press feedback. Was the web panel's `--t-fast`.
pub const FEEDBACK: Duration = Duration::from_millis(120);

/// The view-switch transition. Long enough to read as motion, short
/// enough not to delay the content the user asked for.
pub const SWITCH: Duration = Duration::from_millis(180);

/// One breath of the "an effect is running" indicator (GPUI had an
/// infinite alternating keyframe; Rune has no per-element keyframe loop
/// in this API surface, so the breathing dot was not carried over — the
/// Effects card header still names the running effect).
pub const BREATH: Duration = Duration::from_millis(1600);

/// How long a gauge takes to catch up with a new reading.
pub const GLIDE: Duration = Duration::from_millis(280);

/// Spring for hover/press feedback on hand-built elements (nav tabs).
pub fn feedback() -> rune::Spring {
    rune::tok::motion::SNAP
}

/// Spring for the content column on a view switch.
pub fn switch() -> rune::Spring {
    rune::tok::motion::SETTLE
}

/// Spring for value fills and slider motion.
pub fn glide() -> rune::Spring {
    rune::tok::motion::GLIDE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feedback_matches_the_web_timing() {
        assert_eq!(FEEDBACK, Duration::from_millis(120));
        assert!(SWITCH > FEEDBACK, "a view switch should outlast a hover");
        assert_eq!(GLIDE, Duration::from_millis(280));
    }
}
