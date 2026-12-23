//! The garage: what the key 9 opens, buying the semi and the parts, what each
//! part does to the driving, the key 5 with and without the semi, what a save
//! and an old save have, and its drawing.

mod common;

use engine::prelude::*;
use friendshipping::city::City;
use friendshipping::garage::{Garage, Item, LEVELS, Page, Part};
use friendshipping::looks::Paint;
use friendshipping::goods::{Goods, Haul};
use friendshipping::palette::{Family, PaletteName};
use friendshipping::players::Player;
use friendshipping::truck::{Rig, Truck, Vehicle};
use friendshipping::{Event, Tuning, World};
use serde::Serialize;

const TRUCK: Item = Item::Vehicle(Vehicle::Truck);
const SEMI: Item = Item::Vehicle(Vehicle::Semi);
const ENGINE: Item = Item::Part(Part::Engine);
const TIRES: Item = Item::Part(Part::Tires);
const BRAKES: Item = Item::Part(Part::Brakes);

const NINE: Input = Input { digit_9: true, ..Input::NONE };
const START: Input = Input { start: true, ..Input::NONE };
const UP: Input = Input { up: true, ..Input::NONE };
const DOWN: Input = Input { down: true, ..Input::NONE };

/// A long straight road with no traffic, and a truck with `money` on it.
fn on_the_road(money: u32) -> World {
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
    world.players[0].haul.money = money;
    world
}

/// A press of `input` and its release.
fn tap(world: &mut World, input: Input) -> Vec<Event> {
    let mut events = Vec::new();
    for input in [input, Input::NONE] {
        world.step(&input, &mut events);
        if let Err(error) = world.check_invariants() {
            panic!("{error}");
        }
    }
    common::facts(events)
}

fn drawn(world: &World) -> DrawList {
    let mut list = DrawList::new();
    world.draw(&mut list);
    list
}

