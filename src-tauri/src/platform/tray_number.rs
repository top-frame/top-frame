//! A live number as the tray icon, for Windows and Linux: Windows shows no text beside a tray icon, and
//! neither does KDE. White digits stand on a tile of their own, so they read on a light and a dark taskbar.

use crate::{settings::Settings, stats::Snapshot};

/// The picture's width and height. Windows shows 16 to 32 pixels, depending on the display's scale.
pub const SIDE: usize = 32;
/// The digits are drawn on a grid of this size, so that they stay sharp at the smallest size.
const GRID: usize = 16;
const TILE: [u8; 3] = [0x1f, 0x29, 0x37];
const ALARM: [u8; 3] = [0xc6, 0x28, 0x28];

/// Six by ten dots each, one row per entry, the leftmost dot in the highest of the six bits.
const DIGITS: [[u8; 10]; 10] = [
    [0b011110, 0b111111, 0b110011, 0b110011, 0b110011, 0b110011, 0b110011, 0b110011, 0b111111, 0b011110],
    [0b001100, 0b011100, 0b111100, 0b001100, 0b001100, 0b001100, 0b001100, 0b001100, 0b111111, 0b111111],
    [0b011110, 0b111111, 0b110011, 0b000011, 0b000111, 0b001110, 0b011100, 0b111000, 0b111111, 0b111111],
    [0b011110, 0b111111, 0b110011, 0b000011, 0b001110, 0b001110, 0b000011, 0b110011, 0b111111, 0b011110],
    [0b000111, 0b001111, 0b011011, 0b110011, 0b110011, 0b111111, 0b111111, 0b000011, 0b000011, 0b000011],
    [0b111111, 0b111111, 0b110000, 0b111110, 0b111111, 0b000011, 0b000011, 0b110011, 0b111111, 0b011110],
    [0b011110, 0b111111, 0b110000, 0b110000, 0b111110, 0b111111, 0b110011, 0b110011, 0b111111, 0b011110],
    [0b111111, 0b111111, 0b000011, 0b000110, 0b000110, 0b001100, 0b001100, 0b011000, 0b011000, 0b011000],
    [0b011110, 0b111111, 0b110011, 0b110011, 0b011110, 0b011110, 0b110011, 0b110011, 0b111111, 0b011110],
    [0b011110, 0b111111, 0b110011, 0b110011, 0b111111, 0b011111, 0b000011, 0b000011, 0b111111, 0b011110],
];
/// "100" fits only with narrower digits: two dots for the one and five for each zero.
const HUNDRED: [u16; 10] = [
    0b01001110001110,
    0b11011111011111,
    0b11011011011011,
    0b01011011011011,
    0b01011011011011,
    0b01011011011011,
    0b01011011011011,
    0b01011011011011,
    0b01011111011111,
    0b01001110001110,
];

/// The percentage chosen for the icon and whether it calls for attention. `None` shows the logo.
pub fn reading(cfg: &Settings, s: &Snapshot) -> Option<(u8, bool)> {
    let whole = |percent: f32| percent.round().clamp(0.0, 100.0) as u8;
    match cfg.tray_number.as_str() {
        "cpu" => Some(whole(s.cpu)).map(|n| (n, n >= 90)),
        "mem" if s.mem_total > 0 => Some(whole((s.mem_used as f64 * 100.0 / s.mem_total as f64) as f32)).map(|n| (n, n >= 90)),
        "batt" => s.battery.as_ref().map(|b| whole(b.percent)).map(|n| (n, n <= 20)),
        _ => None,
    }
}

/// Which dots of the grid are ink, one row per entry, the leftmost dot in the highest bit.
fn ink(n: u8) -> [u16; GRID] {
    let row = |y: usize| match n {
        100.. => HUNDRED[y] << 1,
        10..=99 => (u16::from(DIGITS[usize::from(n / 10)][y]) << 7 | u16::from(DIGITS[usize::from(n % 10)][y])) << 1,
        _ => u16::from(DIGITS[usize::from(n)][y]) << 5,
    };
    std::array::from_fn(|y| if (3..13).contains(&y) { row(y - 3) } else { 0 })
}

/// The icon as RGBA, `SIDE` by `SIDE`.
pub fn draw((n, alarm): (u8, bool)) -> Vec<u8> {
    let (ink, tile) = (ink(n), if alarm { ALARM } else { TILE });
    let scale = SIDE / GRID;
    let mut out = Vec::with_capacity(SIDE * SIDE * 4);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let white = ink[y / scale] >> (GRID - 1 - x / scale) & 1 == 1;
            // Rounded corners: outside a quarter circle the icon is clear.
            let edge = |v: usize| (5.5 - v.min(SIDE - 1 - v) as f32).max(0.0);
            let cover = (6.5 - edge(x).hypot(edge(y))).clamp(0.0, 1.0);
            let [r, g, b] = if white { [255; 3] } else { tile };
            out.extend([r, g, b, (cover * 255.0) as u8]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn art(n: u8) -> Vec<String> {
        ink(n).iter().map(|row| (0..GRID).map(|x| if row >> (GRID - 1 - x) & 1 == 1 { '#' } else { '.' }).collect()).collect()
    }

    #[test]
    fn numbers_fit_the_tile_with_a_margin() {
        for n in 0..=100 {
            let art = art(n);
            assert!(art.iter().all(|row| row.starts_with('.') && row.ends_with('.')), "{n}: {art:#?}");
            assert!(art[..3].iter().chain(&art[13..]).all(|row| !row.contains('#')), "{n}");
        }
        assert_eq!(art(42)[3], ".....###..####..");
        assert_eq!(art(100)[4], ".##.#####.#####.");
        assert_eq!(art(7)[3], ".....######.....");
        let all: std::collections::HashSet<_> = (0..=100).map(art).collect();
        assert_eq!(all.len(), 101);
    }

    #[test]
    fn the_picture_is_square_with_clear_corners_and_turns_red() {
        let calm = draw((12, false));
        assert_eq!(calm.len(), SIDE * SIDE * 4);
        assert_eq!(calm[3], 0, "the corner is clear");
        let at = |img: &[u8], x: usize, y: usize| img[(y * SIDE + x) * 4..][..4].to_vec();
        assert_eq!(at(&calm, 16, 2), [0x1f, 0x29, 0x37, 255]);
        assert_eq!(at(&draw((95, true)), 16, 2), [0xc6, 0x28, 0x28, 255]);
    }

    #[test]
    fn the_reading_follows_the_setting() {
        let with = |what: &str| Settings { tray_number: what.into(), ..Settings::default() };
        let mut s = Snapshot { cpu: 93.4, mem_used: 4, mem_total: 16, ..Snapshot::default() };
        assert_eq!(reading(&with("cpu"), &s), Some((93, true)));
        assert_eq!(reading(&with("mem"), &s), Some((25, false)));
        assert_eq!(reading(&with("batt"), &s), None, "no battery shows the logo");
        assert_eq!(reading(&with(""), &s), None);
        s.mem_total = 0;
        assert_eq!(reading(&with("mem"), &s), None);
    }
}
