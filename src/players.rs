//! Who plays: up to eight at once, a seat each, of the sixteen members a
//! shared world may have. What is a player's, their truck and its load, their
//! money, their vehicle, cab and palette, is by member, so it is theirs in
//! every session whatever seat they take. What is of the session, the view and
//! the last input, is by seat.
//!
//! Alone, or in a match that is no world's, no member is named, and seat 0 is
//! member 1, seat 1 member 2. Alone the other seats are not away, they only
//! hold nothing, so there a seat past the first is empty until it holds
//! something.
//!
//! While anyone is in, a bot drives the truck of each member who is not: the
//! auto-steer, the same that drives for a player, from pickup to drop-off, for
//! a share of the pay. A member who comes back has the truck where it is.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::city::{CELL, SiteId, SiteKind};
use crate::driver::Driver;
use crate::garage::{Garage, Item};
use crate::goods::{Haul, Paid};
use crate::looks::Looks;
use crate::palette::{Family, PaletteName};
use crate::stats::{BotWork, Ranking};
use crate::traffic::Watch;
use crate::truck::{Rig, Skids, Truck, Vehicle};
use crate::{Tuning, World};

/// The seats, and the most members of a world: twice them.
pub const SEATS: usize = 8;
pub const MEMBERS: usize = 2 * SEATS;

/// How many cells from the city's start a new truck may be put.
const START_REACH: i64 = 12;

/// The numbers of a world a few friends share, the `[world]` table of
/// `tuning.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldTuning {
    /// The share of the full pay a bot's delivery makes for its player.
    pub bot_pay: f32,
    /// A bot's next pickup is one of this many nearest that have a load.
    pub bot_sites: u32,
    /// The money the key 7 paid into the bank at a time in v0.4. Nothing reads
    /// it now, `[bank] pay_in` is in its place, but old worlds have it.
    pub gift: u32,
}

/// A member of the world, and their truck.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
    /// Whether they were ever in: until then their truck is not in the city.
    pub seen: bool,
    pub truck: Truck,
    /// The color of their cab.
    pub cab: Family,
    /// The palette on their screen.
    pub palette: PaletteName,
    /// The load on the truck, and the money.
    pub haul: Haul,
    /// The vehicles and parts they bought.
    pub garage: Garage,
    /// The looks they bought and wear.
    pub looks: Looks,
    /// What they paid into the bank.
    pub given: u32,
    /// The site the GPS shows the way to, if any, picked on the delivery board.
    pub target: Option<SiteId>,
    /// Pixels the truck has driven, and the bumps it has had.
    pub distance: f64,
    pub bumps: u32,
    /// The part of those that their bot did while they were away.
    pub by_bot: BotWork,
    /// The last delivery, for the HUD.
    pub paid: Option<Paid>,
    /// The auto-steer, while it drives the truck to the target: `b` turns it
    /// on and off, and any driving button off. A bot's is always on.
    pub autosteer: Option<Driver>,
    /// The car the auto-steer slowed for last step, if any.
    pub waits_for: Option<u32>,
    /// What the truck drove by in the last step, the player's input or the
    /// auto-steer's, for the brake lights.
    pub drove: Input,
    /// How hard the engine pulls, from 0 to 1: the throttle eased, since the
    /// auto-steer flicks it on and off. Only its sound has it.
    pub pull: f32,
    pub skids: Skids,
}

/// What a save keeps of a member.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeptPlayer {
    seen: bool,
    truck: Truck,
    cab: Family,
    palette: PaletteName,
    haul: Haul,
    /// Saves of v0.3 have none.
    #[serde(default = "Garage::before")]
    garage: Garage,
    /// Saves of v0.4 have none.
    #[serde(default)]
    looks: Looks,
    given: u32,
    target: Option<SiteId>,
    distance: f64,
    bumps: u32,
    /// Saves of v0.4 have none: what the bots did by then counts as theirs.
    #[serde(default)]
    by_bot: BotWork,
}

impl Player {
    /// Member `at + 1` before they were ever in, their truck to be parked at
    /// `start`: each with a cab of the next color.
    pub fn new(at: usize, tuning: &Tuning, start: Vec2, target: Option<SiteId>) -> Player {
        Player {
            seen: false,
            truck: Truck::parked_as(Rig::of(tuning.vehicle, false), start, 0.0),
            cab: (0..at % Family::ALL.len()).fold(tuning.cab, |cab, _| cab.next()),
            palette: tuning.palette,
            haul: Haul::default(),
            garage: Garage {
                semi: tuning.vehicle == Vehicle::Semi,
                ..Garage::default()
            },
            looks: Looks::default(),
            given: 0,
            target,
            distance: 0.0,
            bumps: 0,
            by_bot: BotWork::default(),
            paid: None,
            autosteer: None,
            waits_for: None,
            drove: Input::NONE,
            pull: 0.0,
            skids: Skids::default(),
        }
    }

