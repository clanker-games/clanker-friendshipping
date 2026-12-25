//! FriendShipping IO. So far it is build step 7 of `docs/design.md`, the
//! delivery loop and its board: one truck drives through a city read from `assets/city.map`,
//! whose buildings stop it, a camera follows it, a minimap shows the whole
//! city, and a GPS line shows the way along the road to a site. The pickups
//! make goods; the truck takes a load from one and is paid at a drop-off that
//! takes it, and the GPS turns to the next site of the loop by itself. Cars
//! drive round the truck on the right-hand side of the road, each to places of
//! its own, and give way to it.
//!
//! Up is the throttle, Down the brake and then reverse, Left and Right steer,
//! `a` is the handbrake, `b` turns the auto-steer on and off, `start` opens
//! the delivery board, where the GPS's target is picked, the digit keys 1 to 4 pick the palette, 5 changes the
//! vehicle, the small truck or the semi, 6 the cab's color, 7 opens the
//! bank, 8 opens the map of the whole city, 9 the
//! garage, and 0 the stats. H is the horn.
//!
//! Up to eight play one world at once, of sixteen friends it may have, in a
//! rollback match: `docs/worlds-plan.md`.
//!
//! - [`palette`]: the four palettes, which `tuning.toml` holds.
//! - [`look`]: how a block, a building, a tree, a car, a truck and a semi are
//!   drawn in each style.
//! - [`truck`]: how a truck drives, its one step from an `Input`, its rig, and
//!   its skid marks.
//! - [`collide`]: a turned box against a solid rectangle.
//! - [`sound`]: what is heard, and by whom.
//! - [`stats`]: who earned, gave and drove the most.
//! - [`city`]: the city from its map: blocks, buildings, parks, sites, roads
//!   and their lines, its districts, what is solid, and each site's distance
//!   field.
//! - [`minimap`]: the city small, round the truck and whole.
//! - [`route`]: the way along the road to a site, its length, and the GPS line.
//! - [`driver`]: the auto-steer, which turns a route into the buttons a player
//!   presses.
//! - [`goods`]: the loads the pickups make, loading, unloading and the pay.
//! - [`board`]: the delivery board, the loads or drop-offs to drive to next.
//! - [`garage`]: the vehicles and parts a player buys, and what they do.
//! - [`panel`]: how the board and the garage are drawn.
//! - [`traffic`]: the cars that drive round the city, in their lanes.
//! - [`players`]: who plays, by member and by seat, and the bots of those who
//!   are away.
//! - [`view`]: what a player sees: the city round their truck, and the HUD.
//! - [`street`]: the street screen of step 1, the reference for the look.

pub mod bank;
pub mod board;
pub mod city;
pub mod collide;
pub mod driver;
pub mod garage;
pub mod goods;
pub mod look;
pub mod looks;
pub mod menu;
pub mod minimap;
pub mod palette;
pub mod panel;
pub mod players;
pub mod route;
pub mod sound;
pub mod stats;
pub mod street;
pub mod traffic;
pub mod truck;
pub mod view;

use std::f32::consts::{PI, TAU};

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use bank::{BankTuning, Built};
use city::{CELL, City, SiteId, SiteKind};
use driver::DriverTuning;
use garage::{GarageTuning, Item, Part};
use goods::{Goods, GoodsKind, Handled, Load, LoadTuning, Paid};
use look::{SemiColors, Style};
use looks::LooksTuning;
use palette::{Family, PaletteName, Palettes};
use players::{KeptPlayer, MEMBERS, Player, SEATS, Seat, WorldTuning};
use route::Route;
use sound::Cue;
use traffic::{Rolling, Traffic, TrafficTuning};
use truck::{MAX_SKIDS, Rig, Truck, TruckTuning, Vehicle};

/// The canvas, the size of the window, as flat vector art wants (A105).
pub const CANVAS_SIZE: (u32, u32) = (1280, 720);

/// The largest frame a window draws (A108): on a screen of 1920×1080 every
/// length is drawn at 1.5 times its size, so an edge is as sharp there as on
/// the canvas. `tests/draw_time.rs` has what a frame of that size takes.
pub const WINDOW_DRAW_MAX: (u32, u32) = (1920, 1080);

/// The horn, held.
pub const HORN: Act = Act::of(World::ACTIONS, "horn");

/// How far past a truck's box a step looks for solids: more than a step's
/// move and a push out of a wall.
const NEAR: f32 = city::CELL;

/// The numbers a person tunes while watching.
///
/// `tuning.toml` is the only place the values live. It is embedded here as the
/// default, `play` watches it on disk, and `sim` replaces or overrides it per run.
///
/// A shared world keeps the tuning it was made with for good, and each session
/// of it reads that. So a field newer than v0.3, the first release with such
/// worlds, has a default, [`Added`], and none is taken away or renamed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    /// The style, the palette, the vehicle and its cab the game starts with.
    pub style: Style,
    pub palette: PaletteName,
    pub vehicle: Vehicle,
    pub cab: Family,
    /// The goods and route colors, the same in every palette.
    pub goods: [Color; 6],
    /// The lights at the back of a truck that brakes.
    pub brake_light: Color,
    /// Skid marks on the ground.
    pub skid: Color,
    /// How each rig drives: the small truck, the semi, and the semi's tractor
    /// alone.
    pub truck: TruckTuning,
    pub semi: TruckTuning,
    pub bobtail: TruckTuning,
    pub semi_colors: SemiColors,
    pub driver: DriverTuning,
    pub loads: LoadTuning,
    #[serde(default = "added_garage")]
    pub garage: GarageTuning,
    #[serde(default = "added_looks")]
    pub looks: LooksTuning,
    #[serde(default = "added_bank")]
    pub bank: BankTuning,
    pub traffic: TrafficTuning,
    pub world: WorldTuning,
    pub camera: CameraTuning,
    pub palettes: Palettes,
}

