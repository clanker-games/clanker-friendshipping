//! The city small: the minimap at the top right, which shows the streets round
//! the truck, and the whole city, which the key 8 opens. Each is a [`Chart`],
//! a part of the world on a part of the canvas; what reaches past it is cut
//! off at its edge, and a site past the edge of the minimap is a dot on it.

use engine::prelude::*;

use crate::city::{AreaKind, CELL, City, DistrictKind, SiteId, clip, site_color};
use crate::look::{Look, grow};

/// The minimap's side in pixels, and the room round it inside its frame.
pub const MINIMAP: f32 = 200.0;
pub const MINIMAP_ROOM: f32 = 8.0;

/// How many cells of the city the minimap shows a side.
pub const MINIMAP_CELLS: f32 = 90.0;

/// The side of the whole city's map, inside its frame, and while the delivery
/// board is open under it.
pub const WHOLE: f32 = 560.0;
pub const WHOLE_OVER_BOARD: f32 = 396.0;

/// How far inside a chart's edge a site past it is shown.
const PINNED: f32 = 4.0;

/// A square of the world, drawn small in a square of the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chart {
    /// Where it is on the canvas, inside its frame.
    pub inner: Rect,
    /// The point of the world at its top-left, and canvas pixels a pixel of
    /// the world.
    pub from: Vec2,
    pub scale: f32,
}

impl Chart {
    /// The streets round `center` in `frame`, never past the city's edge; all
    /// of a city smaller than it shows.
    pub fn round(city: &City, frame: Rect, center: Vec2) -> Chart {
        let inner = grow(frame, -MINIMAP_ROOM);
        let side = (MINIMAP_CELLS * CELL).min(city.world.w.max(city.world.h));
        let from = |center: f32, world: f32| (center - side / 2.0).clamp(0.0, (world - side).max(0.0));
        Chart {
            inner,
            from: vec2(from(center.x, city.world.w), from(center.y, city.world.h)),
            scale: inner.w / side,
        }
    }

    /// The whole city in `frame`.
    pub fn whole(city: &City, frame: Rect) -> Chart {
        let inner = grow(frame, -MINIMAP_ROOM);
        Chart {
            inner,
            from: Vec2::ZERO,
            scale: inner.w / city.world.w.max(city.world.h),
        }
    }

    /// Where a point of the world is on the canvas, on the chart or off it.
    pub fn at(&self, point: Vec2) -> Vec2 {
        self.inner.pos() + (point - self.from) * self.scale
    }

    /// Where a point of the world is, or the nearest place to it just inside
    /// the chart's edge.
    pub fn pinned(&self, point: Vec2) -> Vec2 {
        let (at, room) = (self.at(point), grow(self.inner, -PINNED));
        vec2(at.x.clamp(room.x, room.right()), at.y.clamp(room.y, room.bottom()))
    }

    /// Whether a point of the world is on the chart.
    pub fn shows(&self, point: Vec2) -> bool {
        self.inner.contains(self.at(point))
    }

    /// The part of a rectangle of the world that is on the chart.
    pub fn rect(&self, rect: Rect) -> Option<Rect> {
        let pos = self.at(rect.pos());
        let part = clip(Rect::new(pos.x, pos.y, rect.w * self.scale, rect.h * self.scale), self.inner);
        (part.w > 0.0 && part.h > 0.0).then_some(part)
    }

    /// The parts of a line of the world that are on the chart.
    pub fn line(&self, points: &[Vec2]) -> Vec<Vec<Vec2>> {
        let mut parts: Vec<Vec<Vec2>> = Vec::new();
        for pair in points.windows(2) {
            let Some((a, b)) = cut(self.at(pair[0]), self.at(pair[1]), self.inner) else { continue };
            match parts.last_mut() {
                Some(part) if part.last().is_some_and(|&last| (last - a).length() < 0.01) => part.push(b),
                _ => parts.push(vec![a, b]),
            }
        }
        parts
    }
}

