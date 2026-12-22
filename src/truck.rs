//! A truck that drives: throttle, brake and reverse, steer, grip, a handbrake,
//! and a whole box that solid rectangles stop. [`drive`] is the one function
//! that moves a truck a step from an `Input`, so a player, the auto-steer and a
//! bot will all drive by the same rules. The engine's kart toy is the model it
//! started from. A turn held on the throttle at speed loses its grip after a
//! while, a drift, and then spins the truck out, once round.
//!
//! A player drives one of two vehicles, each rigid, one box: the truck, cab
//! and trailer of 60 by 22, or the semi of the owner's sprite sheet, 112 by 28
//! with its trailer and 43 by 24 without, the bobtail. Which of the three a
//! truck is, its [`Rig`], gives its box and its table of `tuning.toml`. A
//! trailer that bends at the hitch is a later step.

use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::collide::{TurnedBox, way_out, way_out_of_box};
use crate::look::{BOBTAIL_LENGTH, BOBTAIL_WIDTH, SEMI_LENGTH, SEMI_WIDTH, TRUCK_LENGTH, TRUCK_WIDTH};

/// Half the small truck's length and width.
pub const HALF: Vec2 = vec2(TRUCK_LENGTH / 2.0, TRUCK_WIDTH / 2.0);

/// Half the semi's length and width with its trailer, and without it.
pub const SEMI_HALF: Vec2 = vec2(SEMI_LENGTH / 2.0, SEMI_WIDTH / 2.0);
pub const BOBTAIL_HALF: Vec2 = vec2(BOBTAIL_LENGTH / 2.0, BOBTAIL_WIDTH / 2.0);

/// What a player drives, the `vehicle` that `tuning.toml` starts with and the
/// key 5 changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Vehicle {
    /// Cab and trailer of 60 by 22.
    #[default]
    Truck,
    /// A tractor that takes a trailer for a load and drops it with the load.
    Semi,
}

impl Vehicle {
    pub fn other(self) -> Vehicle {
        match self {
            Vehicle::Truck => Vehicle::Semi,
            Vehicle::Semi => Vehicle::Truck,
        }
    }
}

/// Which box a truck is and which table of `tuning.toml` drives it: the
/// small truck, the semi with its trailer, or the semi's tractor alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rig {
    #[default]
    Truck,
    Semi,
    Bobtail,
}

impl Rig {
    /// The rig of `vehicle`, with a load on it or without.
    pub fn of(vehicle: Vehicle, loaded: bool) -> Rig {
        match (vehicle, loaded) {
            (Vehicle::Truck, _) => Rig::Truck,
            (Vehicle::Semi, true) => Rig::Semi,
            (Vehicle::Semi, false) => Rig::Bobtail,
        }
    }

    pub fn vehicle(self) -> Vehicle {
        match self {
            Rig::Truck => Vehicle::Truck,
            Rig::Semi | Rig::Bobtail => Vehicle::Semi,
        }
    }

    /// Half its length and width.
    pub fn half(self) -> Vec2 {
        match self {
            Rig::Truck => HALF,
            Rig::Semi => SEMI_HALF,
            Rig::Bobtail => BOBTAIL_HALF,
        }
    }

    /// Its rear wheels, from its middle: how far back, and how far out to
    /// either side. Skid marks are drawn from them.
    pub fn rear_wheels(self) -> Vec2 {
        match self {
            Rig::Truck => REAR_WHEELS,
            // The trailer's three axles, and the tractor's two.
            Rig::Semi => vec2(-45.0, 13.0),
            Rig::Bobtail => vec2(-14.0, 12.0),
        }
    }
}

/// How far past a solid's edge a truck is put when it is pushed out, so that it
/// no longer touches it after the sums are rounded.
pub const SKIN: f32 = 0.01;

/// How many times a step pushes a truck out of every solid before it gives up
/// and puts the truck back where it was.
pub const PASSES: usize = 4;

