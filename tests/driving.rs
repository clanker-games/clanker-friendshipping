//! How the truck drives: it speeds up, stops, turns and slides, and solids stop
//! its whole box, which never ends inside one. Every test sets the truck's
//! tuning itself, so retuning `tuning.toml` does not break it, and drives on an
//! open lot of its own with one building and no traffic, so a new city does
//! not either.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

mod common;

use engine::prelude::*;
use friendshipping::truck::{HALF, MAX_SKIDS, Truck, TruckTuning};
use friendshipping::{Event, Tuning, World};

/// Where the truck starts on the open lot, and its one building's footprint.
const START: Vec2 = vec2(1480.0, 1000.0);
const BUILDING: Rect = Rect::new(1868.0, 1148.0, 184.0, 184.0);

/// The truck's tuning these tests were written for.
fn truck_tuning() -> TruckTuning {
    TruckTuning {
        accel: 120.0,
        ease: 0.9,
        brake: 420.0,
        reverse_accel: 140.0,
        max_speed: 340.0,
        max_reverse: 110.0,
        turn_rate: 2.2,
        turn_speed: 120.0,
        pivot: 16.0,
        grip: 6.0,
        carry: 0.35,
        drag: 0.25,
        roll: 24.0,
        handbrake_grip: 1.2,
        handbrake: 120.0,
        bounce: 0.25,
        scrape: 3.0,
        bump_speed: 50.0,
        skid_speed: 45.0,
        drift_speed: 180.0,
        drift_after: 1.2,
        drift_grip: 1.6,
        spin_after: 2.8,
        spin_rate: 7.0,
        spin_grip: 0.4,
    }
}

/// A world on the open lot with the truck parked at `pos`, facing `heading`.
fn parked_at(pos: Vec2, heading: f32, truck: TruckTuning) -> World {
    let mut tuning = Tuning {
        truck,
        ..Tuning::default()
    };
    tuning.traffic.count = 0;
    let mut world = World::in_city(1, tuning, common::open_lot());
    world.players[0].truck = Truck::parked(pos, heading);
    world.seats[0].camera = world.camera_target(0);
    world
}

/// Steps a world through a script, checking it after every step as `sim`
/// does, and calls `each` with it. Returns the events.
fn drive_each(world: &mut World, script: &str, mut each: impl FnMut(&World)) -> Vec<Event> {
    let script = Script::parse_inline(script).expect("a valid inline script");
    let mut events = Vec::new();
    for frame in 0..script.len() {
        world.step(&script.input_at(frame), &mut events);
        if let Err(error) = world.check_invariants() {
            panic!("after step {}: {error}", frame + 1);
        }
        each(world);
    }
    events
}

fn drive(world: &mut World, script: &str) -> Vec<Event> {
    drive_each(world, script, |_| {})
}

/// The fastest the truck slid during a script.
fn most_slide(world: &mut World, script: &str) -> f32 {
    let mut most: f32 = 0.0;
    drive_each(world, script, |world| most = most.max(world.players[0].truck.slide()));
    most
}

#[test]
fn the_throttle_speeds_the_truck_up_to_its_most_and_no_further() {
    let mut world = parked_at(vec2(200.0, START.y), 0.0, truck_tuning());
    let mut last = 0.0;
    let mut gained = Vec::new();
    for second in 1..=6 {
        drive(&mut world, "up:60");
        let speed = world.players[0].truck.along();
        assert!(speed > last, "{speed} after {second} s, {last} a second before");
        gained.push(speed - last);
        last = speed;
    }
    // The throttle makes up the drag and the road: 120 more each second up to
    // nine tenths of 340, and then less and less.
    assert!((gained[0] - 120.0).abs() < 1.0 && (gained[1] - 120.0).abs() < 1.0, "{gained:?}");
    assert!(gained[3] > gained[4] && gained[4] > gained[5] && gained[4] < 12.0, "{gained:?}");
    assert!((332.0..340.0).contains(&last), "{last}");
    assert!(world.players[0].truck.pos.x > 1200.0, "{:?}", world.players[0].truck.pos);
    assert_eq!(world.players[0].truck.heading, 0.0);
}

