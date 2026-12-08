//! Warms the screen by scaling each display's gamma table (public CoreGraphics
//! API — no overlay window, no GPU work). macOS automatically restores the
//! tables if this process exits.

use std::collections::HashMap;
use std::ffi::c_void;

type DisplayId = u32;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGGetActiveDisplayList(max: u32, displays: *mut DisplayId, count: *mut u32) -> i32;
    fn CGDisplayGammaTableCapacity(display: DisplayId) -> u32;
    fn CGGetDisplayTransferByTable(
        display: DisplayId,
        capacity: u32,
        red: *mut f32,
        green: *mut f32,
        blue: *mut f32,
        count: *mut u32,
    ) -> i32;
    fn CGSetDisplayTransferByTable(
        display: DisplayId,
        size: u32,
        red: *const f32,
        green: *const f32,
        blue: *const f32,
    ) -> i32;
    fn CGDisplayRestoreColorSyncSettings();
    pub fn CGDisplayRegisterReconfigurationCallback(
        callback: unsafe extern "C" fn(DisplayId, u32, *mut c_void),
        user_info: *mut c_void,
    ) -> i32;
}

pub const BEGIN_CONFIGURATION_FLAG: u32 = 1;

const NEUTRAL_K: f64 = 6500.0;
const WARMEST_K: f64 = 1200.0;

/// Maps a strength percentage (0..=100) to a colour temperature in Kelvin.
pub fn kelvin(strength: f64) -> f64 {
    NEUTRAL_K - (strength.clamp(0.0, 100.0) / 100.0) * (NEUTRAL_K - WARMEST_K)
}

/// Approximate RGB of a black body at `k` Kelvin (Tanner Helland's fit), 0..=1.
fn blackbody(k: f64) -> [f64; 3] {
    let t = k / 100.0;
    let r = if t <= 66.0 { 255.0 } else { 329.698727446 * (t - 60.0).powf(-0.1332047592) };
    let g = if t <= 66.0 {
        99.4708025861 * t.ln() - 161.1195681661
    } else {
        288.1221695283 * (t - 60.0).powf(-0.0755148492)
    };
    let b = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.5177312231 * (t - 10.0).ln() - 305.0447927307
    };
    [r, g, b].map(|c| (c / 255.0).clamp(0.0, 1.0))
}

/// Channel multipliers, normalised so 6500K is exactly neutral.
fn multipliers(k: f64) -> [f32; 3] {
    let n = blackbody(NEUTRAL_K);
    let c = blackbody(k);
    [0, 1, 2].map(|i| (c[i] / n[i]).min(1.0) as f32)
}

struct Table {
    rgb: [Vec<f32>; 3],
}

fn read_table(d: DisplayId) -> Table {
    let cap = unsafe { CGDisplayGammaTableCapacity(d) }.max(2);
    let mut rgb = [vec![0f32; cap as usize], vec![0f32; cap as usize], vec![0f32; cap as usize]];
    let mut n = 0u32;
    let [r, g, b] = &mut rgb;
    let err = unsafe {
        CGGetDisplayTransferByTable(d, cap, r.as_mut_ptr(), g.as_mut_ptr(), b.as_mut_ptr(), &mut n)
    };
    if err != 0 || n < 2 {
        // Fall back to a linear ramp.
        let ramp: Vec<f32> = (0..256).map(|i| i as f32 / 255.0).collect();
        return Table { rgb: [ramp.clone(), ramp.clone(), ramp] };
    }
    for ch in &mut rgb {
        ch.truncate(n as usize);
    }
    Table { rgb }
}

fn active_displays() -> Vec<DisplayId> {
    let mut ids = [0u32; 16];
    let mut n = 0u32;
    if unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut n) } != 0 {
        return Vec::new();
    }
    ids[..n as usize].to_vec()
}

pub struct Gamma {
    /// Each display's original (calibrated) table, captured before we touch it.
    originals: HashMap<DisplayId, Table>,
    active: bool,
}

impl Gamma {
    pub fn new() -> Self {
        unsafe { CGDisplayRestoreColorSyncSettings() };
        Self { originals: HashMap::new(), active: false }
    }

    /// Apply a filter of `strength` percent (0 = off) to all active displays.
    pub fn apply(&mut self, strength: f64) {
        if strength < 0.5 {
            if self.active {
                self.restore();
            }
            return;
        }
        let m = multipliers(kelvin(strength));
        for d in active_displays() {
            let t = self.originals.entry(d).or_insert_with(|| read_table(d));
            let [r, g, b] = [0, 1, 2].map(|i| t.rgb[i].iter().map(|v| v * m[i]).collect::<Vec<_>>());
            unsafe {
                CGSetDisplayTransferByTable(d, r.len() as u32, r.as_ptr(), g.as_ptr(), b.as_ptr())
            };
        }
        self.active = true;
    }

    /// Restore ColorSync defaults and forget cached tables (call after a
    /// display change so new/reconfigured displays are re-read cleanly).
    pub fn restore(&mut self) {
        unsafe { CGDisplayRestoreColorSyncSettings() };
        self.originals.clear();
        self.active = false;
    }
}
