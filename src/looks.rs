//! Looks to buy: a paint for the cab, a stripe over it and a design on the
//! trailer, each for money alone. The garage sells them on pages of its own,
//! `crate::garage`, and everyone sees what a member wears, with a bot at the
//! wheel too. A paint has colors of its own, the same in every palette; a
//! design takes the cab's color and keeps to the trailer's edges, so what a
//! truck carries always shows.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::garage::Item;
use crate::look::{Freight, Livery, Look};
use crate::palette::{Family, Tones};
use crate::{Event, World};

/// What looks cost and the paints' colors, the `[looks]` table of
/// `tuning.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LooksTuning {
    pub lime: PaintTuning,
    pub green: PaintTuning,
    pub cherry: PaintTuning,
    pub black: PaintTuning,
    pub gold: PaintTuning,
    pub center: u32,
    pub twin: u32,
    pub sides: u32,
    pub bands: u32,
    pub checker: u32,
    pub nose: u32,
    pub tail: u32,
    pub rails: u32,
    pub dashes: u32,
    pub frame: u32,
}

/// A paint: its price, and the tones a cab takes in place of a family's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaintTuning {
    pub price: u32,
    pub roof: Color,
    pub face: Color,
    pub deep: Color,
}

/// A color for the cab. A new one goes at the end, since a save has each by
/// its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paint {
    Lime,
    Green,
    Cherry,
    Black,
    Gold,
}

/// Stripes over the cab. A new one goes at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stripe {
    Center,
    Twin,
    Sides,
    Bands,
    Checker,
}

/// A design on the trailer. A new one goes at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trim {
    Nose,
    Tail,
    Rails,
    Dashes,
    Frame,
}

/// What a member bought to look at, and what of it they wear.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Looks {
    /// Over their cab's free color, which comes back as this goes.
    pub paint: Option<Paint>,
    pub stripe: Option<Stripe>,
    pub trim: Option<Trim>,
    /// What they own: bit N is the one at N in `ALL`.
    pub paints: u16,
    pub stripes: u16,
    pub trims: u16,
}

impl Paint {
    pub const ALL: [Paint; 5] = [Paint::Lime, Paint::Green, Paint::Cherry, Paint::Black, Paint::Gold];

    /// Its name, and what the garage says of it.
    pub fn texts(self) -> (&'static str, &'static str) {
        match self {
            Paint::Lime => ("LIME", "SOUR YELLOW GREEN"),
            Paint::Green => ("GREEN", "LEAF GREEN"),
            Paint::Cherry => ("CHERRY", "DEEP RED"),
            Paint::Black => ("BLACK", "CHARCOAL"),
            Paint::Gold => ("GOLD", "BRIGHTEST ON THE ROAD"),
        }
    }

    /// Whether a stripe over it is light.
    fn is_dark(self) -> bool {
        matches!(self, Paint::Cherry | Paint::Black)
    }
}

impl Stripe {
    pub const ALL: [Stripe; 5] = [Stripe::Center, Stripe::Twin, Stripe::Sides, Stripe::Bands, Stripe::Checker];

    pub fn texts(self) -> (&'static str, &'static str) {
        match self {
            Stripe::Center => ("CENTER", "ONE WIDE DOWN THE MIDDLE"),
            Stripe::Twin => ("TWIN", "TWO SIDE BY SIDE"),
            Stripe::Sides => ("SIDES", "ONE DOWN EACH SIDE"),
            Stripe::Bands => ("BANDS", "ACROSS THE BACK OF THE CAB"),
            Stripe::Checker => ("CHECKER", "CHECKS ACROSS THE BACK"),
        }
    }