/// The speed, in pixels per second, under which a truck counts as still: the
/// throttle then drives on where the brake would have braked.
pub const STILL: f32 = 1.0;

/// The small truck's rear wheels, from its middle: how far back, and how far
/// out to either side.
pub const REAR_WHEELS: Vec2 = vec2(-20.0, 9.0);

/// The most skid marks kept, each a step of both rear wheels: eight seconds of
/// sliding. The oldest goes first.
pub const MAX_SKIDS: usize = 480;

/// The numbers of how a truck drives, a table of `tuning.toml` for each
/// [`Rig`]: `[truck]`, `[semi]` and `[bobtail]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TruckTuning {
    /// Pixels per second squared a truck gains on the throttle, which also
    /// makes up what the road and the drag take.
    pub accel: f32,
    /// The share of `max_speed` up to which the throttle pushes in full. Past
    /// it the push fades, so the truck creeps up to its most.
    pub ease: f32,
    /// Pixels per second squared, braking either way.
    pub brake: f32,
    /// Pixels per second squared, in reverse.
    pub reverse_accel: f32,
    /// Pixels per second, the fastest forward.
    pub max_speed: f32,
    /// Pixels per second, the fastest in reverse.
    pub max_reverse: f32,
    /// Radians per second at full steer.
    pub turn_rate: f32,
    /// Pixels per second at which the steer is full: slower turns less, and a
    /// truck that stands still does not turn.
    pub turn_speed: f32,
    /// Pixels behind the middle that the truck turns about: its rear wheels.
    /// At 0 it turns on the spot like a kart.
    pub pivot: f32,
    /// Sideways speed lost per second: lower slides more.
    pub grip: f32,
    /// The share of the speed the grip takes in a turn that rolls on forward:
    /// at 0 a turn costs all of it, at 1 nothing.
    pub carry: f32,
    /// Speed lost per second, as a share of the speed.
    pub drag: f32,
    /// Pixels per second squared lost to the road, so a truck that coasts stops.
    pub roll: f32,
    /// The grip while the handbrake is held.
    pub handbrake_grip: f32,
    /// Pixels per second squared the handbrake takes off.
    pub handbrake: f32,
    /// The share of the speed into a wall that comes back out of it.
    pub bounce: f32,
    /// Speed along a wall lost per second while scraping it.
    pub scrape: f32,
    /// Pixels per second into a wall at which a hit counts as a bump.
    pub bump_speed: f32,
    /// Pixels per second of sideways speed at which the tires leave marks.
    pub skid_speed: f32,
    /// Pixels per second over which a turn held on the throttle comes to a
    /// drift.
    pub drift_speed: f32,
    /// Seconds of such a turn before the grip starts to go.
    pub drift_after: f32,
    /// The grip that is left at the end of the drift.
    pub drift_grip: f32,
    /// Seconds of such a turn after which the truck spins out.
    pub spin_after: f32,
    /// Radians per second it spins at, and its grip while it does.
    pub spin_rate: f32,
    pub spin_grip: f32,
}

/// A truck: where its middle is, how it moves, the way it faces, in radians
/// clockwise on screen from facing right, kept from −π to π, and its rig.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Truck {
    pub pos: Vec2,
    pub velocity: Vec2,
    pub heading: f32,
    #[serde(default)]
    pub rig: Rig,
    /// Seconds it has held a turn on the throttle at speed, below 0 to the
    /// left: long enough and it drifts, longer and it spins out. It runs down
    /// twice as fast once the turn or the throttle is let go.
    #[serde(default)]
    pub turning: f32,
    /// Radians it still has to spin, below 0 to the left; 0 when it does not.
    #[serde(default)]
    pub spin: f32,
}

impl Truck {
    /// A small truck that stands still.
    pub fn parked(pos: Vec2, heading: f32) -> Truck {
        Truck::parked_as(Rig::Truck, pos, heading)
    }

