//! The city: what is made from its map, its districts, that it holds together, that
//! a truck drives across it from one corner to the other, the view that follows
//! the truck, what is drawn and in what order, the minimap, the palettes and the
//! tuning.

mod common;

use std::collections::BTreeSet;
use std::f32::consts::{FRAC_PI_2, PI};

use engine::prelude::*;
use engine::window_quarters;
use friendshipping::city::{AreaKind, CELL, City, DistrictKind, SiteKind, Use};
use friendshipping::look::{Roof, Style, grow};
use friendshipping::minimap::{Chart, MINIMAP_CELLS};
use friendshipping::palette::PaletteName;
use friendshipping::truck::{HALF, Truck};
use friendshipping::view::Standing;
use friendshipping::{Event, Tuning, World};

fn start_in(style: Style, palette: PaletteName) -> Tuning {
    Tuning {
        style,
        palette,
        ..Tuning::default()
    }
}

/// The world after a script, and the events of the run with their frames.
fn after(tuning: Tuning, script: &str) -> (World, Vec<(u64, Event)>) {
    let script = Script::parse_inline(script).expect("a valid inline script");
    let run = Run::<World>::new(1, tuning, script);
    let mut runner = run.runner();
    runner.run_to(run.end());
    let events = runner
        .events()
        .iter()
        .map(|event| (event.frame, event.event.clone()))
        .collect();
    (runner.into_state(), events)
}

/// The game's world with the truck parked at `pos`, facing `heading`.
fn parked_at(pos: Vec2, heading: f32) -> World {
    let mut world = World::new(1, Tuning::default());
    world.players[0].truck = Truck::parked(pos, heading);
    world.seats[0].camera = world.camera_target(0);
    world
}

fn drawn(world: &World) -> DrawList {
    let mut list = DrawList::new();
    world.draw(&mut list);
    list
}

fn ids(list: &DrawList, kind: &str) -> BTreeSet<u32> {
    list.tagged(kind)
        .filter_map(|command| command.tag.map(|tag| tag.id))
        .collect()
}

#[test]
fn the_city_is_made_from_its_map() {
    let city = City::load();
    assert_eq!((city.cols, city.rows), (300, 300));
    assert_eq!(city.world, Rect::new(0.0, 0.0, 24_000.0, 24_000.0));
    assert!(city.buildings.len() > 3000, "{} buildings", city.buildings.len());
    assert!(city.trees.len() > 500, "{} trees", city.trees.len());
    for kind in [SiteKind::Pickup, SiteKind::Dropoff] {
        let numbers: Vec<u32> = city.sites.iter().filter(|site| site.kind == kind).map(|site| site.number).collect();
        assert_eq!(numbers, [1, 2, 3, 4, 5, 6], "{kind:?}");
    }
    let labels: Vec<String> = city.sites.iter().map(|site| site.label()).take(2).collect();
    assert!(labels.iter().all(|label| label.starts_with("DF ") || label.starts_with("RF ")), "{labels:?}");
}

#[test]
fn every_building_stands_inside_its_block_apart_from_every_other_solid() {
    let city = City::load();
    for (id, building) in city.buildings.iter().enumerate() {
        let rect = building.rect;
        // A house and a row of containers may be one cell wide, at a block's edge.
        let least = if matches!(building.roof, Roof::Gable | Roof::Containers) { 46.0 } else { 90.0 };
        assert!(rect.w >= least && rect.h >= least, "building {id} is {rect:?}");
        let middle = rect.center();
        let block = (city.blocks.iter())
            .find(|block| block.rect().contains(middle))
            .unwrap_or_else(|| panic!("building {id} is on no block"));
        assert!(City::ground(*block).contains_rect(rect), "building {id} is off its block's ground");
        // Nothing else solid within a few pixels of it.
        let room = grow(rect, 4.0);
        let touching = city.solids_near(room).into_iter().filter(|solid| solid.overlaps(room)).count();
        assert_eq!(touching, 1, "building {id} at {rect:?}");
    }
}

