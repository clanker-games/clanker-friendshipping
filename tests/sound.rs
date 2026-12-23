//! What is heard: every sound the game names is there, the engines by speed
//! and gear, who hears what and from where, the horn, and that nothing sounds
//! twice.

mod common;

use engine::prelude::*;
use friendshipping::city::SiteId;
use friendshipping::garage::Item;
use friendshipping::looks::Paint;
use friendshipping::players::SEATS;
use friendshipping::sound::{CARRIES, Cue, OTHERS, OTHERS_HORN, PULL_RATE, SEMI_HORN};
use friendshipping::truck::{Rig, Truck};
use friendshipping::{Event, HORN, Tuning, World};

const UP: Input = Input { up: true, ..Input::NONE };
const START: Input = Input { start: true, ..Input::NONE };

/// A long straight road with no cars, and trucks for members 1 and 2 on it,
/// `apart` pixels from each other.
fn road(apart: f32) -> World {
    let rows: Vec<String> = (0..9)
        .map(|row| match row {
            4 => format!("S{}", ".".repeat(119)),
            3 => format!("{}pp,{}rr{}", ",".repeat(8), ",".repeat(90), ",".repeat(17)),
            _ => ",".repeat(120),
        })
        .collect();
    let mut tuning = Tuning::default();
    tuning.traffic.count = 0;
    let mut world = World::in_city(1, tuning, common::city(&rows));
    step(&mut world, &[Input::NONE; 2]);
    let from = vec2(2000.0, 4.5 * 80.0);
    for (at, player) in world.players[..2].iter_mut().enumerate() {
        player.truck = Truck::parked_as(Rig::Truck, from + vec2(at as f32 * apart, 0.0), 0.0);
    }
    world
}

/// Members 1 and up in the first seats, by what each holds, for a step.
fn step(world: &mut World, held: &[Input]) -> Vec<Event> {
    let mut inputs = vec![Input::AWAY; SEATS];
    for (at, &input) in held.iter().enumerate() {
        inputs[at] = Input { member: at as u8 + 1, ..input };
    }
    let mut events = Vec::new();
    world.step_players(&inputs, &mut events);
    if let Err(error) = world.check_invariants() {
        panic!("{error}");
    }
    if let Err(error) = check_sounds::<World>(&events) {
        panic!("{error:?}");
    }
    events
}

/// The cues of `events` that seat `seat` hears.
fn heard(events: &[Event], seat: u32) -> Vec<&'static str> {
    events.iter().filter_map(|event| World::sound_seat(event, seat)).collect()
}

/// What seat `seat` hears for as long as the state is this.
fn voices(world: &World, seat: u32) -> Voices {
    let mut voices = Voices::new();
    world.voices(seat, &mut voices);
    voices
}

fn named(world: &World, seat: u32, sound: &str) -> Vec<(f32, f32)> {
    voices(world, seat).list().iter().filter(|voice| voice.sound == sound).map(|voice| (voice.level, voice.pitch)).collect()
}

fn hold(act: Act) -> Input {
    Input::NONE.holding(act)
}

#[test]
fn every_cue_and_every_voice_is_a_sound_of_the_assets() {
    let events: Vec<Event> = Cue::ALL.iter().map(|&cue| Event::Heard { cue, to: Some(3), at: None }).collect();
    assert_eq!(check_sounds::<World>(&events).map_err(|error| format!("{error:?}")), Ok(()));
    assert_eq!(heard(&events, 3).len(), Cue::ALL.len());
    assert_eq!(heard(&events, 0), [""; 0]);
    let mut world = road(300.0);
    world.players[1].garage.semi = true;
    world.players[1].truck = Truck::parked_as(Rig::Bobtail, world.players[1].truck.pos, 0.0);
    for _ in 0..30 {
        step(&mut world, &[Input { a: true, ..UP }, hold(HORN)]);
    }
    world.players[0].skids.on = true;
    let sounds: Vec<&str> = voices(&world, 0).list().iter().map(|voice| voice.sound).collect();
    assert_eq!(sounds, ["engine", "diesel", "skid", "horn"]);
    assert_eq!(check_state(&world).map_err(|error| format!("{error:?}")), Ok(()));
}

