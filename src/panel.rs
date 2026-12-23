//! A panel over the bottom of the screen with a title, columns and rows, one
//! of them marked: the delivery board, the garage, the bank and the
//! stats.

use engine::prelude::*;

use crate::World;
use crate::look::Look;
use crate::view::{HUD_MARGIN, HUD_SCALE};

/// The height of a row, the room round the rows, and the width of a glyph.
pub const ROW: f32 = 28.0;
pub const ROOM: f32 = 16.0;
pub const GLYPH: f32 = 8.0 * HUD_SCALE as f32;

pub struct Panel<'a> {
    /// What its commands are tagged: a row's `tag:its number`, from 1, and the
    /// rest `tag:0`.
    pub tag: &'static str,
    /// Whether it is at the left of the bottom, and not in the middle.
    pub left: bool,
    pub title: &'a str,
    /// The columns, in glyphs from the left, and their names. The first is
    /// past the rows' numbers.
    pub columns: &'a [(usize, &'a str)],
    /// Its width in glyphs.
    pub width: usize,
    /// What each row says, a text for each column.
    pub rows: &'a [Vec<String>],
    pub mark: usize,
}

impl Panel<'_> {
    /// Where it is on the canvas.
    pub fn frame(&self) -> Rect {
        let size = vec2(self.width as f32 * GLYPH + ROOM * 2.0, (self.rows.len() + 2) as f32 * ROW + ROOM * 2.0);
        let canvas = vec2(World::CANVAS_SIZE.0 as f32, World::CANVAS_SIZE.1 as f32);
        let x = if self.left { HUD_MARGIN } else { ((canvas.x - size.x) / 2.0).round() };
        Rect::new(x, canvas.y - HUD_MARGIN - size.y, size.x, size.y)
    }

    /// The top of row `at`.
    pub fn row_top(&self, at: usize) -> f32 {
        self.frame().y + ROOM + (at + 2) as f32 * ROW
    }

    pub fn draw(&self, look: &Look, d: &mut DrawList) {
        let p = look.palette;
        let frame = self.frame();
        d.round_rect(frame, ROOM, p.ink).tag(self.tag, 0);
        let write = |d: &mut DrawList, line: usize, column: usize, text: &str, color: Color, id: u32| {
            let pos = frame.pos() + vec2(ROOM + column as f32 * GLYPH, ROOM + line as f32 * ROW + (ROW - GLYPH) / 2.0);
            d.text_scaled(pos, text, HUD_SCALE, color).tag(self.tag, id);
        };
        write(d, 0, 0, self.title, p.ink_text, 0);
        for &(column, name) in self.columns {
            write(d, 1, column, name, p.ink_text, 0);
        }
        for (at, texts) in self.rows.iter().enumerate() {
            let (line, id) = (at + 2, at as u32 + 1);
            let mut color = p.ink_text;
            if at == self.mark {
                let pill = Rect::new(frame.x + ROOM / 2.0, self.row_top(at), frame.w - ROOM, ROW);
                d.round_rect(pill, ROW / 2.0, p.ink_text).tag(self.tag, id);
                color = p.ink;
            }
            write(d, line, 0, &id.to_string(), color, id);
            for (&(column, _), text) in self.columns.iter().zip(texts) {
                write(d, line, column, text, color, id);
            }
        }
    }
}
