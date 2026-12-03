//! Memory: gives the working set back to Windows (the pages stay mapped and return on
//! demand). Used when the window is hidden and after a long idle.

/// Trims the working set of this process.
#[cfg(windows)]
pub fn trim_working_set() { /* текущий код */ }

#[cfg(not(windows))]
pub fn trim_working_set() { /* no-op */ }