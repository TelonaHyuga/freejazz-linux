//! "Settings": the GameMode fields the site offers for this model (report rate,
//! stability mode, adaptive calibration), the backups (list, restore, export, import)
//! and the partial / full resets.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText, Ui};
use freejazz_protocol::keyboard::ResetKind;

use super::{error_line, heading, hint, row, switch};
use crate::app::AppState;
use crate::backups::{self, BackupInfo};
use crate::device::Request;
use crate::ui::theme::{self, Palette};
use crate::ui::{ButtonKind, button};

/// Report rates the site offers for this model (protocol.md 6.2).
const RATES_HZ: [u32; 3] = [1000, 4000, 8000];

/// Backups listed at most.
const SHOWN_BACKUPS: usize = 8;

/// The backups folder is read again at most this often while the panel is shown.
const BACKUPS_REFRESH: Duration = Duration::from_secs(3);

/// The backups of the folder, read once and kept a few seconds: the panel is drawn at
/// every frame, the folder need not be read that often.
#[derive(Default)]
pub struct BackupList {
    read: Option<(Instant, PathBuf, Vec<BackupInfo>)>,
}

impl BackupList {
    /// The backups in `dir`, newest first; the folder is read when the list is older
    /// than `max_age`, of another folder, or was [`invalidate`](Self::invalidate)d.
    pub fn get(&mut self, dir: &Path, max_age: Duration) -> &[BackupInfo] {
        let fresh = self
            .read
            .as_ref()
            .is_some_and(|(at, d, _)| d == dir && at.elapsed() < max_age);
        if !fresh {
            self.read = Some((
                Instant::now(),
                dir.to_path_buf(),
                backups::list_backups_in(dir),
            ));
        }
        self.read
            .as_ref()
            .map_or(&[], |(_, _, list)| list.as_slice())
    }

    /// The folder changed (import, restore, reset): read it again next time.
    pub fn invalidate(&mut self) {
        self.read = None;
    }
}

/// What the panel remembers between frames.
#[derive(Default)]
pub struct SettingsUi {
    /// A reset waiting for its confirmation.
    confirm_reset: Option<ResetKind>,
    /// A restore waiting for its confirmation.
    confirm_restore: Option<PathBuf>,
    /// Last result of an export / import: `(is_error, message)`.
    message: Option<(bool, String)>,
    /// What the app should send to the keyboard (restore, reset).
    request: Option<Request>,
    /// The app's own options (tray, launch with Windows).
    pub app: crate::settings::Settings,
    /// The options changed and are to be saved.
    app_changed: bool,
    /// Launch with Windows touches the real registry (off in `--mock`).
    pub real_autostart: bool,
    backups: BackupList,
    /// Looks for and installs newer releases.
    pub updater: crate::updater::Updater,
}

impl SettingsUi {
    /// The request the user confirmed, taken once by the app. A restore or a reset
    /// writes a backup first: the list is read again.
    pub fn take_request(&mut self) -> Option<Request> {
        let request = self.request.take();
        if request.is_some() {
            self.backups.invalidate();
        }
        request
    }

    /// True once after an option of "Application" changed.
    pub fn take_app_changed(&mut self) -> bool {
        std::mem::take(&mut self.app_changed)
    }
}

/// What a reset clears, for its title and its confirmation.
pub fn reset_effect(kind: ResetKind) -> (&'static str, &'static str) {
    match kind {
        ResetKind::Keys => (
            "Reset keys",
            "All key assignments (remaps, assigned macros, DKS, Mod-Tap, \
             Toggle, SOCD, RS) are lost.",
        ),
        ResetKind::Lighting => (
            "Reset lighting",
            "The lighting effect and per-key colours are lost.",
        ),
        ResetKind::Macros => (
            "Reset macros",
            "All macros stored in the keyboard are lost.",
        ),
        ResetKind::All => (
            "Factory reset",
            "Keys, lighting and macros are lost: the keyboard returns to factory state.",
        ),
    }
}

/// The resets offered: only "Factory reset" (the site sends it) until the
/// experimental functions are on.
fn visible_resets(experimental: bool) -> Vec<ResetKind> {
    if experimental {
        vec![
            ResetKind::Keys,
            ResetKind::Lighting,
            ResetKind::Macros,
            ResetKind::All,
        ]
    } else {
        vec![ResetKind::All]
    }
}

