//! Draws the game like an arcade screen: neon walls on dark glass.

use std::cell::RefCell;
use std::f64::consts::PI;

use gtk::cairo::{
    Context, Error, FontSlant, FontWeight, Format, ImageSurface, LineCap, LineJoin, Operator,
    RadialGradient,
};

use crate::game::{Actor, COLS, Game, LEVEL, ROWS};

/// Height of the score line above the maze.
pub const HEADER: f64 = 44.0;

type Rgb = (f64, f64, f64);

const YELLOW: Rgb = (255.0, 212.0, 62.0);
const WHITE: Rgb = (244.0, 247.0, 255.0);
const SCARED: Rgb = (70.0, 96.0, 255.0);
const GHOSTS: [Rgb; 4] = [
    (235.0, 59.0, 72.0),
    (67.0, 221.0, 237.0),
    (255.0, 160.0, 52.0),
    (255.0, 120.0, 190.0),
];

/// Draws on one monitor. The walls are drawn once for each size.
#[derive(Default)]
pub struct Painter {
    walls: RefCell<Option<(i32, i32, ImageSurface)>>,
}

impl Painter {
    pub fn draw(&self, cr: &Context, game: &Game, width: i32, scale: i32) -> Result<(), Error> {
        let mut walls = self.walls.borrow_mut();
        if !matches!(&*walls, Some((w, s, _)) if (*w, *s) == (width, scale)) {
            *walls = Some((width, scale, draw_walls(width, scale)?));
        }
        let size = f64::from(width) / COLS as f64;
        draw_score(cr, game, f64::from(width))?;

        cr.translate(0.0, HEADER);
        if let Some((_, _, walls)) = &*walls {
            cr.set_source_surface(walls, 0.0, 0.0)?;
            cr.paint()?;
        }
        // Actors in the tunnel go out of sight.
        cr.rectangle(0.0, 0.0, f64::from(width), size * ROWS as f64);
        cr.clip();
        for (y, row) in LEVEL.iter().enumerate() {
            for (x, &cell) in row.iter().enumerate() {
                if game.shows_pellet(x, y) {
                    let radius = if cell == b'o' {
                        0.2 + 0.05 * (game.time * 5.0).sin()
                    } else {
                        0.075
                    };
                    let (x, y) = ((x as f64 + 0.5) * size, (y as f64 + 0.5) * size);
                    color(cr, (255.0, 226.0, 170.0), 0.9);
                    circle(cr, x, y, radius * size)?;
                }
            }
        }
        let place = |actor: Actor| {
            let left = 1.0 - game.progress();
            (
                (f64::from(actor.x) - f64::from(actor.dx) * left + 0.5) * size,
                (f64::from(actor.y) - f64::from(actor.dy) * left + 0.5) * size,
            )
        };
        let angle = f64::from(game.pacman.dy).atan2(f64::from(game.pacman.dx));
        let mouth = 0.03 + 0.22 * (game.time * PI * 5.0).sin().abs();
        let (x, y) = place(game.pacman);
        glow(cr, (x, y), size, YELLOW)?;
        pacman(cr, (x, y), size * 0.42, angle, mouth)?;
        for (&actor, rgb) in game.ghosts.iter().zip(GHOSTS) {
            let rgb = match game.scared {
                0 => rgb,
                // Blinks before the ghosts chase again.
                left @ 1..16 if left % 4 < 2 => WHITE,
                _ => SCARED,
            };
            ghost(
                cr,
                place(actor),
                size * 0.4,
                (actor.dx, actor.dy),
                rgb,
                game.time,
            )?;
        }
        Ok(())
    }
}

/// Joins the cells of each wall into one shape and draws only its outline.
fn draw_walls(width: i32, scale: i32) -> Result<ImageSurface, Error> {
    let size = f64::from(width) / COLS as f64;
    let height = (size * ROWS as f64).ceil() as i32;
    let surface = ImageSurface::create(Format::ARgb32, width * scale, height * scale)?;
    surface.set_device_scale(f64::from(scale), f64::from(scale));
    let cr = Context::new(&surface)?;
    cr.set_line_cap(LineCap::Round);
    cr.set_line_join(LineJoin::Round);
    let wall = |x: usize, y: usize| x < COLS && y < ROWS && LEVEL[y][x] == b'#';
    for y in 0..ROWS {
        for x in (0..COLS).filter(|&x| wall(x, y)) {
            let (px, py) = ((x as f64 + 0.5) * size, (y as f64 + 0.5) * size);
            // A cell without neighbours is a dot.
            cr.move_to(px, py);
            cr.line_to(px, py);
            for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                if wall(nx, ny) {
                    cr.move_to(px, py);
                    cr.line_to((nx as f64 + 0.5) * size, (ny as f64 + 0.5) * size);
                }
            }
        }
    }
    let path = cr.copy_path()?;
    let stroke = |width: f64| {
        cr.new_path();
        cr.append_path(&path);
        cr.set_line_width(width);
        cr.stroke()
    };
    let (outer, line) = (size * 0.56, (size * 0.07).max(1.5));
    for (glow, alpha) in [(0.36, 0.07), (0.22, 0.10), (0.10, 0.16)] {
        color(&cr, (59.0, 130.0, 255.0), alpha);
        stroke(outer + size * glow)?;
    }
    color(&cr, (92.0, 156.0, 255.0), 1.0);
    stroke(outer)?;
    // Replaces the inside instead of drawing on top of it.
    cr.set_operator(Operator::Source);
    color(&cr, (18.0, 38.0, 92.0), 0.72);
    stroke(outer - line * 2.0)?;
    drop(cr);
    Ok(surface)
}

