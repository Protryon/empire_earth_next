//! Adapt the packaged EE-SIM starts to form 26. The page sends the selected
//! key to the worker. The world still comes entirely from that opening.
use ee_game::iced_ui::random_map::{PlayerKind, PlayerSlot, Snapshot};
use ee_game::lobby::setup::{Choice, Seat};
use serde::Deserialize;

#[derive(Deserialize)]
struct Opening {
    key: String,
    kind: String,
    age: usize,
    epoch: String,
    difficulty: String,
    engine: String,
    opponent: String,
}

pub struct Setup {
    games: Vec<Opening>,
    maps: Vec<String>,
    ages: Vec<String>,
    opponents: Vec<String>,
    difficulties: Vec<String>,
    map: usize,
    age: usize,
    opponent: usize,
    difficulty: usize,
    speed: usize,
}

const SPEEDS: [f32; 5] = [1.0, 1.5, 2.0, 2.5, 4.0];

impl Setup {
    pub fn new(catalog: &str) -> Result<Self, String> {
        let games: Vec<Opening> = serde_json::from_str(catalog).map_err(|e| e.to_string())?;
        let mut maps = Vec::new();
        // The desktop default is Classic. Use the engine id, independent
        // of translated labels, save keys and the order of the opening list.
        let mut opponents: Vec<String> =
            games.iter().find(|g| g.engine == "classic_lua").map(|g| g.opponent.clone()).into_iter().collect();
        let mut ages = Vec::new();
        for g in &games {
            if !maps.contains(&g.kind) {
                maps.push(g.kind.clone());
            }
            if !opponents.contains(&g.opponent) {
                opponents.push(g.opponent.clone());
            }
            if g.age > 14 {
                return Err("Unknown starting age".into());
            }
            ages.resize_with(ages.len().max(g.age + 1), String::new);
            ages[g.age].clone_from(&g.epoch);
        }
        let difficulties = ["Easy", "Medium", "Hard"].map(String::from).to_vec();
        Ok(Self { games, maps, ages, opponents, difficulties, map: 0, age: 0, opponent: 0, difficulty: 1, speed: 3 })
    }

    pub fn select(&mut self, choice: Choice, line: usize) -> bool {
        match choice {
            Choice::MapType if line < self.maps.len() => self.map = line,
            Choice::EpochStart if line < self.ages.len() => self.age = line,
            Choice::Difficulty if line < self.difficulties.len() => self.difficulty = line,
            Choice::Engine(seat) if seat.place() == 1 && line < self.opponents.len() => self.opponent = line,
            Choice::Speed if line < SPEEDS.len() => self.speed = line,
            _ => return false,
        }
        true
    }

    pub fn start(&self) -> Option<(&str, f32)> {
        let game = self.games.iter().find(|g| {
            g.age == self.age
                && self.maps[self.map] == g.kind
                && self.difficulties[self.difficulty] == g.difficulty
                && self.opponents[self.opponent] == g.opponent
        })?;
        Some((&game.key, SPEEDS[self.speed]))
    }

    pub fn snapshot(&self, name: &str, string: impl Fn(u32) -> String) -> Snapshot {
        let slots = Seat::all()
            .map(|seat| {
                let i = seat.place();
                let active = i < 2;
                PlayerSlot {
                    seat,
                    kind: match i {
                        0 => PlayerKind::Human,
                        1 => PlayerKind::Computer,
                        _ => PlayerKind::Closed,
                    },
                    is_local: i == 0,
                    name: if i == 0 { name.to_owned() } else { String::new() },
                    type_selected: i.min(2),
                    show_team: active,
                    team: 0,
                    show_color: i == 0,
                    color_rgb: [0, 0, 255],
                    show_citizens: active,
                    citizens: 4,
                    show_engine: i == 1,
                    engine: self.opponent,
                }
            })
            .collect();
        let one = |s: &str| (vec![s.to_owned()], 0);
        let combo_data = [
            one(&string(29700)),
            (self.maps.clone(), self.map),
            one(&string(7148)),
            (self.ages.clone(), self.age),
            one(self.ages.last().map_or("", String::as_str)),
            one("1200"),
            one(&string(7026)),
            one("Standard"),
            (self.difficulties.clone(), self.difficulty),
            ([30656, 31254, 30657, 31713, 33180].map(&string).to_vec(), self.speed),
        ];
        Snapshot::from_options(string, slots, self.opponents.clone(), combo_data, [false; 5])
    }
}
