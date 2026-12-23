//! The delivery board, build step 7: what `start` opens, its rows with an
//! empty truck and a loaded one, moving the mark and picking, what still
//! drives the truck meanwhile, and its drawing.

mod common;

use engine::prelude::*;
use friendshipping::board::Row;
use friendshipping::city::{CELL, City, SiteId};
use friendshipping::goods::{self, GoodsKind, Load};
use friendshipping::palette::PaletteName;
use friendshipping::truck::{Truck, Vehicle};
use friendshipping::{Event, Tuning, World};

const DF1: SiteId = SiteId::pickup(1);
const DF2: SiteId = SiteId::pickup(2);
const RF1: SiteId = SiteId::dropoff(1);
const RF2: SiteId = SiteId::dropoff(2);

/// Two pickups on the left, DF 1 over DF 2, and two drop-offs on the right,
/// RF 1 over RF 2.
fn town() -> City {
    let rows = [
        "S.........",
        ".pp.aa.rr.",
        ".WW.aa.WW.",
        "..........",
        ".pp.cc.rr.",
        ".WW.cc.WW.",
        "..........",
    ];
    common::city(&rows.map(String::from))
}

/// The town with a type A load at DF 1 and a type B load for RF 1 at DF 2, and
/// no traffic.
fn in_town() -> World {
    let mut tuning = Tuning::default();
    tuning.traffic.count = 0;
    tuning.loads.pace = 160.0;
    let mut world = World::in_city(1, tuning, town());
    world.goods.docks[0].load = Some(load(&mut world, DF1, None));
    world.goods.docks[1].load = Some(load(&mut world, DF2, Some(RF1)));
    world
}

fn load(world: &mut World, from: SiteId, to: Option<SiteId>) -> Load {
    Load {
        id: world.goods.ids.next_id(),
        kind: if to.is_some() { GoodsKind::B } else { GoodsKind::A },
        from,
        to,
        rarity: 0.0,
        made: 0,
        waited: 0,
    }
}

const START: Input = Input { start: true, ..Input::NONE };
const UP: Input = Input { up: true, ..Input::NONE };
const DOWN: Input = Input { down: true, ..Input::NONE };

/// A press of `input` for one step and a step with nothing held, checked; the
/// events.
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

