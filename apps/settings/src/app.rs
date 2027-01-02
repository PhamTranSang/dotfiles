//! The window around the pages.

use std::cell::OnceCell;
use std::rc::Rc;

use devices::{Bluetooth, Network, Sound};
use gtk::prelude::{BoxExt, GtkWindowExt, ObjectExt, WidgetExt};
use gtk::{gdk, glib};
use kit_ui::{self as ui, Notice, Page, Shell};

use crate::pages::appearance::Appearance;
use crate::pages::defaults::Defaults;
use crate::pages::display::Display;
use crate::pages::idle::Idle;
use crate::pages::input::Input;
use crate::pages::startup::Startup;
use crate::pages::wallpaper::Wallpaper;

pub const PAGES: [Page; 10] = [
    page("sound", "\u{f057e}", "Sound"),
    page("network", "\u{f0200}", "Network"),
    page("bluetooth", "\u{f00af}", "Bluetooth"),
    page("appearance", "\u{f03d8}", "Appearance"),
    page("display", "\u{f0379}", "Display"),
    page("wallpaper", "\u{f02e9}", "Wallpaper"),
    page("lock", "\u{f033e}", "Lock & sleep"),
    page("input", "\u{f030c}", "Keyboard & mouse"),
    page("defaults", "\u{f003b}", "Default apps"),
    page("startup", "\u{f0425}", "Startup apps"),
];

const fn page(name: &'static str, icon: &'static str, title: &'static str) -> Page {
    Page { name, icon, title }
}

pub struct App {
    pub shell: Rc<Shell>,
    pages: Rc<Pages>,
}

impl App {
    pub fn open(app: &gtk::Application) -> Self {
        let shell = Shell::new(app, "Settings", (980, 700), &PAGES);
        let notice = Notice::default();
        shell.content.append(&notice.root);
        let pages = Pages::new(&shell, notice);

        shell.window.connect_close_request({
            let pages = pages.clone();
            move |_| {
                if pages.network.get().is_some_and(|page| page.is_applying()) {
                    return glib::Propagation::Stop;
                }
                if let Some(display) = pages.display.get() {
                    display.go_back();
                }
                glib::Propagation::Proceed
            }
        });
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed({
            let (window, pages) = (shell.window.downgrade(), pages.clone());
            move |_, key, _, _| {
                if key != gdk::Key::Escape {
                    return glib::Propagation::Proceed;
                }
                match pages.display.get().filter(|display| display.is_asking()) {
                    Some(display) => display.go_back(),
                    None => {
                        if let Some(window) = window.upgrade() {
                            window.close();
                        }
                    }
                }
                glib::Propagation::Stop
            }
        });
        shell.window.add_controller(keys);
        shell.connect_page({
            let pages = pages.clone();
            move |name| pages.show(name)
        });
        App { shell, pages }
    }

    /// The sound page listens to another program.
    pub fn stop(&self) {
        if let Some(sound) = self.pages.sound.get() {
            sound.stop();
        }
    }
}

/// The pages. Each is made when it is shown for the first time, so that the
/// window opens at once.
struct Pages {
    shell: Rc<Shell>,
    notice: Notice,
    frames: [gtk::ScrolledWindow; PAGES.len()],
    sound: OnceCell<Rc<Sound>>,
    network: OnceCell<Rc<Network>>,
    bluetooth: OnceCell<Rc<Bluetooth>>,
    appearance: OnceCell<Rc<Appearance>>,
    display: OnceCell<Rc<Display>>,
    wallpaper: OnceCell<Rc<Wallpaper>>,
    idle: OnceCell<Rc<Idle>>,
    input: OnceCell<Rc<Input>>,
    defaults: OnceCell<Rc<Defaults>>,
    startup: OnceCell<Rc<Startup>>,
}

impl Pages {
    fn new(shell: &Rc<Shell>, notice: Notice) -> Rc<Self> {
        let frames = PAGES.map(|page| shell.add_scrolling(page.name));
        Rc::new(Pages {
            shell: shell.clone(),
            notice,
            frames,
            sound: OnceCell::new(),
            network: OnceCell::new(),
            bluetooth: OnceCell::new(),
            appearance: OnceCell::new(),
            display: OnceCell::new(),
            wallpaper: OnceCell::new(),
            idle: OnceCell::new(),
            input: OnceCell::new(),
            defaults: OnceCell::new(),
            startup: OnceCell::new(),
        })
    }

    fn show(&self, name: &str) {
        let notice = &self.notice;
        notice.show("");
        if let Some(display) = self.display.get() {
            display.set_shown(name == "display");
        }
        // `reload` reads what may have changed since the last look.
        match name {
            "sound" => {
                self.sound.get_or_init(|| {
                    let page = Sound::new();
                    self.fill(name, &page.root);
                    page
                });
            }
            "network" => {
                self.network.get_or_init(|| {
                    let page = Network::new(false);
                    self.fill(name, &page.root);
                    page
                });
            }
            "bluetooth" => {
                self.bluetooth.get_or_init(|| {
                    let page = Bluetooth::new();
                    // It is a card itself, as the panel needs it.
                    let root = ui::vbox(0);
                    root.append(&page.root);
                    self.fill(name, &root);
                    page
                });
            }
            "appearance" => self
                .appearance
                .get_or_init(|| {
                    let page = Appearance::new(notice);
                    self.fill(name, &page.root);
                    page
                })
                .reload(),
            "display" => self
                .display
                .get_or_init(|| {
                    let page = Display::new(&self.shell, notice);
                    self.fill(name, &page.root);
                    page
                })
                .set_shown(true),
            "wallpaper" => self
                .wallpaper
                .get_or_init(|| {
                    let page = Wallpaper::new(notice);
                    self.fill(name, &page.root);
                    page
                })
                .reload(),
            "lock" => self
                .idle
                .get_or_init(|| {
                    let page = Idle::new(notice);
                    self.fill(name, &page.root);
                    page
                })
                .reload(),
            "input" => self
                .input
                .get_or_init(|| {
                    let page = Input::new(notice);
                    self.fill(name, &page.root);
                    page
                })
                .reload(),
            "defaults" => self
                .defaults
                .get_or_init(|| {
                    let page = Defaults::new(notice);
                    self.fill(name, &page.root);
                    page
                })
                .reload(),
            "startup" => self
                .startup
                .get_or_init(|| {
                    let page = Startup::new(notice);
                    self.fill(name, &page.root);
                    page
                })
                .reload(),
            _ => {}
        }
    }

    /// Puts a new page into its place in the window.
    fn fill(&self, name: &str, root: &gtk::Box) {
        let places = PAGES.iter().zip(&self.frames);
        for (_, frame) in places.filter(|(page, _)| page.name == name) {
            ui::fill_page(frame, root);
        }
    }
}
