//! What a player sees: the city round their truck, in their palette, and the
//! HUD over it.

use engine::buttons::Names;
use engine::prelude::*;

use crate::city::{self, SiteKind, site_color};
use crate::look::{self, Look};
use crate::minimap::{Chart, MINIMAP, MINIMAP_ROOM, WHOLE, WHOLE_OVER_BOARD};
use crate::players::Player;
use crate::route::{self, Route};
use crate::{World, collide, goods, truck};

/// The HUD: the margin round its labels, and the scale of its text. The speed
/// is at scale 4, which is sharp at every size a window draws.
pub const HUD_MARGIN: f32 = 20.0;
pub const HUD_SCALE: u32 = 2;
pub const SPEED_SCALE: u32 = 4;

/// The tag ids of the names over the other trucks, two each from here on.
const NAME_IDS: u32 = 1000;

/// What stands up from the ground, in the order it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Building(usize),
    Tree(usize),
    Car(usize),
    /// The truck of a player, by their place in [`World::players`].
    Truck(usize),
}

/// Whose screen is drawn: the player, what they see, how it looks to them, and
/// the way their GPS shows.
struct Eyes<'a> {
    at: usize,
    seat: usize,
    view: Rect,
    look: Look<'a>,
    route: Option<(Route, Vec<Vec2>)>,
}

impl World {
    /// Draws the screen of seat `seat`. A seat no one is in shows the truck
    /// that would be its own alone.
    pub(crate) fn draw_player(&self, seat: usize, d: &mut DrawList) {
        let at = self.seats[seat].player().unwrap_or(seat);
        let route = self.route(at).map(|route| {
            let line = route.line(self.players[at].truck.pos);
            (route, line)
        });
        let eyes = Eyes {
            at,
            seat,
            view: self.view(seat),
            look: self.look(at),
            route,
        };
        self.draw_city(&eyes, d);
        self.draw_hud(&eyes, d);
    }

    /// What seat `seat` sees of the city.
    pub fn view(&self, seat: usize) -> Rect {
        let camera = match self.seats[seat].player() {
            Some(_) => self.seats[seat].camera,
            None => self.camera_target(seat),
        };
        World::view_from(camera)
    }

