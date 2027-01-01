//! One world and one camera behind every page.
//!
//! The rule that ties all motion together: change starts at the player's feet and travels outward as a ring.
//! Another instance rebuilds the ground along that ring, the wardrobe draws the ring in and builds a dressing
//! room out from the player instead, missing files arrive by minecart, and Play sends obsidian up through it to build a real portal.
use crate::{life::Fall, math::*, party::Look};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Home,
    Instances,
    Browse,
    Skins,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Idle,
    Build,
    Light,
    Enter,
    Inside,
}
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum PreviewPose {
    #[default]
    Idle,
    Walk,
    Run,
    Wave,
}
#[derive(Clone, Copy, PartialEq)]
enum Pose {
    Idle,
    Walk,
    Run,
    Build,
    Strike,
    Wave,
    Land,
    Show,
    Slump,
}

struct Spring {
    x: f32,
    to: f32,
    v: f32,
    k: f32,
    c: f32,
}
impl Spring {
    fn step(&mut self, h: f32) {
        self.v += (self.k * (self.to - self.x) - self.c * self.v) * h;
        self.x += self.v * h;
    }
}
macro_rules! springs {
    ($($n:ident: $x:expr, $k:expr, $d:expr;)*) => {
        struct Springs { $($n: Spring,)* }
        impl Default for Springs {
            fn default() -> Self { Self { $($n: Spring { x: $x, to: $x, v: 0.0, k: $k, c: 2.0 * f32::sqrt($k) * $d },)* } }
        }
        impl Springs {
            fn step(&mut self, h: f32) { $(self.$n.step(h);)* }
            fn still(&self) -> bool { true $(&& self.$n.v.abs() < 0.03 && (self.$n.to - self.$n.x).abs() < 0.01)* }
            fn settle(&mut self) { $(self.$n.x = self.$n.to; self.$n.v = 0.0;)* }
        }
    };
}
springs! {
    dist: 60.0, 22.0, 1.0; yaw: -24.0, 22.0, 1.0; pitch: 22.0, 22.0, 1.0;
    tx: 0.5, 22.0, 1.0; ty: 1.5, 22.0, 1.0; tz: 0.0, 22.0, 1.0; sx: 0.17, 26.0, 1.0; sy: 0.0, 26.0, 1.0;
    face: -14.0, 60.0, 0.8; px: 0.5, 26.0, 1.0; pz: 0.5, 26.0, 1.0; hop: 0.0, 120.0, 0.7;
    reach: 0.0, 9.0, 1.0; room: -1.0, 36.0, 1.0; frame: 0.0, 30.0, 1.0; lit: 0.0, 10.0, 1.0; glow: 0.0, 14.0, 1.0; fill: 0.0, 16.0, 1.0;
    lx: 0.0, 60.0, 1.0; ly: 0.0, 60.0, 1.0;
}
/// Past every block on the island, treetops included.
const FAR: f32 = 48.0;
/// The same for the dressing room.
const ROOM: f32 = 16.0;
/// How long the curtain takes one way.
const CURTAIN: f32 = 0.2;
/// The blocks a whole install stacks up, and what they are made of.
const PILE: usize = 24;
pub const GOODS: [&str; 6] = ["stone_bricks", "oak_planks", "iron_block", "bricks", "gold_block", "diamond_block"];
/// Where the cart comes from, where it stops, and the line it runs on.
const FROM: f32 = 14.5;
const STOP: f32 = 3.0;
const LINE: f32 = -0.5;

/// The minecart on its way: in, unloading, and out again.
struct Cart {
    t: f32,
    load: usize,
    leaving: bool,
}

/// The photo camera and pose. While it is here it takes over from the page.
#[derive(Default)]
pub struct Cam {
    pub room: bool,
    pub pose: usize,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub hour: Option<f32>,
    pub sky: Option<Option<Fall>>,
    /// The first free height of every column of the island, so the camera stays out of the ground.
    pub tops: Vec<i8>,
}
impl Cam {
    /// Turns round the player and comes closer, never past the walls of the room or under the ground.
    pub fn turn(&mut self, [yaw, pitch]: [f32; 2], nearer: f32) {
        self.yaw += yaw;
        self.pitch += pitch;
        self.dist += nearer;
        if self.room {
            (self.yaw, self.pitch, self.dist) = (self.yaw.clamp(-35.0, 35.0), self.pitch.clamp(-2.0, 28.0), self.dist.clamp(5.0, 9.5));
        } else {
            (self.pitch, self.dist) = (self.pitch.clamp(0.0, 55.0), self.dist.clamp(4.0, 18.0));
        }
    }
    /// How far the eye can be from its mark before something solid is in the way.
    fn clear(&self, mark: V3, way: V3) -> f32 {
        let mut d = 0.5;
        while d < self.dist {
            let p = [0, 1, 2].map(|i| mark[i] + way[i] * d);
            let [x, z] = [p[0], p[2]].map(|v| v.floor() as i32 + 16);
            let top = (!self.room && (0..33).contains(&x) && (0..33).contains(&z)).then(|| self.tops.get((z * 33 + x) as usize)).flatten();
            if top.is_some_and(|t| p[1] < *t as f32 + 0.25) {
                return (d - 0.25).max(2.5);
            }
            d += 0.25;
        }
        self.dist
    }
}

