/// Selected action within a focused result row (`FocusZone::List`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowFocusAction {
    /// Default row action (`Enter` opens/switches).
    #[default]
    Primary,
    /// Inline "Copy file content" button focused via `Right`.
    CopyContent,
    /// Inline "Open containing folder" button focused via `Right`.
    RevealFolder,
}

/// Keyboard focus zone state machine (`SPEC.md` §6 & §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FocusZone {
    /// Text input box has keyboard focus.
    #[default]
    Input,
    /// Result list row `index` is selected via keyboard navigation.
    List {
        index: usize,
        action: RowFocusAction,
    },
    /// Embedded web-engine dock button `index` has keyboard focus.
    Dock { index: usize },
}

impl FocusZone {
    /// Moves selection down in the result list (wraps around, resets row action to `Primary`).
    pub fn move_down(&mut self, row_count: usize) {
        if row_count == 0 {
            *self = Self::Input;
            return;
        }
        let next = match *self {
            Self::Input | Self::Dock { .. } => 0,
            Self::List { index, .. } => (index + 1) % row_count,
        };
        *self = Self::List {
            index: next,
            action: RowFocusAction::Primary,
        };
    }

    /// Moves selection up in the result list (returns to `Input` from row 0 when `!auto_select_first`).
    pub fn move_up(&mut self, row_count: usize, auto_select_first: bool) {
        if row_count == 0 {
            *self = Self::Input;
            return;
        }
        *self = match *self {
            Self::Input | Self::Dock { .. } => Self::List {
                index: row_count - 1,
                action: RowFocusAction::Primary,
            },
            Self::List { index, .. } => {
                if index == 0 {
                    if auto_select_first {
                        Self::List {
                            index: row_count - 1,
                            action: RowFocusAction::Primary,
                        }
                    } else {
                        Self::Input
                    }
                } else {
                    Self::List {
                        index: index - 1,
                        action: RowFocusAction::Primary,
                    }
                }
            }
        };
    }

    /// Steps horizontally across inline buttons when focused in `List` on a text-file row.
    pub fn list_step(&mut self, delta: isize) {
        if let Self::List { index, action } = *self {
            let next = match (action, delta > 0) {
                (RowFocusAction::Primary, true) | (RowFocusAction::RevealFolder, false) => {
                    RowFocusAction::CopyContent
                }
                (RowFocusAction::CopyContent, true) | (RowFocusAction::Primary, false) => {
                    RowFocusAction::RevealFolder
                }
                (RowFocusAction::RevealFolder, true) | (RowFocusAction::CopyContent, false) => {
                    RowFocusAction::Primary
                }
            };
            *self = Self::List {
                index,
                action: next,
            };
        }
    }

    /// `Tab` enters the dock from input/list, or advances inside the dock.
    pub fn tab(&mut self, engine_count: usize) {
        if engine_count == 0 {
            return;
        }
        *self = match *self {
            Self::Input | Self::List { .. } => Self::Dock { index: 0 },
            Self::Dock { index } => Self::Dock {
                index: (index + 1) % engine_count,
            },
        };
    }

    /// `Shift+Tab` returns to `Input` from the dock.
    pub fn shift_tab(&mut self) {
        *self = Self::Input;
    }

    /// Moves horizontally inside the dock (`Left` / `Right`).
    pub fn dock_step(&mut self, delta: isize, engine_count: usize) {
        if engine_count == 0 {
            return;
        }
        if let Self::Dock { index } = *self {
            let next = if delta < 0 {
                if index == 0 {
                    engine_count - 1
                } else {
                    index - 1
                }
            } else {
                (index + 1) % engine_count
            };
            *self = Self::Dock { index: next };
        }
    }

    /// Clamps list index when the number of rows shrinks.
    pub fn clamp_list(&mut self, row_count: usize) {
        if let Self::List { index, action } = *self {
            if row_count == 0 {
                *self = Self::Input;
            } else if index >= row_count {
                *self = Self::List {
                    index: row_count - 1,
                    action,
                };
            }
        }
    }

    /// Active row index, or `None` when focus is in `Input` with `auto_select_first = false`.
    #[must_use]
    pub const fn active_row(self, auto_select_first: bool) -> Option<usize> {
        match self {
            Self::List { index, .. } => Some(index),
            Self::Input if auto_select_first => Some(0),
            Self::Input | Self::Dock { .. } => None,
        }
    }

    /// Active inline button focus for the currently focused list row.
    #[must_use]
    pub const fn row_action(self) -> RowFocusAction {
        match self {
            Self::List { action, .. } => action,
            Self::Input | Self::Dock { .. } => RowFocusAction::Primary,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_focus_tab_cycles_input_and_dock_and_esc_returns_to_input() {
        let mut zone = FocusZone::Input;
        zone.tab(8);
        assert_eq!(zone, FocusZone::Dock { index: 0 });
        zone.dock_step(1, 8);
        assert_eq!(zone, FocusZone::Dock { index: 1 });
        zone.dock_step(-1, 8);
        assert_eq!(zone, FocusZone::Dock { index: 0 });
        zone.dock_step(-1, 8);
        assert_eq!(zone, FocusZone::Dock { index: 7 });
        zone.shift_tab();
        assert_eq!(zone, FocusZone::Input);
    }

    #[test]
    fn test_list_left_right_cycles_text_row_buttons() {
        let mut zone = FocusZone::Input;
        zone.move_down(3);
        assert_eq!(zone.row_action(), RowFocusAction::Primary);
        zone.list_step(1);
        assert_eq!(zone.row_action(), RowFocusAction::CopyContent);
        zone.list_step(1);
        assert_eq!(zone.row_action(), RowFocusAction::RevealFolder);
        zone.list_step(-1);
        assert_eq!(zone.row_action(), RowFocusAction::CopyContent);
        zone.move_down(3);
        assert_eq!(zone.row_action(), RowFocusAction::Primary);
    }
}
