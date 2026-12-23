//! The delivery loop, build step 6: each pickup makes goods, one load waiting
//! at a time, of type A, for any drop-off, or B, for one drop-off only, with a
//! rarity roll. A truck that stops in a pickup's yard with its trailer empty
//! takes the load there; one that stops in the yard of a drop-off that takes
//! its load delivers it and is paid `base × L × m_type × (1 + r) × (1 + n)`.
//! `n` is the neglect bonus: it grows while a load waits at its pickup, and
//! stays what it was once a truck has the load.
//!
//! A load waits at its pickup as a crate. A type A crate is plain cardboard,
//! for any drop-off. Each drop-off has a color of the goods colors, RF 1 the
//! first, and shows a small crate of it on its marker; a type B crate is in
//! its drop-off's color, as lines are in Mini Motorways. The truck's stripe is
//! the color of its load.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::bank::LEVELS;
use crate::city::{City, SiteId, SiteKind};
use crate::look::{Freight, Look, grow, shift};
use crate::palette::Family;
use crate::truck::{Truck, Vehicle};
use crate::{Added, Tuning};

/// How the goods come and pay, the `[loads]` table of `tuning.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoadTuning {
    /// Seconds before a pickup has new goods after its load is taken.
    pub restock: f32,
    /// The share of loads that are type B, for one drop-off only.
    pub b_chance: f32,
    /// The rarity roll, `r`, is from 0 up to this.
    pub rarity: f32,
    /// Currency for each cell of road from the pickup to the drop-off.
    pub base: f32,
    /// The pay of each type, `m_type`.
    pub pay_a: f32,
    pub pay_b: f32,
    /// How many times the pay a semi is paid for a load.
    #[serde(default = "added_semi_pay")]
    pub semi_pay: f32,
    /// The neglect bonus, `n`: a load that has waited `neglect_after` seconds
    /// at its pickup gains this much a minute, up to `neglect_max`.
    #[serde(default = "added_neglect_after")]
    pub neglect_after: f32,
    #[serde(default = "added_neglect")]
    pub neglect: f32,
    #[serde(default = "added_neglect_max")]
    pub neglect_max: f32,
    /// How many pixels a second along the road the delivery board reckons its
    /// times by.
    #[serde(default = "added_pace")]
    pub pace: f32,
    /// Slower than this many pixels a second in a yard, a truck loads or
    /// unloads. Set it high and a truck loads as it drives through.
    pub load_speed: f32,
}

/// The numbers of `[loads]` that v0.3's tuning had not: see [`Added`].
#[derive(Deserialize)]
pub(crate) struct AddedLoads {
    semi_pay: f32,
    neglect_after: f32,
    neglect: f32,
    neglect_max: f32,
    pace: f32,
}

fn added_semi_pay() -> f32 {
    Added::read().loads.semi_pay
}

fn added_neglect_after() -> f32 {
    Added::read().loads.neglect_after
}

fn added_neglect() -> f32 {
    Added::read().loads.neglect
}

fn added_neglect_max() -> f32 {
    Added::read().loads.neglect_max
}

fn added_pace() -> f32 {
    Added::read().loads.pace
}

/// A load's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoodsKind {
    /// Goes to any drop-off, for lower pay.
    A,
    /// Goes to one drop-off only, for higher pay.
    B,
}

impl GoodsKind {
    pub fn letter(self) -> char {
        match self {
            GoodsKind::A => 'A',
            GoodsKind::B => 'B',
        }
    }
}

/// A load of goods: where it was made, where it may go, and its rarity.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Load {
    pub id: u32,
    pub kind: GoodsKind,
    /// The pickup it was made at.
    pub from: SiteId,
    /// The one drop-off a type B load goes to; `None` for type A.
    pub to: Option<SiteId>,
    /// The rarity roll, `r`, from 0 up to the tuning's `rarity`.
    pub rarity: f32,
    /// The step it was made on.
    pub made: u32,
    /// The steps it has waited at its pickup, for the neglect bonus. Saves of
    /// v0.3 have none.
    #[serde(default)]
    pub waited: u32,
}

impl Load {
    /// Whether the drop-off `at` takes it.
    pub fn goes_to(&self, at: SiteId) -> bool {
        at.kind == SiteKind::Dropoff && self.to.is_none_or(|to| to == at)
    }

    /// What the HUD calls it: `A TO ANY RF`, `B TO RF 3`.
    pub fn label(&self) -> String {
        match self.to {
            Some(to) => format!("{} TO {}", self.kind.letter(), to.label()),
            None => format!("{} TO ANY RF", self.kind.letter()),
        }
    }
}

