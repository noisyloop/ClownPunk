//! Neon lettering for signs: a 5 x 7 dot font drawn with flat glowing strips.
use super::*;

/// Seven rows a letter, top first, five bits a row.
fn glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 14],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 27, 17],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '&' => [12, 18, 20, 8, 21, 18, 13],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '$' => [4, 15, 20, 14, 5, 30, 4],
        _ => [0; 7],
    }
}

/// Width of `text` in letter heights.
pub(super) fn wide(text: &str) -> f32 {
    (text.len() as f32 * 6.0 - 1.0) / 7.0
}

/// `text` centred on `at`, `tall` metres high, to be read by someone looking along `into`.
pub(super) fn draw_letters(text: &str, at: Vec3, into: Vec3, tall: f32, col: Color) {
    let d = tall / 7.0;
    let right = into.cross(Y).norm();
    let left = at - right * (wide(text) * tall * 0.5) + Y * (tall * 0.5);
    for (k, c) in text.chars().enumerate() {
        for (r, bits) in glyph(c).into_iter().enumerate() {
            let on = |b: usize| b < 5 && bits >> (4 - b) & 1 == 1;
            let mut b = 0;
            while b < 5 {
                let from = b;
                while on(b) {
                    b += 1;
                }
                if b > from {
                    let x = (k * 6) as f32 + (from + b) as f32 * 0.5;
                    p::draw_panel(left + right * (x * d) - Y * ((r as f32 + 0.5) * d), right * ((b - from) as f32 * d * 0.5), Y * (d * 0.5), col, Mat::Glow);
                }
                b += 1;
            }
        }
    }
}