#[test]
fn every_road_cell_is_in_a_straight_band_and_nothing_else_is() {
    let city = City::load();
    let mut covered = vec![false; (city.cols * city.rows) as usize];
    for band in &city.roads {
        let cells = band.cells;
        let wide = if band.across { cells.h } else { cells.w };
        assert!(wide <= 2 || (cells.w, cells.h) == (1, 1), "{band:?}");
        for row in cells.row..cells.row + cells.h {
            for col in cells.col..cells.col + cells.w {
                assert_eq!(city.use_at(col, row), Some(Use::Road), "{band:?} at {col},{row}");
                covered[(row * city.cols + col) as usize] = true;
            }
        }
    }
    for row in 0..city.rows {
        for col in 0..city.cols {
            if city.use_at(col, row) == Some(Use::Road) {
                assert!(covered[(row * city.cols + col) as usize], "road at {col},{row} in no band");
            }
        }
    }
    // The road round the edge, and at least two avenues each way across all of it.
    let whole = |across: bool| {
        (city.roads.iter())
            .filter(|band| band.across == across)
            .filter(|band| if across { band.cells.w == city.cols } else { band.cells.h == city.rows })
            .map(|band| if across { band.cells.h } else { band.cells.w })
            .collect::<Vec<u32>>()
    };
    for across in [true, false] {
        let widths = whole(across);
        assert!(widths.iter().filter(|&&wide| wide == 2).count() >= 2, "across {across}: {widths:?}");
    }
}

#[test]
fn the_six_pickups_and_six_drop_offs_are_far_apart_and_their_yards_are_clear() {
    let city = City::load();
    let solids = &city.solids;
    for (at, site) in city.sites.iter().enumerate() {
        for heading in [0.0, FRAC_PI_2, PI, -FRAC_PI_2] {
            let truck = Truck::parked(site.yard.center(), heading);
            assert!(!truck.inside_any(solids), "{} at {heading}", site.label());
        }
        for other in &city.sites[at + 1..] {
            let apart = (site.yard.center() - other.yard.center()).length();
            assert!(apart > 2500.0, "{} and {} are {apart} apart", site.label(), other.label());
        }
    }
}

#[test]
fn the_start_is_on_a_street_clear_of_every_solid_and_trees_stand_on_parks() {
    let city = City::load();
    for heading in [0.0, 1.0, 2.0, -1.5, FRAC_PI_2] {
        assert!(!Truck::parked(city.start, heading).inside_any(&city.solids), "start at {heading}");
    }
    let (col, row) = city.cell_at(city.start).expect("the start is on the map");
    assert_eq!(city.use_at(col, row), Some(Use::Road));
    for (id, (pos, _)) in city.trees.iter().enumerate() {
        let (col, row) = city.cell_at(*pos).expect("on the map");
        assert!(matches!(city.use_at(col, row), Some(Use::Tree | Use::LawnTree)), "tree {id}");
    }
}

#[test]
fn a_city_is_kept_in_the_state_as_its_map_and_made_again_from_it() {
    let world = World::new(1, Tuning::default());
    let state = state_value(&world);
    let city = state["city"].as_object().expect("the city is an object");
    let fields: BTreeSet<&str> = city.keys().map(String::as_str).collect();
    assert_eq!(fields, BTreeSet::from(["name", "at", "cell", "kinds", "rows", "spawns"]));
    let restored: World = match restore::<World>(&snapshot_json(&world, 0)) {
        Ok(restored) => restored.state,
        Err(error) => panic!("{error}"),
    };
    assert_eq!(restored.city, world.city);
}

#[test]
fn a_map_a_city_cannot_be_made_from_says_what_is_wrong() {
    let rows = |rows: &[&str]| rows.iter().map(|row| row.to_string()).collect::<Vec<String>>();
    let wrong = |lines: &[&str]| match City::new(common::map(&rows(lines))) {
        Ok(_) => panic!("{lines:?} made a city"),
        Err(error) => error,
    };
    assert_eq!(wrong(&["S....", ".,,..", ".,...", "....."]), "the block at 1,1 is not a rectangle");
    assert_eq!(
        wrong(&["S.....", ".aa,..", ".a,,..", "......"]),
        "the Building(Terracotta) at 1,1 is not a rectangle"
    );
    assert_eq!(wrong(&["......", ".aa...", "......"]), "has no `start` spawn");
    // A park need not be a rectangle: it may hold a pond.
    let city = common::city(&rows(&["S.....", ".\"\"\"\".", ".\"~~\".", ".\"\"\"\".", "......"]));
    assert_eq!(city.solids.len(), 1 + 4, "the pond and the walls");
}