/// What the tuning has that v0.3's had not, as `tuning.toml` gives it, for a
/// shared world made before it. No field here has a default of its own, or
/// a `tuning.toml` without it would be read for its own default.
#[derive(Deserialize)]
pub(crate) struct Added {
    pub(crate) loads: goods::AddedLoads,
    garage: GarageTuning,
    looks: LooksTuning,
    bank: BankTuning,
}

impl Added {
    /// Panics if `tuning.toml` lacks one of them, as [`Tuning::default`] does.
    pub(crate) fn read() -> Added {
        match parse_tuning(include_str!("../tuning.toml")) {
            Ok(added) => added,
            Err(error) => panic!("tuning.toml: {error}"),
        }
    }
}

fn added_garage() -> GarageTuning {
    Added::read().garage
}

fn added_looks() -> LooksTuning {
    Added::read().looks
}

fn added_bank() -> BankTuning {
    Added::read().bank
}

/// How the view follows the truck, the `[camera]` table of `tuning.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraTuning {
    /// Seconds of the truck's velocity the view looks ahead by, so more of the
    /// way it goes is on screen.
    pub look_ahead: f32,
    /// How fast the view catches up, as a share of the way per second.
    pub follow: f32,
}

impl Tuning {
    /// How `rig` drives new; [`World::driving`] is with what its player bought.
    pub fn driving(&self, rig: Rig) -> &TruckTuning {
        match rig {
            Rig::Truck => &self.truck,
            Rig::Semi => &self.semi,
            Rig::Bobtail => &self.bobtail,
        }
    }
}

impl Default for Tuning {
    /// The embedded `tuning.toml`. Panics if that file is not a complete tuning,
    /// which any test that makes a world would catch.
    fn default() -> Self {
        match parse_tuning(include_str!("../tuning.toml")) {
            Ok(tuning) => tuning,
            Err(error) => panic!("tuning.toml: {error}"),
        }
    }
}

/// A fact the game emits during a step. `member` is whose truck it is.
///
/// As JSON: `{"type":"bumped","member":1,"speed":180.5}`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// The truck hit a building, a pond or the city's edge at this many pixels a
    /// second.
    Bumped { member: u8, speed: f32 },
    /// The truck held a turn on the throttle too long at this many pixels a
    /// second, and spins out.
    SpunOut { member: u8, speed: f32 },
    PaletteChanged { member: u8, palette: PaletteName },
    /// The player drives this vehicle now.
    VehicleChanged { member: u8, vehicle: Vehicle },
    /// The player's cab is in this family's color now.
    CabChanged { member: u8, cab: Family },
    /// The player put on a look that is theirs, or took it off.
    LookChanged { member: u8, item: Item, on: bool },
    /// The GPS shows the way to this site now, or to none.
    TargetChanged { member: u8, target: Option<SiteId> },
    /// The auto-steer took the wheel, or gave it back.
    AutoSteer { member: u8, on: bool },
    /// A pickup has a new load ready.
    GoodsReady { site: SiteId, load: u32, kind: GoodsKind },
    /// The truck took a load at a pickup.
    PickedUp { member: u8, site: SiteId, load: u32, kind: GoodsKind, to: Option<SiteId> },
    /// The truck delivered a load at a drop-off and was paid.
    Delivered { member: u8, site: SiteId, load: u32, pay: u32, money: u32 },
    /// The player bought this for `price`, and has `money` left.
    Bought { member: u8, item: Item, price: u32, money: u32 },
    /// The player paid into the bank, which now has this much.
    Gave { member: u8, money: u32, bank: u32 },
    /// The player bought the pickup this level with `price` of the bank's
    /// money, and `bank` is left.
    Upgraded { member: u8, site: SiteId, level: u8, price: u32, bank: u32 },
    /// A sound that plays once: in seat `to` alone, for all who are near the
    /// cell `at`, or for everyone. It has a whole cell and no speed: a frame
    /// stepped again after a late input gives an event that differs at all
    /// once more, and its sound would play twice.
    Heard { cue: Cue, to: Option<u8>, at: Option<(i32, i32)> },
}

/// The whole state of the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub rng: Rng,
    pub tuning: Tuning,
    /// The city, which a state holds as its map.
    pub city: City,
    /// The style on screen.
    pub style: Style,
    /// The members, member 1 first, each with their truck.
    pub players: Vec<Player>,
    pub seats: [Seat; SEATS],
    /// The loads at the pickups.
    pub goods: Goods,
    /// The money everyone paid into the bank.
    pub bank: u32,
    /// The last thing the bank bought this session, which no save has.
    pub built: Option<Built>,
    /// The cars round those who are in.
    pub traffic: Traffic,
}

