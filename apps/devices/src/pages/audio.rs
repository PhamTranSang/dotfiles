//! Volume slider and output list.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::{BoxExt, ButtonExt, Cast, WidgetExt};
use gtk::{gio, glib};
use kit_ui as ui;

use crate::models::sound::{Output, Volume};
use crate::pages::{SPEAKER, volume};
use crate::services::coalesce::Coalesce;
use crate::services::{output, pactl};

pub struct Audio {
    pub root: gtk::Box,
    level: Rc<ui::Level>,
    outputs: gtk::Box,
    shown: RefCell<Option<Vec<Output>>>,
    updates: Rc<Coalesce>,
    events: RefCell<Option<gio::Subprocess>>,
}

impl Audio {
    pub fn new() -> Rc<Self> {
        let level = volume("Volume", SPEAKER, "sink", "@DEFAULT_SINK@");
        let outputs = ui::vbox(2);

        let root = ui::card(&[
            level.root.upcast_ref(),
            ui::label("Output", &["dim"]).upcast_ref(),
            outputs.upcast_ref(),
        ]);

        let audio = Rc::new(Self {
            root,
            level,
            outputs,
            shown: RefCell::default(),
            updates: Rc::default(),
            events: RefCell::default(),
        });
        let weak = Rc::downgrade(&audio);
        let reload = move || {
            if let Some(audio) = weak.upgrade() {
                audio.reload();
            }
        };
        audio.level.connect_sent(reload.clone());
        audio
            .events
            .replace(pactl::subscribe(output::EVENTS, reload));
        audio.reload();
        audio
    }

    pub fn focus(&self) {
        self.level.focus();
    }

    pub fn stop(&self) {
        if let Some(events) = self.events.take() {
            events.force_exit();
        }
    }

    /// Reads the audio state again.
    fn reload(self: &Rc<Self>) {
        let audio = self.clone();
        self.updates.trigger(async move || {
            let (volume, outputs) = output::read().await;
            audio.show(volume, outputs);
        });
    }

    fn show(self: &Rc<Self>, volume: Option<Volume>, outputs: Vec<Output>) {
        self.level.show(volume);
        if self.shown.borrow().as_ref() == Some(&outputs) {
            return;
        }
        ui::clear(&self.outputs);
        if outputs.is_empty() {
            self.outputs
                .append(&ui::label("No outputs available", &["dim"]));
        }
        for output in &outputs {
            self.outputs.append(&self.output_row(output));
        }
        self.shown.replace(Some(outputs));
    }

    fn output_row(self: &Rc<Self>, output: &Output) -> gtk::Button {
        let button = ui::choice_row(&output.label, output.current);
        if !output.current {
            let (audio, output) = (self.clone(), output.clone());
            button.connect_clicked(move |_| {
                let (audio, output) = (audio.clone(), output.clone());
                glib::spawn_future_local(async move {
                    audio.outputs.set_sensitive(false);
                    output::select(&output).await;
                    audio.outputs.set_sensitive(true);
                    audio.reload();
                });
            });
        }
        button
    }
}