    /// A truck of `rig` that stands still.
    pub fn parked_as(rig: Rig, pos: Vec2, heading: f32) -> Truck {
        Truck {
            pos,
            velocity: Vec2::ZERO,
            heading: wrapped(heading),
            rig,
            turning: 0.0,
            spin: 0.0,
        }
    }

    /// The same truck as `rig`, its nose where it was: a semi's trailer is
    /// hooked on behind its tractor, or left there.
    pub fn rigged(&self, rig: Rig) -> Truck {
        let back = self.rig.half().x - rig.half().x;
        Truck {
            pos: self.pos + self.forward() * back,
            rig,
            turning: 0.0,
            ..*self
        }
    }

    /// Half its length and width.
    pub fn half(&self) -> Vec2 {
        self.rig.half()
    }

    /// The way it faces, as a vector of length 1.
    pub fn forward(&self) -> Vec2 {
        Vec2::from_angle(self.heading)
    }

    /// Its speed along the way it faces, negative in reverse.
    pub fn along(&self) -> f32 {
        self.velocity.dot(self.forward())
    }

    /// Its speed across the way it faces: how fast it slides.
    pub fn slide(&self) -> f32 {
        (self.velocity - self.forward() * self.along()).length()
    }

    /// How far into a drift a turn held on the throttle has brought it: 0 not
    /// at all, 1 about to spin out.
    pub fn drift(&self, tuning: &TruckTuning) -> f32 {
        let over = (tuning.spin_after - tuning.drift_after).max(DT);
        ((self.turning.abs() - tuning.drift_after) / over).clamp(0.0, 1.0)
    }

    pub fn speed(&self) -> f32 {
        self.velocity.length()
    }

    /// Its whole box, which is what solids stop.
    pub fn body(&self) -> TurnedBox {
        TurnedBox {
            middle: self.pos,
            half: self.half(),
            heading: self.heading,
        }
    }

    /// Where its rear wheels touch the ground, left then right.
    pub fn rear_wheels(&self) -> [Vec2; 2] {
        let (forward, side) = (self.forward(), self.forward().perpendicular());
        let wheels = self.rig.rear_wheels();
        let back = self.pos + forward * wheels.x;
        [back - side * wheels.y, back + side * wheels.y]
    }

    /// Whether its box overlaps a solid.
    pub fn inside_any(&self, solids: &[Rect]) -> bool {
        let body = self.body();
        solids.iter().any(|&solid| way_out(&body, solid).is_some())
    }

    /// Whether its box overlaps a solid or one of `boxes`.
    pub fn inside_any_of(&self, solids: &[Rect], boxes: &[TurnedBox]) -> bool {
        let body = self.body();
        self.inside_any(solids) || boxes.iter().any(|other| way_out_of_box(&body, other).is_some())
    }
}

/// An angle brought back between −π and π.
pub fn wrapped(angle: f32) -> f32 {
    if angle > PI {
        angle - TAU
    } else if angle < -PI {
        angle + TAU
    } else {
        angle
    }
}

/// Moves a truck one step: Up is the throttle, Down the brake and then
/// reverse, Left and Right steer, `a` the handbrake. Solids stop its whole box.
/// Returns the speed of the hardest hit into a solid this step, if any.
pub fn drive(truck: &mut Truck, input: &Input, tuning: &TruckTuning, solids: &[Rect]) -> Option<f32> {
    drive_among(truck, input, tuning, solids, &[])
}

