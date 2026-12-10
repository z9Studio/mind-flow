//! Design tokens of the "Studio" look: deep graphite surfaces, hairline borders, glowing branches.

use gpui::{Hsla, rgb};

pub const BG: u32 = 0x000a_0c10;
pub const PANEL: u32 = 0x0011_141b;
pub const RAISED: u32 = 0x0018_1c26;
pub const LINE: u32 = 0x0026_2b3a;
pub const TEXT: u32 = 0x00e8_eaf0;
pub const MUTED: u32 = 0x008a_90a2;
pub const ACCENT: u32 = 0x007c_6cf0;
pub const DOT: u32 = 0x001d_2130;

/// One colour per top-level branch, repeating; a topic's own `color` index overrides it.
pub const BRANCHES: [u32; 6] = [
    0x008b_7cf6,
    0x003d_b9d3,
    0x00e3_ab3e,
    0x0041_c183,
    0x00e2_6fd3,
    0x005b_8def,
];

/// Priority chip colours for P0..P3.
pub const PRIORITY: [u32; 4] = [0x00ef_5350, 0x00f0_8c3c, 0x005b_8def, 0x008a_90a2];

#[must_use]
pub fn hex(c: u32) -> Hsla {
    rgb(c).into()
}

/// Colour of a topic: explicit palette index first, else the colour of its branch.
#[must_use]
pub fn topic_color(explicit: Option<u8>, branch: usize) -> Hsla {
    let i = explicit.map_or(branch, usize::from);
    hex(BRANCHES[i % BRANCHES.len()])
}
