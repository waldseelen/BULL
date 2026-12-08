use crate::theme::ease_enter;

/// Explicit visibility and transition state machine (`SPEC.md` §6).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Visibility {
    /// Window is hidden via `SW_HIDE`; zero repaints requested.
    Hidden,
    /// Sliding in from `-12 px` to `0 px` and fading `0 -> 1`.
    Showing { since: f64 },
    /// Fully visible and idle; zero animation repaints.
    Shown,
    /// Sliding out from `0 px` to `-8 px` and fading `1 -> 0` before `SW_HIDE`.
    Hiding { since: f64 },
}

/// Visual interpolation output for the current frame.
#[derive(Debug, Clone, Copy)]
pub struct VisibilityFrame {
    /// Panel opacity in `0.0..=1.0`.
    pub opacity: f32,
    /// Vertical notch offset in logical pixels.
    pub offset_y: f32,
    /// True while an animation is actively progressing.
    pub animating: bool,
    /// True on the exact frame `Hiding` completes and `SW_HIDE` should be issued.
    pub just_finished_hiding: bool,
}

impl Visibility {
    /// Toggles visibility (`Hidden/Hiding -> Showing`, `Showing/Shown -> Hiding`).
    pub fn toggle(&mut self, now_secs: f64, show_ms: u64, hide_ms: u64) {
        match *self {
            Self::Hidden | Self::Hiding { .. } => self.show(now_secs, show_ms),
            Self::Showing { .. } | Self::Shown => self.hide(now_secs, hide_ms),
        }
    }

    /// Transitions to `Showing` (or directly `Shown` when `duration_ms == 0`).
    pub fn show(&mut self, now_secs: f64, duration_ms: u64) {
        if duration_ms == 0 {
            *self = Self::Shown;
        } else {
            *self = Self::Showing { since: now_secs };
        }
    }

    /// Transitions to `Hiding` (or directly `Hidden` when `duration_ms == 0`).
    pub fn hide(&mut self, now_secs: f64, duration_ms: u64) {
        if matches!(*self, Self::Hidden) {
            return;
        }
        if duration_ms == 0 {
            *self = Self::Hidden;
        } else {
            *self = Self::Hiding { since: now_secs };
        }
    }

    /// Advances the state machine at `now_secs` and returns the frame's opacity/offset.
    pub fn advance(&mut self, now_secs: f64, show_ms: u64, hide_ms: u64) -> VisibilityFrame {
        match *self {
            Self::Hidden => VisibilityFrame {
                opacity: 0.0,
                offset_y: -12.0,
                animating: false,
                just_finished_hiding: false,
            },
            Self::Shown => VisibilityFrame {
                opacity: 1.0,
                offset_y: 0.0,
                animating: false,
                just_finished_hiding: false,
            },
            Self::Showing { since } => {
                if show_ms == 0 {
                    *self = Self::Shown;
                    return VisibilityFrame {
                        opacity: 1.0,
                        offset_y: 0.0,
                        animating: false,
                        just_finished_hiding: false,
                    };
                }
                let dur_ms = u16::try_from(show_ms).unwrap_or(200).max(1);
                let elapsed_ms = elapsed_millis_u16(now_secs - since);
                let t = (f32::from(elapsed_ms) / f32::from(dur_ms)).clamp(0.0, 1.0);
                if t >= 1.0 {
                    *self = Self::Shown;
                    VisibilityFrame {
                        opacity: 1.0,
                        offset_y: 0.0,
                        animating: false,
                        just_finished_hiding: false,
                    }
                } else {
                    let e = ease_enter(t);
                    VisibilityFrame {
                        opacity: e,
                        offset_y: -12.0 * (1.0 - e),
                        animating: true,
                        just_finished_hiding: false,
                    }
                }
            }
            Self::Hiding { since } => {
                if hide_ms == 0 {
                    *self = Self::Hidden;
                    return VisibilityFrame {
                        opacity: 0.0,
                        offset_y: -8.0,
                        animating: false,
                        just_finished_hiding: true,
                    };
                }
                let dur_ms = u16::try_from(hide_ms).unwrap_or(150).max(1);
                let elapsed_ms = elapsed_millis_u16(now_secs - since);
                let t = (f32::from(elapsed_ms) / f32::from(dur_ms)).clamp(0.0, 1.0);
                if t >= 1.0 {
                    *self = Self::Hidden;
                    VisibilityFrame {
                        opacity: 0.0,
                        offset_y: -8.0,
                        animating: false,
                        just_finished_hiding: true,
                    }
                } else {
                    let e = ease_enter(t);
                    VisibilityFrame {
                        opacity: 1.0 - e,
                        offset_y: -8.0 * e,
                        animating: true,
                        just_finished_hiding: false,
                    }
                }
            }
        }
    }

    /// Returns `true` if the window is currently visible or transitioning.
    #[must_use]
    pub const fn is_visible(self) -> bool {
        !matches!(self, Self::Hidden)
    }
}

fn elapsed_millis_u16(dt_secs: f64) -> u16 {
    if !dt_secs.is_finite() || dt_secs <= 0.0 {
        return 0;
    }
    let ms = dt_secs * 1000.0;
    if ms >= f64::from(u16::MAX) {
        return u16::MAX;
    }
    // Truncate to integer milliseconds safely via Duration.
    let dur = std::time::Duration::from_secs_f64(dt_secs);
    u16::try_from(dur.as_millis()).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_visibility_toggle_never_gets_stuck() {
        let mut v = Visibility::Hidden;
        v.toggle(0.0, 200, 150);
        assert!(matches!(v, Visibility::Showing { .. }));

        // Rapid toggle mid-show -> Hiding
        v.toggle(0.05, 200, 150);
        assert!(matches!(v, Visibility::Hiding { .. }));

        // Rapid toggle mid-hide -> Showing
        v.toggle(0.08, 200, 150);
        assert!(matches!(v, Visibility::Showing { .. }));

        // Complete show animation
        let f = v.advance(0.35, 200, 150);
        assert_eq!(v, Visibility::Shown);
        assert!(!f.animating);

        // Hide and complete
        v.toggle(1.0, 200, 150);
        assert!(matches!(v, Visibility::Hiding { .. }));
        let f2 = v.advance(1.2, 200, 150);
        assert_eq!(v, Visibility::Hidden);
        assert!(f2.just_finished_hiding);
        assert!(!f2.animating);
    }
}