    /// The style and the palette player `at` sees, as the draw functions take
    /// them.
    pub fn look(&self, at: usize) -> Look<'_> {
        Look {
            style: self.style,
            palette: self.tuning.palettes.get(self.players[at].palette),
            goods: &self.tuning.goods,
            semi: &self.tuning.semi_colors,
        }
    }

    /// Whether more than one member was ever in this world.
    pub fn is_shared(&self) -> bool {
        self.here().len() > 1
    }

    /// What player `at` is called on screen.
    pub fn name(&self, at: usize) -> String {
        let bot = if self.seat_of(at).is_none() { " (BOT)" } else { "" };
        format!("TRUCK {}{bot}", at + 1)
    }

    /// What the title says of the yard the truck of player `at` is in: what it can
    /// do there, or why it cannot.
    pub fn yard_note(&self, at: usize, site: &city::Site) -> String {
        let player = &self.players[at];
        let slow = player.truck.speed() < self.tuning.loads.load_speed;
        let label = site.label();
        match (site.kind, player.haul.cargo) {
            (SiteKind::Pickup, Some(_)) => format!("{label} - TRUCK FULL"),
            (SiteKind::Pickup, None) => match self.goods.dock(site.id()) {
                Some(dock) if dock.load.is_some() && !self.trailer_fits(at) => format!("{label} - NO ROOM FOR THE TRAILER"),
                Some(dock) if dock.load.is_some() && !slow => format!("{label} - STOP TO LOAD"),
                Some(dock) if dock.load.is_none() => {
                    let seconds = dock.restock.div_ceil(goods::steps(1.0));
                    format!("{label} - NEXT LOAD IN {seconds} S")
                }
                _ => label,
            },
            (SiteKind::Dropoff, None) => match player.paid {
                Some(paid) if paid.site == site.id() => format!("{label} - PAID ${}", paid.pay),
                _ => format!("{label} - TRUCK EMPTY"),
            },
            (SiteKind::Dropoff, Some(load)) => match load.to {
                Some(to) if to != site.id() => format!("{label} - THIS LOAD IS FOR {}", to.label()),
                _ => format!("{label} - STOP TO DELIVER"),
            },
        }
    }

    /// Whether the brake lights of player `at`'s truck are on: it brakes, or the
    /// handbrake is held.
    pub fn braking(&self, at: usize) -> bool {
        let input = &self.players[at].drove;
        let along = self.players[at].truck.along();
        input.a || (input.down && along > truck::STILL) || (input.up && along < -truck::STILL)
    }

    /// The buildings, the trees, the cars and the trucks in `view`, from the
    /// back to the front: by the line where each meets the ground, north first,
    /// and east first in a row. In the top-down style a roof and a crown lean
    /// up and to the right, over what is north and east of them.
    pub fn standing_order(&self, view: Rect) -> Vec<Standing> {
        let (buildings, trees) = self.city.standing_in(view);
        let foot = |body: collide::TurnedBox| (body.corners().into_iter()).map(|corner| corner.y).fold(f32::MIN, f32::max);
        let mut order: Vec<(f32, f32, Standing)> = Vec::new();
        for id in buildings {
            let rect = self.city.buildings[id].rect;
            order.push((rect.bottom(), rect.x, Standing::Building(id)));
        }
        for id in trees {
            let pos = self.city.trees[id].0;
            order.push((pos.y, pos.x, Standing::Tree(id)));
        }
        let seen = look::grow(view, city::CELL);
        for (at, car) in self.traffic.cars.iter().enumerate() {
            if seen.contains(car.pos) {
                order.push((foot(car.body()), car.pos.x, Standing::Car(at)));
            }
        }
        for at in self.here() {
            let truck = &self.players[at].truck;
            if seen.contains(truck.pos) {
                order.push((foot(truck.body()), truck.pos.x, Standing::Truck(at)));
            }
        }
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.total_cmp(&a.1)));
        order.into_iter().map(|(_, _, standing)| standing).collect()
    }

    fn draw_city(&self, eyes: &Eyes, d: &mut DrawList) {
        let Eyes { at: me, view, look, route, .. } = eyes;
        let (me, view) = (*me, *view);
        let p = look.palette;
        d.clear(p.road);
        d.camera(vec2(view.x, view.y));
        self.city.draw_ground(d, look, view);
        for at in self.here() {
            for line in self.players[at].skids.lines() {
                if line.len() >= 2 {
                    d.stroke(&line, 3.0, self.tuning.skid).tag("skid", at as u32);
                }
            }
        }
        goods::draw(d, look, &self.city, &self.goods, view);
        if let Some((route, line)) = route.as_ref() {
            look.route(d, line, site_color(look, route.target.kind));
        }
        for standing in self.standing_order(view) {
            match standing {
                Standing::Building(id) => {
                    look.building(d, &self.city.buildings[id], id as u32);
                }
                Standing::Tree(id) => {
                    let (pos, radius) = self.city.trees[id];
                    look.tree(d, pos, radius, id as u32);
                }
                Standing::Car(at) => {
                    let car = &self.traffic.cars[at];
                    look.car(d, car.pos, car.heading, car.family, car.id);
                }
                Standing::Truck(at) => {
                    let Player { truck, haul, .. } = &self.players[at];
                    // What is marked in the garage and not theirs yet shows on
                    // their own truck, on their own screen.
                    let trying = self.seats[eyes.seat].garage.filter(|_| at == me);
                    let livery = self.livery(at, look, trying);
                    let load = haul.cargo.map(|load| (goods::freight(&load), goods::load_color(look, &load)));
                    look.rig(d, truck.rig, truck.pos, truck.heading, &livery, load, at as u32);
                    if self.braking(at) {
                        self.draw_brake_lights(d, at);
                    }
                }
            }
        }
        self.draw_names(eyes, d);
        // The target's distance field, the solids near the truck and its box,
        // in the debug layer, for `--overlay`.
        if let Some(field) = self.players[me].target.and_then(|target| self.city.field(target)) {
            route::draw_field(d, &self.city, field, view);
        }
        for solid in self.solids_near(&self.players[me].truck) {
            d.debug().rect_outline(solid, Color::LIME);
        }
        let corners = self.players[me].truck.body().corners();
        for at in 0..corners.len() {
            let next = corners[(at + 1) % corners.len()];
            d.debug().line(corners[at], next, Color::LIME);
        }
        d.camera(Vec2::ZERO);
    }

    fn draw_brake_lights(&self, d: &mut DrawList, at: usize) {
        let truck = &self.players[at].truck;
        let (forward, side) = (truck.forward(), truck.forward().perpendicular());
        let half = truck.half();
        let back = truck.pos - forward * (half.x - 1.5);
        for out in [-1.0, 1.0] {
            let light = back + side * (out * (half.y - 3.0));
            d.ellipse(light, 2.5, 2.5, self.tuning.brake_light).tag("brake_light", at as u32);
        }
    }

    /// Where the minimap's frame is: the top-right corner of the canvas.
    pub fn minimap_frame() -> Rect {
        let side = MINIMAP + MINIMAP_ROOM * 2.0;
        Rect::new(Self::CANVAS_SIZE.0 as f32 - HUD_MARGIN - side, HUD_MARGIN, side, side)
    }

    /// Where the map of the whole city is while it is open: at the left, so the
    /// truck is seen beside it, and smaller over the delivery board or the
    /// garage, `menu`.
    pub fn map_frame(menu: bool) -> Rect {
        let side = if menu { WHOLE_OVER_BOARD } else { WHOLE } + MINIMAP_ROOM * 2.0;
        Rect::new(HUD_MARGIN, HUD_MARGIN, side, side)
    }

    /// The HUD: where the game is and the GPS at the top, the minimap at the
    /// top right, the speed and the keys at the bottom, or the delivery board,
    /// the garage, the bank or the stats in their place while it is open.
    fn draw_hud(&self, eyes: &Eyes, d: &mut DrawList) {
        let Eyes { at: me, seat, view, look, route } = eyes;
        let player = &self.players[*me];
        let palette = look.palette;
        let (ink, paper) = (palette.ink, palette.ink_text);
        let title = match self.in_yard(*me) {
            Some(site) => self.yard_note(*me, site),
            None => {
                let place = self.city.district(player.truck.pos).map_or("CITY", |district| district.name);
                format!("{place} - {}", palette.name)
            }
        };
        label(d, vec2(HUD_MARGIN, HUD_MARGIN), &title, HUD_SCALE, ink, paper, 0);
        if let Some(target) = player.target {
            let who = if player.autosteer.is_some() { "AUTO" } else { "GPS" };
            let gps = match route.as_ref() {
                Some((route, _)) => format!("{who} {} - {} CELLS", target.label(), route.length()),
                None => format!("{who} {} - NO ROAD NEAR", target.label()),
            };
            let at = vec2(HUD_MARGIN, HUD_MARGIN + label_height(HUD_SCALE) + 8.0);
            label(d, at, &gps, HUD_SCALE, ink, paper, 6);
        }
        self.draw_load_label(eyes, d);
        let money = format!("${}", player.haul.money);
        let money_at = vec2(Self::minimap_frame().x - HUD_MARGIN - label_width(&money, SPEED_SCALE), HUD_MARGIN);
        label(d, money_at, &money, SPEED_SCALE, ink, paper, 10);
        if let Some(paid) = player.paid.filter(|paid| self.goods.tick - paid.tick < goods::steps(PAID_SHOWN)) {
            let gain = format!("+${}", paid.pay);
            let at = vec2(
                Self::minimap_frame().x - HUD_MARGIN - label_width(&gain, HUD_SCALE),
                HUD_MARGIN + label_height(SPEED_SCALE) + 8.0,
            );
            label(d, at, &gain, HUD_SCALE, ink, paper, 12);
        }
        let on_map = route.as_ref().map(|(route, line)| (route.target, line.as_slice()));
        let round = Chart::round(&self.city, Self::minimap_frame(), player.truck.pos);
        self.city.draw_chart(d, look, &round, *view, player.truck.pos, on_map, false);
        self.draw_others(eyes, &round, d);
        if self.seats[*seat].map {
            let whole = Chart::whole(&self.city, Self::map_frame(self.seats[*seat].in_menu()));
            self.city.draw_chart(d, look, &whole, *view, player.truck.pos, on_map, true);
            self.draw_others(eyes, &whole, d);
        }
        self.draw_bottom(eyes, d);
        if let Some(note) = self.built_note(*me) {
            let at = vec2((Self::CANVAS_SIZE.0 as f32 - label_width(&note, HUD_SCALE)) / 2.0, HUD_MARGIN + (label_height(HUD_SCALE) + 8.0) * 3.0);
            label(d, at, &note, HUD_SCALE, ink, paper, 32);
        }
    }

    /// The bottom of the HUD: the screen that is open, or the speed, the keys
    /// and the bank.
    fn draw_bottom(&self, eyes: &Eyes, d: &mut DrawList) {
        let Eyes { at: me, seat, look, .. } = eyes;
        let (ink, paper) = (look.palette.ink, look.palette.ink_text);
        let shared = self.is_shared();
        if self.seats[*seat].board.is_some() {
            self.draw_board(*seat, *me, look, d);
            return;
        }
        if let Some(marked) = self.seats[*seat].garage {
            self.draw_garage(marked, *me, look, d);
            return;
        }
        if let Some(marked) = self.seats[*seat].bank {
            self.draw_bank_panel(marked, *me, look, d);
            return;
        }
        if let Some(by) = self.seats[*seat].stats {
            self.draw_stats(by, *me, look, d);
            return;
        }
        if shared {
            self.draw_bank(eyes, d);
        }
        let speed = format!("{:3.0}", self.players[*me].truck.speed());
        let height = Self::CANVAS_SIZE.1 as f32;
        let bottom = height - HUD_MARGIN - label_height(SPEED_SCALE);
        label(d, vec2(HUD_MARGIN, bottom), &speed, SPEED_SCALE, ink, paper, 2);
        // In a world of several the label at the right leaves less room.
        let driving = if shared { "{a} BRAKE {b} AUTO {horn} HORN" } else { "ARROWS {a} BRAKE {b} AUTO {horn} HORN" };
        let screens = "ENTER LOADS 1-6 LOOKS 7 BANK 8 MAP 9 GARAGE 0 STATS";
        let keys_at = vec2(
            HUD_MARGIN * 1.5 + label_width(&speed, SPEED_SCALE),
            height - HUD_MARGIN - label_height(HUD_SCALE),
        );
        label(d, keys_at, screens, HUD_SCALE, ink, paper, 4);
        let above = vec2(keys_at.x, keys_at.y - label_height(HUD_SCALE) - 8.0);
        label(d, above, driving, HUD_SCALE, ink, paper, 16);
    }
}

