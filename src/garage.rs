//! The garage: what a player buys with their money. The small truck is theirs
//! from the start; the semi is bought once; and the engine, the tires and the
//! brakes have three levels each, which fit whatever they drive.
//!
//! The key 9 opens it over the bottom of the screen, anywhere. Up and Down or a
//! row's digit key move the mark, and `start` buys what is marked, or drives a
//! vehicle that is theirs. It stays open until 9 is pressed again. The game
//! goes on meanwhile, as it does behind the delivery board, and only one of
//! the two is open at a time.
//!
//! What is bought is the member's, [`Player::garage`], so a save has it, and
//! their bot drives with it. Which row is marked is of the session, by seat,
//! as [`Seat::garage`].
//!
//! [`Player::garage`]: crate::players::Player::garage
//! [`Seat::garage`]: crate::players::Seat::garage

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::driver::DriverTuning;
use crate::look::Look;
use crate::panel::Panel;
use crate::truck::{TruckTuning, Vehicle};
use crate::{Event, World};

/// The levels a part has above the one a truck starts with.
pub const LEVELS: usize = 3;

/// The columns of the garage, in glyphs from the left, and its width.
const COLUMNS: [(usize, &str); 4] = [(2, "ITEM"), (15, "LEVEL"), (23, "WHAT IT DOES"), (48, "PRICE")];
const WIDTH: usize = 70;

/// What things cost and how much better they make a truck, the `[garage]`
/// table of `tuning.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GarageTuning {
    /// What the semi costs.
    pub semi: u32,
    /// What each level of a part costs, the first level first.
    pub engine: [u32; LEVELS],
    pub tires: [u32; LEVELS],
    pub brakes: [u32; LEVELS],
    /// The share by which a level makes what its part does better.
    pub better: f32,
}

/// A part of a truck that has levels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Engine,
    Tires,
    Brakes,
}

/// A row of the garage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Item {
    Vehicle(Vehicle),
    Part(Part),
}

impl Item {
    /// Each, in the order of the rows.
    pub const ALL: [Item; 5] = [
        Item::Vehicle(Vehicle::Truck),
        Item::Vehicle(Vehicle::Semi),
        Item::Part(Part::Engine),
        Item::Part(Part::Tires),
        Item::Part(Part::Brakes),
    ];

    pub fn name(self) -> &'static str {
        match self {
            Item::Vehicle(Vehicle::Truck) => "SMALL TRUCK",
            Item::Vehicle(Vehicle::Semi) => "SEMI",
            Item::Part(Part::Engine) => "ENGINE",
            Item::Part(Part::Tires) => "TIRES",
            Item::Part(Part::Brakes) => "BRAKES",
        }
    }
}

/// What a player owns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Garage {
    pub semi: bool,
    /// The level of each part, up to [`LEVELS`].
    pub engine: u8,
    pub tires: u8,
    pub brakes: u8,
}

impl Garage {
    /// Of a player saved before there was a garage, when the semi was
    /// everyone's: they keep it.
    pub fn before() -> Garage {
        Garage {
            semi: true,
            ..Garage::default()
        }
    }

    pub fn owns(&self, vehicle: Vehicle) -> bool {
        vehicle == Vehicle::Truck || self.semi
    }

    pub fn level(&self, part: Part) -> u8 {
        match part {
            Part::Engine => self.engine,
            Part::Tires => self.tires,
            Part::Brakes => self.brakes,
        }
    }

    fn level_mut(&mut self, part: Part) -> &mut u8 {
        match part {
            Part::Engine => &mut self.engine,
            Part::Tires => &mut self.tires,
            Part::Brakes => &mut self.brakes,
        }
    }

    /// What `item` costs now: a part its next level. None once there is no
    /// more of it to buy.
    pub fn price(&self, item: Item, tuning: &GarageTuning) -> Option<u32> {
        match item {
            Item::Vehicle(vehicle) => (!self.owns(vehicle)).then_some(tuning.semi),
            Item::Part(part) => {
                let prices = match part {
                    Part::Engine => &tuning.engine,
                    Part::Tires => &tuning.tires,
                    Part::Brakes => &tuning.brakes,
                };
                prices.get(usize::from(self.level(part))).copied()
            }
        }
    }

    /// How many times as good as a new truck's `part` is.
    fn times(&self, part: Part, tuning: &GarageTuning) -> f32 {
        1.0 + f32::from(self.level(part)) * tuning.better
    }

    /// `base`, how a rig drives new, with these parts: the engine is for speed
    /// and pull, the tires for grip and for how long a turn is held before
    /// they slide, and the brakes for stopping.
    pub fn driving(&self, base: &TruckTuning, tuning: &GarageTuning) -> TruckTuning {
        let (engine, tires, brakes) = (self.times(Part::Engine, tuning), self.times(Part::Tires, tuning), self.times(Part::Brakes, tuning));
        TruckTuning {
            accel: base.accel * engine,
            max_speed: base.max_speed * engine,
            grip: base.grip * tires,
            drift_grip: base.drift_grip * tires,
            drift_after: base.drift_after * tires,
            spin_after: base.spin_after * tires,
            brake: base.brake * brakes,
            handbrake: base.handbrake * brakes,
            ..base.clone()
        }
    }

    /// How the auto-steer drives a truck with these parts: faster on a straight
    /// road with the engine, and through a turn with the tires.
    pub fn driver(&self, base: &DriverTuning, tuning: &GarageTuning) -> DriverTuning {
        DriverTuning {
            cruise: base.cruise * self.times(Part::Engine, tuning),
            corner: base.corner * self.times(Part::Tires, tuning),
            ..base.clone()
        }
    }
}

