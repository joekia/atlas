//! The number on the app's icon, as a picture. The Mac's Dock draws one itself when it is told the number. Windows' taskbar
//! has a corner for a small picture and nothing more, so there ATLAS draws it: a dot in the colour of its signal, and white
//! figures in it.

/// How wide and high the picture is. Windows shows it at 16 to 32 dots, by the sharpness of the screen.
pub const SIDE: usize = 32;
/// `--signal` in the design's tokens.
const DOT: [u8; 3] = [0xff, 0x4a, 0x2e];

/// The figures from 0 to 9, five dots wide and seven high. Each row is one number, its bits from left to right.
const FIGURES: [[u8; 7]; 10] = [
    [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
    [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
    [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
    [0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110],
    [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
    [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
    [0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
    [0b11111, 0b00001, 0b00010, 0b00100, 0b00100, 0b00100, 0b00100],
    [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
    [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
];
/// More than fits: 9 and a plus.
const PLUS: [u8; 7] = [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000];

/// The picture for so many, row by row, four bytes a dot: red, green, blue and how solid. None for none.
pub fn picture(count: i64) -> Option<Vec<u8>> {
    let marks: Vec<[u8; 7]> = match count {
        ..=0 => return None,
        1..=9 => vec![FIGURES[count as usize]],
        10..=99 => vec![FIGURES[count as usize / 10], FIGURES[count as usize % 10]],
        _ => vec![FIGURES[9], PLUS],
    };
    let mut dots = vec![0; SIDE * SIDE * 4];
    let middle = SIDE as f64 / 2.0;
    for (at, dot) in dots.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((at % SIDE) as f64 + 0.5 - middle, (at / SIDE) as f64 + 0.5 - middle);
        // Its edge is soft over one dot.
        let solid = (middle + 0.5 - (x * x + y * y).sqrt()).clamp(0.0, 1.0);
        dot[..3].copy_from_slice(&DOT);
        dot[3] = (solid * 255.0).round() as u8;
    }
    // One figure is three times as large, two are twice as large, with one of their own dots between them.
    let large = if marks.len() == 1 { 3 } else { 2 };
    let wide = (marks.len() * 6 - 1) * large;
    let (left, top) = ((SIDE - wide) / 2, (SIDE - 7 * large) / 2);
    for (nth, mark) in marks.iter().enumerate() {
        for (row, bits) in mark.iter().enumerate() {
            for column in (0..5).filter(|column| bits >> (4 - column) & 1 == 1) {
                for (down, across) in (0..large * large).map(|one| (one / large, one % large)) {
                    let at = ((top + row * large + down) * SIDE + left + (nth * 6 + column) * large + across) * 4;
                    dots[at..at + 4].fill(255);
                }
            }
        }
    }
    Some(dots)
}
