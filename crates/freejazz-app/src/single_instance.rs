//! One Freejazz at a time: a named mutex, and a named event the second launch sets so the
//! first one shows its window.
#[cfg(windows)]
use std::ptr::null;

#[cfg(windows)]
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, OpenEventW, SetEvent,
};

pub const INSTANCE_MUTEX: &str = r"Local\Freejazz.Instance";
pub const SHOW_EVENT: &str = r"Local\Freejazz.Show";

// ---- Windows --------------------------------------------------------------------------

#[cfg(windows)]
pub struct ShowSignal(pub HANDLE);

#[cfg(windows)]
// SAFETY: an event HANDLE can be used from any thread.
unsafe impl Send for ShowSignal {}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
/// `Some(signal)` for the first instance; `None` when one already runs (it was asked to
/// show its window).
pub fn acquire() -> Option<ShowSignal> {
    acquire_named(INSTANCE_MUTEX, SHOW_EVENT)
}

#[cfg(windows)]
pub fn acquire_named(mutex: &str, event: &str) -> Option<ShowSignal> {
    let (mutex, event) = (wide(mutex), wide(event));
    // SAFETY: NUL-terminated names. The mutex handle stays open until the process ends on
    // purpose: that is what keeps the other launches out.
    unsafe {
        CreateMutexW(null(), 0, mutex.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let ev = OpenEventW(EVENT_MODIFY_STATE, 0, event.as_ptr());
            if !ev.is_null() {
                SetEvent(ev);
            }
            return None;
        }
        Some(ShowSignal(CreateEventW(null(), 0, 0, event.as_ptr())))
    }
}

// ---- Linux (and other non-Windows) ----------------------------------------------------
#[cfg(not(windows))]
#[allow(dead_code)]
pub struct ShowSignal(nix::fcntl::Flock<std::fs::File>);

#[cfg(not(windows))]
unsafe impl Send for ShowSignal {}

#[cfg(not(windows))]
pub fn acquire() -> Option<ShowSignal> {
    use std::fs::OpenOptions;
    use nix::fcntl::{Flock, FlockArg};

    let dir = dirs::config_dir()?.join("Freejazz");
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(".lock");

    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .open(&path)
        .ok()?;

    let locked = Flock::lock(file, FlockArg::LockExclusiveNonblock).ok()?;
    Some(ShowSignal(locked))
}

#[cfg(not(windows))]
pub fn acquire_named(_mutex: &str, _event: &str) -> Option<ShowSignal> {
    acquire()
}

// ---- tests ----------------------------------------------------------------------------

#[cfg(windows)]
#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
    use windows_sys::Win32::System::Threading::WaitForSingleObject;

    #[test]
    fn the_second_launch_is_refused_and_wakes_the_first() {
        let (m, e) = (r"Local\FreejazzTest.Instance", r"Local\FreejazzTest.Show");
        let first = acquire_named(m, e).expect("first instance");
        assert!(acquire_named(m, e).is_none());
        // SAFETY: the event handle is valid.
        assert_eq!(unsafe { WaitForSingleObject(first.0, 1000) }, WAIT_OBJECT_0);
    }
}

#[cfg(not(windows))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_second_launch_is_refused() {
        let first = acquire().expect("first instance");
        // A second call in the same process will fail because flock is per-open-file-description
        // and we already hold it. (In a real multi-process scenario, a second process would
        // also get None.)
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(dirs::config_dir().unwrap().join("Freejazz/.lock"))
            .unwrap();
        assert!(file.lock_exclusive().is_err());
        drop(first);
    }
}