//! Appearance page: theme, accent color and mouse pointer.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::{BoxExt, ButtonExt, Cast, WidgetExt};
use kit_ui::{self as ui, Choice, Dropdown, Notice, ORIGINAL, Swatches};

use crate::services::cursor::{self, Cursor};
use crate::services::interface;
use crate::services::themes::{self, THEMES};

const SIZES: [u32; 5] = [24, 32, 40, 48, 64];

pub struct Appearance {
    pub root: gtk::Box,
    notice: Notice,
    themes: Vec<(String, gtk::Button)>,
    accent: Swatches,
    border: gtk::Switch,
    dark: gtk::Switch,
    pointers: gtk::FlowBox,
    shown: RefCell<Vec<(cursor::Theme, gtk::Button, gtk::Image)>>,
    color: Swatches,
    size: Rc<Dropdown>,
    syncing: Cell<bool>,
}

impl Appearance {
    pub fn new(notice: &Notice) -> Rc<Self> {
        Rc::new_cyclic(|weak: &std::rc::Weak<Self>| {
            let on = |run: fn(&Rc<Self>, &str) -> Result<(), String>| {
                let weak = weak.clone();
                Rc::new(move |id: &str| {
                    if let Some(this) = weak.upgrade().filter(|this| !this.syncing.get()) {
                        let result = run(&this, id);
                        this.reload();
                        this.notice.report(result);
                    }
                })
            };
            let root = ui::vbox(8);

            let flow = ui::gallery(0);
            let pick = on(|_, id| {
                let theme = THEMES.iter().find(|theme| theme.id == id);
                themes::set_theme(theme.ok_or("No such theme")?)
            });
            let themes = THEMES
                .iter()
                .map(|theme| {
                    let button = ui::picture_tile(
                        theme.name,
                        &ui::window_sample(|color| theme.color(color)),
                    );
                    let (pick, id) = (pick.clone(), theme.id);
                    button.connect_clicked(move |_| pick(id));
                    flow.append(&button);
                    (id.to_owned(), button)
                })
                .collect();
            root.append(&ui::label("Theme", &["section"]));
            root.append(&ui::card(&[flow.upcast_ref()]));

            let accent = Swatches::new(
                "Color of the theme",
                &[],
                on(|_, id| themes::set_accent((id != ORIGINAL).then_some(id))),
            );
            let border = switch(
                "Window borders",
                on(|this, _| themes::set_border(this.border.is_active())),
            );
            let dark = switch(
                "Dark mode in other apps",
                on(|this, _| interface::set_dark(this.dark.is_active())),
            );
            root.append(&ui::label("Colors", &["section"]));
            let card = ui::settings_card(&[
                ui::setting("Accent", "What is chosen or switched on", &accent.root),
                ui::setting(
                    "Window borders",
                    "The window in use gets a border in the accent color",
                    &border,
                ),
                ui::setting(
                    "Dark mode in other apps",
                    "For apps and websites that ask for it, such as in Firefox",
                    &dark,
                ),
            ]);
            root.append(&card);

            let pointers = ui::gallery(0);
            let color = Swatches::new(
                "Color it came with",
                &[("Black", "#1a1a1a"), ("White", "#f5f5f5")],
                on(|_, id| {
                    let color = (id != ORIGINAL).then(|| id.to_owned());
                    Cursor {
                        color,
                        ..Cursor::current()
                    }
                    .set()
                }),
            );
            let size = Dropdown::new("Size of the pointer", {
                let pick = on(|_, size| {
                    let size = size.parse().unwrap_or(24);
                    Cursor {
                        size,
                        ..Cursor::current()
                    }
                    .set()
                });
                move |size| pick(size)
            });
            size.root.set_hexpand(false);
            size.root.set_size_request(170, -1);
            root.append(&ui::label("Mouse pointer", &["section"]));
            let card = ui::card(&[
                pointers.upcast_ref(),
                ui::setting("Color", "", &color.root).upcast_ref(),
                ui::setting("Size", "", &size.root).upcast_ref(),
            ]);
            card.set_spacing(14);
            root.append(&card);
            root.append(&ui::label(
                "Some apps show the new pointer after their next start.",
                &["dim"],
            ));

            Appearance {
                root,
                notice: notice.clone(),
                themes,
                accent,
                border,
                dark,
                pointers,
                shown: RefCell::default(),
                color,
                size,
                syncing: Cell::default(),
            }
        })
    }

    pub fn reload(self: &Rc<Self>) {
        self.syncing.set(true);
        let theme = themes::current();
        ui::mark(&self.themes, theme.id);
        let accent = themes::accent();
        self.accent.show(accent.as_deref(), &theme.color("accent"));
        self.border.set_active(themes::has_border());
        let dark = interface::is_dark();
        self.dark.set_sensitive(dark.is_some());
        self.dark.set_active(dark == Some(true));

        let cursor = Cursor::current();
        let color = cursor.color.as_deref();
        self.show_pointers(&cursor);
        self.color.show(color, "#1a1a1a");
        let mut sizes = SIZES.to_vec();
        if !sizes.contains(&cursor.size) {
            sizes.push(cursor.size);
            sizes.sort_unstable();
        }
        let sizes: Vec<Choice> = sizes
            .iter()
            .map(|size| Choice {
                id: size.to_string(),
                label: format!("{size} px"),
            })
            .collect();
        self.size.show(&sizes, &cursor.size.to_string());
        self.syncing.set(false);
    }

    fn show_pointers(self: &Rc<Self>, cursor: &Cursor) {
        let themes = cursor::themes();
        if !self
            .shown
            .borrow()
            .iter()
            .map(|(theme, ..)| theme)
            .eq(&themes)
        {
            self.pointers.remove_all();
            let tiles = themes.into_iter().map(|theme| {
                let picture = gtk::Image::builder()
                    .pixel_size(48)
                    .height_request(62)
                    .build();
                let button = ui::picture_tile(&theme.name, &picture);
                let (this, id) = (Rc::downgrade(self), theme.id.clone());
                button.connect_clicked(move |_| {
                    if let Some(this) = this.upgrade() {
                        let result = Cursor::current().with_theme(&id).set();
                        this.reload();
                        this.notice.report(result);
                    }
                });
                self.pointers.append(&button);
                (theme, button, picture)
            });
            self.shown.replace(tiles.collect());
        }
        for (theme, button, picture) in self.shown.borrow().iter() {
            // Each as it looks once it is chosen.
            let shown = cursor.clone().with_theme(&theme.id);
            let preview = cursor::preview(theme, shown.color.as_deref(), 48);
            picture.set_paintable(preview.as_ref());
            ui::set_class(button, "selected", theme.id == cursor.theme);
        }
    }
}

fn switch(name: &str, pick: Rc<impl Fn(&str) + 'static>) -> gtk::Switch {
    let switch = ui::switch(name);
    switch.connect_active_notify(move |_| pick(""));
    switch
}
