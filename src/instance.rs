//! Single-instance guard: a second launch asks the running window to show itself.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

static SHOW_REQUESTED: AtomicBool = AtomicBool::new(false);
static CONTEXT: OnceLock<eframe::egui::Context> = OnceLock::new();

pub fn set_context(ctx: eframe::egui::Context) {
    let _ = CONTEXT.set(ctx);
}

fn request_show() {
    SHOW_REQUESTED.store(true, Ordering::Release);
    if let Some(ctx) = CONTEXT.get() {
        ctx.request_repaint();
    }
}

pub fn take_show_request() -> bool {
    SHOW_REQUESTED.swap(false, Ordering::AcqRel)
}

/// Returns `true` when this process is the primary instance. A secondary
/// instance signals the primary window and returns `false`.
pub fn acquire() -> bool {
    #[cfg(windows)]
    {
        windows::acquire()
    }
    #[cfg(target_os = "linux")]
    {
        linux::acquire()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        true
    }
}

#[cfg(windows)]
mod windows {
    use super::request_show;
    use std::ptr;
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, SetLastError,
    };
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent,
        WaitForSingleObject,
    };

    const MUTEX_NAME: &str = "Local\\WavelySingleInstance";
    const EVENT_NAME: &str = "Local\\WavelyShowWindow";

    fn wide(name: &str) -> Vec<u16> {
        name.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn acquire() -> bool {
        let mutex_name = wide(MUTEX_NAME);
        let event_name = wide(EVENT_NAME);
        // SAFETY: names are valid NUL-terminated UTF-16 buffers for the call duration.
        let mutex = unsafe {
            SetLastError(0);
            CreateMutexW(ptr::null(), 0, mutex_name.as_ptr())
        };
        let already = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        if already {
            // The primary instance creates the event right after the mutex; retry
            // briefly so a fast second launch never misses the wake-up.
            for _ in 0..20 {
                // SAFETY: the event name is valid and the handle is closed before returning.
                let event = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, event_name.as_ptr()) };
                if !event.is_null() {
                    // SAFETY: `event` is a valid handle opened with EVENT_MODIFY_STATE.
                    unsafe {
                        SetEvent(event);
                        CloseHandle(event);
                    }
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            // SAFETY: `mutex` was returned by CreateMutexW and is no longer needed.
            unsafe {
                if !mutex.is_null() {
                    CloseHandle(mutex);
                }
            }
            return false;
        }
        // SAFETY: auto-reset event owned by this process for its whole lifetime.
        let event = unsafe { CreateEventW(ptr::null(), 0, 0, event_name.as_ptr()) };
        if event.is_null() {
            return true;
        }
        let event = event as usize;
        std::thread::spawn(move || {
            loop {
                // SAFETY: `event` stays open for the lifetime of this thread.
                let result = unsafe { WaitForSingleObject(event as _, INFINITE) };
                if result != 0 {
                    break;
                }
                request_show();
            }
        });
        true
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::request_show;
    use std::io::{Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};

    pub fn acquire() -> bool {
        let dir = crate::accounts::data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("instance.sock");
        let listener = match UnixListener::bind(&path) {
            Ok(listener) => listener,
            Err(err) if err.kind() == std::io::ErrorKind::AddrInUse => {
                if let Ok(mut stream) = UnixStream::connect(&path) {
                    let _ = stream.write_all(b"show");
                    return false;
                }
                let _ = std::fs::remove_file(&path);
                match UnixListener::bind(&path) {
                    Ok(listener) => listener,
                    Err(_) => return true,
                }
            }
            Err(_) => return true,
        };
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut buf = [0u8; 16];
                let mut stream = stream;
                if stream
                    .read(&mut buf)
                    .is_ok_and(|n| buf[..n].starts_with(b"show"))
                {
                    request_show();
                }
            }
        });
        true
    }
}
