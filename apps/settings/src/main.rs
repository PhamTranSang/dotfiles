//! The settings of this desktop: a window with a page for each topic.
//!
//! `settings [PAGE]` opens it. A second start shows the page in the window that
//! is open. `settings restore` makes what is not in the repo, on a new machine.

mod appearance;
mod arrange;
mod cursor;
mod defaults;
mod display;
mod dropper;
mod idle;
mod input;
mod picker;
mod startup;
mod store;
mod themes;
mod wallpaper;

use std::cell::{OnceCell, RefCell};
use std::process::ExitCode;
use std::rc::Rc;

use devices::{Bluetooth, NetworkCards, Sound};
use gtk::prelude::{
    ApplicationCommandLineExt, ApplicationExt, ApplicationExtManual, BoxExt, GtkWindowExt,
    ObjectExt, WidgetExt,
};
use gtk::{gdk, gio, glib};
use kit::shell::{Page, Shell};
use kit::ui;

const ID: &str = "local.dotfiles.Settings";
const PAGES: [Page; 10] = [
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

/// The line at the bottom, for what went wrong.
#[derive(Clone)]
pub struct Notice(gtk::Label);

impl Notice {
    pub fn show(&self, text: &str) {
        self.0.set_text(text);
        self.0.set_visible(!text.is_empty());
    }

    pub fn report(&self, result: Result<(), String>) {
        self.show(&result.err().unwrap_or_default());
    }
}

struct Settings {
    shell: Rc<Shell>,
    pages: Rc<Pages>,
}

fn main() -> ExitCode {
    kit::memory::draw_light();
    let page = std::env::args().nth(1).unwrap_or_default();
    if page == "restore" {
        return match themes::write().and_then(|()| cursor::restore()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("settings: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if !page.is_empty() && !PAGES.iter().any(|known| known.name == page) {
        let names = PAGES.map(|page| page.name).join(" | ");
        eprintln!("Usage: settings [{names}]");
        return ExitCode::from(2);
    }
    let app = gtk::Application::builder()
        .application_id(ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let settings: Rc<RefCell<Option<Settings>>> = Rc::default();
    app.connect_startup(|_| {
        kit::theme::load(&[devices::STYLE, include_str!("style.css")].concat());
        kit::memory::give_back();
    });
    app.connect_command_line({
        let settings = settings.clone();
        move |app, command| {
            let page = command.arguments().into_iter().nth(1);
            let page = page.and_then(|page| page.into_string().ok());
            let mut settings = settings.borrow_mut();
            let running = settings.is_some();
            let settings = settings.get_or_insert_with(|| open(app));
            // Without a name an open window stays where it is.
            let start = if running { "" } else { PAGES[0].name };
            settings.shell.select(page.as_deref().unwrap_or(start));
            settings.shell.window.present();
            if running {
                kit::sway::focus(ID);
            }
            glib::ExitCode::SUCCESS
        }
    });
    app.connect_shutdown(move |_| {
        if let Some(settings) = settings.take()
            && let Some(sound) = settings.pages.sound.get()
        {
            sound.stop();
        }
    });
    if app.run() == glib::ExitCode::SUCCESS {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// The pages. Each is made when it is shown for the first time, so that the
/// window opens at once.
struct Pages {
    shell: Rc<Shell>,
    notice: Notice,
    frames: [gtk::ScrolledWindow; PAGES.len()],
    sound: OnceCell<Rc<Sound>>,
    network: OnceCell<Rc<NetworkCards>>,
    bluetooth: OnceCell<Rc<Bluetooth>>,
    appearance: OnceCell<Rc<appearance::Appearance>>,
    display: OnceCell<Rc<display::Display>>,
    wallpaper: OnceCell<Rc<wallpaper::Wallpaper>>,
    idle: OnceCell<Rc<idle::Idle>>,
    input: OnceCell<Rc<input::Input>>,
    defaults: OnceCell<Rc<defaults::Defaults>>,
    startup: OnceCell<Rc<startup::Startup>>,
}

impl Pages {
    fn new(shell: &Rc<Shell>, notice: Notice) -> Rc<Self> {
        let frames = PAGES.map(|page| {
            let frame = gtk::ScrolledWindow::builder()
                .hscrollbar_policy(gtk::PolicyType::Never)
                .build();
            shell.add(page.name, &frame);
            frame
        });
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
                    let page = NetworkCards::new(false);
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
                    let page = appearance::Appearance::new(notice);
                    self.fill(name, &page.root);
                    page
                })
                .reload(),
            "display" => self
                .display
                .get_or_init(|| {
                    let page = display::Display::new(&self.shell, notice);
                    self.fill(name, &page.root);
                    page
                })
                .set_shown(true),
            "wallpaper" => self
                .wallpaper
                .get_or_init(|| {
                    let page = wallpaper::Wallpaper::new(notice);
                    self.fill(name, &page.root);
                    page
                })
                .reload(),
            "lock" => self
                .idle
                .get_or_init(|| {
                    let page = idle::Idle::new(notice);
                    self.fill(name, &page.root);
                    page
                })
                .reload(),
            "input" => self
                .input
                .get_or_init(|| {
                    let page = input::Input::new(notice);
                    self.fill(name, &page.root);
                    page
                })
                .reload(),
            "defaults" => self
                .defaults
                .get_or_init(|| {
                    let page = defaults::Defaults::new(notice);
                    self.fill(name, &page.root);
                    page
                })
                .reload(),
            "startup" => self
                .startup
                .get_or_init(|| {
                    let page = startup::Startup::new(notice);
                    self.fill(name, &page.root);
                    page
                })
                .reload(),
            _ => {}
        }
    }

    /// Puts a new page into its place in the window.
    fn fill(&self, name: &str, root: &gtk::Box) {
        root.add_css_class("page");
        let places = PAGES.iter().zip(&self.frames);
        for (_, frame) in places.filter(|(page, _)| page.name == name) {
            frame.set_child(Some(root));
        }
    }
}

fn open(app: &gtk::Application) -> Settings {
    let shell = Shell::new(app, "Settings", (980, 700), &PAGES);
    let notice = Notice(ui::wide_label("", &["foot", "error"]));
    notice.show("");
    shell.content.append(&notice.0);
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
    Settings { shell, pages }
}
