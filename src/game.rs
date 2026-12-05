use std::collections::VecDeque;
use std::io::{self, Write};

use crossterm::cursor::MoveTo;
use crossterm::queue;
use crossterm::style::{Attribute, Color, Print, ResetColor, SetAttribute, SetForegroundColor};
use crossterm::terminal::{Clear, ClearType};
use crossterm::{event::KeyCode, execute};

use crate::dungeon::{Dungeon, MAP_H, MAP_W, Tile, shortest_step};
use crate::rng::Rng;

const MAX_DEPTH: u8 = 6;
const SIGHT_RANGE: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunState {
    Playing,
    Dead,
    Victory,
}

#[derive(Clone, Copy)]
enum EnemyKind {
    Mite,
    Guard,
    Wisp,
    Warden,
}

impl EnemyKind {
    fn name(self) -> &'static str {
        match self {
            Self::Mite => "Cinder mite",
            Self::Guard => "Hollow guard",
            Self::Wisp => "Ember wisp",
            Self::Warden => "Ashen Warden",
        }
    }

    fn glyph(self) -> char {
        match self {
            Self::Mite => 'm',
            Self::Guard => 'G',
            Self::Wisp => 'w',
            Self::Warden => 'W',
        }
    }

    fn color(self) -> Color {
        match self {
            Self::Mite => Color::DarkYellow,
            Self::Guard => Color::Red,
            Self::Wisp => Color::Magenta,
            Self::Warden => Color::DarkRed,
        }
    }

    fn base_hp(self) -> i32 {
        match self {
            Self::Mite => 5,
            Self::Guard => 9,
            Self::Wisp => 6,
            Self::Warden => 38,
        }
    }

    fn attack(self) -> (i32, i32) {
        match self {
            Self::Mite => (1, 4),
            Self::Guard => (2, 5),
            Self::Wisp => (2, 4),
            Self::Warden => (4, 7),
        }
    }

    fn ranged(self) -> bool {
        matches!(self, Self::Wisp | Self::Warden)
    }

    fn xp(self) -> u32 {
        match self {
            Self::Mite => 3,
            Self::Guard => 5,
            Self::Wisp => 5,
            Self::Warden => 30,
        }
    }
}

struct Enemy {
    kind: EnemyKind,
    pos: (i32, i32),
    hp: i32,
}

struct Player {
    pos: (i32, i32),
    hp: i32,
    max_hp: i32,
    attack: i32,
    level: u32,
    xp: u32,
    potions: u8,
    focus: u8,
}

pub struct Game {
    rng: Rng,
    dungeon: Dungeon,
    player: Player,
    enemies: Vec<Enemy>,
    depth: u8,
    state: RunState,
    messages: VecDeque<String>,
}

impl Game {
    pub fn new() -> Self {
        let mut rng = Rng::from_entropy();
        let dungeon = Dungeon::generate(&mut rng);
        let player = Player {
            pos: dungeon.start,
            hp: 26,
            max_hp: 26,
            attack: 5,
            level: 1,
            xp: 0,
            potions: 2,
            focus: 3,
        };
        let mut game = Self {
            rng,
            dungeon,
            player,
            enemies: Vec::new(),
            depth: 1,
            state: RunState::Playing,
            messages: VecDeque::new(),
        };
        game.populate_floor();
        game.message("Descend six levels. Find the Warden and end the ashfall.");
        game
    }

    pub fn handle_key(&mut self, key: KeyCode) -> bool {
        if matches!(key, KeyCode::Esc) {
            return true;
        }

        if self.state != RunState::Playing {
            if matches!(key, KeyCode::Char('r' | 'R')) {
                *self = Self::new();
            }
            return false;
        }

        match key {
            KeyCode::Up | KeyCode::Char('w' | 'W') => self.move_player(0, -1),
            KeyCode::Right | KeyCode::Char('d' | 'D') => self.move_player(1, 0),
            KeyCode::Down | KeyCode::Char('s' | 'S') => self.move_player(0, 1),
            KeyCode::Left | KeyCode::Char('a' | 'A') => self.move_player(-1, 0),
            KeyCode::Char('.') => {
                self.message("You hold your ground and listen.");
                self.enemy_turn();
            }
            KeyCode::Char('q' | 'Q') => self.drink_potion(),
            KeyCode::Char('f' | 'F') => self.use_pulse(),
            KeyCode::Char('>') => self.use_stairs(),
            KeyCode::Char('?') => self.show_help(),
            _ => {}
        }
        false
    }

