//! What the lock screen and the login screen have in common: on each monitor a
//! clock and the game on the wallpaper, with a password form below the clock.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gtk::prelude::{
    BoxExt, ButtonExt, DrawingAreaExt, DrawingAreaExtManual, EditableExt, GestureExt, GtkWindowExt,
    MonitorExt, ObjectExt, OrientableExt, WidgetExt,
};
use gtk::{gdk, gio, glib};

use crate::game::{COLS, Game, ROWS};
use crate::{backdrop, paint};

const IDLE: &str = "idle";
const FORM: &str = "form";

pub type Check = dyn Fn(&str) -> Result<(), String> + Send + Sync;

pub struct Options {
    pub user: String,
    /// The directory of the wallpapers.
    pub pictures: PathBuf,
    pub button: &'static str,
    /// Below the clock while the form is hidden.
    pub hint: &'static str,
    /// Below the password while there is nothing to report.
    pub note: &'static str,
    /// Whether the game waits while a form is open.
    pub pauses: bool,
    /// Checks a password, on another thread. The error is for the user.
    pub check: Arc<Check>,
    /// Runs after the right password.
    pub done: Box<dyn Fn()>,
}

/// All monitors, which show the same game.
pub struct Stage {
    options: Options,
    game: RefCell<Game>,
    screens: RefCell<Vec<Rc<Screen>>>,
    checking: Cell<bool>,
}

/// One monitor.
pub struct Screen {
    /// Weak, so that the window goes away with its monitor.
    window: glib::WeakRef<gtk::Window>,
    /// Everything in the window, for more on top.
    pub overlay: gtk::Overlay,
    game: gtk::DrawingArea,
    /// The hint or the password form, below the clock.
    stack: gtk::Stack,
    clock: gtk::Label,
    date: gtk::Label,
    /// The frame around the password and the button.
    field: gtk::Box,
    password: gtk::PasswordEntry,
    submit: gtk::Button,
    message: gtk::Label,
    note: &'static str,
    pauses: bool,
}

impl Stage {
    /// Also starts the game and the clocks.
    pub fn new(options: Options) -> Rc<Self> {
        load_css();
        let stage = Rc::new(Stage {
            options,
            game: RefCell::new(Game::new()),
            screens: RefCell::default(),
            checking: Cell::new(false),
        });
        let mut last = Instant::now();
        glib::timeout_add_local(Duration::from_millis(33), {
            let stage = stage.clone();
            move || {
                let seconds = last.elapsed().as_secs_f64();
                last = Instant::now();
                stage.tick(seconds);
                glib::ControlFlow::Continue
            }
        });
        glib::timeout_add_seconds_local(1, {
            let stage = stage.clone();
            move || {
                for screen in stage.screens() {
                    screen.show_time();
                }
                glib::ControlFlow::Continue
            }
        });
        stage
    }

    pub fn is_checking(&self) -> bool {
        self.checking.get()
    }

    pub fn screens(&self) -> Vec<Rc<Screen>> {
        let mut screens = self.screens.borrow_mut();
        screens.retain(|screen| screen.window.upgrade().is_some());
        screens.clone()
    }

    fn tick(&self, seconds: f64) {
        let screens = self.screens();
        if self.options.pauses && screens.iter().any(|screen| screen.is_open()) {
            return;
        }
        // Do not catch up on the time when the process was stopped.
        self.game.borrow_mut().advance(seconds.min(0.5));
        for screen in screens {
            screen.game.queue_draw();
        }
    }

    fn check(self: &Rc<Self>, screen: &Rc<Screen>) {
        let password = screen.password.text();
        // Too many wrong passwords block the account: do not count a bare Enter.
        if password.is_empty() || self.checking.replace(true) {
            return;
        }
        screen.set_checking(true);
        let (stage, screen) = (self.clone(), screen.clone());
        glib::spawn_future_local(async move {
            let check = stage.options.check.clone();
            let result = gio::spawn_blocking(move || check(&password)).await;
            // An error here cannot happen with panic = "abort".
            let result = result.unwrap_or_else(|_| Err("Cannot check the password".into()));
            if let Err(message) = result {
                stage.checking.set(false);
                screen.set_checking(false);
                screen.reject(&message);
            } else {
                (stage.options.done)();
            }
        });
    }