/// What a save keeps: not the cars, nor who is in which seat.
#[derive(Serialize, Deserialize)]
struct Kept {
    players: Vec<KeptPlayer>,
    goods: Goods,
    bank: u32,
    /// Which city it was made in, by [`City::print`]. Saves of v0.3 have none.
    #[serde(default)]
    city: u32,
}

impl World {
    /// A world in a city other than the game's: for a test on a map of its own.
    /// Until its first step says who is in, member 1 is, in seat 0, their
    /// truck parked at the city's start facing east, the GPS on its first
    /// pickup.
    pub fn in_city(seed: u64, tuning: Tuning, city: City) -> World {
        let mut world = World::empty(seed, tuning, city);
        world.open();
        world
    }

    /// A world no one was ever in.
    fn empty(seed: u64, tuning: Tuning, city: City) -> World {
        let mut rng = Rng::new(seed);
        let goods = Goods::new(&city, &mut rng, &tuning.loads);
        let target = city.site_ids().first().copied();
        World {
            players: (0..MEMBERS).map(|at| Player::new(at, &tuning, city.start, target)).collect(),
            seats: Default::default(),
            goods,
            bank: 0,
            built: None,
            traffic: Traffic::new(seed),
            rng,
            style: tuning.style,
            city,
            tuning,
        }
    }

    /// Puts member 1 in seat 0 and the cars round them.
    fn open(&mut self) {
        self.seats[0].member = 1;
        self.seats[0].camera = self.camera_target(0);
        self.fill_round(0);
    }

    /// The farthest the view's top-left may go, so it never shows past the city.
    pub fn camera_reach(&self) -> Vec2 {
        let (width, height) = Self::CANVAS_SIZE;
        let world = self.city.world;
        vec2((world.w - width as f32).max(0.0), (world.h - height as f32).max(0.0))
    }

    /// Where the view of player `at` wants to be: their truck in the middle, a
    /// little ahead of it, and never past the city's edge.
    pub fn camera_target(&self, at: usize) -> Vec2 {
        let (width, height) = Self::CANVAS_SIZE;
        let half = vec2(width as f32 / 2.0, height as f32 / 2.0);
        let truck = &self.players[at].truck;
        let ahead = truck.pos + truck.velocity * self.tuning.camera.look_ahead;
        self.clamp_camera(ahead - half)
    }

    /// A view's top-left held inside the city.
    fn clamp_camera(&self, at: Vec2) -> Vec2 {
        let reach = self.camera_reach();
        vec2(at.x.clamp(0.0, reach.x), at.y.clamp(0.0, reach.y))
    }

    /// What the canvas shows of the city with its top-left at `camera`.
    pub fn view_from(camera: Vec2) -> Rect {
        let (width, height) = Self::CANVAS_SIZE;
        Rect::new(camera.x, camera.y, width as f32, height as f32)
    }

    /// The solids a step of `truck` may meet.
    pub fn solids_near(&self, truck: &Truck) -> Vec<Rect> {
        self.city.solids_near(look::grow(truck.body().bounds(), NEAR))
    }

    /// The way from the truck of player `at` to their GPS's target, if it has
    /// one and the truck is on the road or near it.
    pub fn route(&self, at: usize) -> Option<Route> {
        let player = &self.players[at];
        self.city.route(player.truck.pos, player.truck.forward(), player.target?)
    }

    /// What the auto-steer drives by: the route as a line along the
    /// right-hand lanes.
    pub fn lane_line(&self, route: Option<&Route>) -> Option<Vec<Vec2>> {
        route.map(|route| traffic::route_line(&self.city, &route.cells))
    }

    /// How far the auto-steer looks ahead for cars: as far as it takes to
    /// stop from its cruise, and a cell more.
    fn look_ahead(&self, at: usize) -> f32 {
        let (driver, brake) = (self.driver(at), self.driving(at).brake);
        driver.cruise.powi(2) / (2.0 * brake * driver.braking) + city::CELL
    }

    /// How far ahead of the nose of player `at`'s truck `line`, and the way straight ahead of
    /// it, are clear of cars, and the car there: straight ahead for as far as
    /// it takes to stop, for when it turns round off the line.
    pub fn clear_ahead(&self, at: usize, line: &[Vec2]) -> (f32, Option<u32>) {
        let truck = &self.players[at].truck;
        let (front, width) = (truck.half().x, truck.half().y + 2.0);
        let on_line = self.traffic.clear_along(line, truck.pos, front, width, self.look_ahead(at));
        let speed = truck.along().max(0.0);
        let brake = self.driving(at).brake;
        let stop = speed * speed / (2.0 * brake * self.tuning.driver.braking) + self.tuning.driver.follow_gap + 16.0;
        let ray = [truck.pos, truck.pos + truck.forward() * (front + stop)];
        let straight = self.traffic.clear_along(&ray, truck.pos, front, width, stop);
        if straight.0 < on_line.0 { straight } else { on_line }
    }