    pub fn render(&mut self) -> io::Result<()> {
        self.dungeon.update_visibility(self.player.pos, SIGHT_RANGE);
        let mut stdout = io::stdout();
        execute!(stdout, MoveTo(0, 0), Clear(ClearType::All))?;
        queue!(
            stdout,
            SetForegroundColor(Color::Cyan),
            SetAttribute(Attribute::Bold),
            Print("  A S H E N   D E L V E R"),
            SetAttribute(Attribute::Reset),
            SetForegroundColor(Color::DarkGrey),
            Print("   |   DESCENT INTO THE VEIL\n"),
            ResetColor
        )?;
        self.render_status(&mut stdout)?;

        for y in 0..MAP_H as i32 {
            for x in 0..MAP_W as i32 {
                let (glyph, color, bold) = self.cell_display(x, y);
                queue!(
                    stdout,
                    SetForegroundColor(color),
                    SetAttribute(if bold {
                        Attribute::Bold
                    } else {
                        Attribute::Reset
                    }),
                    Print(glyph)
                )?;
            }
            queue!(
                stdout,
                ResetColor,
                SetAttribute(Attribute::Reset),
                Print("  ")
            )?;
            self.render_sidebar_row(&mut stdout, y as usize)?;
            queue!(stdout, Print("\n"))?;
        }

        queue!(
            stdout,
            ResetColor,
            SetAttribute(Attribute::Reset),
            Print("  "),
            SetForegroundColor(Color::DarkGrey),
            Print("─".repeat(MAP_W)),
            ResetColor,
            Print("\n")
        )?;
        self.render_messages(&mut stdout)?;
        self.render_footer(&mut stdout)?;
        stdout.flush()
    }

    fn render_status(&self, stdout: &mut impl Write) -> io::Result<()> {
        let state_text = match self.state {
            RunState::Playing => "EXPLORING",
            RunState::Dead => "FALLEN",
            RunState::Victory => "THE VEIL IS BROKEN",
        };
        queue!(
            stdout,
            SetForegroundColor(Color::White),
            Print(format!(
                "  DEPTH {:02}/{MAX_DEPTH}  |  HP {:02}/{:02}  |  ATK {}  |  LV {}  |  {}",
                self.depth,
                self.player.hp.max(0),
                self.player.max_hp,
                self.player.attack,
                self.player.level,
                state_text
            )),
            ResetColor,
            Print("\n")
        )
    }

    fn render_sidebar_row(&self, stdout: &mut impl Write, row: usize) -> io::Result<()> {
        let lines = [
            format!(
                "  LEVEL {:>2}   XP {:>3}/{:<3}",
                self.player.level,
                self.player.xp,
                self.xp_goal()
            ),
            format!("  POTIONS  {}  [Q]", self.player.potions),
            format!("  FOCUS    {} / 3 [F]", self.player.focus),
            format!("  HOSTILES {}", self.enemies.len()),
            String::new(),
            String::from("  OBJECTIVE"),
            if self.depth == MAX_DEPTH {
                String::from("  Defeat the")
            } else {
                String::from("  Find the stairs")
            },
            if self.depth == MAX_DEPTH {
                String::from("  Ashen Warden")
            } else {
                String::from("  and descend.")
            },
            String::new(),
            String::from("  BESTIARY"),
            String::from("  m  Cinder mite"),
            String::from("  G  Hollow guard"),
            String::from("  w  Ember wisp"),
            String::from("  W  Ashen Warden"),
            String::new(),
            if self.player.pos == self.dungeon.stairs {
                String::from("  You stand on")
            } else {
                String::from("  Explore every")
            },
            if self.player.pos == self.dungeon.stairs {
                String::from("  the stairwell.")
            } else {
                String::from("  chamber.")
            },
        ];
        let line = lines.get(row).map_or("", String::as_str);
        let color = match row {
            0 => Color::Yellow,
            1 | 2 => Color::Cyan,
            5 => Color::DarkYellow,
            9 => Color::DarkYellow,
            _ => Color::Grey,
        };
        queue!(stdout, SetForegroundColor(color), Print(line), ResetColor)
    }