/// A pickup's dock: the load waiting there, if any, and the steps until the
/// next one is ready while there is none.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dock {
    pub site: SiteId,
    pub load: Option<Load>,
    pub restock: u32,
    /// How often the bank raised it: `crate::bank`. Saves of v0.4 have none.
    #[serde(default)]
    pub level: u8,
}

/// What a truck did in a yard this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Handled {
    PickedUp(Load),
    Delivered { load: Load, at: SiteId, pay: u32 },
}

/// What one player hauls: the load on their truck, and what they were paid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Haul {
    /// The load on the truck.
    pub cargo: Option<Load>,
    /// The currency the player has, and all they ever earned.
    pub money: u32,
    pub earned: u32,
    pub pickups: u32,
    pub deliveries: u32,
}

/// The goods every truck draws on: the docks of the pickups, and the ids loads
/// are given.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Goods {
    /// One dock for each pickup, in the order of their numbers.
    pub docks: Vec<Dock>,
    /// Steps since the start.
    pub tick: u32,
    pub ids: Ids,
}

/// A delivery, as the HUD shows it for a while after.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paid {
    pub site: SiteId,
    pub pay: u32,
    pub tick: u32,
}

impl Goods {
    /// A dock at each pickup of `city`, each with a load ready.
    pub fn new(city: &City, rng: &mut Rng, tuning: &LoadTuning) -> Goods {
        let mut goods = Goods {
            docks: Vec::new(),
            tick: 0,
            ids: Ids::new(),
        };
        for site in pickups(city) {
            let load = goods.make(city, site, rng, tuning);
            goods.docks.push(Dock {
                site,
                load: Some(load),
                restock: 0,
                level: 0,
            });
        }
        goods
    }

    /// A new load at `site`, its type, drop-off and rarity rolled.
    fn make(&mut self, city: &City, site: SiteId, rng: &mut Rng, tuning: &LoadTuning) -> Load {
        let dropoffs = dropoffs(city);
        let b = !dropoffs.is_empty() && rng.chance(tuning.b_chance);
        let to = b.then(|| dropoffs[rng.index(dropoffs.len())]);
        Load {
            id: self.ids.next_id(),
            kind: if b { GoodsKind::B } else { GoodsKind::A },
            from: site,
            to,
            rarity: rng.f32() * tuning.rarity.max(0.0),
            made: self.tick,
            waited: 0,
        }
    }

    /// The dock of a pickup.
    pub fn dock(&self, site: SiteId) -> Option<&Dock> {
        self.docks.iter().find(|dock| dock.site == site)
    }

    /// The level of the pickup `site`.
    pub fn level(&self, site: SiteId) -> u8 {
        self.dock(site).map_or(0, |dock| dock.level)
    }

    /// What a load pays at `at` with the level of the pickup it is from, as
    /// [`pay`] has it, rounded once.
    pub fn pay(&self, city: &City, load: &Load, at: SiteId, vehicle: Vehicle, tuning: &Tuning) -> Option<u32> {
        let times = tuning.bank.times(self.level(load.from));
        worth(city, load, at, vehicle, &tuning.loads).map(|worth| dollars(worth * times))
    }

    /// A step of the docks: each load there has waited a step more, the steps
    /// count down at each empty one, and a load is made where they run out.
    /// Gives the loads made.
    pub fn restock(&mut self, city: &City, rng: &mut Rng, tuning: &LoadTuning) -> Vec<Load> {
        self.tick += 1;
        let mut made = Vec::new();
        for at in 0..self.docks.len() {
            if let Some(load) = &mut self.docks[at].load {
                load.waited = load.waited.saturating_add(1);
                continue;
            }
            let dock = self.docks[at];
            if dock.restock > 1 {
                self.docks[at].restock -= 1;
                continue;
            }
            let load = self.make(city, dock.site, rng, tuning);
            self.docks[at].load = Some(load);
            made.push(load);
        }
        made
    }

    /// Loads or unloads a truck that is in the yard of `site` and slow enough,
    /// `haul` its player's. A delivery pays `share` of the full pay.
    pub fn handle(&mut self, city: &City, site: SiteId, truck: &Truck, haul: &mut Haul, share: f32, tuning: &Tuning) -> Option<Handled> {
        if truck.speed() >= tuning.loads.load_speed {
            return None;
        }
        match (site.kind, haul.cargo) {
            (SiteKind::Pickup, None) => {
                let at = self.docks.iter().position(|dock| dock.site == site)?;
                let load = self.docks[at].load.take()?;
                self.docks[at].restock = steps(tuning.loads.restock);
                haul.cargo = Some(load);
                haul.pickups += 1;
                Some(Handled::PickedUp(load))
            }
            (SiteKind::Dropoff, Some(load)) => {
                let pay = (self.pay(city, &load, site, truck.rig.vehicle(), tuning)? as f32 * share).round() as u32;
                haul.cargo = None;
                haul.money = haul.money.saturating_add(pay);
                haul.earned = haul.earned.saturating_add(pay);
                haul.deliveries += 1;
                Some(Handled::Delivered { load, at: site, pay })
            }
            _ => None,
        }
    }

