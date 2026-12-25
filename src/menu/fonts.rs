//! Faces are fixed for the session, so (character, pixel size) also identifies
//! the fallback face. Only the alpha masks depend on the output scale.
use std::{collections::HashMap, fs, process::Command};

use ab_glyph::{Font, FontVec, ScaleFont};

use super::{Language, LogLevel};

const LATIN: &[&str] = &[
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/google-noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
    "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
];
const CJK: &[&str] = &[
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto/NotoSansCJK-Regular.ttc",
];

#[derive(Default)]
pub(super) struct Fonts {
    faces: Vec<FontVec>,
    masks: HashMap<(char, u16), Mask>,
}

#[derive(Default)]
pub(super) struct Mask {
    pub left: i32,
    pub top: i32,
    pub width: usize,
    pub alpha: Vec<u8>,
    pub advance: f32,
}

fn fontconfig(lang: &str) -> Option<(String, u32)> {
    let output = Command::new("fc-match")
        .args([
            "-f",
            "%{file}\n%{index}",
            &format!("sans-serif:lang={lang}"),
        ])
        .output()
        .ok()?;
    let result = std::str::from_utf8(&output.stdout).ok()?;
    let (path, index) = result.split_once('\n')?;
    Some((path.to_owned(), index.parse().ok()?))
}

impl Fonts {
    pub fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }

    pub fn load(language: Language, mut log: impl FnMut(LogLevel, &str)) -> Self {
        // Noto Sans CJK collection order: JP, KR, SC, TC, HK.
        let index = match language {
            Language::Korean => 1,
            Language::ChineseSimplified => 2,
            Language::ChineseTraditional => 3,
            _ => 0,
        };
        let mut fonts = Self::default();
        for (sample, tag, paths, face) in [
            ("AąŁź", "pl", LATIN, 0),
            ("日本語かな", "ja", CJK, index),
            ("한글", "ko", &[][..], 0),
            ("简体", "zh-cn", &[], 0),
            ("繁體", "zh-tw", &[], 0),
            ("Я", "ru", &[], 0),
        ] {
            if sample.chars().all(|c| fonts.face(c).is_some()) {
                continue;
            }
            let candidates = paths
                .iter()
                .map(|p| (p.to_string(), face))
                .chain(std::iter::once_with(|| fontconfig(tag)).flatten());
            for (path, idx) in candidates {
                let Some(font) = fs::read(&path)
                    .ok()
                    .and_then(|bytes| FontVec::try_from_vec_and_index(bytes, idx).ok())
                else {
                    continue;
                };
                if sample.chars().all(|c| font.glyph_id(c).0 != 0) {
                    log(
                        LogLevel::Info,
                        &format!("VISF menu font: {path} (face {idx})"),
                    );
                    fonts.faces.push(font);
                    break;
                }
            }
        }
        if fonts.faces.is_empty() {
            log(
                LogLevel::Warn,
                "VISF menu: no usable fonts, using ASCII Overlay text. Install Noto Sans and Noto Sans CJK",
            );
        } else if !"ą字あ한简體".chars().all(|c| fonts.face(c).is_some()) {
            log(
                LogLevel::Warn,
                "VISF menu: incomplete glyph coverage, check Noto Sans and Noto Sans CJK",
            );
        }
        fonts
    }

    fn face(&self, c: char) -> Option<&FontVec> {
        self.faces.iter().find(|font| font.glyph_id(c).0 != 0)
    }

    pub fn clear_masks(&mut self) {
        self.masks.clear();
    }

    pub fn glyph(&mut self, c: char, px: u16) -> &Mask {
        self.masks.entry((c, px)).or_insert_with(|| {
            let Some(font) = self.faces.iter().find(|font| font.glyph_id(c).0 != 0) else {
                return Mask::default();
            };
            // Use the em square, not the font-specific line height, for mixed scripts.
            let scale = px as f32 * font.height_unscaled() / font.units_per_em().unwrap_or(1000.);
            let scaled = font.as_scaled(scale);
            let id = font.glyph_id(c);
            let mut mask = Mask {
                advance: scaled.h_advance(id),
                ..Mask::default()
            };
            if let Some(outline) = font.outline_glyph(id.with_scale(scale)) {
                let bounds = outline.px_bounds();
                mask.left = bounds.min.x as i32;
                mask.top = bounds.min.y as i32;
                mask.width = bounds.width() as usize;
                mask.alpha.resize(mask.width * bounds.height() as usize, 0);
                outline.draw(|x, y, a| {
                    mask.alpha[y as usize * mask.width + x as usize] = (a * 255.).round() as u8;
                });
            }
            mask
        })
    }

    pub fn width(&mut self, text: &str, px: u16) -> f32 {
        text.chars().map(|c| self.glyph(c, px).advance).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{
        Rect, layout,
        raster::{Align, Panel},
    };

    #[test]
    fn missing_faces_and_unknown_characters_never_use_notdef() {
        let mut fonts = Fonts::default();
        for c in ['ą', '字', '\u{10ffff}'] {
            let mask = fonts.glyph(c, 21);
            assert!(mask.alpha.is_empty());
            assert_eq!(mask.advance, 0.);
        }
        assert_eq!(fonts.width("ąą字", 21), 0.);
        assert_eq!(fonts.masks.len(), 3);
    }

    #[test]
    fn available_pl_and_cjk_glyphs_produce_coverage_and_reuse_masks() {
        let mut fonts = Fonts::load(Language::Polish, |_, msg| eprintln!("{msg}"));
        let layout = layout(1920., 1080., 0);
        let mut pixels = vec![0; (layout.panel.w * layout.panel.h * 4.) as usize];
        for text in [
            "ĄĆĘŁŃÓŚŹŻąćęłńóśźż",
            "日本語かな",
            "한글",
            "简体中文",
            "繁體中文",
        ] {
            if !text.chars().all(|c| fonts.face(c).is_some()) {
                eprintln!("No system font for {text}");
                continue;
            }
            pixels.fill(0);
            let area = Rect::new(0., 0., 600., 50.);
            let mut panel = Panel::new(&layout, &mut pixels, &mut fonts);
            panel.text(area, text, 20., [255; 4], Align::Left);
            assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
            for c in text.chars() {
                let mask = &fonts.masks[&(c, 20)];
                assert!(
                    mask.advance > 0. && mask.alpha.iter().any(|a| *a > 0),
                    "{c}"
                );
                let ptr = mask.alpha.as_ptr();
                assert_eq!(fonts.glyph(c, 20).alpha.as_ptr(), ptr);
            }
        }
        assert!(fonts.glyph('\u{10ffff}', 20).alpha.is_empty());
    }
}