    /// Its rectangles on the small truck's cab, from the truck's middle.
    pub fn on_truck(self) -> Vec<Rect> {
        match self {
            // Behind the windshield alone, or the two make a cross.
            Stripe::Center => vec![Rect::new(13.0, -3.0, 10.5, 6.0)],
            Stripe::Twin => vec![Rect::new(13.0, -4.0, 17.0, 3.0), Rect::new(13.0, 1.0, 17.0, 3.0)],
            Stripe::Sides => vec![Rect::new(14.0, -8.5, 15.0, 2.0), Rect::new(14.0, 6.5, 15.0, 2.0)],
            Stripe::Bands => vec![Rect::new(16.0, -10.0, 3.5, 20.0), Rect::new(20.5, -10.0, 1.5, 20.0)],
            Stripe::Checker => checks(vec2(15.5, -9.0), 7),
        }
    }

    /// Its rectangles on a semi's sleeper and cab, from the middle of the semi
    /// with its trailer.
    pub fn on_semi(self) -> Vec<Rect> {
        match self {
            Stripe::Center => vec![Rect::new(33.0, -3.5, 17.0, 7.0)],
            Stripe::Twin => vec![Rect::new(33.0, -4.5, 17.0, 3.5), Rect::new(33.0, 1.0, 17.0, 3.5)],
            Stripe::Sides => vec![Rect::new(33.0, -10.5, 17.0, 2.5), Rect::new(33.0, 8.0, 17.0, 2.5)],
            Stripe::Bands => vec![Rect::new(35.0, -12.0, 4.0, 24.0), Rect::new(40.2, -12.0, 1.6, 24.0)],
            Stripe::Checker => checks(vec2(34.5, -12.0), 8),
        }
    }

    /// And on its hood, past the windshield.
    pub fn on_hood(self) -> Vec<Rect> {
        match self {
            Stripe::Center => vec![Rect::new(52.4, -3.5, 3.6, 7.0)],
            Stripe::Twin => vec![Rect::new(52.4, -4.5, 3.6, 3.5), Rect::new(52.4, 1.0, 3.6, 3.5)],
            Stripe::Sides | Stripe::Bands | Stripe::Checker => Vec::new(),
        }
    }
}

/// Every other square of three columns and `rows` rows of 3 pixels, from
/// `corner`.
fn checks(corner: Vec2, rows: usize) -> Vec<Rect> {
    (0..rows)
        .flat_map(|row| (0..3).filter(move |column| (column + row) % 2 == 0).map(move |column| (column, row)))
        .map(|(column, row)| Rect::new(corner.x + 3.0 * column as f32, corner.y + 3.0 * row as f32, 3.0, 3.0))
        .collect()
}

impl Trim {
    pub const ALL: [Trim; 5] = [Trim::Nose, Trim::Tail, Trim::Rails, Trim::Dashes, Trim::Frame];

    pub fn texts(self) -> (&'static str, &'static str) {
        match self {
            Trim::Nose => ("NOSE", "THE FRONT IN YOUR COLOR"),
            Trim::Tail => ("TAIL", "BANDS AT THE BACK"),
            Trim::Rails => ("RAILS", "A LINE DOWN EACH SIDE"),
            Trim::Dashes => ("DASHES", "DASHES DOWN EACH SIDE"),
            Trim::Frame => ("FRAME", "ALL THE WAY ROUND"),
        }
    }

    /// Its rectangles on the small truck's trailer, from the truck's middle,
    /// and how round their corners are. The frame is the whole trailer: what
    /// is inside it, [`Trim::INSIDE`], is drawn over it.
    pub fn on_truck(self) -> (Vec<Rect>, f32) {
        match self {
            Trim::Nose => (vec![Rect::new(5.0, -11.0, 6.0, 22.0)], 3.0),
            Trim::Tail => (vec![Rect::new(-28.5, -11.0, 3.0, 22.0)], 0.0),
            Trim::Rails => (vec![Rect::new(-28.0, -11.0, 37.0, 2.5), Rect::new(-28.0, 8.5, 37.0, 2.5)], 1.0),
            Trim::Dashes => {
                let dash = |at: i32, y: f32| Rect::new(-26.0 + 10.0 * at as f32, y, 5.0, 2.5);
                ((0..4).flat_map(|at| [dash(at, -11.0), dash(at, 8.5)]).collect(), 1.0)
            }
            Trim::Frame => (vec![Rect::new(-30.0, -11.0, 41.0, 22.0)], 3.0),
        }
    }