fn draw_score(cr: &Context, game: &Game, width: f64) -> Result<(), Error> {
    cr.select_font_face(
        "JetBrainsMono Nerd Font",
        FontSlant::Normal,
        FontWeight::Bold,
    );
    cr.set_font_size(16.0);
    color(cr, YELLOW, 1.0);
    cr.move_to(4.0, 22.0);
    cr.show_text(&format!("SCORE {:05}", game.score))?;
    let text = format!("LEVEL {}   CAUGHT {}", game.level, game.deaths);
    color(cr, WHITE, 0.7);
    cr.move_to(width - 4.0 - cr.text_extents(&text)?.x_advance(), 22.0);
    cr.show_text(&text)
}

/// `mouth` is the part of a half turn that each jaw opens.
pub fn pacman(
    cr: &Context,
    (x, y): (f64, f64),
    radius: f64,
    angle: f64,
    mouth: f64,
) -> Result<(), Error> {
    color(cr, YELLOW, 1.0);
    cr.move_to(x, y);
    cr.arc(x, y, radius, angle + mouth * PI, angle + (2.0 - mouth) * PI);
    cr.close_path();
    cr.fill()
}

fn ghost(
    cr: &Context,
    (x, y): (f64, f64),
    radius: f64,
    (dx, dy): (i32, i32),
    rgb: Rgb,
    time: f64,
) -> Result<(), Error> {
    glow(cr, (x, y), radius * 2.2, rgb)?;
    // A dome on a skirt with three waves that swing.
    let bottom = y + radius * 0.95;
    let swing = (time * 9.0).sin() * radius * 0.08;
    cr.new_path();
    cr.arc(x, y, radius, PI, PI * 2.0);
    cr.line_to(x + radius, bottom);
    let wave = radius * 2.0 / 3.0;
    for index in 0..3 {
        let right = x + radius - f64::from(index) * wave;
        cr.line_to(right - wave / 2.0 + swing, bottom - radius * 0.32);
        cr.line_to(right - wave, bottom);
    }
    cr.close_path();
    color(cr, rgb, 1.0);
    cr.fill()?;
    let (look_x, look_y) = (f64::from(dx) * radius * 0.12, f64::from(dy) * radius * 0.12);
    for side in [-1.0, 1.0] {
        let (ex, ey) = (
            x + side * radius * 0.38 + look_x,
            y - radius * 0.12 + look_y,
        );
        color(cr, WHITE, 1.0);
        circle(cr, ex, ey, radius * 0.28)?;
        color(cr, (24.0, 45.0, 120.0), 1.0);
        circle(cr, ex + look_x, ey + look_y, radius * 0.15)?;
    }
    Ok(())
}

/// Soft light around an actor.
fn glow(cr: &Context, (x, y): (f64, f64), radius: f64, (r, g, b): Rgb) -> Result<(), Error> {
    let light = RadialGradient::new(x, y, 0.0, x, y, radius);
    for (at, alpha) in [(0.3, 0.34), (0.6, 0.12), (1.0, 0.0)] {
        light.add_color_stop_rgba(at, r / 255.0, g / 255.0, b / 255.0, alpha);
    }
    cr.set_source(&light)?;
    cr.new_path();
    cr.arc(x, y, radius, 0.0, PI * 2.0);
    cr.fill()
}

fn color(cr: &Context, (r, g, b): Rgb, alpha: f64) {
    cr.set_source_rgba(r / 255.0, g / 255.0, b / 255.0, alpha);
}

fn circle(cr: &Context, x: f64, y: f64, radius: f64) -> Result<(), Error> {
    cr.new_path();
    cr.arc(x, y, radius, 0.0, PI * 2.0);
    cr.fill()
}

/// A picture that fails must not end the locker.
pub fn report(result: Result<(), Error>) {
    if let Err(error) = result {
        eprintln!("lock-screen: cannot draw: {error}");
    }
}