    /// Whatever must never be true of the goods, with `carried` the loads on
    /// the trucks, as one sentence.
    pub fn check(&self, city: &City, carried: &[Load]) -> Result<(), String> {
        let pickups = pickups(city);
        let docked: Vec<SiteId> = self.docks.iter().map(|dock| dock.site).collect();
        if docked != pickups {
            return Err(format!(
                "the docks are at {}, not at the city's pickups, {}",
                labels(&docked),
                labels(&pickups)
            ));
        }
        let mut ids = Vec::new();
        for dock in &self.docks {
            if usize::from(dock.level) > LEVELS {
                return Err(format!("{} is at level {}, past the most, {LEVELS}", dock.site.label(), dock.level));
            }
            if let Some(load) = dock.load {
                if load.from != dock.site {
                    return Err(format!("load {} waits at {} but was made at {}", load.id, dock.site.label(), load.from.label()));
                }
                ids.push(load.id);
            }
        }
        for load in self.docks.iter().filter_map(|dock| dock.load).chain(carried.iter().copied()) {
            if city.site(load.from).is_none_or(|site| site.kind != SiteKind::Pickup) {
                return Err(format!("load {} was made at {}, not a pickup of the city", load.id, load.from.label()));
            }
            match (load.kind, load.to) {
                (GoodsKind::A, None) => {}
                (GoodsKind::B, Some(to)) if city.site(to).is_some_and(|site| site.kind == SiteKind::Dropoff) => {}
                (kind, to) => {
                    return Err(format!("load {} of type {} goes to {:?}", load.id, kind.letter(), to.map(SiteId::label)));
                }
            }
            if !(load.rarity.is_finite() && load.rarity >= 0.0) {
                return Err(format!("load {} has a rarity of {}", load.id, load.rarity));
            }
            if load.made.saturating_add(load.waited) > self.tick {
                return Err(format!(
                    "load {} was made on step {} and waited {}, past step {}",
                    load.id, load.made, load.waited, self.tick
                ));
            }
            if load.id >= self.ids.count() {
                return Err(format!("load {} has an id not given out yet, {} were", load.id, self.ids.count()));
            }
        }
        for (at, load) in carried.iter().enumerate() {
            if ids.contains(&load.id) {
                return Err(format!("load {} is on a truck and at a dock at once", load.id));
            }
            if carried[..at].iter().any(|other| other.id == load.id) {
                return Err(format!("load {} is on two trucks", load.id));
            }
        }
        ids.sort_unstable();
        if ids.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(format!("two docks hold the same load: {ids:?}"));
        }
        Ok(())
    }
}

/// What a load pays at the drop-off `at`, or `None` if `at` does not take it
/// or no road joins the two: `base × L × m_type × m_vehicle × (1 + r) × (1 + n)`,
/// rounded, for one who drives `vehicle`. [`Goods::pay`] has the level of the
/// load's pickup in it too, which is what a player is paid.
pub fn pay(city: &City, load: &Load, at: SiteId, vehicle: Vehicle, tuning: &LoadTuning) -> Option<u32> {
    worth(city, load, at, vehicle, tuning).map(dollars)
}

/// Whole dollars.
fn dollars(worth: f32) -> u32 {
    worth.round().max(0.0) as u32
}

/// [`pay`] before it is rounded.
fn worth(city: &City, load: &Load, at: SiteId, vehicle: Vehicle, tuning: &LoadTuning) -> Option<f32> {
    if !load.goes_to(at) {
        return None;
    }
    let cells = city.route_length(load.from, at)?;
    let kind = match load.kind {
        GoodsKind::A => tuning.pay_a,
        GoodsKind::B => tuning.pay_b,
    };
    let hauled = match vehicle {
        Vehicle::Truck => 1.0,
        Vehicle::Semi => tuning.semi_pay,
    };
    Some(tuning.base * cells as f32 * kind * hauled * (1.0 + load.rarity) * (1.0 + neglect(load, tuning)))
}

/// The neglect bonus of a load, `n`: nothing for the first `neglect_after`
/// seconds it waits, then `neglect` a minute, up to `neglect_max`.
pub fn neglect(load: &Load, tuning: &LoadTuning) -> f32 {
    let minutes = (load.waited as f32 * DT - tuning.neglect_after).max(0.0) / 60.0;
    (minutes * tuning.neglect).clamp(0.0, tuning.neglect_max.max(0.0))
}

