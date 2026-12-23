//! The bank: what everyone pays into it, [`World::bank`], buys levels for the
//! city's pickups. A level is everyone's, and for good: every load made there
//! pays more, whoever delivers it.
//!
//! The key 7 opens and closes it over the bottom of the screen. Up, Down or a
//! digit mark a pickup, and `start` buys its next level with the bank's money,
//! or pays some of the player's own in while the bank has too little. Any
//! member may buy: there is no vote. For [`PAUSE`] after a level is bought
//! `start` does nothing here, so that two who press at once buy one level and
//! not two.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::city::{SiteId, SiteKind};
use crate::goods;
use crate::look::Look;
use crate::panel::Panel;
use crate::sound::Cue;
use crate::{Event, World};

/// The levels of a pickup.
pub const LEVELS: usize = 3;

/// Seconds after a level is bought in which nothing more is, nor paid in.
pub const PAUSE: f32 = 1.0;

/// Seconds the HUD says who bought a level.
pub const BUILT_SHOWN: f32 = 6.0;

/// The columns, in glyphs from the left, and the panel's width.
const COLUMNS: [(usize, &str); 6] = [(2, "PICKUP"), (9, "WHERE"), (22, "LEVEL"), (30, "LOADS PAY"), (41, "NEXT"), (48, "PRICE")];
const WIDTH: usize = 74;

/// What the bank sells, the `[bank]` table of `tuning.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BankTuning {
    /// What each level of a pickup costs, the first first.
    pub level: [u32; LEVELS],
    /// The share a level adds to the pay of every load from there.
    pub better: f32,
    /// Money a player pays in at a time.
    pub pay_in: u32,
}

impl BankTuning {
    /// What the next level costs at `level`, or `None` at the last.
    pub fn price(&self, level: u8) -> Option<u32> {
        self.level.get(usize::from(level)).copied()
    }

    /// How many times its pay a load pays from a pickup at `level`.
    pub fn times(&self, level: u8) -> f32 {
        1.0 + f32::from(level) * self.better
    }
}

/// The last level the bank bought this session, for the line that says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Built {
    pub member: u8,
    pub site: SiteId,
    /// The level it came to.
    pub level: u8,
    /// The step it was bought on, of [`goods::Goods::tick`].
    pub tick: u32,
}

impl World {
    /// Whether a level was bought less than `seconds` ago, and which.
    pub fn built_since(&self, seconds: f32) -> Option<Built> {
        self.built.filter(|built| self.goods.tick.saturating_sub(built.tick) < goods::steps(seconds))
    }

    /// What `pressed` does to the bank of player `at`, in seat `seat`.
    pub(crate) fn press_bank(&mut self, seat: usize, at: usize, pressed: &Input, events: &mut Vec<Event>) {
        let sites: Vec<SiteId> = self.goods.docks.iter().map(|dock| dock.site).collect();
        let Some(marked) = self.seats[seat].bank else {
            let target = self.players[at].target.filter(|target| target.kind == SiteKind::Pickup && sites.contains(target));
            if let Some(site) = target.or(sites.first().copied()) {
                let seat = &mut self.seats[seat];
                (seat.board, seat.garage, seat.bank) = (None, None, Some(site));
            }
            return;
        };
        if pressed.digit(7) {
            self.seats[seat].bank = None;
            return;
        }
        if pressed.start {
            self.pay_or_upgrade(seat, at, marked, events);
            return;
        }
        let rows = sites.len();
        let mark = sites.iter().position(|&site| site == marked).unwrap_or(0);
        let to = match (pressed.up, pressed.down) {
            (true, false) => (mark + rows - 1) % rows,
            (false, true) => (mark + 1) % rows,
            _ => (0..rows.min(6)).find(|row| pressed.digit(row + 1)).unwrap_or(mark),
        };
        self.seats[seat].bank = Some(sites[to]);
    }

    /// Buys the next level of the pickup `site` with the bank's money, or pays
    /// in some of player `at`'s, in seat `seat`, while it has too little.
    fn pay_or_upgrade(&mut self, seat: usize, at: usize, site: SiteId, events: &mut Vec<Event>) {
        let member = at as u8 + 1;
        let level = self.goods.level(site);
        let Some(price) = self.tuning.bank.price(level) else {
            events.push(Cue::Refused.to(seat));
            return;
        };
        if self.built_since(PAUSE).is_some() {
            return;
        }
        if self.bank < price {
            let player = &mut self.players[at];
            let money = player.haul.money.min(self.tuning.bank.pay_in);
            if money > 0 {
                player.haul.money -= money;
                player.given = player.given.saturating_add(money);
                self.bank = self.bank.saturating_add(money);
                events.push(Event::Gave { member, money, bank: self.bank });
                events.push(Cue::Coins.to(seat));
            } else {
                events.push(Cue::Refused.to(seat));
            }
            return;
        }
        let Some(dock) = self.goods.docks.iter_mut().find(|dock| dock.site == site) else {
            return;
        };
        self.bank -= price;
        dock.level += 1;
        let level = dock.level;
        let tick = self.goods.tick;
        self.built = Some(Built { member, site, level, tick });
        events.push(Event::Upgraded {
            member,
            site,
            level,
            price,
            bank: self.bank,
        });
        events.push(Cue::Buy.all());
    }

    /// The bank of player `at`, with `marked` marked, over the bottom of the
    /// screen. Its commands are tagged `bank`, as [`Panel`] says.
    pub(crate) fn draw_bank_panel(&self, marked: SiteId, at: usize, look: &Look, d: &mut DrawList) {
        let tuning = &self.tuning.bank;
        let title = format!(
            "BANK ${} - YOU HAVE ${} - ENTER PAYS ${} OR BUYS - 7 CLOSES",
            self.bank, self.players[at].haul.money, tuning.pay_in
        );
        let rows: Vec<Vec<String>> = (self.goods.docks.iter())
            .map(|dock| {
                let yard = self.city.site(dock.site).map(|site| site.yard.center());
                let place = yard.and_then(|yard| self.city.district(yard)).map_or("CITY", |district| district.name);
                let price = tuning.price(dock.level);
                vec![
                    dock.site.label(),
                    place.to_string(),
                    format!("{} OF {LEVELS}", dock.level),
                    more(tuning.times(dock.level)),
                    price.map_or("-".to_string(), |_| more(tuning.times(dock.level + 1))),
                    match price {
                        None => "FULL".to_string(),
                        Some(price) if self.bank < price => format!("${price} NEEDS ${} MORE", price - self.bank),
                        Some(price) => format!("${price} - ENTER BUYS"),
                    },
                ]
            })
            .collect();
        let panel = Panel {
            tag: "bank",
            left: false,
            title: &title,
            columns: &COLUMNS,
            width: WIDTH,
            rows: &rows,
            mark: self.goods.docks.iter().position(|dock| dock.site == marked).unwrap_or(0),
        };
        panel.draw(look, d);
    }

    /// The line that says player `at` who bought a level for everyone.
    pub fn built_note(&self, at: usize) -> Option<String> {
        let built = self.built_since(BUILT_SHOWN)?;
        let who = if usize::from(built.member) == at + 1 { "YOU".to_string() } else { self.name(usize::from(built.member) - 1) };
        let pay = more(self.tuning.bank.times(built.level));
        Some(format!("{who} UPGRADED {} - LOADS PAY {pay}", built.site.label()))
    }
}

/// How much more `times` is: `+15%`.
pub(crate) fn more(times: f32) -> String {
    format!("+{}%", ((times - 1.0) * 100.0).round() as i32)
}