pub struct Scene {
    pub page: Page,
    pub photo: Option<Cam>,
    /// Part of the view being drawn for a large picture: half width, half height and centre, in tangents.
    pub crop: Option<[f32; 4]>,
    pub act: Act,
    pub progress: f32,
    pub motion: bool,
    pub hour: f32,
    pub pointer: [f32; 2],
    pub turn: f32,
    pub size: [f32; 2],
    pub clock: f32,
    pub biome: String,
    pub biome_style: String,
    pub slim: bool,
    /// Holds the player still, to paint on.
    pub hold: bool,
    pub preview_pose: PreviewPose,
    pub preview_paused: bool,
    preview_clock: f32,
    pub island_edit: bool,
    pub orbit_yaw: f32,
    pub orbit_pitch: f32,
    pub orbit_dist: f32,
    pub orbit_target: [f32; 3],
    pub spawn: [f32; 3],
    /// The world being swept away, while it is still visible.
    pub old: Option<String>,
    wave: f32,
    /// The curtain is wanted closed. It is at 1, and past that it has been closed for a moment.
    pub closing: bool,
    pub curtain: f32,
    /// How much of an install is here. None when nothing is being installed.
    pub loading: Option<f32>,
    cart: Option<Cart>,
    /// How long ago each block left the cart.
    pile: Vec<f32>,
    /// The track is laid at 1. The pile shrinks away with it.
    track: f32,
    s: Springs,
    pose: Pose,
    pose_for: f32,
    act_for: f32,
    joints: [f32; 12],
    cape_angle: f32,
    fresh: bool,
    // What the renderer reads.
    pub now_ring: [f32; 2],
    pub old_ring: [f32; 2],
    pub eye: V3,
    pub eye_turn: [f32; 2],
    pub limbs: [M4; 6],
    pub cape: M4,
    pub tool: Option<M4>,
    pub player_visible: bool,
    pub built: f32,
    pub lit: f32,
    pub glow: f32,
    pub fill: f32,
    /// How far Minecraft's textures have spread over the bare clay.
    pub painted: f32,
    /// What should be falling, and what still is and how much.
    pub weather: Option<Fall>,
    pub falling: (Fall, f32),
    pub animals: bool,
    /// The trophies to stand on the island, a bit each.
    pub trophies: u16,
    /// The New Year look, and whether it is midnight.
    pub party: Option<(Look, bool)>,
    /// Whether there is room for the number in the sky over Home.
    pub number: bool,
    /// Seconds since the portal was lit.
    pub confetti: f32,
}

impl Scene {
    pub fn new(biome: &str, motion: bool) -> Scene {
        let i = shift([0.0; 3]);
        Scene {
            page: Page::Home, act: Act::Idle, progress: 0.0, motion, hour: 12.0, pointer: [0.0; 2], turn: 0.0, size: [1280.0, 800.0], clock: 0.0,
            photo: None, crop: None, biome: biome.into(), biome_style: biome.into(), slim: false, hold: false, preview_pose: PreviewPose::Idle, preview_paused: false, preview_clock: 0.4, island_edit: false, orbit_yaw: -35.0, orbit_pitch: 28.0, orbit_dist: 48.0, orbit_target: [0.5, 0.5, 0.0], spawn: [0.5, 0.0, 0.5], old: None, wave: 1e3, closing: false, curtain: 0.0, loading: None, cart: None, pile: vec![], track: 0.0, s: Springs::default(), pose: Pose::Idle, pose_for: 0.0, act_for: 0.0, joints: [0.0; 12], cape_angle: 9.0, fresh: true,
            now_ring: [0.0, -10.0], old_ring: [0.0, 1e3], eye: [0.0; 3], eye_turn: [0.0; 2], limbs: [i; 6], cape: i, tool: None, player_visible: true, built: 0.0, lit: 0.0, glow: 0.0, fill: 0.0, painted: 0.0, weather: None, falling: (Fall::Rain, 0.0), animals: true, trophies: 0, party: None, number: true, confetti: 99.0,
        }
    }

    /* ---------- time of day: the player's own clock ---------- */
    pub fn sun_up(&self) -> f32 {
        ((self.hour - 6.0) / 12.0 * std::f32::consts::PI).sin()
    }
    pub fn day(&self) -> f32 {
        (self.sun_up() * 2.4 + 0.55).clamp(0.0, 1.0)
    }
    pub fn dusk(&self) -> f32 {
        (1.0 - self.sun_up().abs() * 2.8).max(0.0)
    }

