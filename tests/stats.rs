//! The stats: what a bot does counted apart from its member, the key 0, that
//! one screen is open at a time, the order, the save, and the drawing.

mod common;

use engine::prelude::*;
use friendshipping::palette::PaletteName;
use friendshipping::players::{MEMBERS, SEATS};
use friendshipping::stats::{BotWork, MILE, Ranking, miles, short};
use friendshipping::truck::{Rig, Truck};
use friendshipping::{Event, Tuning, World};

const ZERO: Input = Input { digit_0: true, ..Input::NONE };

/// Members 1 and up in the first seats, by what each holds, and the rest away.
fn seated(held: &[Input]) -> Vec<Input> {
    let mut inputs = vec![Input::AWAY; SEATS];
    for (at, &input) in held.iter().enumerate() {
        inputs[at] = Input { member: at as u8 + 1, ..input };
    }
    inputs
}

fn step(world: &mut World, held: &[Input]) -> Vec<Event> {
    let mut events = Vec::new();
    world.step_players(&seated(held), &mut events);
    if let Err(error) = world.check_invariants() {
        panic!("{error}");
    }
    common::facts(events)
}

/// The first member holds `input` for a step, and nothing for the next. A
/// second member is in too where `shared`.
fn tap(world: &mut World, shared: bool, input: Input) {
    for input in [input, Input::NONE] {
        if shared {
            step(world, &[input, Input::NONE]);
        } else {
            step(world, &[input]);
        }
    }
}

fn no_cars() -> World {
    let mut tuning = Tuning::default();
    tuning.traffic.count = 0;
    World::new(1, tuning)
}

fn drawn(world: &World, seat: u32) -> DrawList {
    let mut list = DrawList::new();
    world.draw_seat(seat, &mut list);
    list
}

fn texts(list: &DrawList) -> Vec<String> {
    (list.tagged("stats"))
        .filter_map(|command| match &command.op {
            Op::Text { text, .. } => Some(text.trim().to_string()),
            _ => None,
        })
        .collect()
}

#[test]
fn what_a_bot_does_is_counted_apart_from_its_member() {
    let mut world = World::new(1, Tuning::default());
    let auto = Input { b: true, ..Input::NONE };
    step(&mut world, &[auto, Input::NONE]);
    for _ in 0..200 {
        step(&mut world, &[Input::NONE, Input { up: true, ..Input::NONE }]);
    }
    let own = world.players[1].own_distance();
    assert!(own > 100.0 && world.players[1].by_bot == BotWork::default());
    let mut paid = Vec::new();
    for _ in 0..12_000 {
        for event in step(&mut world, &[Input::NONE]) {
            if let Event::Delivered { member: 2, pay, .. } = event {
                paid.push(pay);
            }
        }
        if !paid.is_empty() {
            break;
        }
    }
    let player = &world.players[1];
    assert!(!paid.is_empty(), "the bot delivered nothing");
    assert_eq!((player.by_bot.earned, player.by_bot.deliveries), (paid.iter().sum(), paid.len() as u32));
    assert_eq!((player.own_earned(), player.own_loads()), (0, 0));
    assert_eq!(player.haul.earned, player.by_bot.earned, "the total has it");
    assert!((player.own_distance() - own).abs() < 0.01 && player.by_bot.distance > 1000.0);
    // The auto-steer of one who is in is their own.
    let first = &world.players[0];
    assert!(first.by_bot == BotWork::default() && first.own_distance() > 1000.0);
    let by_bot = player.by_bot;
    for _ in 0..200 {
        step(&mut world, &[Input::NONE, Input { up: true, ..Input::NONE }]);
    }
    assert_eq!(world.players[1].by_bot, by_bot, "back at the wheel");
}

