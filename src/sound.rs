//! What the game sounds like. A [`Cue`] plays once, by an [`Event::Heard`]: a
//! bump, a load, money, a menu's click. A voice lasts for as long as the state
//! says so: the engines, tires that slide, and the horns.
//!
//! Each player hears from their own truck: the others' are quieter the
//! farther they are, and to the side they are on. Money and menus are heard
//! by the one whose they are.
//!
//! The sounds are `assets/sounds.toml`, all made from numbers, and how they
//! follow the trucks is here and not in `tuning.toml`: a shared world keeps
//! the tuning it was made with, and would keep its first mix for good.

use engine::prelude::*;
use serde::Serialize;

use crate::city::CELL;
use crate::truck::Vehicle;
use crate::{Event, HORN, World};

/// How far a sound carries, in pixels: a screen's width.
pub const CARRIES: f32 = 1280.0;
/// The share of the top speed each gear goes up to. The speeds a truck holds,
/// round a corner, behind a car and at cruise, are well inside one, or the
/// engine would flutter between two.
const GEARS: [f32; 4] = [0.2, 0.4, 0.66, 1.0];
/// How fast [`crate::players::Player::pull`] follows the throttle, a second.
pub const PULL_RATE: f32 = 4.0;
/// The level of another's engine and tires, and of their horn, beside the
/// player's own.
pub const OTHERS: f32 = 0.6;
pub const OTHERS_HORN: f32 = 0.8;
/// How many times as high the semi's horn is.
pub const SEMI_HORN: f32 = 0.62;
/// A hit as hard as this, in pixels a second, is a crash.
pub const CRASH_SPEED: f32 = 150.0;

/// A sound that plays once, by its name in `assets/sounds.toml`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cue {
    Bump,
    Crash,
    /// A load goes on a truck.
    Load,
    /// A delivery is paid.
    Cash,
    /// Something is bought.
    Buy,
    /// Money goes into the bank.
    Coins,
    /// A menu opens, moves or closes.
    Tick,
    /// What was asked cannot be.
    Refused,
}

impl Cue {
    pub const ALL: [Cue; 8] = [Cue::Bump, Cue::Crash, Cue::Load, Cue::Cash, Cue::Buy, Cue::Coins, Cue::Tick, Cue::Refused];

    pub fn name(self) -> &'static str {
        match self {
            Cue::Bump => "bump",
            Cue::Crash => "crash",
            Cue::Load => "load",
            Cue::Cash => "cash",
            Cue::Buy => "buy",
            Cue::Coins => "coins",
            Cue::Tick => "tick",
            Cue::Refused => "refused",
        }
    }

    /// Heard in seat `seat` alone.
    pub(crate) fn to(self, seat: usize) -> Event {
        Event::Heard {
            cue: self,
            to: Some(seat as u8),
            at: None,
        }
    }

    /// Heard by all who are near `pos`.
    pub(crate) fn near(self, pos: Vec2) -> Event {
        let cell = |along: f32| (along / CELL).floor() as i32;
        Event::Heard {
            cue: self,
            to: None,
            at: Some((cell(pos.x), cell(pos.y))),
        }
    }

    /// Heard by everyone.
    pub(crate) fn all(self) -> Event {
        Event::Heard { cue: self, to: None, at: None }
    }
}

impl World {
    /// The engine of player `at`: its sound, its level and its pitch, by the
    /// speed in its gear and how hard it pulls.
    pub fn engine_sound(&self, at: usize) -> (&'static str, f32, f32) {
        let player = &self.players[at];
        let rig = player.truck.rig;
        // Against the rig as sold, so a better engine sings a little higher.
        let share = player.truck.speed() / self.tuning.driving(rig).max_speed.max(1.0);
        let top = GEARS.into_iter().find(|&top| share < top).unwrap_or(1.0);
        let level = 0.35 + 0.35 * share.min(1.0) + 0.3 * player.pull;
        let pitch = 0.7 + 0.9 * share.min(1.2) / top + 0.1 * player.pull;
        let sound = match rig.vehicle() {
            Vehicle::Truck => "engine",
            Vehicle::Semi => "diesel",
        };
        (sound, level, pitch)
    }

    /// How loud the tires of player `at` squeal: 0 when they do not.
    pub fn skid_level(&self, at: usize) -> f32 {
        let player = &self.players[at];
        if !player.skids.on {
            return 0.0;
        }
        let truck = &player.truck;
        let locked = player.drove.a || truck.spin != 0.0;
        let sideways = if locked { truck.slide().max(truck.speed()) } else { truck.slide() };
        (0.25 + (sideways - self.tuning.driving(truck.rig).skid_speed) / 200.0).clamp(0.25, 1.0)
    }

    /// The sounds that last, as seat `seat` hears them.
    pub(crate) fn name_voices(&self, seat: usize, voices: &mut Voices) {
        let Some(me) = self.seats[seat].player() else {
            return;
        };
        let here = self.here();
        let of = |at: usize, others: f32| if at == me { 1.0 } else { others };
        // Every engine, those out of hearing too: the engine tells the voices
        // of one sound apart by their order.
        for &at in &here {
            let pos = self.players[at].truck.pos;
            let (sound, level, pitch) = self.engine_sound(at);
            voices.play(sound).level(level * of(at, OTHERS)).pitch(pitch).at(pos.x, pos.y);
        }
        for &at in &here {
            let level = self.skid_level(at);
            if level > 0.0 {
                let pos = self.players[at].truck.pos;
                voices.play("skid").level(level * of(at, OTHERS)).at(pos.x, pos.y);
            }
        }
        for seat in &self.seats {
            if let Some(at) = seat.player()
                && seat.prev_input.held(HORN)
            {
                let truck = &self.players[at].truck;
                let pitch = if truck.rig.vehicle() == Vehicle::Semi { SEMI_HORN } else { 1.0 };
                voices.play("horn").level(of(at, OTHERS_HORN)).pitch(pitch).at(truck.pos.x, truck.pos.y);
            }
        }
    }
}