#[test]
fn the_engine_rises_through_four_gears_and_is_louder_on_the_gas() {
    let mut world = road(300.0);
    assert_eq!(world.engine_sound(0), ("engine", 0.35, 0.7));
    world.players[0].pull = 1.0;
    let (_, idle_level, idle_pitch) = world.engine_sound(0);
    assert!(idle_level > 0.35 && idle_pitch > 0.7);
    for (rig, name) in [(Rig::Truck, "engine"), (Rig::Semi, "diesel"), (Rig::Bobtail, "diesel")] {
        let top = world.tuning.driving(rig).max_speed;
        let pitch = |world: &mut World, speed: f32| {
            world.players[0].truck = Truck { velocity: vec2(speed, 0.0), ..Truck::parked_as(rig, vec2(2000.0, 360.0), 0.0) };
            let (sound, level, pitch) = world.engine_sound(0);
            assert_eq!(sound, name);
            assert!((0.35..=1.0).contains(&level) && (0.7..=1.9).contains(&pitch), "{level} and {pitch} at {speed}");
            pitch
        };
        let pitches: Vec<f32> = (0..=230).map(|at| pitch(&mut world, top * at as f32 / 200.0)).collect();
        assert_eq!(pitches.windows(2).filter(|pair| pair[1] < pair[0]).count(), 3, "{rig:?} shifts three times");
        // The speeds the auto-steer holds are in the middle of a gear.
        let driver = &world.tuning.driver;
        for speed in [driver.corner, driver.cruise] {
            let (low, high) = (pitch(&mut world, speed - 5.0), pitch(&mut world, speed + 5.0));
            assert!(low < high, "{rig:?} shifts near {speed}");
        }
    }
}

#[test]
fn the_auto_steer_s_quick_taps_do_not_shake_the_engine() {
    let mut world = World::new(1, Tuning::default());
    step(&mut world, &[Input { b: true, ..Input::NONE }]);
    let (mut taps, mut was) = (0, world.players[0].clone());
    for _ in 0..900 {
        step(&mut world, &[Input::NONE]);
        let player = &world.players[0];
        taps += u32::from(player.drove.up != was.drove.up);
        assert!((player.pull - was.pull).abs() <= PULL_RATE * DT + 1e-6);
        was = player.clone();
    }
    assert!(taps > 20, "{taps} taps");
}

#[test]
fn each_hears_their_own_truck_and_the_others_quieter_where_they_are() {
    let mut world = road(400.0);
    step(&mut world, &[Input::NONE; 2]);
    for seat in 0..2 {
        let mine = &world.players[seat].truck.pos;
        assert_eq!(world.ear(seat as u32), Some((mine.x, mine.y)));
        let list = voices(&world, seat as u32);
        let levels: Vec<f32> = list.list().iter().map(|voice| voice.level).collect();
        let mut expected = [0.35 * OTHERS; 2];
        expected[seat] = 0.35;
        assert_eq!(levels, expected);
        for (voice, player) in list.list().iter().zip(&world.players) {
            assert_eq!(voice.placed().map(|[x, y, _]| vec2(x, y)), Some(player.truck.pos));
        }
    }
    // Far out of hearing it is still named, so the order holds.
    world.players[1].truck.pos.x += CARRIES * 3.0;
    assert_eq!(named(&world, 0, "engine").len(), 2);
    assert!(voices(&world, 5).is_empty() && world.ear(5).is_none(), "no one is there");
}

#[test]
fn the_horn_sounds_while_it_is_held_for_everyone_and_in_a_menu_too() {
    let mut world = road(200.0);
    step(&mut world, &[Input::NONE, hold(HORN)]);
    assert_eq!(named(&world, 1, "horn"), [(1.0, 1.0)]);
    assert_eq!(named(&world, 0, "horn"), [(OTHERS_HORN, 1.0)]);
    world.seats[1].garage = Some(Item::Paint(Paint::Lime));
    let events = step(&mut world, &[Input::NONE, hold(HORN)]);
    assert_eq!(events, [], "it moves no mark");
    assert_eq!(named(&world, 1, "horn").len(), 1);
    world.players[1].garage.semi = true;
    world.players[1].truck = world.players[1].truck.rigged(Rig::Bobtail);
    assert_eq!(named(&world, 1, "horn"), [(1.0, SEMI_HORN)]);
    step(&mut world, &[Input::NONE; 2]);
    assert!(named(&world, 0, "horn").is_empty() && named(&world, 1, "horn").is_empty());
}

