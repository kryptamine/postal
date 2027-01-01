use crate::{domain::stable_hash::stable_hash, render::rgb::Rgb};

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

const fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb { r, g, b }
}

/// The hue of `name`, its ASCII case ignored: the same on every run.
pub fn of(name: &str) -> Rgb {
    let hash = stable_hash(name.bytes().map(|b| b.to_ascii_lowercase()));
    let count = u64::try_from(HUES.len()).unwrap_or(1);
    HUES[usize::try_from(hash % count).unwrap_or_default()]
}
