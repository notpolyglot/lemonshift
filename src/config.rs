//! Settings persisted to ~/Library/Application Support/LemonShift/config.txt
//! as simple `key=value` lines (no serde, keeps the binary small).

use std::{fs, path::PathBuf};

/// How long the filter takes to fade out at the scheduled off time.
pub const FADE_OUT_MINUTES: f64 = 20.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Auto,
    On,
    Off,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub mode: Mode,
    /// Minutes after midnight when the filter turns on.
    pub on_min: u32,
    /// Minutes after midnight when the filter turns off.
    pub off_min: u32,
    /// Tint (0..=100) when the filter turns on.
    pub start: u32,
    /// Tint (0..=100) reached after the warm-up; also used for Always On.
    pub end: u32,
    /// Minutes to warm up from `start` to `end` (0 = straight to `end`).
    pub warmup_min: u32,
}

pub const MAX_WARMUP_MIN: u32 = 180;

impl Default for Config {
    fn default() -> Self {
        // 21:00 → 07:00, starting at 60% and warming to 85% over an hour.
        Self { mode: Mode::Auto, on_min: 21 * 60, off_min: 7 * 60, start: 60, end: 85, warmup_min: 60 }
    }
}

fn support_dir() -> PathBuf {
    let home = std::env::var_os("HOME").unwrap_or_default();
    PathBuf::from(home).join("Library/Application Support")
}

fn path() -> PathBuf {
    support_dir().join("LemonShift/config.txt")
}

/// The app used to be called BlueLight: copy its settings over once.
/// (Copy, never move: the original stays untouched.)
pub fn migrate_legacy() {
    let new = path();
    let old = support_dir().join("BlueLight/config.txt");
    if !new.exists() && old.exists() {
        if let Some(dir) = new.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::copy(old, new);
    }
}