#[test]
fn a_truck_that_coasts_slows_and_stops() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    drive(&mut world, "up:120");
    let rolled_from = world.players[0].truck.pos.x;
    let mut stopped_at = None;
    let mut step = 0;
    drive_each(&mut world, "wait:600", |world| {
        step += 1;
        if world.players[0].truck.velocity == Vec2::ZERO {
            stopped_at.get_or_insert(step);
        } else {
            assert!(stopped_at.is_none(), "it rolled again at step {step}");
        }
    });
    // From about 230 pixels a second, the road stops it in about 5 s.
    let stopped_at = stopped_at.expect("the truck stops");
    assert!((240..=360).contains(&stopped_at), "stopped after {stopped_at} steps");
    assert!(world.players[0].truck.pos.x > rolled_from + 300.0, "{:?}", world.players[0].truck.pos);
}

#[test]
fn the_brake_stops_the_truck_sooner_than_coasting_and_then_it_reverses() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    drive(&mut world, "up:120");
    let mut steps = 0;
    while world.players[0].truck.along() > 0.0 {
        drive(&mut world, "down");
        steps += 1;
        assert!(steps < 60, "still rolling forward after a second of braking");
    }
    // About 230 pixels a second, against 420 of brake and the road: half a second.
    assert!((20..=40).contains(&steps), "braked to a stop in {steps} steps");
    drive(&mut world, "down:180");
    let along = world.players[0].truck.along();
    assert!((-110.0..-100.0).contains(&along), "in reverse at {along}");
    drive(&mut world, "down:120");
    assert!(world.players[0].truck.along() >= -110.0, "past the most in reverse: {}", world.players[0].truck.along());
    assert!(world.players[0].truck.velocity.x < 0.0);
    assert_eq!(world.players[0].truck.heading, 0.0);
}

#[test]
fn up_brakes_a_truck_that_rolls_back() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    drive(&mut world, "down:90");
    let back = world.players[0].truck.along();
    drive(&mut world, "up:5");
    // 420 of brake for 5 steps is 35 pixels a second; the throttle would give 14.
    assert!(world.players[0].truck.along() > back + 30.0, "{back} to {}", world.players[0].truck.along());
}

#[test]
fn the_steer_turns_a_rolling_truck_and_not_one_that_stands() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    drive(&mut world, "right:60 left:60");
    assert_eq!(world.players[0].truck.heading, 0.0);
    assert_eq!(world.players[0].truck.pos, START);

    let mut right = parked_at(START, 0.0, truck_tuning());
    drive(&mut right, "up:60 up+right:30");
    assert!(right.players[0].truck.heading > 0.5, "{}", right.players[0].truck.heading);
    assert!(right.players[0].truck.pos.y > START.y + 10.0, "right is down the screen: {:?}", right.players[0].truck.pos);

    let mut left = parked_at(START, 0.0, truck_tuning());
    drive(&mut left, "up:60 up+left:30");
    assert!(left.players[0].truck.heading < -0.5, "{}", left.players[0].truck.heading);
    assert!(left.players[0].truck.pos.y < START.y - 10.0, "{:?}", left.players[0].truck.pos);
}

#[test]
fn in_reverse_the_steer_turns_the_truck_the_other_way() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    drive(&mut world, "down:90 down+right:30");
    assert!(world.players[0].truck.heading < -0.2, "{}", world.players[0].truck.heading);
}

