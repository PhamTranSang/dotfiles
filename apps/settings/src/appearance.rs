//! Appearance page: theme, accent color and mouse pointer.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use devices::{Choice, Picker};
use gtk::prelude::{
    AccessibleExtManual, BoxExt, ButtonExt, Cast, DrawingAreaExtManual, GdkCairoContextExt, IsA,
    SettingsExt, WidgetExt,
};
use gtk::{cairo, gdk};
use kit::ui;

use crate::Notice;
use crate::cursor::{self, Cursor};
use crate::picker::ColorPicker;
use crate::themes::{self, THEMES};

/// For the accent and the pointer.
const COLORS: [(&str, &str); 9] = [
    ("Amber", "#f0a040"),
    ("Red", "#f2666c"),
    ("Pink", "#f08cc0"),
    ("Purple", "#b48cf2"),
    ("Blue", "#5b9cf5"),
    ("Arch blue", "#1793d1"),
    ("Teal", "#4cc2b0"),
    ("Green", "#8fc866"),
    ("Yellow", "#ffd43e"),
];
const SIZES: [u32; 5] = [24, 32, 40, 48, 64];
const ORIGINAL: &str = "";

/// Buttons of which one is the current.
type Buttons = Vec<(String, gtk::Button)>;

pub struct Appearance {
    pub root: gtk::Box,
    notice: Notice,
    themes: Buttons,
    accent: Colors,
    border: gtk::Switch,
    dark: gtk::Switch,
    pointers: gtk::FlowBox,
    shown: RefCell<Vec<(cursor::Theme, gtk::Button, gtk::Image)>>,
    color: Colors,
    size: Rc<Picker>,
    syncing: Cell<bool>,
}

/// Swatches, and a button for any other color.
struct Colors {
    root: gtk::Box,
    buttons: Buttons,
    other: Rc<ColorPicker>,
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

            let flow = flow();
            let pick = on(|_, id| {
                let theme = THEMES.iter().find(|theme| theme.id == id);
                themes::set_theme(theme.ok_or("No such theme")?)
            });
            let themes: Buttons = THEMES
                .iter()
                .map(|theme| {
                    let button = tile(theme.name, &sample(theme));
                    let (pick, id) = (pick.clone(), theme.id);
                    button.connect_clicked(move |_| pick(id));
                    flow.append(&button);
                    (id.to_owned(), button)
                })
                .collect();
            root.append(&ui::label("Theme", &["section"]));
            root.append(&ui::card(&[flow.upcast_ref()]));

            let accent = Colors::new(
                "Color of the theme",
                &[],
                on(|_, id| themes::set_accent((id != ORIGINAL).then_some(id))),
            );
            let border = switch(on(|this, _| themes::set_border(this.border.is_active())));
            let dark = switch(on(|this, _| cursor::set_dark(this.dark.is_active())));
            root.append(&ui::label("Colors", &["section"]));
            let card = ui::card(&[
                ui::setting("Accent", "What is chosen or switched on", &accent.root).upcast_ref(),
                ui::setting(
                    "Window borders",
                    "The window in use gets a border in the accent color",
                    &border,
                )
                .upcast_ref(),
                ui::setting(
                    "Dark mode in other apps",
                    "For apps and websites that ask for it, such as in Firefox",
                    &dark,
                )
                .upcast_ref(),
            ]);
            card.set_spacing(14);
            root.append(&card);