    /// The small truck's trailer inside its frame.
    pub const INSIDE: Rect = Rect::new(-27.5, -8.5, 36.0, 17.0);

    /// Its rectangles on a semi's trailer of `freight`, from the semi's middle.
    pub fn on_semi(self, freight: Freight) -> Vec<Rect> {
        // The top of the trailer. A tank's is the straight part between its
        // round ends.
        let tank = freight == Freight::Tanker;
        let bed = match freight {
            Freight::Box | Freight::Lumber | Freight::Tarp => Rect::new(-56.0, -14.0, 86.0, 28.0),
            Freight::Container => Rect::new(-55.0, -13.5, 82.0, 27.0),
            Freight::Tanker => Rect::new(-47.0, -13.0, 68.0, 26.0),
        };
        let across = |x: f32, w: f32| Rect::new(x, bed.y, w, bed.h);
        let sides = |x: f32, w: f32| [Rect::new(x, bed.y, w, 3.0), Rect::new(x, bed.y + bed.h - 3.0, w, 3.0)];
        match self {
            Trim::Nose if tank => vec![across(15.0, 6.0)],
            Trim::Nose => vec![across(bed.x + bed.w - 7.5, 7.5)],
            Trim::Tail => {
                let x = if tank { bed.x } else { bed.x + 3.0 };
                vec![across(x, 4.5), across(x + 6.5, 2.5)]
            }
            Trim::Rails => sides(bed.x, bed.w).to_vec(),
            Trim::Dashes => {
                let count = ((bed.w + 3.0) / 12.0).floor();
                let first = bed.x + (bed.w - (12.0 * count - 6.0)) / 2.0;
                (0..count as i32).flat_map(|at| sides(first + 12.0 * at as f32, 6.0)).collect()
            }
            Trim::Frame => {
                let ends = [across(bed.x, 3.0), across(bed.x + bed.w - 3.0, 3.0)];
                sides(bed.x, bed.w).into_iter().chain(ends).collect()
            }
        }
    }
}

impl LooksTuning {
    fn paint(&self, paint: Paint) -> &PaintTuning {
        match paint {
            Paint::Lime => &self.lime,
            Paint::Green => &self.green,
            Paint::Cherry => &self.cherry,
            Paint::Black => &self.black,
            Paint::Gold => &self.gold,
        }
    }

    pub fn tones(&self, paint: Paint) -> Tones {
        let &PaintTuning { roof, face, deep, .. } = self.paint(paint);
        Tones { roof, face, deep }
    }

    /// What `item` costs, if it is a look.
    pub fn price(&self, item: Item) -> Option<u32> {
        Some(match item {
            Item::Paint(paint) => self.paint(paint).price,
            Item::Stripe(Stripe::Center) => self.center,
            Item::Stripe(Stripe::Twin) => self.twin,
            Item::Stripe(Stripe::Sides) => self.sides,
            Item::Stripe(Stripe::Bands) => self.bands,
            Item::Stripe(Stripe::Checker) => self.checker,
            Item::Trim(Trim::Nose) => self.nose,
            Item::Trim(Trim::Tail) => self.tail,
            Item::Trim(Trim::Rails) => self.rails,
            Item::Trim(Trim::Dashes) => self.dashes,
            Item::Trim(Trim::Frame) => self.frame,
            Item::Vehicle(_) | Item::Part(_) | Item::Page(_) => return None,
        })
    }
}

impl Looks {
    /// Whether `item` is a look they own.
    pub fn owns(&self, item: Item) -> bool {
        match item {
            Item::Paint(paint) => self.paints & (1 << paint as u16) != 0,
            Item::Stripe(stripe) => self.stripes & (1 << stripe as u16) != 0,
            Item::Trim(trim) => self.trims & (1 << trim as u16) != 0,
            Item::Vehicle(_) | Item::Part(_) | Item::Page(_) => false,
        }
    }

