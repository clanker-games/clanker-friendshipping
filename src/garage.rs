//! The garage: what a player buys with their money. The small truck is theirs
//! from the start; the semi is bought once; and the engine, the tires and the
//! brakes have three levels each, which fit whatever they drive.
//!
//! The key 9 opens it over the bottom of the screen, anywhere. Up and Down or a
//! row's digit key move the mark, and `start` buys what is marked, or drives a
//! vehicle that is theirs. The key 6, or `start` on the last row, turns to the
//! pages of looks, `crate::looks`: what is marked there shows on the player's own
//! truck and on a card over the panel, on their own screen, and `start` buys it, puts it on or takes it off.
//! It stays open until 9 is pressed again. The game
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
use crate::goods;
use crate::look::{self, Freight, Livery, Look};
use crate::looks::{Paint, Stripe, Trim};
use crate::panel::Panel;
use crate::sound::Cue;
use crate::truck::{Rig, TruckTuning, Vehicle};
use crate::{Event, World};

/// The levels a part has above the one a truck starts with.
pub const LEVELS: usize = 3;

/// The columns of the garage, in glyphs from the left, and its width.
const COLUMNS: [(usize, &str); 4] = [(2, "ITEM"), (15, "LEVEL"), (23, "WHAT IT DOES"), (48, "PRICE")];
const LOOK_COLUMNS: [(usize, &str); 3] = [(2, "ITEM"), (14, "WHAT IT IS"), (46, "PRICE")];
const WIDTH: usize = 70;

/// What the last row of a page says of its keys.
const OPENS: &str = "6 OR ENTER OPENS";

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
    Paint(Paint),
    Stripe(Stripe),
    Trim(Trim),
    /// The last row of a page, which opens this one.
    Page(Page),
}

/// A page of the garage: what drives, and three of looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Page {
    Garage,
    Colors,
    Stripes,
    Trailers,
}

impl Page {
    /// The page after this one, round again after the last.
    pub fn next(self) -> Page {
        match self {
            Page::Garage => Page::Colors,
            Page::Colors => Page::Stripes,
            Page::Stripes => Page::Trailers,
            Page::Trailers => Page::Garage,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Page::Garage => "GARAGE",
            Page::Colors => "COLORS",
            Page::Stripes => "STRIPES",
            Page::Trailers => "TRAILERS",
        }
    }

    /// Its rows: five things to buy, and the next page.
    pub fn rows(self) -> [Item; 6] {
        let [a, b, c, d, e] = match self {
            Page::Garage => Item::ALL,
            Page::Colors => Paint::ALL.map(Item::Paint),
            Page::Stripes => Stripe::ALL.map(Item::Stripe),
            Page::Trailers => Trim::ALL.map(Item::Trim),
        };
        [a, b, c, d, e, Item::Page(self.next())]
    }
}

