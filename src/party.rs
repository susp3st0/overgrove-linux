//! The New Year look: gold in versions 0.2.0 to 0.2.2, and the Lunar New Year's red for a week on either side of it.
//! Everything that flies is one small cube in many colours, so it costs no pictures and hardly any memory.
#[cfg(windows)]
use crate::{life::share, math::*, win, world::Mesh};
#[cfg(not(windows))]
use crate::{life::share, math::*, when as win, world::Mesh};
use std::{sync::OnceLock, time::{Instant, SystemTime, UNIX_EPOCH}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    Gold,
    Lunar,
}
const DAY: i64 = 86_400;
/// Days since 1970.
fn day(y: i64, m: i64, d: i64) -> i64 {
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    y * 365 + y / 4 - y / 100 + y / 400 + (m * 153 + 2) / 5 + d - 1 - 719_468
}
/// Seconds on the player's own clock. OVERGROVE_NOW sets it for tests.
pub fn now() -> i64 {
    static SET: OnceLock<Option<(i64, Instant)>> = OnceLock::new();
    if let Some((at, since)) = SET.get_or_init(|| Some((std::env::var("OVERGROVE_NOW").ok()?.parse().ok()?, Instant::now()))) {
        return at + since.elapsed().as_secs() as i64;
    }
    let t = SystemTime::now();
    let [y, m, d, h, n] = win::local(t).map(i64::from);
    day(y, m, d) * DAY + h * 3600 + n * 60 + t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64 % 60)
}
pub fn look(version: [u16; 3], now: i64) -> Option<Look> {
    let lunar = day(2027, 2, 6);
    if (lunar - 7..=lunar + 7).contains(&now.div_euclid(DAY)) {
        Some(Look::Lunar)
    } else {
        ([0, 2, 0]..=[0, 2, 2]).contains(&version).then_some(Look::Gold)
    }
}
impl Look {
    pub fn key(self) -> &'static str {
        if self == Look::Gold { "gold" } else { "lunar" }
    }
    /// Seconds until midnight, less than none after it.
    fn left(self, now: i64) -> i64 {
        (if self == Look::Gold { day(2027, 1, 1) } else { day(2027, 2, 6) }) * DAY - now
    }
    /// The countdown in the last day, and the wish on the day itself.
    pub fn words(self, now: i64) -> Option<String> {
        let left = self.left(now);
        let (name, wish) = if self == Look::Gold { ("2027", "Happy New Year 2027!") } else { ("Lunar New Year", "Happy Lunar New Year!") };
        let minutes = (left + 59) / 60;
        Some(match left {
            61..=DAY if minutes >= 60 => format!("{name} in {} h {} min", minutes / 60, minutes % 60),
            61..=DAY => format!("{name} in {minutes} min"),
            1..=60 => format!("{name} in {left}"),
            _ if (-DAY + 1..=0).contains(&left) => wish.into(),
            _ => return None,
        })
    }
    /// The big fireworks: three minutes from midnight.
    pub fn show(self, now: i64) -> bool {
        (-180..=0).contains(&self.left(now))
    }
    /// The last minute and the show are drawn even when nobody touches anything.
    pub fn awake(self, now: i64) -> bool {
        (-180..=61).contains(&self.left(now))
    }
    fn colours(self) -> [V3; 4] {
        match self {
            Look::Gold => [[1.0, 0.62, 0.16], [1.0, 0.9, 0.66], [0.95, 0.97, 1.0], [0.42, 0.62, 1.0]],
            Look::Lunar => [[1.0, 0.07, 0.04], [1.0, 0.6, 0.1], [1.0, 0.25, 0.05], [1.0, 0.42, 0.5]],
        }
    }
}

