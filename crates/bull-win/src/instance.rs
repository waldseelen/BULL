use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::thread;

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent,
    WaitForSingleObject,
};
use windows::core::PCWSTR;

use crate::error::WinError;

const MUTEX_NAME: &str = "Local\\BULL_SINGLE_INSTANCE_MUTEX";
const EVENT_NAME: &str = "Local\\BULL_SHOW_EVENT";

/// Holds the single-instance OS mutex and wake-up event for the lifetime of the process.
pub struct SingleInstance {
    mutex: isize,
    event: isize,
}

impl SingleInstance {
    /// Spawns a background thread that blocks on the named event with 0% CPU and invokes
    /// `on_show` whenever a second `bull.exe` instance signals it.
    pub fn spawn_show_listener(&self, on_show: impl Fn() + Send + 'static) {
        let event_raw = self.event;
        let _ = thread::Builder::new()
            .name("bull-instance-wait".to_owned())
            .spawn(move || {
                let handle = HANDLE(event_raw as *mut std::ffi::c_void);
                loop {
                    // SAFETY: `handle` is a valid auto-reset event created by `CreateEventW`
                    // and owned by `SingleInstance` for the entire lifetime of the process.
                    let wait = unsafe { WaitForSingleObject(handle, INFINITE) };
                    if wait.0 == 0 {
                        on_show();
                    } else {
                        break;
                    }
                }
            });
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        // SAFETY: Both handles were created by `CreateMutexW` / `CreateEventW` and are valid
        // until `SingleInstance` is dropped at process exit.
        unsafe {
            let _ = CloseHandle(HANDLE(self.event as *mut std::ffi::c_void));
            let _ = CloseHandle(HANDLE(self.mutex as *mut std::ffi::c_void));
        }
    }
}

/// Acquires the single-instance mutex or signals the running instance to show itself.
///
/// Returns `Ok(Some(guard))` if this process is the primary instance, or `Ok(None)` if an
/// existing instance was signaled and this process should exit with code 0.
///
/// # Errors
/// Returns `WinError::Instance` if creating the mutex or event fails.
pub fn acquire_or_signal() -> Result<Option<SingleInstance>, WinError> {
    let mutex_wide = to_wide(MUTEX_NAME);
    let event_wide = to_wide(EVENT_NAME);

    // SAFETY: `mutex_wide` is a valid null-terminated UTF-16 string.
    let mutex = unsafe { CreateMutexW(None, false, PCWSTR(mutex_wide.as_ptr())) }
        .map_err(|e| WinError::from_windows("CreateMutexW", e))?;

    // SAFETY: `GetLastError` reads the thread-local Win32 error set by `CreateMutexW`.
    let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if already_exists {
        // SAFETY: `mutex` is a valid handle returned by `CreateMutexW`.
        unsafe {
            let _ = CloseHandle(mutex);
        }
        // Signal the primary instance's named event so it brings its window to the front.
        // SAFETY: `event_wide` is a valid null-terminated UTF-16 string.
        if let Ok(existing_event) =
            unsafe { OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(event_wide.as_ptr())) }
        {
            // SAFETY: `existing_event` is a valid handle from `OpenEventW`.
            unsafe {
                let _ = SetEvent(existing_event);
                let _ = CloseHandle(existing_event);
            }
        }
        return Ok(None);
    }

    // Auto-reset event (`bManualReset = false`), initially non-signaled.
    // SAFETY: `event_wide` is a valid null-terminated UTF-16 string.
    let event =
        unsafe { CreateEventW(None, false, false, PCWSTR(event_wide.as_ptr())) }.map_err(|e| {
            // SAFETY: Clean up the mutex handle on failure.
            unsafe {
                let _ = CloseHandle(mutex);
            }
            WinError::from_windows("CreateEventW", e)
        })?;

    Ok(Some(SingleInstance {
        mutex: mutex.0 as isize,
        event: event.0 as isize,
    }))
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}
