//! The game under rollback, with no window and no network: eight clients over
//! the engine's packet link in memory, which is late and loses packets by a
//! seed, each seat a member of a shared world who is not its number. All must
//! settle on the world `sim` gives for the inputs they held.
//!
//! `cargo test --release --test rollback -- --nocapture` prints what the match
//! cost.

// The one place a clock is read: what the steps cost is the question here.
// The game itself reads none.
#![allow(clippy::disallowed_types)]

use std::time::{Duration, Instant};

use engine::prelude::*;
use friendshipping::players::SEATS;
use friendshipping::{Tuning, World};
use net::{DirectRelay, PacketHub, Rollback, RollbackLink};

/// The window the shipped player plays a rollback match with.
const WINDOW: u32 = 12;

/// The member in each seat: none the seat's own number.
const MEMBERS: [u8; SEATS] = [16, 3, 9, 1, 12, 7, 5, 14];

/// What seat `seat` holds at frame `frame`: half of them drive about by hand,
/// each turning at a time of its own and buying in the garage, and half take the auto-steer to a site
/// they pick.
fn held(seat: u32, frame: u64) -> Input {
    let own = u64::from(seat);
    if seat.is_multiple_of(2) {
        return Input {
            start: frame / 8 < own && frame % 8 < 4,
            b: (80..84).contains(&frame),
            digit_6: frame % 97 == own,
            digit_0: frame % 61 == own,
            ..Input::NONE
        };
    }
    // The first two visits to the garage buy the semi and an engine, and the
    // later ones a look from its second page.
    let looks = frame / 211 >= 2 && frame % 211 == own + 2;
    let leg = (frame / (17 + own * 3)) % 4;
    Input {
        up: leg != 3,
        down: leg == 3,
        left: leg == 1,
        right: leg == 2,
        a: frame % 90 < 12,
        digit_5: frame % 131 == own,
        digit_6: looks,
        // Two open the bank and press on one step.
        digit_7: own < 4 && matches!(frame, 760 | 790),
        // Opens the garage, buys what is marked, and closes it.
        digit_9: frame % 211 == own || frame % 211 == own + 9,
        start: frame % 211 == own + 5 || (own < 4 && frame == 770),
        ..Input::NONE
    }
}

struct Client {
    seat: u32,
    link: RollbackLink<World, DirectRelay<net::MemoryPackets>>,
    settled: Vec<Vec<Input>>,
    again: u64,
    longest: Duration,
    total: Duration,
    ticks: u64,
}

impl Client {
    fn new(hub: &PacketHub, seat: u32, tuning: &Tuning) -> Client {
        let relay = DirectRelay::new(SEATS as u32, seat, 7, hub.packets(seat));
        let mut rollback = Rollback::new(SEATS as u32, seat, 0, WINDOW);
        for (seat, member) in MEMBERS.into_iter().enumerate() {
            rollback.member(seat as u32, member);
        }
        Client {
            seat,
            link: RollbackLink::new(rollback, relay, World::new(1, tuning.clone())),
            settled: Vec::new(),
            again: 0,
            longest: Duration::ZERO,
            total: Duration::ZERO,
            ticks: 0,
        }
    }

    fn done(&self, end: u64) -> bool {
        self.link.frame() >= end && self.settled.len() as u64 >= end
    }

    /// One display frame, as the player's window does it.
    fn tick(&mut self, end: u64) {
        let began = Instant::now();
        let mut events = Vec::new();
        self.again += self.link.poll(&mut events, &mut self.settled).unwrap();
        if self.link.frame() < end {
            let local = held(self.seat, self.link.frame());
            self.link.step(local, &mut events, &mut self.settled);
        }
        let took = began.elapsed();
        self.longest = self.longest.max(took);
        self.total += took;
        self.ticks += 1;
    }
}

/// The world `sim` gives for a match's settled inputs.
fn sim(settled: &[Vec<Input>], tuning: &Tuning) -> World {
    let mut script = Script::new();
    for inputs in settled {
        script.add(inputs, 1);
    }
    let run = Run::<World>::new(1, tuning.clone(), script);
    let mut runner = run.runner();
    runner.run_to(run.end());
    runner.into_state()
}

/// A client a seat plays `end` frames over a link whose packets take 2 to 6
/// ticks and a tenth of which are lost.
fn played(end: u64) -> Vec<Client> {
    // No one has money yet, so the garage is free.
    let mut tuning = Tuning::default();
    tuning.garage.semi = 0;
    tuning.garage.engine = [0; 3];
    tuning.looks.lime.price = 0;
    tuning.bank.level = [0; 3];
    let hub = PacketHub::new(SEATS as u32, 11, (2, 6), 100);
    let mut clients: Vec<Client> = (0..SEATS as u32).map(|seat| Client::new(&hub, seat, &tuning)).collect();
    for _ in 0..end * 4 {
        if clients.iter().all(|client| client.done(end)) {
            break;
        }
        hub.tick();
        for client in &mut clients {
            client.tick(end);
        }
    }
    assert!(clients.iter().all(|client| client.done(end)), "the match did not end");
    let first = &clients[0].settled;
    assert!(clients.iter().all(|client| client.settled == *first));
    let state = sim(first, &tuning);
    for client in &clients {
        assert_eq!(client.link.rollback().desync(), None);
        assert!(*client.link.state() == state, "seat {} differs from sim", client.seat);
    }
    clients
}

#[test]
fn eight_members_who_guess_each_other_wrong_end_in_the_world_sim_gives() {
    let clients = played(900);
    let worst = clients.iter().max_by_key(|client| client.total).expect("a client");
    println!(
        "{:.1} steps again a frame, mean {:.2} ms, longest {:.2} ms",
        worst.again as f64 / worst.ticks as f64,
        worst.total.as_secs_f64() * 1000.0 / worst.ticks as f64,
        worst.longest.as_secs_f64() * 1000.0,
    );
    assert!(clients.iter().all(|client| client.again > 200));
    let world = clients[0].link.state();
    for (seat, member) in MEMBERS.into_iter().enumerate() {
        assert_eq!(world.seats[seat].member, member);
        let player = &world.players[usize::from(member) - 1];
        assert!(player.distance > 200.0, "member {member} drove {}", player.distance);
        if seat % 2 == 1 {
            assert!(player.garage.semi && player.garage.engine > 0, "member {member} has {:?}", player.garage);
            assert_eq!(player.looks.paints, 1, "member {member} has a paint");
        }
    }
    // Two pressed on one step in the bank, and it bought one level.
    assert_eq!(world.goods.docks.iter().map(|dock| u32::from(dock.level)).sum::<u32>(), 1);
    assert_eq!(world.here().len(), SEATS);
}