/// Where the keyboard's backups are (the mock keeps its own).
fn backups_dir(state: &AppState) -> Option<PathBuf> {
    if state.mock {
        Some(crate::mock::backups_dir())
    } else {
        crate::paths::backups_dir()
    }
}

/// "Application": options that do not touch the keyboard.
fn app_options(ui: &mut Ui, p: &Palette, st: &mut SettingsUi) {
    heading(ui, p, "Application");
    let mut on = st.app.close_to_tray;
    if row(ui, p, "Close = notification area", |ui| {
        switch(ui, p, &mut on, true).changed()
    })
        .inner
    {
        st.app.close_to_tray = on;
        st.app_changed = true;
    }
    let mut on = st.app.autostart;
    if row(ui, p, "Launch with Windows", |ui| {
        switch(ui, p, &mut on, st.real_autostart).changed()
    })
        .inner
    {
        let result = if st.real_autostart {
            crate::autostart::set(on)
        } else {
            Ok(())
        };
        match result {
            Ok(()) => {
                st.app.autostart = on;
                st.app_changed = true;
                st.message = None;
            }
            Err(e) => st.message = Some((true, e)),
        }
    }
    hint(
        ui,
        p,
        "On Windows startup, Freejazz launches in the notification area, window hidden.",
    );
    ui.add_space(10.0);
}

/// "Updates" and "About".
fn updates(ui: &mut Ui, p: &Palette, st: &mut SettingsUi) {
    use crate::updater::{self, UpdateState};
    heading(ui, p, "Updates");
    let mut on = st.app.check_updates;
    let enabled = st.updater.enabled();
    if row(ui, p, "Check for updates on startup", |ui| {
        switch(ui, p, &mut on, enabled).changed()
    })
        .inner
    {
        st.app.check_updates = on;
        st.app_changed = true;
    }
    let busy = st.updater.busy();
    let state = st.updater.state.clone();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if button(
            ui,
            p,
            ButtonKind::Secondary,
            None,
            "Check now",
            enabled && !busy,
        )
            .clicked()
        {
            st.updater.check(true);
        }
        let status = match &state {
            _ if !enabled => "Disabled in demo mode.".to_owned(),
            UpdateState::Checking => "Checking…".to_owned(),
            UpdateState::UpToDate => format!("Freejazz {} is up to date.", updater::VERSION),
            UpdateState::Downloading(r) => format!("Downloading version {}…", r.version),
            _ => String::new(),
        };
        if !status.is_empty() {
            hint(ui, p, &status);
        }
    });
    if let UpdateState::Available(release) | UpdateState::Downloading(release) = &state {
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!("Version {} available", release.version))
                .font(theme::strong(14.0))
                .color(p.text),
        );
        if !release.notes.is_empty() {
            egui::ScrollArea::vertical()
                .id_salt("update-notes")
                .max_height(130.0)
                .show(ui, |ui| hint(ui, p, &release.notes));
        }
        hint(
            ui,
            p,
            "The update is verified (SHA-256), then Freejazz closes and relaunches.",
        );
        if button(
            ui,
            p,
            ButtonKind::Primary,
            None,
            "Update",
            matches!(state, UpdateState::Available(_)),
        )
            .clicked()
        {
            st.updater.start_update();
        }
    }
    if let Some(e) = st.updater.error.clone() {
        error_line(ui, p, &e);
    }
    ui.add_space(10.0);
    heading(ui, p, "About");
    ui.horizontal(|ui| {
        hint(
            ui,
            p,
            &format!("Freejazz {} · MIT licence ·", updater::VERSION),
        );
        if ui.link("github.com/fraustiz/freejazz").clicked() {
            updater::open_url(updater::REPO_URL);
        }
    });
    ui.add_space(10.0);
}

