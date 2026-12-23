//! The semi of the owner's sprite sheet, the second vehicle: its boxes, the
//! keys that change the vehicle and the cab's color, the trailer it hooks on
//! for a load and leaves with it, the room the trailer needs, how it is drawn
//! with each freight and as the bobtail.
//! `tests/autosteer.rs` drives it from every pickup to every drop-off.

mod common;

use engine::prelude::*;
use friendshipping::city::{CELL, City, SiteId};
use friendshipping::garage::Item;
use friendshipping::goods::{self, GoodsKind, Load};
use friendshipping::look::{Freight, Style};
use friendshipping::palette::Family;
use friendshipping::truck::{Rig, Truck, Vehicle};
use friendshipping::{Event, Tuning, World};

/// Ten cells by seven: DF 1's yard on top of its warehouse at the top left,
/// RF 1's at the top right and RF 2's at the bottom right, as in
/// `tests/deliveries.rs`.
fn town() -> City {
    let rows = [
        "S.........",
        ".pp.aa.rr.",
        ".WW.aa.WW.",
        "..........",
        ".bb.cc.rr.",
        ".bb.cc.WW.",
        "..........",
    ];
    common::city(&rows.map(String::from))
}

const DF1: SiteId = SiteId::pickup(1);
const RF1: SiteId = SiteId::dropoff(1);

/// A world in the town with no cars, its player in `vehicle`.
fn in_town(vehicle: Vehicle) -> World {
    let mut tuning = Tuning::default();
    tuning.traffic.count = 0;
    tuning.vehicle = vehicle;
    World::in_city(1, tuning, town())
}

/// The truck still in the middle of a site's yard, facing `heading`, as the
/// rig its vehicle is with the load it has.
fn park(world: &mut World, site: SiteId, heading: f32) {
    let yard = world.city.site(site).expect("the site").yard;
    let rig = Rig::of(world.players[0].truck.rig.vehicle(), world.players[0].haul.cargo.is_some());
    world.players[0].truck = Truck::parked_as(rig, yard.center(), heading);
    world.seats[0].camera = world.camera_target(0);
}

fn step_with(world: &mut World, input: Input) -> Vec<Event> {
    let mut events = Vec::new();
    world.step(&input, &mut events);
    if let Err(error) = world.check_invariants() {
        panic!("{error}");
    }
    common::facts(events)
}

fn step(world: &mut World) -> Vec<Event> {
    step_with(world, Input::NONE)
}

/// A press of the digit key `n`, and its release.
fn press_digit(world: &mut World, n: usize) -> Vec<Event> {
    let input = match n {
        5 => Input { digit_5: true, ..Input::NONE },
        6 => Input { digit_6: true, ..Input::NONE },
        _ => panic!("no key {n} in these tests"),
    };
    let mut events = step_with(world, input);
    events.extend(step(world));
    events
}

fn nose(truck: &Truck) -> Vec2 {
    truck.pos + truck.forward() * truck.half().x
}

fn load(to: Option<SiteId>) -> Load {
    Load {
        id: 0,
        kind: if to.is_some() { GoodsKind::B } else { GoodsKind::A },
        from: DF1,
        to,
        rarity: 0.1,
        made: 0,
        waited: 0,
    }
}

fn drawn(world: &World) -> DrawList {
    let mut list = DrawList::new();
    world.draw(&mut list);
    list
}

