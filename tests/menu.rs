//! The menu Esc opens, a delivery slip, and its two pages (the engine's A201).

use engine::prelude::*;
use friendshipping::stats::Ranking;
use friendshipping::{Tuning, World, menu};

fn world() -> World {
    let mut world = World::new(1, Tuning::default());
    for _ in 0..5 {
        world.step(&Input::NONE, &mut Vec::new());
    }
    world
}

/// The slip ends above the canvas's foot with every row a menu can have, and
/// its rows are where the mouse finds them.
#[test]
fn the_slip_fits_with_every_row_it_can_have() {
    let world = world();
    let rows = World::MENU.rows.unwrap();
    for count in 1..=8 {
        let words = (0..count).map(|_| ("Resume".to_string(), None)).collect();
        let note = Some(("A player is coming back".to_string(), true));
        let view = menu_view(&rows, "The world is waiting for a host", words, 0, note);
        let mut d = DrawList::new();
        world.draw_menu(0, &view, &mut d);
        d.check_vectors().unwrap();
        for command in d.commands() {
            if let Op::Polygon { points, .. } = &command.op {
                let inside = points.iter().all(|at| {
                    let slip = at.x > 412.0 && at.x < 852.0 && at.y > 92.0 && at.y < 702.0;
                    slip || menu::SHIFT.contains(*at)
                });
                assert!(inside, "{count} rows: a letter is off the paper");
            }
        }
    }
}

#[test]
fn the_panel_says_the_money_and_the_next_stop() {
    let mut world = world();
    world.players[0].haul.money = 1234;
    let lines = menu::shift_lines(&world, 0);
    assert_eq!(lines[0], ("Money", "$1234".to_string()));
    let stop = world.players[0].target.map_or("Not set".to_string(), |site| site.label());
    assert_eq!(lines[1], ("Next stop", stop));
}

#[test]
fn the_map_and_the_stats_are_pages_that_leave_the_game_as_it_was() {
    let world = world();
    let page = |name: &str| *World::PAGES.iter().find(|page| page.name == name).unwrap();
    let key = |digit: u8| match digit {
        8 => Input { digit_8: true, ..Input::NONE },
        _ => Input { digit_0: true, ..Input::NONE },
    };
    for (name, closes) in [("map", 8), ("stats", 0)] {
        let mut open = OpenPage::new(&world, 0, page(name));
        let seat = &open.state().seats[0];
        assert_eq!((seat.map, seat.stats.is_some()), (name == "map", name == "stats"));
        assert_eq!(open.step(Input::NONE), PageStep::Stay);
        assert_eq!(open.step(key(closes)), PageStep::Close, "{name}");
    }
    assert!(!world.seats[0].map && world.seats[0].stats.is_none());
}

#[test]
fn the_stats_of_several_are_turned_both_ways() {
    let mut world = world();
    world.players[1].seen = true;
    assert!(world.is_shared());
    menu::open(&mut world, 0, "stats");
    let (left, right) = (Input { left: true, ..Input::NONE }, Input { right: true, ..Input::NONE });
    let mut seen = Vec::new();
    for pressed in [right, right, right, left, left] {
        assert_eq!(menu::step(&mut world, 0, "stats", &pressed), PageStep::Stay);
        seen.push(world.seats[0].stats.unwrap());
    }
    use Ranking::{Earned, Gave, Miles};
    assert_eq!(seen, [Gave, Miles, Earned, Miles, Gave]);
}