impl World {
    /// The third label at the top left: the load on the truck, its color in a
    /// dot beside it, and what it pays at the GPS's target, if that takes it.
    fn draw_load_label(&self, eyes: &Eyes, d: &mut DrawList) {
        let look = &eyes.look;
        let player = &self.players[eyes.at];
        let palette = look.palette;
        let at = vec2(HUD_MARGIN, HUD_MARGIN + (label_height(HUD_SCALE) + 8.0) * 2.0);
        let Some(load) = player.haul.cargo else {
            label(d, at, "EMPTY - LOAD AT A DF", HUD_SCALE, palette.ink, palette.ink_text, 8);
            return;
        };
        let pays = (player.target).and_then(|target| self.goods.pay(&self.city, &load, target, player.truck.rig.vehicle(), &self.tuning));
        let text = match pays {
            Some(pay) => format!("LOAD {} - ${pay}", load.label()),
            None => format!("LOAD {}", load.label()),
        };
        label(d, at, &text, HUD_SCALE, palette.ink, palette.ink_text, 8);
        let height = label_height(HUD_SCALE);
        let dot = vec2(at.x + label_width(&text, HUD_SCALE) + 4.0 + height / 2.0, at.y + height / 2.0);
        d.ellipse(dot, height / 2.0, height / 2.0, palette.ink).tag("hud", 14);
        d.ellipse(dot, height / 2.0 - 4.0, height / 2.0 - 4.0, goods::load_color(look, &load))
            .tag("hud", 14);
    }