    /// Points of the way the truck of player `at` will go next, ahead of its nose: along the
    /// auto-steer's `line` while it drives, and a second of the truck's
    /// velocity. Cars on it drive on out of it.
    pub fn truck_way(&self, at: usize, line: Option<&[Vec2]>) -> Vec<Vec2> {
        let truck = &self.players[at].truck;
        let mut way = match line {
            Some(line) => {
                let done = traffic::along_path(line, truck.pos);
                traffic::points_along(line, done + truck.half().x, self.look_ahead(at))
            }
            None => Vec::new(),
        };
        if truck.speed() > 20.0 {
            let nose = truck.pos + truck.velocity.normalized() * truck.half().x;
            way.extend(traffic::points_along(&[nose, nose + truck.velocity], 0.0, truck.speed()));
        }
        way
    }

    /// The site whose yard the middle of player `at`'s truck is in, if any.
    pub fn in_yard(&self, at: usize) -> Option<&city::Site> {
        let pos = self.players[at].truck.pos;
        self.city.sites.iter().find(|site| site.yard.contains(pos))
    }

    /// Loads or unloads the truck of player `at` in the yard it stands in, and
    /// turns the GPS to the next site of the loop: from a pickup to the load's
    /// drop-off, or the nearest that takes it; from a drop-off to the nearest
    /// pickup with a load waiting, or the nearest of all. A bot has a share of
    /// the pay, and picks its own next pickup.
    fn handle_goods(&mut self, at: usize, events: &mut Vec<Event>) {
        let Some(site) = self.in_yard(at).map(city::Site::id) else {
            return;
        };
        if site.kind == SiteKind::Pickup && !self.trailer_fits(at) {
            return;
        }
        let bot = self.seat_of(at).is_none();
        let share = if bot { self.tuning.world.bot_pay } else { 1.0 };
        let member = at as u8 + 1;
        let player = &mut self.players[at];
        let handled = self.goods.handle(&self.city, site, &player.truck, &mut player.haul, share, &self.tuning);
        let next = match handled {
            None => return,
            Some(Handled::PickedUp(load)) => {
                self.fit_rig(at);
                events.push(Event::PickedUp {
                    member,
                    site,
                    load: load.id,
                    kind: load.kind,
                    to: load.to,
                });
                events.push(Cue::Load.near(self.players[at].truck.pos));
                self.next_after_pickup(site, &load)
            }
            Some(Handled::Delivered { load, at: to, pay }) => {
                player.paid = Some(Paid {
                    site: to,
                    pay,
                    tick: self.goods.tick,
                });
                if bot {
                    player.by_bot.earned = player.by_bot.earned.saturating_add(pay);
                    player.by_bot.deliveries += 1;
                }
                let money = player.haul.money;
                self.fit_rig(at);
                events.push(Event::Delivered {
                    member,
                    site: to,
                    load: load.id,
                    pay,
                    money,
                });
                events.extend(self.seat_of(at).map(|seat| Cue::Cash.to(seat)));
                if bot { self.bot_pickup(at) } else { self.next_after_delivery(to) }
            }
        };
        if next.is_some() && next != self.players[at].target {
            self.players[at].target = next;
            events.push(Event::TargetChanged { member, target: next });
        }
    }

    /// Whether `truck` has room where it is: no solid or car in its box.
    pub fn has_room(&self, truck: &Truck) -> bool {
        let near = look::grow(truck.body().bounds(), NEAR);
        !truck.inside_any_of(&self.city.solids_near(near), &self.traffic.boxes_near(near))
    }

    /// Whether the trailer of player `at`'s semi has room behind its tractor,
    /// for a load: a rig other than the bobtail always has.
    pub fn trailer_fits(&self, at: usize) -> bool {
        let truck = &self.players[at].truck;
        truck.rig != Rig::Bobtail || self.has_room(&truck.rigged(Rig::Semi))
    }

    /// Puts the truck of player `at` in the rig its vehicle is with its load or
    /// without: a semi takes a trailer on behind its tractor with a load, and
    /// leaves it with the load.
    pub fn fit_rig(&mut self, at: usize) {
        let player = &mut self.players[at];
        let rig = Rig::of(player.truck.rig.vehicle(), player.haul.cargo.is_some());
        if rig != player.truck.rig {
            player.truck = player.truck.rigged(rig);
            player.skids.on = false;
        }
    }

    /// The truck of player `at` as it would stand here in `vehicle`, with the
    /// load it has.
    pub fn in_vehicle(&self, at: usize, vehicle: Vehicle) -> Truck {
        let player = &self.players[at];
        player.truck.rigged(Rig::of(vehicle, player.haul.cargo.is_some()))
    }

    /// Changes the vehicle of player `at`, if their truck is slower than it
    /// loads at and the new one has room where it stands, its nose where the
    /// old one's was. Says whether it changed.
    pub fn switch_vehicle(&mut self, at: usize, vehicle: Vehicle) -> bool {
        let truck = &self.players[at].truck;
        if vehicle == truck.rig.vehicle() || truck.speed() >= self.tuning.loads.load_speed {
            return false;
        }
        let truck = self.in_vehicle(at, vehicle);
        if !self.has_room(&truck) {
            return false;
        }
        let player = &mut self.players[at];
        player.truck = Truck {
            velocity: Vec2::ZERO,
            ..truck
        };
        player.skids.on = false;
        true
    }

    /// Where the GPS goes after `load` is taken at `site`: its drop-off, or
    /// the nearest that takes it.
    pub fn next_after_pickup(&self, site: SiteId, load: &goods::Load) -> Option<SiteId> {
        load.to.or_else(|| goods::nearest(&self.city, site, &goods::dropoffs(&self.city)))
    }