    pub fn wardrobe(&self) -> bool {
        self.photo.as_ref().map_or(self.page == Page::Skins, |c| c.room)
    }
    /// How far the dressing room has been built, for the shader, and as a part of the whole.
    pub fn room_ring(&self) -> f32 {
        self.s.room.x
    }
    pub fn room(&self) -> f32 {
        (self.s.room.x / ROOM).clamp(0.0, 1.0)
    }
    /// The curtain hangs, so a new skin can be put on behind it.
    pub fn booth(&self) -> bool {
        self.motion && self.wardrobe() && self.act == Act::Idle && self.room() > 0.9
    }
    /// Where each fold of the curtain hangs, and how much of its length is let down.
    pub fn folds(&self) -> impl Iterator<Item = M4> + '_ {
        let hung = ((self.room() - 0.8) * 5.0).clamp(0.0, 1.0);
        (0..6).filter(move |_| hung > 0.0).map(move |i| {
            let v = (self.curtain.min(1.0) * 1.2 - (i as f32 - 2.5).abs() * 0.08).clamp(0.0, 1.0);
            let down = hung * (0.12 + 0.88 * v * v * (3.0 - 2.0 * v));
            scale(1.0, down, 1.0) * shift([self.spawn[0] - 1.5 + i as f32 * 0.5, self.spawn[1] + 3.0, self.spawn[2] + 0.9 + (i % 2) as f32 * 0.07])
        })
    }
    fn act_out(&mut self, p: Pose, seconds: f32) {
        self.pose = p;
        self.pose_for = seconds;
    }
    pub fn go(&mut self, page: Page) {
        if page != self.page {
            self.page = page;
            self.turn = 0.0;
            if page == Page::Skins {
                self.act_out(Pose::Wave, 1.3);
            }
        }
    }
    pub fn set_spawn(&mut self, block: Option<[i32; 3]>) {
        self.spawn = block.map_or([0.5, 0.0, 0.5], |[x, y, z]| [x as f32 + 0.5, (y + 1) as f32, z as f32 + 0.5]);
        if self.act == Act::Idle {
            self.s.px.to = self.spawn[0];
            self.s.pz.to = self.spawn[2];
        }
    }
    pub fn set_biome(&mut self, biome: &str) {
        if biome == self.biome {
            return;
        }
        let last = std::mem::replace(&mut self.biome, biome.into());
        if self.motion && !self.fresh {
            self.old = Some(last);
            self.wave = -2.0;
            self.s.hop.v = 5.2;
            self.act_out(Pose::Land, 0.28);
        }
    }
    pub fn act(&mut self, act: Act) {
        if act == self.act {
            return;
        }
        let s = &mut self.s;
        match act {
            Act::Build => (s.px.to, s.pz.to) = (0.2, 1.4),
            Act::Light => {
                s.frame.to = 1.0;
                s.lit.to = 1.0;
                (s.px.to, s.pz.to) = (0.6, -1.1);
            }
            Act::Enter | Act::Inside => {
                s.frame.to = 1.0;
                s.lit.to = 1.0;
                s.glow.to = 1.0;
                (s.px.to, s.pz.to) = (1.0, -2.6);
            }
            // Home again: out of the portal, which then falls apart behind the player.
            Act::Idle => {
                (s.lit.to, s.glow.to, s.fill.to) = (0.0, 0.0, 0.0);
                (s.px.to, s.pz.to) = (self.spawn[0], self.spawn[2]);
            }
        }
        let was = std::mem::replace(&mut self.act, act);
        self.act_for = 0.0;
        match act {
            Act::Light => {
                self.confetti = -0.7; // when the spark lands
                self.act_out(Pose::Strike, 0.8);
            }
            Act::Idle if was == Act::Build => self.act_out(Pose::Slump, 1.1), // it did not work out
            Act::Idle => self.act_out(Pose::Land, 0.35),
            _ => {}
        }
    }
    /// How far the visible portal is behind the real progress. Used so nothing is lit before it stands.
    pub fn portal_stands(&self) -> bool {
        self.s.frame.x > 0.97
    }
    pub fn act_seconds(&self) -> f32 {
        self.act_for
    }

    fn aim(&mut self) {
        let narrow = self.size[0] < 1150.0;
        let (sx, sy, sz) = (self.spawn[0] - 0.5, self.spawn[1], self.spawn[2] - 0.5);
        // dist, yaw, pitch, target x y z, shift right, shift up, reach
        let c = match (self.act, self.page) {
            (Act::Build, _) if self.loading.is_some() => [20.0, -14.0, 12.0, 2.6, 1.2, -1.6, 0.09, 0.0, FAR],
            (Act::Build | Act::Light, _) => [19.0, -30.0, 11.0, 1.0, 2.1, -1.6, 0.14, 0.0, FAR],
            (Act::Enter | Act::Inside, _) => [1.4, 0.0, 1.0, 1.0, 1.55, -3.2, 0.0, 0.0, FAR],
            (_, _) if self.island_edit => [self.orbit_dist, self.orbit_yaw, self.orbit_pitch, self.orbit_target[0], self.orbit_target[1], self.orbit_target[2], -0.15, 0.0, FAR],
            (_, Page::Home) => [if narrow { 66.0 } else { 60.0 }, -24.0, 13.0, 0.5 + sx, 0.2 + sy, sz, 0.19, -0.045, FAR],
            (_, Page::Instances) => [76.0, -52.0, 34.0, 0.5 + sx, -1.0 + sy, sz, 0.2, -0.08, FAR],
            // Close on the player from behind the shelf of things to add, the land running off to the right.
            (_, Page::Browse) => [if narrow { 60.0 } else { 34.0 }, 28.0, 20.0, 0.5 + sx, 0.4 + sy, 0.5 + sz, 0.34, -0.03, FAR],
            (_, Page::Skins) => [if self.hold { 9.4 } else { 12.5 }, 0.0, 7.0, 0.5 + sx, 0.86 + sy, 0.5 + sz, -0.19, 0.0, -1.0],
        };
        let s = &mut self.s;
        for (q, v) in [&mut s.dist, &mut s.yaw, &mut s.pitch, &mut s.tx, &mut s.ty, &mut s.tz, &mut s.sx, &mut s.sy, &mut s.reach].into_iter().zip(c) {
            q.to = v;
        }
        // Beside the pile while it grows, then over to the portal.
        if self.act == Act::Build {
            (s.px.to, s.pz.to) = if self.loading.is_some() { (-1.7, -1.6) } else { (0.2, 1.4) };
        }
        // The island makes way before the room is built, and the room before the island returns.
        let inside = self.page == Page::Skins && self.act == Act::Idle;
        s.reach.k = if inside { 30.0 } else { 9.0 };
        s.reach.c = 2.0 * s.reach.k.sqrt();
        s.room.to = if inside && self.old.is_none() && (s.reach.x < 8.0 || !self.motion) { ROOM } else { -1.0 };
        if !inside && s.room.x > 6.0 && self.motion {
            s.reach.to = -1.0;
        }
        s.face.to = match (self.act, self.page) {
            (Act::Build, _) if self.loading.is_some() => 100.0,
            (Act::Build, _) => 150.0,
            (Act::Light | Act::Enter | Act::Inside, _) => 180.0,
            (_, Page::Home) => -14.0,
            (_, Page::Instances) => -40.0,
            (_, Page::Browse) => 4.0,
            _ => self.turn,
        };
    }

    /// The textures are here. At the start they simply are; later they travel out from the player's feet.
    pub fn paint(&mut self, now: bool) {
        self.painted = if now || !self.motion { 1e3 } else { 0.01 };
    }
    pub fn step(&mut self, dt: f32) {
        if let Some(c) = &self.photo {
            self.hour = c.hour.unwrap_or(self.hour);
            self.weather = c.sky.unwrap_or(self.weather);
        }
        if self.painted > 0.0 && self.painted < 1e3 {
            self.painted += dt * (7.0 + self.painted * 1.1);
            if self.painted > 60.0 {
                self.painted = 1e3;
            }
        }
        self.aim();
        // One kind stops before the next begins. Frozen drops in the air would only look broken.
        let want = self.weather.filter(|_| self.motion && !self.wardrobe());
        if want == Some(self.falling.0) {
            self.falling.1 = (self.falling.1 + dt * 0.7).min(1.0);
        } else if self.falling.1 > 0.0 {
            self.falling.1 = (self.falling.1 - dt * 1.4).max(0.0);
        } else if let Some(f) = want {
            self.falling.0 = f;
        }
        if self.fresh {
            // The window opens on the camera's mark; the land grows in.
            self.fresh = false;
            self.s.settle();
            self.s.reach.x = if self.motion { 0.0 } else { self.s.reach.to };
        }
        [self.s.lx.to, self.s.ly.to] = if self.hold { [0.0; 2] } else { self.pointer };
        // The flame goes out before the frame comes apart.
        if self.act == Act::Idle && self.s.lit.x < 0.12 {
            self.s.frame.to = 0.0;
        }
        if self.act == Act::Build {
            self.s.frame.to = self.s.frame.to.max(self.progress.min(1.0));
        }
        if self.motion {
            let n = (dt / 0.008).ceil().max(1.0);
            for _ in 0..n as i32 {
                self.s.step(dt / n);
            }
            self.clock += dt;
            self.confetti += dt;
            if !self.preview_paused {
                self.preview_clock += dt;
            }
        } else {
            self.s.settle();
        }
        self.curtain = if self.closing { (self.curtain + dt / CURTAIN).min(1.6) } else { (self.curtain.min(1.0) - dt / CURTAIN).max(0.0) };
        self.deliver(dt);
        self.act_for += dt;
        self.pose_for -= dt;
        if self.old.is_some() {
            self.wave += dt * (14.0 + self.wave.max(0.0) * 1.5);
            if self.wave > FAR || !self.motion {
                self.old = None;
            }
        }
        let reach = self.s.reach.x;
        (self.now_ring, self.old_ring) = if self.old.is_some() { ([self.wave.min(reach), -10.0], [reach, self.wave + 1.0]) } else { ([reach, -10.0], [0.0, 1e3]) };
        (self.built, self.lit, self.glow) = (self.s.frame.x.clamp(0.0, 1.0), self.s.lit.x.clamp(0.0, 1.0), self.s.glow.x.clamp(0.0, 1.0));
        self.fill = self.s.fill.x.clamp(0.0, 1.0);
        if self.act == Act::Enter {
            if self.s.dist.x < 3.4 {
                self.s.fill.to = 1.0;
            }
            if self.s.fill.x > 0.97 {
                self.act = Act::Inside;
            }
        }
        self.pose_player(if self.motion { dt } else { 1.0 });
        self.place_camera();
    }

    fn pose_player(&mut self, dt: f32) {
        let s = &self.s;
        let (dx, dz) = (s.px.v, s.pz.v);
        let moving = dx.hypot(dz) > 0.35;
        let pose = if self.pose_for > 0.0 {
            self.pose
        } else if moving && (self.act != Act::Idle || self.page == Page::Home) {
            Pose::Walk
        } else if self.act == Act::Build {
            Pose::Build
        } else if self.wardrobe() && !self.hold {
            match self.preview_pose {
                PreviewPose::Idle => Pose::Show,
                PreviewPose::Walk => Pose::Walk,
                PreviewPose::Run => Pose::Run,
                PreviewPose::Wave => Pose::Wave,
            }
        } else if self.wardrobe() {
            Pose::Show
        } else {
            Pose::Idle
        };
        let t = if !self.motion || self.hold {
            0.4
        } else if self.wardrobe() {
            self.preview_clock
        } else {
            self.clock
        };
        let look = [s.lx.x, s.ly.x];
        let (breathe, shift_, q) = ((t * 1.6).sin(), (t * 0.37).sin(), (t * 9.2).sin());
        // head x y z, right arm x z, left arm x z, right leg, left leg, body y, body lean, height
        let mut p = [look[1] * 22.0, look[0] * 42.0, shift_ * 1.5, breathe * 1.2, 3.0 + breathe, -breathe * 1.2, -3.0 - breathe, 0.0, 0.0, shift_ * 3.0, 0.0, 0.0];
        match pose {
            Pose::Idle => {}
            Pose::Walk => p = [2.0, 0.0, 0.0, q * 38.0, 3.0, -q * 38.0, -3.0, -q * 36.0, q * 36.0, q * 4.0, 3.0, (t * 9.2).cos().abs() * 0.05],
            Pose::Run => {
                let r = (t * 14.5).sin();
                p = [4.0, 0.0, 0.0, r * 58.0, 6.0, -r * 58.0, -6.0, -r * 56.0, r * 56.0, r * 6.0, 10.0, (t * 14.5).cos().abs() * 0.1];
            }
            // Hands up, conducting the blocks into place.
            Pose::Build => {
                let q = (t * 3.1).sin();
                p = [-14.0, q * 10.0, 0.0, 132.0 + q * 14.0, 14.0 + q * 6.0, 132.0 - q * 14.0, -14.0 + q * 6.0, 0.0, 0.0, 0.0, -4.0, 0.0];
            }
            Pose::Strike => p = [12.0, 0.0, 0.0, 84.0 + (t * 15.0).sin() * 26.0, -8.0, 60.0, 10.0, -14.0, 10.0, 0.0, 9.0, 0.0],
            Pose::Wave => (p[3], p[4], p[2], p[9]) = (0.0, 158.0 + (t * 9.0).sin() * 15.0, 6.0, -5.0),
            Pose::Land => p = [8.0, p[1], 0.0, -30.0, 20.0, -30.0, -20.0, 26.0, -8.0, 0.0, 14.0, -0.12],
            Pose::Show => (p[0], p[1], p[2], p[4], p[6], p[9]) = (look[1] * 10.0, look[0] * 18.0, 0.0, 9.0, -9.0, 0.0),
            Pose::Slump => p = [28.0, (t * 7.0).sin() * 9.0, 0.0, 6.0, 4.0, 6.0, -4.0, 0.0, 0.0, 0.0, 9.0, 0.0],
        }
        // Photo poses come with their own turn of the arms.
        let mut inward = [0.0; 2];
        if let Some(c) = &self.photo {
            let q = crate::pose::joints(c.pose, t);
            p.copy_from_slice(&q[..12]);
            inward = [q[12], q[13]];
        }
        let k = 1.0 - (-dt * if self.photo.is_some() && self.photo.as_ref().is_some_and(|c| c.pose == 3) { 40.0 } else if matches!(pose, Pose::Walk | Pose::Run | Pose::Strike) { 20.0 } else { 9.0 }).exp();
        for (j, p) in self.joints.iter_mut().zip(p) {
            *j += (p - *j) * k;
        }
        let j = &self.joints;
        const PX: f32 = 1.8 / 32.0;
        let at = |x: f32, y: f32| shift([x * PX, y * PX, 0.0]);
        let px = scale(PX, PX, PX);
        let face = if let Some(c) = &self.photo {
            // A run only shows from the side.
            if c.pose == 3 { 45.0 } else { -10.0 }
        } else if self.act == Act::Idle && moving && self.page == Page::Home {
            dx.atan2(dz).to_degrees()
        } else {
            s.face.x
        };
        let base_y = if self.act == Act::Idle { self.spawn[1] } else { 0.0 };
        let root = turn(0.0, face, 0.0) * shift([s.px.x, base_y + s.hop.x.max(0.0) + j[11], s.pz.x]);
        let torso = turn(j[10], j[9], 0.0) * at(0.0, 12.0) * root;
        let arm = if self.slim { 5.5 } else { 6.0 };
        let arm_r = turn(-j[3], inward[0], -j[4]) * at(-arm, 10.0) * torso;
        self.limbs = [
            px * turn(j[0], j[1], j[2]) * at(0.0, 12.0) * torso,
            px * at(0.0, 6.0) * torso,
            px * arm_r,
            px * turn(-j[5], inward[1], -j[6]) * at(arm, 10.0) * torso,
            px * turn(-j[7], 0.0, -1.2) * at(-2.0, 12.0) * root,
            px * turn(-j[8], 0.0, 1.2) * at(2.0, 12.0) * root,
        ];
        let cape_target = match pose {
            Pose::Idle | Pose::Show | Pose::Wave => 9.0 + breathe * 2.0,
            Pose::Walk => 22.0 + (t * 9.2).sin().abs() * 8.0,
            Pose::Run => 38.0 + (t * 14.5).sin().abs() * 10.0,
            _ => 12.0,
        };
        let cape_target = match &self.photo {
            Some(c) => [9.0, 9.0, 52.0, 48.0, 8.0, 8.0, 34.0, 22.0][c.pose % 8],
            None => cape_target,
        };
        self.cape_angle += (cape_target - self.cape_angle) * k;
        self.cape = px * turn(self.cape_angle, 0.0, 0.0) * shift([0.0, 11.5 * PX, -2.8 * PX]) * torso;
        self.tool = (self.act == Act::Light).then(|| scale(0.55, 0.55, 0.55) * turn(0.0, 90.0, 40.0) * shift([0.0, -10.0 * PX, 5.0 * PX]) * arm_r);
        self.player_visible = self.act != Act::Inside && !(self.act == Act::Enter && s.pz.x < -2.45);
    }

    fn place_camera(&mut self) {
        let s = &self.s;
        if let Some(c) = &self.photo {
            let sat = if c.pose == 2 { 0.45 } else { 0.0 };
            let mark = [s.px.x, self.spawn[1] + 1.1 - sat, s.pz.x];
            let (yaw, pitch) = (c.yaw.to_radians(), c.pitch.to_radians());
            let way = [yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()];
            let d = c.clear(mark, way);
            self.eye = [0, 1, 2].map(|i| mark[i] + way[i] * d);
            self.eye[1] = self.eye[1].max(self.spawn[1] + 0.3);
            self.eye_turn = [-c.pitch, c.yaw];
            return;
        }
        let idle = (self.motion && self.act == Act::Idle && !self.wardrobe()) as i32 as f32;
        let yaw = (s.yaw.x + if self.wardrobe() { 0.0 } else { s.lx.x * 3.2 } + (self.clock * 0.16).sin() * 1.6 * idle).to_radians();
        let pitch = (s.pitch.x + s.ly.x * 1.6).to_radians();
        let d = s.dist.x;
        let span = 2.0 * d * HALF_TAN;
        let across = span * self.size[0] / self.size[1].max(1.0);
        self.eye = [
            s.tx.x - yaw.cos() * s.sx.x * across + yaw.sin() * pitch.cos() * d,
            s.ty.x + s.sy.x * span + pitch.sin() * d,
            s.tz.x + yaw.sin() * s.sx.x * across + yaw.cos() * pitch.cos() * d,
        ];
        self.eye_turn = [-pitch.to_degrees(), yaw.to_degrees()];
    }

    /// Which way the eye looks through a point of the window, each from -1 to 1.
    pub fn ray(&self, [x, y]: [f32; 2]) -> V3 {
        let m = turn(self.eye_turn[0], self.eye_turn[1], 0.0).0;
        let v = [x * HALF_TAN * self.size[0] / self.size[1].max(1.0), y * HALF_TAN, -1.0];
        [0, 1, 2].map(|c| (0..3).map(|r| v[r] * m[r][c]).sum())
    }
    pub fn project(&self, p: V3, ui_size: [f32; 2]) -> Option<[f32; 2]> {
        let m = turn(self.eye_turn[0], self.eye_turn[1], 0.0).0;
        let d = [p[0] - self.eye[0], p[1] - self.eye[1], p[2] - self.eye[2]];
        let cam = [0, 1, 2].map(|c| (0..3).map(|r| d[r] * m[c][r]).sum::<f32>());
        if cam[2] >= -0.05 {
            return None;
        }
        let aspect = ui_size[0] / ui_size[1].max(1.0);
        let ndc_x = cam[0] / (-cam[2] * HALF_TAN * aspect);
        let ndc_y = cam[1] / (-cam[2] * HALF_TAN);
        Some([(ndc_x + 1.0) * 0.5 * ui_size[0], (1.0 - ndc_y) * 0.5 * ui_size[1]])
    }
    /// Nothing nearer than this is ever in view, which lets a small depth buffer stay exact.
    pub fn near(&self) -> f32 {
        if let Some(c) = &self.photo {
            return (c.dist * 0.12).max(0.3);
        }
        ((self.s.dist.x - 1.0) * 0.35).max(0.2)
    }
    /// Only water, clouds and breathing are moving.
    pub fn calm(&self) -> bool {
        !self.photo.as_ref().is_some_and(|c| self.motion && matches!(c.pose, 1 | 3 | 7)) && !(0.001..999.0).contains(&self.painted) && self.act == Act::Idle && self.old.is_none() && !self.closing && self.curtain == 0.0 && self.loading.is_none() && self.track == 0.0 && self.pose_for < -0.5 && self.s.still()
    }

    /// Every block stands for a part of the files that is really here, so a slow download means a waiting track.
    fn deliver(&mut self, dt: f32) {
        let want = self.loading.map_or(0, |p| (p.clamp(0.0, 1.0) * PILE as f32) as usize);
        if !self.motion {
            self.track = self.loading.is_some() as i32 as f32;
            self.cart = None;
            self.pile = vec![1e3; want];
            return;
        }
        self.track = (self.track + if self.loading.is_some() { dt * 1.6 } else { -dt * 1.8 }).clamp(0.0, 1.0);
        self.pile.iter_mut().for_each(|t| *t += dt);
        if self.track == 0.0 {
            (self.cart, self.pile) = (None, vec![]);
        }
        let Some(c) = &mut self.cart else {
            if self.track == 1.0 && want > self.pile.len() {
                self.cart = Some(Cart { t: 0.0, load: (want - self.pile.len()).min(6), leaving: false });
            }
            return;
        };
        c.t += dt;
        if c.leaving {
            if c.t > 1.0 {
                self.cart = None;
            }
        } else if self.loading.is_none() || c.load == 0 && c.t > 1.7 {
            (c.leaving, c.t) = (true, 0.0);
        } else if c.load > 0 && c.t > 1.5 {
            // One block after another hops out.
            c.t -= 0.16;
            c.load -= 1;
            self.pile.push(0.0);
        }
    }
    fn cart_x(&self) -> Option<f32> {
        let c = self.cart.as_ref()?;
        let far = if c.leaving { c.t.min(1.0).powi(2) } else { (1.0 - c.t / 1.4).max(0.0).powi(3) };
        Some(STOP + (FROM - STOP) * far)
    }
    /// The cart: four walls, then its floor.
    pub fn cart(&self) -> Option<[M4; 5]> {
        let x = self.cart_x()?;
        let px = 1.0 / 16.0;
        let k = ((FROM - x) * 0.8).clamp(0.0, 1.0) * px;
        let to = scale(k, k, k) * shift([x, 0.1, LINE]);
        let wall = |yaw, x, z| turn(0.0, yaw, 0.0) * shift([x, 2.0, z]) * to;
        Some([wall(0.0, 0.0, 7.0), wall(180.0, 0.0, -7.0), wall(90.0, 9.0, 0.0), wall(270.0, -9.0, 0.0), turn(90.0, 0.0, 0.0) * shift([0.0, 1.0, 0.0]) * to])
    }
    pub fn rails(&self) -> impl Iterator<Item = M4> + '_ {
        (0..13).filter_map(|i| {
            let k = (self.track * 2.0 - i as f32 / 12.0).clamp(0.0, 1.0);
            (k > 0.0).then(|| scale(k, k, k) * shift([STOP - 0.5 + i as f32, 0.02, LINE]))
        })
    }
    /// What the cart carries and what it has brought, each with its place in `GOODS`.
    pub fn goods(&self) -> impl Iterator<Item = (usize, M4)> + '_ {
        let kind = |i: usize| (i * 5 + i / 6) % GOODS.len();
        let aboard = self.cart.as_ref().filter(|c| c.load > 0).and(self.cart_x()).map(|x| {
            let k = ((FROM - x) * 0.8).clamp(0.0, 1.0) * 0.62;
            (kind(self.pile.len()), scale(k, k, k) * shift([x, 0.72, LINE]))
        });
        let stacked = self.pile.iter().enumerate().map(move |(i, t)| {
            let u = (t / 0.55).min(1.0);
            let e = u * u * (3.0 - 2.0 * u);
            let k = (0.62 + 0.18 * e) * (self.track * 1.6 - (i % 6) as f32 * 0.1).clamp(0.0, 1.0);
            let to = [PORTAL[0] + ((i % 3) as f32 - 1.0) * 0.82, 0.42 + (i / 6) as f32 * 0.81, PORTAL[2] + (0.5 - (i / 3 % 2) as f32) * 0.82];
            let at = mix([STOP, 0.72, LINE], to, e);
            (kind(i), scale(k, k, k) * turn(0.0, 90.0 * (1.0 - e), 0.0) * shift([at[0], at[1] + (u * std::f32::consts::PI).sin() * 1.7, at[2]]))
        });
        aboard.into_iter().chain(stacked).filter(|g| g.1.0[0][0].abs() + g.1.0[0][2].abs() > 0.001)
    }

    /// The portal's fourteen blocks, in the order a player would lay them: base, both sides, top.
    pub fn portal_blocks(&self) -> impl Iterator<Item = M4> + '_ {
        const AT: [[f32; 2]; 14] = [[-0.5, 0.], [0.5, 0.], [-1.5, 0.], [1.5, 0.], [-1.5, 1.], [1.5, 1.], [-1.5, 2.], [1.5, 2.], [-1.5, 3.], [1.5, 3.], [-1.5, 4.], [1.5, 4.], [-0.5, 4.], [0.5, 4.]];
        AT.iter().enumerate().filter_map(|(i, p)| {
            let u = ((self.built * 17.0 - i as f32) / 3.0).clamp(0.0, 1.0);
            if u <= 0.0 {
                return None;
            }
            let (e, a) = (1.0 - (1.0 - u).powi(3), i as f32 * 2.4);
            let (l, k) = (1.0 - e, 0.35 + 0.65 * (u * 3.0).min(1.0));
            Some(scale(k, k, k) * turn(270.0 * l, 180.0 * l, 0.0) * shift([p[0] + a.cos() * 4.5 * l + PORTAL[0], p[1] - 0.5 + (e * std::f32::consts::PI).sin() * 2.6 - l * 1.5 + PORTAL[1], (2.5 + a.sin() * 4.0) * l + PORTAL[2]]))
        })
    }
}
pub const PORTAL: V3 = [1.0, 0.02, -3.5];
/// Half of a 24 degree field of view.
pub const HALF_TAN: f32 = 0.212_556_56;

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing is stacked that isn't here yet, everything that is here arrives, and it all goes away at the end.
    #[test]
    fn files_arrive_by_minecart() {
        for motion in [true, false] {
            let mut s = Scene::new("forest", motion);
            let run = |s: &mut Scene, seconds: i32| (0..seconds * 60).for_each(|_| s.step(1.0 / 60.0));
            s.loading = Some(0.5);
            run(&mut s, 20);
            assert!(s.pile.len() == PILE / 2 && s.goods().count() == PILE / 2 && s.rails().count() == 13 && s.cart().is_none() && !s.calm());
            s.loading = Some(1.0);
            run(&mut s, 20);
            assert_eq!(s.pile.len(), PILE);
            s.loading = None;
            run(&mut s, 5);
            assert!(s.goods().count() + s.rails().count() == 0 && s.cart().is_none() && s.calm());
        }
    }

    /// The dressing room and the island take turns: whichever is not on show has gone completely.
    #[test]
    fn the_room_comes_and_goes() {
        for motion in [true, false] {
            let mut s = Scene::new("forest", motion);
            let run = |s: &mut Scene, page, frames| {
                s.go(page);
                (0..frames).for_each(|_| s.step(1.0 / 60.0));
            };
            let frames = if motion { 150 } else { 3 };
            run(&mut s, Page::Skins, frames);
            assert!(s.room() == 1.0 && s.now_ring[0] <= 0.0 && s.booth() == motion && s.folds().count() == 6);
            run(&mut s, Page::Home, frames);
            assert!(s.room() == 0.0 && s.now_ring[0] > 30.0 && !s.booth() && s.folds().count() == 0);
        }
    }
}