    pub fn keep(&self) -> KeptPlayer {
        KeptPlayer {
            seen: self.seen,
            truck: self.truck,
            cab: self.cab,
            palette: self.palette,
            haul: self.haul,
            garage: self.garage,
            looks: self.looks,
            given: self.given,
            target: self.target,
            distance: self.distance,
            bumps: self.bumps,
            by_bot: self.by_bot,
        }
    }

    /// Takes what a save kept. Who was never in had nothing.
    pub fn take(&mut self, kept: KeptPlayer) {
        self.seen = kept.seen;
        self.truck = kept.truck;
        self.cab = kept.cab;
        self.palette = kept.palette;
        self.haul = kept.haul;
        if kept.seen {
            self.garage = kept.garage;
        }
        self.looks = kept.looks;
        self.given = kept.given;
        self.target = kept.target;
        self.distance = kept.distance;
        self.bumps = kept.bumps;
        self.by_bot = kept.by_bot;
    }
}

/// A seat, which is of the session: no save has it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    /// The member in it, or 0 while no one is.
    pub member: u8,
    /// The top-left of the view, in the city.
    pub camera: Vec2,
    /// The input of the last step, for `newly_pressed`.
    pub prev_input: Input,
    /// The site marked on the delivery board, while it is open.
    pub board: Option<SiteId>,
    /// The row marked in the garage, while it is open.
    pub garage: Option<Item>,
    /// The pickup marked in the bank, while it is open. Of the board, the
    /// garage and the bank one at most is.
    pub bank: Option<SiteId>,
    /// What the stats are sorted by, while they are open. None of the others
    /// is then, nor the map.
    pub stats: Option<Ranking>,
    /// Whether the map of the whole city is open: `8` opens and closes it.
    pub map: bool,
}

impl Seat {
    /// What is open and marked, for the click when it changes.
    pub(crate) fn screens(&self) -> impl PartialEq + use<> {
        (self.board, self.garage, self.bank, self.stats, self.map)
    }

    /// The place in [`World::players`] of the member in it.
    pub fn player(&self) -> Option<usize> {
        usize::from(self.member).checked_sub(1)
    }

    /// Whether the board, the garage or the bank is open, which have Up, Down, `start`
    /// and the digits then.
    pub fn in_menu(&self) -> bool {
        self.board.is_some() || self.garage.is_some() || self.bank.is_some()
    }
}

impl World {
    /// The seat player `at` is in, if they are in.
    pub fn seat_of(&self, at: usize) -> Option<usize> {
        self.seats.iter().position(|seat| seat.player() == Some(at))
    }

    /// The players whose trucks are in the city: all who were ever in.
    pub fn here(&self) -> Vec<usize> {
        (0..self.players.len()).filter(|&at| self.players[at].seen || self.seat_of(at).is_some()).collect()
    }

    /// Where those who are in look, by seat.
    pub fn watches(&self) -> Vec<Watch> {
        (self.seats.iter())
            .filter_map(|seat| {
                Some(Watch {
                    center: self.players[seat.player()?].truck.pos,
                    view: World::view_from(seat.camera),
                })
            })
            .collect()
    }

    /// Puts the members `inputs` name in their seats: first those who left, a
    /// bot at their wheel from here, then those who came.
    pub(crate) fn sit(&mut self, inputs: &[Input]) {
        let members: Vec<u8> = (self.seats.iter().enumerate())
            .map(|(at, seat)| {
                let input = inputs.get(at).copied().unwrap_or(Input::AWAY);
                let own = at as u8 + 1;
                let still = Input { member: 0, ..input } == Input::NONE;
                match (input.away, input.member) {
                    (true, _) => 0,
                    (false, 0) if at == 0 || !still || seat.member == own => own,
                    (false, member) => member,
                }
            })
            .collect();
        for (at, &member) in members.iter().enumerate() {
            if self.seats[at].member != member {
                self.seats[at] = Seat::default();
            }
        }
        for (at, &member) in members.iter().enumerate() {
            if self.seats[at].member != member {
                self.arrive(at, member, inputs.get(at).copied().unwrap_or(Input::NONE));
            }
        }
        for seat in 0..SEATS {
            if let Some(at) = self.seats[seat].player() {
                self.players[at].seen = true;
            }
        }
        for at in self.here() {
            if self.seat_of(at).is_none() {
                self.tend_bot(at);
            }
        }
    }

