//! "Test & Calibration": a key test (keys light up on the keyboard view as they are
//! pressed; with the experimental depth stream, also how far they travel) and the
//! calibration wizard. Neither edits the snapshot, so "Apply" is not involved.
//!
//! UNVERIFIED-HW: the depth stream (0x66 / 0xFB / 0x67) and the calibration (0x64 /
//! 0x65) were never sent to a keyboard; both stay off until the user asks.

pub mod calibration;
pub mod key_test;

use eframe::egui::{self, RichText, Ui};
use egui_phosphor::regular as i;

use super::{error_line, heading, hint, switch};
use crate::app::AppState;
use crate::device::{DeviceHandle, Event, Probe, Request};
use crate::keyboard::{KeyLook, Layout};
use crate::ui::theme::{self, Palette};
use crate::ui::{ButtonKind, button};
use calibration::{Calibration, Phase};
use key_test::{KeyTest, mm_text};

const NEEDS_EXPERIMENTAL: &str =
    "Requires experimental features (Settings): never tried on this keyboard.";

/// What the panel remembers between frames.
#[derive(Default)]
pub struct TestUi {
    pub keys: KeyTest,
    pub calibration: Calibration,
    /// The 0xFB stream the keyboard confirmed.
    probe: Option<Probe>,
    /// Sent to the keyboard by the app.
    requests: Vec<Request>,
}

impl TestUi {
    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.requests)
    }

    /// The worker's news about the 0xFB stream.
    pub fn on_event(&mut self, event: &Event) {
        match event {
            Event::Probe(kind) => {
                self.probe = *kind;
                self.calibration.running(*kind == Some(Probe::Calibration));
                if *kind != Some(Probe::KeyTest) {
                    self.keys.stroke.clear();
                }
            }
            Event::Axis(report) => match self.probe {
                Some(Probe::KeyTest) => self.keys.on_report(report),
                Some(Probe::Calibration) => self.calibration.on_report(report),
                None => {}
            },
            Event::Disconnected => {
                self.probe = None;
                self.calibration.abort();
                self.keys.stroke.clear();
            }
            _ => {}
        }
    }

    /// Leaving the section ends any stream.
    pub fn leave(&mut self, device: &DeviceHandle) {
        self.keys.stop_hook();
        self.calibration.abort();
        if self.probe.is_some() {
            device.send(Request::ProbeStop);
        }
    }

    /// Colours and badge of one key of the keyboard view.
    pub fn decorate(&self, index: u8, look: &mut KeyLook, p: &Palette) {
        if self.keys.stroke.contains_key(&index) {
            // the badge (travel) is drawn in the accent colour: a soft fill keeps it readable
            look.fill = Some(p.accent_soft);
        } else if self.keys.pressed.contains(&index) {
            look.fill = Some(p.accent);
        } else if self.keys.tested.contains(&index) || self.calibration.calibrated.contains(&index)
        {
            look.fill = Some(p.success.gamma_multiply(if p.dark { 0.45 } else { 0.6 }));
        }
        if let Some(&s) = self.keys.stroke.get(&index) {
            look.badge = Some(format!("{:.1}", f32::from(s) / 100.0).replace('.', ","));
        }
    }

    /// Screenshot aid (`--demo-test test|calibration`).
    pub fn demo(&mut self, what: &str) {
        let layout = Layout::ak980max();
        let order = layout.row_order();
        if what == "calibration" {
            self.probe = Some(Probe::Calibration);
            self.calibration.running(true);
            self.calibration.calibrated = order.iter().copied().take(54).collect();
        } else {
            self.probe = Some(Probe::KeyTest);
            self.keys.tested = order.iter().copied().skip(30).take(22).collect();
            for (n, &index) in order.iter().skip(34).take(3).enumerate() {
                self.keys.stroke.insert(index, [120, 250, 360][n]);
                self.keys.last = Some(index);
            }
        }
    }
}

pub fn show(ui: &mut Ui, p: &Palette, state: &mut AppState, st: &mut TestUi) {
    let layout = Layout::ak980max();
    // Space / Enter must test keys, not press whichever button was clicked last.
    ui.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
    st.keys.start_hook();
    ui.input(|input| st.keys.read_input(input, layout));
    let calibrating = st.probe == Some(Probe::Calibration);

    ui.columns(2, |cols| {
        key_test_column(&mut cols[0], p, state, st, layout, calibrating);
        calibration_column(&mut cols[1], p, state, st, layout);
    });
}

