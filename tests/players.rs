//! Several in one world: a seat is a member's while they are in, trucks pass
//! through each other, a bot drives for a member who is away, and a save has
//! what everyone has.

mod common;

use std::collections::BTreeSet;

use engine::prelude::*;
use friendshipping::city::{CELL, City};
use friendshipping::garage::Garage;
use friendshipping::looks::Looks;
use friendshipping::palette::Family;
use friendshipping::players::{MEMBERS, SEATS};
use friendshipping::stats::BotWork;
use friendshipping::traffic::CAR_HALF;
use friendshipping::{Event, Tuning, World};

/// `tuning.toml` as v0.3 had it. A shared world made then keeps this for good,
/// so every later build has to read it.
const TUNING_V0_3: &str = include_str!("common/tuning_v0_3.toml");
const TUNING_V0_4: &str = include_str!("common/tuning_v0_4.toml");

/// A save v0.4 wrote: three members, two with a semi, one with parts, and
/// $400 in the bank.
const SAVE_V0_4: &str = include_str!("common/save_v0_4.json");

/// The input of member `member`, holding nothing.
fn idle(member: u8) -> Input {
    Input { member, ..Input::NONE }
}

/// Everyone's inputs: `members` by seat, 0 for a seat no one is in.
fn seated(members: &[u8]) -> Vec<Input> {
    let mut inputs = vec![Input::AWAY; SEATS];
    for (input, &member) in inputs.iter_mut().zip(members) {
        if member > 0 {
            *input = idle(member);
        }
    }
    inputs
}

fn step(world: &mut World, inputs: &[Input]) -> Vec<Event> {
    let mut events = Vec::new();
    world.step_players(inputs, &mut events);
    if let Err(error) = world.check_invariants() {
        panic!("{error}");
    }
    common::facts(events)
}

