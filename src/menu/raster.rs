//! All coordinates except the upload slices and glyph masks are logical panel pixels.
use super::{HEADER, HEIGHT, Layout, ROW, Rect, VISIBLE, fonts::Fonts};

pub(super) type Color = [u8; 4];
pub(super) enum Align {
    Left,
    Center,
    Right,
}

pub(super) struct Panel<'a> {
    pub layout: &'a Layout,
    rgba: &'a mut [u8],
    pub fonts: &'a mut Fonts,
    width: usize,
    clip: std::ops::Range<usize>,
}

fn blend(dst: &mut [u8], color: Color, coverage: u8) {
    // All UI layers are opaque. Also support drawing a mask onto transparent RGBA.
    if dst[3] == 0 {
        dst.copy_from_slice(&color);
        dst[3] = coverage;
    } else {
        let a = u32::from(coverage);
        for i in 0..3 {
            dst[i] = ((u32::from(dst[i]) * (255 - a) + u32::from(color[i]) * a + 127) / 255) as u8;
        }
    }
}

impl<'a> Panel<'a> {
    pub fn new(layout: &'a Layout, rgba: &'a mut [u8], fonts: &'a mut Fonts) -> Self {
        Self {
            layout,
            rgba,
            fonts,
            width: layout.panel.w as usize,
            clip: 0..layout.panel.h as usize,
        }
    }

    pub fn edge(&self, band: usize) -> u32 {
        let y = match band {
            0 => 0.,
            i if i > VISIBLE + 1 => HEIGHT,
            i => HEADER + ROW * (i - 1) as f32,
        };
        (y * self.layout.scale).round() as u32
    }

    pub fn bytes(&self, y: u32, end: u32) -> &[u8] {
        &self.rgba[y as usize * self.width * 4..end as usize * self.width * 4]
    }

    pub fn band(&mut self, i: usize, color: Color) {
        self.clip = self.edge(i) as usize..self.edge(i + 1) as usize;
        let stride = self.width * 4;
        let pixels = &mut self.rgba[self.clip.start * stride..self.clip.end * stride];
        pixels.as_chunks_mut::<4>().0.fill(color);
    }

    pub fn fill(&mut self, rect: Rect, color: Color, radius: f32) {
        let r = rect.scaled(self.layout.scale);
        let radius = (radius * self.layout.scale).min(r.w / 2.).min(r.h / 2.);
        let top = self.clip.start.max(r.y as usize);
        let bottom = self.clip.end.min((r.y + r.h) as usize);
        for y in top..bottom {
            let dy = (y as f32 + 0.5 - r.center().1).abs() - (r.h / 2. - radius);
            let inset = if dy > 0. {
                radius - (radius * radius - dy * dy).max(0.).sqrt()
            } else {
                0.
            };
            let left = (r.x + inset) as usize;
            let right = ((r.x + r.w - inset).ceil() as usize).min(self.width);
            if right <= left {
                continue;
            }
            let start = (y * self.width + left) * 4;
            let line = &mut self.rgba[start..start + (right - left) * 4];
            let coverage = ((1. - inset.fract()) * 255.).round() as u8;
            let pixels = line.as_chunks_mut::<4>().0;
            if coverage == 255 {
                pixels.fill(color);
            } else {
                let last = pixels.len() - 1;
                blend(&mut pixels[0], color, coverage);
                if last > 0 {
                    pixels[1..last].fill(color);
                    blend(&mut pixels[last], color, coverage);
                }
            }
        }
    }

    pub fn px(&self, size: f32) -> u16 {
        (size * self.layout.scale).round().max(1.) as u16
    }

    pub fn text(&mut self, area: Rect, text: &str, size: f32, color: Color, align: Align) {
        let area = area.scaled(self.layout.scale);
        let mut px = self.px(size);
        let mut width = self.fonts.width(text, px);
        if width > area.w {
            px = ((px as f32 * area.w / width).floor() as u16).max(1);
            width = self.fonts.width(text, px);
        }
        let mut pen = match align {
            Align::Left => area.x,
            Align::Center => area.center().0 - width / 2.,
            Align::Right => area.x + area.w - width,
        };
        let baseline = (area.center().1 + 0.36 * px as f32).round() as i32;
        for c in text.chars() {
            let glyph = self.fonts.glyph(c, px);
            let left = pen.round() as i32 + glyph.left;
            pen += glyph.advance;
            if glyph.width == 0 {
                continue;
            }
            for (i, line) in glyph.alpha.chunks_exact(glyph.width).enumerate() {
                let y = (baseline + glyph.top + i as i32) as usize;
                if !self.clip.contains(&y) {
                    continue;
                }
                for (j, &a) in line.iter().enumerate() {
                    let x = (left + j as i32) as usize;
                    if a > 0 && x < self.width {
                        let offset = (y * self.width + x) * 4;
                        blend(&mut self.rgba[offset..offset + 4], color, a);
                    }
                }
            }
        }
    }
}
