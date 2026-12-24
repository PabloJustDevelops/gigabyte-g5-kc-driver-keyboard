//! Width-driven layout decisions, restored from the GPUI panel (`0589e46`)
//! for Rune.
//!
//! The GPUI version classified the window once per frame from
//! `Window::viewport_size`; Rune exposes the same number as
//! `Cx::window_size() -> (f32, f32)`, so the breakpoints carry over
//! unchanged. What changed is the chrome they drive: the Rune port uses a
//! top tab rail instead of a sidebar, so "compact" now hides the rail
//! subtitles and the version line instead of collapsing a sidebar, and
//! "wide" caps the content column instead of adding a second lane
//! everywhere (Home does go two-lane; see `views::home`).

/// Which of the three layouts the panel is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breakpoint {
    /// Narrow windows: rail subtitles hidden, smallest gutter.
    Compact,
    /// The default shipped size (1040): full rail, one column.
    Medium,
    /// Wide windows: content capped so cards do not stretch to the far
    /// corners of a 4K panel, Home goes two-lane.
    Wide,
}

impl Breakpoint {
    /// Below this the rail's second line and the preview stop paying for
    /// themselves. Same threshold the GPUI sidebar used.
    pub const COMPACT_BELOW: f32 = 800.;
    /// Two lanes need roughly 600 px each to stay readable.
    pub const WIDE_ABOVE: f32 = 1180.;

    /// Classify a window width in logical pixels.
    pub fn of(window_width: f32) -> Self {
        if window_width < Self::COMPACT_BELOW {
            Breakpoint::Compact
        } else if window_width < Self::WIDE_ABOVE {
            Breakpoint::Medium
        } else {
            Breakpoint::Wide
        }
    }

    /// Whether rail items carry their subtitle line.
    pub fn rail_subtitles(self) -> bool {
        self != Breakpoint::Compact
    }

    /// How many lanes a view is arranged in (only Home uses two).
    pub fn lanes(self) -> usize {
        match self {
            Breakpoint::Wide => 2,
            _ => 1,
        }
    }

    /// Cap on the content column; only the wide layout has one.
    pub fn content_max_w(self) -> Option<f32> {
        match self {
            Breakpoint::Wide => Some(1340.),
            _ => None,
        }
    }

    /// Horizontal padding around the content column.
    pub fn gutter(self) -> f32 {
        match self {
            Breakpoint::Compact => 12.,
            Breakpoint::Medium => 16.,
            Breakpoint::Wide => 28.,
        }
    }

    /// Narrowest a gauge bar may be before its value text is squeezed.
    pub fn gauge_min_w(self) -> f32 {
        match self {
            Breakpoint::Compact => 112.,
            _ => 148.,
        }
    }

    /// Gap between lanes and between cards.
    pub fn gap(self) -> f32 {
        match self {
            Breakpoint::Compact => 12.,
            _ => 16.,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_windows_compact_and_stay_one_lane() {
        let bp = Breakpoint::of(700.);
        assert_eq!(bp, Breakpoint::Compact);
        assert!(!bp.rail_subtitles());
        assert_eq!(bp.lanes(), 1);
    }

    #[test]
    fn the_shipped_size_is_the_default_layout() {
        let bp = Breakpoint::of(1040.);
        assert_eq!(bp, Breakpoint::Medium);
        assert!(bp.rail_subtitles());
        assert_eq!(bp.content_max_w(), None);
    }

    #[test]
    fn wide_windows_get_two_lanes_and_a_cap() {
        let bp = Breakpoint::of(1880.);
        assert_eq!(bp, Breakpoint::Wide);
        assert_eq!(bp.lanes(), 2);
        assert!(Breakpoint::of(3840.).content_max_w().is_some());
    }

    #[test]
    fn the_breakpoints_do_not_leave_a_dead_band() {
        for w in [320., 700., 799., 800., 1179., 1180., 1880., 3840.] {
            assert!(matches!(
                Breakpoint::of(w),
                Breakpoint::Compact | Breakpoint::Medium | Breakpoint::Wide
            ));
        }
    }
}