    /// Member `member` comes in to seat `seat`: a new one's truck is parked by
    /// the city's start, and one who was here before takes the wheel of theirs
    /// from its bot. What they hold on the way in is no press.
    fn arrive(&mut self, seat: usize, member: u8, input: Input) {
        let at = usize::from(member) - 1;
        if !self.players[at].seen {
            self.park_new(at);
        }
        let player = &mut self.players[at];
        player.autosteer = None;
        player.waits_for = None;
        player.drove = Input::NONE;
        self.seats[seat] = Seat {
            member,
            camera: Vec2::ZERO,
            prev_input: input,
            board: None,
            garage: None,
            bank: None,
            stats: None,
            map: false,
        };
        self.seats[seat].camera = self.camera_target(at);
        self.fill_round(seat);
    }

    /// Brings the cars round the one in seat `seat`, who sees the city for the
    /// first time this session.
    pub(crate) fn fill_round(&mut self, seat: usize) {
        let before = self.seats[..seat].iter().filter(|seat| seat.member > 0).count();
        let trucks: Vec<Vec2> = self.here().into_iter().map(|at| self.players[at].truck.pos).collect();
        let watches = self.watches();
        self.traffic.fill(&self.city, &watches, before, &trucks, &self.tuning.traffic, true);
    }

    /// Parks the truck of player `at` on the road nearest the city's start
    /// with room for any rig and no other truck on it.
    pub(crate) fn park_new(&mut self, at: usize) {
        let rig = self.players[at].truck.rig;
        let start = self.city.start;
        let (col, row) = ((start.x / CELL) as i64, (start.y / CELL) as i64);
        let mut cells: Vec<(i64, i64, i64)> = (-START_REACH..=START_REACH)
            .flat_map(|dr| (-START_REACH..=START_REACH).map(move |dc| (dc * dc + dr * dr, row + dr, col + dc)))
            .filter(|&(_, row, col)| self.city.is_road(col, row))
            .collect();
        cells.sort_unstable();
        let others: Vec<Vec2> = (self.here().into_iter()).filter(|&other| other != at).map(|other| self.players[other].truck.pos).collect();
        let free = cells.into_iter().find_map(|(_, row, col)| {
            let pos = vec2((col as f32 + 0.5) * CELL, (row as f32 + 0.5) * CELL);
            if others.iter().any(|&other| (other - pos).length() < 2.0 * CELL) {
                return None;
            }
            ([0.0, std::f32::consts::FRAC_PI_2].into_iter())
                .map(|heading| Truck::parked_as(Rig::Semi, pos, heading))
                .find(|truck| self.has_room(truck))
        });
        self.players[at].truck = match free {
            Some(semi) => Truck::parked_as(rig, semi.pos, semi.heading),
            None => Truck::parked_as(rig, start, 0.0),
        };
        // With no room anywhere it is put at the start, and the cars there go.
        let body = self.players[at].truck.body();
        self.traffic.cars.retain(|car| crate::collide::way_out_of_box(&body, &car.body()).is_none());
    }

    /// Keeps the bot of player `at`, who is away, at the wheel and on its way
    /// to a site it has business at.
    fn tend_bot(&mut self, at: usize) {
        let player = &self.players[at];
        let business = match (player.haul.cargo, player.target) {
            (Some(load), Some(target)) => load.goes_to(target),
            (None, Some(target)) => target.kind == SiteKind::Pickup,
            (_, None) => false,
        };
        if !business {
            let target = match player.haul.cargo {
                Some(load) => self.next_after_pickup(load.from, &load),
                None => self.bot_pickup(at),
            };
            self.players[at].target = target;
        }
        self.players[at].autosteer.get_or_insert_default();
    }

    /// A pickup for the bot of player `at` to go to: one of the nearest with a
    /// load waiting, or of all, at random.
    pub(crate) fn bot_pickup(&mut self, at: usize) -> Option<SiteId> {
        let truck = self.players[at].truck;
        let docks = &self.goods.docks;
        let waiting = docks.iter().any(|dock| dock.load.is_some());
        let mut near: Vec<(u32, SiteId)> = (docks.iter())
            .filter(|dock| dock.load.is_some() || !waiting)
            .filter_map(|dock| Some((self.city.route(truck.pos, truck.forward(), dock.site)?.length(), dock.site)))
            .collect();
        near.sort_by_key(|&(cells, _)| cells);
        near.truncate(self.tuning.world.bot_sites.max(1) as usize);
        if near.is_empty() {
            return None;
        }
        Some(near[self.rng.index(near.len())].1)
    }
}