pub fn show(ui: &mut Ui, p: &Palette, state: &mut AppState, st: &mut SettingsUi) {
    app_options(ui, p, st);
    updates(ui, p, st);
    let busy = state.busy;
    let dirty = state.dirty;
    let dir = backups_dir(state);
    let experimental = state.experimental;
    let (Some(edited), Some(base)) = (state.edited.as_mut(), state.snapshot.as_ref()) else {
        return;
    };
    let pid = base.info.pid;

    heading(ui, p, "Keyboard");
    let game = &mut edited.game_mode;
    let current = game.report_rate();
    let mut picked = None;
    row(ui, p, "Report rate", |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for hz in RATES_HZ {
            if crate::ui::shell::chip(ui, p, &format!("{hz} Hz"), current == Some(hz)).clicked() {
                picked = Some(hz);
            }
        }
    });
    if let Some(hz) = picked
        && let Err(e) = game.set_report_rate(hz)
    {
        st.message = Some((true, e.to_string()));
    }
    if current.is_none() {
        hint(
            ui,
            p,
            &format!(
                "Current rate unknown (code {}).",
                game.report_rate_code()
            ),
        );
    }
    hint(
        ui,
        p,
        "Changing the rate reconnects the keyboard over USB: allow a few seconds.",
    );
    let mut on = game.stability_mode() != 0;
    if row(ui, p, "Stability mode", |ui| {
        switch(ui, p, &mut on, true).changed()
    })
        .inner
    {
        game.set_stability_mode(u8::from(on));
    }
    let mut on = game.auto_calibration() != 0;
    if row(ui, p, "Adaptive calibration (beta)", |ui| {
        switch(ui, p, &mut on, true).changed()
    })
        .inner
    {
        game.set_auto_calibration(u8::from(on));
    }

    // backups
    ui.add_space(10.0);
    heading(ui, p, "Backups");
    hint(
        ui,
        p,
        "A backup of the keyboard's state is taken before every restore and every reset.",
    );
    let list: Vec<BackupInfo> = match dir.as_deref() {
        Some(d) => st
            .backups
            .get(d, BACKUPS_REFRESH)
            .iter()
            .filter(|b| b.pid == pid)
            .cloned()
            .collect(),
        None => Vec::new(),
    };
    if list.is_empty() {
        hint(ui, p, "No backup of this keyboard.");
    }
    for b in list.iter().take(SHOWN_BACKUPS) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let tag = if b.pre_restore {
                " · pre-restore"
            } else {
                ""
            };
            ui.allocate_ui_with_layout(
                egui::vec2(250.0, 30.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.label(
                        RichText::new(format!("{}{tag}", b.when()))
                            .font(theme::regular(13.5))
                            .color(p.text),
                    );
                },
            );
            if st.confirm_restore.as_ref() == Some(&b.path) {
                hint(ui, p, "Replaces the keyboard's configuration:");
                if button(ui, p, ButtonKind::Primary, None, "Confirm", !busy).clicked() {
                    st.request = Some(Request::Restore(Some(b.path.clone())));
                    st.confirm_restore = None;
                }
                if button(ui, p, ButtonKind::Secondary, None, "Cancel", true).clicked() {
                    st.confirm_restore = None;
                }
            } else {
                if button(ui, p, ButtonKind::Secondary, None, "Restore", !busy).clicked() {
                    st.confirm_restore = Some(b.path.clone());
                }
                if button(ui, p, ButtonKind::Secondary, None, "Export", true).clicked()
                    && let Some(m) = export(&b.path)
                {
                    st.message = Some(m);
                }
            }
        });
    }
    if list.len() > SHOWN_BACKUPS {
        hint(
            ui,
            p,
            &format!("… and {} older.", list.len() - SHOWN_BACKUPS),
        );
    }
    if button(
        ui,
        p,
        ButtonKind::Secondary,
        None,
        "Import backup…",
        dir.is_some(),
    )
        .clicked()
        && let Some(dir) = dir.as_deref()
    {
        st.message = import(dir);
        st.backups.invalidate();
    }
    match &st.message {
        Some((true, text)) => error_line(ui, p, text),
        Some((false, text)) => hint(ui, p, text),
        None => {}
    }

    // experimental
    ui.add_space(10.0);
    heading(ui, p, "Experimental features");
    hint(
        ui,
        p,
        "Actions the official site never sends to this model (partial resets, \
         calibration, key depth): never tried on this keyboard. Disabled on every \
         startup.",
    );
    row(ui, p, "Enable experimental features", |ui| {
        switch(ui, p, &mut state.experimental, true)
    });

    // resets
    ui.add_space(10.0);
    heading(ui, p, "Reset");
    hint(
        ui,
        p,
        "Erases settings in the keyboard. A confirmation message explains what will be lost.",
    );
    if !experimental {
        hint(
            ui,
            p,
            "Partial resets require experimental features.",
        );
    }
    ui.horizontal_wrapped(|ui| {
        for kind in visible_resets(experimental) {
            let (title, _) = reset_effect(kind);
            if button(ui, p, ButtonKind::Secondary, None, title, !busy).clicked() {
                st.confirm_reset = Some(kind);
            }
        }
    });

    if let Some(kind) = st.confirm_reset {
        let (title, lost) = reset_effect(kind);
        let modal = egui::Modal::new(egui::Id::new("reset-confirm")).show(ui.ctx(), |ui| {
            ui.set_width(380.0);
            heading(ui, p, title);
            ui.add_space(6.0);
            ui.label(RichText::new(lost).font(theme::regular(13.5)).color(p.text));
            ui.add_space(4.0);
            hint(
                ui,
                p,
                "The current keyboard state is saved first: \"Restore\" puts it back.",
            );
            if dirty {
                hint(ui, p, "Unapplied changes will be discarded.");
            }
            ui.add_space(10.0);
            let mut go = false;
            let mut cancel = false;
            ui.horizontal(|ui| {
                // UNVERIFIED-HW: never run during development.
                go = button(ui, p, ButtonKind::Primary, None, "Reset", !busy).clicked();
                cancel = button(ui, p, ButtonKind::Secondary, None, "Cancel", true).clicked();
            });
            (go, cancel)
        });
        let (go, cancel) = modal.inner;
        if go {
            st.request = Some(Request::FactoryReset(kind));
            st.confirm_reset = None;
        } else if cancel || modal.should_close() {
            st.confirm_reset = None;
        }
    }
}

