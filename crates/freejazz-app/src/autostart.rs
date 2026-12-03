//! Launch with Windows: a value in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
//! running the exe with `--tray` (window hidden). Off by default. The registry key is a
//! parameter so tests never touch the real one.

use std::path::Path;

#[cfg(windows)]
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
#[cfg(windows)]
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const RUN_VALUE: &str = "Freejazz";

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The command registered for `exe`.
pub fn command_for(exe: &Path) -> String {
    format!("\"{}\" --tray", exe.display())
}

/// The command stored under `key`, if any.
#[cfg(windows)]
pub fn registered_at(key: &str) -> Option<String> { /* текущий код */ }

#[cfg(not(windows))]
pub fn registered_at(_key: &str) -> Option<String> { None }

#[cfg(windows)]
pub fn set_at(key: &str, command: Option<&str>) -> Result<(), String> { /* текущий код */ }

#[cfg(not(windows))]
pub fn set_at(_key: &str, command: Option<&str>) -> Result<(), String> {
    let dir = dirs::config_dir().ok_or("no config dir")?.join("autostart");
    match command {
        Some(cmd) => {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            std::fs::write(
                dir.join("freejazz.desktop"),
                format!("[Desktop Entry]\nType=Application\nName=Freejazz\nExec={cmd}\n"),
            )
                .map_err(|e| e.to_string())?;
        }
        None => {
            let _ = std::fs::remove_file(dir.join("freejazz.desktop"));
        }
    }
    Ok(())
}

/// Turns the launch with Windows on or off in the real `Run` key.
pub fn set(enabled: bool) -> Result<(), String> {
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        set_at(RUN_KEY, Some(&command_for(&exe)))
    } else {
        set_at(RUN_KEY, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_quotes_the_exe_and_hides_the_window() {
        let cmd = command_for(Path::new(r"C:\Program Files\Freejazz\freejazz.exe"));
        assert_eq!(cmd, r#""C:\Program Files\Freejazz\freejazz.exe" --tray"#);
    }

    #[test]
    fn the_run_value_roundtrips_in_a_scratch_key() {
        let key = r"Software\FreejazzTest\Run";
        assert_eq!(registered_at(key), None);
        set_at(key, Some(r#""C:\x\freejazz.exe" --tray"#)).unwrap();
        assert_eq!(
            registered_at(key).as_deref(),
            Some(r#""C:\x\freejazz.exe" --tray"#)
        );
        set_at(key, None).unwrap();
        assert_eq!(registered_at(key), None);
        set_at(key, None).unwrap(); // removing twice is fine
    }
}