    /// Where the GPS goes after a delivery at `at`: the nearest pickup with
    /// a load waiting, or the nearest of all.
    pub fn next_after_delivery(&self, at: SiteId) -> Option<SiteId> {
        let waiting: Vec<SiteId> = (self.goods.docks.iter())
            .filter(|dock| dock.load.is_some())
            .map(|dock| dock.site)
            .collect();
        goods::nearest(&self.city, at, &waiting).or_else(|| goods::nearest(&self.city, at, &goods::pickups(&self.city)))
    }

    /// What player `at`, in seat `seat`, presses this step, but for driving.
    fn press(&mut self, seat: usize, at: usize, input: &Input, events: &mut Vec<Event>) {
        let member = at as u8 + 1;
        let pressed = input.newly_pressed(&self.seats[seat].prev_input);
        // While the board, the garage or the bank is open its rows have the
        // digits, and Up and Down. The key of one closes the others.
        let was_open = self.seats[seat].in_menu();
        let screens = self.seats[seat].screens();
        if pressed.digit(7) || (self.seats[seat].bank.is_some() && !pressed.digit(9)) {
            self.press_bank(seat, at, &pressed, events);
        } else if self.seats[seat].garage.is_some() || pressed.digit(9) {
            self.press_garage(seat, at, &pressed, events);
        } else {
            self.press_board(seat, at, &pressed, events);
        }
        if !was_open {
            self.press_looks(seat, at, &pressed, events);
        }
        let menu = was_open || self.seats[seat].in_menu();
        if pressed.digit(8) {
            self.seats[seat].map = !self.seats[seat].map;
        }
        self.press_stats(seat, &pressed);
        if self.seats[seat].screens() != screens {
            events.push(Cue::Tick.to(seat));
        }
        let player = &mut self.players[at];
        let takes_wheel = (!menu && (pressed.up || pressed.down)) || pressed.left || pressed.right || pressed.a;
        if pressed.b || (player.autosteer.is_some() && takes_wheel) {
            player.autosteer = if player.autosteer.is_some() { None } else { Some(Default::default()) };
            events.push(Event::AutoSteer {
                member,
                on: player.autosteer.is_some(),
            });
        }
    }

    /// The digit keys of player `at` that change how their game looks: the
    /// palette, the vehicle and the cab. The key 5 of one with no semi opens
    /// the garage at it.
    fn press_looks(&mut self, seat: usize, at: usize, pressed: &Input, events: &mut Vec<Event>) {
        let member = at as u8 + 1;
        for (digit, palette) in (1..).zip(PaletteName::ALL) {
            if pressed.digit(digit) && palette != self.players[at].palette {
                self.players[at].palette = palette;
                events.push(Event::PaletteChanged { member, palette });
            }
        }
        if pressed.digit(5) {
            let vehicle = self.players[at].truck.rig.vehicle().other();
            if !self.players[at].garage.owns(vehicle) {
                self.open_garage(seat, Item::Vehicle(vehicle));
            } else if self.switch_vehicle(at, vehicle) {
                events.push(Event::VehicleChanged { member, vehicle });
            } else {
                events.push(Cue::Refused.to(seat));
            }
        }
        if pressed.digit(6) {
            self.next_cab(at, events);
        }
    }

    /// What player `at` drives by, of the `input` of their seat: while the
    /// board, the garage or the bank is open Up and Down move its mark and not the truck.
    fn wheel(&self, at: usize, input: Input) -> Input {
        let open = self.seat_of(at).is_some_and(|seat| self.seats[seat].in_menu());
        Input {
            up: input.up && !open,
            down: input.down && !open,
            ..input
        }
    }

    /// A step of the truck of player `at`, by `input` or, while it has the
    /// wheel, by the auto-steer along `line`.
    fn drive(&mut self, at: usize, input: &Input, line: Option<&[Vec2]>, events: &mut Vec<Event>) {
        let mut truck = self.players[at].truck;
        let bot = self.seat_of(at).is_none();
        let tuning = &self.driving(at);
        let mut waits_for = None;
        let mut autosteer = self.players[at].autosteer;
        let drove = match &mut autosteer {
            Some(driver) => {
                let (clear, car) = line.map_or((f32::INFINITY, None), |line| self.clear_ahead(at, line));
                waits_for = car;
                driver.input(&truck, line, clear, &self.driver(at), tuning)
            }
            None => *input,
        };
        let solids = self.solids_near(&truck);
        let cars = self.traffic.boxes_near(look::grow(truck.body().bounds(), NEAR));
        let (from, spun) = (truck.pos, truck.spin != 0.0);
        let hit = truck::drive_among(&mut truck, &drove, tuning, &solids, &cars);
        let player = &mut self.players[at];
        if let Some(speed) = hit.filter(|&speed| speed >= tuning.bump_speed) {
            player.bumps += 1;
            player.by_bot.bumps += u32::from(bot);
            events.push(Event::Bumped { member: at as u8 + 1, speed });
            let cue = if speed >= sound::CRASH_SPEED { Cue::Crash } else { Cue::Bump };
            events.push(cue.near(truck.pos));
        }
        if truck.spin != 0.0 && !spun {
            events.push(Event::SpunOut {
                member: at as u8 + 1,
                speed: truck.speed(),
            });
        }
        player.skids.mark(&truck, drove.a, tuning);
        let moved = f64::from((truck.pos - from).length());
        player.distance += moved;
        if bot {
            player.by_bot.distance += moved;
        }
        player.truck = truck;
        player.autosteer = autosteer;
        player.waits_for = waits_for;
        player.drove = drove;
        // Backing up is the brake held at a stop.
        let pulls = drove.up || (drove.down && truck.along() <= truck::STILL);
        let toward = if pulls { 1.0 } else { 0.0 } - player.pull;
        player.pull = (player.pull + toward.clamp(-sound::PULL_RATE * DT, sound::PULL_RATE * DT)).clamp(0.0, 1.0);
    }
}

