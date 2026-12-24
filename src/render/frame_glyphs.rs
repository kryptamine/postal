//! The glyphs frames are drawn with in the rendered View.

/// The corners a frame's top edge turns down at, square or round.
pub const TOP_CORNERS: [char; 4] = ['┌', '┐', '╭', '╮'];
/// The corners a frame's bottom edge turns up at.
pub const BOTTOM_CORNERS: [char; 4] = ['└', '┘', '╰', '╯'];

pub fn piece(c: char) -> bool {
    matches!(
        c,
        '─' | '│' | '┄' | '┆' | '═' | '║' | '├' | '┤' | '┬' | '┴' | '┼'
    ) || TOP_CORNERS.contains(&c)
        || BOTTOM_CORNERS.contains(&c)
}

/// `glyph`, a square corner, as the round one; any other piece as it is.
pub fn rounded(glyph: &'static str) -> &'static str {
    match glyph {
        "┌" => "╭",
        "┐" => "╮",
        "└" => "╰",
        "┘" => "╯",
        _ => glyph,
    }
}

/// The ways a piece of a frame goes on from its cell.
pub const UP: u8 = 1;
pub const DOWN: u8 = 2;
pub const LEFT: u8 = 4;
pub const RIGHT: u8 = 8;
pub const LEVEL: u8 = LEFT | RIGHT;
pub const UPRIGHT: u8 = UP | DOWN;

/// 0 for a glyph that is no piece of a frame.
pub fn arms(glyph: &str) -> u8 {
    match glyph {
        "─" | "┄" | "═" => LEVEL,
        "│" | "┆" | "║" => UPRIGHT,
        "┌" | "╭" => DOWN | RIGHT,
        "┐" | "╮" => DOWN | LEFT,
        "└" | "╰" => UP | RIGHT,
        "┘" | "╯" => UP | LEFT,
        "├" => UPRIGHT | RIGHT,
        "┤" => UPRIGHT | LEFT,
        "┬" => LEVEL | DOWN,
        "┴" => LEVEL | UP,
        "┼" => LEVEL | UPRIGHT,
        _ => 0,
    }
}

/// The piece with `arms`, two of them at least, square at a corner.
pub const fn piece_of(arms: u8) -> &'static str {
    const DOWN_RIGHT: u8 = DOWN | RIGHT;
    const DOWN_LEFT: u8 = DOWN | LEFT;
    const UP_RIGHT: u8 = UP | RIGHT;
    const UP_LEFT: u8 = UP | LEFT;
    const RIGHT_JOINT: u8 = UPRIGHT | RIGHT;
    const LEFT_JOINT: u8 = UPRIGHT | LEFT;
    const DOWN_JOINT: u8 = LEVEL | DOWN;
    const UP_JOINT: u8 = LEVEL | UP;
    match arms {
        LEVEL => "─",
        UPRIGHT => "│",
        DOWN_RIGHT => "┌",
        DOWN_LEFT => "┐",
        UP_RIGHT => "└",
        UP_LEFT => "┘",
        RIGHT_JOINT => "├",
        LEFT_JOINT => "┤",
        DOWN_JOINT => "┬",
        UP_JOINT => "┴",
        _ => "┼",
    }
}
