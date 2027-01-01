//! The rules of the Pacman game that plays by itself; `paint` draws it.

use std::collections::VecDeque;

use gtk::glib::random_int_range;

pub const ROWS: usize = 17;
pub const COLS: usize = 21;
/// Seconds between two moves.
const STEP: f64 = 0.105;
/// Moves that the ghosts stay scared after a big pellet.
const SCARED: u32 = 55;

/// `#` is a wall, `.` a pellet and `o` a big one.
pub const LEVEL: [&[u8; COLS]; ROWS] = [
    b"#####################",
    b"#.........#.........#",
    b"#.###.###.#.###.###.#",
    b"#...................#",
    b"#.###.#.#####.#.###.#",
    b"#.....#...#...#.....#",
    b"#####.### # ###.#####",
    b"    #.#       #.#    ",
    b"#####.# ## ## #.#####",
    b"     .         .     ",
    b"#####.# ##### #.#####",
    b"    #.#       #.#    ",
    b"#####.# ##### #.#####",
    b"#.........#.........#",
    b"#.###.###.#.###.###.#",
    b"#o..#..... .....#..o#",
    b"#####################",
];

const DIRECTIONS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

#[derive(Clone, Copy)]
pub struct Actor {
    pub x: i32,
    pub y: i32,
    /// The last move, which led to (x, y).
    pub dx: i32,
    pub dy: i32,
}

impl Actor {
    const fn new(x: i32, y: i32, dx: i32, dy: i32) -> Self {
        Actor { x, y, dx, dy }
    }

    /// The directions without a wall, and the cell each leads to.
    fn ways(self) -> impl Iterator<Item = ((i32, i32), (i32, i32))> {
        DIRECTIONS
            .into_iter()
            .map(move |(dx, dy)| ((dx, dy), (wrap(self.x + dx), self.y + dy)))
            .filter(|&(_, (x, y))| !is_wall(x, y))
    }

    fn turns_back(self, (dx, dy): (i32, i32)) -> bool {
        (dx, dy) == (-self.dx, -self.dy)
    }

    fn advance(&mut self) {
        let (x, y) = (wrap(self.x + self.dx), self.y + self.dy);
        if !is_wall(x, y) {
            (self.x, self.y) = (x, y);
        }
    }
}

/// Where the ghosts start.
const GHOSTS: [Actor; 4] = [
    Actor::new(9, 8, -1, 0),
    Actor::new(10, 8, 1, 0),
    Actor::new(11, 8, 0, -1),
    Actor::new(10, 9, 0, 1),
];

pub struct Game {
    pellets: [[bool; COLS]; ROWS],
    /// The pellet of the last move.
    eaten: Option<(usize, usize)>,
    pub score: i32,
    pub deaths: i32,
    pub level: i32,
    /// Moves until the ghosts chase again.
    pub scared: u32,
    pub pacman: Actor,
    pub ghosts: [Actor; 4],
    /// Seconds played, which the animations follow.
    pub time: f64,
    /// Seconds since the last move.
    waited: f64,
}

/// The tunnel on the left leads to the right side and back.
fn wrap(x: i32) -> i32 {
    x.rem_euclid(COLS as i32)
}

/// `x` must be wrapped.
fn cell(x: i32, y: i32) -> u8 {
    LEVEL[y as usize][x as usize]
}

fn is_wall(x: i32, y: i32) -> bool {
    !(0..ROWS as i32).contains(&y) || cell(x, y) == b'#'
}

fn distance((ax, ay): (i32, i32), (bx, by): (i32, i32)) -> i32 {
    let dx = (ax - bx).abs();
    dx.min(COLS as i32 - dx) + (ay - by).abs()
}

impl Game {
    pub fn new() -> Self {
        let mut game = Game {
            pellets: LEVEL.map(|row| row.map(|cell| matches!(cell, b'.' | b'o'))),
            eaten: None,
            score: 0,
            deaths: 0,
            level: 1,
            scared: 0,
            pacman: Actor::new(0, 0, 0, 0),
            ghosts: [Actor::new(0, 0, 0, 0); 4],
            time: 0.0,
            waited: 0.0,
        };
        game.place_actors();
        game
    }

    fn place_actors(&mut self) {
        self.pacman = Actor::new(10, 13, 1, 0);
        self.ghosts = GHOSTS;
        self.scared = 0;
    }

    pub fn advance(&mut self, seconds: f64) {
        self.time += seconds;
        self.waited += seconds;
        while self.waited >= STEP {
            self.waited -= STEP;
            self.step();
        }
    }

    fn pellet(&mut self, (x, y): (i32, i32)) -> &mut bool {
        &mut self.pellets[y as usize][x as usize]
    }

    fn pellets_left(&self) -> usize {
        self.pellets.iter().flatten().filter(|&&left| left).count()
    }

