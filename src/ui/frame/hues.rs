use crate::{domain::label_hues, domain::stable_hash::stable_hash, render::rgb::Rgb};

/// Spread round the wheel at one brightness, so none stands out.
const HUES: [Rgb; 9] = [
    rgb(225, 95, 110),
    rgb(230, 140, 70),
    rgb(210, 170, 60),
    rgb(80, 170, 110),
    rgb(50, 165, 160),
    rgb(80, 140, 220),
    rgb(120, 120, 220),
    rgb(170, 110, 210),
    rgb(215, 100, 170),
];

/// Each the furthest from those before it, as tints of a dark and of a light
/// terminal. Labels keep their place here, so the order never changes.
const LABELS: [Rgb; label_hues::COUNT] = [
    rgb(73, 162, 254),
    rgb(133, 217, 12),
    rgb(228, 39, 92),
    rgb(5, 121, 24),
    rgb(29, 82, 222),
    rgb(238, 163, 201),
    rgb(103, 177, 132),
    rgb(105, 95, 112),
    rgb(203, 108, 255),
    rgb(252, 170, 43),
    rgb(155, 24, 167),
    rgb(201, 91, 10),
];

pub const GREY: Rgb = rgb(128, 128, 128);

const fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb { r, g, b }
}

/// The hue of `name`, its ASCII case ignored: the same on every run.
pub fn of(name: &str) -> Rgb {
    let hash = stable_hash(name.bytes().map(|b| b.to_ascii_lowercase()));
    let count = u64::try_from(HUES.len()).unwrap_or(1);
    HUES[usize::try_from(hash % count).unwrap_or_default()]
}

pub const fn label(place: usize) -> Rgb {
    LABELS[place % LABELS.len()]
}
