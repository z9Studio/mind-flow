//! Design tokens of the "Studio" look: deep graphite surfaces, hairline borders, glowing branches.

#![allow(clippy::must_use_candidate)]

use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{Hsla, rgb};

static LIGHT: AtomicBool = AtomicBool::new(false);

/// Switches the whole Studio palette; call from the main thread before re-rendering.
pub fn set_light(light: bool) {
    LIGHT.store(light, Ordering::Relaxed);
}

fn pick(dark: u32, light: u32) -> Hsla {
    rgb(if LIGHT.load(Ordering::Relaxed) {
        light
    } else {
        dark
    })
    .into()
}

pub fn bg() -> Hsla {
    pick(0x000a_0c10, 0x00f4_f6fa)
}
pub fn panel() -> Hsla {
    pick(0x0011_141b, 0x00ff_ffff)
}
pub fn raised() -> Hsla {
    pick(0x0018_1c26, 0x00ee_f1f7)
}
pub fn line() -> Hsla {
    pick(0x0026_2b3a, 0x00dc_e0ea)
}
pub fn text() -> Hsla {
    pick(0x00e8_eaf0, 0x001c_2030)
}
pub fn muted() -> Hsla {
    pick(0x008a_90a2, 0x0066_6d82)
}
pub fn dot() -> Hsla {
    pick(0x001d_2130, 0x00cc_d2e0)
}

pub const GREEN: u32 = 0x0041_c183;
pub const AMBER: u32 = 0x00e3_ab3e;
pub const ACCENT: u32 = 0x007c_6cf0;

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

/// An icon from this app's own `assets/icons` (Lucide, ISC) rather than gpui-kit's default set.
pub fn asset_icon(name: &str) -> gpui::component::Icon {
    gpui::component::Icon::empty().path(format!("icons/{name}.svg"))
}