/// A cube: where, how large and turned, and its colour.
pub type Bit = (M4, [f32; 4]);
fn tint(c: V3, a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}
/// Rockets behind the island, each bursting into a ball of sparks.
pub fn fireworks(look: Look, clock: f32, show: bool) -> Vec<Bit> {
    const RISE: f32 = 0.9;
    const LIFE: f32 = 1.9;
    let (count, every) = if show { (8, 3.4) } else { (3, 7.5) };
    let mut out = vec![];
    for k in 0..count {
        let t = clock + k as f32 * every / count as f32;
        let (seed, t) = ((t / every) as u32 * 97 + k * 7919, t % every);
        let [a, b, c, d] = [0, 1, 2, 3].map(|n| share(seed + n * 31));
        let across = (a - 0.5) * 78.0;
        let at = [16.0 + across * 0.91, -6.0 + b * 11.0, -62.0 + across * 0.4];
        let colours = look.colours();
        let main = colours[(c * 3.99) as usize];
        if t < RISE {
            let down = (1.0 - t / RISE).powi(2) * 26.0;
            for n in 0..3 {
                let size = 0.5 - n as f32 * 0.12;
                out.push((scale(size, size * 1.6, size) * shift([at[0], at[1] - down - n as f32 * 0.9, at[2]]), tint(colours[1], 1.0 - n as f32 * 0.3)));
            }
            continue;
        }
        let t = t - RISE;
        if t > LIFE {
            continue;
        }
        let (reach, k) = ((6.5 + d * 3.5) * (1.0 - (-2.8 * t).exp()), t / LIFE);
        const SPARKS: i32 = 44;
        for n in 0..SPARKS {
            // Evenly over a ball.
            let y = 1.0 - (n as f32 + 0.5) * 2.0 / SPARKS as f32;
            let (ring, turned) = ((1.0 - y * y).sqrt(), n as f32 * 2.399_963);
            let p = [at[0] + ring * turned.cos() * reach, at[1] + y * reach - t * t * 1.3, at[2] + ring * turned.sin() * reach];
            let size = 0.62 * (1.0 - k * 0.6);
            let colour = if n % 4 == 0 { colours[1] } else { main };
            out.push((scale(size, size, size) * shift(p), tint(colour, 1.0 - k * k)));
        }
    }
    out
}
/// Paper lanterns that rise around the island.
pub fn lanterns(look: Look, clock: f32) -> Vec<Bit> {
    let (paper, rim) = if look == Look::Gold { ([1.0, 0.52, 0.14], [0.5, 0.2, 0.05]) } else { ([0.86, 0.05, 0.03], [1.0, 0.6, 0.12]) };
    (0..14u32)
        .flat_map(|k| {
            let [a, b, c] = [0, 1, 2].map(|n| share(k * 3 + n + 4000));
            const HIGH: f32 = 38.0;
            let up = (clock * (0.35 + c * 0.25) + a * HIGH) % HIGH;
            // Behind the island and beside it, never between it and the player's eye.
            let (way, far) = (4.7 + b * 2.4, 15.0 + a * 13.0);
            let at = [way.cos() * far + (clock * 0.2 + b * 6.0).sin(), up - 16.0, way.sin() * far];
            let here = up.min(HIGH - up).min(1.0);
            let flicker = 0.93 + 0.07 * (clock * 5.0 + a * 40.0).sin();
            let turned = turn((clock * 0.6 + b * 9.0).sin() * 5.0, a * 90.0, 0.0);
            let part = move |w: f32, h: f32, y: f32| scale(w * here, h * here, w * here) * shift([0.0, y * here, 0.0]) * turned * shift(at);
            [(part(0.95, 1.0, 0.0), tint(paper.map(|v| v * flicker), 1.0)), (part(0.6, 0.18, 0.58), tint(rim, 1.0)), (part(0.6, 0.18, -0.58), tint(rim, 1.0))]
        })
        .collect()
}
/// A pointed hat of five steps on a head this wide. `head` measures in pixels, from the middle of the crown.
pub fn hat(look: Look, wide: f32, head: M4) -> [Bit; 6] {
    let c = look.colours();
    let other = if look == Look::Gold { [0.03, 0.06, 0.22] } else { c[1] };
    [0, 1, 2, 3, 4, 5].map(|n| {
        let k = n as f32;
        let (w, h) = if n == 5 { (wide * 0.26, wide * 0.26) } else { (wide * (0.8 - k * 0.15), wide * 0.17) };
        let colour = if n == 5 { c[2] } else if n % 2 == 0 { c[0] } else { other };
        (scale(w, h, w) * shift([0.0, wide * 0.17 * (k + 0.5) + 0.5, 0.0]) * head, tint(colour.map(|v| v * 0.75), 1.0))
    })
}
/// Out of the portal when it lights. `t` runs in seconds.
pub fn confetti(look: Look, t: f32, [x, y, z]: V3) -> impl Iterator<Item = Bit> {
    let c = look.colours();
    (0..90u32).filter_map(move |k| {
        let [a, b, d, e] = [0, 1, 2, 3].map(|n| share(k * 4 + n + 7000));
        let t = t - e * 0.25;
        let (way, fast) = (a * std::f32::consts::TAU, 1.5 + b * 4.5);
        let slow = (1.0 - (-1.6 * t).exp()) / 1.6;
        let at = [x + way.cos() * fast * slow, y + 1.5 + (4.0 + d * 7.0) * slow - 1.5 * t * t, z + 0.4 + way.sin().abs() * fast * slow];
        (t > 0.0 && at[1] > y).then(|| (scale(0.17, 0.03, 0.12) * turn(t * 300.0 * (a + 0.4), t * 200.0 * b, 0.0) * shift(at), tint(c[k as usize % 4], 1.0)))
    })
}
/// "2027" in blocks, its middle at 0, 0, 0.
pub fn number() -> Mesh {
    const TWO: [&str; 5] = ["###", "..#", "###", "#..", "###"];
    const ZERO: [&str; 5] = ["###", "#.#", "#.#", "#.#", "###"];
    const SEVEN: [&str; 5] = ["###", "..#", "..#", "..#", "..#"];
    let mut m = Mesh::default();
    for (n, digit) in [TWO, ZERO, TWO, SEVEN].iter().enumerate() {
        for (row, line) in digit.iter().enumerate() {
            for (col, _) in line.bytes().enumerate().filter(|c| c.1 == b'#') {
                m.cuboid([(n * 4 + col) as f32 - 7.5, 1.5 - row as f32, -0.5], [0.0; 3], [16.0; 3], 0, [0, 0, 16, 16], [0, 0, 16, 16]);
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comes_and_goes_on_the_right_days() {
        assert_eq!((day(1970, 1, 1), day(2027, 1, 1), day(2027, 2, 6)), (0, 20_819, 20_855));
        let at = |m, d| day(2027, m, d) * DAY;
        assert_eq!(look([0, 2, 0], at(1, 1) - 5), Some(Look::Gold));
        assert_eq!(look([0, 2, 2], at(1, 29) + DAY - 1), Some(Look::Gold));
        assert_eq!(look([0, 2, 3], at(1, 29)), None);
        assert_eq!((look([0, 2, 3], at(1, 30)), look([0, 9, 0], at(2, 13) + DAY - 1), look([0, 2, 3], at(2, 14))), (Some(Look::Lunar), Some(Look::Lunar), None));
        assert_eq!(look([0, 1, 12], at(1, 5)), None);
        let words = |left: i64| Look::Gold.words(at(1, 1) - left);
        assert_eq!(words(DAY + 1), None);
        assert_eq!(words(2 * 3600).as_deref(), Some("2027 in 2 h 0 min"));
        assert_eq!(words(61).as_deref(), Some("2027 in 2 min"));
        assert_eq!(words(60).as_deref(), Some("2027 in 60"));
        assert_eq!(words(0).as_deref(), Some("Happy New Year 2027!"));
        assert_eq!(words(-DAY), None);
        assert!(Look::Gold.show(at(1, 1)) && !Look::Gold.show(at(1, 1) - 1) && Look::Gold.awake(at(1, 1) - 60) && !Look::Gold.awake(at(1, 1) + 181));
    }
    #[test]
    fn nothing_flies_wild_and_the_show_stays_small() {
        for show in [false, true] {
            for n in 0..2000 {
                let bits = fireworks(Look::Gold, n as f32 * 0.37, show);
                assert!(bits.len() <= 8 * 44);
                assert!(bits.iter().all(|b| b.0.0.iter().flatten().all(|v| v.is_finite()) && (0.0..=1.0).contains(&b.1[3])));
            }
        }
    }
}