            let pointers = self::flow();
            let color = Colors::new(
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
            let size = Picker::new("Size of the pointer", {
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
        mark(&self.themes, theme.id);
        let accent = themes::accent();
        self.accent.show(accent.as_deref(), &theme.color("accent"));
        self.border.set_active(themes::has_border());
        let interface = cursor::interface();
        self.dark.set_sensitive(interface.is_some());
        let scheme = interface.map(|interface| interface.string("color-scheme"));
        self.dark
            .set_active(scheme.is_some_and(|scheme| scheme == "prefer-dark"));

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
                let button = tile(&theme.name, &picture);
                let (this, id) = (Rc::downgrade(self), theme.id.clone());
                button.connect_clicked(move |_| {
                    if let Some(this) = this.upgrade() {
                        let theme = id.clone();
                        let result = Cursor {
                            theme,
                            ..Cursor::current()
                        }
                        .set();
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
            let preview = cursor::preview(theme, cursor.color.as_deref(), 48);
            picture.set_paintable(preview.as_ref());
            ui::set_class(button, "selected", theme.id == cursor.theme);
        }
    }
}

impl Colors {
    fn new(
        original: &str,
        more: &[(&str, &'static str)],
        pick: Rc<impl Fn(&str) + 'static>,
    ) -> Self {
        let root = ui::hbox(2, &[]);
        let mut buttons = Buttons::new();
        for (name, color) in [(original, ORIGINAL)].iter().chain(more).chain(&COLORS) {
            let button = gtk::Button::builder()
                .tooltip_text(*name)
                .css_classes(["swatch"])
                .build();
            button.update_property(&[gtk::accessible::Property::Label(name)]);
            if color.is_empty() {
                button.set_label("Auto");
            } else {
                button.set_child(Some(&dot(color)));
            }
            let (pick, color) = (pick.clone(), (*color).to_owned());
            button.connect_clicked({
                let color = color.clone();
                move |_| pick(&color)
            });
            root.append(&button);
            buttons.push((color, button));
        }
        let other = ColorPicker::new(move |color| pick(color));
        root.append(&other.root);
        Colors {
            root,
            buttons,
            other,
        }
    }

    fn show(&self, color: Option<&str>, original: &str) {
        let id = color.unwrap_or(ORIGINAL);
        mark(&self.buttons, id);
        let listed = self.buttons.iter().any(|(known, _)| known == id);
        ui::set_class(&self.other.root, "selected", !listed);
        self.other.set(color.unwrap_or(original));
    }
}

fn mark(buttons: &Buttons, current: &str) {
    for (id, button) in buttons {
        ui::set_class(button, "selected", id == current);
    }
}

fn flow() -> gtk::FlowBox {
    gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .max_children_per_line(8)
        .homogeneous(true)
        .halign(gtk::Align::Start)
        .build()
}

fn tile(name: &str, picture: &impl IsA<gtk::Widget>) -> gtk::Button {
    let label = ui::label(name, &["dim"]);
    label.set_xalign(0.5);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_max_width_chars(17);
    let content = ui::vbox(5);
    content.set_size_request(124, -1);
    content.append(picture);
    content.append(&label);
    let button = gtk::Button::builder()
        .child(&content)
        .tooltip_text(name)
        .css_classes(["picture"])
        .build();
    button.update_property(&[gtk::accessible::Property::Label(name)]);
    button
}

fn switch(pick: Rc<impl Fn(&str) + 'static>) -> gtk::Switch {
    let switch = gtk::Switch::new();
    switch.connect_active_notify(move |_| pick(""));
    switch
}

/// A small window in the colors of the theme.
fn sample(theme: &'static themes::Theme) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(124)
        .content_height(62)
        .build();
    area.set_draw_func(move |_, cr, width, height| {
        let (width, height) = (f64::from(width), f64::from(height));
        let boxes = [
            ("ground", 0.0, 0.0, width, height, 6.0),
            ("accent", 7.0, 9.0, 24.0, 5.0, 2.5),
            ("quiet", 7.0, 20.0, 18.0, 4.0, 2.0),
            ("quiet", 7.0, 30.0, 21.0, 4.0, 2.0),
            ("list", 38.0, 5.0, width - 43.0, height - 10.0, 4.0),
            ("text", 45.0, 12.0, 34.0, 4.0, 2.0),
            ("chosen", 45.0, 23.0, width - 57.0, 11.0, 3.0),
            ("accent", 45.0, 41.0, 22.0, 9.0, 3.0),
            ("danger", 73.0, 43.0, 5.0, 5.0, 2.5),
            ("green", 82.0, 43.0, 5.0, 5.0, 2.5),
            ("blue", 91.0, 43.0, 5.0, 5.0, 2.5),
        ];
        for (color, x, y, width, height, radius) in boxes {
            crate::arrange::round(cr, (x, y), (width, height), radius);
            fill(cr, &theme.color(color));
        }
    });
    area
}

fn dot(color: &'static str) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(18)
        .content_height(18)
        .build();
    area.set_draw_func(move |area, cr, width, height| {
        let size = (f64::from(width), f64::from(height));
        crate::arrange::round(cr, (0.0, 0.0), size, size.0 / 2.0);
        fill(cr, color);
        // Black on a dark theme would not show.
        let (x, y) = (size.0 - 1.0, size.1 - 1.0);
        crate::arrange::round(cr, (0.5, 0.5), (x, y), x / 2.0);
        let ring = area.color();
        cr.set_source_color(&ring.with_alpha(0.3));
        cr.set_line_width(1.0);
        if let Err(error) = cr.stroke() {
            eprintln!("settings: cannot draw a color: {error}");
        }
    });
    area
}

fn fill(cr: &cairo::Context, color: &str) {
    if let Ok(color) = gdk::RGBA::parse(color) {
        cr.set_source_color(&color);
        if let Err(error) = cr.fill() {
            eprintln!("settings: cannot draw a color: {error}");
        }
    }
}
