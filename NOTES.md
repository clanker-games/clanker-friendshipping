<!-- What changed in each release, in players' words, the newest first (A139
of the engine). The release carries this file, and the launcher and the games
page show it beside the game. Players never see Next.

A change a player would notice adds its line under Next in the commit that
makes it: one line each, the game's words and not the code's, and no "we".
Before a release is tagged, `cargo ship notes v0.3` makes Next the notes of
v0.3, dated today, and commits nothing. -->

# Next

## Gameplay

- A load that waits pays more: after a minute at its pickup its pay starts to rise, up to twice as much.

## Interface

- Enter opens the delivery board: every load with its pay, its distance and about how long it takes, or, with a load on, the drop-offs that take it. Pick one with Up, Down and Enter or with its number, and the GPS goes there. It takes the place of stepping through the sites with Enter.

## Fixes

# v0.3 · 2026-12-22

## Gameplay

- Shared worlds: make a world, invite up to fifteen friends, and drive one city together, eight at a time, on the desktop or in the browser. It is kept for the next time any of you play.
- While you are away and a friend is playing, a bot drives your truck and earns half pay for you.
- A shared bank: press 7 to pay in $100.
- Playing alone is saved now.
- Trucks are faster: the small truck reaches 350, pulls hard up to nine tenths of that and then creeps up to it. Reverse goes up to half as fast as forward.
- Roads are a quarter wider and sidewalks nearly half as wide again, so the city is larger too.
- Hold a turn on the gas at speed and the truck starts to drift; hold it longer and it spins out. An ordinary corner is too short for either.
- A turn costs much less speed, and more the longer you hold it.

## Interface

- In a shared world every truck has its number over it, and the map shows everyone.

## Fixes

- Traffic jams no longer last: when cars at a crossing all wait for each other, one of them leaves.
- The auto-steer no longer stands behind a jam for good, and clips fewer corners.

# v0.2 · 2026-12-13

## Gameplay

- A build for Macs with Apple silicon, in the launcher and on the release page.
- The online world rests while nobody is on the server: the bots, and the money they earn for players who are away, wait for someone to join.

## Fixes

- Cars no longer pile onto each other round the truck at a crossing.

# v0.1 · 2026-12-03

## Gameplay

- The first release: drive a truck through a city, pick up loads and deliver them for pay.
- Cars drive their own trips on the right-hand side of the road.
- The auto-steer drives the GPS's route for you; any driving key takes the wheel back.
- A semi with a trailer, besides the small truck.
- Online play: sign in with your Clanker account and drive the same city as other players.

## Interface

- A minimap, a GPS line along the road, and four palettes on the keys 1 to 4.