    /// Whether `item` is a look they wear.
    pub fn wears(&self, item: Item) -> bool {
        match item {
            Item::Paint(paint) => self.paint == Some(paint),
            Item::Stripe(stripe) => self.stripe == Some(stripe),
            Item::Trim(trim) => self.trim == Some(trim),
            Item::Vehicle(_) | Item::Part(_) | Item::Page(_) => false,
        }
    }

    /// Makes `item` theirs, if it is a look.
    pub(crate) fn gain(&mut self, item: Item) {
        match item {
            Item::Paint(paint) => self.paints |= 1 << paint as u16,
            Item::Stripe(stripe) => self.stripes |= 1 << stripe as u16,
            Item::Trim(trim) => self.trims |= 1 << trim as u16,
            Item::Vehicle(_) | Item::Part(_) | Item::Page(_) => {}
        }
    }

    /// Puts `item` on in place of what they wear of its kind, or takes that
    /// off.
    pub fn put(&mut self, item: Item, on: bool) {
        match item {
            Item::Paint(paint) => self.paint = on.then_some(paint),
            Item::Stripe(stripe) => self.stripe = on.then_some(stripe),
            Item::Trim(trim) => self.trim = on.then_some(trim),
            Item::Vehicle(_) | Item::Part(_) | Item::Page(_) => {}
        }
    }

    /// Whatever must never be true of them, as one sentence.
    pub(crate) fn check(&self) -> Result<(), String> {
        let worn = [self.paint.map(Item::Paint), self.stripe.map(Item::Stripe), self.trim.map(Item::Trim)];
        if let Some(item) = worn.into_iter().flatten().find(|&item| !self.owns(item)) {
            return Err(format!("wears {item:?}, which is not theirs"));
        }
        let past = |owned: u16, count: usize| owned >> count != 0;
        if past(self.paints, Paint::ALL.len()) || past(self.stripes, Stripe::ALL.len()) || past(self.trims, Trim::ALL.len()) {
            return Err(format!("owns a look there is none of: {self:?}"));
        }
        Ok(())
    }
}

impl World {
    /// What the truck of player `at` wears, with `trying`, if it is not theirs
    /// yet, in place of what it wears of that kind.
    pub fn livery(&self, at: usize, look: &Look, trying: Option<Item>) -> Livery {
        let player = &self.players[at];
        let mut looks = player.looks;
        if let Some(item) = trying.filter(|&item| !looks.owns(item)) {
            looks.put(item, true);
        }
        let dark = self.tuning.semi_colors.tire;
        let plain = look.plain(player.cab);
        let tones = looks.paint.map_or(plain.tones, |paint| self.tuning.looks.tones(paint));
        let stripe = if looks.paint.is_some_and(Paint::is_dark) { look.palette.trailer } else { dark };
        // A free cab's roof can be as light as the trailer.
        let trim = if looks.paint.is_some() { tones.roof } else { tones.deep };
        Livery {
            tones,
            // Twilight's ink is light, and lost on lime and gold.
            glass: if looks.paint.is_some() { dark } else { plain.glass },
            stripe: looks.stripe.map(|worn| (worn, stripe)),
            trim: looks.trim.map(|worn| (worn, trim)),
        }
    }

    /// Turns the cab of player `at` to the next color: the four free ones and
    /// then the paints that are theirs.
    pub(crate) fn next_cab(&mut self, at: usize, events: &mut Vec<Event>) {
        let member = at as u8 + 1;
        let player = &mut self.players[at];
        let from = match player.looks.paint {
            Some(paint) => paint as usize + 1,
            None if player.cab.next() != Family::ALL[0] => {
                player.cab = player.cab.next();
                events.push(Event::CabChanged { member, cab: player.cab });
                return;
            }
            None => 0,
        };
        let next = Paint::ALL.into_iter().skip(from).find(|&paint| player.looks.owns(Item::Paint(paint)));
        player.looks.paint = next;
        match next {
            Some(paint) => events.push(Event::LookChanged {
                member,
                item: Item::Paint(paint),
                on: true,
            }),
            None => {
                player.cab = Family::ALL[0];
                events.push(Event::CabChanged { member, cab: player.cab });
            }
        }
    }
}