#[test]
fn the_truck_turns_about_its_rear_wheels() {
    // A step of turn moves the rear wheels' middle only by the step's roll.
    let mut world = parked_at(START, 0.0, truck_tuning());
    drive(&mut world, "up:60");
    let rear = |truck: &Truck| truck.pos - truck.forward() * truck_tuning().pivot;
    let (before, speed) = (rear(&world.players[0].truck), world.players[0].truck.speed());
    drive(&mut world, "up+right");
    let moved = (rear(&world.players[0].truck) - before).length();
    assert!(moved <= speed * DT * 1.05, "the pivot moved {moved}, at {speed} a second");
    // At no pivot the middle stays where its roll takes it, and the back swings.
    let kart = TruckTuning {
        pivot: 0.0,
        ..truck_tuning()
    };
    let mut world = parked_at(START, 0.0, kart);
    drive(&mut world, "up:60");
    let (middle, speed) = (world.players[0].truck.pos, world.players[0].truck.speed());
    drive(&mut world, "up+right");
    assert!((world.players[0].truck.pos - middle).length() <= speed * DT * 1.05);
}

#[test]
fn a_hard_turn_at_speed_slides_and_the_handbrake_slides_more() {
    let turn = "up:150 up+right:40";
    let slide = most_slide(&mut parked_at(START, 0.0, truck_tuning()), turn);
    let handbrake = most_slide(&mut parked_at(START, 0.0, truck_tuning()), "up:150 up+right+a:40");
    assert!(slide > truck_tuning().skid_speed, "slid at {slide}");
    assert!(handbrake > slide * 1.5, "the handbrake slid at {handbrake}, without at {slide}");
    // Lower grip slides more.
    let loose = TruckTuning {
        grip: 3.0,
        ..truck_tuning()
    };
    let loose = most_slide(&mut parked_at(START, 0.0, loose), turn);
    assert!(loose > slide * 1.3, "grip 3 slid at {loose}, grip 6 at {slide}");
}

#[test]
fn a_turn_costs_some_speed_and_a_longer_one_more() {
    // The speed left of the most after a held turn of so many steps.
    let left = |carry: f32, steps: u32| {
        let truck = TruckTuning { carry, ..truck_tuning() };
        let mut world = parked_at(START, 0.0, truck);
        world.players[0].truck.velocity = vec2(330.0, 0.0);
        drive(&mut world, &format!("up+right:{steps}"));
        world.players[0].truck.speed() / 330.0
    };
    // 43 steps at 2.2 radians a second is a quarter turn.
    let (quarter, half) = (left(0.35, 43), left(0.35, 86));
    assert!((0.8..0.95).contains(&quarter), "a quarter turn keeps {quarter}");
    assert!(half < quarter - 0.03, "a half turn keeps {half}, a quarter {quarter}");
    assert!(left(0.0, 43) < quarter - 0.05, "with no carry it keeps {}", left(0.0, 43));
}

/// A world whose truck goes at `speed` along +x, from the middle of the lot's
/// open left half.
fn rolling(speed: f32) -> World {
    let mut world = parked_at(vec2(900.0, 700.0), 0.0, truck_tuning());
    world.players[0].truck.velocity = vec2(speed, 0.0);
    world
}

fn spins(events: &[Event]) -> usize {
    events.iter().filter(|event| matches!(event, Event::SpunOut { member: 1, .. })).count()
}

