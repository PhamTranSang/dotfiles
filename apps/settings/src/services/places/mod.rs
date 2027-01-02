//! Where the monitors stand, in numbers.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Place {
    pub fn right(self) -> i32 {
        self.x + self.width
    }

    pub fn bottom(self) -> i32 {
        self.y + self.height
    }

    fn overlaps(self, other: Place) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
}

/// Starts all places at 0,0, as sway advises.
pub fn normalize(places: &mut [Place]) {
    let left = places.iter().map(|place| place.x).min().unwrap_or(0);
    let top = places.iter().map(|place| place.y).min().unwrap_or(0);
    for place in places {
        place.x -= left;
        place.y -= top;
    }
}

/// Gives one a new size. Those to its right and below it move along.
pub fn resize(places: &mut [Place], index: usize, width: i32, height: i32) {
    let old = places[index];
    places[index].width = width;
    places[index].height = height;
    for (other, place) in places.iter_mut().enumerate() {
        if other == index {
            continue;
        }
        if place.x >= old.right() {
            place.x += width - old.width;
        } else if place.y >= old.bottom() {
            place.y += height - old.height;
        }
    }
    // Another one may have grown into the way.
    let wanted = places[index];
    if places.len() > 1 {
        places[index] = snap(places, index, wanted);
    }
}

/// The nearest place that touches another monitor and covers none. Close to
/// it, edges and middles line up.
pub fn snap(places: &[Place], index: usize, wanted: Place) -> Place {
    let others = || {
        let all = places.iter().enumerate();
        all.filter(|(other, _)| *other != index)
            .map(|(_, place)| *place)
    };
    // Along the shared edge, which stays at least a quarter long.
    let slide = |at: i32, length: i32, start: i32, other: i32| {
        let least = length.min(other) / 4;
        let at = at.clamp(start - length + least, start + other - least);
        let lines = [start, start + (other - length) / 2, start + other - length];
        let near = lines.into_iter().min_by_key(|line| (line - at).abs());
        near.filter(|line| (line - at).abs() < 120).unwrap_or(at)
    };
    let mut found: Vec<Place> = Vec::new();
    for other in others() {
        let y = slide(wanted.y, wanted.height, other.y, other.height);
        let x = slide(wanted.x, wanted.width, other.x, other.width);
        for (x, y) in [
            (other.x - wanted.width, y),
            (other.right(), y),
            (x, other.y - wanted.height),
            (x, other.bottom()),
        ] {
            found.push(Place { x, y, ..wanted });
        }
    }
    found
        .into_iter()
        .filter(|place| !others().any(|other| place.overlaps(other)))
        .min_by_key(|place| {
            let (x, y) = (i64::from(place.x - wanted.x), i64::from(place.y - wanted.y));
            x * x + y * y
        })
        .unwrap_or(wanted)
}

#[cfg(test)]
mod tests;