    fn render_messages(&self, stdout: &mut impl Write) -> io::Result<()> {
        for index in 0..3 {
            let message = self
                .messages
                .iter()
                .rev()
                .nth(2 - index)
                .map_or("", String::as_str);
            let color = if index == 2 {
                Color::White
            } else {
                Color::DarkGrey
            };
            queue!(
                stdout,
                SetForegroundColor(color),
                Print(format!("  {message:<76.76}\n")),
                ResetColor
            )?;
        }
        Ok(())
    }

    fn render_footer(&self, stdout: &mut impl Write) -> io::Result<()> {
        let controls = match self.state {
            RunState::Playing => {
                "  WASD/arrows move  . wait  Q flask  F pulse  > stairs  ? help  Esc quit"
            }
            RunState::Dead | RunState::Victory => "  R begin a new run   |   Esc quit",
        };
        queue!(
            stdout,
            SetForegroundColor(Color::DarkCyan),
            Print(controls),
            ResetColor
        )
    }

    fn cell_display(&self, x: i32, y: i32) -> (char, Color, bool) {
        if self.player.pos == (x, y) {
            return ('@', Color::Yellow, true);
        }
        if self.dungeon.is_visible(x, y)
            && let Some(enemy) = self.enemies.iter().find(|enemy| enemy.pos == (x, y))
        {
            return (enemy.kind.glyph(), enemy.kind.color(), true);
        }
        if !self.dungeon.is_explored(x, y) {
            return (' ', Color::Black, false);
        }
        let dim = !self.dungeon.is_visible(x, y);
        match self.dungeon.tile(x, y) {
            Tile::Wall => ('#', if dim { Color::Black } else { Color::DarkGrey }, false),
            Tile::Floor => ('.', if dim { Color::Black } else { Color::Grey }, false),
            Tile::Stairs => ('>', if dim { Color::DarkBlue } else { Color::Cyan }, true),
        }
    }

    fn move_player(&mut self, dx: i32, dy: i32) {
        let target = (self.player.pos.0 + dx, self.player.pos.1 + dy);
        if let Some(index) = self.enemies.iter().position(|enemy| enemy.pos == target) {
            let damage = self.player.attack + self.rng.range(0, 3) as i32;
            self.enemies[index].hp -= damage;
            self.message(format!(
                "You strike the {} for {damage} damage.",
                self.enemies[index].kind.name()
            ));
            if self.enemies[index].hp <= 0 {
                let enemy = self.enemies.remove(index);
                self.message(format!(
                    "{} falls. +{} XP.",
                    enemy.kind.name(),
                    enemy.kind.xp()
                ));
                self.award_xp(enemy.kind.xp());
            }
            self.enemy_turn();
        } else if self.dungeon.walkable(target.0, target.1) {
            self.player.pos = target;
            self.enemy_turn();
        } else {
            self.message("The stone gives no way.");
        }
    }

    fn drink_potion(&mut self) {
        if self.player.potions == 0 {
            self.message("Your flask is empty.");
            return;
        }
        if self.player.hp == self.player.max_hp {
            self.message("You are already at full health.");
            return;
        }
        let healed = 12.min(self.player.max_hp - self.player.hp);
        self.player.hp += healed;
        self.player.potions -= 1;
        self.message(format!("You recover {healed} health."));
        self.enemy_turn();
    }

    fn use_pulse(&mut self) {
        if self.player.focus == 0 {
            self.message("The Veil is quiet. Find a stairwell to restore focus.");
            return;
        }
        self.player.focus -= 1;
        let mut hits = 0;
        let mut defeated_xp = 0;
        for enemy in &mut self.enemies {
            let distance =
                (enemy.pos.0 - self.player.pos.0).abs() + (enemy.pos.1 - self.player.pos.1).abs();
            if distance <= 4 {
                enemy.hp -= if matches!(enemy.kind, EnemyKind::Warden) {
                    5
                } else {
                    4
                };
                hits += 1;
            }
        }
        for enemy in self.enemies.iter().filter(|enemy| enemy.hp <= 0) {
            defeated_xp += enemy.kind.xp();
        }
        self.enemies.retain(|enemy| enemy.hp > 0);
        if hits == 0 {
            self.message("A Veil pulse ripples through the empty dark.");
        } else {
            self.message(format!("Your pulse tears through {hits} nearby foe(s)."));
        }
        if defeated_xp > 0 {
            self.message(format!("The pulse fells its prey. +{defeated_xp} XP."));
            self.award_xp(defeated_xp);
        }
        self.enemy_turn();
    }

