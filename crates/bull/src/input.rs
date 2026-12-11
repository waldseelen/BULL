use egui::{Context, Key, Modifiers};

use crate::actions::ActionChord;
use crate::focus::{FocusZone, RowFocusAction};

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

/// Cursor state inside the search box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputCursor {
    /// Search box is empty.
    Empty,
    /// Caret is at the very end of the text (eligible to step right into the dock).
    AtEnd,
    /// Caret is inside the text (`Left`/`Right` move the text cursor normally).
    Middle,
}

/// Current UI state passed to `handle_keys`.
#[derive(Debug, Clone, Copy)]
pub struct KeyNavState {
    pub cursor: InputCursor,
    pub row_count: usize,
    pub engine_count: usize,
    pub auto_select_first: bool,
    pub selected_row_has_text_actions: bool,
}

/// Processes BULL's keyboard map (`SPEC.md` §7), mutating `focus` in-place for navigation keys
/// and returning an optional `KeyCommand` for actions.
pub fn handle_keys(ctx: &Context, focus: &mut FocusZone, state: KeyNavState) -> Option<KeyCommand> {
    let KeyNavState {
        cursor,
        row_count,
        engine_count,
        auto_select_first,
        selected_row_has_text_actions,
    } = state;
    let query_empty = cursor == InputCursor::Empty;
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
        return handle_dock_keys(ctx, focus, index, engine_count);
    }

    // Seamless Input -> Dock transition when cursor is at the end of the search text.
    if matches!(*focus, FocusZone::Input)
        && cursor != InputCursor::Middle
        && engine_count > 0
        && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight))
    {
        *focus = FocusZone::Dock { index: 0 };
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
            action: RowFocusAction::Primary,
        };
    } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::PageUp)) && row_count > 0 {
        *focus = FocusZone::List {
            index: 0,
            action: RowFocusAction::Primary,
        };
    } else if selected_row_has_text_actions && matches!(*focus, FocusZone::List { .. }) {
        // Left/Right cycles inline buttons ONLY while focus is in the result list, never in Input.
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) {
            focus.list_step(1);
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) {
            focus.list_step(-1);
        }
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

fn handle_dock_keys(
    ctx: &Context,
    focus: &mut FocusZone,
    index: usize,
    engine_count: usize,
) -> Option<KeyCommand> {
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) {
        focus.dock_step(1, engine_count);
    } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) {
        if index == 0 {
            *focus = FocusZone::Input;
            return Some(KeyCommand::FocusInput);
        }
        focus.dock_step(-1, engine_count);
    } else if ctx.input_mut(|i| {
        i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::Space)
    }) {
        return Some(KeyCommand::ActivateEngine(index));
    }
    None
}