/// [`drive`] among `boxes` as well, turned boxes that stop the truck as a
/// solid does: the cars.
pub fn drive_among(truck: &mut Truck, input: &Input, tuning: &TruckTuning, solids: &[Rect], boxes: &[TurnedBox]) -> Option<f32> {
    let before = *truck;
    // A truck that spins slides on locked wheels, whatever is pressed.
    let spinning = truck.spin != 0.0;
    let handbrake = input.a || spinning;

    // First what slows it: drag, then the road and the handbrake, which stop a truck outright.
    truck.velocity *= 1.0 - (tuning.drag * DT).min(1.0);
    let slow = (tuning.roll + if handbrake { tuning.handbrake } else { 0.0 }) * DT;
    let speed = truck.speed();
    truck.velocity = if speed <= slow {
        Vec2::ZERO
    } else {
        truck.velocity * (1.0 - slow / speed)
    };

    // Up drives forward and brakes a truck that rolls back; Down brakes one
    // that rolls forward, and then reverses.
    let along = truck.along();
    let push = match -input.axis_y() {
        _ if spinning => 0.0,
        throttle if throttle > 0.0 => {
            if along < -STILL {
                tuning.brake
            } else {
                // In full up to `ease` of its most, then less and less; and
                // no more than takes it there.
                let left = (tuning.max_speed - along).max(0.0);
                let fade = (left / (tuning.max_speed * (1.0 - tuning.ease)).max(1.0)).min(1.0);
                let lost = tuning.drag * along.max(0.0) + tuning.roll;
                (tuning.accel * fade * fade + lost).min(left / DT)
            }
        }
        throttle if throttle < 0.0 => {
            if along > STILL {
                -tuning.brake
            } else {
                -tuning.reverse_accel.min((along + tuning.max_reverse).max(0.0) / DT)
            }
        }
        _ => 0.0,
    };
    truck.velocity += truck.forward() * (push * DT);

    // The steer turns the truck as fast as it rolls, up to full, and the other
    // way in reverse. It turns about its rear wheels, so the cab swings.
    let steer = (truck.along() / tuning.turn_speed).clamp(-1.0, 1.0);
    let turn = if spinning {
        spin_step(truck, tuning)
    } else {
        input.axis_x() * tuning.turn_rate * steer * DT
    };
    if turn != 0.0 {
        let pivot = truck.pos - truck.forward() * tuning.pivot;
        truck.heading = wrapped(truck.heading + turn);
        truck.pos = pivot + truck.forward() * tuning.pivot;
    }

    // Grip takes away part of the speed across the new heading; what is left
    // is the slide. A truck that rolls forward keeps `carry` of what the grip
    // takes. The handbrake lets go of most of the grip, and keeps none.
    // So does a turn held too long on the throttle, bit by bit.
    if !spinning {
        hold_turn(truck, input, tuning);
    }
    let grip = if truck.spin != 0.0 {
        tuning.spin_grip
    } else if handbrake {
        tuning.handbrake_grip
    } else {
        tuning.grip + (tuning.drift_grip - tuning.grip) * truck.drift(tuning)
    };
    let forward = truck.forward();
    let ahead = forward * truck.velocity.dot(forward);
    let across = truck.velocity - ahead;
    let before_grip = truck.speed();
    truck.velocity = ahead + across * (1.0 - (grip * DT).min(1.0));
    if !handbrake && truck.along() > 0.0 {
        truck.velocity += forward * ((before_grip - truck.speed()) * tuning.carry);
    }

    let speed = truck.speed();
    if speed > tuning.max_speed {
        truck.velocity *= tuning.max_speed / speed;
    }

    truck.pos += truck.velocity * DT;
    let hit = push_out(truck, tuning, solids, boxes);
    // What it runs into ends a spin.
    if hit.is_some() {
        truck.spin = 0.0;
    }
    // Wedged between solids it cannot leave: it stays where it was, stopped.
    if truck.inside_any_of(solids, boxes) {
        *truck = Truck {
            velocity: Vec2::ZERO,
            turning: 0.0,
            spin: 0.0,
            ..before
        };
    }
    hit
}