fn texts(world: &World) -> Vec<String> {
    (drawn(world).tagged("garage"))
        .filter_map(|command| match &command.op {
            Op::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_new_player_has_the_small_truck_and_buys_the_semi() {
    let mut world = on_the_road(2600);
    assert_eq!(world.players[0].garage, Garage::default());
    assert_eq!(tap(&mut world, NINE), []);
    assert_eq!(world.seats[0].garage, Some(SEMI), "the semi is marked while it is not theirs");
    let events = tap(&mut world, START);
    let bought = Event::Bought { member: 1, item: SEMI, price: 2500, money: 100 };
    assert_eq!(common::facts(events), [bought.clone(), Event::VehicleChanged { member: 1, vehicle: Vehicle::Semi }]);
    assert!(World::saves(&bought), "a game played alone is saved then");
    assert_eq!(world.players[0].truck.rig, Rig::Bobtail);
    assert_eq!((world.players[0].garage.semi, world.players[0].haul.money), (true, 100));
    // Again: it is theirs and driven, so nothing.
    assert_eq!(tap(&mut world, START), []);
    // Back to the small truck, which costs nothing.
    tap(&mut world, UP);
    assert_eq!(tap(&mut world, START), [Event::VehicleChanged { member: 1, vehicle: Vehicle::Truck }]);
    assert_eq!(world.players[0].haul.money, 100);
    tap(&mut world, NINE);
    assert_eq!(world.seats[0].garage, None);
}

#[test]
fn nothing_is_bought_without_the_money_for_it() {
    for (item, price) in [(SEMI, 2500), (ENGINE, 500), (TIRES, 500), (BRAKES, 500)] {
        let mut world = on_the_road(price - 1);
        world.seats[0].garage = Some(item);
        assert_eq!(tap(&mut world, START), [], "{item:?}");
        assert_eq!((world.players[0].garage, world.players[0].haul.money), (Garage::default(), price - 1));
        world.players[0].haul.money = price;
        let bought = Event::Bought { member: 1, item, price, money: 0 };
        assert_eq!(tap(&mut world, START).first(), Some(&bought));
    }
}

#[test]
fn a_part_has_three_levels_each_at_its_price_and_no_more() {
    for (item, part) in [(ENGINE, Part::Engine), (TIRES, Part::Tires), (BRAKES, Part::Brakes)] {
        let mut world = on_the_road(10_000);
        world.seats[0].garage = Some(item);
        for (level, price) in (1..).zip([500, 1200, 2500]) {
            let before = world.players[0].haul.money;
            let events = tap(&mut world, START);
            assert_eq!(common::facts(events), [Event::Bought { member: 1, item, price, money: before - price }]);
            assert_eq!(world.players[0].garage.level(part), level);
        }
        assert_eq!(tap(&mut world, START), [], "full");
        assert_eq!(world.players[0].haul.money, 10_000 - 4200);
        assert_eq!(world.players[0].garage.price(item, &world.tuning.garage), None);
    }
}

#[test]
fn a_held_button_buys_once() {
    let mut world = on_the_road(10_000);
    world.seats[0].garage = Some(ENGINE);
    for _ in 0..60 {
        world.step(&START, &mut Vec::new());
    }
    assert_eq!(world.players[0].garage.engine, 1);
}

#[test]
fn up_down_and_the_digits_move_the_mark_and_do_nothing_else_while_it_is_open() {
    let mut world = on_the_road(0);
    world.players[0].garage.semi = true;
    let (palette, cab) = (world.players[0].palette, world.players[0].cab);
    let start = world.players[0].truck.pos;
    tap(&mut world, NINE);
    assert_eq!(world.seats[0].garage, Some(ENGINE), "the parts, for one who has the semi");
    let mut seen = Vec::new();
    for _ in 0..6 {
        tap(&mut world, DOWN);
        seen.extend(world.seats[0].garage);
    }
    assert_eq!(seen, [TIRES, BRAKES, Item::Page(Page::Colors), TRUCK, SEMI, ENGINE]);
    tap(&mut world, UP);
    assert_eq!(world.seats[0].garage, Some(SEMI));
    let digits = [
        Input { digit_1: true, ..Input::NONE },
        Input { digit_2: true, ..Input::NONE },
        Input { digit_3: true, ..Input::NONE },
        Input { digit_4: true, ..Input::NONE },
        Input { digit_5: true, ..Input::NONE },
    ];
    for (digit, item) in digits.into_iter().zip(Item::ALL) {
        assert_eq!(tap(&mut world, digit), [], "{item:?}");
        assert_eq!(world.seats[0].garage, Some(item));
    }
    assert_eq!(tap(&mut world, Input { digit_6: true, ..Input::NONE }), []);
    assert_eq!(world.seats[0].garage, Some(Item::Paint(Paint::Lime)), "the next page, and not the cab");
    assert_eq!((world.players[0].palette, world.players[0].cab), (palette, cab));
    // Up is the menu's, not the throttle.
    for _ in 0..60 {
        world.step(&UP, &mut Vec::new());
    }
    assert_eq!(world.players[0].truck.pos, start);
}

#[test]
fn the_garage_and_the_board_are_never_open_together() {
    let mut world = on_the_road(0);
    tap(&mut world, START);
    assert!(world.seats[0].board.is_some());
    tap(&mut world, NINE);
    assert!(world.seats[0].board.is_none() && world.seats[0].garage.is_some());
    // `start` is the garage's while it is open.
    tap(&mut world, START);
    assert!(world.seats[0].board.is_none() && world.seats[0].garage.is_some());
    tap(&mut world, NINE);
    tap(&mut world, START);
    assert!(world.seats[0].board.is_some() && world.seats[0].garage.is_none());
}

#[test]
fn the_key_5_opens_the_garage_at_the_semi_until_it_is_bought() {
    let mut world = on_the_road(0);
    let five = Input { digit_5: true, ..Input::NONE };
    assert_eq!(tap(&mut world, five), []);
    assert_eq!((world.seats[0].garage, world.players[0].truck.rig), (Some(SEMI), Rig::Truck));
    tap(&mut world, NINE);
    world.players[0].garage.semi = true;
    assert_eq!(tap(&mut world, five), [Event::VehicleChanged { member: 1, vehicle: Vehicle::Semi }]);
    assert_eq!(world.seats[0].garage, None);
}

#[test]
fn a_semi_bought_on_the_move_is_theirs_and_driven_once_they_stop() {
    let mut world = on_the_road(2500);
    for _ in 0..120 {
        world.step(&UP, &mut Vec::new());
    }
    world.seats[0].garage = Some(SEMI);
    let events = tap(&mut world, START);
    assert_eq!(common::facts(events), [Event::Bought { member: 1, item: SEMI, price: 2500, money: 0 }]);
    assert_eq!(world.players[0].truck.rig, Rig::Truck);
    assert!(texts(&world).contains(&"YOURS - STOP TO CHANGE".to_string()));
    world.players[0].truck.velocity = Vec2::ZERO;
    assert!(texts(&world).contains(&"YOURS - ENTER TO DRIVE".to_string()));
    assert_eq!(tap(&mut world, START), [Event::VehicleChanged { member: 1, vehicle: Vehicle::Semi }]);
}

/// The world of `on_the_road` with these parts, after `input` for `steps`.
fn driven(garage: Garage, speed: f32, input: Input, steps: u32) -> World {
    let mut world = on_the_road(0);
    world.players[0].garage = garage;
    world.players[0].truck.velocity = vec2(speed, 0.0);
    for _ in 0..steps {
        world.step(&input, &mut Vec::new());
        world.check_invariants().expect("a world that holds");
    }
    world
}

#[test]
fn each_part_makes_the_truck_better_at_what_it_is_for() {
    let new = Garage::default();
    let best = LEVELS as u8;
    // The engine: 15% more speed after a long run, and farther in the first second.
    let engine = Garage { engine: best, ..new };
    let speed = |garage| driven(garage, 0.0, UP, 60 * 20).players[0].truck.speed();
    assert!((speed(engine) / speed(new) - 1.15).abs() < 0.01, "{} and {}", speed(engine), speed(new));
    let first = |garage| driven(garage, 0.0, UP, 60).players[0].distance;
    assert!(first(engine) > first(new) * 1.1);

    // The brakes: a shorter way to a stop.
    let brakes = Garage { brakes: best, ..new };
    let stop = |garage| driven(garage, 300.0, DOWN, 30).players[0].distance;
    assert!(stop(brakes) < stop(new) * 0.95, "{} and {}", stop(brakes), stop(new));

    // The tires: a turn slides less.
    let tires = Garage { tires: best, ..new };
    let slide = |garage| driven(garage, 250.0, Input { up: true, right: true, ..Input::NONE }, 20).players[0].truck.slide();
    assert!(slide(tires) < slide(new) * 0.95, "{} and {}", slide(tires), slide(new));

    // And nothing else: a new truck drives by the table as it is.
    let tuning = Tuning::default();
    assert_eq!(new.driving(&tuning.truck, &tuning.garage), tuning.truck);
    assert_eq!(new.driver(&tuning.driver, &tuning.garage), tuning.driver);
}

#[test]
fn the_parts_fit_the_semi_and_the_auto_steer_drives_by_them() {
    let mut world = on_the_road(0);
    world.players[0].garage = Garage { semi: true, engine: 2, tires: 1, brakes: 3 };
    world.players[0].truck = Truck::parked_as(Rig::Bobtail, world.city.start, 0.0);
    let (driving, base) = (world.driving(0), &world.tuning.bobtail);
    assert!((driving.max_speed / base.max_speed - 1.10).abs() < 1e-4);
    assert!((driving.grip / base.grip - 1.05).abs() < 1e-4);
    assert!((driving.brake / base.brake - 1.15).abs() < 1e-4);
    assert!((world.driver(0).cruise / world.tuning.driver.cruise - 1.10).abs() < 1e-4);
    assert!((world.driver(0).corner / world.tuning.driver.corner - 1.05).abs() < 1e-4);
    // Another player's truck is as it was.
    assert_eq!(world.driving(1), world.tuning.truck);

    // Down the long road it drives faster than it did new.
    let reach = |engine| {
        let mut world = on_the_road(0);
        world.players[0].garage.engine = engine;
        world.players[0].target = Some(friendshipping::city::SiteId::dropoff(1));
        world.players[0].autosteer = Some(Default::default());
        (0..60 * 15).map(|_| {
            world.step(&Input::NONE, &mut Vec::new());
            world.players[0].truck.speed()
        })
        .fold(0.0, f32::max)
    };
    assert!(reach(3) > reach(0) * 1.1, "{} and {}", reach(3), reach(0));
}

#[test]
fn a_save_keeps_what_was_bought() {
    let mut world = World::new(1, Tuning::default());
    world.players[0].seen = true;
    let mine = Garage { semi: true, engine: 3, tires: 1, brakes: 2 };
    world.players[0].garage = mine;
    let loaded = World::load(2, Tuning::default(), &world.save().expect("a save")).expect("it loads");
    assert_eq!(loaded.players[0].garage, mine);
    assert_eq!(loaded.players[1].garage, Garage::default());
}

#[test]
fn who_played_before_the_garage_keeps_the_semi_and_a_new_member_does_not_have_it() {
    #[derive(Serialize)]
    struct OldPlayer {
        seen: bool,
        truck: Truck,
        cab: Family,
        palette: PaletteName,
        haul: Haul,
        given: u32,
        target: Option<friendshipping::city::SiteId>,
        distance: f64,
        bumps: u32,
    }
    #[derive(Serialize)]
    struct OldKept {
        players: Vec<OldPlayer>,
        goods: Goods,
        bank: u32,
    }
    let mut world = World::new(1, Tuning::default());
    world.players[0].seen = true;
    world.players[0].haul.money = 900;
    // Member 2 left theirs in the semi.
    world.players[1].seen = true;
    world.players[1].truck.rig = Rig::Bobtail;
    let old = |player: &Player| OldPlayer {
        seen: player.seen,
        truck: player.truck,
        cab: player.cab,
        palette: player.palette,
        haul: player.haul,
        given: player.given,
        target: player.target,
        distance: player.distance,
        bumps: player.bumps,
    };
    let save = Save::of(&OldKept {
        players: world.players.iter().map(old).collect(),
        goods: world.goods.clone(),
        bank: 0,
    });
    let loaded = World::load(1, Tuning::default(), &save).expect("it loads");
    let semis: Vec<bool> = loaded.players.iter().map(|player| player.garage.semi).collect();
    assert_eq!(semis[..3], [true, true, false]);
    assert_eq!(loaded.players[1].truck.rig, Rig::Bobtail);
    assert_eq!((loaded.players[0].haul.money, loaded.players[0].garage.engine), (900, 0));
}

#[test]
fn a_member_buys_with_their_own_money_for_their_own_truck() {
    let mut world = World::in_city(1, Tuning::default(), City::load());
    let seat = |member, input: Input| Input { member, ..input };
    world.step_players(&[seat(1, Input::NONE), seat(2, Input::NONE)], &mut Vec::new());
    world.players[0].haul.money = 1000;
    world.players[1].haul.money = 1000;
    world.seats[1].garage = Some(ENGINE);
    let mut events = Vec::new();
    world.step_players(&[seat(1, Input::NONE), seat(2, START)], &mut events);
    assert!(events.contains(&Event::Bought { member: 2, item: ENGINE, price: 500, money: 500 }), "{events:?}");
    assert_eq!((world.players[0].garage.engine, world.players[0].haul.money), (0, 1000));
    // Their bot drives with it once they leave, and they find it closed.
    world.step_players(&[seat(1, Input::NONE), Input::AWAY], &mut Vec::new());
    assert!(world.players[1].autosteer.is_some() && world.driving(1).max_speed > world.driving(0).max_speed);
    world.step_players(&[seat(1, Input::NONE), seat(2, Input::NONE)], &mut Vec::new());
    assert_eq!(world.seats[1].garage, None);
}

#[test]
fn it_is_drawn_on_the_canvas_with_prices_levels_and_what_is_missing() {
    let mut world = on_the_road(1700);
    world.players[0].garage = Garage { semi: false, engine: 1, tires: 0, brakes: 3 };
    world.seats[0].garage = Some(ENGINE);
    for palette in PaletteName::ALL {
        world.players[0].palette = palette;
        let list = drawn(&world);
        assert_eq!(list.first_unscaled().map(|command| format!("{command:?}")), None);
        assert_eq!(list.tagged("board").count(), 0);
        let panel = list.tagged("garage").find_map(|command| match &command.op {
            Op::RoundRect { rect, .. } => Some(*rect),
            _ => None,
        });
        let panel = panel.expect("the panel");
        assert!(World::view_from(Vec2::ZERO).contains_rect(panel) && !World::map_frame(true).overlaps(panel), "{panel:?}");
        for command in list.tagged("garage") {
            if let Op::Text { pos, text, .. } = &command.op {
                assert!(pos.x + text.len() as f32 * 16.0 <= panel.right(), "{text} runs out of the panel");
            }
        }
    }
    let shown = texts(&world);
    for text in [
        "GARAGE - YOU HAVE $1700 - ENTER BUYS - 9 CLOSES",
        "DRIVING",
        "LOADS PAY +25%",
        "$2500 NEED $800 MORE",
        "1 OF 3",
        "TOP SPEED AND PULL +10%",
        "$1200",
        "GRIP IN TURNS +5%",
        "$500",
        "BRAKING +15%",
        "FULL",
        "PAINT SHOP",
        "6 OR ENTER OPENS",
    ] {
        assert!(shown.contains(&text.to_string()), "{text}: {shown:?}");
    }
}
