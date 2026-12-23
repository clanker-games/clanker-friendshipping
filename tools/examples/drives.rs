//! How often the auto-steer gets from each pickup to a drop-off through the
//! traffic: `cargo run --release -p tools --example drives -- SEEDS`. Prints the
//! drives that took too long, how many bumped into cars, the mean time, and the
//! speed along the route, which `[loads] pace` in `tuning.toml` is: for each
//! vehicle new, and with every part at its last level.
use engine::prelude::*;
use friendshipping::city::{CELL, City, SiteId};
use friendshipping::garage::{Garage, LEVELS};
use friendshipping::truck::{Rig, Truck, Vehicle};
use friendshipping::{Tuning, World};

/// A drive's seed and pickup, its seconds and the pixels of its route if it got
/// there, its bumps, and where the truck ended.
type Drive = (u64, u32, Option<(f32, f32)>, u32, Vec2);

fn main() {
    let seeds: u64 = std::env::args().nth(1).and_then(|seeds| seeds.parse().ok()).unwrap_or(10);
    let city = City::load();
    let kinds = [Vehicle::Truck, Vehicle::Semi].into_iter().flat_map(|vehicle| [(vehicle, 0), (vehicle, LEVELS as u8)]);
    for (vehicle, level) in kinds {
        let results: Vec<Drive> = std::thread::scope(|scope| {
            let drives: Vec<_> = (0..6)
                .map(|lane| {
                    let city = &city;
                    scope.spawn(move || (0..seeds).map(|seed| drive(city, vehicle, level, seed + 1, lane + 1)).collect::<Vec<_>>())
                })
                .collect();
            drives.into_iter().flat_map(|drive| drive.join().expect("a drive")).collect()
        });
        let there: Vec<(f32, f32)> = results.iter().filter_map(|result| result.2).collect();
        let bumps: u32 = results.iter().map(|result| result.3).sum();
        println!(
            "{vehicle:?} at level {level}: {} of {} there, {:.1} s each, {:.0} pixels a second, {bumps} bumps",
            there.len(),
            results.len(),
            there.iter().map(|drive| drive.0).sum::<f32>() / there.len().max(1) as f32,
            there.iter().map(|drive| drive.1).sum::<f32>() / there.iter().map(|drive| drive.0).sum::<f32>()
        );
        for (seed, number, _, _, at) in results.iter().filter(|result| result.2.is_none()).take(8) {
            println!("  late: seed {seed} DF {number} at {:.0},{:.0}", at.x, at.y);
        }
    }
}

fn drive(city: &City, vehicle: Vehicle, level: u8, seed: u64, number: u32) -> Drive {
    let (from, to) = (SiteId::pickup(number), SiteId::dropoff((number + seed as u32) % 6 + 1));
    let cells = city.route_length(from, to).expect("a route");
    let tuning = Tuning { vehicle, ..Tuning::default() };
    let mut world = World::new(seed, tuning);
    world.players[0].garage = Garage {
        semi: vehicle == Vehicle::Semi,
        engine: level,
        tires: level,
        brakes: level,
    };
    let yard = city.site(from).expect("a site").yard.center();
    world.players[0].truck = Truck::parked_as(Rig::of(vehicle, false), yard, 0.0);
    world.seats[0].camera = world.camera_target(0);
    world.players[0].target = Some(to);
    for dock in &mut world.goods.docks {
        dock.load = None;
        dock.restock = u32::MAX;
    }
    world.players[0].autosteer = Some(Default::default());
    let most = ((cells as f32 * CELL / 200.0 + 10.0) * 1.5 * 60.0) as u32;
    for step in 1..=most {
        world.step(&Input::NONE, &mut Vec::new());
        if world.in_yard(0).map(|site| site.id()) == Some(to) {
            return (seed, number, Some((step as f32 / 60.0, cells as f32 * CELL)), world.players[0].bumps, world.players[0].truck.pos);
        }
    }
    (seed, number, None, world.players[0].bumps, world.players[0].truck.pos)
}
