//! Power menu: one row of tiles in the middle of a dimmed screen.
//!
//! A tile acts at once, without a confirmation.

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::ApplicationExt;
use kit_ui as ui;

use super::popups;
use crate::services::power::{self, Action};

/// What to do once the menu has closed.
pub type Chosen = Rc<Cell<Option<&'static Action>>>;

pub fn open(app: &gtk::Application, chosen: &Chosen) {
    let actions = power::actions();
    let choose = {
        let (app, chosen) = (app.clone(), chosen.clone());
        move |action: &'static Action| {
            // Only the first choice counts.
            if chosen.get().is_none() {
                chosen.set(Some(action));
                app.quit();
            }
        }
    };
    let row = row(&actions, &choose);
    popups(app).open_dimmed(&row, move |letter| {
        let action = actions.iter().find(|action| action.key == letter);
        action.map(|action| choose(action)).is_some()
    });
}

/// The tiles. `choose` gets the one that is pressed.
fn row(
    actions: &[&'static Action],
    choose: &(impl Fn(&'static Action) + Clone + 'static),
) -> gtk::Box {
    ui::tiles(actions.iter().map(|&action| {
        let choose = choose.clone();
        let danger = action.name == "shutdown";
        ui::tile(action.icon, action.text, action.key, danger, move || {
            choose(action);
        })
    }))
}

/// Looks like the menu and does nothing.
pub fn sample() -> gtk::Box {
    row(&power::ACTIONS.each_ref(), &|_| {})
}