/// Drives the truck from where it is through `points` in turn, as a careful
/// driver would: it aims at a point [`AHEAD`] pixels on along the line to the
/// next point, keeps to `cruise`, and slows to `corner` before each turn.
/// Checks the world after every step. Returns the steps it took, or `None` if
/// it took more than `most`.
fn drive_through(world: &mut World, points: &[Vec2], cruise: f32, corner: f32, most: u32) -> Option<u32> {
    const AHEAD: f32 = 160.0;
    let mut from = world.players[0].truck.pos;
    let mut next = 0;
    for step in 1..=most {
        let truck = world.players[0].truck;
        let to = points[next];
        if (to - truck.pos).length() < 48.0 {
            (from, next) = (to, next + 1);
            if next == points.len() {
                return Some(step);
            }
            continue;
        }
        // The point on the line nearest the truck, and the aim past it.
        let line = (to - from).normalized();
        let along = (truck.pos - from).dot(line).clamp(0.0, (to - from).length());
        let aim = from + line * (along + AHEAD).min((to - from).length());
        let way = (aim - truck.pos).normalized();
        let forward = truck.forward();
        let cross = forward.x * way.y - forward.y * way.x;
        let turning = next + 1 < points.len() && (to - truck.pos).length() < 300.0;
        let want = if turning { corner } else { cruise };
        let speed = truck.along();
        let input = Input {
            right: cross > 0.01,
            left: cross < -0.01,
            up: speed < want - 10.0,
            down: speed > want + 20.0,
            ..Input::NONE
        };
        world.step(&input, &mut Vec::new());
        if let Err(error) = world.check_invariants() {
            panic!("after step {step}: {error}");
        }
    }
    None
}

#[test]
fn the_truck_drives_from_one_corner_of_the_city_to_the_other() {
    let city = City::load();
    let (width, height) = (city.world.w, city.world.h);
    // East along the road at the top, south down the first avenue that crosses
    // the whole city, and east along the road at the bottom.
    let avenue = (city.roads.iter())
        .find(|band| !band.across && band.cells.w == 2 && band.cells.h == city.rows)
        .expect("an avenue from north to south");
    let x = avenue.cells.rect().center().x;
    let half = CELL / 2.0;
    let points = [vec2(x, half), vec2(x, height - half), vec2(width - half, height - half)];
    let mut world = parked_at(vec2(half * 3.0, half), 0.0);
    // This driver sees no cars: `tests/traffic.rs` drives among them.
    world.tuning.traffic.count = 0;
    world.traffic.cars.clear();
    let steps = drive_through(&mut world, &points, 300.0, 90.0, 60 * 220);
    let steps = steps.unwrap_or_else(|| panic!("stuck at {:?}", world.players[0].truck.pos));
    assert!(world.players[0].distance > f64::from(width + height - 400.0), "drove {}", world.players[0].distance);
    assert!(steps < 60 * 180, "{steps} steps");
}

#[test]
fn the_districts_cover_the_city_and_each_holds_what_its_kind_does() {
    let city = City::load();
    assert_eq!(city.districts.len(), 49);
    let area: u32 = city.districts.iter().map(|district| district.cells.w * district.cells.h).sum();
    assert_eq!(area, city.cols * city.rows, "they cover it, and none twice");
    let count = |kind| city.districts.iter().filter(|district| district.kind == kind).count();
    let kinds = [DistrictKind::Downtown, DistrictKind::Midtown, DistrictKind::Suburb, DistrictKind::Industry];
    assert_eq!(kinds.map(count), [9, 12, 20, 8]);
    let kind_at = |point| city.district(point).expect("a district").kind;
    assert_eq!(kind_at(city.start), DistrictKind::Downtown);
    for building in &city.buildings {
        let kind = kind_at(building.rect.center());
        match building.roof {
            Roof::Gable => assert_eq!(kind, DistrictKind::Suburb, "a house at {:?}", building.rect),
            Roof::Containers => assert_eq!(kind, DistrictKind::Industry, "containers at {:?}", building.rect),
            _ => {}
        }
    }
    let houses = city.buildings.iter().filter(|building| building.roof == Roof::Gable).count();
    assert!(houses > 2000, "{houses} houses");
    let heights = |of| {
        let tall: Vec<f32> = (city.buildings.iter())
            .filter(|building| matches!(building.roof, Roof::Plain | Roof::Unit) && kind_at(building.rect.center()) == of)
            .map(|building| building.height)
            .collect();
        tall.iter().sum::<f32>() / tall.len() as f32
    };
    assert!(heights(DistrictKind::Downtown) > heights(DistrictKind::Midtown) + 3.0);
    for site in &city.sites {
        let kind = kind_at(site.yard.center());
        match site.kind {
            SiteKind::Pickup => assert_ne!(kind, DistrictKind::Suburb, "{}", site.label()),
            SiteKind::Dropoff => assert_eq!(kind, DistrictKind::Suburb, "{}", site.label()),
        }
    }
    // A map with no marks has none, and the HUD says CITY.
    assert_eq!(common::open_lot().district(vec2(100.0, 100.0)), None);
}