impl Game for World {
    const NAME: &'static str = "friendshipping";
    const TITLE: &'static str = "FriendShipping IO";
    const ICON: Option<&'static [u8]> = Some(include_bytes!("../icon.png"));

    const CANVAS_SIZE: (u32, u32) = CANVAS_SIZE;
    /// The digit keys pick the palette, so `b` is free for the auto-steer.
    const KEYS: bool = true;
    const ACTIONS: &'static [Action] = &[Action::new("horn", "Horn").key(Bind::H).pad(Bind::PadNorth)];
    const HEARING: f32 = sound::CARRIES;
    /// The window fills a screen that is not a whole multiple of the canvas
    /// (A107), and draws the frame at its own size up to [`WINDOW_DRAW_MAX`].
    const FILL_WINDOW: bool = true;
    const WINDOW_DRAW_MAX: (u32, u32) = WINDOW_DRAW_MAX;
    const PLAYERS: u32 = SEATS as u32;
    const NETCODE: Netcode = Netcode::Rollback;
    const JOIN_RUNNING: Joining = Joining::Friends;
    const SHARED_WORLDS: u32 = 3;
    const SAVE_ANYWHERE: bool = true;
    /// The menu is a delivery slip, with the map and the stats as its pages:
    /// `menu.rs`.
    const MENU: MenuLook = menu::LOOK;
    const PAGES: &'static [MenuPage] = menu::PAGES;