/// The city's pickups and its drop-offs, each by number.
pub fn pickups(city: &City) -> Vec<SiteId> {
    city.site_ids().into_iter().filter(|id| id.kind == SiteKind::Pickup).collect()
}

pub fn dropoffs(city: &City) -> Vec<SiteId> {
    city.site_ids().into_iter().filter(|id| id.kind == SiteKind::Dropoff).collect()
}

/// Of `sites`, the one the fewest cells of road from `from`, the first of
/// those on a tie.
pub fn nearest(city: &City, from: SiteId, sites: &[SiteId]) -> Option<SiteId> {
    let lengths = sites.iter().filter_map(|&to| city.route_length(from, to).map(|cells| (cells, to)));
    lengths.min_by_key(|&(cells, _)| cells).map(|(_, to)| to)
}

/// Seconds as whole steps.
pub fn steps(seconds: f32) -> u32 {
    (seconds.max(0.0) / DT).round() as u32
}

fn labels(ids: &[SiteId]) -> String {
    let labels: Vec<String> = ids.iter().map(|id| id.label()).collect();
    labels.join(", ")
}

/// The color of a drop-off: the goods color of its number.
pub fn dropoff_color(look: &Look, site: SiteId) -> Color {
    look.goods[(site.number.max(1) as usize - 1) % look.goods.len()]
}

/// The color a load is drawn in: its drop-off's for type B, cardboard, the
/// sand family's face, for type A.
pub fn load_color(look: &Look, load: &Load) -> Color {
    match load.to {
        Some(to) => dropoff_color(look, to),
        None => look.palette.tones(Family::Sand).face,
    }
}

/// The trailer a semi carries a load in, by the pickup it came from, the same
/// for every load of that pickup.
pub fn freight(load: &Load) -> Freight {
    Freight::ALL[(load.from.number.max(1) as usize - 1) % Freight::ALL.len()]
}

/// Size of a crate waiting in a yard, and of a drop-off's own on its marker,
/// in pixels a side.
pub const CRATE: f32 = 30.0;
pub const BADGE: f32 = 22.0;

impl Look<'_> {
    /// A crate of goods on the ground, `side` pixels a side, its middle on
    /// `pos`, tagged `kind:id`.
    pub fn load_crate(&self, d: &mut DrawList, pos: Vec2, side: f32, color: Color, (kind, id): (&'static str, u32)) {
        let p = self.palette;
        let whole = Rect::centered(pos, side, side);
        let round = side / 6.0;
        d.round_rect(shift(whole, vec2(-4.0, 5.0)), round, p.shadow).tag(kind, id);
        d.round_rect(whole, round, p.ink).tag(kind, id);
        let inner = grow(whole, -3.0);
        d.round_rect(inner, round - 2.0, color).tag(kind, id);
        for slat in [-1.0, 1.0] {
            let at = Rect::new(inner.x + 3.0, pos.y + slat * side / 5.0 - 1.0, inner.w - 6.0, 2.0);
            d.round_rect(at, 0.0, p.shadow).tag(kind, id);
        }
    }

    /// The flag of a level the bank bought, its pole's foot on `foot`, tagged
    /// `flag:id`.
    pub fn flag(&self, d: &mut DrawList, foot: Vec2, id: u32) {
        let p = self.palette;
        let top = foot - vec2(0.0, 18.0);
        d.stroke(&[foot, foot + vec2(-5.0, 5.0)], 2.0, p.shadow).tag("flag", id);
        d.stroke(&[foot, top], 2.0, p.ink).tag("flag", id);
        let cloth = [top, top + vec2(10.0, 4.5), top + vec2(0.0, 9.0)];
        d.polygon(&cloth, p.pickup).tag("flag", id);
    }
}

/// The crates waiting at the pickups, and each drop-off's own crate on its
/// marker, in `view`. A drop-off's is tagged `rf_badge:number`.
pub fn draw(d: &mut DrawList, look: &Look, city: &City, goods: &Goods, view: Rect) {
    for site in &city.sites {
        if !grow(site.yard, 60.0).overlaps(view) {
            continue;
        }
        let center = site.yard.center();
        match site.kind {
            SiteKind::Dropoff => {
                let color = dropoff_color(look, site.id());
                look.load_crate(d, center, BADGE, color, ("rf_badge", site.number));
            }
            SiteKind::Pickup => {
                // A flag a level, in the yard's top-left corner.
                for level in 0..goods.level(site.id()) {
                    let foot = site.yard.pos() + vec2(12.0 + f32::from(level) * 14.0, 26.0);
                    look.flag(d, foot, site.number);
                }
                if let Some(load) = goods.dock(site.id()).and_then(|dock| dock.load) {
                    look.load_crate(d, center, CRATE, load_color(look, &load), ("load", load.id));
                }
            }
        }
    }
}
