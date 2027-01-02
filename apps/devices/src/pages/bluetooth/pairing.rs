//! Pairing: what BlueZ asks meanwhile, and the answers.

use std::rc::Rc;

use gtk::glib::variant::Variant;
use gtk::prelude::{BoxExt, Cast, EditableExt, EntryExt, WidgetExt};
use gtk::{gio, glib};
use kit_ui as ui;

use super::Bluetooth;
use crate::models::bluetooth::{Device, Pairing, Prompt};
use crate::services::bluez;
use crate::services::bluez::pairing::{self, Call};
use crate::services::bus::{Service, message};

impl Bluetooth {
    pub(super) fn pair(self: &Rc<Self>, device: Device) {
        self.with_adapter(move |this, bus, adapter| async move {
            this.start(&device.path, "Pairing…");
            this.pairing.replace(Some(Pairing {
                path: device.path.clone(),
                keyboard: device.icon == "input-keyboard",
            }));
            this.stop_scan(&bus, &adapter).await;
            let result = this.run_pairing(&bus, &device.path).await;
            this.pairing.replace(None);
            this.question.replace(None);
            this.finish(&device.path, result.err().map(|error| message(&error)));
        });
    }

    async fn run_pairing(self: &Rc<Self>, bus: &Service, path: &str) -> Result<(), glib::Error> {
        if !self.agent_ready.get() {
            let this = self.clone();
            pairing::export(bus, move |method, args, invocation| {
                this.on_agent_call(method, args, invocation);
            })?;
            self.agent_ready.set(true);
        }
        pairing::pair(bus, path).await?;
        self.update(|view| {
            view.prompt = None;
            view.notes.insert(path.to_owned(), "Connecting…".to_owned());
        });
        // Not every device has something to connect to; pairing still worked.
        let _ = bluez::connect(bus, path).await;
        Ok(())
    }

    fn on_agent_call(
        self: &Rc<Self>,
        method: &str,
        args: &Variant,
        invocation: gio::DBusMethodInvocation,
    ) {
        let call = pairing::read_call(method, args, self.pairing.borrow().as_ref());
        match call {
            Call::Stop => {
                self.question.replace(None);
                self.update(|view| view.prompt = None);
                invocation.return_value(None);
            }
            Call::Accept => invocation.return_value(None),
            Call::Refuse(reason) => pairing::refuse(invocation, reason),
            Call::Show(prompt, reply) => {
                invocation.return_value(reply.as_ref());
                self.update(|view| view.prompt = prompt);
            }
            Call::Ask(prompt) => self.ask(prompt, invocation),
        }
    }

    fn ask(self: &Rc<Self>, prompt: Prompt, invocation: gio::DBusMethodInvocation) {
        self.question.replace(Some(invocation));
        self.update(|view| view.prompt = Some(prompt));
    }

    /// Answers the open question: `None` rejects, `Some(value)` accepts.
    fn answer(self: &Rc<Self>, reply: Option<Option<Variant>>) {
        if let Some(invocation) = self.question.take() {
            match reply {
                Some(value) => invocation.return_value(value.as_ref()),
                None => pairing::refuse(invocation, "Pairing canceled"),
            }
        }
        self.update(|view| view.prompt = None);
    }

    /// The question, below the row of the device.
    pub(super) fn render_prompt(self: &Rc<Self>, prompt: &Prompt) {
        match prompt {
            Prompt::Show(code) => {
                self.list.append(&ui::label(
                    "Type this on the device, then press Enter:",
                    &["dim"],
                ));
                self.list.append(&ui::label(code, &["code"]));
            }
            Prompt::Enter { digits } => {
                self.list
                    .append(&ui::label("Enter the code of the device:", &["dim"]));
                let entry = ui::entry("Code of the device", "");
                entry.set_max_length(16);
                entry.set_hexpand(true);
                if *digits {
                    entry.set_max_length(6);
                    entry.set_input_purpose(gtk::InputPurpose::Digits);
                }
                let submit = {
                    let (this, entry, digits) = (self.clone(), entry.clone(), *digits);
                    move || {
                        let reply = pairing::code(&entry.text(), digits);
                        // Leave the prompt open until the code is usable.
                        if reply.is_some() {
                            this.answer(Some(reply));
                        }
                    }
                };
                entry.connect_activate({
                    let submit = submit.clone();
                    move |_| submit()
                });
                let pair = ui::action("Pair", submit);
                self.list
                    .append(&ui::hbox(8, &[entry.upcast_ref(), pair.upcast_ref()]));
                entry.grab_focus();
            }
            Prompt::Confirm(code) => {
                let text = match code {
                    Some(_) => "Does the device show this code?",
                    None => "Pair with this device?",
                };
                self.list.append(&ui::label(text, &["dim"]));
                if let Some(code) = code {
                    self.list.append(&ui::label(code, &["code"]));
                }
                let (yes, no) = (self.clone(), self.clone());
                let reject = ui::action("Reject", move || no.answer(None));
                let allow = ui::action("Allow", move || yes.answer(Some(None)));
                self.list
                    .append(&ui::hbox(8, &[reject.upcast_ref(), allow.upcast_ref()]));
            }
        }
    }
}
