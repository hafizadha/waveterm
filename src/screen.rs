//! Software text compositor shared by the SDL window and the PNG export.
use fontdue::{Font, FontSettings, Metrics};
use std::collections::HashMap;

pub const W: i32 = 1280;
pub const H: i32 = 800;
pub type Color = [u8; 3];
pub const BLACK: Color = [6; 3];
pub const WHITE: Color = [255; 3];
pub const ACCENT: Color = [255, 183, 75];
pub const PAPER: Color = [224; 3];
pub const BRIGHT: Color = [247; 3];
pub const DIM: Color = [163; 3];
pub const LINE: Color = [107; 3];
pub const DARK: Color = [35; 3];
pub const HOVER: Color = [52; 3];
pub const TEXT: i32 = 17;
pub fn fade(c: Color, a: f32) -> Color {
    c.map(|n| (n as f32 * a) as u8)
}
pub fn cut(s: &str, length: usize) -> String {
    if s.chars().count() <= length {
        return s.into();
    }
    let mut t: String = s.chars().take(length.saturating_sub(2)).collect();
    t.push_str("..");
    t
}

pub struct Screen {
    pub buf: Vec<u8>,
    mono: Font,
    vt: Font,
    cache: HashMap<(char, i32), (Metrics, Vec<u8>)>,
    pub mouse: (i32, i32),
}
impl Screen {
    pub fn new() -> Self {
        Self {
            buf: vec![0; (W * H * 3) as usize],
            mono: Font::from_bytes(
                include_bytes!("../assets/plex.ttf") as &[u8],
                FontSettings::default(),
            )
            .unwrap(),
            vt: Font::from_bytes(
                include_bytes!("../assets/vt.ttf") as &[u8],
                FontSettings::default(),
            )
            .unwrap(),
            cache: HashMap::new(),
            mouse: (-1, -1),
        }
    }
    pub fn clear(&mut self) {
        self.rect(0, 0, W, H, BLACK)
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        let a = x.max(0);
        let b = (x + w).min(W);
        if b <= a {
            return;
        }
        for j in y.max(0)..(y + h).min(H) {
            for p in
                self.buf[((j * W + a) * 3) as usize..((j * W + b) * 3) as usize].chunks_exact_mut(3)
            {
                p.copy_from_slice(&c)
            }
        }
    }
    pub fn glyph(&mut self, ch: char, x: i32, baseline: i32, size: i32, color: Color) {
        if ch == ' ' || ch.is_control() {
            return;
        }
        let (m, mask) = self.cache.entry((ch, size)).or_insert_with(|| {
            if size < 0 {
                self.vt.rasterize(ch, (-size) as f32)
            } else {
                self.mono.rasterize(ch, size as f32)
            }
        });
        let x = x + m.xmin;
        let y = baseline - m.ymin - m.height as i32;
        for row in 0..m.height {
            let j = y + row as i32;
            if j < 0 || j >= H {
                continue;
            }
            for col in 0..m.width {
                let a = mask[row * m.width + col] as u32;
                let i = x + col as i32;
                if a == 0 || i < 0 || i >= W {
                    continue;
                }
                let k = ((j * W + i) * 3) as usize;
                for l in 0..3 {
                    let old = self.buf[k + l] as u32;
                    self.buf[k + l] = ((old * (255 - a) + color[l] as u32 * a) / 255) as u8;
                }
            }
        }
    }
    pub fn text(&mut self, x: i32, y: i32, size: i32, color: Color, s: &str) {
        let step = if size < 0 {
            (-size) as f32 * 0.4
        } else {
            (size as f32 * 0.6).round()
        };
        for (i, ch) in s.chars().enumerate() {
            self.glyph(ch, x + (i as f32 * step).round() as i32, y, size, color)
        }
    }
    pub fn txt(&mut self, x: i32, y: i32, c: Color, s: &str) {
        self.text(x, y, TEXT, c, s)
    }
    pub fn rule(&mut self, x: i32, y: i32, n: usize, c: Color, double: bool) {
        let mid = if double { "=" } else { "-" };
        self.txt(x, y, c, &format!("+{}+", mid.repeat(n - 2)))
    }
    pub fn panel(&mut self, x: i32, y: i32, cols: usize, rows: i32, heading: &str) {
        self.rule(x, y, cols, LINE, false);
        self.rule(x, y + rows * 20, cols, LINE, false);
        for j in 1..rows {
            self.txt(x, y + 20 * j, LINE, "|");
            self.txt(x + 10 * (cols as i32 - 1), y + 20 * j, LINE, "|")
        }
        if !heading.is_empty() {
            self.rect(x + 20, y - 14, (heading.len() as i32 + 4) * 10, 18, BLACK);
            self.txt(x + 20, y, WHITE, &format!("[ {heading} ]"))
        }
    }
    pub fn dim(&mut self) {
        for b in &mut self.buf {
            *b /= 4
        }
    }
    pub fn finish(&mut self, crt: bool) {
        if !crt {
            return;
        }
        // A quarter-resolution phosphor halo, plus a scanline mask.
        const A: usize = W as usize / 4;
        const B: usize = H as usize / 4;
        let mut light = vec![[0u32; 3]; A * B];
        for (i, p) in self.buf.chunks_exact(3).enumerate() {
            let j = i / (4 * W as usize) * A + (i / 4) % A;
            for k in 0..3 {
                light[j][k] += p[k] as u32
            }
        }
        for y in 1..B - 1 {
            for x in 1..A - 1 {
                let n = y * A + x;
                let glow: [u32; 3] = std::array::from_fn(|k| {
                    (light[n][k] * 4
                        + light[n - 1][k]
                        + light[n + 1][k]
                        + light[n - A][k]
                        + light[n + A][k])
                        / 384
                });
                for dy in 0..4 {
                    let off = ((y * 4 + dy) * W as usize + x * 4) * 3;
                    for p in self.buf[off..off + 12].chunks_exact_mut(3) {
                        for k in 0..3 {
                            let v = p[k] as u32 + glow[k];
                            p[k] = (if dy == 3 { v * 76 / 100 } else { v }).min(255) as u8;
                        }
                    }
                }
            }
        }
    }
    pub fn save(&self, path: &str) {
        let mut enc = png::Encoder::new(std::fs::File::create(path).unwrap(), W as u32, H as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .unwrap()
            .write_image_data(&self.buf)
            .unwrap()
    }
}
