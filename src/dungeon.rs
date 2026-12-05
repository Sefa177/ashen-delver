use std::collections::VecDeque;

use crate::rng::Rng;

pub const MAP_W: usize = 46;
pub const MAP_H: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Wall,
    Floor,
    Stairs,
}

#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Room {
    pub fn center(self) -> (i32, i32) {
        ((self.x + self.w / 2) as i32, (self.y + self.h / 2) as i32)
    }

    fn overlaps(self, other: Self) -> bool {
        self.x <= other.x + other.w
            && self.x + self.w >= other.x
            && self.y <= other.y + other.h
            && self.y + self.h >= other.y
    }
}

pub struct Dungeon {
    tiles: Vec<Tile>,
    pub explored: Vec<bool>,
    pub visible: Vec<bool>,
    pub rooms: Vec<Room>,
    pub start: (i32, i32),
    pub stairs: (i32, i32),
}

impl Dungeon {
    pub fn generate(rng: &mut Rng) -> Self {
        let mut dungeon = Self {
            tiles: vec![Tile::Wall; MAP_W * MAP_H],
            explored: vec![false; MAP_W * MAP_H],
            visible: vec![false; MAP_W * MAP_H],
            rooms: Vec::new(),
            start: (0, 0),
            stairs: (0, 0),
        };

        for _ in 0..100 {
            let w = rng.range(6, 11);
            let h = rng.range(4, 8);
            let room = Room {
                x: rng.range(1, MAP_W - w - 1),
                y: rng.range(1, MAP_H - h - 1),
                w,
                h,
            };
            if dungeon.rooms.iter().all(|other| !room.overlaps(*other)) {
                if let Some(previous) = dungeon.rooms.last().copied() {
                    dungeon.carve_corridor(previous.center(), room.center(), rng);
                }
                dungeon.carve_room(room);
                dungeon.rooms.push(room);
            }
        }

        if dungeon.rooms.is_empty() {
            let room = Room {
                x: 2,
                y: 2,
                w: 8,
                h: 6,
            };
            dungeon.carve_room(room);
            dungeon.rooms.push(room);
        }

        dungeon.start = dungeon.rooms[0].center();
        let last = *dungeon.rooms.last().expect("at least one room was carved");
        dungeon.stairs = ((last.x + last.w - 2) as i32, (last.y + last.h - 2) as i32);
        let stair_index = Self::index(dungeon.stairs.0, dungeon.stairs.1);
        dungeon.tiles[stair_index] = Tile::Stairs;
        dungeon
    }

    pub fn tile(&self, x: i32, y: i32) -> Tile {
        if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
            return Tile::Wall;
        }
        self.tiles[Self::index(x, y)]
    }

    pub fn walkable(&self, x: i32, y: i32) -> bool {
        matches!(self.tile(x, y), Tile::Floor | Tile::Stairs)
    }

    pub fn update_visibility(&mut self, origin: (i32, i32), radius: i32) {
        self.visible.fill(false);
        for y in (origin.1 - radius).max(0)..=(origin.1 + radius).min(MAP_H as i32 - 1) {
            for x in (origin.0 - radius).max(0)..=(origin.0 + radius).min(MAP_W as i32 - 1) {
                let dx = x - origin.0;
                let dy = y - origin.1;
                if dx * dx + dy * dy <= radius * radius && self.has_line_of_sight(origin, (x, y)) {
                    let index = Self::index(x, y);
                    self.visible[index] = true;
                    self.explored[index] = true;
                }
            }
        }
    }

    pub fn is_visible(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < MAP_W as i32 && y < MAP_H as i32 && self.visible[Self::index(x, y)]
    }

    pub fn is_explored(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < MAP_W as i32 && y < MAP_H as i32 && self.explored[Self::index(x, y)]
    }

    fn carve_room(&mut self, room: Room) {
        for y in room.y..room.y + room.h {
            for x in room.x..room.x + room.w {
                self.tiles[y * MAP_W + x] = Tile::Floor;
            }
        }
    }

    fn carve_corridor(&mut self, from: (i32, i32), to: (i32, i32), rng: &mut Rng) {
        let horizontal_first = rng.chance(50);
        if horizontal_first {
            self.carve_horizontal(from.0, to.0, from.1);
            self.carve_vertical(from.1, to.1, to.0);
        } else {
            self.carve_vertical(from.1, to.1, from.0);
            self.carve_horizontal(from.0, to.0, to.1);
        }
    }

    fn carve_horizontal(&mut self, from: i32, to: i32, y: i32) {
        for x in from.min(to)..=from.max(to) {
            self.tiles[Self::index(x, y)] = Tile::Floor;
        }
    }

    fn carve_vertical(&mut self, from: i32, to: i32, x: i32) {
        for y in from.min(to)..=from.max(to) {
            self.tiles[Self::index(x, y)] = Tile::Floor;
        }
    }

    fn has_line_of_sight(&self, from: (i32, i32), to: (i32, i32)) -> bool {
        let (mut x, mut y) = from;
        let dx = (to.0 - x).abs();
        let sx = if x < to.0 { 1 } else { -1 };
        let dy = -(to.1 - y).abs();
        let sy = if y < to.1 { 1 } else { -1 };
        let mut error = dx + dy;

        loop {
            if (x, y) == to {
                return true;
            }
            if (x, y) != from && self.tile(x, y) == Tile::Wall {
                return false;
            }
            let twice_error = 2 * error;
            if twice_error >= dy {
                error += dy;
                x += sx;
            }
            if twice_error <= dx {
                error += dx;
                y += sy;
            }
        }
    }

    fn index(x: i32, y: i32) -> usize {
        y as usize * MAP_W + x as usize
    }
}

pub fn shortest_step(
    dungeon: &Dungeon,
    start: (i32, i32),
    target: (i32, i32),
    occupied: impl Fn((i32, i32)) -> bool,
) -> Option<(i32, i32)> {
    let mut queue = VecDeque::from([start]);
    let mut visited = vec![false; MAP_W * MAP_H];
    let mut first_step = vec![None; MAP_W * MAP_H];
    visited[Dungeon::index(start.0, start.1)] = true;
    let directions = [(0, -1), (1, 0), (0, 1), (-1, 0)];

    while let Some((x, y)) = queue.pop_front() {
        if (x, y) == target {
            return first_step[Dungeon::index(x, y)];
        }
        for (dx, dy) in directions {
            let next = (x + dx, y + dy);
            if !dungeon.walkable(next.0, next.1) || (next != target && occupied(next)) {
                continue;
            }
            let index = Dungeon::index(next.0, next.1);
            if visited[index] {
                continue;
            }
            visited[index] = true;
            first_step[index] = if (x, y) == start {
                Some(next)
            } else {
                first_step[Dungeon::index(x, y)]
            };
            queue.push_back(next);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{Dungeon, MAP_H, MAP_W, shortest_step};
    use crate::rng::Rng;

    #[test]
    fn generated_stairs_are_reachable_and_inside_the_map() {
        for seed in 1..50 {
            let dungeon = Dungeon::generate(&mut Rng::seeded(seed));
            assert!(dungeon.walkable(dungeon.start.0, dungeon.start.1));
            assert!(dungeon.walkable(dungeon.stairs.0, dungeon.stairs.1));
            assert!(dungeon.stairs.0 >= 0 && dungeon.stairs.0 < MAP_W as i32);
            assert!(dungeon.stairs.1 >= 0 && dungeon.stairs.1 < MAP_H as i32);
            assert!(shortest_step(&dungeon, dungeon.start, dungeon.stairs, |_| false).is_some());
        }
    }
}
