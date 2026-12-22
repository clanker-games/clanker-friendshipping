"""Writes assets/city.map, the city of FriendShipping IO.

    python scripts/make_city.py [--seed N] [--size CELLS]

The city is 7 by 7 districts, `PLAN`, with avenues between them and a road
round the edge:

- downtown, in the middle: small blocks of buildings, with a central park;
- midtown, round it: the same streets with more parks and parking lots;
- suburbs, in the corners: planned neighborhoods of long blocks of houses with
  lawns, driveways and gardens, a park in the middle, and six ways in;
- industry, at the middle of each side: wide roads, large warehouses, lots and
  stacks of containers.

Four pickups (DF) are in industry and two downtown; the six drop-offs (RF) are
the shops of six neighborhoods, each at least three districts from any pickup.
The same seed writes the same file, so the file is never edited by hand: change
this script and run it again.

The game draws each cell 80 pixels a side (`city::CELL`). The file's `cell 2 2`
is only the size `cargo sim assets` draws the map on its sheet. A cell of road
at the north-west corner of each district is marked with the district's kind.
"""

import argparse
import os
import random

ROAD = "."
START = "S"
GROUND = ","
PARK = '"'
TREE = "t"
WATER = "~"
LOT = "="
FAMILIES = "abcd"  # terracotta, sand, teal, lilac
WAREHOUSE = "W"
PICKUP = "p"
DROPOFF = "r"
LAWN = "v"
GARDEN = "T"
HOUSE = "h"
DRIVE = "k"
CONTAINER = "x"

# Each character: its kind, whether it is solid, and its color on the sheet.
KINDS = [
    (ROAD, "road", False, "r"),
    (GROUND, "ground", False, "g"),
    (PARK, "park", False, "p"),
    (TREE, "tree", False, "t"),
    (WATER, "water", True, "w"),
    (LOT, "lot", False, "l"),
    ("a", "terracotta", True, "1"),
    ("b", "sand", True, "2"),
    ("c", "teal", True, "3"),
    ("d", "lilac", True, "4"),
    (WAREHOUSE, "warehouse", True, "5"),
    (PICKUP, "pickup", False, "6"),
    (DROPOFF, "dropoff", False, "7"),
    (LAWN, "lawn", False, "n"),
    (GARDEN, "lawn_tree", False, "t"),
    (HOUSE, "house", True, "u"),
    (DRIVE, "drive", False, "v"),
    (CONTAINER, "container", True, "x"),
]

# The districts, north at the top: D downtown, M midtown, U suburb, I industry.
# The letters are the marks of the map too, each on a cell of road.
PLAN = [
    "UUUIIUU",
    "UUMMMUU",
    "IMDDDMU",
    "IMDDDMI",
    "UMDDDMI",
    "UUMMMUU",
    "UUIIUUU",
]
DISTRICTS = {"D": "downtown", "M": "midtown", "U": "suburb", "I": "industry"}
# Every key that is a cell of road.
ROADS = {ROAD, START, *DISTRICTS}
# The districts with a pickup and with a drop-off, as column and row.
PICKUPS = [(3, 0), (0, 3), (6, 3), (3, 6), (3, 2), (3, 4)]
DROPOFFS = [(0, 0), (6, 0), (0, 6), (6, 6), (5, 1), (1, 5)]
CENTER = (3, 3)
# How far an avenue may be from an even spacing, in cells.
UNEVEN = 3

# A city's blocks are 4 to 7 cells wide and 3 to 5 tall, an industrial one 9 to
# 13 by 7 to 11. A street is one cell, 80 pixels; an avenue, and a road of
# industry, two.
BLOCK_X = (4, 7)
BLOCK_Y = (3, 5)
WORKS_X = (9, 13)
WORKS_Y = (7, 11)
JOINED = 0.07
COURTYARD = 0.1
TREES = 0.4
# The shares of a district's blocks that are parks, and half parking lot.
PARKS = {"D": 0.05, "M": 0.12}
LOTS = {"D": 0.04, "M": 0.1}


def split(rng, start, length, low, high, road):
    """The blocks along `length` cells from `start`, as (start, width), each
    `low` to `high` wide, with `road` cells between each pair."""
    counts = [n for n in range(1, length) if n * low <= length - (n - 1) * road <= n * high]
    count = rng.choice(counts)
    widths = [low] * count
    for _ in range(length - (count - 1) * road - count * low):
        at = rng.choice([k for k in range(count) if widths[k] < high])
        widths[at] += 1
    return [(start + sum(widths[:k]) + k * road, width) for k, width in enumerate(widths)]