#[test]
fn a_turn_held_on_the_throttle_drifts_and_then_spins_the_truck_once_round() {
    let mut world = rolling(330.0);
    // The slide after a second, before the drift, and near its end.
    let events = drive(&mut world, "up+right:60");
    let (gripped, share) = (world.players[0].truck.slide(), world.players[0].truck.drift(&truck_tuning()));
    assert_eq!((share, spins(&events)), (0.0, 0));
    let events = drive(&mut world, "up+right:100");
    let truck = world.players[0].truck;
    assert!(truck.drift(&truck_tuning()) > 0.8, "{truck:?}");
    assert!(truck.slide() > gripped * 1.2, "slid at {gripped}, and in the drift at {}", truck.slide());
    assert_eq!(spins(&events), 0);
    // Then it spins, once and the way it turned, and nothing pressed steers it.
    let events = drive(&mut world, "up+right:10");
    assert_eq!(spins(&events), 1, "{events:?}");
    let (mut turned, mut last, mut steps) = (0.0, world.players[0].truck.heading, 0);
    let left = world.players[0].truck.spin;
    assert!(left > 0.0 && left <= TAU, "{left}");
    while world.players[0].truck.spin != 0.0 {
        drive(&mut world, "up+left");
        let heading = world.players[0].truck.heading;
        let step = (heading - last + PI).rem_euclid(TAU) - PI;
        assert!(step > 0.0, "it spins one way");
        turned += step;
        last = heading;
        steps += 1;
        assert!(steps < 120, "still spinning");
    }
    assert!((turned - left).abs() < 0.01, "{turned} of {left}");
    assert!(world.players[0].truck.speed() < 100.0, "a spin costs its speed: {}", world.players[0].truck.speed());
    // And it drives on.
    drive(&mut world, "up:60");
    assert!(world.players[0].truck.along() > 60.0);
}

#[test]
fn a_corner_a_slow_circle_and_a_turn_let_go_never_spin() {
    let mut world = rolling(330.0);
    let mut most: f32 = 0.0;
    let mut events = drive_each(&mut world, "up+right:43 up:20 up+left:43 up:20 up+right:43", |world| {
        most = most.max(world.players[0].truck.drift(&truck_tuning()));
    });
    assert_eq!(most, 0.0, "a quarter turn is no drift");
    // Slower than `drift_speed`, round and round.
    let mut slow = rolling(100.0);
    for _ in 0..60 {
        events.extend(drive(&mut slow, "up+right:4 right:12"));
    }
    // Let go of the throttle, or steered back, before it is too late.
    let mut eased = rolling(330.0);
    for _ in 0..3 {
        events.extend(drive(&mut eased, "up+right:120 right:40 up+left:120 up:40"));
    }
    assert_eq!(spins(&events), 0, "{events:?}");
}

#[test]
fn a_building_ends_a_spin() {
    let building = BUILDING;
    let mut world = parked_at(vec2(building.x - HALF.x - 20.0, building.y + 90.0), 0.0, truck_tuning());
    world.players[0].truck.velocity = vec2(200.0, 0.0);
    world.players[0].truck.spin = TAU;
    drive(&mut world, "wait:60");
    assert_eq!(world.players[0].truck.spin, 0.0);
    // It came to rest facing away from the wall.
    drive(&mut world, "up:60");
    assert!(world.players[0].truck.along() > 30.0, "it drives off: {:?}", world.players[0].truck);
}

#[test]
fn a_slide_leaves_skid_marks_and_grip_ends_it() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    drive(&mut world, "up:150 up+right+a:30");
    let marks = world.players[0].skids.marks.len();
    assert!(marks > 10, "{marks} marks");
    let lines = world.players[0].skids.lines();
    let points: usize = lines.iter().map(Vec::len).sum();
    assert_eq!(points, marks * 2, "each mark is a point of each rear wheel's line");
    drive(&mut world, "wait:60");
    assert!(world.players[0].truck.slide() < 1.0, "still sliding at {}", world.players[0].truck.slide());
    // Once it no longer slides it leaves no more, and the marks stay where they are.
    let left = world.players[0].skids.clone();
    drive(&mut world, "wait:60");
    assert_eq!(world.players[0].skids.marks, left.marks);
    assert!(!world.players[0].skids.on);
}

#[test]
fn skid_marks_are_kept_to_their_most() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    let mut slid = 0;
    for _ in 0..8 {
        drive_each(&mut world, "up:90 up+right+a:90", |world| {
            slid += usize::from(world.players[0].skids.on);
            assert!(world.players[0].skids.marks.len() <= MAX_SKIDS);
        });
    }
    assert!(slid > MAX_SKIDS, "it slid for {slid} steps");
    assert_eq!(world.players[0].skids.marks.len(), MAX_SKIDS);
}