/// "Export": asks where, copies the file; `None` when the dialog is cancelled.
fn export(src: &std::path::Path) -> Option<(bool, String)> {
    let name = src
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("backup.json");
    let dest = rfd::FileDialog::new()
        .set_file_name(name)
        .add_filter("Freejazz backup", &["json"])
        .save_file()?;
    Some(match backups::export_backup(src, &dest) {
        Ok(()) => (false, format!("Backup exported: {}", dest.display())),
        Err(e) => (true, crate::device::french(&e)),
    })
}

/// "Import": asks which file, checks it and copies it into `dir`.
fn import(dir: &std::path::Path) -> Option<(bool, String)> {
    let src = rfd::FileDialog::new()
        .add_filter("Freejazz backup", &["json"])
        .pick_file()?;
    Some(match backups::import_backup(&src, dir) {
        Ok(path) => (
            false,
            format!(
                "Backup imported: {}",
                path.file_name().unwrap_or_default().to_string_lossy()
            ),
        ),
        Err(e) => (true, crate::device::french(&e)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_reset_names_what_is_lost() {
        for kind in [
            ResetKind::Keys,
            ResetKind::Lighting,
            ResetKind::Macros,
            ResetKind::All,
        ] {
            let (title, lost) = reset_effect(kind);
            assert!(title.contains("Reset") || title.contains("reset"), "{title}");
            assert!(lost.contains("lost"), "{lost}");
        }
        assert!(reset_effect(ResetKind::Macros).1.contains("macros"));
        assert!(
            reset_effect(ResetKind::Lighting).1.contains("lighting")
                || reset_effect(ResetKind::Lighting).1.contains("colour")
        );
    }

    #[test]
    fn the_backup_list_is_not_read_at_every_frame() {
        let dir = tempfile::tempdir().unwrap();
        let mut list = BackupList::default();
        assert!(list.get(dir.path(), Duration::from_secs(60)).is_empty());
        std::fs::write(dir.path().join("ak980max-8043-20261025-100349.json"), "{}").unwrap();
        // the next frames reuse the list
        assert!(list.get(dir.path(), Duration::from_secs(60)).is_empty());
        // read again once stale, or invalidated
        assert_eq!(list.get(dir.path(), Duration::ZERO).len(), 1);
        std::fs::write(dir.path().join("ak980max-8043-20261025-100350.json"), "{}").unwrap();
        assert_eq!(list.get(dir.path(), Duration::from_secs(60)).len(), 1);
        list.invalidate();
        assert_eq!(list.get(dir.path(), Duration::from_secs(60)).len(), 2);
    }

    #[test]
    fn partial_resets_need_the_experimental_switch() {
        assert_eq!(visible_resets(false), vec![ResetKind::All]);
        assert_eq!(visible_resets(true).len(), 4);
    }

    #[test]
    fn rates_edit_the_game_mode_code() {
        let mut g = crate::mock::fixture().game_mode;
        assert_eq!(g.report_rate(), Some(8000));
        g.set_report_rate(4000).unwrap();
        assert_eq!(g.report_rate_code(), 5);
        assert!(g.set_report_rate(500).is_err());
    }
}