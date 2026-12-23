//! The looks: the garage's pages of them, buying, wearing and taking off, the
//! key 6 with paints, what others see, that no design hides what a truck
//! carries, and that every one is drawn as a window can scale.

mod common;

use engine::prelude::*;
use friendshipping::garage::{Garage, Item, Page, Part, preview_frame};
use friendshipping::look::{Freight, Livery, Look, Style};
use friendshipping::looks::{Looks, Paint, Stripe, Trim};
use friendshipping::palette::{Family, PaletteName};
use friendshipping::truck::{Rig, Truck, Vehicle};
use friendshipping::{Event, Tuning, World};

const NINE: Input = Input { digit_9: true, ..Input::NONE };
const SIX: Input = Input { digit_6: true, ..Input::NONE };
const START: Input = Input { start: true, ..Input::NONE };
const DOWN: Input = Input { down: true, ..Input::NONE };
const UP: Input = Input { up: true, ..Input::NONE };

const LIME: Item = Item::Paint(Paint::Lime);
const PAGES: [Page; 3] = [Page::Colors, Page::Stripes, Page::Trailers];

/// Every look there is.
fn all() -> Vec<Item> {
    PAGES.iter().flat_map(|page| page.rows()).filter(|item| !matches!(item, Item::Page(_))).collect()
}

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

fn drawn(world: &World, seat: usize) -> DrawList {
    let mut list = DrawList::new();
    world.draw_seat(seat as u32, &mut list);
    list
}

/// The colors of what is drawn of the truck of player `at`, in order.
fn colors(list: &DrawList, at: u32) -> Vec<Color> {
    (list.tagged("truck").filter(|command| command.tag.is_some_and(|tag| tag.id == at)))
        .filter_map(|command| match &command.op {
            Op::Polygon { color, .. } => Some(*color),
            _ => None,
        })
        .collect()
}

