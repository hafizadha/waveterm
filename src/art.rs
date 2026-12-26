//! All artwork is typeset from plain ASCII. No raster assets or cover downloads.
use crate::screen::*;
use std::f32::consts::TAU;

pub fn masthead(s: &mut Screen) {
    // 5x7 type, two ASCII strikes per stem. Slanted by one pixel per row.
    let letters = [
        [17, 17, 17, 21, 21, 21, 10],
        [14, 17, 17, 31, 17, 17, 17],
        [17, 17, 17, 17, 17, 10, 4],
        [31, 16, 16, 30, 16, 16, 31],
        [31, 4, 4, 4, 4, 4, 4],
        [31, 16, 16, 30, 16, 16, 31],
        [30, 17, 17, 30, 20, 18, 17],
        [17, 27, 21, 21, 17, 17, 17],
    ];
    for (i, letter) in letters.iter().enumerate() {
        for (y, bits) in letter.iter().enumerate() {
            for x in 0..5 {
                if bits & (16 >> x) != 0 {
                    let c = if y < 2 {
                        PAPER
                    } else if y < 5 {
                        BRIGHT
                    } else {
                        WHITE
                    };
                    let left = 26 + i as i32 * 48 + x * 8 + (6 - y as i32);
                    s.text(left, 27 + y as i32 * 7, 8, c, "##");
                }
            }
        }
    }
}
pub fn record(s: &mut Screen, phase: f32) {
    let cx = 462;
    let cy = 270;
    // 76 columns, 47 lines. The grooves, label and reflections have different
    // angular velocities to make both the rotation and the fixed light readable.
    let chars = b" .:-=+*#%@";
    for j in -25..=25 {
        for i in -40..=40 {
            let x = (i * 4) as f32;
            let y = (j * 6) as f32;
            let r = x.hypot(y);
            let a = y.atan2(x);
            if r > 145. {
                continue;
            }
            let l = (a + 0.98 + 0.04 * (phase * 2.).cos()).cos().abs();
            let mut light =
                0.05 + 0.52 * l.powi(9) + 0.1 * (a * 4. + 0.22).sin() + 0.16 * (r * 1.25).cos();
            if (r % 25.) < 2.0 {
                light += 0.18
            }
            if r > 141. {
                light = 0.93
            } else if r > 136. {
                light = 0.31
            } else if r > 130. {
                light += 0.17
            }
            if r < 56. {
                light = light * 0.5 + 0.05
            }
            let mut color = if light > 0.7 { BRIGHT } else { WHITE };
            if r < 46. {
                color = if r > 39. { ACCENT } else { [255, 148, 52] };
                light = if r > 43. {
                    1.
                } else if r > 39. {
                    0.48
                } else if r > 29. {
                    0.9
                } else {
                    0.68
                };
                if ((a - phase) * 2.).cos() > 0.75 && r > 13. && r < 39. {
                    light *= 0.52
                }
                if r < 8. {
                    light = 0.
                } else if r < 11. {
                    light = 1.
                }
            }
            if r > 61. && r < 130. && (a - phase + TAU).rem_euclid(TAU) < 0.025 {
                light += 0.35
            }
            if light > 0. {
                s.glyph(
                    chars[(light * 9.).clamp(1., 9.) as usize] as char,
                    cx + i * 4,
                    cy + j * 6 + 2,
                    8,
                    fade(color, (0.50 + light).min(1.)),
                )
            }
        }
    }
    // Tonearm and cartridge
    for n in 0..=28 {
        let x = 622 - n;
        let y = 158 + n * 6;
        s.rect(x - 3, y - 6, 15, 8, BLACK);
        s.text(x, y, 9, DIM, "||");
    }
    for n in 0..=7 {
        let x = 594 - 5 * n;
        let y = 326 + 6 * n;
        s.rect(x - 5, y - 7, 20, 11, BLACK);
        s.text(x, y, 10, PAPER, "//")
    }
    for (i, t) in [" .---.", "/ .-. \\", "| (o) |", "\\ '-' /", " '---'"]
        .iter()
        .enumerate()
    {
        s.text(607, 140 + i as i32 * 8, 10, BRIGHT, t)
    }
    for (i, t) in ["  /##/", " /##/", "/##/", " \\/"].iter().enumerate() {
        let y = 365 + i as i32 * 6;
        s.rect(541, y - 6, 28, 8, BLACK);
        s.text(541, y, 9, ACCENT, t)
    }
}
pub fn spectrum(s: &mut Screen, t: f32, wave: bool) {
    // An idle animation, independent of the audio stream.
    let left = 675;
    let base = 308;
    for i in 0..82 {
        let x = i as f32;
        let h = (3.6
            + 1.45 * (x * 0.21 + t).sin()
            + 1.5 * (x * 0.48 - t * 1.4).sin()
            + 1.1 * (x * 2.14 + t * 2.).sin()
            + 0.8 * (x * 0.87 + t * 3.).cos())
        .round()
        .clamp(1., 8.) as i32;
        if wave {
            let y =
                base - 28 + (18. * (x * 0.42 + t).sin() + 7. * (x * 0.91 + t * 2.).cos()) as i32;
            s.glyph('*', left + i * 7, y, 12, BRIGHT);
            s.glyph('.', left + i * 7, base - 29, 12, LINE);
        } else {
            for j in 0..h {
                let ch = if j == h - 1 {
                    '='
                } else if j == 0 {
                    '+'
                } else {
                    '#'
                };
                let c = if j >= 6 {
                    ACCENT
                } else {
                    fade(WHITE, 0.55 + j as f32 * 0.088)
                };
                s.glyph(ch, left + i * 7, base - j * 8, 11, c)
            }
        }
    }
}
pub fn tape(s: &mut Screen, t: f32) {
    let lines = [
        r" .--------------------------. ",
        r" | o   _________________  o | ",
        r" |    /                 \   | ",
        r" |   |  (@) [|||||] (@)  |  | ",
        r" |    \_________________/   | ",
        r" |  A                       | ",
        r" | o  /---o---O---o---\   o | ",
        r" '---'-----------------'----' ",
    ];
    for (i, row) in lines.iter().enumerate() {
        let row = row.replace('@', ["/", "-", "\\", "|"][(t * 2.) as usize % 4]);
        s.text(
            38,
            609 + i as i32 * 13,
            12,
            if i == 3 { BRIGHT } else { DIM },
            &row,
        )
    }
}
