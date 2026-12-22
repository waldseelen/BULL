use super::*;
use std::cell::Cell;

pub const RECORD: u32 = WM_APP + 11;

thread_local! {
    static HOOK: Cell<HHOOK> = const { Cell::new(null_mut()) };
    static TARGET: Cell<(HWND,u32)> = const { Cell::new((null_mut(),0)) };
    static HELD: Cell<bool> = const { Cell::new(false) };
}

pub fn install(window: HWND, message: u32) -> bool {
    remove();
    let hook =
        unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(space), GetModuleHandleW(null()), 0) };
    if hook.is_null() {
        return false;
    }
    HOOK.set(hook);
    TARGET.set((window, message));
    true
}

pub fn remove() {
    let hook = HOOK.replace(null_mut());
    TARGET.set((null_mut(), 0));
    HELD.set(false);
    if !hook.is_null() {
        unsafe {
            UnhookWindowsHookEx(hook);
        }
    }
}

fn matches(win_left: bool, win_right: bool, extra: bool) -> bool {
    (win_left || win_right) && !extra
}

unsafe extern "system" fn space(code: i32, message: usize, data: isize) -> isize {
    unsafe {
        if code == HC_ACTION as i32 && (*(data as *const KBDLLHOOKSTRUCT)).vkCode == VK_SPACE as u32
        {
            let up = matches!(message as u32, WM_KEYUP | WM_SYSKEYUP);
            if HELD.get() {
                if up {
                    HELD.set(false);
                }
                return 1;
            }
            let down = |vk: u16| GetAsyncKeyState(vk as i32) < 0;
            let (window, event) = TARGET.get();
            if !up
                && !window.is_null()
                && matches(
                    down(VK_LWIN),
                    down(VK_RWIN),
                    down(VK_CONTROL) || down(VK_SHIFT) || down(VK_MENU),
                )
                && PostMessageW(window, event, 1, 0) != 0
            {
                HELD.set(true);
                // Mark Win as used so releasing it does not open Start.
                keybd_event(0xe8, 0, 0, 0);
                keybd_event(0xe8, 0, KEYEVENTF_KEYUP, 0);
                return 1;
            }
        }
        CallNextHookEx(null_mut(), code, message, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_win_space_only() {
        assert_eq!(chord("Win+Space"), Some((8, 32)));
        assert!(matches(true, false, false));
        assert!(matches(false, true, false));
        assert!(!matches(false, false, false));
        assert!(!matches(true, false, true));
    }
}
