//! The delivery board, build step 7: what a player may drive to next, a row
//! each, with its pay, its way in cells and a time for it. With the truck
//! empty the rows are the pickups and the loads that wait there; with a load
//! on, the drop-offs that take it.
//!
//! `start` opens it over the bottom of the screen, with the GPS's target
//! marked. Up and Down move the mark, and `start` again, or a row's digit
//! key, sends the GPS there and closes it. The game goes on meanwhile: Left,
//! Right and the handbrake still drive the truck, and an auto-steer keeps the
//! wheel. The board is of the session, by seat, as [`Seat::board`].
//!
//! [`Seat::board`]: crate::players::Seat::board

use engine::prelude::*;

use crate::city::{CELL, SiteId};
use crate::goods::{self, Load};
use crate::look::Look;
use crate::view::{HUD_MARGIN, HUD_SCALE};
use crate::{Event, World};

/// The height of a row, the room round the rows, and the width of a glyph.
const ROW: f32 = 28.0;
const ROOM: f32 = 16.0;
const GLYPH: f32 = 8.0 * HUD_SCALE as f32;

/// The columns, in glyphs from the left: the pickups' and the drop-offs'.
const PICKUP_COLUMNS: [(usize, &str); 6] = [(2, "FROM"), (10, "TO"), (18, "PAY"), (30, "BONUS"), (37, "CELLS"), (46, "TIME")];
const DROPOFF_COLUMNS: [(usize, &str); 4] = [(2, "TO"), (10, "PAY"), (18, "CELLS"), (26, "TIME")];
/// Where the crate is, and how wide the two tables are.
const CRATE_COLUMN: f32 = 7.75;
const PICKUP_WIDTH: usize = 57;
const DROPOFF_WIDTH: usize = 33;

/// A row of the board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    /// Where the GPS goes if it is picked.
    pub site: SiteId,
    /// The load that waits there, or the one on the truck. A pickup with none
    /// has a new one in `restock` steps.
    pub load: Option<Load>,
    pub restock: u32,
    /// The least and the most it pays, by the drop-off chosen.
    pub pay: Option<(u32, u32)>,
    /// The least and the most cells of road from the truck to the load's
    /// delivery, by way of its pickup if it still waits there.
    pub cells: Option<(u32, u32)>,
}

impl World {
    /// The sites on the board of player `at`, in the order of its rows: every
    /// pickup, or with a load on the truck the drop-offs that take it.
    pub fn board_sites(&self, at: usize) -> Vec<SiteId> {
        match self.players[at].haul.cargo {
            Some(load) => goods::dropoffs(&self.city).into_iter().filter(|&site| load.goes_to(site)).collect(),
            None => self.goods.docks.iter().map(|dock| dock.site).collect(),
        }
    }

    /// The board of player `at`.
    pub fn board_rows(&self, at: usize) -> Vec<Row> {
        let player = &self.players[at];
        let truck = &player.truck;
        let tuning = &self.tuning.loads;
        let dropoffs = goods::dropoffs(&self.city);
        (self.board_sites(at).into_iter())
            .map(|site| {
                let away = self.city.route(truck.pos, truck.forward(), site).map(|route| route.length());
                if let Some(load) = player.haul.cargo {
                    return Row {
                        site,
                        load: Some(load),
                        restock: 0,
                        pay: goods::pay(&self.city, &load, site, tuning).map(|pay| (pay, pay)),
                        cells: away.map(|cells| (cells, cells)),
                    };
                }
                let dock = self.goods.dock(site);
                let load = dock.and_then(|dock| dock.load);
                let ways: Vec<(u32, u32)> = (load.iter())
                    .flat_map(|load| dropoffs.iter().map(move |&to| (load, to)))
                    .filter_map(|(load, to)| Some((goods::pay(&self.city, load, to, tuning)?, self.city.route_length(site, to)?)))
                    .collect();
                let cells = span(ways.iter().map(|way| way.1));
                Row {
                    site,
                    load,
                    restock: dock.map_or(0, |dock| dock.restock),
                    pay: span(ways.iter().map(|way| way.0)),
                    cells: away.zip(cells).map(|(away, (least, most))| (away + least, away + most)),
                }
            })
            .collect()
    }

    /// Which row of `sites` is marked on the board of seat `seat`: the one the
    /// player moved to, or the GPS's target if that is no longer there.
    pub fn board_mark(&self, seat: usize, at: usize, sites: &[SiteId]) -> usize {
        let row = |site: Option<SiteId>| sites.iter().position(|&other| Some(other) == site);
        row(self.seats[seat].board).or_else(|| row(self.players[at].target)).unwrap_or(0)
    }

    /// What `pressed` does to the board of player `at`, in seat `seat`.
    pub(crate) fn press_board(&mut self, seat: usize, at: usize, pressed: &Input, events: &mut Vec<Event>) {
        let sites = self.board_sites(at);
        let mark = self.board_mark(seat, at, &sites);
        if self.seats[seat].board.is_none() {
            if pressed.start {
                self.seats[seat].board = sites.get(mark).copied();
            }
            return;
        }
        let digit = (0..sites.len().min(9)).find(|row| pressed.digit(row + 1));
        if let Some(row) = digit.or(pressed.start.then_some(mark)) {
            self.seats[seat].board = None;
            let target = sites.get(row).copied();
            if target.is_some() && target != self.players[at].target {
                self.players[at].target = target;
                events.push(Event::TargetChanged {
                    member: at as u8 + 1,
                    target,
                });
            }
            return;
        }
        let rows = sites.len().max(1);
        let to = match (pressed.up, pressed.down) {
            (true, false) => (mark + rows - 1) % rows,
            (false, true) => (mark + 1) % rows,
            _ => return,
        };
        self.seats[seat].board = sites.get(to).copied();
    }

