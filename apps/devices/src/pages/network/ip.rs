//! The form for the address of a connection.

use std::cell::Cell;
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::{BoxExt, EditableExt, WidgetExt};
use kit_ui::{self as ui, Choice, Dropdown};

use super::Network;
use crate::models::network::{IpForm, Link};
use crate::services::nm::{self, connect};

impl Network {
    pub(super) fn edit_button(self: &Rc<Self>, key: &str, link: &Link) -> gtk::Button {
        let (this, key, link) = (self.clone(), key.to_owned(), link.clone());
        ui::action("Edit IP", move || {
            if this.form.is_open(&key) {
                this.close_form();
                return;
            }
            let (this, key, link) = (this.clone(), key.clone(), link.clone());
            glib::spawn_future_local(async move {
                let (Some(nm), Some(connection)) = (this.nm.clone(), link.connection.clone())
                else {
                    return;
                };
                if let Ok(settings) = nm::settings(&nm, &connection).await {
                    let values = IpForm::read(&settings, link.ip.as_ref());
                    let form = this.ip_form(&key, &link, values);
                    this.form.open(&key, &form);
                    this.render();
                }
            });
        })
    }

    fn ip_form(self: &Rc<Self>, key: &str, link: &Link, values: IpForm) -> gtk::Box {
        let form = ui::form();
        let field = |name: &str, value: &str, hint: &str| {
            let entry = ui::entry(name, hint);
            entry.set_text(value);
            let row = ui::field(name, &entry);
            (row, entry)
        };
        let (address_row, address) = field("Address", &values.address, "192.168.1.10/24");
        let (gateway_row, gateway) = field("Gateway", &values.gateway, "192.168.1.1");
        let (dns_row, dns) = field("DNS", &values.dns, "Automatic");
        let manual = Rc::new(Cell::new(values.manual));
        let show = {
            let (address_row, gateway_row) = (address_row.clone(), gateway_row.clone());
            move |manual: bool| {
                address_row.set_visible(manual);
                gateway_row.set_visible(manual);
            }
        };
        show(values.manual);
        let method = Dropdown::new("Address type", {
            let manual = manual.clone();
            move |id| {
                manual.set(id == "manual");
                show(manual.get());
            }
        });
        let choice = |id: &str, label: &str| Choice {
            id: id.to_owned(),
            label: label.to_owned(),
        };
        method.show(
            &[
                choice("auto", "Automatic (DHCP)"),
                choice("manual", "Fixed address"),
            ],
            if values.manual { "manual" } else { "auto" },
        );
        let error = ui::label("", &["error"]);
        error.set_wrap(true);
        error.set_visible(false);

        let apply = ui::action("Apply", {
            let (this, key, link) = (self.clone(), key.to_owned(), link.clone());
            let (address, gateway, dns) = (address.clone(), gateway.clone(), dns.clone());
            let error = error.clone();
            // The closure keeps the drop-down's logic alive as long as the form.
            let _method = method.clone();
            move || {
                let _ = &_method;
                let values = IpForm {
                    manual: manual.get(),
                    address: address.text().into(),
                    gateway: gateway.text().into(),
                    dns: dns.text().into(),
                };
                match values.apply(&nm::Settings::new()) {
                    Ok(_) => this.apply_ip(&key, &link, values),
                    Err(text) => {
                        error.set_text(&text);
                        error.set_visible(true);
                    }
                }
            }
        });
        let cancel = {
            let this = self.clone();
            ui::action("Cancel", move || this.close_form())
        };
        form.append(&method.root);
        for row in [&address_row, &gateway_row, &dns_row] {
            form.append(row);
        }
        form.append(&error);
        form.append(&ui::buttons(&[&cancel, &apply]));
        form
    }

    /// Saves new IP settings and reconnects; if that fails, goes back.
    fn apply_ip(self: &Rc<Self>, key: &str, link: &Link, values: IpForm) {
        let Some(connection) = link.connection.clone() else {
            return;
        };
        if self.view.borrow().busy {
            return;
        }
        self.form.close();
        self.applying.set(true);
        let (this, link) = (self.clone(), link.clone());
        self.run(key, "Applying…", async move |nm| {
            let result = connect::change_ip(&nm, &connection, &link, &values).await;
            this.applying.set(false);
            result
        });
    }
}