/// The part of the line from `a` to `b` inside `rect`, if any.
fn cut(a: Vec2, b: Vec2, rect: Rect) -> Option<(Vec2, Vec2)> {
    let way = b - a;
    let (mut first, mut last) = (0.0_f32, 1.0_f32);
    for (from, along, low, high) in [(a.x, way.x, rect.x, rect.right()), (a.y, way.y, rect.y, rect.bottom())] {
        if along == 0.0 {
            if from < low || from > high {
                return None;
            }
            continue;
        }
        let (one, other) = ((low - from) / along, (high - from) / along);
        first = first.max(one.min(other));
        last = last.min(one.max(other));
    }
    (first < last).then(|| (a + way * first, a + way * last))
}

impl City {
    /// The city on `chart`: the districts, the roads, the parks and ponds, the
    /// sites, the view, the route to the target and the truck. The target's
    /// dot is larger, in a ring, and with `names` each site has its label.
    /// Every part is tagged `minimap`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_chart(
        &self,
        d: &mut DrawList,
        look: &Look,
        chart: &Chart,
        view: Rect,
        truck: Vec2,
        route: Option<(SiteId, &[Vec2])>,
        names: bool,
    ) {
        let p = look.palette;
        d.round_rect(grow(chart.inner, MINIMAP_ROOM), MINIMAP_ROOM * 1.5, p.ink).tag("minimap", 0);
        let mut fill = |rect: Rect, color: Color, id: u32| {
            if let Some(rect) = chart.rect(rect) {
                d.rect(rect, color).tag("minimap", id);
            }
        };
        fill(self.world, p.sidewalk, 1);
        for district in &self.districts {
            match district.kind {
                DistrictKind::Suburb => fill(district.cells.rect(), look.lawn_color(), 1),
                DistrictKind::Industry => fill(district.cells.rect(), p.curb, 1),
                DistrictKind::Downtown | DistrictKind::Midtown => {}
            }
        }
        for band in &self.roads {
            fill(band.cells.rect(), p.road, 2);
        }
        for area in &self.areas {
            match area.kind {
                AreaKind::Park => fill(area.rect, p.grass, 3),
                AreaKind::Pond => fill(area.rect, p.water, 3),
                AreaKind::Lot | AreaKind::Yard(_) | AreaKind::Lawn | AreaKind::Drive => {}
            }
        }
        if let Some(view) = chart.rect(view) {
            let edge = 1.0;
            for side in [
                Rect::new(view.x, view.y, view.w, edge),
                Rect::new(view.x, view.bottom() - edge, view.w, edge),
                Rect::new(view.x, view.y, edge, view.h),
                Rect::new(view.right() - edge, view.y, edge, view.h),
            ] {
                d.rect(side, p.ink).tag("minimap", 4);
            }
        }
        if let Some((target, points)) = route {
            for part in chart.line(points) {
                d.stroke(&part, 2.5, site_color(look, target.kind)).tag("minimap", 7);
            }
        }
        for site in &self.sites {
            let color = site_color(look, site.kind);
            let center = chart.pinned(site.yard.center());
            if route.is_some_and(|(target, _)| target == site.id()) {
                d.ellipse(center, 8.0, 8.0, p.ink).tag("minimap", 8);
                d.ellipse(center, 6.0, 6.0, color).tag("minimap", 8);
            } else {
                let radius = if chart.shows(site.yard.center()) { 4.0 } else { 2.5 };
                d.ellipse(center, radius + 1.0, radius + 1.0, p.ink).tag("minimap", 5);
                d.ellipse(center, radius, radius, color).tag("minimap", 5);
            }
            if names {
                let label = site.label();
                let width = label.len() as f32 * 8.0 + 12.0;
                let left = if center.x + 12.0 + width > chart.inner.right() { -12.0 - width } else { 12.0 };
                let pill = Rect::new(center.x + left, center.y - 8.0, width, 16.0);
                d.round_rect(pill, 8.0, p.ink).tag("minimap", 5);
                d.text_scaled(pill.pos() + vec2(6.0, 4.5), &label, 1, p.ink_text).tag("minimap", 5);
            }
        }
        let at = chart.pinned(truck);
        d.ellipse(at, 4.0, 4.0, p.ink).tag("minimap", 6);
        d.ellipse(at, 2.5, 2.5, p.trailer).tag("minimap", 6);
    }
}