fn texts(world: &World, seat: u32) -> Vec<String> {
    let mut list = DrawList::new();
    world.draw_seat(seat, &mut list);
    (list.tagged("hud"))
        .filter_map(|command| match &command.op {
            Op::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn alone_the_other_seats_are_empty_until_they_hold_something() {
    let mut world = World::new(1, Tuning::default());
    let mut inputs = vec![Input::NONE; SEATS];
    step(&mut world, &inputs);
    assert_eq!(world.here(), [0]);
    assert!(!texts(&world, 0).iter().any(|text| text.contains("BANK $")), "nor a count of players");
    inputs[2].up = true;
    step(&mut world, &inputs);
    assert_eq!(world.here(), [0, 2]);
    inputs[2].up = false;
    step(&mut world, &inputs);
    assert_eq!(world.seat_of(2), Some(2), "once in, a hand off the keys stays in");
}

#[test]
fn each_member_has_a_truck_of_their_own_with_room_and_keeps_it_in_any_seat() {
    let mut world = World::new(1, Tuning::default());
    step(&mut world, &seated(&[1, 2, 3, 4, 5, 6, 7, 8]));
    assert_eq!(world.here().len(), 8);
    for a in 0..8 {
        for b in 0..a {
            let apart = (world.players[a].truck.pos - world.players[b].truck.pos).length();
            assert!(apart >= 2.0 * CELL, "{a} and {b} are {apart} apart");
        }
    }
    let cabs: BTreeSet<String> = (0..4).map(|at| format!("{:?}", world.players[at].cab)).collect();
    assert_eq!(cabs.len(), 4, "four colors before one comes again");

    // Member 5 drives a while, leaves, and comes back in another seat.
    let mut inputs = seated(&[1, 2, 3, 4, 5]);
    inputs[4].up = true;
    for _ in 0..30 {
        step(&mut world, &inputs);
    }
    world.players[4].haul.money = 70;
    step(&mut world, &seated(&[1, 2]));
    let truck = world.players[4].truck;
    let events = step(&mut world, &seated(&[1, 5, 2]));
    assert_eq!(world.seat_of(4), Some(1));
    assert_eq!(world.seat_of(1), Some(2), "member 2 is moved on");
    assert_eq!(world.players[4].haul.money, 70);
    assert!((world.players[4].truck.pos - truck.pos).length() < 8.0, "the truck is where the bot had it");
    assert!(world.players[4].autosteer.is_none(), "the wheel is theirs again");
    assert!(world.view(1).contains(world.players[4].truck.pos), "their view is at their truck");
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn what_a_member_holds_on_the_way_in_is_no_press() {
    let mut world = World::new(1, Tuning::default());
    let mut inputs = seated(&[1, 0, 9]);
    inputs[2].start = true;
    inputs[2].b = true;
    assert_eq!(step(&mut world, &inputs), []);
    inputs[2] = idle(9);
    step(&mut world, &inputs);
    inputs[2].b = true;
    assert_eq!(step(&mut world, &inputs), [Event::AutoSteer { member: 9, on: true }]);
}

#[test]
fn trucks_pass_through_each_other() {
    let mut tuning = Tuning::default();
    tuning.traffic.count = 0;
    let mut world = World::new(1, tuning);
    let mut inputs = seated(&[1, 2]);
    step(&mut world, &inputs);
    world.players[1].truck = world.players[0].truck;
    inputs[0].up = true;
    for _ in 0..120 {
        assert!(!step(&mut world, &inputs).iter().any(|event| matches!(event, Event::Bumped { .. })));
    }
    assert!(world.players[0].truck.pos.x > world.players[1].truck.pos.x + 60.0);
}

#[test]
fn everyone_has_cars_round_them_and_none_comes_where_someone_looks() {
    let mut world = World::new(1, Tuning::default());
    step(&mut world, &seated(&[1, 2]));
    // Member 2's truck goes to the far end of the city.
    let far = world.city.sites.iter().max_by(|a, b| {
        let from = |site: &friendshipping::city::Site| (site.yard.center() - world.city.start).length();
        from(a).total_cmp(&from(b))
    });
    let far = far.expect("a site").yard.center();
    world.players[1].truck.pos = far;
    world.seats[1].camera = world.camera_target(1);
    let inputs = seated(&[1, 2]);
    let mut known: BTreeSet<u32> = world.traffic.cars.iter().map(|car| car.id).collect();
    for _ in 0..600 {
        step(&mut world, &inputs);
        for car in &world.traffic.cars {
            if known.insert(car.id) {
                for seat in 0..2 {
                    let view = world.view(seat);
                    let inside = Rect::new(view.x - CAR_HALF.x, view.y - CAR_HALF.x, view.w + 28.0, view.h + 28.0);
                    assert!(!inside.contains(car.pos), "car {} came where seat {seat} looks", car.id);
                }
            }
        }
    }
    let most = world.tuning.traffic.most as usize;
    assert!(world.traffic.cars.len() <= most);
    for at in 0..2 {
        let truck = world.players[at].truck.pos;
        let near = world.traffic.cars.iter().filter(|car| (car.pos - truck).length() < 28.0 * CELL).count();
        assert!(near >= 25, "{near} cars round truck {}", at + 1);
    }
}

#[test]
fn a_bot_delivers_for_a_member_who_is_away_at_half_the_pay() {
    let mut world = World::new(1, Tuning::default());
    step(&mut world, &seated(&[1, 2, 3]));
    let inputs = seated(&[1]);
    let mut delivered = BTreeSet::new();
    let mut carried = [None; MEMBERS];
    for _ in 0..8 * 60 * 60 {
        for event in step(&mut world, &inputs) {
            if let Event::Delivered { member, site, pay, .. } = event {
                assert!(member == 2 || member == 3, "member 1 stands still");
                let load = carried[usize::from(member) - 1].expect("a load");
                let full = friendshipping::goods::pay(&world.city, &load, site, friendshipping::truck::Vehicle::Truck, &world.tuning.loads).expect("pay");
                assert_eq!(pay, (full as f32 * 0.5).round() as u32);
                delivered.insert(member);
            }
        }
        for (carried, player) in carried.iter_mut().zip(&world.players) {
            *carried = player.haul.cargo;
        }
        if delivered.len() == 2 {
            assert!(world.players[1].haul.money > 0 && world.players[2].haul.money > 0);
            return;
        }
    }
    panic!("not both bots delivered in eight minutes: {delivered:?}");
}

#[test]
fn no_bot_drives_while_no_one_is_in_it_but_the_others_name_it_one() {
    let mut world = World::new(1, Tuning::default());
    step(&mut world, &seated(&[1, 2]));
    let inputs = seated(&[1]);
    step(&mut world, &inputs);
    assert_eq!(world.name(1), "TRUCK 2 (BOT)");
    let shown = texts(&world, 0);
    assert!(shown.contains(&"TRUCK 2 (BOT)".to_string()), "{shown:?}");
    assert!(shown.contains(&"TRUCK 1 - 1 PLAYER - BANK $0".to_string()), "{shown:?}");
}

/// Eight hands on the keys at random, who come and go and change seats.
struct Crowd {
    rng: Rng,
    inputs: Vec<Input>,
}

impl Crowd {
    fn new(seed: u64) -> Crowd {
        Crowd { rng: Rng::new(seed), inputs: seated(&[1]) }
    }

    fn next(&mut self) -> &[Input] {
        for seat in 0..SEATS {
            if self.rng.chance(1.0 / 300.0) {
                let member = self.rng.range_i32(0, MEMBERS as i32 + 1) as u8;
                let taken = self.inputs.iter().any(|input| !input.away && input.member == member);
                self.inputs[seat] = if member == 0 || taken { Input::AWAY } else { idle(member) };
            }
            let input = &mut self.inputs[seat];
            if input.away || !self.rng.chance(0.05) {
                continue;
            }
            match self.rng.index(15) {
                0..=3 => input.up = !input.up,
                4 => input.down = !input.down,
                5 => input.left = !input.left,
                6 => input.right = !input.right,
                7 => input.a = !input.a,
                8 => input.b = !input.b,
                9 => input.digit_5 = !input.digit_5,
                10 => input.digit_7 = !input.digit_7,
                11 => input.digit_9 = !input.digit_9,
                12 => input.digit_6 = !input.digit_6,
                13 => input.digit_0 = !input.digit_0,
                _ => input.start = !input.start,
            }
        }
        &self.inputs
    }
}

#[test]
fn a_crowd_that_comes_and_goes_breaks_nothing_and_runs_the_same_twice() {
    let looks = std::thread::scope(|scope| {
        let runs = [1, 2, 3, 4].map(|seed| {
            scope.spawn(move || {
                let run = |checks: bool| {
                    let mut world = World::new(seed, Tuning::default());
                    world.bank = 5000;
                    for player in &mut world.players {
                        player.haul.money = 9000;
                    }
                    let mut crowd = Crowd::new(seed);
                    for at in 0..3600 {
                        let mut events = Vec::new();
                        world.step_players(crowd.next(), &mut events);
                        if checks && let Err(error) = world.check_invariants() {
                            panic!("seed {seed}, step {at}: {error}");
                        }
                        for player in &world.players {
                            let (all, bot) = (player.haul, player.by_bot);
                            assert!(bot.earned <= all.earned && bot.deliveries <= all.deliveries && bot.distance <= player.distance);
                        }
                    }
                    world
                };
                let (once, again) = (run(true), run(false));
                assert!(once == again, "seed {seed} differs");
                assert!(once.here().len() > 8, "a crowd: {}", once.here().len());
                assert!(once.players.iter().any(|player| player.garage != Garage::default()), "someone bought something");
                (once.players.iter().any(|player| player.looks != Looks::default()), once.goods.docks.iter().any(|dock| dock.level > 0))
            })
        });
        runs.map(|run| run.join().expect("a run"))
    });
    assert!(looks.iter().any(|run| run.0) && looks.iter().any(|run| run.1), "a look, and a level: {looks:?}");
}

#[test]
fn a_save_has_everyone_and_goes_on_with_whoever_opens_it() {
    let mut world = World::new(1, Tuning::default());
    let mut crowd = Crowd::new(9);
    for _ in 0..1800 {
        world.step_players(crowd.next(), &mut Vec::new());
    }
    world.players[3].haul.money = 500;
    world.bank = 40;
    let save = world.save().expect("a save");
    let size = save.json().len();
    println!("a save of {} members: {size} bytes", world.here().len());
    assert!(size < 32 * 1024, "{size} bytes");
    let mut loaded = World::load(7, Tuning::default(), &save).expect("it loads");
    assert_eq!(loaded.save().expect("a save").json(), save.json(), "the same again");
    assert_eq!(loaded.bank, 40);
    // Member 4 opens it: the others who were in it have bots.
    step(&mut loaded, &seated(&[4]));
    assert_eq!(loaded.players[3].haul.money, 500);
    assert_eq!(loaded.seat_of(3), Some(0));
    assert_eq!(loaded.name(3), "TRUCK 4");
    assert!(loaded.view(0).contains(loaded.players[3].truck.pos));
    for at in loaded.here().into_iter().filter(|&at| at != 3) {
        assert!(loaded.players[at].autosteer.is_some(), "a bot for member {}", at + 1);
    }
}

#[test]
fn a_save_that_is_not_the_game_s_is_an_error() {
    let city = City::load();
    assert!(!city.sites.is_empty());
    assert!(World::load(1, Tuning::default(), &Save::of(&"no world")).is_err());
}

#[test]
fn a_shared_world_made_in_v0_3_opens_with_its_own_tuning_and_what_came_since() {
    let old: Tuning = parse_tuning(TUNING_V0_3).expect("v0.3's tuning");
    let new = Tuning::default();
    // What v0.3 had not is as `tuning.toml` has it, and never a zero.
    assert_eq!(old.garage, new.garage);
    let added = |tuning: &Tuning| {
        let loads = &tuning.loads;
        [loads.semi_pay, loads.neglect_after, loads.neglect, loads.neglect_max, loads.pace]
    };
    assert_eq!(added(&old), added(&new));
    assert!(added(&old).iter().all(|&number| number > 0.0));
    assert_eq!((&old.looks, &old.bank), (&new.looks, &new.bank));

    let mut world = World::new(1, old);
    for _ in 0..600 {
        world.step_players(&seated(&[1, 2]), &mut Vec::new());
        world.check_invariants().expect("a sound world");
    }
}

#[test]
fn a_world_of_v0_4_opens_with_everything_everyone_had() {
    let old: Tuning = parse_tuning(TUNING_V0_4).expect("v0.4's tuning");
    assert_eq!((&old.looks, &old.bank), (&Tuning::default().looks, &Tuning::default().bank));
    let save = read_save::<World>(SAVE_V0_4).expect("a save");
    let mut world = load_save::<World>(1, old, &save).expect("it loads");
    world.check_invariants().expect("a sound world");
    let had: Vec<(u32, u32, Family)> = world.players[..3].iter().map(|player| (player.haul.money, player.given, player.cab)).collect();
    assert_eq!(had, [(4200, 200, Family::Terracotta), (300, 200, Family::Lilac), (131, 0, Family::Teal)]);
    assert_eq!(world.bank, 400);
    let parts = Garage { semi: true, engine: 2, tires: 1, brakes: 0 };
    assert_eq!(world.players[0].garage, parts);
    // And nothing of what came since.
    assert!(world.players.iter().all(|player| player.looks == Looks::default()));
    assert!(world.goods.docks.iter().all(|dock| dock.level == 0));
    assert!(world.players.iter().all(|player| player.by_bot == BotWork::default()));
    assert_eq!(world.players[0].own_loads(), 1);
    for _ in 0..600 {
        world.step_players(&seated(&[1, 2]), &mut Vec::new());
        world.check_invariants().expect("a sound world");
    }
}