impl Config {
    /// Returns the config and whether this is the first run (no file yet).
    pub fn load() -> (Self, bool) {
        let Ok(text) = fs::read_to_string(path()) else {
            return (Self::default(), true);
        };
        let mut c = Self::default();
        // Older files stored `strength` plus `start` as a percent of it.
        let mut old_strength = None;
        let mut has_end = false;
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "mode" => {
                    c.mode = match v {
                        "on" => Mode::On,
                        "off" => Mode::Off,
                        _ => Mode::Auto,
                    }
                }
                "on" => c.on_min = v.parse::<u32>().unwrap_or(c.on_min) % 1440,
                "off" => c.off_min = v.parse::<u32>().unwrap_or(c.off_min) % 1440,
                "strength" => old_strength = v.parse::<u32>().ok().map(|s| s.min(100)),
                "end" => {
                    has_end = true;
                    c.end = v.parse::<u32>().unwrap_or(c.end).min(100);
                }
                "start" => c.start = v.parse::<u32>().unwrap_or(c.start).min(100),
                "warmup" => {
                    c.warmup_min = v.parse::<u32>().unwrap_or(c.warmup_min).min(MAX_WARMUP_MIN)
                }
                _ => {}
            }
        }
        if let (Some(s), false) = (old_strength, has_end) {
            c.start = (s * c.start + 50) / 100;
            c.end = s;
        }
        (c, false)
    }

    pub fn save(&self) {
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let mode = match self.mode {
            Mode::Auto => "auto",
            Mode::On => "on",
            Mode::Off => "off",
        };
        let _ = fs::write(
            p,
            format!(
                "mode={mode}\non={}\noff={}\nstart={}\nend={}\nwarmup={}\n",
                self.on_min, self.off_min, self.start, self.end, self.warmup_min
            ),
        );
    }

    /// Tint 0.0 (no filter) ..= 100.0 for the given local time in minutes
    /// after midnight. Starts at `start` at `on_min`, moves to `end` over
    /// `warmup_min`, and fades out over `FADE_OUT_MINUTES` after `off_min`.
    pub fn tint(&self, now_min: f64) -> f64 {
        let (start, end) = (self.start as f64, self.end as f64);
        match self.mode {
            Mode::On => end,
            Mode::Off => 0.0,
            Mode::Auto => {
                let wrap = |x: f64| x.rem_euclid(1440.0);
                let mut window = wrap(self.off_min as f64 - self.on_min as f64);
                if window == 0.0 {
                    window = 1440.0; // same on/off time = always on
                }
                let since_on = wrap(now_min - self.on_min as f64);
                let ramp = |m: f64| {
                    if self.warmup_min == 0 {
                        end
                    } else {
                        start + (end - start) * (m / self.warmup_min as f64).min(1.0)
                    }
                };
                if since_on < window {
                    ramp(since_on)
                } else {
                    // Fade out from wherever the ramp got to (it may not have
                    // reached `end` if the on-window is short).
                    let since_off = wrap(now_min - self.off_min as f64);
                    ramp(window) * (1.0 - since_off / FADE_OUT_MINUTES).max(0.0)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The original defaults these schedule tests were written against.
    fn base() -> Config {
        Config { mode: Mode::Auto, on_min: 21 * 60, off_min: 7 * 60, start: 35, end: 60, warmup_min: 90 }
    }

    #[test]
    fn defaults() {
        let c = Config::default();
        assert_eq!((c.on_min, c.off_min, c.start, c.end, c.warmup_min), (21 * 60, 7 * 60, 60, 85, 60));
        approx(c.tint(21.0 * 60.0), 60.0);
        approx(c.tint(21.0 * 60.0 + 30.0), 72.5);
        approx(c.tint(22.0 * 60.0), 85.0);
    }

    fn approx(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    #[test]
    fn schedule_overnight() {
        let c = base(); // 21:00 -> 07:00, 35 -> 60 over 90 min
        assert_eq!(c.tint(12.0 * 60.0), 0.0);
        assert_eq!(c.tint(20.0 * 60.0 + 59.0), 0.0);
        approx(c.tint(21.0 * 60.0), 35.0);
        approx(c.tint(21.0 * 60.0 + 45.0), 47.5);
        approx(c.tint(22.0 * 60.0 + 30.0), 60.0);
        approx(c.tint(3.0 * 60.0), 60.0);
        approx(c.tint(7.0 * 60.0 + 10.0), 30.0);
        assert_eq!(c.tint(8.0 * 60.0), 0.0);
    }

    #[test]
    fn schedule_daytime() {
        let c = Config { on_min: 9 * 60, off_min: 17 * 60, ..base() };
        assert_eq!(c.tint(8.0 * 60.0), 0.0);
        approx(c.tint(12.0 * 60.0), 60.0);
        assert_eq!(c.tint(20.0 * 60.0), 0.0);
    }

    #[test]
    fn short_window_fades_out_from_partial_level() {
        // On for 45 min: only gets halfway (47.5), then fades out from there.
        let c = Config { on_min: 22 * 60, off_min: 22 * 60 + 45, ..base() };
        approx(c.tint(22.0 * 60.0 + 45.0), 47.5);
        approx(c.tint(22.0 * 60.0 + 55.0), 23.75);
        assert_eq!(c.tint(23.0 * 60.0 + 30.0), 0.0);
    }

    #[test]
    fn custom_warmup() {
        let c = Config { start: 20, end: 80, warmup_min: 60, ..base() };
        approx(c.tint(21.0 * 60.0), 20.0);
        approx(c.tint(21.0 * 60.0 + 30.0), 50.0);
        approx(c.tint(22.0 * 60.0), 80.0);
        let instant = Config { warmup_min: 0, ..base() };
        approx(instant.tint(21.0 * 60.0), 60.0);
        let always = Config { mode: Mode::On, ..base() };
        approx(always.tint(12.0 * 60.0), 60.0);
    }
}