#[test]
fn the_key_0_goes_from_one_ranking_to_the_next_and_closes() {
    for (shared, expected) in [
        (true, vec![Some(Ranking::Earned), Some(Ranking::Gave), Some(Ranking::Miles), None]),
        (false, vec![Some(Ranking::Earned), None, Some(Ranking::Earned), None]),
    ] {
        let mut world = no_cars();
        tap(&mut world, shared, Input::NONE);
        let mut seen = Vec::new();
        for _ in 0..4 {
            tap(&mut world, shared, ZERO);
            seen.push(world.seats[0].stats);
        }
        assert_eq!(seen, expected);
        for _ in 0..30 {
            step(&mut world, if shared { &[ZERO, Input::NONE] } else { &[ZERO] });
        }
        assert_eq!(world.seats[0].stats, Some(Ranking::Earned), "held, it counts once");
        assert_eq!(world.seats[1].stats, None);
    }
}

#[test]
fn one_screen_is_open_at_a_time_and_the_stats_take_no_key() {
    let keys = [
        Input { start: true, ..Input::NONE },
        Input { digit_7: true, ..Input::NONE },
        Input { digit_8: true, ..Input::NONE },
        Input { digit_9: true, ..Input::NONE },
        // The garage, for one with no semi.
        Input { digit_5: true, ..Input::NONE },
    ];
    let mut world = no_cars();
    tap(&mut world, true, Input::NONE);
    let others = |world: &World| {
        let seat = &world.seats[0];
        [seat.board.is_some(), seat.garage.is_some(), seat.bank.is_some(), seat.map].into_iter().filter(|&open| open).count()
    };
    for key in keys {
        tap(&mut world, true, key);
        assert_eq!((others(&world), world.seats[0].stats), (1, None));
        tap(&mut world, true, ZERO);
        assert_eq!((others(&world), world.seats[0].stats), (0, Some(Ranking::Earned)));
        tap(&mut world, true, key);
        assert_eq!((others(&world), world.seats[0].stats), (1, None), "the other took its place");
        tap(&mut world, true, ZERO);
    }
    let palette = world.players[0].palette;
    tap(&mut world, true, Input { digit_2: true, ..Input::NONE });
    assert_ne!(world.players[0].palette, palette);
    let from = world.players[0].distance;
    for _ in 0..180 {
        step(&mut world, &[Input { up: true, ..Input::NONE }, Input::NONE]);
    }
    assert!(world.players[0].distance > from + 50.0, "Up drives");
    assert_eq!(world.seats[0].stats, Some(Ranking::Earned));
}

#[test]
fn a_bots_bump_is_the_bots() {
    let mut world = no_cars();
    step(&mut world, &[Input::NONE; 2]);
    // Out of the city's west edge at speed, with a bot at the wheel.
    let row = world.players[1].truck.pos.y;
    world.players[1].truck = Truck { velocity: vec2(-300.0, 0.0), ..Truck::parked_as(Rig::Truck, vec2(60.0, row), std::f32::consts::PI) };
    for _ in 0..30 {
        step(&mut world, &[Input::NONE]);
    }
    let player = &world.players[1];
    assert!(player.bumps > 0 && player.bumps == player.by_bot.bumps, "{} and {:?}", player.bumps, player.by_bot);
}

/// Four members with counts of their own, the fourth never in.
fn counted() -> World {
    let mut world = no_cars();
    step(&mut world, &[Input::NONE; 3]);
    for (at, (earned, by_bot, given, distance)) in [(900, 700, 50, 3.0), (500, 0, 50, 9.0), (500, 100, 400, 1.0), (9999, 0, 9999, 99.0)].into_iter().enumerate() {
        let player = &mut world.players[at];
        (player.haul.earned, player.by_bot.earned, player.given) = (earned, by_bot, given);
        player.distance = distance * MILE;
    }
    world
}

