use super::theme::*;
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SliderKind {
    Scale,
    Opacity,
    PosX,
    PosY,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AppFocus {
    Scale,
    Transparency,
    Opacity,
    PosX,
    PosY,
    Preset(usize),
    Theme(usize),
    Accent(usize),
    Motion(usize),
    Reset,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyOutcome {
    Unhandled,
    Redraw,
    Preview,
    Reset,
    ExitNext,
    ExitPrev,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    None,
    Slider(SliderKind, i32),
    Preset(usize),
    Theme(&'static str),
    Accent(&'static str),
    Motion(&'static str),
    Transparency,
    Reset,
}

pub const THEMES: &[(&str, &str)] = &[("system", "System"), ("light", "Light"), ("dark", "Dark")];
pub const MOTIONS: &[(&str, &str)] = &[("system", "System"), ("on", "On"), ("off", "Off")];

pub fn preset_config(idx: usize) -> Option<(&'static str, usize, usize)> {
    let &(_, x, y) = POSITION_PRESETS.get(idx)?;
    let pos = match (x, y) {
        (50, 50) => "center",
        (50, 100) => "bottom",
        _ => "custom",
    };
    Some((pos, x, y))
}

#[derive(Clone, Debug)]
pub struct AppearanceState {
    pub scale_pct: i32, // 50..=150 step 5
    pub pos_x: i32,     // 0..=100
    pub pos_y: i32,     // 0..=100
    pub opacity: i32,   // 50..=100
    pub position: String,
    pub theme: String,
    pub accent: String,
    pub reduced_motion: String,
    pub transparency: bool,
    pub dragging: Option<SliderKind>,
    pub focus: Option<AppFocus>,
}

impl Default for AppearanceState {
    fn default() -> Self {
        let c = Config::default();
        let (x, y) = effective_xy(&c);
        Self {
            scale_pct: ((c.ui_scale * 100.0 / 5.0).round() as i32 * 5).clamp(50, 150),
            pos_x: x as i32,
            pos_y: y as i32,
            opacity: c.opacity.clamp(50, 100) as i32,
            position: c.position,
            theme: c.theme,
            accent: c.accent,
            reduced_motion: c.reduced_motion,
            transparency: c.transparency,
            dragging: None,
            focus: None,
        }
    }
}

impl AppearanceState {
    pub fn sync_from(&mut self, c: &Config) {
        let (x, y) = effective_xy(c);
        self.scale_pct = ((c.ui_scale * 100.0 / 5.0).round() as i32 * 5).clamp(50, 150);
        self.position = c.position.clone();
        self.pos_x = x as i32;
        self.pos_y = y as i32;
        self.opacity = c.opacity.clamp(50, 100) as i32;
        self.theme = c.theme.clone();
        self.accent = c.accent.clone();
        self.reduced_motion = c.reduced_motion.clone();
        self.transparency = c.transparency;
    }

    pub fn apply_to(&self, c: &Config) -> Result<Config, String> {
        let mut n = c.clone();
        let clamped = (self.scale_pct.clamp(50, 150) as f32) / 100.0;
        n.ui_scale = (clamped * 100.0).round() / 100.0;
        n.position = self.position.clone();
        n.position_x = self.pos_x.clamp(0, 100) as usize;
        n.position_y = self.pos_y.clamp(0, 100) as usize;
        n.opacity = self.opacity.clamp(50, 100) as usize;
        n.theme = self.theme.clone();
        n.accent = self.accent.clone();
        n.reduced_motion = self.reduced_motion.clone();
        n.transparency = self.transparency;
        n.validate()?;
        Ok(n)
    }

    pub fn set_preset(&mut self, idx: usize) {
        if let Some((pos, x, y)) = preset_config(idx) {
            self.position = pos.into();
            self.pos_x = x as i32;
            self.pos_y = y as i32;
        }
    }

    pub fn active_preset(&self) -> Option<usize> {
        POSITION_PRESETS
            .iter()
            .position(|&(_, x, y)| self.pos_x == x as i32 && self.pos_y == y as i32)
    }

    pub fn reset_defaults(&mut self) {
        let focus = self.focus;
        *self = Self {
            focus,
            ..Self::default()
        };
    }

    pub fn set_slider(&mut self, kind: SliderKind, val: i32) {
        match kind {
            SliderKind::Scale => {
                self.scale_pct = ((val as f32 / 5.0).round() as i32 * 5).clamp(50, 150);
            }
            SliderKind::Opacity => self.opacity = val.clamp(50, 100),
            SliderKind::PosX => {
                self.pos_x = val.clamp(0, 100);
                self.position = "custom".into();
            }
            SliderKind::PosY => {
                self.pos_y = val.clamp(0, 100);
                self.position = "custom".into();
            }
        }
    }

    pub fn focus_from_hit(hit: Hit) -> Option<AppFocus> {
        match hit {
            Hit::None => None,
            Hit::Slider(SliderKind::Scale, _) => Some(AppFocus::Scale),
            Hit::Slider(SliderKind::Opacity, _) => Some(AppFocus::Opacity),
            Hit::Slider(SliderKind::PosX, _) => Some(AppFocus::PosX),
            Hit::Slider(SliderKind::PosY, _) => Some(AppFocus::PosY),
            Hit::Preset(i) => Some(AppFocus::Preset(i)),
            Hit::Theme(t) => THEMES
                .iter()
                .position(|(id, _)| *id == t)
                .map(AppFocus::Theme),
            Hit::Accent(a) => ACCENTS
                .iter()
                .position(|(id, _)| *id == a)
                .map(AppFocus::Accent),
            Hit::Motion(m) => MOTIONS
                .iter()
                .position(|(id, _)| *id == m)
                .map(AppFocus::Motion),
            Hit::Transparency => Some(AppFocus::Transparency),
            Hit::Reset => Some(AppFocus::Reset),
        }
    }

    fn step_group(&self, cur: AppFocus, backward: bool) -> Option<AppFocus> {
        let preset_i = self.active_preset().unwrap_or(0);
        let theme_i = THEMES
            .iter()
            .position(|(id, _)| *id == self.theme)
            .unwrap_or(0);
        let accent_i = ACCENTS
            .iter()
            .position(|(id, _)| *id == self.accent)
            .unwrap_or(0);
        let motion_i = MOTIONS
            .iter()
            .position(|(id, _)| *id == self.reduced_motion)
            .unwrap_or(0);
        let next = match (cur, backward) {
            (AppFocus::Scale, true) | (AppFocus::Reset, false) => return None,
            (AppFocus::Scale, false) | (AppFocus::Opacity, true) => AppFocus::Transparency,
            (AppFocus::Transparency, true) => AppFocus::Scale,
            (AppFocus::Transparency, false) | (AppFocus::PosX, true) => AppFocus::Opacity,
            (AppFocus::Opacity, false) | (AppFocus::PosY, true) => AppFocus::PosX,
            (AppFocus::PosX, false) | (AppFocus::Preset(_), true) => AppFocus::PosY,
            (AppFocus::PosY, false) | (AppFocus::Theme(_), true) => AppFocus::Preset(preset_i),
            (AppFocus::Preset(_), false) | (AppFocus::Accent(_), true) => AppFocus::Theme(theme_i),
            (AppFocus::Theme(_), false) | (AppFocus::Motion(_), true) => AppFocus::Accent(accent_i),
            (AppFocus::Accent(_), false) | (AppFocus::Reset, true) => AppFocus::Motion(motion_i),
            (AppFocus::Motion(_), false) => AppFocus::Reset,
        };
        Some(next)
    }

    pub fn handle_key(&mut self, key: u32, shift: bool) -> KeyOutcome {
        let Some(cur) = self.focus else {
            return KeyOutcome::Unhandled;
        };
        let step = if shift { 5 } else { 1 };
        match key {
            9 => {
                self.focus = self.step_group(cur, shift);
                if self.focus.is_some() {
                    KeyOutcome::Redraw
                } else if shift {
                    KeyOutcome::ExitPrev
                } else {
                    KeyOutcome::ExitNext
                }
            }
            37..=40 => self.handle_arrow(cur, key, step),
            32 | 13 => self.handle_activate(cur),
            _ => KeyOutcome::Unhandled,
        }
    }

    fn handle_arrow(&mut self, cur: AppFocus, key: u32, step: i32) -> KeyOutcome {
        let dec = matches!(key, 37 | 40);
        match cur {
            AppFocus::Scale => {
                let d = if dec { -5 } else { 5 };
                self.set_slider(SliderKind::Scale, self.scale_pct + d);
                KeyOutcome::Preview
            }
            AppFocus::Opacity => {
                self.set_slider(
                    SliderKind::Opacity,
                    self.opacity + if dec { -step } else { step },
                );
                KeyOutcome::Preview
            }
            AppFocus::PosX => {
                self.set_slider(
                    SliderKind::PosX,
                    self.pos_x + if dec { -step } else { step },
                );
                KeyOutcome::Preview
            }
            AppFocus::PosY => {
                self.set_slider(
                    SliderKind::PosY,
                    self.pos_y + if dec { -step } else { step },
                );
                KeyOutcome::Preview
            }
            AppFocus::Preset(i) => {
                let next = match key {
                    37 => {
                        if i % 3 > 0 {
                            i - 1
                        } else {
                            i + 2
                        }
                    }
                    39 => {
                        if i % 3 < 2 {
                            i + 1
                        } else {
                            i - 2
                        }
                    }
                    38 => (i + 6) % 9,
                    _ => (i + 3) % 9,
                };
                self.focus = Some(AppFocus::Preset(next));
                KeyOutcome::Redraw
            }
            AppFocus::Theme(i) => {
                let len = THEMES.len();
                self.focus = Some(AppFocus::Theme(if dec {
                    (i + len - 1) % len
                } else {
                    (i + 1) % len
                }));
                KeyOutcome::Redraw
            }
            AppFocus::Accent(i) => {
                let len = ACCENTS.len();
                self.focus = Some(AppFocus::Accent(if dec {
                    (i + len - 1) % len
                } else {
                    (i + 1) % len
                }));
                KeyOutcome::Redraw
            }
            AppFocus::Motion(i) => {
                let len = MOTIONS.len();
                self.focus = Some(AppFocus::Motion(if dec {
                    (i + len - 1) % len
                } else {
                    (i + 1) % len
                }));
                KeyOutcome::Redraw
            }
            AppFocus::Transparency | AppFocus::Reset => KeyOutcome::Unhandled,
        }
    }

    fn handle_activate(&mut self, cur: AppFocus) -> KeyOutcome {
        match cur {
            AppFocus::Transparency => {
                self.transparency = !self.transparency;
                KeyOutcome::Preview
            }
            AppFocus::Preset(i) => {
                self.set_preset(i);
                KeyOutcome::Preview
            }
            AppFocus::Theme(i) => {
                if let Some(&(id, _)) = THEMES.get(i) {
                    self.theme = id.into();
                    return KeyOutcome::Preview;
                }
                KeyOutcome::Unhandled
            }
            AppFocus::Accent(i) => {
                if let Some(&(id, _)) = ACCENTS.get(i) {
                    self.accent = id.into();
                    return KeyOutcome::Preview;
                }
                KeyOutcome::Unhandled
            }
            AppFocus::Motion(i) => {
                if let Some(&(id, _)) = MOTIONS.get(i) {
                    self.reduced_motion = id.into();
                    return KeyOutcome::Preview;
                }
                KeyOutcome::Unhandled
            }
            AppFocus::Reset => {
                self.reset_defaults();
                KeyOutcome::Reset
            }
            AppFocus::Scale | AppFocus::Opacity | AppFocus::PosX | AppFocus::PosY => {
                KeyOutcome::Redraw
            }
        }
    }
}

#[path = "appearance_layout.rs"]
mod appearance_layout;
pub use appearance_layout::*;

#[cfg(test)]
#[path = "appearance_tests.rs"]
mod tests;