#[test]
fn money_and_menus_are_heard_by_the_one_whose_they_are() {
    let mut world = road(200.0);
    let press = |world: &mut World, input: Input| {
        let events = step(world, &[Input::NONE, input]);
        step(world, &[Input::NONE; 2]);
        assert_eq!(heard(&events, 0), [""; 0], "{input:?}");
        heard(&events, 1)
    };
    let nine = Input { digit_9: true, ..Input::NONE };
    let seven = Input { digit_7: true, ..Input::NONE };
    world.players[1].haul.money = 3200;
    for key in [START, Input { down: true, ..Input::NONE }, START, Input { digit_8: true, ..Input::NONE }, Input { digit_0: true, ..Input::NONE }] {
        // The board of a city with one pickup has one row, so no mark moves.
        let expected: &[&str] = if key.down { &[] } else { &["tick"] };
        assert_eq!(press(&mut world, key), expected, "{key:?}");
    }
    assert_eq!(press(&mut world, nine), ["tick"]);
    world.seats[1].garage = Some(Item::Paint(Paint::Lime));
    assert_eq!(press(&mut world, START), ["buy"]);
    assert_eq!(press(&mut world, START), ["tick"], "taken off");
    world.seats[1].garage = Some(Item::Paint(Paint::Gold));
    assert_eq!(press(&mut world, START), ["refused"], "too dear");
    assert_eq!(press(&mut world, nine), ["tick"]);
    assert_eq!(press(&mut world, seven), ["tick"]);
    world.players[1].haul.money = 300;
    assert_eq!(press(&mut world, START), ["coins"]);
    assert_eq!(press(&mut world, START), ["refused"], "nothing to give");
}

#[test]
fn a_level_the_bank_buys_is_heard_by_everyone_wherever_they_are() {
    let mut world = road(CARRIES * 4.0);
    world.bank = 3000;
    world.seats[1].bank = Some(SiteId::pickup(1));
    let events = step(&mut world, &[Input::NONE, START]);
    assert_eq!((heard(&events, 0), heard(&events, 1)), (vec!["buy"], vec!["buy"]));
    assert!(events.iter().all(|event| World::sound_at(event).is_none()));
}

#[test]
fn a_load_is_heard_near_it_and_its_pay_by_its_driver() {
    let mut world = road(200.0);
    let park = |world: &mut World, site: SiteId| {
        let yard = world.city.site(site).expect("the site").yard;
        world.players[1].truck = Truck::parked_as(Rig::Truck, yard.center(), 0.0);
        yard.center()
    };
    let there = park(&mut world, SiteId::pickup(1));
    let events = step(&mut world, &[Input::NONE; 2]);
    assert_eq!((heard(&events, 0), heard(&events, 1)), (vec!["load"], vec!["load"]));
    let (x, y) = events.iter().find_map(World::sound_at).expect("a place");
    assert!((vec2(x, y) - there).length() < 80.0);
    park(&mut world, SiteId::dropoff(1));
    let mut bot = world.clone();
    let events = step(&mut world, &[Input::NONE; 2]);
    assert_eq!((heard(&events, 0), heard(&events, 1)), (vec![], vec!["cash"]));
    // A bot's pay is silent.
    let events = step(&mut bot, &[Input::NONE]);
    assert!(events.iter().any(|event| matches!(event, Event::Delivered { member: 2, .. })));
    assert_eq!(heard(&events, 0), [""; 0]);
}

#[test]
fn a_hit_is_heard_once_and_by_how_hard_it_is() {
    for (speed, cue) in [(290.0, "crash"), (90.0, "bump")] {
        let mut world = road(600.0);
        let truck = &mut world.players[0].truck;
        // Toward the city's edge.
        *truck = Truck { velocity: vec2(-speed, 0.0), ..Truck::parked_as(Rig::Truck, vec2(80.0, 360.0), std::f32::consts::PI) };
        let mut events = Vec::new();
        for _ in 0..120 {
            events.extend(step(&mut world, &[UP, Input::NONE]));
        }
        assert_eq!(heard(&events, 0), [cue], "at {speed}");
        assert_eq!(events.iter().filter(|event| matches!(event, Event::Bumped { .. })).count(), 1);
    }
}

#[test]
fn tires_squeal_while_they_slide() {
    let mut world = road(300.0);
    assert_eq!(world.skid_level(0), 0.0);
    world.players[0].truck.velocity = vec2(300.0, 0.0);
    step(&mut world, &[Input { a: true, ..Input::NONE }, Input::NONE]);
    let level = world.skid_level(0);
    assert!(level > 0.25 && level <= 1.0, "{level}");
    let mine = named(&world, 0, "skid");
    let theirs = named(&world, 1, "skid");
    assert_eq!((mine[0].0, theirs[0].0), (level, level * OTHERS));
}
