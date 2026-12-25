//! The menu Esc opens (the engine's A201), as the owner picked it on
//! 2026-12-24: the delivery slip, cream with a clay header and a dashed line
//! between two rows, and the shift so far beside it. The map and the stats are
//! pages of it, read while the game is paused.

use engine::prelude::*;

use crate::World;
use crate::stats::{Ranking, miles, short};

const CREAM: Color = Color::hex(0xf7f0e4);
const CLAY: Color = Color::hex(0xdd6e54);
const ON_CLAY: Color = Color::hex(0x2b130c);
const WRITTEN: Color = Color::hex(0x4b4558);
const DARK: Color = Color::hex(0x2b2637);
const DASHES: Color = Color::hex(0xd9cbb2);
const MARKED: Color = Color::hex(0xecdcc0);
const DOT: Color = Color::hex(0xc4492e);
const NOTE: Color = Color::hex(0xa2351d);
const SLATE: Color = Color::hex(0x3b3747);
const SOFT: Color = Color::hex(0xbdb6c6);

/// The slip's left, top and width, the height of its header, and its corners.
const SLIP: (f32, f32, f32) = (412.0, 92.0, 440.0);
const HEADER: f32 = 82.0;
const CORNER: f32 = 8.0;
const MARGIN: f32 = 32.0;
/// Under the last row: the note, with room above and below it.
const UNDER: f32 = 62.0;

const TITLE: f32 = 34.0;
const WORDS: f32 = 26.0;
const SMALL: f32 = 20.0;

/// The panel of the shift, and the size of its lines.
pub const SHIFT: Rect = Rect::new(880.0, 252.0, 380.0, 255.0);
const INSIDE: f32 = 28.0;
const FACTS: f32 = 23.0;

/// The slip's colors, for the engine's own panels, and where its rows are.
pub const LOOK: MenuLook = MenuLook {
    font: MenuFont::Smooth,
    back: 0xf7f0e4,
    row: 0xf0e6d4,
    chosen: 0xe6d2b0,
    edge: 0xdd6e54,
    ink: 0x2b2637,
    dim: 0x5c5569,
    warn: 0xa2351d,
    rows: Some(MenuRows { at: (412.0, 188.0), wide: 440.0, pitch: 60.0, gap: 0.0, foot: 640.0 }),
};

pub const PAGES: &[MenuPage] = &[MenuPage::new("map", "Map"), MenuPage::new("stats", "Stats")];

/// The largest size up to `size` at which `words`, bold, are no wider than `room`.
fn fitted(words: &str, size: f32, room: f32) -> f32 {
    size * (room / bold_width(words, size).max(1.0)).min(1.0)
}

/// What the panel says of the shift of player `at`: a name and what it is at.
pub fn shift_lines(world: &World, at: usize) -> [(&'static str, String); 4] {
    let player = &world.players[at];
    let next = player.target.map_or("Not set".to_string(), |site| site.label());
    [
        ("Money", format!("${}", short(player.haul.money))),
        ("Next stop", next),
        ("Loads", player.own_loads().to_string()),
        ("Miles", miles(player.own_distance())),
    ]
}

pub fn draw(world: &World, seat: usize, menu: &MenuView, d: &mut DrawList) {
    let (x, y, w) = SLIP;
    let foot = menu.rows.last().map_or(y + HEADER, |row| row.at[1] + row.at[3]);
    // The cream starts under the header, so none shows round its corners.
    let cream = y + HEADER - CORNER * 2.0;
    d.round_rect(Rect::new(x, cream, w, foot + UNDER - cream), CORNER, CREAM);
    d.round_rect(Rect::new(x, y, w, HEADER), CORNER, CLAY);
    d.rect(Rect::new(x, y + CORNER, w, HEADER - CORNER), CLAY);
    let size = fitted(&menu.title, TITLE, w - MARGIN * 2.0);
    d.bold_words(vec2(x + MARGIN, y + (HEADER - size) / 2.0), &menu.title, size, ON_CLAY);

    for (index, row) in menu.rows.iter().enumerate() {
        let [left, top, wide, high] = row.at;
        if row.chosen {
            d.rect(Rect::new(left, top, wide, high), MARKED);
            d.ellipse(vec2(left + 16.5, top + high / 2.0), 4.5, 4.5, DOT);
        }
        if index > 0 {
            for dash in 0..(wide / 12.0) as u32 {
                d.rect(Rect::new(left + 7.0 + dash as f32 * 12.0, top, 6.0, 2.0), DASHES);
            }
        }
        let ink = if row.chosen { DARK } else { WRITTEN };
        let line = top + (high - WORDS) / 2.0;
        d.words(vec2(left + MARGIN, line), &row.words, WORDS, ink);
        if let Some(value) = &row.value {
            let value = format!("< {value} >");
            let from = left + wide - MARGIN - words_width(&value, WORDS);
            d.words(vec2(from, line), &value, WORDS, ink);
        }
    }
    if let Some((note, _)) = &menu.note {
        d.words(vec2(x + MARGIN, foot + 14.0), note, SMALL, NOTE);
    }

    let Some(at) = world.seats.get(seat).map(|own| own.player().unwrap_or(seat)) else {
        return;
    };
    d.round_rect(SHIFT, 20.0, SLATE);
    let (left, right) = (SHIFT.x + INSIDE, SHIFT.right() - INSIDE);
    d.words(vec2(left, SHIFT.y + INSIDE), "This shift", WORDS, CREAM);
    for (line, (name, value)) in shift_lines(world, at).into_iter().enumerate() {
        let y = SHIFT.y + INSIDE + WORDS + 25.0 + line as f32 * 40.75;
        d.words(vec2(left, y), name, FACTS, SOFT);
        d.words(vec2(right - words_width(&value, FACTS), y), &value, FACTS, CREAM);
    }
}

/// Opens the map, or the stats, on this copy of the world, alone on the screen
/// of `seat`.
pub fn open(world: &mut World, seat: usize, page: &str) {
    let Some(own) = world.seats.get_mut(seat) else { return };
    (own.board, own.garage, own.bank) = (None, None, None);
    own.map = page == "map";
    own.stats = (page == "stats").then_some(Ranking::Earned);
}

/// A step of the page: the key that opens a screen in the game closes it here,
/// and in a world of several, left, right and 0 turn what the stats rank by.
pub fn step(world: &mut World, seat: usize, page: &str, pressed: &Input) -> PageStep {
    if page == "map" {
        return if pressed.digit(8) { PageStep::Close } else { PageStep::Stay };
    }
    let shared = world.is_shared();
    let Some(own) = world.seats.get_mut(seat) else { return PageStep::Close };
    if pressed.digit(0) {
        own.stats = own.stats.filter(|_| shared).and_then(Ranking::next);
    } else if shared && (pressed.left || pressed.right || pressed.a) {
        let next = |by: Ranking| by.next().unwrap_or(Ranking::Earned);
        // The one before is two on, of the three.
        own.stats = own.stats.map(|by| if pressed.left { next(next(by)) } else { next(by) });
    }
    if own.stats.is_some() { PageStep::Stay } else { PageStep::Close }
}