    fn use_stairs(&mut self) {
        if self.player.pos != self.dungeon.stairs {
            self.message("There are no stairs beneath your feet.");
            return;
        }
        if self.depth == MAX_DEPTH {
            if self
                .enemies
                .iter()
                .any(|enemy| matches!(enemy.kind, EnemyKind::Warden))
            {
                self.message("The Warden still lives. The descent is not yours yet.");
            } else {
                self.state = RunState::Victory;
                self.message("The Warden is gone. Dawn returns to the world above.");
            }
            return;
        }
        self.depth += 1;
        self.player.focus = (self.player.focus + 1).min(3);
        self.player.potions = (self.player.potions + 1).min(3);
        self.dungeon = Dungeon::generate(&mut self.rng);
        self.player.pos = self.dungeon.start;
        self.enemies.clear();
        self.populate_floor();
        self.message(format!("You descend to level {}.", self.depth));
    }

    fn show_help(&mut self) {
        self.message("Move into foes to strike. Pulse hits nearby enemies; stairs restore focus.");
        self.message("Earn XP to level up. Save flasks for danger, then find the stairs (>) .");
    }

    fn enemy_turn(&mut self) {
        for index in 0..self.enemies.len() {
            if self.player.hp <= 0 {
                break;
            }
            let enemy_pos = self.enemies[index].pos;
            let dx = (self.player.pos.0 - enemy_pos.0).abs();
            let dy = (self.player.pos.1 - enemy_pos.1).abs();
            let manhattan = dx + dy;

            if manhattan == 1 {
                let (min, max) = self.enemies[index].kind.attack();
                let damage = self.rng.range(min as usize, max as usize) as i32;
                let name = self.enemies[index].kind.name();
                self.player.hp -= damage;
                self.message(format!("{name} hits you for {damage}."));
                continue;
            }

            let kind = self.enemies[index].kind;
            if kind.ranged()
                && manhattan
                    <= if matches!(kind, EnemyKind::Warden) {
                        5
                    } else {
                        4
                    }
                && self.has_clear_shot(enemy_pos, self.player.pos)
            {
                let (min, max) = kind.attack();
                let damage = (self.rng.range(min as usize, max as usize) as i32 - 1).max(1);
                self.player.hp -= damage;
                self.message(format!("{} scorches you for {damage}.", kind.name()));
                continue;
            }

            if manhattan <= 9
                && let Some(step) =
                    shortest_step(&self.dungeon, enemy_pos, self.player.pos, |position| {
                        self.enemies
                            .iter()
                            .enumerate()
                            .any(|(other, enemy)| other != index && enemy.pos == position)
                    })
            {
                self.enemies[index].pos = step;
            }
        }

        if self.player.hp <= 0 && self.state == RunState::Playing {
            self.player.hp = 0;
            self.state = RunState::Dead;
            self.message("The ash claims you. Press R to begin again.");
        }
    }