    /// The names over the other trucks in view.
    fn draw_names(&self, eyes: &Eyes, d: &mut DrawList) {
        let seen = look::grow(eyes.view, city::CELL);
        let p = eyes.look.palette;
        for at in self.here() {
            let pos = self.players[at].truck.pos;
            if at == eyes.at || !seen.contains(pos) {
                continue;
            }
            let name = self.name(at);
            let corner = pos - vec2(label_width(&name, 1) / 2.0, 44.0);
            label(d, corner, &name, 1, p.ink, p.ink_text, NAME_IDS + at as u32 * 2);
        }
    }

    /// The others: a dot each on `chart`, if they are on it.
    fn draw_others(&self, eyes: &Eyes, chart: &Chart, d: &mut DrawList) {
        let p = eyes.look.palette;
        for at in self.here().into_iter().filter(|&at| at != eyes.at) {
            let player = &self.players[at];
            if !chart.shows(player.truck.pos) {
                continue;
            }
            let dot = chart.pinned(player.truck.pos);
            let color = if self.seat_of(at).is_none() { p.ink_text } else { self.livery(at, &eyes.look, None).tones.roof };
            d.ellipse(dot, 3.5, 3.5, p.ink).tag("minimap", 9);
            d.ellipse(dot, 2.0, 2.0, color).tag("minimap", 9);
        }
    }