    /// The caller puts the window on the monitor.
    pub fn add_screen(self: &Rc<Self>, monitor: &gdk::Monitor) -> (gtk::Window, Rc<Screen>) {
        let options = &self.options;
        let window = gtk::Window::new();
        let game = gtk::DrawingArea::builder()
            .name("game")
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .build();
        let clock = label("", "clock");
        let date = label("", "date");

        let password = gtk::PasswordEntry::builder()
            .name("password")
            .show_peek_icon(true)
            .hexpand(true)
            .build();
        let submit = gtk::Button::builder()
            .label(options.button)
            .name("submit")
            .build();
        let field = gtk::Box::builder().name("field").build();
        field.append(&password);
        field.append(&submit);
        let message = label("", "message");
        message.set_wrap(true);
        message.set_max_width_chars(44);
        message.set_justify(gtk::Justification::Center);

        let avatar = gtk::DrawingArea::builder()
            .content_width(30)
            .content_height(30)
            .build();
        avatar.set_draw_func(|_, cr, width, _| {
            let middle = f64::from(width) / 2.0;
            paint::report(paint::pacman(cr, (middle, middle), middle, 0.0, 0.2));
        });
        let who = gtk::Box::builder()
            .spacing(12)
            .halign(gtk::Align::Center)
            .build();
        who.append(&avatar);
        who.append(&label(&options.user, "user"));
        let form = gtk::Box::new(gtk::Orientation::Vertical, 14);
        form.append(&who);
        form.append(&field);
        form.append(&message);

        let hint = label(options.hint, "hint");
        hint.set_valign(gtk::Align::Start);
        // As high as the form also without it, so that the clock does not move.
        let stack = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(180)
            .build();
        stack.add_named(&hint, Some(IDLE));
        stack.add_named(&form, Some(FORM));

        let column = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .name("column")
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .build();
        column.append(&clock);
        column.append(&date);
        column.append(&stack);
        let content = gtk::Box::builder()
            .name("content")
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .build();
        content.append(&column);
        content.append(&game);
        let overlay = gtk::Overlay::builder()
            .child(&backdrop::new(monitor, &options.pictures))
            .build();
        overlay.add_overlay(&content);
        window.set_child(Some(&overlay));

        let screen = Rc::new(Screen {
            window: window.downgrade(),
            overlay,
            game,
            stack,
            clock,
            date,
            field,
            password,
            submit,
            message,
            note: options.note,
            pauses: options.pauses,
        });
        screen.show_time();
        screen.fit_game(&content, monitor);
        monitor.connect_geometry_notify({
            let (screen, content) = (Rc::downgrade(&screen), content.downgrade());
            move |monitor| {
                if let (Some(screen), Some(content)) = (screen.upgrade(), content.upgrade()) {
                    screen.fit_game(&content, monitor);
                }
            }
        });
        // Weak from here on: these handlers belong to the widgets in `screen`.
        let weak = (Rc::downgrade(self), Rc::downgrade(&screen));
        screen.game.set_draw_func({
            let stage = weak.0.clone();
            let painter = paint::Painter::default();
            move |area, cr, width, _| {
                if let Some(stage) = stage.upgrade() {
                    let game = stage.game.borrow();
                    paint::report(painter.draw(cr, &game, width, area.scale_factor()));
                }
            }
        });
        let check = move || {
            if let (Some(stage), Some(screen)) = (weak.0.upgrade(), weak.1.upgrade()) {
                stage.check(&screen);
            }
        };
        screen.password.connect_activate({
            let check = check.clone();
            move |_| check()
        });
        screen.submit.connect_clicked(move |_| check());

        // Popups stay invisible on a locked screen, but the context menu of the
        // entry would still take the keys.
        let menu = gtk::GestureClick::builder()
            .button(gdk::BUTTON_SECONDARY)
            .propagation_phase(gtk::PropagationPhase::Capture)
            .build();
        menu.connect_pressed(|gesture, _, _, _| {
            gesture.set_state(gtk::EventSequenceState::Claimed);
        });
        window.add_controller(menu);
        self.screens.borrow_mut().push(screen.clone());
        (window, screen)
    }
}

impl Screen {
    pub fn is_open(&self) -> bool {
        self.stack.visible_child_name().as_deref() == Some(FORM)
    }

    fn show_time(&self) {
        if let Ok(now) = glib::DateTime::now_local() {
            let text = |format| now.format(format).unwrap_or_default();
            self.clock
                .set_markup(&text("%H<span foreground=\"#ffd43e\">:</span>%M"));
            self.date.set_label(&text("%A, %B %-d"));
        }
    }

    pub fn show_form(&self) {
        self.show_message(self.note);
        self.stack.set_visible_child_name(FORM);
        if self.pauses {
            self.game.add_css_class("paused");
        }
        self.password.grab_focus();
    }

    pub fn hide_form(&self) {
        self.password.set_text("");
        self.stack.set_visible_child_name(IDLE);
        self.game.remove_css_class("paused");
    }

    fn show_message(&self, message: &str) {
        self.field.remove_css_class("error");
        self.message.remove_css_class("error");
        self.message.set_label(message);
    }

    fn set_checking(&self, checking: bool) {
        self.password.set_sensitive(!checking);
        self.submit.set_sensitive(!checking);
        self.show_message(if checking {
            "Checking\u{2026}"
        } else {
            self.note
        });
    }

    pub fn reject(&self, message: &str) {
        self.password.set_text("");
        self.password.grab_focus();
        self.message.set_label(message);
        self.message.add_css_class("error");
        // Also shakes the field.
        self.field.add_css_class("error");
    }

    /// Leaves room for the clock, beside the game or above it.
    fn fit_game(&self, content: &gtk::Box, monitor: &gdk::Monitor) {
        let size = monitor.geometry();
        let (width, height) = (f64::from(size.width()), f64::from(size.height()));
        let wide = width >= height * 1.2;
        let (width, height) = if wide {
            (width * 0.46, height * 0.76)
        } else {
            (width * 0.86, height * 0.5)
        };
        content.set_orientation(if wide {
            gtk::Orientation::Horizontal
        } else {
            gtk::Orientation::Vertical
        });
        let (columns, rows) = (COLS as f64, ROWS as f64);
        let cell = (width / columns)
            .min((height - paint::HEADER) / rows)
            .floor()
            .max(8.0);
        self.game.set_content_width((cell * columns) as i32);
        self.game
            .set_content_height((cell * rows + paint::HEADER) as i32);
    }
}

fn label(text: &str, name: &str) -> gtk::Label {
    gtk::Label::builder().label(text).name(name).build()
}

fn load_css() {
    // Always the dark ground, which fits the picture, but with the accent of the
    // theme.
    let colors = kit_ui::theme::colors(&desktop::colors_file());
    let accent = ["accent", "on_accent"].map(|name| {
        let color = kit_ui::theme::value(&colors, name).unwrap_or("white");
        format!("@define-color {name} {color};\n")
    });
    let style = [
        kit_ui::theme::COLORS,
        &accent.concat(),
        include_str!("style.css"),
    ];
    kit_ui::theme::load_only(&style.concat());
}