    fn has_clear_shot(&self, from: (i32, i32), to: (i32, i32)) -> bool {
        let mut x = from.0;
        let mut y = from.1;
        let dx = (to.0 - x).abs();
        let sx = if x < to.0 { 1 } else { -1 };
        let dy = -(to.1 - y).abs();
        let sy = if y < to.1 { 1 } else { -1 };
        let mut error = dx + dy;
        loop {
            if (x, y) == to {
                return true;
            }
            if (x, y) != from && self.dungeon.tile(x, y) == Tile::Wall {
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

    fn populate_floor(&mut self) {
        let player_start = self.player.pos;
        let boss_room_center = self
            .dungeon
            .rooms
            .last()
            .expect("generated dungeons always have a room")
            .center();
        if self.depth == MAX_DEPTH {
            let pos = if boss_room_center == self.dungeon.stairs {
                (boss_room_center.0 - 1, boss_room_center.1)
            } else {
                boss_room_center
            };
            self.add_enemy(EnemyKind::Warden, pos);
        }
        let count = 3 + self.depth as usize;
        for _ in 0..count {
            let (x, y) = self.random_open_tile(player_start, 6);
            let kind = match self.rng.range(0, 100) {
                0..=39 => EnemyKind::Mite,
                40..=74 => EnemyKind::Guard,
                _ => EnemyKind::Wisp,
            };
            self.add_enemy(kind, (x, y));
        }
    }

    fn random_open_tile(&mut self, avoid: (i32, i32), min_distance: i32) -> (i32, i32) {
        for _ in 0..500 {
            let room_index = self.rng.range(0, self.dungeon.rooms.len());
            let room = self.dungeon.rooms[room_index];
            let position = (
                self.rng.range(room.x, room.x + room.w) as i32,
                self.rng.range(room.y, room.y + room.h) as i32,
            );
            let far_enough =
                (position.0 - avoid.0).abs() + (position.1 - avoid.1).abs() >= min_distance;
            if far_enough
                && position != self.dungeon.stairs
                && self.dungeon.walkable(position.0, position.1)
                && !self.enemies.iter().any(|enemy| enemy.pos == position)
            {
                return position;
            }
        }
        self.dungeon
            .rooms
            .iter()
            .map(|room| room.center())
            .find(|position| {
                *position != avoid
                    && *position != self.dungeon.stairs
                    && !self.enemies.iter().any(|enemy| enemy.pos == *position)
            })
            .unwrap_or(self.dungeon.start)
    }

    fn add_enemy(&mut self, kind: EnemyKind, pos: (i32, i32)) {
        let scale = (self.depth as i32 - 1) / 2;
        let hp = kind.base_hp() + scale * 2;
        self.enemies.push(Enemy { kind, pos, hp });
    }

    fn award_xp(&mut self, amount: u32) {
        self.player.xp += amount;
        while self.player.xp >= self.xp_goal() {
            self.player.xp -= self.xp_goal();
            self.player.level += 1;
            self.player.max_hp += 5;
            self.player.attack += 1;
            self.player.hp = self.player.max_hp;
            self.player.focus = (self.player.focus + 1).min(3);
            self.message(format!(
                "Level {}! Your strength and vitality grow.",
                self.player.level
            ));
        }
    }

    fn xp_goal(&self) -> u32 {
        self.player.level * 10
    }

    fn message(&mut self, message: impl Into<String>) {
        self.messages.push_back(message.into());
        while self.messages.len() > 5 {
            self.messages.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Game, RunState};

    #[test]
    fn leveling_increases_combat_stats_and_restores_health() {
        let mut game = Game::new();
        game.player.hp = 3;
        game.award_xp(10);
        assert_eq!(game.player.level, 2);
        assert_eq!(game.player.attack, 6);
        assert_eq!(game.player.max_hp, 31);
        assert_eq!(game.player.hp, 31);
    }

    #[test]
    fn final_stairs_only_end_the_run_after_the_warden_falls() {
        let mut game = Game::new();
        game.depth = super::MAX_DEPTH;
        game.player.pos = game.dungeon.stairs;
        game.add_enemy(
            super::EnemyKind::Warden,
            (game.player.pos.0 - 1, game.player.pos.1),
        );
        game.use_stairs();
        assert_eq!(game.state, RunState::Playing);
        assert!(game.messages.back().unwrap().contains("Warden still lives"));
        game.enemies.clear();
        game.use_stairs();
        assert_eq!(game.state, RunState::Victory);
    }

    #[test]
    fn pulse_defeats_award_experience() {
        let mut game = Game::new();
        game.enemies.clear();
        game.player.focus = 1;
        game.add_enemy(
            super::EnemyKind::Mite,
            (game.player.pos.0 + 1, game.player.pos.1),
        );
        game.enemies[0].hp = 4;
        game.use_pulse();
        assert!(game.enemies.is_empty());
        assert_eq!(game.player.xp, 3);
    }
}
