//! Freejazz, the app: everything but `main` (so integration tests reach the device
//! manager).

pub mod app;
pub mod autostart;
pub mod backups;
pub mod designs;
pub mod device;
pub mod keyboard;
pub mod live;
pub mod mem;
pub mod mock;
pub mod paths;
pub mod profiles;
pub mod sections;
pub mod settings;
pub mod single_instance;
pub mod state;
// lib.rs
#[cfg(windows)]
pub mod tray;
#[cfg(not(windows))]
pub mod tray {
    use std::sync::atomic::AtomicBool;

    #[derive(Debug, Clone, PartialEq)]
    pub enum TrayCommand {
        Open,
        StopEffect,
        Quit,
    }

    pub struct TrayFlags {
        pub hidden: AtomicBool,
        pub ready: AtomicBool,
    }

    impl Clone for TrayFlags {
        fn clone(&self) -> Self {
            Self {
                hidden: AtomicBool::new(self.hidden.load(std::sync::atomic::Ordering::SeqCst)),
                ready: AtomicBool::new(self.ready.load(std::sync::atomic::Ordering::SeqCst)),
            }
        }
    }

    impl Default for TrayFlags {
        fn default() -> Self {
            Self {
                hidden: AtomicBool::new(false),
                ready: AtomicBool::new(false),
            }
        }
    }

    pub fn spawn<T: Send + 'static, I>(
        _signal: T,
        _icon: I,
        _tx: std::sync::mpsc::Sender<TrayCommand>,
        _ctx: eframe::egui::Context,
        _flags: std::sync::Arc<TrayFlags>,
    ) {
    }
}
pub mod ui;
pub mod updater;