    fn step(&mut self) {
        self.scared = self.scared.saturating_sub(1);
        let before = (self.pacman.x, self.pacman.y);
        self.turn_pacman();
        self.pacman.advance();
        let place = (self.pacman.x, self.pacman.y);
        self.eaten = None;
        if std::mem::take(self.pellet(place)) {
            self.eaten = Some((place.0 as usize, place.1 as usize));
            if cell(place.0, place.1) == b'o' {
                self.score += 50;
                self.scared = SCARED;
            } else {
                self.score += 10;
            }
        }
        for index in 0..self.ghosts.len() {
            let from = (self.ghosts[index].x, self.ghosts[index].y);
            self.turn_ghost(index);
            self.ghosts[index].advance();
            let to = (self.ghosts[index].x, self.ghosts[index].y);
            // In the same cell, or they passed through each other.
            if to != place && (to, from) != (before, place) {
                continue;
            }
            if self.scared == 0 {
                self.deaths += 1;
                self.place_actors();
                break;
            }
            self.score += 200;
            self.ghosts[index] = GHOSTS[index];
        }
        if self.pellets_left() == 0 {
            *self = Game {
                time: self.time,
                waited: self.waited,
                score: self.score,
                deaths: self.deaths,
                level: self.level + 1,
                ..Game::new()
            };
        }
    }

    /// Moves from a cell to the nearest pellet.
    fn pellet_distance(&self, start: (i32, i32)) -> i32 {
        let mut seen = [[false; COLS]; ROWS];
        let mut queue = VecDeque::from([(start, 0)]);
        while let Some(((x, y), moves)) = queue.pop_front() {
            if std::mem::replace(&mut seen[y as usize][x as usize], true) {
                continue;
            }
            if self.pellets[y as usize][x as usize] {
                return moves;
            }
            let ways = Actor::new(x, y, 0, 0).ways();
            queue.extend(ways.map(|(_, next)| (next, moves + 1)));
        }
        999
    }

    /// Toward the nearest pellet, away from the ghosts, or after scared ones.
    fn turn_pacman(&mut self) {
        let pacman = self.pacman;
        // Time to reach a ghost before it chases again.
        let hunts = self.scared > 6;
        let cost = |&(way, place): &((i32, i32), (i32, i32))| {
            let ghosts: i32 = self
                .ghosts
                .iter()
                .map(|ghost| match distance(place, (ghost.x, ghost.y)) {
                    near @ 0..6 if hunts => (near - 6) * 14,
                    0 => 1000,
                    near @ 1..5 => (5 - near) * 28,
                    _ => 0,
                })
                .sum();
            let back = if pacman.turns_back(way) { 18 } else { 0 };
            self.pellet_distance(place) * 12 + ghosts + back
        };
        if let Some(((dx, dy), _)) = pacman.ways().min_by_key(cost) {
            (self.pacman.dx, self.pacman.dy) = (dx, dy);
        }
    }

    /// Toward Pacman, or anywhere when scared, and back only in a dead end.
    fn turn_ghost(&mut self, index: usize) {
        let ghost = self.ghosts[index];
        let target = (self.pacman.x, self.pacman.y);
        let cost = |&(_, place): &((i32, i32), (i32, i32))| {
            // No game is like the one before.
            let mood = random_int_range(0, 150);
            if self.scared > 0 {
                return mood;
            }
            // Keeps the ghosts from walking on top of each other.
            let crowd = self.ghosts.iter().enumerate().filter(|&(other, ghost)| {
                other != index && distance(place, (ghost.x, ghost.y)) < 3
            });
            distance(place, target) * 10 + crowd.count() as i32 * 45 + mood
        };
        let ahead = ghost.ways().filter(|&(way, _)| !ghost.turns_back(way));
        if let Some(((dx, dy), _)) = ahead.min_by_key(cost).or_else(|| ghost.ways().next()) {
            (self.ghosts[index].dx, self.ghosts[index].dy) = (dx, dy);
        }
    }

    /// How far the actors are on the way to their cells, from 0 to 1.
    pub fn progress(&self) -> f64 {
        (self.waited / STEP).min(1.0)
    }

    /// Pacman eats a pellet when he reaches it, half a move after the rules.
    pub fn shows_pellet(&self, x: usize, y: usize) -> bool {
        self.pellets[y][x] || (self.eaten == Some((x, y)) && self.progress() < 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::{Game, is_wall};

    #[test]
    fn plays_for_hours_without_a_wall_or_a_standstill() {
        let mut game = Game::new();
        let full = game.pellets_left();
        let (mut last, mut longest) = (0, 0);
        for step in 0..200_000 {
            game.step();
            if game.eaten.is_some() || game.pellets_left() == full {
                last = step;
            }
            longest = longest.max(step - last);
            for actor in game.ghosts.iter().chain([&game.pacman]) {
                // Pacman and two ghosts start inside a wall and walk out.
                let start = matches!((actor.x, actor.y), (10, 13) | (9 | 11, 8));
                assert!(start || !is_wall(actor.x, actor.y));
            }
        }
        assert!(game.level > 100, "only level {}", game.level);
        assert!(longest < 1000, "{longest} moves without a pellet");
    }
}