    /// The board of player `at` in seat `seat`, over the bottom of the screen.
    /// A row's commands are tagged `board:number of its row`, the rest
    /// `board:0`.
    pub(crate) fn draw_board(&self, seat: usize, at: usize, look: &Look, d: &mut DrawList) {
        let p = look.palette;
        let rows = self.board_rows(at);
        let sites: Vec<SiteId> = rows.iter().map(|row| row.site).collect();
        let mark = self.board_mark(seat, at, &sites);
        let loaded = self.players[at].haul.cargo.is_some();
        let (title, columns, width): (_, &[(usize, &str)], _) = if loaded {
            ("DELIVER TO", &DROPOFF_COLUMNS, DROPOFF_WIDTH)
        } else {
            ("PICK A LOAD", &PICKUP_COLUMNS, PICKUP_WIDTH)
        };
        let title = match rows.len() {
            0 | 1 => format!("{title} - ENTER"),
            rows => format!("{title} - UP/DOWN ENTER OR 1-{rows}"),
        };
        let size = vec2(width as f32 * GLYPH + ROOM * 2.0, (rows.len() + 2) as f32 * ROW + ROOM * 2.0);
        let canvas = vec2(Self::CANVAS_SIZE.0 as f32, Self::CANVAS_SIZE.1 as f32);
        let corner = vec2(((canvas.x - size.x) / 2.0).round(), canvas.y - HUD_MARGIN - size.y);
        d.round_rect(Rect::new(corner.x, corner.y, size.x, size.y), ROOM, p.ink).tag("board", 0);
        let write = |d: &mut DrawList, line: usize, column: usize, text: &str, color: Color, id: u32| {
            let pos = corner + vec2(ROOM + column as f32 * GLYPH, ROOM + line as f32 * ROW + (ROW - GLYPH) / 2.0);
            d.text_scaled(pos, text, HUD_SCALE, color).tag("board", id);
        };
        write(d, 0, 0, &title, p.ink_text, 0);
        for &(column, name) in columns {
            write(d, 1, column, name, p.ink_text, 0);
        }
        for (at, row) in rows.iter().enumerate() {
            let (line, id) = (at + 2, at as u32 + 1);
            let mut color = p.ink_text;
            let top = corner.y + ROOM + line as f32 * ROW;
            if at == mark {
                let pill = Rect::new(corner.x + ROOM / 2.0, top, size.x - ROOM, ROW);
                d.round_rect(pill, ROW / 2.0, p.ink_text).tag("board", id);
                color = p.ink;
            }
            write(d, line, 0, &id.to_string(), color, id);
            for ((column, _), text) in columns.iter().zip(self.row_texts(row, loaded)) {
                write(d, line, *column, &text, color, id);
            }
            if let Some(load) = &row.load {
                let middle = vec2(corner.x + ROOM + CRATE_COLUMN * GLYPH, top + ROW / 2.0);
                let crate_color = if loaded { goods::dropoff_color(look, row.site) } else { goods::load_color(look, load) };
                look.load_crate(d, middle, 18.0, crate_color, ("board", id));
            }
        }
    }

    /// What a row says, a text for each column.
    fn row_texts(&self, row: &Row, loaded: bool) -> Vec<String> {
        let dash = || "-".to_string();
        let site = row.site.label();
        let Some(load) = &row.load else {
            let seconds = row.restock.div_ceil(goods::steps(1.0));
            return vec![site, format!("NEXT LOAD IN {seconds} S")];
        };
        let pay = row.pay.map_or_else(dash, |pay| range(pay, |pay| format!("${pay}")));
        let cells = row.cells.map_or_else(dash, |cells| range(cells, |cells| cells.to_string()));
        let time = row.cells.map_or_else(dash, |cells| range(cells, |cells| clock(self.reckon(cells))));
        if loaded {
            return vec![site, pay, cells, time];
        }
        let to = load.to.map_or_else(|| "ANY RF".to_string(), SiteId::label);
        let bonus = match (goods::neglect(load, &self.tuning.loads) * 100.0).round() as u32 {
            0 => String::new(),
            percent => format!("+{percent}%"),
        };
        vec![site, to, pay, bonus, cells, time]
    }

    /// The seconds `cells` of road take, as the board reckons them.
    pub fn reckon(&self, cells: u32) -> u32 {
        (cells as f32 * CELL / self.tuning.loads.pace.max(1.0)).round() as u32
    }
}

/// The least and the most of `values`, if there are any.
fn span(values: impl Iterator<Item = u32> + Clone) -> Option<(u32, u32)> {
    Some((values.clone().min()?, values.max()?))
}

/// `$80-$310`, or `$80` where the two are one.
fn range((least, most): (u32, u32), text: impl Fn(u32) -> String) -> String {
    if least == most { text(least) } else { format!("{}-{}", text(least), text(most)) }
}

/// Seconds as `1:05`.
fn clock(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
