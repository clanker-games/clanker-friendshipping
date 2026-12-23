//! The stats: who earned the most, who gave the most to the bank, and who
//! drove the furthest. The key 0 opens them, and in a world of several goes
//! from one to the next and closes them; one alone sees their own.
//!
//! What a member's bot did while they were away is counted apart, in
//! [`BotWork`], or the one who joined first would lead whoever plays. The
//! auto-steer of a player who is in counts as theirs.
//!
//! They are not a menu: the arrows still drive, and the digits do what they do.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::World;
use crate::look::Look;
use crate::panel::Panel;
use crate::players::Player;

/// Pixels in a mile: 200 cells. Only a name for a length, so it is not in
/// `tuning.toml`, which a shared world would keep.
pub const MILE: f64 = 16_000.0;

/// The width of the panel in a world of several, in glyphs. The arrows drive
/// while it is open and a full world has sixteen rows, so it is at the left and
/// narrow, clear of the truck in the middle.
const WIDTH: usize = 27;
/// One alone's columns, in glyphs from the left, and their panel's width.
const ALONE: [(usize, &str); 5] = [(3, "WHO"), (12, " EARNED"), (20, "  MILES"), (28, "  LOADS"), (36, "  BUMPS")];
const ALONE_WIDTH: usize = 43;

/// What the stats are sorted by, in the order the key 0 goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ranking {
    Earned,
    Gave,
    Miles,
}

impl Ranking {
    pub fn next(self) -> Option<Ranking> {
        match self {
            Ranking::Earned => Some(Ranking::Gave),
            Ranking::Gave => Some(Ranking::Miles),
            Ranking::Miles => None,
        }
    }

    /// What is ranked, and what stands beside it.
    fn columns(self) -> [(usize, &'static str); 3] {
        let (most, beside) = match self {
            Ranking::Earned => (" EARNED", "   +BOT"),
            Ranking::Gave => ("   GAVE", " EARNED"),
            Ranking::Miles => ("  MILES", "  LOADS"),
        };
        [(3, "WHO"), (12, most), (20, beside)]
    }

    fn title(self) -> &'static str {
        match self {
            Ranking::Earned => "MOST EARNED - 0 FOR BANK",
            Ranking::Gave => "MOST TO BANK - 0 FOR MILES",
            Ranking::Miles => "MOST MILES - 0 CLOSES",
        }
    }
}

/// The part of a member's counts that their bot did while they were away. The
/// counts have it in them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BotWork {
    pub distance: f64,
    pub earned: u32,
    pub deliveries: u32,
    pub bumps: u32,
}

impl Player {
    /// What they earned, delivered and drove themself, without their bot.
    pub fn own_earned(&self) -> u32 {
        self.haul.earned.saturating_sub(self.by_bot.earned)
    }

    pub fn own_loads(&self) -> u32 {
        self.haul.deliveries.saturating_sub(self.by_bot.deliveries)
    }

    pub fn own_distance(&self) -> f64 {
        (self.distance - self.by_bot.distance).max(0.0)
    }
}

impl World {
    /// Everyone who was ever in, the most of `by` first, and on a tie the
    /// lower member.
    pub fn stats_order(&self, by: Ranking) -> Vec<usize> {
        let mut order = self.here();
        // A stable sort keeps the members' order on a tie.
        order.sort_by(|&a, &b| {
            let (a, b) = (&self.players[a], &self.players[b]);
            match by {
                Ranking::Earned => b.own_earned().cmp(&a.own_earned()),
                Ranking::Gave => b.given.cmp(&a.given),
                Ranking::Miles => b.own_distance().total_cmp(&a.own_distance()),
            }
        });
        order
    }

    /// What `pressed` does to the stats of seat `seat`, once the other screens
    /// have had their keys: 0 closes those, and one of those opened closes
    /// the stats.
    pub(crate) fn press_stats(&mut self, seat: usize, pressed: &Input) {
        let shared = self.is_shared();
        let seat = &mut self.seats[seat];
        if pressed.digit(0) {
            seat.stats = match seat.stats {
                None => Some(Ranking::Earned),
                Some(by) if shared => by.next(),
                Some(_) => None,
            };
            (seat.board, seat.garage, seat.bank, seat.map) = (None, None, None, false);
        } else if seat.in_menu() || seat.map {
            seat.stats = None;
        }
    }

    /// The stats by `by`, with player `at`'s own row marked, at the
    /// left. Their commands are tagged `stats`, as [`Panel`] says.
    pub(crate) fn draw_stats(&self, by: Ranking, at: usize, look: &Look, d: &mut DrawList) {
        let who = |at: usize| format!("TRUCK {}", at + 1);
        let earned = |player: &Player| format!("{:>7}", format!("${}", short(player.own_earned())));
        let driven = |player: &Player| format!("{:>7}", miles(player.own_distance()));
        let loads = |player: &Player| format!("{:>7}", player.own_loads());
        if !self.is_shared() {
            let player = &self.players[at];
            let row = vec![who(at), earned(player), driven(player), loads(player), format!("{:>7}", player.bumps)];
            let panel = Panel {
                tag: "stats",
                left: true,
                title: "YOUR STATS - 0 CLOSES",
                columns: &ALONE,
                width: ALONE_WIDTH,
                rows: &[row],
                mark: 0,
            };
            return panel.draw(look, d);
        }
        let order = self.stats_order(by);
        let rows: Vec<Vec<String>> = (order.iter())
            .map(|&at| {
                let player = &self.players[at];
                let (most, beside) = match by {
                    Ranking::Earned => (earned(player), format!("{:>7}", format!("+{}", short(player.by_bot.earned)))),
                    Ranking::Gave => (format!("{:>7}", format!("${}", short(player.given))), earned(player)),
                    Ranking::Miles => (driven(player), loads(player)),
                };
                vec![who(at), most, beside]
            })
            .collect();
        let panel = Panel {
            tag: "stats",
            left: true,
            title: by.title(),
            columns: &by.columns(),
            width: WIDTH,
            rows: &rows,
            mark: order.iter().position(|&other| other == at).unwrap_or(0),
        };
        panel.draw(look, d);
    }
}

/// A number of dollars in six glyphs at most: `999999`, `1.2M`, `4294M`.
pub fn short(number: u32) -> String {
    match number {
        0..1_000_000 => number.to_string(),
        1_000_000..100_000_000 => format!("{}.{}M", number / 1_000_000, number / 100_000 % 10),
        _ => format!("{}M", number / 1_000_000),
    }
}

/// Pixels as miles, in six glyphs at most up to 999,999 of them.
pub fn miles(pixels: f64) -> String {
    let miles = pixels / MILE;
    if miles < 9999.95 { format!("{miles:.1}") } else { format!("{miles:.0}") }
}