impl World {
    /// How the truck of player `at` drives, with the parts they bought.
    pub fn driving(&self, at: usize) -> TruckTuning {
        let player = &self.players[at];
        player.garage.driving(self.tuning.driving(player.truck.rig), &self.tuning.garage)
    }

    /// How the auto-steer drives it.
    pub fn driver(&self, at: usize) -> DriverTuning {
        self.players[at].garage.driver(&self.tuning.driver, &self.tuning.garage)
    }

    /// Opens the garage of seat `seat` with `item` marked, in place of the
    /// delivery board.
    pub(crate) fn open_garage(&mut self, seat: usize, item: Item) {
        self.seats[seat].board = None;
        self.seats[seat].garage = Some(item);
    }

    /// What `pressed` does to the garage of player `at`, in seat `seat`: the
    /// key 9 opens and closes it.
    pub(crate) fn press_garage(&mut self, seat: usize, at: usize, pressed: &Input, events: &mut Vec<Event>) {
        let Some(marked) = self.seats[seat].garage else {
            if pressed.digit(9) {
                let first = if self.players[at].garage.semi { Item::Part(Part::Engine) } else { Item::Vehicle(Vehicle::Semi) };
                self.open_garage(seat, first);
            }
            return;
        };
        if pressed.digit(9) {
            self.seats[seat].garage = None;
            return;
        }
        if pressed.start {
            self.pick(at, marked, events);
            return;
        }
        let (rows, mark) = (Item::ALL.len(), mark_of(marked));
        let to = match (pressed.up, pressed.down) {
            (true, false) => (mark + rows - 1) % rows,
            (false, true) => (mark + 1) % rows,
            _ => (0..rows).find(|row| pressed.digit(row + 1)).unwrap_or(mark),
        };
        self.seats[seat].garage = Some(Item::ALL[to]);
    }

    /// Buys `item` for player `at` if they have the money for it, and has them
    /// drive a vehicle that is theirs, as the key 5 does.
    fn pick(&mut self, at: usize, item: Item, events: &mut Vec<Event>) {
        let member = at as u8 + 1;
        let player = &mut self.players[at];
        if let Some(price) = player.garage.price(item, &self.tuning.garage) {
            if player.haul.money < price {
                return;
            }
            player.haul.money -= price;
            match item {
                Item::Vehicle(_) => player.garage.semi = true,
                Item::Part(part) => *player.garage.level_mut(part) += 1,
            }
            events.push(Event::Bought {
                member,
                item,
                price,
                money: player.haul.money,
            });
        }
        if let Item::Vehicle(vehicle) = item
            && self.switch_vehicle(at, vehicle)
        {
            events.push(Event::VehicleChanged { member, vehicle });
        }
    }

    /// The garage of player `at`, with `marked` marked, over the bottom of the
    /// screen. Its commands are tagged `garage`, as [`Panel`] says.
    pub(crate) fn draw_garage(&self, marked: Item, at: usize, look: &Look, d: &mut DrawList) {
        let title = format!("GARAGE - YOU HAVE ${} - ENTER BUYS - 9 CLOSES", self.players[at].haul.money);
        let rows: Vec<Vec<String>> = Item::ALL.iter().map(|&item| self.garage_texts(at, item)).collect();
        let panel = Panel {
            tag: "garage",
            title: &title,
            columns: &COLUMNS,
            width: WIDTH,
            rows: &rows,
            mark: mark_of(marked),
        };
        panel.draw(look, d);
    }

    /// What the row of `item` says, a text for each column.
    fn garage_texts(&self, at: usize, item: Item) -> Vec<String> {
        let player = &self.players[at];
        let (garage, tuning) = (&player.garage, &self.tuning.garage);
        let price = garage.price(item, tuning).map(|price| match price.saturating_sub(player.haul.money) {
            0 => format!("${price}"),
            short => format!("${price} NEED ${short} MORE"),
        });
        let (level, does, had) = match item {
            Item::Vehicle(vehicle) => {
                let does = match vehicle {
                    Vehicle::Truck => "SHORT AND EASY TO PARK".to_string(),
                    Vehicle::Semi => {
                        let percent = ((self.tuning.loads.semi_pay - 1.0) * 100.0).round();
                        format!("LOADS PAY +{percent}%")
                    }
                };
                let had = if player.truck.rig.vehicle() == vehicle {
                    "DRIVING"
                } else if player.truck.speed() >= self.tuning.loads.load_speed {
                    "YOURS - STOP TO CHANGE"
                } else if !self.has_room(&self.in_vehicle(at, vehicle)) {
                    "YOURS - NO ROOM HERE"
                } else {
                    "YOURS - ENTER TO DRIVE"
                };
                (String::new(), does, had)
            }
            Item::Part(part) => {
                let level = garage.level(part);
                let does = match part {
                    Part::Engine => "TOP SPEED AND PULL",
                    Part::Tires => "GRIP IN TURNS",
                    Part::Brakes => "BRAKING",
                };
                // With the level for sale, or the last.
                let shown = f32::from((level + 1).min(LEVELS as u8));
                let percent = (shown * tuning.better * 100.0).round();
                (format!("{level} OF {LEVELS}"), format!("{does} +{percent}%"), "FULL")
            }
        };
        vec![item.name().to_string(), level, does, price.unwrap_or_else(|| had.to_string())]
    }
}

/// The row of `item`.
fn mark_of(item: Item) -> usize {
    Item::ALL.iter().position(|&other| other == item).unwrap_or(0)
}
