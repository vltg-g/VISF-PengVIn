//! All coordinates except the upload slices and glyph masks are logical panel pixels.
use super::{
    BOTTOM_BAND, FIRST_ROW, HEADER_BAND, HELP_BAND, Layout, MARGIN, Overlay, Rect, WARNING_BAND,
    fonts::Fonts,
};
use std::borrow::Cow;

const MIN_TEXT_SIZE: f32 = 15.;

fn fit<'a>(
    text: &'a str,
    mut px: u16,
    min_px: u16,
    limit: f32,
    ellipsis: &str,
    mut measure: impl FnMut(&str, u16) -> f32,
) -> (Cow<'a, str>, u16, f32) {
    let mut width = measure(text, px);
    if width > limit {
        px = ((px as f32 * limit / width).floor() as u16).max(min_px);
        width = measure(text, px);
    }
    if width <= limit {
        return (Cow::Borrowed(text), px, width);
    }
    let suffix = measure(ellipsis, px);
    if suffix > limit {
        return (Cow::Borrowed(""), px, 0.);
    }
    let mut lo = 0;
    let mut hi = text.len();
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if measure(&text[..text.floor_char_boundary(mid)], px) + suffix <= limit {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let prefix = text[..text.floor_char_boundary(lo)].trim_end();
    let shortened = format!("{prefix}{ellipsis}");
    let width = measure(&shortened, px);
    (Cow::Owned(shortened), px, width)
}

pub(super) type Color = [u8; 4];
pub(super) enum Align {
    Left,
    Center,
    Right,
}

pub(super) struct Panel<'a> {
    pub layout: &'a Layout,
    rgba: &'a mut [u8],
    fonts: &'a mut Fonts,
    overlay: Option<(&'a Overlay, f32)>,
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
            overlay: None,
            width: layout.panel.w as usize,
            clip: 0..layout.panel.h as usize,
        }
    }

    pub fn overlay(layout: &'a Layout, surface: &'a Overlay, fonts: &'a mut Fonts) -> Self {
        let mut panel = Self::new(layout, &mut [], fonts);
        let scale = surface.text_scale(19. * layout.scale / surface.height);
        panel.overlay = Some((surface, scale / (19. * layout.scale)));
        panel
    }

    pub fn overlay_scale(&self) -> Option<f32> {
        self.overlay.map(|(_, scale)| scale)
    }

    pub fn edge(&self, band: usize) -> u32 {
        let y = match band {
            HEADER_BAND => 0.,
            WARNING_BAND => self.layout.warning.y,
            HELP_BAND => self.layout.help.y,
            FIRST_ROW..BOTTOM_BAND => self.layout.rows[band - FIRST_ROW].bounds.y,
            BOTTOM_BAND => self.layout.logical_height - MARGIN,
            _ => self.layout.logical_height,
        };
        (y * self.layout.scale).round() as u32
    }

    pub fn bytes(&self, y: u32, end: u32) -> &[u8] {
        &self.rgba[y as usize * self.width * 4..end as usize * self.width * 4]
    }

    pub fn band(&mut self, i: usize, color: Color) {
        self.clip = self.edge(i) as usize..self.edge(i + 1) as usize;
        if let Some((surface, _)) = self.overlay {
            let p = self.layout.panel;
            surface.rect(
                p.x,
                p.y + self.clip.start as f32,
                p.w,
                self.clip.len() as f32,
                color.map(|c| c as f32 / 255.),
                0.,
            );
            return;
        }
        let stride = self.width * 4;
        let pixels = &mut self.rgba[self.clip.start * stride..self.clip.end * stride];
        pixels.as_chunks_mut::<4>().0.fill(color);
    }

    pub fn fill(&mut self, rect: Rect, color: Color, radius: f32) {
        let r = rect.scaled(self.layout.scale);
        let radius = (radius * self.layout.scale).min(r.w / 2.).min(r.h / 2.);
        let top = self.clip.start.max(r.y as usize);
        let bottom = self.clip.end.min((r.y + r.h) as usize);
        if let Some((surface, _)) = self.overlay {
            if top < bottom {
                let p = self.layout.panel;
                surface.rect(
                    p.x + r.x,
                    p.y + top as f32,
                    r.w,
                    (bottom - top) as f32,
                    color.map(|c| c as f32 / 255.),
                    radius,
                );
            }
            return;
        }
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

    pub fn width(&mut self, text: &str, px: u16) -> f32 {
        if let Some((surface, scale)) = self.overlay {
            surface.measure(&crate::ascii(text), scale * px as f32).0
        } else {
            self.fonts.width(text, px)
        }
    }

    pub fn text(&mut self, area: Rect, text: &str, size: f32, color: Color, align: Align) {
        let area = area.scaled(self.layout.scale);
        let px = self.px(size);
        let min_px = self.px(MIN_TEXT_SIZE).min(px);
        let (text, ellipsis) = if self.overlay.is_some() {
            (crate::ascii(text), "...")
        } else {
            (Cow::Borrowed(text), "…")
        };
        let (text, px, width) = fit(&text, px, min_px, area.w, ellipsis, |s, px| {
            self.width(s, px)
        });
        let mut pen = match align {
            Align::Left => area.x,
            Align::Center => area.center().0 - width / 2.,
            Align::Right => area.x + area.w - width,
        };
        if let Some((surface, scale)) = self.overlay {
            let p = self.layout.panel;
            let scale = scale * px as f32;
            let height = surface.measure(&text, scale).1;
            surface.text(
                p.x + pen,
                p.y + area.center().1 - height / 2.,
                &text,
                scale,
                color.map(|c| c as f32 / 255.),
                0,
            );
            return;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_values_keep_a_readable_size_and_a_complete_unicode_suffix() {
        let width = |s: &str, px: u16| s.chars().count() as f32 * px as f32;
        let (s, px, w) = fit("Łódź長い名前", 18, 15, 75., "…", width);
        assert_eq!((s.as_ref(), px, w), ("Łódź…", 15, 75.));
        let (s, px, w) = fit("short", 18, 15, 85., "…", width);
        assert_eq!((s.as_ref(), px, w), ("short", 17, 85.));
        let (s, px, w) = fit("abcdef", 18, 15, 75., "...", width);
        assert_eq!((s.as_ref(), px, w), ("ab...", 15, 75.));
        assert!(fit("abc", 18, 15, 10., "…", width).0.is_empty());
    }
}
