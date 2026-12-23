//! The bank: the key 7 and the marks, paying in, buying a pickup's levels,
//! what a level does to every pay, two who press at once, the save, and the
//! drawing. All in the game's own city, with no traffic.

mod common;

use engine::prelude::*;
use friendshipping::bank::{BUILT_SHOWN, LEVELS, PAUSE};
use friendshipping::city::SiteId;
use friendshipping::goods::{self, GoodsKind, Load, steps};
use friendshipping::palette::PaletteName;
use friendshipping::players::SEATS;
use friendshipping::truck::{Rig, Truck, Vehicle};
use friendshipping::{Event, Tuning, World};

const SEVEN: Input = Input { digit_7: true, ..Input::NONE };
const NINE: Input = Input { digit_9: true, ..Input::NONE };
const START: Input = Input { start: true, ..Input::NONE };
const DOWN: Input = Input { down: true, ..Input::NONE };
const UP: Input = Input { up: true, ..Input::NONE };

const DF1: SiteId = SiteId::pickup(1);
const DF2: SiteId = SiteId::pickup(2);
const RF1: SiteId = SiteId::dropoff(1);

/// Whoever may play, in a city with no cars and with $`bank` in the bank.
fn world(bank: u32) -> World {
    let mut tuning = Tuning::default();
    tuning.traffic.count = 0;
    let mut world = World::new(1, tuning);
    world.bank = bank;
    world
}

/// Members 1 and up in the first seats, each holding an input, for a step and
/// then a step of nothing.
fn tap_all(world: &mut World, held: &[Input]) -> Vec<Event> {
    let mut events = Vec::new();
    for nothing in [false, true] {
        let mut inputs = [Input::AWAY; SEATS];
        for (at, &input) in held.iter().enumerate() {
            inputs[at] = Input { member: at as u8 + 1, ..if nothing { Input::NONE } else { input } };
        }
        world.step_players(&inputs, &mut events);
        if let Err(error) = world.check_invariants() {
            panic!("{error}");
        }
    }
    common::facts(events)
}

fn tap(world: &mut World, input: Input) -> Vec<Event> {
    tap_all(world, &[input])
}

/// Lets the second after a purchase pass.
fn pause(world: &mut World) {
    for _ in 0..steps(PAUSE) {
        world.step(&Input { member: 1, ..Input::NONE }, &mut Vec::new());
    }
}

fn drawn(world: &World, seat: u32) -> DrawList {
    let mut list = DrawList::new();
    world.draw_seat(seat, &mut list);
    list
}