/// The texts of the board's line `id`, 0 its title and the names of its
/// columns.
fn texts(world: &World, id: u32) -> Vec<String> {
    (drawn(world).tagged("board"))
        .filter(|command| command.tag.is_some_and(|tag| tag.id == id))
        .filter_map(|command| match &command.op {
            Op::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn an_empty_truck_s_board_has_every_pickup_with_its_load_s_pay_and_way() {
    let world = in_town();
    let rows = world.board_rows(0);
    assert_eq!(rows.iter().map(|row| row.site).collect::<Vec<_>>(), [DF1, DF2]);
    let tuning = &world.tuning.loads;
    let away = |site| world.city.route(world.players[0].truck.pos, vec2(1.0, 0.0), site).expect("a way").length();
    let haul = |from, to| world.city.route_length(from, to).expect("a road");
    let pay = |row: &Row, to| goods::pay(&world.city, &row.load.expect("a load"), to, Vehicle::Truck, tuning).expect("pay");

    // Type A: from the nearer drop-off to the farther.
    let (near, far) = (haul(DF1, RF1), haul(DF1, RF2));
    assert!(near < far);
    assert_eq!(rows[0].cells, Some((away(DF1) + near, away(DF1) + far)));
    assert_eq!(rows[0].pay, Some((pay(&rows[0], RF1), pay(&rows[0], RF2))));
    // Type B: its own only.
    let cells = away(DF2) + haul(DF2, RF1);
    assert_eq!(rows[1].cells, Some((cells, cells)));
    assert_eq!(rows[1].pay, Some((pay(&rows[1], RF1), pay(&rows[1], RF1))));
    // The time is the way at the tuning's pace, half a second a cell here.
    assert_eq!(world.reckon(cells), (cells as f32 * CELL / 160.0).round() as u32);
}

#[test]
fn a_loaded_truck_s_board_has_the_drop_offs_that_take_the_load() {
    let mut world = in_town();
    let a = world.goods.docks[0].load.take().expect("a load");
    world.players[0].haul.cargo = Some(a);
    let rows = world.board_rows(0);
    assert_eq!(rows.iter().map(|row| row.site).collect::<Vec<_>>(), [RF1, RF2]);
    for row in &rows {
        let pay = goods::pay(&world.city, &a, row.site, Vehicle::Truck, &world.tuning.loads).expect("pay");
        assert_eq!(row.pay, Some((pay, pay)));
        let truck = &world.players[0].truck;
        let cells = world.city.route(truck.pos, truck.forward(), row.site).expect("a way").length();
        assert_eq!(row.cells, Some((cells, cells)), "from the truck, not the pickup");
    }
    let b = world.goods.docks[1].load.take();
    world.players[0].haul.cargo = b;
    assert_eq!(world.board_sites(0), [RF1], "type B has one");
}

#[test]
fn start_opens_the_board_on_the_target_and_start_again_changes_nothing() {
    let mut world = in_town();
    world.players[0].target = Some(DF2);
    assert!(texts(&world, 0).is_empty(), "closed");
    assert_eq!(tap(&mut world, START), []);
    assert_eq!(world.seats[0].board, Some(DF2));
    assert_eq!(tap(&mut world, START), []);
    assert_eq!((world.seats[0].board, world.players[0].target), (None, Some(DF2)));
}

#[test]
fn up_and_down_move_the_mark_round_and_start_picks_it() {
    let mut world = in_town();
    tap(&mut world, START);
    for (input, at) in [(DOWN, DF2), (DOWN, DF1), (UP, DF2), (UP, DF1), (DOWN, DF2)] {
        assert_eq!(tap(&mut world, input), []);
        assert_eq!(world.seats[0].board, Some(at));
        assert_eq!(world.players[0].target, Some(DF1), "not yet");
    }
    assert_eq!(tap(&mut world, START), [Event::TargetChanged { member: 1, target: Some(DF2) }]);
    assert_eq!((world.seats[0].board, world.players[0].target), (None, Some(DF2)));
}

#[test]
fn a_digit_picks_its_row_while_the_board_is_open_and_the_palette_when_not() {
    let two = Input { digit_2: true, ..Input::NONE };
    let mut world = in_town();
    let palette = world.players[0].palette;
    tap(&mut world, START);
    assert_eq!(tap(&mut world, two), [Event::TargetChanged { member: 1, target: Some(DF2) }]);
    assert_eq!((world.seats[0].board, world.players[0].palette), (None, palette));
    tap(&mut world, two);
    assert_eq!(world.players[0].palette, PaletteName::ALL[1]);
    // A digit past the last row is no row's, nor the cab's.
    let cab = world.players[0].cab;
    tap(&mut world, START);
    assert_eq!(tap(&mut world, Input { digit_6: true, ..Input::NONE }), []);
    assert_eq!((world.seats[0].board.is_some(), world.players[0].cab), (true, cab));
}

#[test]
fn the_auto_steer_keeps_the_wheel_while_the_mark_moves() {
    let mut world = in_town();
    tap(&mut world, Input { b: true, ..Input::NONE });
    tap(&mut world, START);
    tap(&mut world, DOWN);
    tap(&mut world, UP);
    assert!(world.players[0].autosteer.is_some());
    let events = tap(&mut world, Input { left: true, ..Input::NONE });
    assert_eq!(common::facts(events), [Event::AutoSteer { member: 1, on: false }], "Left still takes it");
}

#[test]
fn up_does_not_drive_while_the_board_is_open_and_left_steers() {
    let mut world = World::in_city(1, in_town().tuning, common::open_lot());
    // The open lot has no site, so no board: `start` does nothing there.
    tap(&mut world, START);
    assert_eq!(world.seats[0].board, None);

    let mut world = in_town();
    tap(&mut world, START);
    for _ in 0..30 {
        world.step(&UP, &mut Vec::new());
    }
    assert_eq!(world.players[0].truck.speed(), 0.0);
    world.players[0].truck.velocity = vec2(150.0, 0.0);
    let heading = world.players[0].truck.heading;
    world.step(&Input { left: true, ..Input::NONE }, &mut Vec::new());
    assert!(world.players[0].truck.heading < heading);
    // Closed again, Up held is the throttle.
    world.players[0].truck.velocity = Vec2::ZERO;
    tap(&mut world, START);
    for _ in 0..30 {
        world.step(&UP, &mut Vec::new());
    }
    assert!(world.players[0].truck.speed() > 10.0);
}

#[test]
fn a_board_open_as_the_truck_loads_turns_to_the_drop_offs() {
    let mut world = in_town();
    tap(&mut world, START);
    let yard = world.city.site(DF1).expect("DF 1").yard;
    world.players[0].truck = Truck::parked(yard.center(), 0.0);
    tap(&mut world, Input::NONE);
    assert!(world.players[0].haul.cargo.is_some());
    let sites = world.board_sites(0);
    assert_eq!(sites, [RF1, RF2]);
    assert_eq!(sites[world.board_mark(0, 0, &sites)], RF1, "the GPS's new target is marked");
    tap(&mut world, DOWN);
    tap(&mut world, START);
    assert_eq!(world.players[0].target, Some(RF2));
}

#[test]
fn the_board_says_what_its_rows_hold() {
    let mut world = in_town();
    world.players[0].target = Some(DF2);
    if let Some(load) = &mut world.goods.docks[1].load {
        // Past the first minute by a minute and a half, at a tenth a minute.
        load.waited = 150 * 60;
    }
    world.seats[0].board = Some(DF2);
    let rows = world.board_rows(0);
    let (least, most) = rows[0].pay.expect("pay");
    let (near, far) = rows[0].cells.expect("cells");
    let time = |cells| format!("0:{:02}", world.reckon(cells));
    assert_eq!(texts(&world, 0)[0], "PICK A LOAD - UP/DOWN ENTER OR 1-2");
    assert_eq!(
        texts(&world, 1),
        ["1", "DF 1", "ANY RF", &format!("${least}-${most}"), "", &format!("{near}-{far}"), &format!("{}-{}", time(near), time(far))]
    );
    let (pay, cells) = (rows[1].pay.expect("pay").0, rows[1].cells.expect("cells").0);
    assert_eq!(texts(&world, 2), ["2", "DF 2", "RF 1", &format!("${pay}"), "+15%", &cells.to_string(), &time(cells)]);
    // The marked row has a bar behind it, and the keys and the speed give way.
    let bars = |id| (drawn(&world).tagged("board")).filter(|command| command.tag.is_some_and(|tag| tag.id == id)).count();
    assert_eq!(bars(2), bars(1) + 1);
    assert!(drawn(&world).tagged("hud").all(|command| command.tag.is_some_and(|tag| ![2, 4, 16].contains(&tag.id))));

    world.goods.docks[1].load = None;
    world.goods.docks[1].restock = 90;
    assert_eq!(texts(&world, 2), ["2", "DF 2", "NEXT LOAD IN 2 S"]);

    let carried = world.goods.docks[0].load.take();
    world.players[0].haul.cargo = carried;
    assert_eq!(texts(&world, 0)[0], "DELIVER TO - UP/DOWN ENTER OR 1-2");
    assert_eq!(texts(&world, 1).len(), 5);
}

#[test]
fn an_open_board_scales_for_a_window_in_the_city_and_stays_on_the_canvas() {
    let mut world = World::new(1, Tuning::default());
    for dock in &mut world.goods.docks {
        if let Some(load) = &mut dock.load {
            load.waited = 3600 * 60;
        }
    }
    world.seats[0].board = Some(DF1);
    let list = drawn(&world);
    assert_eq!(list.first_unscaled().map(|command| format!("{command:?}")), None);
    assert_eq!(world.board_rows(0).len(), 6);
    // No text runs into the next column, with every bonus at its most.
    for id in 1..=6 {
        let mut ends = f32::MIN;
        for command in list.tagged("board").filter(|command| command.tag.is_some_and(|tag| tag.id == id)) {
            if let Op::Text { pos, text, .. } = &command.op {
                assert!(pos.x >= ends + 8.0 || text.is_empty(), "row {id}: {text} at {} after {ends}", pos.x);
                ends = ends.max(pos.x + text.len() as f32 * 16.0);
            }
        }
        assert!(ends < 1112.0, "row {id} ends at {ends}");
    }
}

#[test]
fn a_run_that_uses_the_board_is_the_same_every_time_and_goes_on_from_a_snapshot() {
    let script = Script::parse_inline("up:60 start down:2 wait:3 down:2 start b wait:300 start wait:20 4 wait:60").expect("a valid script");
    let run = Run::<World>::new(1, Tuning::default(), script);
    check_determinism(&run).expect("the run is the same twice");
    check_restore(&run).expect("the run goes on from a snapshot");
}
