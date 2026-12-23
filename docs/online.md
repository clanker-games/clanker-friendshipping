# Online play

FriendShipping IO is played together in a **shared world** of the engine (A191): a save the hub keeps, which up to sixteen friends belong to and up to eight play at once, machine to machine, on the desktop or in a browser. Whoever is on plays it as a rollback match; when the last one leaves, their machine hands the save back to the hub. Nothing runs while nobody is on. `docs/worlds-plan.md` has the decisions and the results. "A world kept between sessions" in the engine's guide has how the engine does its part: the front, `Shared worlds`, the invites, the owner, hosts and guests.

Until 2026-12-22 the world was one SpacetimeDB database that a module of the game's own stepped, played by `cargo online` alone. Git keeps it: `server/`, `online/` and `src/online.rs` at `91535ce`. The released v0.2 never had it, since its player holds no client of it.

## What the game does

- `step_players` is the whole of it: every client steps every truck and every car from everyone's inputs, so there is no server's word to wait for and nothing to ask. `Input::member` says who is in each seat.
- `src/players.rs` keeps what is a member's by member, `World::players`, sixteen long: the truck and where it stands, its load, its cab and palette, the money, what they bought in the garage and the looks they wear, what they gave the bank, the GPS's target. What is of the session is by seat, `World::seats`: who is in it, their view, their last input, their delivery board, the marks of their garage and bank, which stats they look at, and whether their map is open.
- **A new member** begins on the road nearest the city's start with room for any rig and no truck within two cells, in a cab of the next color.
- **A member who is away** has a bot at the wheel while anyone else is in: the same auto-steer that `X` turns on, for `[world] bot_pay`, half, of the pay. After a delivery it picks one of the `bot_sites` nearest pickups with a load. A member who comes back has the truck where it is, the auto-steer off. While nobody is in, every truck stands still.
- **The cars** are one list, each near someone who is in: `[traffic] count` round each, up to `most` in the city, shared out evenly. A car never comes where anyone looks, and stops for every truck. Trucks pass through each other.
- **The bank** is `World::bank`, everyone's. The key 7 opens it, alone too, and Enter there pays in `[bank] pay_in` of the player's money or buys the marked pickup's next level with the bank's. Any member may buy. Seats press in order, and nothing more is bought or paid in for a second after a level is, so two who press at once buy one. The bank's label is there once a second member was ever in.
- **The stats,** the key 0, rank what each member did themself. What their bot did is in the totals and in `Player::by_bot`, which the save keeps.
- **Names.** The engine gives a game no player's name, so a truck is `TRUCK 3`, its member's number, with `(BOT)` while they are away. The match's own menu has the names.

## The save

`World::save` is the members, the docks with their loads, and the bank, about 6 KB with one member. The cars are not in it: they fill in as a world opens, as do the seats and the skid marks. `Play alone` saves too, after each delivery and with `Save` in its menu.

**A world keeps the tuning it was made with**, for good: the hub gives that to every later session, and a build that cannot read it cannot open the world. So a number added to `tuning.toml` after v0.3 gets a default in `Added`, `src/lib.rs`, which reads it from `tuning.toml`, and no number is taken away or renamed. `tests/players.rs` reads v0.3's own `tuning.toml`, `tests/common/tuning_v0_3.toml`, and fails when one is forgotten. An old world plays with its own numbers and the new ones beside them.

## Trying it

- `cargo sim run --input "#1 b:1 wait:600 | #2 up:300 away:300"`: two members in one world, a track a seat, `#N` the member. `--seat 1` draws the second's screen.
- `cargo test --test players` and `--test rollback`: the seats, the bots, the bank and the save, and eight clients over a link in memory that is late and loses packets, against `sim`.
- `cargo run --release -q -p tools --example evening`: ten made-up players through a hub on this machine, half a minute, pictures in `out/evening`. First `spacetime start --listen-addr 127.0.0.1:3000`, and in the engine `cargo ship hub --server http://127.0.0.1:3000`.

## The hosted database

`clanker-friendshipping` on Maincloud was the old world, which `v0.2` and earlier played online. The owner, the only player who ever joined it, deleted it on 2026-12-22.