fn key_test_column(
    ui: &mut Ui,
    p: &Palette,
    state: &AppState,
    st: &mut TestUi,
    layout: &Layout,
    calibrating: bool,
) {
    let busy = state.busy;
    heading(ui, p, "Key test");
    hint(
        ui,
        p,
        "Press your keys: they light up on the keyboard view.",
    );
    hint(
        ui,
        p,
        "Shift, Ctrl, Alt: left side. Caps Lock and Num Lock not shown.",
    );
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "{} / {} keys tested",
                st.keys.tested.len(),
                layout.keys.len()
            ))
                .font(theme::strong(13.5))
                .color(p.text),
        );
        if button(ui, p, ButtonKind::Secondary, None, "Clear", true).clicked() {
            st.keys.clear();
        }
    });

    ui.add_space(6.0);
    heading(ui, p, "Key travel depth (experimental)");
    hint(
        ui,
        p,
        "Asks the keyboard to report the travel of each key (a test command the \
         official site never sends to this model). Disabled by default; try with caution.",
    );
    if !state.experimental {
        hint(ui, p, NEEDS_EXPERIMENTAL);
    }
    let mut on = st.probe == Some(Probe::KeyTest);
    if super::row(ui, p, "Try key travel (experimental)", |ui| {
        let usable = state.experimental || on;
        switch(
            ui,
            p,
            &mut on,
            usable && state.connected && !busy && !calibrating,
        )
            .changed()
    })
        .inner
    {
        st.requests.push(if on {
            Request::ProbeStart(Probe::KeyTest)
        } else {
            Request::ProbeStop
        });
    }
    if on {
        match st
            .keys
            .last
            .and_then(|k| st.keys.stroke.get(&k).map(|s| (k, *s)))
        {
            Some((k, s)) => {
                let name = layout.key(k).map_or("?", |d| d.label.as_str());
                hint(ui, p, &format!("Key {name}: {}", mm_text(s)));
            }
            None => hint(ui, p, "Press a key to see its travel."),
        }
    }
}

fn calibration_column(
    ui: &mut Ui,
    p: &Palette,
    state: &AppState,
    st: &mut TestUi,
    layout: &Layout,
) {
    let busy = state.busy;
    heading(ui, p, "Calibration wizard (experimental)");
    match st.calibration.phase {
        Phase::Idle | Phase::Done => {
            if st.calibration.phase == Phase::Done {
                hint(
                    ui,
                    p,
                    &format!(
                        "Calibration complete: {} keys calibrated out of {}.",
                        st.calibration.calibrated.len(),
                        layout.keys.len()
                    ),
                );
            }
            hint(
                ui,
                p,
                "Recalibrates the travel of all keys. A keyboard backup is taken \
                 first. A command the official site does not use for this model.",
            );
            if button(
                ui,
                p,
                ButtonKind::Secondary,
                Some(i::SLIDERS_HORIZONTAL),
                "Start calibration",
                state.experimental && state.connected && !busy && st.probe.is_none(),
            )
                .clicked()
            {
                st.requests.push(Request::ProbeStart(Probe::Calibration));
            }
            if !state.experimental {
                hint(ui, p, NEEDS_EXPERIMENTAL);
            }
        }
        Phase::Running => {
            hint(
                ui,
                p,
                "Press each key all the way down, one after another. Calibrated keys \
                 turn green.",
            );
            let done = st.calibration.calibrated.len();
            ui.add(
                egui::ProgressBar::new(st.calibration.progress(layout.keys.len()))
                    .desired_width(320.0)
                    .text(format!("{done} / {}", layout.keys.len())),
            );
            if button(ui, p, ButtonKind::Primary, Some(i::CHECK), "Finish", true).clicked() {
                st.calibration.finish();
                st.requests.push(Request::ProbeStop);
            }
        }
    }
    if st.probe.is_some() && !state.connected {
        error_line(ui, p, "Keyboard disconnected.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_events_drive_the_wizard_and_the_depth_readout() {
        let mut t = TestUi::default();
        t.on_event(&Event::Probe(Some(Probe::Calibration)));
        assert_eq!(t.calibration.phase, Phase::Running);
        t.calibration.finish();
        t.on_event(&Event::Probe(None));
        assert_eq!(t.calibration.phase, Phase::Done);
        t.on_event(&Event::Probe(Some(Probe::KeyTest)));
        assert_eq!(t.probe, Some(Probe::KeyTest));
        t.on_event(&Event::Disconnected);
        assert_eq!(t.probe, None);
    }

    #[test]
    fn an_aborted_calibration_is_not_done() {
        // the keyboard stream ends (error, stop by the worker): not "complete"
        let mut t = TestUi::default();
        t.on_event(&Event::Probe(Some(Probe::Calibration)));
        t.on_event(&Event::Probe(None));
        assert_eq!(t.calibration.phase, Phase::Idle);
        // disconnect
        t.on_event(&Event::Probe(Some(Probe::Calibration)));
        t.on_event(&Event::Disconnected);
        assert_eq!(t.calibration.phase, Phase::Idle);
        // the user finishes it
        t.on_event(&Event::Probe(Some(Probe::Calibration)));
        t.calibration.finish();
        t.on_event(&Event::Probe(None));
        assert_eq!(t.calibration.phase, Phase::Done);
        // a new run forgets the finish
        t.on_event(&Event::Probe(Some(Probe::Calibration)));
        t.on_event(&Event::Probe(None));
        assert_eq!(t.calibration.phase, Phase::Idle);
    }

    #[test]
    fn pressed_keys_light_up() {
        let p = Palette::DARK;
        let mut t = TestUi::default();
        t.keys.set_pressed(3, true);
        let mut look = KeyLook::default();
        t.decorate(3, &mut look, &p);
        assert_eq!(look.fill, Some(p.accent));
        t.keys.set_pressed(3, false);
        t.decorate(3, &mut look, &p);
        assert_ne!(look.fill, Some(p.accent));
        let mut other = KeyLook::default();
        t.decorate(4, &mut other, &p);
        assert_eq!(other.fill, None);
    }
}