# FriendShipping IO in a shared world

**Proposed** 2026-12-22, from the owner's words in chat: "could you have friendshipping be updated a lot? i think we should use the new worlds setup for it as opposed to the spacetimedb module if that makes sense". Nothing here is built.

It does make sense. The game becomes a rollback match of up to eight friends in a shared world of the engine (A191, "A world kept between sessions" in the engine's guide): whoever is on plays it machine to machine, and the hub keeps the save between sessions. The game's own server module, `server/`, and its client, `online/`, go.

## Why

- **The released game cannot play online today.** The world on the server is played by `cargo online` alone, from this folder. A shared world is in the shipped player on the desktop and in a browser, with its front, its invites and `Worlds` in the launcher and on the games page, and the game writes none of it.
- **Nothing is lost when everyone is off.** The hosted world has stood still while nobody is on since 2026-12-03, for its cost. A shared world does the same.
- **Trucks are in one world.** Each client has cars of its own today, and another's truck is a guess led on from its last pose. In a match every player sees the same cars and the same trucks.
- **One set of rules.** Loads, pay and bots are written twice, in the game and in 1,027 lines of module. Then once.
- **No bill of its own.** The hub has a few calls a session.

## What it does not give

- One world for everyone: a world is of the friends asked into it, 16 at most, 8 in at once. The design has 10 to 15 friends.
- A world that earns while all are off. No server steps it.
- A check on cheating: the save is what a member's machine sends. It is for friends.

## What it costs, measured 2026-12-22

A release build on the owner's desktop, the auto-steer driving, the least of three equal runs of 3,000 steps:

| Cars | A step, mean | The slowest step | The slowest 12 steps in a row |
|---|---|---|---|
| 40, as now | 0.05 ms | 0.09 ms | 0.74 ms |
| 160, eight players' worth | 0.28 ms | 0.35 ms | 3.80 ms |

- Twelve steps are the most a client makes again in one frame, of 16.7 ms. 320 cars took about 1.4 ms a step in a rougher run, too much, so 160 is the cap.
- A copy of the `World`, one a step, took 0.1 to 0.3 ms, much of it the city's: its buildings, trees and distance fields, which never change. Shared between copies it is nearly nothing.
- The state is 322 KB as JSON with 160 cars. The save leaves the cars and the city out.
- Not measured: a browser, which is slower, and eight trucks at once. Step 3 measures both before anything is built on them.

## Decisions

1. **Eight seats, sixteen members**, `PLAYERS = 8`, `SHARED_WORLDS = 3`, `Netcode::Rollback`, `Joining::Friends`. `NAME` stays `friendshipping`.
2. **By member, kept:** the truck and where it stands, its vehicle and cab, its cargo, money, what it earned, its deliveries, its distance, what it gave the bank, the GPS's target and the palette. **By seat, not kept:** the camera, the last input, the skid marks.
3. **Shared, kept:** the docks and their loads, the bank.
4. **Not kept:** the traffic. It fills in again as a world opens.
5. **An away member's truck is driven by a bot** while anyone is in, for half of a player's pay, as on the server today: along the route's lane at `bot_speed`, which is cheap, and not by the auto-steer. A member who comes back has the truck where the bot has it.
6. **No nameless bots.** The server's 20 trucks made its city look lived in; the traffic does that. A world begins with its owner's truck.
7. **Traffic is one list for the whole city**, 20 cars a player in, 160 at most, each near some player's truck, and it stops for every truck.
8. **Trucks pass through each other**, as online today. Whether they bump is an open question of docs/design.md, and stays one.
9. **`Play alone` stays**, the same `World` with one truck, and is saved, which it is not now.
10. **Worlds begin new.** Only the owner ever joined the hosted world, and a bot drove most of what that truck earned.
11. **`server/` and `online/` are taken out** when the shared world plays as well as they do, step 6. Git keeps them. `clanker-friendshipping` on Maincloud is deleted only on the owner's word.

## Steps

Each ends with `cargo test`, `cargo lint` and a commit.

1. **The engine's newest commit**, pinned, from 6b61a3b. The game plays as before.
2. **The city shared between copies**, so a copy of the `World` costs next to nothing. The same hashes before and after.
3. **A list of trucks.** `step_players`, `draw_seat`, `sound_seat`; everything by member or by seat as decision 2 says; one traffic round every truck. Alone it is the game it was. Checks: fuzz with members who change seats, and the cost of eight trucks and 160 cars, native and in wasm.
4. **Bots for members who are away**, and the driver multiplier. Checks: a bot delivers for half, and hands the truck over where it is.
5. **The save**, `Play alone`'s too, and the summary a world shows, `214 deliveries, $18,400`.
6. **The shared world.** The constants, the `direct` feature, names over trucks, the players and the bank in the HUD, and a way to pay into the bank, which only the server's reducer had. `server/`, `online/` and `src/online.rs` go, and docs/online.md is written again. Checks: eight clients over the engine's link in memory against `sim`, and an evening of made-up players on a local hub, as Mural's.
7. **Release v0.3**, on the owner's word, with its notes, and its page in the browser tried.

After it, as pieces of their own, what docs/design.md has next and a kept world gives a use: the neglect bonus and the delivery board, the stats boards, cosmetics to buy, and the bank unlocking a city.

## Results

None yet.