fn texts(list: &DrawList, kind: &str) -> Vec<String> {
    (list.tagged(kind))
        .filter_map(|command| match &command.op {
            Op::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// A load from `from` that has not waited, for any drop-off.
fn load(world: &World, from: SiteId) -> Load {
    Load {
        kind: GoodsKind::A,
        to: None,
        rarity: 0.1,
        waited: 0,
        ..world.goods.dock(from).and_then(|dock| dock.load).expect("a load")
    }
}

/// Puts `load` on the truck of player `at` in RF 1's yard, and has everyone
/// in `held` hold nothing for a step: what it was paid.
fn delivered(world: &mut World, at: usize, load: Load, held: usize) -> u32 {
    let dock = world.goods.docks.iter_mut().find(|dock| dock.site == load.from).expect("the dock");
    if dock.load.is_some_and(|waiting| waiting.id == load.id) {
        (dock.load, dock.restock) = (None, 1200);
    }
    let yard = world.city.site(RF1).expect("RF 1").yard;
    world.players[at].haul.cargo = Some(load);
    world.players[at].truck = Truck::parked_as(Rig::Truck, yard.center(), 0.0);
    let events = tap_all(world, &vec![Input::NONE; held]);
    let pay = events.iter().find_map(|event| match event {
        Event::Delivered { member, pay, .. } if usize::from(*member) == at + 1 => Some(*pay),
        _ => None,
    });
    pay.expect("a delivery")
}

#[test]
fn the_key_7_only_opens_and_closes_it_and_the_marks_move_no_money() {
    let mut world = world(50_000);
    world.players[0].haul.money = 900;
    tap(&mut world, Input::NONE);
    world.players[0].target = Some(SiteId::pickup(3));
    world.seats[0].map = true;
    assert_eq!(tap(&mut world, SEVEN), []);
    assert_eq!(world.seats[0].bank, Some(SiteId::pickup(3)), "the GPS's pickup is marked");
    let start = world.players[0].truck.pos;
    let mut seen = Vec::new();
    for _ in 0..6 {
        assert_eq!(tap(&mut world, DOWN), []);
        seen.extend(world.seats[0].bank.map(|site| site.number));
    }
    assert_eq!(seen, [4, 5, 6, 1, 2, 3]);
    tap(&mut world, UP);
    assert_eq!(world.seats[0].bank, Some(DF2));
    let digits = [
        Input { digit_1: true, ..Input::NONE },
        Input { digit_2: true, ..Input::NONE },
        Input { digit_3: true, ..Input::NONE },
        Input { digit_4: true, ..Input::NONE },
        Input { digit_5: true, ..Input::NONE },
        Input { digit_6: true, ..Input::NONE },
    ];
    let (palette, cab) = (world.players[0].palette, world.players[0].cab);
    for (digit, number) in digits.into_iter().zip(1..) {
        assert_eq!(tap(&mut world, digit), []);
        assert_eq!(world.seats[0].bank, Some(SiteId::pickup(number)));
    }
    // Up is the menu's, not the throttle.
    for _ in 0..60 {
        world.step(&Input { member: 1, ..UP }, &mut Vec::new());
    }
    assert_eq!(world.players[0].truck.pos, start);
    assert_eq!((world.players[0].palette, world.players[0].cab), (palette, cab));
    assert_eq!(tap(&mut world, SEVEN), []);
    assert_eq!(world.seats[0].bank, None);
    assert!(world.seats[0].map, "the map stands beside it");
    assert_eq!((world.bank, world.players[0].haul.money), (50_000, 900));
    // With a drop-off for a target the first pickup is marked.
    world.players[0].target = Some(RF1);
    tap(&mut world, SEVEN);
    assert_eq!(world.seats[0].bank, Some(DF1));
}

#[test]
fn of_the_board_the_garage_and_the_bank_one_is_open() {
    let mut world = world(0);
    let open = |world: &World| {
        let seat = &world.seats[0];
        [seat.board.is_some(), seat.garage.is_some(), seat.bank.is_some()]
    };
    let (board, garage, bank) = ([true, false, false], [false, true, false], [false, false, true]);
    for (input, expected) in [(START, board), (SEVEN, bank), (NINE, garage), (SEVEN, bank), (SEVEN, [false; 3]), (START, board), (NINE, garage)] {
        assert_eq!(tap(&mut world, input), []);
        assert_eq!(open(&world), expected);
    }
    // The key 5 of one with no semi opens the garage, but not from the bank,
    // where it marks a row.
    tap(&mut world, SEVEN);
    tap(&mut world, Input { digit_5: true, ..Input::NONE });
    assert_eq!((open(&world), world.seats[0].bank), (bank, Some(SiteId::pickup(5))));
}

#[test]
fn enter_pays_in_until_the_bank_can_buy_and_then_buys_with_its_money() {
    let mut world = world(2000);
    world.players[0].haul.money = 1130;
    world.players[0].target = Some(DF2);
    tap(&mut world, SEVEN);
    assert_eq!(tap(&mut world, START), [Event::Gave { member: 1, money: 500, bank: 2500 }]);
    // Held, it pays once.
    let mut events = Vec::new();
    for _ in 0..40 {
        world.step(&Input { member: 1, ..START }, &mut events);
    }
    assert_eq!(common::facts(events), [Event::Gave { member: 1, money: 500, bank: 3000 }]);
    tap(&mut world, Input::NONE);
    let upgraded = Event::Upgraded { member: 1, site: DF2, level: 1, price: 3000, bank: 0 };
    assert!(World::saves(&upgraded));
    assert_eq!(tap(&mut world, START), [upgraded]);
    assert_eq!((world.goods.level(DF2), world.goods.level(DF1)), (1, 0));
    assert_eq!((world.players[0].haul.money, world.players[0].given), (130, 1000), "its own money is untouched");
    // Nothing for a second, then what is left.
    assert_eq!(tap(&mut world, START), []);
    pause(&mut world);
    assert_eq!(tap(&mut world, START), [Event::Gave { member: 1, money: 130, bank: 130 }]);
    assert_eq!(tap(&mut world, START), [], "with nothing to give");
    assert_eq!(world.seats[0].bank, Some(DF2), "and it stays open");
}

#[test]
fn a_pickup_has_three_levels_and_then_takes_no_more() {
    let mut world = world(22_000);
    world.players[0].haul.money = 5000;
    world.players[0].target = Some(DF1);
    tap(&mut world, SEVEN);
    let mut prices = Vec::new();
    for level in 1..=LEVELS as u8 {
        for event in tap(&mut world, START) {
            if let Event::Upgraded { price, level: to, .. } = event {
                prices.push(price);
                assert_eq!(to, level);
            }
        }
        pause(&mut world);
    }
    assert_eq!(prices, [3000, 6000, 12_000]);
    assert_eq!((world.goods.level(DF1), world.bank), (3, 1000));
    assert_eq!(tap(&mut world, START), [], "nothing to buy, so nothing to pay for");
    assert_eq!(world.players[0].haul.money, 5000);
    world.goods.docks[0].level = 4;
    assert_eq!(world.check_invariants(), Err("DF 1 is at level 4, past the most, 3".to_string()));
}

#[test]
fn a_level_raises_what_every_load_from_there_pays_and_no_other() {
    for level in 0..=LEVELS as u8 {
        let mut world = world(0);
        tap_all(&mut world, &[Input::NONE; 2]);
        let plain = load(&world, DF1);
        let other = load(&world, DF2);
        let cells = world.city.route_length(DF1, RF1).expect("a way") as f32;
        let worth = world.tuning.loads.base * cells * world.tuning.loads.pay_a * 1.1;
        // Raised while the load is on its way: it pays the new rate.
        world.goods.docks[0].level = level;
        let expected = (worth * (1.0 + f32::from(level) * 0.15)).round() as u32;
        let shown = world.goods.pay(&world.city, &plain, RF1, Vehicle::Truck, &world.tuning);
        assert_eq!(shown, Some(expected));
        if level == 0 {
            assert_eq!(shown, goods::pay(&world.city, &plain, RF1, Vehicle::Truck, &world.tuning.loads));
        }
        assert_eq!(delivered(&mut world, 0, plain, 2), expected, "level {level}");
        let same = goods::pay(&world.city, &other, RF1, Vehicle::Truck, &world.tuning.loads).expect("pay");
        assert_eq!(delivered(&mut world, 1, other, 2), same);
        // The second's bot has its half of the raise.
        let next = Load { id: world.goods.ids.next_id(), ..plain };
        assert_eq!(delivered(&mut world, 1, next, 1), (expected as f32 * 0.5).round() as u32);
    }
}

#[test]
fn the_board_and_the_load_label_say_what_is_paid() {
    let mut world = world(0);
    tap(&mut world, Input::NONE);
    for dock in &mut world.goods.docks {
        if let Some(load) = &mut dock.load {
            (load.kind, load.to, load.waited) = (GoodsKind::A, None, 0);
        }
    }
    let before = world.board_rows(0);
    world.goods.docks[1].level = 2;
    let after = world.board_rows(0);
    let (low, _) = before[1].pay.expect("pay");
    let (raised, _) = after[1].pay.expect("pay");
    assert!((raised as f32 - low as f32 * 1.3).abs() <= 1.0, "{low} and {raised}");
    assert_eq!(before[0], after[0]);
    world.seats[0].board = Some(DF1);
    let shown = texts(&drawn(&world, 0), "board");
    assert_eq!(shown.iter().filter(|text| *text == "+30%").count(), 1, "{shown:?}");
    let load = load(&world, DF2);
    world.goods.docks[1].load = None;
    world.goods.docks[1].restock = 1200;
    world.players[0].haul.cargo = Some(load);
    world.players[0].target = Some(RF1);
    let pay = world.goods.pay(&world.city, &load, RF1, Vehicle::Truck, &world.tuning).expect("pay");
    assert_eq!(world.board_rows(0)[0].pay, Some((pay, pay)));
    let shown = texts(&drawn(&world, 0), "hud");
    assert!(shown.contains(&format!("LOAD A TO ANY RF - ${pay}")), "{shown:?}");
}

#[test]
fn two_who_press_at_once_buy_one_level() {
    let mut world = world(9000);
    tap_all(&mut world, &[Input::NONE; 2]);
    for player in &mut world.players[..2] {
        (player.target, player.haul.money) = (Some(DF1), 700);
    }
    tap_all(&mut world, &[SEVEN, SEVEN]);
    let first = Event::Upgraded { member: 1, site: DF1, level: 1, price: 3000, bank: 6000 };
    assert_eq!(tap_all(&mut world, &[START, START]), [first]);
    assert_eq!(world.players[1].haul.money, 700, "nor does the second pay in");
    for _ in 0..steps(PAUSE) {
        tap_all(&mut world, &[Input::NONE; 2]);
    }
    let second = Event::Upgraded { member: 2, site: DF1, level: 2, price: 6000, bank: 0 };
    assert_eq!(tap_all(&mut world, &[Input::NONE, START]), [second]);
    // Two who pay in at once both do.
    world.tuning.bank.level = [100_000; LEVELS];
    for _ in 0..steps(PAUSE) {
        tap_all(&mut world, &[Input::NONE; 2]);
    }
    assert_eq!(tap_all(&mut world, &[START, START]).len(), 2);
    assert_eq!((world.bank, world.players[0].given, world.players[1].given), (1000, 500, 500));
}

#[test]
fn a_level_is_kept_by_a_save_and_everyone_reads_who_bought_it() {
    let mut world = world(3000);
    tap_all(&mut world, &[Input::NONE; 2]);
    world.players[0].target = Some(DF2);
    tap_all(&mut world, &[SEVEN]);
    tap_all(&mut world, &[START, Input::NONE]);
    let line = |world: &World, seat: u32| texts(&drawn(world, seat), "hud").into_iter().find(|text| text.contains("UPGRADED"));
    assert_eq!(line(&world, 0).as_deref(), Some("YOU UPGRADED DF 2 - LOADS PAY +15%"));
    assert_eq!(line(&world, 1).as_deref(), Some("TRUCK 1 UPGRADED DF 2 - LOADS PAY +15%"));
    let loaded = World::load(1, Tuning::default(), &world.save().expect("a save")).expect("it loads");
    assert_eq!((loaded.goods.level(DF2), loaded.bank, loaded.built), (1, 0, None));
    for _ in 0..steps(BUILT_SHOWN) {
        world.step_players(&[Input { member: 1, ..Input::NONE }, Input { member: 2, ..Input::NONE }], &mut Vec::new());
    }
    assert_eq!((line(&world, 0), line(&world, 1)), (None, None));
}

#[test]
fn the_panel_fits_beside_the_map_and_says_what_enter_does() {
    let mut world = world(123_456);
    tap(&mut world, Input::NONE);
    world.players[0].haul.money = 99_999;
    for (dock, level) in world.goods.docks.iter_mut().zip([0, 1, 2, 3]) {
        dock.level = level;
    }
    for bank in [0, 6000, 123_456] {
        world.bank = bank;
        for palette in PaletteName::ALL {
            world.players[0].palette = palette;
            world.seats[0].bank = Some(DF2);
            world.seats[0].map = true;
            let list = drawn(&world, 0);
            assert_eq!(list.first_unscaled().map(|command| format!("{command:?}")), None);
            let panel = list.tagged("bank").find_map(|command| match &command.op {
                Op::RoundRect { rect, .. } => Some(*rect),
                _ => None,
            });
            let panel = panel.expect("the panel");
            assert!(World::view_from(Vec2::ZERO).contains_rect(panel), "{panel:?}");
            assert!(!World::map_frame(true).overlaps(panel), "{panel:?}");
            for id in 0..=6 {
                let mut row: Vec<(f32, f32, usize)> = (list.tagged("bank").filter(|command| command.tag.is_some_and(|tag| tag.id == id)))
                    .filter_map(|command| match &command.op {
                        Op::Text { pos, text, .. } => Some((pos.y, pos.x, text.len())),
                        _ => None,
                    })
                    .collect();
                row.push((f32::INFINITY, panel.right() - 8.0, 0));
                for pair in row.windows(2) {
                    let next = if pair[0].0 == pair[1].0 { pair[1].1 } else { panel.right() - 8.0 };
                    assert!(pair[0].1 + pair[0].2 as f32 * 16.0 <= next, "row {id}: {row:?}");
                }
            }
        }
    }
    let shown = texts(&drawn(&world, 0), "bank");
    for text in ["BANK $123456 - YOU HAVE $99999 - ENTER PAYS $500 OR BUYS - 7 CLOSES", "NORTH WORKS", "3 OF 3", "+45%", "FULL", "$12000 - ENTER BUYS"] {
        assert!(shown.contains(&text.to_string()), "{text}: {shown:?}");
    }
    world.bank = 4200;
    let shown = texts(&drawn(&world, 0), "bank");
    assert!(shown.contains(&"$6000 NEEDS $1800 MORE".to_string()), "{shown:?}");
}

#[test]
fn a_flag_a_level_stands_in_the_yard() {
    let mut world = world(0);
    tap(&mut world, Input::NONE);
    let yard = world.city.site(DF1).expect("DF 1").yard;
    world.players[0].truck.pos = yard.center();
    world.players[0].haul.cargo = None;
    world.seats[0].camera = world.camera_target(0);
    // Under the marker, so whoever loads there sees them.
    let flags = |world: &World| {
        let list = drawn(world, 0);
        assert_eq!(list.first_unscaled().map(|command| format!("{command:?}")), None);
        let cloths: Vec<Vec<Vec2>> = (list.tagged("flag"))
            .filter_map(|command| match &command.op {
                Op::Polygon { points, .. } => Some(points.clone()),
                _ => None,
            })
            .collect();
        assert!(cloths.iter().flatten().all(|&point| yard.contains(point + world.seats[0].camera) || yard.contains(point)));
        cloths.len()
    };
    for level in 0..=LEVELS as u8 {
        world.goods.docks[0].level = level;
        assert_eq!(flags(&world), usize::from(level));
    }
}
