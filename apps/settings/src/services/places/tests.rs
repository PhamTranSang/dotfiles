use super::{Place, normalize, resize, snap};

fn place(x: i32, y: i32, width: i32, height: i32) -> Place {
    Place {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn puts_a_monitor_beside_another() {
    let wide = place(0, 0, 2560, 1080);
    let small = place(320, 1080, 1920, 1080);
    let places = [wide, small];
    let at = |x, y| {
        let found = snap(&places, 1, place(x, y, 1920, 1080));
        (found.x, found.y)
    };
    // In the middle below, where it nearly is.
    assert_eq!(at(300, 1100), (320, 1080));
    // To the right, with the tops in line.
    assert_eq!(at(2700, 40), (2560, 0));
    // Dropped on top of it.
    assert_eq!(at(320, 700), (320, 1080));
    // Far away to the left: still touches.
    let (x, y) = at(-9000, 400);
    assert_eq!(x, -1920);
    assert!((-1079..1080).contains(&y));
}

#[test]
fn moves_neighbours_along() {
    let mut places = [place(0, 0, 2560, 1080), place(2560, 0, 1920, 1080)];
    resize(&mut places, 0, 1280, 540);
    assert_eq!(places[0], place(0, 0, 1280, 540));
    assert_eq!(places[1].x, 1280);
    let mut places = [place(-100, 50, 10, 10), place(0, 90, 10, 10)];
    normalize(&mut places);
    assert_eq!((places[0].x, places[0].y, places[1].x), (0, 0, 100));
}