#[test]
fn the_most_comes_first_and_a_tie_goes_by_member() {
    let mut world = counted();
    assert_eq!(world.stats_order(Ranking::Earned), [1, 2, 0], "the bot's part is not theirs");
    assert_eq!(world.stats_order(Ranking::Gave), [2, 0, 1]);
    assert_eq!(world.stats_order(Ranking::Miles), [1, 0, 2]);
    world.players[1].haul.money = 0;
    assert_eq!(world.stats_order(Ranking::Earned), [1, 2, 0], "what they spent still counts");
    // A bot's part past the total, as a changed save could have it, is no more
    // than all of it.
    world.players[1].by_bot = BotWork { distance: 1e12, earned: 9000, deliveries: 9, bumps: 0 };
    let player = &world.players[1];
    assert_eq!((player.own_earned(), player.own_loads(), player.own_distance()), (0, 0, 0.0));
}

#[test]
fn a_save_keeps_the_bots_part() {
    let mut world = counted();
    world.players[1].by_bot = BotWork { distance: 12.5, earned: 40, deliveries: 2, bumps: 3 };
    let loaded = World::load(1, Tuning::default(), &world.save().expect("a save")).expect("it loads");
    assert_eq!(loaded.players[1].by_bot, world.players[1].by_bot);
    assert_eq!(loaded.seats[0].stats, None);
}

#[test]
fn numbers_are_short_and_miles_have_one_decimal() {
    let numbers = [0, 999_999, 1_000_000, 1_290_000, 99_999_999, 100_000_000, u32::MAX];
    assert_eq!(numbers.map(short), ["0", "999999", "1.0M", "1.2M", "99.9M", "100M", "4294M"]);
    assert_eq!([0.0, 0.26, 214.3, 9999.9, 9999.96, 123_456.0].map(|number| miles(number * MILE)), ["0.0", "0.3", "214.3", "9999.9", "10000", "123456"]);
}

#[test]
fn a_full_world_s_stats_fit_the_screen_and_mark_who_looks() {
    let mut world = no_cars();
    step(&mut world, &[Input::NONE; SEATS]);
    for player in &mut world.players {
        player.seen = true;
        (player.haul.earned, player.given) = (u32::MAX, u32::MAX);
        (player.haul.deliveries, player.bumps) = (99_999, 99_999);
        player.distance = 999_999.0 * MILE;
    }
    // The most a bot can have, beside nothing of their own.
    world.players[3].by_bot = BotWork { distance: 0.0, earned: u32::MAX, ..BotWork::default() };
    for by in [Ranking::Earned, Ranking::Gave, Ranking::Miles] {
        for palette in PaletteName::ALL {
            world.players[0].palette = palette;
            world.seats[0].stats = Some(by);
            let list = drawn(&world, 0);
            assert_eq!(list.first_unscaled().map(|command| format!("{command:?}")), None);
            let panel = list.tagged("stats").find_map(|command| match &command.op {
                Op::RoundRect { rect, .. } => Some(*rect),
                _ => None,
            });
            let panel = panel.expect("the panel");
            assert!(World::view_from(Vec2::ZERO).contains_rect(panel), "{panel:?}");
            assert!(!World::minimap_frame().overlaps(panel), "{panel:?}");
            // The arrows still drive, so no truck at any speed is under it.
            for rig in [Rig::Truck, Rig::Semi, Rig::Bobtail] {
                // The view leads the truck, and lags behind where it wants to be.
                let camera = &world.tuning.camera;
                let lead = world.tuning.driving(rig).max_speed * (camera.look_ahead - 1.0 / camera.follow);
                let half = Truck::parked_as(rig, Vec2::ZERO, 0.0).half().x;
                let nearest = World::CANVAS_SIZE.0 as f32 / 2.0 - lead - half;
                assert!(panel.right() < nearest, "{rig:?} may be at {nearest}, under {panel:?}");
            }
            let covered = list.tagged("hud").find(|command| matches!(&command.op, Op::RoundRect { rect, .. } if rect.overlaps(panel)));
            assert_eq!(covered.map(|command| format!("{command:?}")), None);
            for id in 0..=MEMBERS as u32 {
                let row: Vec<(f32, f32, usize)> = (list.tagged("stats").filter(|command| command.tag.is_some_and(|tag| tag.id == id)))
                    .filter_map(|command| match &command.op {
                        Op::Text { pos, text, .. } => Some((pos.y, pos.x, text.len())),
                        _ => None,
                    })
                    .collect();
                for (at, &(y, x, glyphs)) in row.iter().enumerate() {
                    let next = row.get(at + 1).filter(|next| next.0 == y).map_or(panel.right() - 8.0, |next| next.1);
                    assert!(x + glyphs as f32 * 16.0 <= next, "row {id}: {row:?}");
                }
            }
        }
    }
    // Each sees their own row marked.
    let mut world = counted();
    for (seat, row) in [(0, 3), (1, 1), (2, 2)] {
        world.seats[seat].stats = Some(Ranking::Earned);
        let list = drawn(&world, seat as u32);
        let marked = (list.tagged("stats").filter(|command| matches!(command.op, Op::RoundRect { .. }))).filter_map(|command| command.tag);
        assert_eq!(marked.map(|tag| tag.id).collect::<Vec<u32>>(), [0, row]);
        let shown = texts(&list);
        for text in ["MOST EARNED - 0 FOR BANK", "+BOT", "$200", "+700", "$400"] {
            assert!(shown.contains(&text.to_string()), "{text}: {shown:?}");
        }
    }
    for (by, texts_of) in [(Ranking::Gave, ["MOST TO BANK - 0 FOR MILES", "GAVE", "$50"]), (Ranking::Miles, ["MOST MILES - 0 CLOSES", "LOADS", "9.0"])] {
        world.seats[0].stats = Some(by);
        let shown = texts(&drawn(&world, 0));
        for text in texts_of {
            assert!(shown.contains(&text.to_string()), "{text}: {shown:?}");
        }
    }
}