fn texts(world: &World) -> Vec<String> {
    (drawn(world).tagged("hud"))
        .filter_map(|command| match &command.op {
            Op::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_semi_is_the_sheet_s_size_and_its_nose_stays_put_as_its_trailer_comes_and_goes() {
    let semi = Truck::parked_as(Rig::Semi, vec2(500.0, 300.0), 0.7);
    assert_eq!(semi.body().half, vec2(56.0, 14.0), "112 by 28");
    assert_eq!(Truck::parked(vec2(0.0, 0.0), 0.0).body().half, vec2(30.0, 11.0), "the small truck, 60 by 22");
    let bobtail = semi.rigged(Rig::Bobtail);
    assert_eq!(bobtail.body().half, vec2(21.5, 12.0), "the tractor alone, 43 by 24");
    assert!((nose(&bobtail) - nose(&semi)).length() < 1e-3);
    assert!((bobtail.pos - semi.pos).length() > 34.0, "its middle is ahead of the semi's");
    let back = bobtail.rigged(Rig::Semi);
    assert!((back.pos - semi.pos).length() < 1e-3);
    assert_eq!(Rig::of(Vehicle::Semi, false), Rig::Bobtail);
    assert_eq!(Rig::of(Vehicle::Semi, true), Rig::Semi);
    assert_eq!(Rig::of(Vehicle::Truck, true), Rig::Truck);
}

#[test]
fn each_rig_drives_by_its_own_table() {
    let tuning = Tuning::default();
    assert_eq!(tuning.driving(Rig::Truck), &tuning.truck);
    assert_eq!(tuning.driving(Rig::Semi), &tuning.semi);
    assert_eq!(tuning.driving(Rig::Bobtail), &tuning.bobtail);
    // A semi with its trailer is slower to start and to stop than the small truck.
    assert!(tuning.semi.accel < tuning.truck.accel && tuning.semi.brake < tuning.truck.brake);

    // Its top speed is its own: full throttle down a long road.
    let mut world = in_town(Vehicle::Semi);
    world.goods.docks[0].load = None;
    world.players[0].haul.cargo = Some(load(None));
    world.players[0].truck = Truck::parked_as(Rig::Semi, vec2(5.0 * CELL, 6.5 * CELL), 0.0);
    let up = Input { up: true, ..Input::NONE };
    for _ in 0..240 {
        step_with(&mut world, up);
    }
    assert!(world.players[0].truck.speed() <= world.tuning.semi.max_speed * 1.001);
}

#[test]
fn key_5_changes_the_vehicle_when_the_truck_is_slow_with_its_nose_where_it_was() {
    let mut world = in_town(Vehicle::Truck);
    world.players[0].garage.semi = true;
    assert_eq!(world.players[0].truck.rig, Rig::Truck);
    let was = nose(&world.players[0].truck);
    let events = press_digit(&mut world, 5);
    assert!(events.contains(&Event::VehicleChanged { member: 1, vehicle: Vehicle::Semi }), "{events:?}");
    assert_eq!(world.players[0].truck.rig, Rig::Bobtail, "no load, so no trailer");
    assert!((nose(&world.players[0].truck) - was).length() < 1e-3);
    let events = press_digit(&mut world, 5);
    assert!(events.contains(&Event::VehicleChanged { member: 1, vehicle: Vehicle::Truck }), "{events:?}");
    assert_eq!(world.players[0].truck.rig, Rig::Truck);

    // Driving, it does not change.
    let up = Input { up: true, ..Input::NONE };
    for _ in 0..60 {
        step_with(&mut world, up);
    }
    let events = press_digit(&mut world, 5);
    assert!(!events.iter().any(|event| matches!(event, Event::VehicleChanged { .. })), "{events:?}");
    assert_eq!(world.players[0].truck.rig, Rig::Truck);
}

#[test]
fn a_semi_with_no_room_behind_it_for_its_trailer_is_not_taken() {
    // The small truck with a load, facing north in DF 1's yard: a semi's
    // trailer would reach back into the warehouse under the yard.
    let mut world = in_town(Vehicle::Truck);
    world.players[0].garage.semi = true;
    world.players[0].haul.cargo = Some(load(None));
    world.goods.docks[0].load = None;
    park(&mut world, DF1, -std::f32::consts::FRAC_PI_2);
    assert!(world.has_room(&world.players[0].truck));
    assert!(!world.has_room(&world.players[0].truck.rigged(Rig::Semi)));
    assert!(!world.switch_vehicle(0, Vehicle::Semi));
    assert_eq!(world.players[0].truck.rig, Rig::Truck);
    // The garage says why.
    world.seats[0].garage = Some(Item::Vehicle(Vehicle::Semi));
    let list = drawn(&world);
    let says = |wanted: &str| list.tagged("garage").any(|command| matches!(&command.op, Op::Text { text, .. } if text == wanted));
    assert!(says("YOURS - NO ROOM HERE"));
    // Facing east, the trailer reaches back over the road, which has room.
    park(&mut world, DF1, 0.0);
    assert!(world.switch_vehicle(0, Vehicle::Semi));
    assert_eq!(world.players[0].truck.rig, Rig::Semi);
}

#[test]
fn key_6_turns_the_cab_through_the_four_colors() {
    let mut world = in_town(Vehicle::Semi);
    assert_eq!(world.players[0].cab, world.tuning.cab);
    let start = world.players[0].cab;
    let mut seen = vec![start];
    for _ in 0..4 {
        let events = press_digit(&mut world, 6);
        assert_eq!(events, vec![Event::CabChanged { member: 1, cab: world.players[0].cab }]);
        seen.push(world.players[0].cab);
    }
    assert_eq!(world.players[0].cab, start, "round again");
    for family in Family::ALL {
        assert!(seen.contains(&family), "{family:?}");
    }
    // The cab's roof is drawn in the family's color.
    let roof = world.look(0).palette.tones(Family::Lilac).roof;
    world.players[0].cab = Family::Lilac;
    let lilac = (drawn(&world).tagged("truck")).any(|command| matches!(&command.op, Op::Polygon { color, .. } if *color == roof));
    assert!(lilac);
}

#[test]
fn a_bobtail_hooks_a_trailer_on_with_a_load_and_leaves_it_at_the_drop_off() {
    let mut world = in_town(Vehicle::Semi);
    world.goods.docks[0].load = Some(load(None));
    park(&mut world, DF1, 0.0);
    assert_eq!(world.players[0].truck.rig, Rig::Bobtail);
    let was = nose(&world.players[0].truck);
    let events = step(&mut world);
    assert!(events.iter().any(|event| matches!(event, Event::PickedUp { .. })), "{events:?}");
    assert_eq!(world.players[0].truck.rig, Rig::Semi);
    assert!((nose(&world.players[0].truck) - was).length() < 1.0, "the trailer goes on behind the tractor");

    park(&mut world, RF1, 0.0);
    let was = nose(&world.players[0].truck);
    let events = step(&mut world);
    assert!(events.iter().any(|event| matches!(event, Event::Delivered { .. })), "{events:?}");
    assert_eq!(world.players[0].truck.rig, Rig::Bobtail);
    assert!((nose(&world.players[0].truck) - was).length() < 1.0);
}

#[test]
fn a_semi_is_paid_a_quarter_more_for_a_load_and_the_board_and_the_hud_say_so() {
    // The same load, with a pay large enough that rounding does not show.
    let run = |vehicle: Vehicle, bot: bool| {
        let mut world = in_town(vehicle);
        world.tuning.loads.base = 1000.0;
        let waiting = load(Some(RF1));
        world.goods.docks[0].load = Some(waiting);
        let full = goods::pay(&world.city, &waiting, RF1, vehicle, &world.tuning.loads).expect("pay");
        // On the board while it waits, a semi's tractor still with no trailer.
        assert_eq!(world.board_rows(0)[0].pay, Some((full, full)));
        world.goods.docks[0].load = None;
        world.players[0].haul.cargo = Some(waiting);
        world.players[0].target = Some(RF1);
        park(&mut world, RF1, 0.0);
        assert!(texts(&world).contains(&format!("LOAD B TO RF 1 - ${full}")), "{:?}", texts(&world));
        assert_eq!(world.board_rows(0)[0].pay, Some((full, full)));
        // Member 2 is in and member 1, who was, is away; or member 1 is in.
        world.players[0].seen = true;
        let inputs = if bot { [Input::AWAY, Input { member: 2, ..Input::NONE }] } else { [Input::NONE, Input::AWAY] };
        world.step_players(&inputs, &mut Vec::new());
        (full, world.players[0].haul.money)
    };
    let (truck, truck_paid) = run(Vehicle::Truck, false);
    let (semi, semi_paid) = run(Vehicle::Semi, false);
    assert!(truck > 1000);
    assert_eq!((truck_paid, semi_paid), (truck, semi), "paid what was shown");
    assert_eq!(semi, (truck as f32 * 1.25).round() as u32);
    // A bot has its half of the semi's pay.
    assert_eq!(run(Vehicle::Semi, true).1, (semi as f32 * 0.5).round() as u32);
}

#[test]
fn with_no_room_for_the_trailer_a_bobtail_does_not_load_and_the_title_says_why() {
    let mut world = in_town(Vehicle::Semi);
    world.goods.docks[0].load = Some(load(None));
    // Facing north, its trailer would be in the warehouse under the yard.
    park(&mut world, DF1, -std::f32::consts::FRAC_PI_2);
    assert!(!world.trailer_fits(0));
    for _ in 0..10 {
        let events = step(&mut world);
        assert!(!events.iter().any(|event| matches!(event, Event::PickedUp { .. })), "{events:?}");
    }
    assert_eq!(world.players[0].truck.rig, Rig::Bobtail);
    assert!(texts(&world).contains(&"DF 1 - NO ROOM FOR THE TRAILER".to_string()), "{:?}", texts(&world));

    park(&mut world, DF1, 0.0);
    assert!(world.trailer_fits(0));
    step(&mut world);
    assert_eq!(world.players[0].truck.rig, Rig::Semi);
}

#[test]
fn a_rig_that_does_not_match_the_load_breaks_the_invariants() {
    let mut world = in_town(Vehicle::Semi);
    park(&mut world, DF1, 0.0);
    world.players[0].truck = world.players[0].truck.rigged(Rig::Semi);
    let error = world.check_invariants().expect_err("a trailer and no load");
    assert!(error.contains("Semi") && error.contains("Bobtail"), "{error}");
}

#[test]
fn each_pickup_s_loads_go_in_one_freight_and_all_five_are_used() {
    let freights: Vec<Freight> = (1..=6)
        .map(|number| goods::freight(&Load { from: SiteId::pickup(number), ..load(None) }))
        .collect();
    assert_eq!(freights, [Freight::Box, Freight::Container, Freight::Lumber, Freight::Tarp, Freight::Tanker, Freight::Box]);
}

#[test]
fn a_semi_is_drawn_with_each_freight_in_the_load_s_color_and_a_bobtail_without_a_trailer() {
    let mut world = in_town(Vehicle::Semi);
    let bobtail = drawn(&world).tagged("truck").count();
    let tires = world.tuning.semi_colors.tire;
    for (number, freight) in (1..=5).zip(Freight::ALL) {
        let carried = Load {
            from: SiteId::pickup(number),
            ..load(Some(RF1))
        };
        assert_eq!(goods::freight(&carried), freight);
        world.players[0].haul.cargo = Some(carried);
        world.fit_rig(0);
        let color = goods::load_color(&world.look(0), &carried);
        let list = drawn(&world);
        let parts: Vec<&Op> = list.tagged("truck").map(|command| &command.op).collect();
        assert!(parts.len() > bobtail + 5, "{freight:?}: {} parts, the bobtail {bobtail}", parts.len());
        assert!(parts.iter().any(|op| matches!(op, Op::Polygon { color: c, .. } if *c == color)), "{freight:?}");
        let tire_parts = parts.iter().filter(|op| matches!(op, Op::Polygon { color: c, .. } if *c == tires)).count();
        assert!(tire_parts >= 6, "{freight:?}: the tractor's axles, the trailer's three and its plate");
        // Every part is the player's truck.
        assert!(list.tagged("truck").all(|command| command.tag.is_some_and(|tag| tag.id == 0)));
    }
    world.players[0].haul.cargo = None;
    world.fit_rig(0);
    let colors: Vec<Color> = (drawn(&world).tagged("truck"))
        .filter_map(|command| match &command.op {
            Op::Polygon { color, .. } => Some(*color),
            _ => None,
        })
        .collect();
    assert!(!colors.contains(&world.look(0).palette.trailer), "no trailer on a bobtail");
}

#[test]
fn a_window_draws_the_semi_at_its_own_size_in_both_styles() {
    for style in [Style::Flat, Style::TopDown] {
        let mut world = in_town(Vehicle::Semi);
        world.style = style;
        let mut frames = vec![world.clone()];
        for freight in 1..=5 {
            world.players[0].haul.cargo = Some(Load {
                from: SiteId::pickup(freight),
                ..load(None)
            });
            world.fit_rig(0);
            frames.push(world.clone());
        }
        for world in frames {
            let list = drawn(&world);
            let blocks = list.first_unscaled().map(|command| format!("{command:?}"));
            assert_eq!(blocks, None, "{style:?}");
        }
    }
}

#[test]
fn a_run_in_a_semi_is_the_same_every_time_and_goes_on_from_a_snapshot() {
    let tuning = Tuning {
        vehicle: Vehicle::Semi,
        ..Tuning::default()
    };
    let script = Script::parse_inline("b wait:600 up:60 up+right+a:30 5 wait:30 6").expect("a valid inline script");
    let run = Run::<World>::new(1, tuning, script);
    check_determinism(&run).expect("the run is the same twice");
    check_restore(&run).expect("the run goes on from a snapshot");
}