#[test]
fn a_building_stops_the_truck_at_its_face_with_a_bump() {
    // The truck faces the building's west face from 90 pixels.
    let building = BUILDING;
    let at = vec2(building.x - 90.0 - HALF.x, building.y + 70.0);
    let mut world = parked_at(at, 0.0, truck_tuning());
    let events = drive(&mut world, "up:180");
    let front = world.players[0].truck.pos.x + HALF.x;
    assert!(front <= building.x && front > building.x - 12.0, "the front is at {front}");
    let Some(Event::Bumped { member: 1, speed }) = events.first() else {
        panic!("no bump: {events:?}");
    };
    assert!(*speed > 120.0, "bumped at {speed}");
    assert!(world.players[0].bumps >= 1);
    assert_eq!(world.players[0].truck.heading, 0.0, "a square hit does not turn it");
}

#[test]
fn a_truck_driven_into_a_building_s_corner_at_an_angle_slides_off_and_is_never_inside() {
    // The helper checks after every step that the box is in no solid.
    let building = BUILDING;
    for heading in [0.3, 0.7, -0.4, FRAC_PI_2 - 0.2] {
        let toward = vec2(building.x, building.y) - Vec2::from_angle(heading) * 120.0;
        let mut world = parked_at(toward, heading, truck_tuning());
        drive(&mut world, "up:150 up+right:60 up+left:60 down:30 up+a+right:60");
    }
}

#[test]
fn steering_hard_against_a_wall_never_turns_the_truck_into_it() {
    let building = BUILDING;
    let at = vec2(building.x - HALF.x - 30.0, building.y + 70.0);
    let mut world = parked_at(at, 0.0, truck_tuning());
    drive(&mut world, "up:60 up+left:120 up+right:240 down+left:60 up+a+right:120");
}

#[test]
fn the_city_s_edge_stops_the_truck() {
    let mut world = parked_at(vec2(200.0, 400.0), PI, truck_tuning());
    drive(&mut world, "up:180");
    let front = world.players[0].truck.pos.x - HALF.x;
    assert!((0.0..1.0).contains(&front), "its front is at x {front}");
    assert!(world.players[0].truck.velocity.x.abs() < 30.0, "{:?}", world.players[0].truck.velocity);
}

#[test]
fn circling_for_a_minute_keeps_the_heading_between_minus_pi_and_pi() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    let (mut wraps, mut last) = (0, 0.0);
    drive_each(&mut world, "up+right:3600", |world| {
        let heading = world.players[0].truck.heading;
        assert!((-PI..=PI).contains(&heading), "heading {heading}");
        if heading < last - PI {
            wraps += 1;
        }
        last = heading;
    });
    assert!(wraps >= 15, "{wraps} whole turns");
}

#[test]
fn a_minute_of_every_kind_of_driving_keeps_the_truck_out_of_every_solid() {
    // A drive round the lot that meets the building and the edge, checked each step.
    let mut world = parked_at(START, 0.0, truck_tuning());
    let script = "up:200 up+right:50 up:120 up+a+left:40 up:200 down:90 down+left:60 \
                  up+right:120 up:300 up+a+right:90 up:240 left+up:80 up:400 down+right:200 \
                  up+a:60 up+left:300 up:500";
    drive(&mut world, script);
    assert!(world.players[0].distance > 2500.0, "drove {}", world.players[0].distance);
    assert!(!world.players[0].truck.inside_any(&world.city.solids));
}

#[test]
fn the_open_lot_is_where_these_tests_think() {
    let world = parked_at(START, 0.0, truck_tuning());
    assert_eq!(world.city.start, START);
    let footprints: Vec<Rect> = world.city.buildings.iter().map(|building| building.rect).collect();
    assert_eq!(footprints, [BUILDING]);
}