    /// At the bottom right: who the player is, how many are in and what the
    /// bank has.
    fn draw_bank(&self, eyes: &Eyes, d: &mut DrawList) {
        let p = eyes.look.palette;
        let (width, height) = (Self::CANVAS_SIZE.0 as f32, Self::CANVAS_SIZE.1 as f32);
        let players = self.seats.iter().filter(|seat| seat.member > 0).count();
        let plural = if players == 1 { "" } else { "S" };
        let text = format!("TRUCK {} - {players} PLAYER{plural} - BANK ${}", eyes.at + 1, self.bank);
        let corner = vec2(
            width - HUD_MARGIN - label_width(&text, HUD_SCALE),
            height - HUD_MARGIN - label_height(HUD_SCALE) * 2.0 - 8.0,
        );
        label(d, corner, &text, HUD_SCALE, p.ink, p.ink_text, 30);
    }
}

/// Seconds the HUD shows what the last delivery paid.
pub const PAID_SHOWN: f32 = 4.0;

/// The size of a HUD label round text of a scale: a pill, the text inside it
/// with half a glyph of room above and below and a whole one either side.
fn label_height(scale: u32) -> f32 {
    16.0 * scale as f32 + 2.0
}

fn label_width(text: &str, scale: u32) -> f32 {
    let glyphs = Names::begin(World::ACTIONS, Device::Keyboard).shown_len(text);
    (glyphs as f32 + 2.0) * 8.0 * scale as f32
}

/// A HUD label, tagged `hud:id` for its pill and `hud:id+1` for its text.
fn label(d: &mut DrawList, pos: Vec2, text: &str, scale: u32, ink: Color, paper: Color, id: u32) {
    let height = label_height(scale);
    let pill = Rect::new(pos.x, pos.y, label_width(text, scale), height);
    d.round_rect(pill, height / 2.0, ink).tag("hud", id);
    let glyph = 8.0 * scale as f32;
    let at = pos + vec2(glyph, (height - glyph) / 2.0 + scale as f32 / 2.0);
    d.text_scaled(at, text, scale, paper).tag("hud", id + 1);
}