    /// Every file in `assets/`, by its path from that folder, embedded with
    /// `include_bytes!`. A test fails on a file there that this list leaves out.
    /// The game draws the city from code; the palette is only the colors the
    /// map has on `cargo sim assets`'s sheet.
    const ASSETS: &'static [AssetFile<'static>] = &[
        AssetFile {
            name: "palette.txt",
            bytes: include_bytes!("../assets/palette.txt"),
        },
        AssetFile {
            name: "city.map",
            bytes: include_bytes!("../assets/city.map"),
        },
        AssetFile {
            name: "sounds.toml",
            bytes: include_bytes!("../assets/sounds.toml"),
        },
    ];

    type Tuning = Tuning;
    type Event = Event;
    type Frame = DrawList;

    fn new(seed: u64, tuning: Tuning) -> Self {
        World::in_city(seed, tuning, City::load())
    }

    /// Seat 0 alone.
    fn step(&mut self, input: &Input, events: &mut Vec<Event>) {
        self.step_players(&[*input], events);
    }

    /// Everyone presses, then the cars drive, then the trucks among them, and
    /// then the trucks load and unload, each in the order of the members.
    /// Trucks pass through each other.
    fn step_players(&mut self, inputs: &[Input], events: &mut Vec<Event>) {
        self.sit(inputs);
        let input_of = |seat: usize| inputs.get(seat).copied().unwrap_or(Input::NONE);
        for seat in 0..SEATS {
            if let Some(at) = self.seats[seat].player() {
                self.press(seat, at, &input_of(seat), events);
            }
        }
        let here = self.here();
        let lines: Vec<Option<Vec<Vec2>>> = (here.iter())
            .map(|&at| self.players[at].autosteer.and_then(|_| self.lane_line(self.route(at).as_ref())))
            .collect();
        let trucks: Vec<Rolling> = (here.iter().zip(&lines))
            .map(|(&at, line)| {
                let Player { truck, waits_for, .. } = &self.players[at];
                Rolling {
                    body: truck.body(),
                    velocity: truck.velocity,
                    way: self.truck_way(at, line.as_deref()),
                    waits_for: *waits_for,
                }
            })
            .collect();
        let watches = self.watches();
        self.traffic.step(&self.city, &trucks, &watches, &self.tuning.traffic);
        for (&at, line) in here.iter().zip(&lines) {
            let input = self.seat_of(at).map_or(Input::NONE, input_of);
            self.drive(at, &self.wheel(at, input), line.as_deref(), events);
        }
        for load in self.goods.restock(&self.city, &mut self.rng, &self.tuning.loads) {
            events.push(Event::GoodsReady {
                site: load.from,
                load: load.id,
                kind: load.kind,
            });
        }
        for &at in &here {
            self.handle_goods(at, events);
        }
        let follow = (self.tuning.camera.follow * DT).min(1.0);
        for seat in 0..SEATS {
            let Some(at) = self.seats[seat].player() else {
                continue;
            };
            let camera = self.seats[seat].camera;
            let target = self.camera_target(at);
            self.seats[seat].camera = self.clamp_camera(camera + (target - camera) * follow);
            self.seats[seat].prev_input = input_of(seat);
        }
    }

    /// Seat 0's view.
    fn draw(&self, d: &mut DrawList) {
        self.draw_seat(0, d);
    }

    fn draw_seat(&self, seat: u32, d: &mut DrawList) {
        self.draw_player(seat as usize, d);
    }

    fn draw_menu(&self, seat: u32, menu: &MenuView, d: &mut DrawList) {
        menu::draw(self, seat as usize, menu, d);
    }

    fn open_page(&mut self, seat: u32, page: &str) {
        menu::open(self, seat as usize, page);
    }

    fn step_page(&mut self, seat: u32, page: &str, input: &Input, prev: &Input) -> PageStep {
        menu::step(self, seat as usize, page, &input.newly_pressed(prev))
    }

    /// A start the new tuning changes is applied at once to those who are in,
    /// so an edit to `style` in `tuning.toml` shows; one it leaves alone keeps
    /// what the keys chose, so an edit to a color does not change the palette on
    /// screen. A new vehicle waits, as the key's does, for the truck to be slow
    /// and have room.
    fn set_tuning(&mut self, tuning: Tuning) {
        let was = std::mem::replace(&mut self.tuning, tuning);
        if self.tuning.style != was.style {
            self.style = self.tuning.style;
        }
        let players: Vec<usize> = self.seats.iter().filter_map(Seat::player).collect();
        for at in players {
            if self.tuning.palette != was.palette {
                self.players[at].palette = self.tuning.palette;
            }
            if self.tuning.cab != was.cab {
                self.players[at].cab = self.tuning.cab;
                self.players[at].looks.paint = None;
            }
            if self.tuning.vehicle != was.vehicle {
                let vehicle = self.tuning.vehicle;
                self.players[at].garage.semi |= vehicle == Vehicle::Semi;
                self.switch_vehicle(at, vehicle);
            }
        }
    }

    fn sound(event: &Event) -> Option<&'static str> {
        Self::sound_seat(event, 0)
    }

    fn sound_seat(event: &Event, seat: u32) -> Option<&'static str> {
        match *event {
            Event::Heard { cue, to, .. } if to.is_none_or(|to| u32::from(to) == seat) => Some(cue.name()),
            _ => None,
        }
    }

    fn sound_at(event: &Event) -> Option<(f32, f32)> {
        let Event::Heard { at: Some((col, row)), .. } = *event else {
            return None;
        };
        Some(((col as f32 + 0.5) * CELL, (row as f32 + 0.5) * CELL))
    }

    /// Each player hears from their own truck.
    fn ear(&self, seat: u32) -> Option<(f32, f32)> {
        let truck = &self.players[self.seats.get(seat as usize)?.player()?].truck;
        Some((truck.pos.x, truck.pos.y))
    }

    fn voices(&self, seat: u32, voices: &mut Voices) {
        if (seat as usize) < SEATS {
            self.name_voices(seat as usize, voices);
        }
    }

    fn saves(event: &Event) -> bool {
        matches!(event, Event::Delivered { .. } | Event::Bought { .. } | Event::Upgraded { .. })
    }

    /// Everything but the cars and who is in which seat.
    fn save(&self) -> Option<Save> {
        Some(Save::of(&Kept {
            players: self.players.iter().map(Player::keep).collect(),
            goods: self.goods.clone(),
            bank: self.bank,
            city: self.city.print(),
        }))
    }

    fn load(seed: u64, tuning: Tuning, save: &Save) -> Result<Self, String> {
        let kept: Kept = save.read()?;
        if kept.players.len() != MEMBERS {
            return Err(format!("the save has {} members, not {MEMBERS}", kept.players.len()));
        }
        let mut world = World::empty(seed, tuning, City::load());
        world.goods = kept.goods;
        world.bank = kept.bank;
        for (player, kept) in world.players.iter_mut().zip(kept.players) {
            player.take(kept);
        }
        // A city whose map has changed may have built over a truck, or put it
        // where no road is near.
        let moved = kept.city != world.city.print();
        for at in 0..MEMBERS {
            let truck = world.players[at].truck;
            let (col, row) = ((truck.pos.x / CELL).floor() as i64, (truck.pos.y / CELL).floor() as i64);
            let lost = moved && !world.city.is_road(col, row);
            if world.players[at].seen && (lost || !world.has_room(&truck)) {
                world.park_new(at);
            }
        }
        world.open();
        world.check_invariants()?;
        Ok(world)
    }

    fn summary(&self) -> Option<String> {
        let loads: u32 = self.players.iter().map(|player| player.haul.deliveries).sum();
        let earned = self.players.iter().fold(0_u32, |sum, player| sum.saturating_add(player.haul.earned));
        let plural = if loads == 1 { "" } else { "s" };
        Some(format!("{loads} load{plural}, ${earned}"))
    }

    fn check_invariants(&self) -> Result<(), String> {
        let here = self.here();
        for &at in &here {
            self.check_truck(at)?;
        }
        for (at, seat) in self.seats.iter().enumerate().filter(|(_, seat)| seat.member > 0) {
            if usize::from(seat.member) > self.players.len() || self.seats[..at].iter().any(|other| other.member == seat.member) {
                return Err(format!("seat {at} is member {}'s, who is no one or in two seats", seat.member));
            }
            let reach = self.camera_reach();
            let camera = seat.camera;
            if !(0.0..=reach.x).contains(&camera.x) || !(0.0..=reach.y).contains(&camera.y) {
                return Err(format!(
                    "the camera is at ({}, {}), outside (0, 0) to ({}, {})",
                    camera.x, camera.y, reach.x, reach.y
                ));
            }
        }
        let carried: Vec<Load> = self.players.iter().filter_map(|player| player.haul.cargo).collect();
        self.goods.check(&self.city, &carried)?;
        let bodies: Vec<_> = here.iter().map(|&at| self.players[at].truck.body()).collect();
        self.traffic.check(&self.city, &bodies)
    }

    /// Of anyone who is in: top speed, a slide, a bump, a pickup's yard, a
    /// drop-off's, the GPS's target's, the first load taken, the first
    /// delivered, and the first part bought. Of a bot, its first delivery.
    fn goals(&self, goals: &mut Goals) {
        for at in self.here() {
            let player = &self.players[at];
            if self.seat_of(at).is_none() {
                goals.reach("bot_delivery", player.haul.deliveries > 0);
                continue;
            }
            let truck = &player.truck;
            let tuning = self.driving(at);
            goals.reach("top_speed", truck.speed() > tuning.max_speed * 0.95);
            goals.reach("slide", truck.slide() > tuning.skid_speed);
            goals.reach("spin", truck.spin != 0.0);
            goals.reach("bump", player.bumps > 0);
            let yard = self.in_yard(at).map(|site| site.kind);
            goals.reach("pickup_yard", yard == Some(SiteKind::Pickup));
            goals.reach("dropoff_yard", yard == Some(SiteKind::Dropoff));
            let site = self.in_yard(at).map(city::Site::id);
            goals.reach("target_yard", site.is_some() && site == player.target);
            goals.reach("first_pickup", player.haul.pickups > 0);
            goals.reach("first_delivery", player.haul.deliveries > 0);
            goals.reach("first_part", player.garage.engine + player.garage.tires + player.garage.brakes > 0);
            goals.reach("first_upgrade", self.goods.docks.iter().any(|dock| dock.level > 0));
            goals.reach("first_look", player.looks.paints | player.looks.stripes | player.looks.trims != 0);
        }
    }
}

