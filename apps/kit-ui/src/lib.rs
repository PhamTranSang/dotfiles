//! A library to build desktop apps with, on GTK 4.
//!
//! `theme` has the colors and sizes, `components` the parts of a page, and
//! `layout` what is around them: lines, columns, windows and popups. All of it is
//! also here at the top, so that an app writes `use kit_ui as ui;` and then
//! `ui::card(..)`.
//!
//! Nothing here knows an app, or where its data comes from: a component gets
//! what it shows, and calls a closure when the user does something. The styles
//! of all components are loaded by `theme::load`; an app needs none of its own.

pub mod components;
mod draw;
pub mod layout;
pub mod theme;

pub use components::app_icon::app_icon;
pub use components::box_map::{Area, BoxMap};
pub use components::button::{Kind, action, button, choice_row, describe, picture_button, primary};
pub use components::calendar::{Calendar, Note};
pub use components::card::{card, setting, settings_card};
pub use components::chart::Bars;
pub use components::chart_list::{ChartInfo, ChartList, Reading};
pub use components::dropdown::{Choice, Dropdown};
pub use components::entry::{entry, password, search};
pub use components::facts::{details, field};
pub use components::form::{ask, buttons, confirm, form};
pub use components::gallery::{
    gallery, mark, picture_tile, text_thumbnail, thumbnail, window_sample,
};
pub use components::inline_form::InlineForm;
pub use components::item_row::item_row;
pub use components::level::Level;
pub use components::menu_picker::{MenuItem, menu_picker};
pub use components::meter::Meter;
pub use components::notice::Notice;
pub use components::prompt::{PasswordPrompt, prompt};
pub use components::set_class;
pub use components::slider::{NumberSlider, slider};
pub use components::swatches::{ORIGINAL, Swatches};
pub use components::switch::{SwitchHeader, switch};
pub use components::table::{
    Column, Icon, Item, List, Row, Section, Table, TableStyle, watch_press,
};
pub use components::text::{headline, label, wide_label};
pub use components::tile::{tile, tiles};
pub use layout::popup::{Popups, panel, side_panel, warm_up};
pub use layout::shell::{Page, Shell, fill_page};
pub use layout::{clear, hbox, scroll, vbox};