#[test]
fn every_driveway_goes_from_a_house_over_the_sidewalk_to_the_street() {
    let city = City::load();
    let drives: Vec<Rect> = (city.areas.iter()).filter(|area| area.kind == AreaKind::Drive).map(|area| area.rect).collect();
    assert!(drives.len() > 2000, "{} driveways", drives.len());
    for drive in drives {
        let (middle, long) = (drive.center(), drive.w.max(drive.h));
        let way = if drive.w > drive.h { vec2(1.0, 0.0) } else { vec2(0.0, 1.0) };
        let is = |by: f32| city.cell_at(middle + way * by).and_then(|(col, row)| city.use_at(col, row));
        let ends = [is(long / 2.0 + 2.0), is(-long / 2.0 - 2.0)];
        assert_eq!(ends.iter().filter(|&&end| end == Some(Use::Road)).count(), 1, "{drive:?}: {ends:?}");
        assert!(!city.solids_near(drive).iter().any(|solid| solid.overlaps(drive)), "{drive:?} runs into a house");
    }
}

#[test]
fn the_hud_names_the_district_the_truck_is_in() {
    let city = City::load();
    let title = |pos| {
        let list = drawn(&parked_at(pos, 0.0));
        let text = list.tagged("hud").find_map(|command| match &command.op {
            Op::Text { text, .. } => Some(text.clone()),
            _ => None,
        });
        text.expect("a title")
    };
    assert_eq!(title(city.start), "DOWNTOWN - DESERT NOON");
    // The road at the four corners of the city, and at the middle of its sides.
    let (half, end) = (CELL / 2.0, city.world.w - CELL / 2.0);
    let names = [(half, half), (end, half), (half, end), (end, end)].map(|(x, y)| title(vec2(x, y)));
    assert_eq!(names.map(|name| name.replace(" - DESERT NOON", "")), ["MAPLE HILLS", "ORCHARD PARK", "WILLOW GROVE", "SUNNY ACRES"]);
    assert_eq!(title(vec2(city.world.w / 2.0, half)), "NORTH WORKS - DESERT NOON");
}

#[test]
fn the_minimap_shows_the_streets_round_the_truck_and_cuts_off_the_rest() {
    let city = City::load();
    let frame = World::minimap_frame();
    let chart = Chart::round(&city, frame, city.start);
    let inner = grow(frame, -8.0);
    assert!((chart.at(city.start) - inner.center()).length() < 0.01, "the truck in the middle");
    assert!((chart.scale * CELL * MINIMAP_CELLS - inner.w).abs() < 0.01);
    // In a corner of the city it stops at the edge.
    let corner = Chart::round(&city, frame, vec2(40.0, 40.0));
    assert_eq!(corner.from, Vec2::ZERO);
    // A line in and out of it, one along its edge, and one that never comes in.
    let side = MINIMAP_CELLS * CELL;
    let from = chart.from;
    let parts = chart.line(&[from + vec2(-500.0, 800.0), from + vec2(side + 500.0, 800.0), from + vec2(side + 500.0, 1600.0), from + vec2(1000.0, 1600.0)]);
    assert_eq!(parts.len(), 2);
    assert!(parts.iter().flatten().all(|&point| grow(inner, 0.01).contains(point)), "{parts:?}");
    assert!(chart.line(&[from - vec2(100.0, 0.0), from + vec2(-100.0, 900.0)]).is_empty());
    assert_eq!(chart.rect(Rect::new(0.0, 0.0, 80.0, 80.0)), None);
    // Everything of it is drawn inside its frame, the 12 sites too.
    for pos in [city.start, vec2(40.0, 40.0), city.sites[0].yard.center()] {
        let list = drawn(&parked_at(pos, 0.0));
        for command in list.tagged("minimap") {
            if let Op::Rect { rect, .. } = &command.op {
                assert!(grow(frame, 0.01).contains_rect(*rect), "{command:?}");
            }
            if let Op::Ellipse { center, .. } = &command.op {
                assert!(frame.contains(*center), "{command:?}");
            }
        }
        let dots = |id| list.tagged("minimap").filter(|command| command.tag.is_some_and(|tag| tag.id == id)).count();
        assert_eq!((dots(5), dots(8)), (22, 2), "eleven sites and the target");
    }
}