/// Counts how long a turn is held on the throttle at speed, and starts the spin
/// of one held too long: once round, the way it turns.
fn hold_turn(truck: &mut Truck, input: &Input, tuning: &TruckTuning) {
    let (steer, throttle) = (input.axis_x(), -input.axis_y());
    let pulls = throttle > 0.0 && !input.a;
    if steer != 0.0 && pulls && truck.along() > 0.0 && truck.speed() > tuning.drift_speed {
        // A turn the other way starts again.
        let held = if truck.turning * steer < 0.0 { 0.0 } else { truck.turning.abs() };
        truck.turning = (held + DT) * steer.signum();
    } else {
        truck.turning -= truck.turning.signum() * (2.0 * DT).min(truck.turning.abs());
    }
    if truck.turning.abs() >= tuning.spin_after {
        truck.spin = TAU * truck.turning.signum();
        truck.turning = 0.0;
    }
}

/// How far a truck that spins turns this step, slower toward the end, taken off
/// what it has left.
fn spin_step(truck: &mut Truck, tuning: &TruckTuning) -> f32 {
    let left = truck.spin.abs();
    let turn = (tuning.spin_rate * (left / 1.5).clamp(0.25, 1.0) * DT).min(left) * truck.spin.signum();
    truck.spin = if turn.abs() < left { truck.spin - turn } else { 0.0 };
    turn
}

/// Pushes a truck out of every solid it overlaps, by the shortest way, and
/// takes away its speed into each. Returns the speed of the hardest hit.
fn push_out(truck: &mut Truck, tuning: &TruckTuning, solids: &[Rect], boxes: &[TurnedBox]) -> Option<f32> {
    let mut hit: Option<f32> = None;
    for _ in 0..PASSES {
        let mut moved = false;
        for at in 0..solids.len() + boxes.len() {
            let out = match solids.get(at) {
                Some(&solid) => way_out(&truck.body(), solid),
                None => way_out_of_box(&truck.body(), &boxes[at - solids.len()]),
            };
            let Some(out) = out else {
                continue;
            };
            let normal = out.normalized();
            truck.pos += out + normal * SKIN;
            moved = true;
            let into = truck.velocity.dot(normal);
            if into < 0.0 {
                hit = Some(hit.map_or(-into, |hardest| hardest.max(-into)));
                let along_wall = truck.velocity - normal * into;
                let kept = 1.0 - (tuning.scrape * DT).min(1.0);
                truck.velocity = along_wall * kept - normal * (into * tuning.bounce);
            }
        }
        if !moved {
            break;
        }
    }
    hit
}

/// One step of skid marks: where both rear wheels were, and whether it goes on
/// from the mark before it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Skid {
    pub wheels: [Vec2; 2],
    pub joined: bool,
}

/// The marks the tires left, oldest first, at most [`MAX_SKIDS`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Skids {
    pub marks: VecDeque<Skid>,
    /// Whether the last step left a mark, so the next one joins it.
    pub on: bool,
}

impl Skids {
    /// Leaves a mark where the truck's rear wheels are, if it slides or
    /// handbrakes faster than the tuning's `skid_speed`.
    pub fn mark(&mut self, truck: &Truck, handbrake: bool, tuning: &TruckTuning) {
        let sliding = truck.slide() > tuning.skid_speed
            || (handbrake && truck.speed() > tuning.skid_speed);
        if sliding {
            if self.marks.len() == MAX_SKIDS {
                self.marks.pop_front();
            }
            self.marks.push_back(Skid {
                wheels: truck.rear_wheels(),
                joined: self.on,
            });
        }
        self.on = sliding;
    }

    /// The marks as lines, each wheel's run of joined marks one line of points.
    pub fn lines(&self) -> Vec<Vec<Vec2>> {
        let mut lines: Vec<Vec<Vec2>> = Vec::new();
        let mut open = [usize::MAX; 2];
        for (at, skid) in self.marks.iter().enumerate() {
            for wheel in 0..2 {
                if at == 0 || !skid.joined {
                    open[wheel] = lines.len();
                    lines.push(Vec::new());
                }
                lines[open[wheel]].push(skid.wheels[wheel]);
            }
        }
        lines
    }
}
