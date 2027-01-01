//! When Overgrove draws, and when it rests: less memory and no work while nobody is looking.
#[cfg(windows)]
use crate::win;
#[cfg(not(windows))]
use crate::mem as win;
use std::time::Instant;

/// What decides how often a picture is drawn.
#[derive(Clone, Copy)]
pub struct Now {
    /// The setting "Performance optimization".
    pub on: bool,
    pub front: bool,
    pub battery: bool,
    pub motion: bool,
    /// Seconds since the player did something or something moved for them.
    pub idle: f32,
}
/// Pictures a second. None: the picture stands still, and is only drawn again when something changes.
pub fn pace(n: Now, hz: f32) -> Option<f32> {
    if n.idle < 0.4 {
        return Some(if n.front { hz } else { 30.0 });
    }
    if !n.on {
        return Some(if n.front { 60.0 } else { 30.0 });
    }
    let (slow, still) = if n.battery { (0.4, 60.0) } else { (30.0, 300.0) };
    if !n.front || !n.motion || n.idle >= still {
        return None;
    }
    Some(if n.idle >= slow { 30.0 } else { 60.0 })
}

/// Hands memory back to Windows once a page has settled.
pub struct Scales {
    limit: f32,
    weighed: Instant,
    trimmed: Option<Instant>,
}
const LIMIT: f32 = 20.0;
impl Scales {
    pub fn new() -> Scales {
        Scales { limit: LIMIT, weighed: Instant::now(), trimmed: None }
    }
    /// Every so often while nothing is asked of us. `idle` as above.
    pub fn weigh(&mut self, idle: f32) {
        if self.weighed.elapsed().as_secs_f32() < 2.0 {
            return;
        }
        self.weighed = Instant::now();
        let mb = win::footprint();
        match self.trimmed.map(|t| t.elapsed().as_secs_f32()) {
            // What a page takes back within seconds it needs: taking it away again would only cost work.
            Some(t) if t < 6.0 => self.limit = LIMIT.max(mb * 1.25),
            t => {
                if idle < 4.0 {
                    self.limit = LIMIT;
                }
                if idle >= 2.0 && mb > self.limit && t.is_none_or(|t| t > 10.0) {
                    win::tidy();
                    win::trim();
                    self.trimmed = Some(Instant::now());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rests_by_the_rules() {
        let n = Now { on: true, front: true, battery: false, motion: true, idle: 5.0 };
        assert_eq!(pace(Now { idle: 0.1, ..n }, 144.0), Some(144.0));
        assert_eq!(pace(n, 144.0), Some(60.0));
        assert_eq!(pace(Now { idle: 31.0, ..n }, 144.0), Some(30.0));
        assert_eq!(pace(Now { idle: 301.0, ..n }, 144.0), None);
        // Behind another window it freezes, unless something is going on there.
        assert_eq!(pace(Now { front: false, ..n }, 144.0), None);
        assert_eq!(pace(Now { front: false, idle: 0.1, ..n }, 144.0), Some(30.0));
        assert_eq!(pace(Now { battery: true, ..n }, 144.0), Some(30.0));
        assert_eq!(pace(Now { battery: true, idle: 61.0, ..n }, 144.0), None);
        assert_eq!(pace(Now { motion: false, ..n }, 144.0), None);
        // Switched off, all is as it was before.
        assert_eq!(pace(Now { on: false, idle: 999.0, ..n }, 144.0), Some(60.0));
        assert_eq!(pace(Now { on: false, front: false, battery: true, ..n }, 144.0), Some(30.0));
    }
}
