use egui::{Context, Key, Modifiers};

use crate::actions::ActionChord;
use crate::focus::FocusZone;

/// High-level keyboard command extracted from `egui::Context` input each frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCommand {
    /// Activate web dock engine at `index`.
    ActivateEngine(usize),
    /// Return focus from dock to input.
    FocusInput,
    /// Clear the search query text.
    ClearQuery,
    /// Hide the BULL window.
    Hide,
    /// Execute `chord` on the currently selected result row.
    RowAction(ActionChord),
}

/// Processes BULL's keyboard map (`SPEC.md` §7), mutating `focus` in-place for navigation keys
/// and returning an optional `KeyCommand` for actions.
pub fn handle_keys(
    ctx: &Context,
    focus: &mut FocusZone,
    query_empty: bool,
    row_count: usize,
    engine_count: usize,
    auto_select_first: bool,
) -> Option<KeyCommand> {
    // Direct engine hotkeys Ctrl+1..8
    let digit_keys = [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
    ];
    for (idx, key) in digit_keys.iter().enumerate() {
        if idx < engine_count && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, *key)) {
            return Some(KeyCommand::ActivateEngine(idx));
        }
    }

    if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Tab)) {
        focus.shift_tab();
        return Some(KeyCommand::FocusInput);
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
        focus.tab(engine_count);
        return None;
    }

    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        return match *focus {
            FocusZone::Dock { .. } => {
                *focus = FocusZone::Input;
                Some(KeyCommand::FocusInput)
            }
            FocusZone::Input | FocusZone::List { .. } => {
                if query_empty {
                    Some(KeyCommand::Hide)
                } else {
                    *focus = FocusZone::Input;
                    Some(KeyCommand::ClearQuery)
                }
            }
        };
    }

    if let FocusZone::Dock { index } = *focus {
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) {
            focus.dock_step(1, engine_count);
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) {
            focus.dock_step(-1, engine_count);
        } else if ctx.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::Space)
        }) {
            return Some(KeyCommand::ActivateEngine(index));
        }
        return None;
    }

    // List navigation
    if ctx.input_mut(|i| {
        i.consume_key(Modifiers::NONE, Key::ArrowDown) || i.consume_key(Modifiers::CTRL, Key::J)
    }) {
        focus.move_down(row_count);
    } else if ctx.input_mut(|i| {
        i.consume_key(Modifiers::NONE, Key::ArrowUp) || i.consume_key(Modifiers::CTRL, Key::K)
    }) {
        focus.move_up(row_count, auto_select_first);
    } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::PageDown)) && row_count > 0 {
        *focus = FocusZone::List {
            index: row_count - 1,
        };
    } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::PageUp)) && row_count > 0 {
        *focus = FocusZone::List { index: 0 };
    }

    // Row action chords
    if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Enter)) {
        Some(KeyCommand::RowAction(ActionChord::RunAsAdmin))
    } else if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Enter)) {
        Some(KeyCommand::RowAction(ActionChord::NewInstance))
    } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
        Some(KeyCommand::RowAction(ActionChord::Primary))
    } else if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::O)) {
        Some(KeyCommand::RowAction(ActionChord::RevealInExplorer))
    } else if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::C)) {
        Some(KeyCommand::RowAction(ActionChord::CopyPath))
    } else {
        None
    }
}