def districts(rng, size):
    """The districts along one side, as (start, width): an edge road of one cell
    outside them, and avenues of two between."""
    count = len(PLAN)
    whole = size - 2 - 2 * (count - 1)
    edges = [whole * k // count for k in range(count + 1)]
    for k in range(1, count):
        edges[k] += rng.randint(-UNEVEN, UNEVEN)
    return [(1 + edges[k] + 2 * k, edges[k + 1] - edges[k]) for k in range(count)]


def pieces(rng, x, y, w, h):
    """A block of buildings cut into rectangles of 2 or 3 cells a side, or
    fewer where the block itself is narrower."""
    if w <= 3 and h <= 3:
        return [(x, y, w, h)]
    across = w > 3 and (h <= 3 or w >= h)
    side = w if across else h
    cut = rng.randint(2, side - 2)
    if across:
        return pieces(rng, x, y, cut, h) + pieces(rng, x + cut, y, w - cut, h)
    return pieces(rng, x, y, w, cut) + pieces(rng, x, y + cut, w, h - cut)


class City:
    def __init__(self, size):
        self.size = size
        self.grid = [[ROAD] * size for _ in range(size)]

    def fill(self, x, y, w, h, key):
        for row in range(y, y + h):
            for col in range(x, x + w):
                self.grid[row][col] = key

    def around(self, x, y, w, h):
        """The keys of the cells beside a rectangle, on its four sides."""
        keys = set()
        for col in range(x, x + w):
            for row in (y - 1, y + h):
                if 0 <= row < self.size:
                    keys.add(self.grid[row][col])
        for row in range(y, y + h):
            for col in (x - 1, x + w):
                if 0 <= col < self.size:
                    keys.add(self.grid[row][col])
        return keys


def buildings(rng, city, x, y, w, h):
    """Fills a block with buildings, no two of one family side by side, and a
    courtyard here and there."""
    for px, py, pw, ph in pieces(rng, x, y, w, h):
        city.fill(px, py, pw, ph, GROUND)
        if rng.random() < COURTYARD:
            continue
        free = [key for key in FAMILIES if key not in city.around(px, py, pw, ph)]
        if free:
            city.fill(px, py, pw, ph, rng.choice(free))


def park(rng, city, x, y, w, h):
    city.fill(x, y, w, h, PARK)
    if w >= 5 and h >= 4:
        pw, ph = max(2, min(4, w - 4), w - 8), max(1, min(2, h - 3), h - 8)
        px = x + rng.randint(1, w - pw - 1)
        py = y + rng.randint(1, h - ph - 1)
        city.fill(px, py, pw, ph, WATER)
    for row in range(y, y + h):
        for col in range(x, x + w):
            if city.grid[row][col] == PARK and rng.random() < TREES:
                city.grid[row][col] = TREE


def lot(rng, city, x, y, w, h):
    """A parking lot on one side of the block, buildings on the other."""
    if w >= h:
        cut = rng.randint(2, w - 2)
        city.fill(x, y, cut, h, LOT)
        buildings(rng, city, x + cut, y, w - cut, h)
    else:
        cut = rng.randint(2, h - 2)
        city.fill(x, y, w, cut, LOT)
        buildings(rng, city, x, y + cut, w, h - cut)


class Turned:
    """A part of the city filled as `wide` by `tall` cells, with its columns the
    map's rows if it is turned."""

    def __init__(self, city, x, y, w, h, turned):
        self.city, self.x, self.y, self.turned = city, x, y, turned
        self.wide, self.tall = (h, w) if turned else (w, h)

    def rect(self, u, v, w, h):
        if self.turned:
            return self.x + v, self.y + u, h, w
        return self.x + u, self.y + v, w, h

    def fill(self, u, v, w, h, key):
        self.city.fill(*self.rect(u, v, w, h), key)


def houses(rng, part, u, v, length, depth, fronts):
    """A block of houses, `length` cells along the street by `depth`: a row of
    lots on each side in `fronts`, "n" or "s", each a house of one or two cells
    behind a front lawn with a driveway beside it, and gardens behind. The ends
    are lawn. A side with no lots has a hedge of trees."""
    for dv in range(depth):
        row_is_front = (dv == 0 and "n" in fronts) or (dv == depth - 1 and "s" in fronts)
        chance = 0.1 if row_is_front else 0.4
        for du in range(length):
            part.fill(u + du, v + dv, 1, 1, GARDEN if rng.random() < chance else LAWN)
    for front in fronts:
        house_row = v + 1 if front == "n" else v + depth - 2
        drive_row = v if front == "n" else v + depth - 2
        at, end = u + 1, u + length - 1
        while end - at >= 2:
            lot = 3 if end - at >= 3 and rng.random() < 0.5 else 2
            part.fill(at, house_row, lot - 1, 1, HOUSE)
            part.fill(at + lot - 1, drive_row, 1, 2, DRIVE)
            at += lot


def suburb(rng, city, x, y, w, h, shops):
    """A planned neighborhood: a collector street inside each side, long streets
    between them, and houses on every one. The outer blocks back on to the
    avenues, so there are six ways in: the ends of the collectors and one street
    through the middle of each side. In the middle is a park, or the shops of a
    drop-off."""
    part = Turned(city, x, y, w, h, rng.random() < 0.5)
    wide, tall = part.wide, part.tall
    side = 5
    # The two sides, each cut in two by the way in.
    for left in (True, False):
        gate = tall // 2 + rng.randint(-5, 5)
        for v, length in ((0, gate), (gate + 1, tall - gate - 1)):
            turned = Turned(city, *part.rect(0 if left else wide - side, v, side, length), not part.turned)
            houses(rng, turned, 0, 0, length, side, "s" if left else "n")
    inner, long = side + 1, wide - 2 * (side + 1)
    # The rows of blocks from north to south: the first and the last one row
    # of lots deep, and between them rows of two.
    edge = 4
    houses(rng, part, inner, 0, long, edge, "s")
    houses(rng, part, inner, tall - edge, long, edge, "n")
    room = tall - 2 * edge - 2
    count = max(3, round((room + 1) / 7))
    cells = room - (count - 1)
    v = edge + 1
    for row in range(count):
        depth = cells * (row + 1) // count - cells * row // count
        if row == count // 2:
            middle = 10
            first = (long - middle - 2) // 2
            houses(rng, part, inner, v, first, depth, "ns")
            houses(rng, part, inner + first + middle + 2, v, long - first - middle - 2, depth, "ns")
            block = part.rect(inner + first + 1, v, middle, depth)
            if shops:
                site(rng, city, *block, DROPOFF, LOT)
            else:
                park(rng, city, *block)
        elif rng.random() < 0.6:
            first = rng.randint(long // 3, long - long // 3 - 1)
            houses(rng, part, inner, v, first, depth, "ns")
            houses(rng, part, inner + first + 1, v, long - first - 1, depth, "ns")
        else:
            houses(rng, part, inner, v, long, depth, "ns")
        v += depth + 1


def containers(rng, city, x, y, w, h):
    """Rows of containers, a row of cells between them."""
    city.fill(x, y, w, h, GROUND)
    for row in range(y, y + h, 2):
        at = x
        while x + w - at >= 2:
            width = min(rng.randint(2, 4), x + w - at)
            city.fill(at, row, width, 1, CONTAINER)
            at += width + 1


def works(rng, city, x, y, w, h):
    """An industrial block: a lot along the north or south side, and large
    warehouses and stacks of containers along the rest, a lane between them."""
    north = rng.random() < 0.5
    city.fill(x, y, w, h, GROUND)
    city.fill(x, y if north else y + h - 2, w, 2, LOT)
    top, tall = (y + 3 if north else y), h - 3
    at = x
    while x + w - at >= 4:
        width = rng.randint(4, 6)
        if x + w - at - width < 5:
            width = min(x + w - at, 7)
        if rng.random() < 0.35:
            containers(rng, city, at, top, width, tall)
        else:
            city.fill(at, top, width, tall, WAREHOUSE)
        at += width + 1


def site(rng, city, x, y, w, h, yard_key, beside):
    """A warehouse with a yard of two cells along one side, open to the road. In
    a block longer than 8 cells it has one end, and `beside` the rest."""
    sides = "nswe"
    if w > 8:
        sides = "nsw"
        city.fill(x + 7, y, w - 7, h, GROUND)
        if beside == LOT:
            city.fill(x + 7, y, w - 7, h, LOT)
        else:
            containers(rng, city, x + 8, y, w - 8, h)
        w = 7
    elif h > 8:
        city.fill(x, y + 7, w, h - 7, beside if beside == LOT else GROUND)
        h = 7
        sides = "nwe"
    # Along a long side, if one of those is open to the road.
    side = rng.choice([side for side in sides if side in ("ns" if w >= h else "we")])
    if side == "n":
        city.fill(x, y, w, 2, yard_key)
        city.fill(x, y + 2, w, h - 2, WAREHOUSE)
    elif side == "s":
        city.fill(x, y + h - 2, w, 2, yard_key)
        city.fill(x, y, w, h - 2, WAREHOUSE)
    elif side == "w":
        city.fill(x, y, 2, h, yard_key)
        city.fill(x + 2, y, w - 2, h, WAREHOUSE)
    else:
        city.fill(x + w - 2, y, 2, h, yard_key)
        city.fill(x, y, w - 2, h, WAREHOUSE)


def nearest(blocks, x, y, w, h):
    """The block whose middle is nearest that of a rectangle."""
    return min(blocks, key=lambda b: (b[0] + b[2] / 2 - x - w / 2) ** 2 + (b[1] + b[3] / 2 - y - h / 2) ** 2)


def runs(lines, low, high, road):
    """Of each of `lines`, its runs of three or more cells from `low` to `high`
    for which `road(line, at)`."""
    found = []
    for line in lines:
        found.append([])
        at = low
        while at < high:
            start = at
            while at < high and road(line, at):
                at += 1
            if at - start >= 3:
                found[-1].append((start, at))
            at += 1
    return found


def even(city, x, y, w, h):
    """Whether every road two cells wide in and round a rectangle is as long on
    one side as on the other: a street that goes on from one half of a wide road
    would make it two narrow ones."""
    far = 6
    low_x, high_x = max(0, x - far), min(city.size, x + w + far)
    low_y, high_y = max(0, y - far), min(city.size, y + h + far)

    def road(col, row):
        return city.grid[row][col] in ROADS

    for lines in (
        runs(range(y - 1, y + h + 1), low_x, high_x, lambda row, col: road(col, row)),
        runs(range(x - 1, x + w + 1), low_y, high_y, road),
    ):
        for one, other in zip(lines, lines[1:]):
            for a, b in one:
                for c, d in other:
                    if (a, b) != (c, d) and min(b, d) - max(a, c) >= 3:
                        return False
    return True


def industry(rng, city, x, y, w, h, pickup):
    """Wide roads between large blocks. The columns are cut anew for each row, so
    a road north ends at a road across: the trucks take the avenues."""
    for _ in range(20000):
        blocks = [
            (bx, by, bw, bh)
            for by, bh in split(rng, y, h, *WORKS_Y, 2)
            for bx, bw in split(rng, x, w, *WORKS_X, 2)
        ]
        city.fill(x, y, w, h, ROAD)
        for block in blocks:
            city.fill(*block, GROUND)
        if even(city, x, y, w, h):
            break
    else:
        raise SystemExit(f"no roads fit the industry at {x},{y}")
    yard = nearest(blocks, x, y, w, h) if pickup else None
    for block in blocks:
        if block == yard:
            site(rng, city, *block, PICKUP, CONTAINER)
        else:
            works(rng, city, *block)


def streets(rng, city, kind, columns, rows, pickup, center):
    """A district of the city's small blocks. A few pairs across a street join
    into one block; the middle one's four in the middle are the central park."""
    blocks = {(i, j): (x, y, w, h) for j, (y, h) in enumerate(rows) for i, (x, w) in enumerate(columns)}
    joined = []
    if center:
        i, j = len(columns) // 2 - 1, len(rows) // 2 - 1
        x, y, _, _ = blocks[(i, j)]
        ex, ey, ew, eh = blocks[(i + 1, j + 1)]
        for key in ((i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)):
            del blocks[key]
        park(rng, city, x, y, ex + ew - x, ey + eh - y)
    for key in sorted(blocks):
        if key not in blocks or rng.random() >= JOINED:
            continue
        i, j = key
        x, y, w, h = blocks[key]
        east, south = (i + 1, j), (i, j + 1)
        if rng.random() < 0.5 and east in blocks and east not in joined:
            ex, _, ew, _ = blocks.pop(east)
            blocks[key] = (x, y, ex + ew - x, h)
            joined.append(key)
        elif south in blocks and south not in joined:
            _, sy, _, sh = blocks.pop(south)
            blocks[key] = (x, y, w, sy + sh - y)
            joined.append(key)
    yard = None
    if pickup:
        (x, w), (y, h) = (columns[0][0], columns[-1][0] + columns[-1][1] - columns[0][0]), (rows[0][0], rows[-1][0] + rows[-1][1] - rows[0][0])
        large = [blocks[key] for key in sorted(blocks) if key not in joined and blocks[key][2] >= 5 and blocks[key][3] >= 4]
        yard = nearest(large, x, y, w, h)
    for key in sorted(blocks):
        block = blocks[key]
        roll = rng.random()
        if block == yard:
            site(rng, city, *block, PICKUP, LOT)
        elif key in joined and roll < 0.5 or roll < PARKS[kind]:
            park(rng, city, *block)
        elif roll < PARKS[kind] + LOTS[kind]:
            lot(rng, city, *block)
        else:
            buildings(rng, city, *block)


def make(seed, size):
    rng = random.Random(seed)
    city = City(size)
    across, down = districts(rng, size), districts(rng, size)
    # The city's streets go on from one district to the next.
    columns = [split(rng, x, w, *BLOCK_X, 1) for x, w in across]
    rows = [split(rng, y, h, *BLOCK_Y, 1) for y, h in down]
    places = [(j, i) for j in range(len(PLAN)) for i in range(len(PLAN))]
    # Industry last, since its wide roads fit what is across the avenues; until
    # then it is ground.
    for industrial in (False, True):
        for j, i in places:
            (x, w), (y, h), kind = across[i], down[j], PLAN[j][i]
            if kind == "I":
                if industrial:
                    industry(rng, city, x, y, w, h, (i, j) in PICKUPS)
                else:
                    city.fill(x, y, w, h, GROUND)
            elif industrial:
                continue
            elif kind == "U":
                suburb(rng, city, x, y, w, h, (i, j) in DROPOFFS)
            else:
                streets(rng, city, kind, columns[i], rows[j], (i, j) in PICKUPS, (i, j) == CENTER)
    for j, i in places:
        x, y = across[i][0] - 1, down[j][0] - 1
        assert city.grid[y][x] == ROAD
        city.grid[y][x] = PLAN[j][i]

    # The start: on the street nearest the middle, between two crossings,
    # facing east.
    center = size / 2
    i, j = CENTER
    edges = sorted((y + h for y, h in rows[j][:-1]), key=lambda edge: abs(edge - center))
    middles = sorted((x + w // 2 for x, w in columns[i]), key=lambda col: abs(col - center))
    y, x = next((y, x) for y in edges for x in middles if city.grid[y][x] == ROAD)
    city.grid[y][x] = START
    return city, len(PICKUPS) + len(DROPOFFS)


def text(city, seed):
    lines = [
        f"# city.map, written by scripts/make_city.py --seed {seed} --size {city.size}.",
        "# Do not edit it by hand: change the script and run it again.",
        "# The game draws each cell 80 pixels a side (city::CELL); `cell 2 2` is",
        "# only how large `cargo sim assets` draws the map on its sheet.",
        "",
    ]
    for _, name, solid, _ in KINDS:
        lines.append(f"kind {name}" + (" solid" if solid else ""))
    lines.append("")
    for _, name, _, color in KINDS:
        lines.append(f"ground {name} {color} flat edge 0 1")
    lines += ["", "map city", "cell 2 2"]
    for key, name, _, _ in KINDS:
        lines.append(f"legend {key} = {name}")
    lines.append(f"legend {START} = road + start")
    for key, name in DISTRICTS.items():
        lines.append(f"legend {key} = road + {name}")
    lines += ["".join(row) for row in city.grid]
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--size", type=int, default=300)
    args = parser.parse_args()
    city, sites = make(args.seed, args.size)
    path = os.path.join(os.path.dirname(__file__), "..", "assets", "city.map")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as file:
        file.write(text(city, args.seed))
    counts = {}
    for row in city.grid:
        for key in row:
            counts[key] = counts.get(key, 0) + 1
    names = {key: name for key, name, _, _ in KINDS}
    names[START] = "start"
    names.update(DISTRICTS)
    summary = ", ".join(f"{names[key]} {counts[key]}" for key in sorted(counts, key=lambda k: -counts[k]))
    print(f"assets/city.map: {args.size}x{args.size} cells, {sites} sites; {summary}")


if __name__ == "__main__":
    main()