impl Item {
    /// Those of the first page, in the order of its rows.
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
            Item::Paint(paint) => paint.texts().0,
            Item::Stripe(stripe) => stripe.texts().0,
            Item::Trim(trim) => trim.texts().0,
            // Not "looks", which the keys on screen call 1 to 6.
            Item::Page(Page::Colors) => "PAINT SHOP",
            Item::Page(page) => page.name(),
        }
    }

    /// The page it is a row of.
    pub fn page(self) -> Page {
        match self {
            Item::Vehicle(_) | Item::Part(_) | Item::Page(Page::Colors) => Page::Garage,
            Item::Paint(_) | Item::Page(Page::Stripes) => Page::Colors,
            Item::Stripe(_) | Item::Page(Page::Trailers) => Page::Stripes,
            Item::Trim(_) | Item::Page(Page::Garage) => Page::Trailers,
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
            Item::Paint(_) | Item::Stripe(_) | Item::Trim(_) | Item::Page(_) => None,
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

    /// What `item` costs player `at` now, or None if there is no more of it to
    /// buy.
    pub fn price(&self, at: usize, item: Item) -> Option<u32> {
        let player = &self.players[at];
        let look = self.tuning.looks.price(item).filter(|_| !player.looks.owns(item));
        look.or_else(|| player.garage.price(item, &self.tuning.garage))
    }

    /// The row marked as player `at` opens `page`: what they wear of it, or
    /// what they need next.
    fn first_of(&self, at: usize, page: Page) -> Item {
        let player = &self.players[at];
        match page {
            Page::Garage if !player.garage.semi => Item::Vehicle(Vehicle::Semi),
            Page::Garage => {
                let parts = [Part::Engine, Part::Tires, Part::Brakes].map(Item::Part);
                let all = parts.iter().all(|&part| self.price(at, part).is_none());
                if all { Item::Page(Page::Colors) } else { Item::Part(Part::Engine) }
            }
            page => {
                let rows = page.rows();
                rows.into_iter().find(|&item| player.looks.wears(item)).unwrap_or(rows[0])
            }
        }
    }

    /// Opens the garage of seat `seat` with `item` marked, in place of the
    /// delivery board.
    pub(crate) fn open_garage(&mut self, seat: usize, item: Item) {
        let seat = &mut self.seats[seat];
        (seat.board, seat.bank, seat.garage) = (None, None, Some(item));
    }

    /// What `pressed` does to the garage of player `at`, in seat `seat`: the
    /// key 9 opens and closes it.
    pub(crate) fn press_garage(&mut self, seat: usize, at: usize, pressed: &Input, events: &mut Vec<Event>) {
        let Some(marked) = self.seats[seat].garage else {
            if pressed.digit(9) {
                self.open_garage(seat, self.first_of(at, Page::Garage));
            }
            return;
        };
        if pressed.digit(9) {
            self.seats[seat].garage = None;
            return;
        }
        let turned = match marked {
            Item::Page(to) if pressed.start => Some(to),
            _ => pressed.digit(6).then(|| marked.page().next()),
        };
        if let Some(to) = turned {
            self.seats[seat].garage = Some(self.first_of(at, to));
            return;
        }
        if pressed.start {
            let before = events.len();
            self.pick(at, marked, events);
            let done = &events[before..];
            let cue = if done.iter().any(|event| matches!(event, Event::Bought { .. })) {
                Cue::Buy
            } else if done.is_empty() {
                Cue::Refused
            } else {
                Cue::Tick
            };
            events.push(cue.to(seat));
            return;
        }
        let page = marked.page().rows();
        let (rows, mark) = (page.len(), mark_of(marked));
        let to = match (pressed.up, pressed.down) {
            (true, false) => (mark + rows - 1) % rows,
            (false, true) => (mark + 1) % rows,
            _ => (0..rows).find(|row| pressed.digit(row + 1)).unwrap_or(mark),
        };
        self.seats[seat].garage = Some(page[to]);
    }

    /// Buys `item` for player `at` if they have the money for it, and has them
    /// drive a vehicle that is theirs, as the key 5 does. A look goes on as it
    /// is bought, and then off and on.
    fn pick(&mut self, at: usize, item: Item, events: &mut Vec<Event>) {
        let member = at as u8 + 1;
        let price = self.price(at, item);
        let player = &mut self.players[at];
        if let Some(price) = price {
            if player.haul.money < price {
                return;
            }
            player.haul.money -= price;
            match item {
                Item::Vehicle(_) => player.garage.semi = true,
                Item::Part(part) => *player.garage.level_mut(part) += 1,
                Item::Paint(_) | Item::Stripe(_) | Item::Trim(_) | Item::Page(_) => player.looks.gain(item),
            }
            events.push(Event::Bought {
                member,
                item,
                price,
                money: player.haul.money,
            });
        }
        if player.looks.owns(item) {
            let on = !player.looks.wears(item);
            player.looks.put(item, on);
            events.push(Event::LookChanged { member, item, on });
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
        let page = marked.page();
        let title = format!("{} - YOU HAVE ${} - ENTER BUYS - 9 CLOSES", page.name(), self.players[at].haul.money);
        let rows: Vec<Vec<String>> = (page.rows().iter())
            .map(|&item| if page == Page::Garage { self.garage_texts(at, item) } else { self.look_texts(at, item) })
            .collect();
        let panel = Panel {
            tag: "garage",
            left: false,
            title: &title,
            columns: if page == Page::Garage { &COLUMNS } else { &LOOK_COLUMNS },
            width: WIDTH,
            rows: &rows,
            mark: mark_of(marked),
        };
        panel.draw(look, d);
        if page != Page::Garage {
            let livery = self.livery(at, look, Some(marked));
            let load = self.players[at].haul.cargo.map(|load| (goods::freight(&load), goods::load_color(look, &load)));
            let rig = Rig::of(self.players[at].truck.rig.vehicle(), true);
            draw_card(look, d, preview_frame(panel.frame()), rig, &livery, load.unwrap_or((Freight::Box, look.goods[0])));
        }
    }

    /// What the row of `item` says, a text for each column.
    fn garage_texts(&self, at: usize, item: Item) -> Vec<String> {
        let player = &self.players[at];
        let (garage, tuning) = (&player.garage, &self.tuning.garage);
        let price = self.price_text(at, item);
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
            Item::Paint(_) | Item::Stripe(_) | Item::Trim(_) | Item::Page(_) => (String::new(), "COLORS STRIPES TRAILERS".to_string(), OPENS),
        };
        vec![item.name().to_string(), level, does, price.unwrap_or_else(|| had.to_string())]
    }

    /// What the row of `item` says on a page of looks.
    fn look_texts(&self, at: usize, item: Item) -> Vec<String> {
        let looks = &self.players[at].looks;
        let (name, is) = match item {
            Item::Paint(paint) => paint.texts(),
            Item::Stripe(stripe) => stripe.texts(),
            Item::Trim(trim) => trim.texts(),
            Item::Page(Page::Garage) => (item.name(), "BACK TO THE FIRST PAGE"),
            Item::Page(_) | Item::Vehicle(_) | Item::Part(_) => (item.name(), "THE NEXT PAGE"),
        };
        let had = match item {
            Item::Page(_) => OPENS,
            _ if looks.wears(item) => "ON - ENTER TAKES OFF",
            _ => "YOURS - ENTER PUTS ON",
        };
        vec![name.to_string(), is.to_string(), self.price_text(at, item).unwrap_or_else(|| had.to_string())]
    }

    /// The price of `item` and what player `at` lacks for it, while there is
    /// one.
    fn price_text(&self, at: usize, item: Item) -> Option<String> {
        let price = self.price(at, item)?;
        Some(match price.saturating_sub(self.players[at].haul.money) {
            0 => format!("${price}"),
            short => format!("${price} NEED ${short} MORE"),
        })
    }
}

/// Where the card with the player's vehicle is on a page of looks: above the
/// right end of `panel`, since the panel can cover the truck on the road.
pub fn preview_frame(panel: Rect) -> Rect {
    let size = vec2(272.0, 96.0);
    Rect::new(panel.right() - size.x, panel.y - 8.0 - size.y, size.x, size.y)
}

/// A card in `frame` with `rig` on it in `livery` with a load, twice its size
/// on the road. A semi has its trailer there, whatever it pulls now.
fn draw_card(look: &Look, d: &mut DrawList, frame: Rect, rig: Rig, livery: &Livery, load: (Freight, Color)) {
    d.round_rect(frame, 16.0, look.palette.ink).tag("garage", 0);
    d.round_rect(look::grow(frame, -6.0), 10.0, look.palette.road).tag("garage", 0);
    let mut truck = DrawList::new();
    look.rig(&mut truck, rig, Vec2::ZERO, 0.0, livery, Some(load), 0);
    let middle = vec2(frame.x + frame.w / 2.0, frame.y + frame.h / 2.0);
    for command in truck.commands() {
        if let Op::Polygon { points, color } = &command.op {
            let points: Vec<Vec2> = points.iter().map(|&point| middle + point * 2.0).collect();
            d.polygon(&points, *color).tag("garage", 0);
        }
    }
}

/// The row of `item` on its page.
fn mark_of(item: Item) -> usize {
    item.page().rows().iter().position(|&other| other == item).unwrap_or(0)
}