fn texts(list: &DrawList) -> Vec<String> {
    (list.tagged("garage"))
        .filter_map(|command| match &command.op {
            Op::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn six_or_enter_on_the_last_row_walks_the_pages_and_costs_nothing() {
    let mut world = on_the_road(50_000);
    tap(&mut world, NINE);
    let mut pages = Vec::new();
    for _ in 0..4 {
        assert_eq!(tap(&mut world, SIX), []);
        pages.extend(world.seats[0].garage.map(Item::page));
    }
    assert_eq!(pages, [Page::Colors, Page::Stripes, Page::Trailers, Page::Garage]);
    let mut pages = Vec::new();
    for _ in 0..4 {
        while !matches!(world.seats[0].garage, Some(Item::Page(_))) {
            assert_eq!(tap(&mut world, DOWN), []);
        }
        assert_eq!(tap(&mut world, START), []);
        pages.extend(world.seats[0].garage.map(Item::page));
    }
    assert_eq!(pages, [Page::Colors, Page::Stripes, Page::Trailers, Page::Garage]);
    assert_eq!((world.players[0].haul.money, world.players[0].looks), (50_000, Looks::default()));
    // From any page 9 closes it, and it opens on the first again.
    tap(&mut world, SIX);
    tap(&mut world, NINE);
    assert_eq!(world.seats[0].garage, None);
    world.players[0].garage = Garage { semi: true, engine: 3, tires: 3, brakes: 3 };
    tap(&mut world, NINE);
    assert_eq!(world.seats[0].garage, Some(Item::Page(Page::Colors)), "with nothing else left to buy");
}

#[test]
fn each_look_is_bought_once_goes_on_and_comes_off_and_on_for_nothing() {
    for item in all() {
        let mut world = on_the_road(0);
        let price = world.price(0, item).expect("a price");
        world.players[0].haul.money = price - 1;
        world.seats[0].garage = Some(item);
        assert_eq!(tap(&mut world, START), [], "{item:?} with $1 too little");
        assert_eq!(world.players[0].looks, Looks::default());

        world.players[0].haul.money = price + 7;
        let changed = |on| Event::LookChanged { member: 1, item, on };
        // Held, it acts once.
        let mut events = Vec::new();
        for _ in 0..30 {
            world.step(&START, &mut events);
        }
        world.step(&Input::NONE, &mut events);
        assert_eq!(common::facts(events), [Event::Bought { member: 1, item, price, money: 7 }, changed(true)]);
        assert!(world.players[0].looks.wears(item) && world.players[0].looks.owns(item));
        assert_eq!(tap(&mut world, START), [changed(false)]);
        assert!(!world.players[0].looks.wears(item) && world.players[0].looks.owns(item));
        assert_eq!(tap(&mut world, START), [changed(true)]);
        assert_eq!((world.price(0, item), world.players[0].haul.money), (None, 7));
    }
    assert_eq!(all().len(), 15);
}

#[test]
fn the_key_6_turns_the_cab_through_the_free_colors_and_the_paints_that_are_theirs() {
    let mut world = on_the_road(0);
    let start = world.players[0].cab;
    for item in [LIME, Item::Paint(Paint::Gold)] {
        world.seats[0].garage = Some(item);
        world.players[0].haul.money = 15_000;
        tap(&mut world, START);
    }
    tap(&mut world, START);
    world.seats[0].garage = None;
    assert_eq!((world.players[0].looks.paint, world.players[0].cab), (None, start), "the free color is back");
    let mut seen = Vec::new();
    for _ in 0..6 {
        assert_eq!(tap(&mut world, SIX).len(), 1);
        seen.push((world.players[0].cab, world.players[0].looks.paint));
    }
    let lilac = Family::Lilac;
    let expected = [
        (Family::Sand, None),
        (Family::Teal, None),
        (lilac, None),
        (lilac, Some(Paint::Lime)),
        (lilac, Some(Paint::Gold)),
        (Family::Terracotta, None),
    ];
    assert_eq!(start, Family::Terracotta);
    assert_eq!(seen, expected);
}

#[test]
fn what_is_marked_shows_on_the_players_own_truck_on_their_own_screen_alone() {
    let seat = |member: u8, input: Input| Input { member, ..input };
    let mut world = on_the_road(0);
    let both = |world: &mut World, input: Input| {
        for input in [input, Input::NONE] {
            world.step_players(&[seat(1, input), seat(2, Input::NONE)], &mut Vec::new());
        }
    };
    both(&mut world, Input::NONE);
    let lime = world.tuning.looks.lime.roof;
    let has = |world: &World, seat: usize| colors(&drawn(world, seat), 0).contains(&lime);
    both(&mut world, NINE);
    assert!(!has(&world, 0));
    both(&mut world, SIX);
    assert_eq!(world.seats[0].garage, Some(LIME));
    assert!(has(&world, 0), "tried on");
    assert!(!has(&world, 1), "not on the other's screen");
    assert_eq!((world.players[0].looks, world.players[0].haul.money), (Looks::default(), 0));
    both(&mut world, NINE);
    assert!(!has(&world, 0), "off again as it closes");
    // One that is theirs shows as it is worn.
    world.players[0].haul.money = 1000;
    world.seats[0].garage = Some(LIME);
    both(&mut world, START);
    assert!(world.players[0].looks.wears(LIME) && has(&world, 0));
    both(&mut world, START);
    assert!(!world.players[0].looks.wears(LIME) && !has(&world, 0), "taken off, with the mark still on it");
    both(&mut world, START);
    assert!(has(&world, 0));
}

#[test]
fn a_design_stands_out_from_the_lumber_under_it() {
    let mut world = on_the_road(0);
    for palette in PaletteName::ALL {
        world.players[0].palette = palette;
        for trim in Trim::ALL {
            let livery = worn(&mut world, &[Item::Trim(trim)]);
            let look = world.look(0);
            let draw = |livery: &Livery| {
                let mut list = DrawList::new();
                look.rig(&mut list, Rig::Semi, vec2(300.0, 300.0), 0.0, livery, Some((Freight::Lumber, Color::rgb(1, 2, 3))), 0);
                list
            };
            let of = |list: &DrawList, color: Color| list.commands().iter().filter(|command| matches!(command.op, Op::Polygon { color: other, .. } if other == color)).count();
            let bed = look.palette.terracotta.deep;
            let plain = Livery { trim: None, ..livery };
            assert_eq!(of(&draw(&livery), bed), of(&draw(&plain), bed), "{trim:?} in {palette:?} is lost on the bed");
        }
    }
}

#[test]
fn others_see_what_a_member_wears_and_their_bot_wears_it_too() {
    let mut world = on_the_road(0);
    let both = [Input { member: 1, ..Input::NONE }, Input { member: 2, ..Input::NONE }];
    world.step_players(&both, &mut Vec::new());
    for item in [Item::Paint(Paint::Cherry), Item::Stripe(Stripe::Twin), Item::Trim(Trim::Rails)] {
        world.players[1].looks.put(item, true);
    }
    world.players[1].looks.paints = 1 << Paint::Cherry as u16;
    world.players[1].looks.stripes = 1 << Stripe::Twin as u16;
    world.players[1].looks.trims = 1 << Trim::Rails as u16;
    world.check_invariants().expect("all of it theirs");
    world.players[1].truck.pos = world.players[0].truck.pos + vec2(100.0, 0.0);
    let cherry = world.tuning.looks.cherry.roof;
    let count = |world: &World| colors(&drawn(world, 0), 1).iter().filter(|&&color| color == cherry).count();
    // The cab, and a rail down each side.
    assert_eq!(count(&world), 3);
    let dot = |world: &World| {
        let list = drawn(world, 0);
        list.tagged("minimap").any(|command| matches!(command.op, Op::Ellipse { color, .. } if color == cherry))
    };
    assert!(dot(&world), "their dot on the minimap");
    world.step_players(&both[..1], &mut Vec::new());
    assert_eq!(world.seat_of(1), None);
    assert_eq!(count(&world), 3, "with a bot at the wheel");
}

/// A livery with every kind of look, in the colors of `world`'s tuning.
fn worn(world: &mut World, looks: &[Item]) -> Livery {
    world.players[0].looks = Looks::default();
    for &item in looks {
        world.players[0].looks.put(item, true);
    }
    world.livery(0, &world.look(0), None)
}

/// Whether `point` is in the convex outline `points`.
fn inside(points: &[Vec2], point: Vec2) -> bool {
    let sides = (0..points.len()).map(|at| {
        let (from, to) = (points[at], points[(at + 1) % points.len()]);
        (to.x - from.x) * (point.y - from.y) - (to.y - from.y) * (point.x - from.x)
    });
    let sides: Vec<f32> = sides.collect();
    sides.iter().all(|&side| side >= 0.0) || sides.iter().all(|&side| side <= 0.0)
}

#[test]
fn no_design_hides_what_a_truck_carries() {
    let mut world = on_the_road(0);
    // A load's color no other part has.
    let load = Color::rgb(1, 2, 3);
    let middle = vec2(200.0, 200.0);
    for trim in Trim::ALL {
        let livery = worn(&mut world, &[Item::Trim(trim)]);
        let rigs = Freight::ALL.map(|freight| (Rig::Semi, freight)).into_iter().chain([(Rig::Truck, Freight::Box)]);
        for (rig, freight) in rigs {
            let mut list = DrawList::new();
            world.look(0).rig(&mut list, rig, middle, 0.0, &livery, Some((freight, load)), 0);
            let shapes: Vec<(&[Vec2], Color)> = (list.commands().iter())
                .filter_map(|command| match &command.op {
                    Op::Polygon { points, color } if color.a == 255 => Some((points.as_slice(), *color)),
                    _ => None,
                })
                .collect();
            let (mut carried, mut shown) = (0, 0);
            for step in 0..240 * 60 {
                let point = middle + vec2((step % 240) as f32 * 0.5 - 59.75, (step / 240) as f32 * 0.5 - 14.75);
                let over: Vec<Color> = shapes.iter().filter(|(points, _)| inside(points, point)).map(|&(_, color)| color).collect();
                if over.contains(&load) {
                    carried += 1;
                    let trimmed = livery.trim.map(|(_, color)| color);
                    let last_load = over.iter().rposition(|&color| color == load);
                    let last_trim = over.iter().rposition(|&color| Some(color) == trimmed);
                    shown += usize::from(last_trim < last_load);
                }
            }
            assert!(carried > 100, "{rig:?} {freight:?}");
            let share = shown as f32 / carried as f32;
            let least = if rig == Rig::Truck { 1.0 } else { 0.7 };
            assert!(share >= least, "{trim:?} on {rig:?} {freight:?} leaves {share}");
        }
    }
}

#[test]
fn every_look_is_drawn_as_a_window_can_scale_and_inside_its_truck() {
    let mut world = on_the_road(0);
    let middle = vec2(300.0, 300.0);
    for item in all() {
        for palette in PaletteName::ALL {
            world.players[0].palette = palette;
            for style in [Style::Flat, Style::TopDown] {
                let livery = worn(&mut world, &[item]);
                let look = Look { style, ..world.look(0) };
                let rigs = Freight::ALL.map(|freight| (Rig::Semi, Some((freight, Color::rgb(1, 2, 3)))));
                for (rig, load) in rigs.into_iter().chain([(Rig::Truck, None), (Rig::Bobtail, None)]) {
                    let list = |livery: &Livery| {
                        let mut list = DrawList::new();
                        look.rig(&mut list, rig, middle, 0.0, livery, load, 0);
                        list
                    };
                    let (with, without) = (list(&livery), list(&look.plain(world.players[0].cab)));
                    assert_eq!(with.first_unscaled().map(|command| format!("{command:?}")), None);
                    let seen = |list: &DrawList| format!("{:?}", list.commands());
                    let hidden = matches!(item, Item::Trim(_)) && rig == Rig::Bobtail;
                    assert_eq!(seen(&with) == seen(&without), hidden, "{item:?} on {rig:?} in {style:?}");
                    // Tires, mirrors and the shadow stand out as they did.
                    let bounds = |list: &DrawList| {
                        let points = list.commands().iter().flat_map(|command| match &command.op {
                            Op::Polygon { points, .. } => points.clone(),
                            _ => Vec::new(),
                        });
                        points.fold((middle, middle), |(low, high), point| {
                            (vec2(low.x.min(point.x), low.y.min(point.y)), vec2(high.x.max(point.x), high.y.max(point.y)))
                        })
                    };
                    assert_eq!(bounds(&with), bounds(&without), "{item:?} on {rig:?} in {style:?}");
                }
            }
        }
    }
}

/// The root of `n` of a number from 0 to 1, by Newton's steps: the same bits on
/// every platform, as `powf` is not.
fn root(number: f32, n: i32) -> f32 {
    if number <= 0.0 {
        return 0.0;
    }
    let step = |at: f32, _| at - (at - number / at.powi(n - 1)) / n as f32;
    (0..200).fold(1.0, step)
}

/// How far apart two colors look: the distance of OKLab, times 100.
fn apart(a: Color, b: Color) -> f32 {
    let lab = |color: Color| {
        let part = |part: u8| {
            let part = f32::from(part) / 255.0;
            if part <= 0.04045 { part / 12.92 } else { root(((part + 0.055) / 1.055).powi(12), 5) }
        };
        let (r, g, b) = (part(color.r), part(color.g), part(color.b));
        let l = root(0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b, 3);
        let m = root(0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b, 3);
        let s = root(0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b, 3);
        [
            0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
            1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
            0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
        ]
    };
    let (a, b) = (lab(a), lab(b));
    a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt() * 100.0
}

#[test]
fn no_paint_can_be_taken_for_a_load() {
    let tuning = Tuning::default();
    let goods = &tuning.goods;
    let pairs = (0..goods.len()).flat_map(|a| (0..a).map(move |b| (a, b)));
    let closest = pairs.map(|(a, b)| apart(goods[a], goods[b])).fold(f32::INFINITY, f32::min);
    for paint in Paint::ALL {
        let roof = tuning.looks.tones(paint).roof;
        for &color in goods {
            assert!(apart(roof, color) > closest * 1.5, "{paint:?} is {} from {color:?}, and two goods {closest}", apart(roof, color));
        }
    }
}

#[test]
fn every_page_fits_its_panel_beside_the_map() {
    let mut world = on_the_road(0);
    let of_each = |world: &World| {
        let list = drawn(world, 0);
        assert_eq!(list.first_unscaled().map(|command| format!("{command:?}")), None);
        let panel = list.tagged("garage").find_map(|command| match &command.op {
            Op::RoundRect { rect, .. } => Some(*rect),
            _ => None,
        });
        let panel = panel.expect("the panel");
        assert!(!World::map_frame(true).overlaps(panel), "{panel:?}");
        assert!(World::view_from(Vec2::ZERO).contains_rect(panel), "{panel:?}");
        for command in list.tagged("garage") {
            if let Op::Text { pos, text, .. } = &command.op {
                assert!(pos.x + text.len() as f32 * 16.0 <= panel.right() - 8.0, "{text} runs out of the panel");
            }
        }
        // No text of a row runs into the next column's.
        for id in 1..=6 {
            let row: Vec<(f32, usize)> = (list.tagged("garage").filter(|command| command.tag.is_some_and(|tag| tag.id == id)))
                .filter_map(|command| match &command.op {
                    Op::Text { pos, text, .. } if !text.is_empty() => Some((pos.x, text.len())),
                    _ => None,
                })
                .collect();
            for pair in row.windows(2) {
                assert!(pair[0].0 + pair[0].1 as f32 * 16.0 <= pair[1].0, "{:?}", texts(&list));
            }
        }
        texts(&list)
    };
    for item in all().into_iter().chain([Item::Page(Page::Colors)]) {
        world.seats[0].garage = Some(item);
        let shown = of_each(&world);
        assert!(shown.contains(&"6 OR ENTER OPENS".to_string()), "{shown:?}");
    }
    world.seats[0].garage = Some(Item::Page(Page::Colors));
    assert!(of_each(&world).contains(&"PAINT SHOP".to_string()));
    world.seats[0].garage = Some(LIME);
    let shown = of_each(&world);
    for text in ["COLORS - YOU HAVE $0 - ENTER BUYS - 9 CLOSES", "$15000 NEED $15000 MORE", "SOUR YELLOW GREEN", "WHAT IT IS"] {
        assert!(shown.contains(&text.to_string()), "{text}: {shown:?}");
    }
    world.players[0].haul.money = 1000;
    tap(&mut world, START);
    assert!(of_each(&world).contains(&"ON - ENTER TAKES OFF".to_string()));
    tap(&mut world, START);
    assert!(of_each(&world).contains(&"YOURS - ENTER PUTS ON".to_string()));
    // A card over the panel has the vehicle twice its size, with a trailer for
    // a semi that pulls none.
    world.players[0].garage.semi = true;
    world.players[0].truck = world.players[0].truck.rigged(Rig::Bobtail);
    for trim in Trim::ALL {
        world.seats[0].garage = Some(Item::Trim(trim));
        of_each(&world);
        let list = drawn(&world, 0);
        let panel = list.tagged("garage").find_map(|command| match &command.op {
            Op::RoundRect { rect, .. } => Some(*rect),
            _ => None,
        });
        let card = preview_frame(panel.expect("the panel"));
        assert!(!card.overlaps(World::minimap_frame()) && !card.overlaps(World::map_frame(true)), "{card:?}");
        let trimmed = world.livery(0, &world.look(0), Some(Item::Trim(trim))).trim.expect("a design").1;
        let mut shown = false;
        for command in list.tagged("garage") {
            if let Op::Polygon { points, color } = &command.op {
                assert!(points.iter().all(|&point| card.contains(point)), "{trim:?} runs out of the card");
                shown |= *color == trimmed;
            }
        }
        assert!(shown, "{trim:?}");
    }
}

#[test]
fn a_save_keeps_the_looks_and_what_is_not_theirs_breaks_the_invariants() {
    let mut world = World::new(1, Tuning::default());
    world.players[0].haul.money = 40_000;
    for item in [LIME, Item::Stripe(Stripe::Checker), Item::Trim(Trim::Frame)] {
        world.seats[0].garage = Some(item);
        tap(&mut world, START);
    }
    let looks = world.players[0].looks;
    assert_eq!((looks.paint, looks.stripe, looks.trim), (Some(Paint::Lime), Some(Stripe::Checker), Some(Trim::Frame)));
    let save = world.save().expect("a save");
    let loaded = World::load(1, Tuning::default(), &save).expect("it loads");
    assert_eq!(loaded.players[0].looks, looks);

    let mut wrong = world.clone();
    wrong.players[0].looks.paint = Some(Paint::Gold);
    let error = wrong.check_invariants().expect_err("not bought");
    assert!(error.contains("Gold") && error.contains("not theirs"), "{error}");
    let mut wrong = world;
    wrong.players[0].looks.trims |= 1 << 5;
    assert!(wrong.check_invariants().expect_err("there are five").contains("none of"));
}

#[test]
fn a_look_changes_nothing_of_how_a_truck_drives() {
    let mut plain = on_the_road(0);
    let mut dressed = plain.clone();
    dressed.players[0].looks = Looks {
        paint: Some(Paint::Gold),
        stripe: Some(Stripe::Bands),
        trim: Some(Trim::Frame),
        paints: 31,
        stripes: 31,
        trims: 31,
    };
    for _ in 0..200 {
        plain.step(&UP, &mut Vec::new());
        dressed.step(&UP, &mut Vec::new());
    }
    assert_eq!(plain.players[0].truck, dressed.players[0].truck);
    assert!(plain.players[0].distance > 100.0);
    assert_eq!(dressed.price(0, Item::Part(Part::Engine)), plain.price(0, Item::Part(Part::Engine)));
    assert_eq!(dressed.price(0, Item::Vehicle(Vehicle::Semi)), Some(2500));
}

#[test]
fn a_loaded_semi_in_every_design_is_drawn_in_the_game() {
    let mut world = on_the_road(0);
    world.players[0].garage.semi = true;
    // The load that waits at the pickup, on the truck.
    world.players[0].haul.cargo = world.goods.docks[0].load.take();
    world.goods.docks[0].restock = 1200;
    world.players[0].truck = Truck::parked_as(Rig::Semi, world.players[0].truck.pos + vec2(300.0, 0.0), 0.0);
    for trim in Trim::ALL {
        world.players[0].looks = Looks { trim: Some(trim), trims: 31, ..Looks::default() };
        world.check_invariants().expect("a sound world");
        let trimmed = world.livery(0, &world.look(0), None).trim.expect("a design").1;
        assert!(colors(&drawn(&world, 0), 0).contains(&trimmed), "{trim:?}");
    }
}