#[test]
fn one_alone_sees_their_own_with_no_bot_and_no_bank() {
    let mut world = no_cars();
    step(&mut world, &[Input::NONE]);
    let player = &mut world.players[0];
    (player.haul.earned, player.haul.deliveries, player.bumps) = (3120, 11, 27);
    player.distance = 38.2 * MILE;
    tap(&mut world, false, ZERO);
    let shown = texts(&drawn(&world, 0));
    assert_eq!(shown, ["YOUR STATS - 0 CLOSES", "WHO", "EARNED", "MILES", "LOADS", "BUMPS", "1", "TRUCK 1", "$3120", "38.2", "11", "27"]);
}

#[test]
fn the_keys_at_the_bottom_name_every_screen_and_fit() {
    for shared in [false, true] {
        let mut world = no_cars();
        tap(&mut world, shared, Input::NONE);
        world.bank = 126_000;
        let list = drawn(&world, 0);
        let pills: Vec<Rect> = (list.tagged("hud"))
            .filter_map(|command| match &command.op {
                // Not the names over the trucks, which are smaller.
                Op::RoundRect { rect, .. } if rect.h > 20.0 => Some(*rect),
                _ => None,
            })
            .collect();
        for (at, pill) in pills.iter().enumerate() {
            assert!(pill.right() <= World::CANVAS_SIZE.0 as f32 - 20.0, "{pill:?}");
            assert!(pills[..at].iter().all(|other| !other.overlaps(*pill)), "{pill:?} is over another");
        }
        let keys = list.tagged("hud").any(|command| matches!(&command.op, Op::Text { text, .. } if text == "ENTER LOADS 1-6 LOOKS 7 BANK 8 MAP 9 GARAGE 0 STATS"));
        assert!(keys);
        // The horn by its mark, which shows the key it is bound to, in a pill
        // as wide as with the key.
        let horn = list.tagged("hud").find_map(|command| match &command.op {
            Op::Text { text, .. } if text.contains("{horn} HORN") => Some(text.clone()),
            _ => None,
        });
        let glyphs = horn.expect("the horn").replace("{horn}", "H").replace("{a}", "Z").replace("{b}", "X").len();
        assert!(pills.iter().any(|pill| pill.w == (glyphs + 2) as f32 * 16.0));
    }
}