impl World {
    /// Whatever must never be true of the truck of player `at`, as one
    /// sentence.
    fn check_truck(&self, at: usize) -> Result<(), String> {
        let player = &self.players[at];
        let truck = &player.truck;
        let member = at + 1;
        if !(truck.pos.x.is_finite() && truck.pos.y.is_finite()) {
            return Err(format!("the truck of member {member} is at {:?}", truck.pos));
        }
        if !(truck.velocity.x.is_finite() && truck.velocity.y.is_finite()) {
            return Err(format!("the velocity of member {member}'s truck is {:?}", truck.velocity));
        }
        if !(0.0..=1.0).contains(&player.pull) {
            return Err(format!("the engine of member {member} pulls {}, outside 0 to 1", player.pull));
        }
        if !(-PI..=PI).contains(&truck.heading) {
            return Err(format!("the truck of member {member} faces {} radians, outside -pi to pi", truck.heading));
        }
        if !(truck.spin.abs() <= TAU && truck.turning.abs() <= self.driving(at).spin_after + DT) {
            return Err(format!(
                "the truck of member {member} has {} radians to spin after {} seconds of turning",
                truck.spin, truck.turning
            ));
        }
        let body = truck.body();
        if let Some(solid) = (self.solids_near(truck).into_iter()).find(|&solid| collide::way_out(&body, solid).is_some()) {
            return Err(format!(
                "the truck of member {member} at ({}, {}) facing {} is inside the solid {solid:?}",
                truck.pos.x, truck.pos.y, truck.heading
            ));
        }
        let most = self.driving(at).max_speed;
        if truck.speed() > most * 1.001 {
            return Err(format!("the truck of member {member} goes {} pixels a second, past the most, {most}", truck.speed()));
        }
        let rig = Rig::of(truck.rig.vehicle(), player.haul.cargo.is_some());
        if truck.rig != rig {
            return Err(format!("the truck of member {member} is a {:?} where its load makes it a {rig:?}", truck.rig));
        }
        if !player.garage.owns(truck.rig.vehicle()) {
            return Err(format!("member {member} drives a {:?} that is not theirs", truck.rig));
        }
        let levels = [Part::Engine, Part::Tires, Part::Brakes].map(|part| player.garage.level(part));
        if levels.iter().any(|&level| usize::from(level) > garage::LEVELS) {
            return Err(format!("the parts of member {member} are of levels {levels:?}, past the most, {}", garage::LEVELS));
        }
        if let Err(error) = player.looks.check() {
            return Err(format!("member {member} {error}"));
        }
        if let Some(target) = player.target
            && self.city.site(target).is_none()
        {
            return Err(format!("the GPS's target, {}, is not a site of the city", target.label()));
        }
        if player.skids.marks.len() > MAX_SKIDS {
            return Err(format!("{} skid marks, past the most, {MAX_SKIDS}", player.skids.marks.len()));
        }
        Ok(())
    }
}
