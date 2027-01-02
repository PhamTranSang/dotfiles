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