#[test]
fn the_key_8_opens_the_map_of_the_whole_city_with_every_site_s_name() {
    let (closed, _) = after(Tuning::default(), "wait:2");
    let (open, events) = after(Tuning::default(), "8 wait");
    assert!(open.seats[0].map);
    assert_eq!(common::facts(events.into_iter().map(|(_, event)| event).collect()), []);
    let texts = |world: &World| {
        let list = drawn(world);
        assert_eq!(list.first_unscaled().map(|command| format!("{command:?}")), None);
        assert!(list.len() < 4000, "{} commands", list.len());
        let mut texts: Vec<String> = (list.tagged("minimap"))
            .filter_map(|command| match &command.op {
                Op::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        texts.sort_unstable();
        texts
    };
    assert!(texts(&closed).is_empty());
    let names: Vec<String> = ["DF", "RF"].iter().flat_map(|kind| (1..=6).map(move |number| format!("{kind} {number}"))).collect();
    assert_eq!(texts(&open), names);
    let (again, _) = after(Tuning::default(), "8 wait 8 wait");
    assert!(!again.seats[0].map);
    // With the delivery board open under it, neither covers the other.
    let (both, _) = after(Tuning::default(), "8 wait start wait");
    assert_eq!(texts(&both), names);
    let list = drawn(&both);
    let board = list.tagged("board").find_map(|command| match &command.op {
        Op::RoundRect { rect, .. } => Some(*rect),
        _ => None,
    });
    let board = board.expect("the board");
    assert!(!World::map_frame(true).overlaps(board) && World::map_frame(false).overlaps(board), "{board:?}");
}

#[test]
fn a_minute_of_every_kind_of_driving_in_the_city_keeps_the_truck_out_of_every_solid() {
    let script = Script::parse_inline(
        "up:200 up+right:50 up:120 up+a+left:40 up:200 down:90 down+left:60 \
         up+right:120 up:300 up+a+right:90 up:240 left+up:80 up:400 down+right:200 \
         up+a:60 up+left:300 up:500",
    )
    .expect("a valid inline script");
    let mut world = World::new(1, Tuning::default());
    for frame in 0..script.len() {
        world.step(&script.input_at(frame), &mut Vec::new());
        if let Err(error) = world.check_invariants() {
            panic!("after step {}: {error}", frame + 1);
        }
    }
    assert!(world.players[0].bumps > 0, "it met nothing");
    assert!(!world.players[0].truck.inside_any(&world.city.solids));
}

#[test]
fn the_game_starts_as_the_tuning_says_with_the_truck_parked_at_the_start_in_view() {
    let world = World::new(1, start_in(Style::Flat, PaletteName::Twilight));
    assert_eq!(world.style, Style::Flat);
    assert_eq!(world.players[0].palette, PaletteName::Twilight);
    assert_eq!(world.players[0].truck, Truck::parked(world.city.start, 0.0));
    assert_eq!(world.seats[0].camera, world.camera_target(0));
    assert_eq!(world.seats[0].camera, world.city.start - vec2(640.0, 360.0));
}

#[test]
fn each_style_draws_what_is_in_view_the_truck_and_the_minimap() {
    for style in [Style::Flat, Style::TopDown] {
        let world = World::new(1, start_in(style, PaletteName::DesertNoon));
        let list = drawn(&world);
        let buildings = ids(&list, "building");
        assert!(buildings.len() >= 8, "{style:?}: {} buildings", buildings.len());
        assert!(buildings.len() < 80, "{style:?}: {} buildings", buildings.len());
        assert_eq!(ids(&list, "truck"), BTreeSet::from([0]), "{style:?}");
        assert!(list.tagged("hud").count() >= 6, "{style:?}");
        // The frame, the city, its roads and parks, the view, 12 sites and the truck.
        assert!(list.tagged("minimap").count() > 12 + 4 + 3, "{style:?}");
        assert!(list.len() < 2000, "{style:?}: {} commands", list.len());
        assert_eq!(list.tagged("skid").count(), 0, "{style:?}");
        assert_eq!(list.tagged("brake_light").count(), 0, "{style:?}");
    }
}

#[test]
fn a_site_s_marker_shows_when_it_is_in_view_and_the_hud_names_its_yard() {
    let city = City::load();
    let site = city.sites[0];
    let mut world = parked_at(site.yard.center(), 0.0);
    world.players[0].truck = Truck::parked(site.yard.center(), 0.0);
    assert_eq!(world.in_yard(0), Some(&site));
    let list = drawn(&world);
    assert!(list.tagged("marker").count() >= 5, "a ring, a dot, a label and the yard's edge");
    let away = parked_at(city.start, 0.0);
    assert_eq!(away.in_yard(0), None);
}

#[test]
fn skid_marks_and_brake_lights_are_drawn_when_the_truck_slides_and_brakes() {
    let tuning = start_in(Style::TopDown, PaletteName::DesertNoon);
    let (world, _) = after(tuning.clone(), "up:100 up+right+a:20");
    let list = drawn(&world);
    assert!(list.tagged("skid").count() >= 2, "a line for each rear wheel");
    assert_eq!(list.tagged("brake_light").count(), 2, "the handbrake is held");
    let (world, _) = after(tuning.clone(), "up:100 down:5");
    assert_eq!(drawn(&world).tagged("brake_light").count(), 2, "braking");
    let (world, _) = after(tuning, "up:100");
    assert_eq!(drawn(&world).tagged("brake_light").count(), 0, "driving");
}

#[test]
fn the_truck_is_drawn_behind_a_building_south_of_it_and_in_front_of_one_north() {
    let city = City::load();
    let (id, building) = (city.buildings.iter().enumerate())
        .find(|(_, building)| building.rect.w >= 100.0)
        .expect("a wide building");
    let rect = building.rect;
    let order = |pos: Vec2| {
        let world = parked_at(pos, 0.0);
        let order = world.standing_order(world.view(0));
        let at = |standing| order.iter().position(|&s| s == standing).expect("drawn");
        (at(Standing::Truck(0)), at(Standing::Building(id)))
    };
    let (truck, behind) = order(vec2(rect.center().x, rect.y - HALF.y - 2.0));
    assert!(truck < behind, "north of it, the truck is drawn first");
    let (truck, behind) = order(vec2(rect.center().x, rect.bottom() + HALF.y + 2.0));
    assert!(truck > behind, "south of it, the truck is drawn last");
}

#[test]
fn the_view_follows_the_truck_and_keeps_it_on_screen() {
    let script = "up:200 up+right:60 up:150 up+left:90 up:120 down:120 up+a+right:60 up:200";
    let parsed = Script::parse_inline(script).expect("a valid inline script");
    let mut world = World::new(1, Tuning::default());
    let start = world.seats[0].camera;
    let (width, height) = World::CANVAS_SIZE;
    for frame in 0..parsed.len() {
        world.step(&parsed.input_at(frame), &mut Vec::new());
        world.check_invariants().expect("a world in range");
        // The whole truck is on screen, give or take the view's easing: 2 pixels.
        let bounds = world.players[0].truck.body().bounds();
        let screen = grow(Rect::new(world.seats[0].camera.x, world.seats[0].camera.y, width as f32, height as f32), 2.0);
        assert!(screen.contains_rect(bounds), "step {}: the truck {bounds:?}, the screen {screen:?}", frame + 1);
    }
    assert!((world.seats[0].camera - start).length() > 300.0, "the view moved {:?}", world.seats[0].camera - start);
}

#[test]
fn the_view_stops_at_the_city_s_edge() {
    let city = City::load();
    let mut world = parked_at(vec2(city.world.w - 400.0, CELL / 2.0), 0.0);
    for _ in 0..240 {
        world.step(&Input { up: true, ..Input::NONE }, &mut Vec::new());
    }
    assert!(world.players[0].truck.pos.x > city.world.w - 60.0, "{:?}", world.players[0].truck.pos);
    let reach = world.camera_reach();
    assert!((reach.x - 0.01..=reach.x).contains(&world.seats[0].camera.x), "{} of {}", world.seats[0].camera.x, reach.x);
    assert_eq!(world.seats[0].camera.y, 0.0);
}

/// A pixel of road beside the parked truck at the start: 20 pixels north of
/// its middle, which is in the middle of the canvas.
const ROAD_PIXEL: (u32, u32) = (640, 340);

#[test]
fn the_keys_1_to_4_pick_the_four_palettes_and_each_colors_the_city() {
    let tuning = start_in(Style::TopDown, PaletteName::Twilight);
    for (key, name) in (1..).zip(PaletteName::ALL) {
        let (world, events) = after(tuning.clone(), &format!("{key}"));
        assert_eq!(world.players[0].palette, name, "after {key}");
        let changed = name != PaletteName::Twilight;
        assert_eq!(events, if changed { vec![(1, Event::PaletteChanged { member: 1, palette: name })] } else { vec![] }, "{key}");
        let palette = world.tuning.palettes.get(name);
        let (x, y) = ROAD_PIXEL;
        assert_eq!(render(&world, Overlay::Off).pixel(x, y), palette.road, "{name:?}");
    }
    let (world, _) = after(tuning, "1 wait 4 wait 2");
    assert_eq!(world.players[0].palette, PaletteName::SlateTide);
}

#[test]
fn a_new_tuning_changes_the_palette_only_when_its_start_changed() {
    let tuning = start_in(Style::TopDown, PaletteName::DesertNoon);
    let (mut world, _) = after(tuning.clone(), "2");
    assert_eq!(world.players[0].palette, PaletteName::SlateTide);

    // An edit to a color keeps what the button chose.
    let mut recolored = tuning.clone();
    recolored.palettes.slate_tide.road = Color::hex(0x10_20_30);
    world.set_tuning(recolored.clone());
    assert_eq!(world.players[0].palette, PaletteName::SlateTide);
    let (x, y) = ROAD_PIXEL;
    assert_eq!(render(&world, Overlay::Off).pixel(x, y), Color::hex(0x10_20_30));

    // An edit to a start is applied.
    world.set_tuning(Tuning {
        palette: PaletteName::RoseDawn,
        style: Style::Flat,
        ..recolored
    });
    assert_eq!(world.players[0].palette, PaletteName::RoseDawn);
    assert_eq!(world.style, Style::Flat);
}

#[test]
fn a_window_draws_every_frame_at_its_own_size() {
    const { assert!(World::FILL_WINDOW) };
    assert_eq!(World::WINDOW_DRAW_MAX, (1920, 1080));
    // 1.5 on a screen of 1920×1080, and no more on a larger one.
    let quarters = |window| window_quarters(World::CANVAS_SIZE, window, World::WINDOW_DRAW_MAX);
    assert_eq!(quarters((1920, 1080)), 6);
    assert_eq!(quarters((1600, 900)), 5);
    assert_eq!(quarters((2560, 1440)), 6);
    // One command that does not scale and the window shows the canvas enlarged,
    // with no error, so frames with skid marks, brake lights, a site and the
    // minimap are checked.
    let city = City::load();
    for style in [Style::Flat, Style::TopDown] {
        let tuning = start_in(style, PaletteName::SlateTide);
        let (world, _) = after(tuning, "up:100 up+right+a:20");
        let mut at_site = parked_at(city.sites[0].yard.center(), 0.0);
        at_site.style = style;
        for world in [world, at_site] {
            let list = drawn(&world);
            let blocks = list.first_unscaled().map(|command| format!("{command:?}"));
            assert_eq!(blocks, None, "{style:?}");
            assert!(list.scaled(6).is_some(), "{style:?}");
        }
    }
}

#[test]
fn every_style_and_palette_passes_the_per_step_checks() {
    for style in [Style::Flat, Style::TopDown] {
        for palette in [
            PaletteName::DesertNoon,
            PaletteName::SlateTide,
            PaletteName::Twilight,
            PaletteName::RoseDawn,
        ] {
            let script = Script::parse_inline("up:60 up+right:20 3 b wait:200 up+a+left:20 down:30")
                .expect("a valid inline script");
            let run = Run::<World>::new(1, start_in(style, palette), script);
            if let Err(error) = check_determinism(&run) {
                panic!("{style:?} {palette:?}: {error:?}");
            }
        }
    }
}

