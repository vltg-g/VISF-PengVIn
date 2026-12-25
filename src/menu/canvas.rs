//! Only canvas IDs survive a pass. Never retain the borrowed Overlay or its ctx.

use super::{
    BAND_COUNT, BOTTOM_BAND, FIRST_ROW, HEADER_BAND, HELP_BAND, Hit, Host, KeyChord, Layout, Menu,
    Overlay, Part, Row, VISIBLE, View, WARNING_BAND, Warnings, fonts::Fonts, raster::Panel,
    slider_percent,
};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Frame {
    tab: usize,
    first: usize,
    hover: Option<Hit>,
    values: [i64; VISIBLE],
    binding: KeyChord,
    warnings: Warnings,
}

impl Frame {
    pub fn read(
        menu: &Menu,
        host: Host,
        view: &View,
        hover: Option<Hit>,
        warnings: Warnings,
        binding: KeyChord,
        capturing: bool,
    ) -> Self {
        let cfg = host.config();
        let mut values = [0; VISIBLE];
        for (value, &index) in values.iter_mut().zip(view.indices) {
            *value = match menu.rows[index] {
                Row::MenuKey(_) => i64::from(capturing),
                Row::Switch(id, _) => i64::from(cfg.get_bool(id)),
                Row::Choice(id, ..) | Row::Language(id, _) => i64::from(cfg.get_choice(id)),
                Row::Slider(id, e) => i64::from(slider_percent(e, cfg.get_int(id))),
            };
        }
        Self {
            tab: view.tab,
            first: view.first,
            hover,
            values,
            warnings,
            binding,
        }
    }

    fn tab_hover(&self) -> Option<usize> {
        match self.hover {
            Some(Hit::Tab(i)) => Some(i),
            _ => None,
        }
    }

    fn part(&self, index: usize) -> Option<Part> {
        match self.hover {
            Some(Hit::Row(i, part)) if i == index => Some(part),
            _ => None,
        }
    }

    fn help(&self, view: &View) -> Option<(usize, i64)> {
        let index = match self.hover {
            Some(Hit::Row(i, _)) => Some(i),
            _ => view.indices.first().copied(),
        }?;
        let slot = view.indices.iter().position(|&i| i == index)?;
        Some((index, self.values[slot]))
    }

    fn paint(&self, panel: &mut Panel, menu: &Menu, view: &View, dirty: &[bool; BAND_COUNT]) {
        if dirty[HEADER_BAND] {
            panel.header(
                menu,
                view,
                self.tab_hover(),
                &crate::keys::label(self.binding),
            );
        }
        if dirty[WARNING_BAND] {
            panel.warnings(&self.warnings);
        }
        if dirty[HELP_BAND] {
            panel.help(
                view,
                self.help(view).map(|(i, value)| (&menu.rows[i], value)),
                self.binding,
                menu.language,
            );
        }
        for (slot, &changed) in dirty[FIRST_ROW..BOTTOM_BAND].iter().enumerate() {
            if changed {
                let row = view
                    .indices
                    .get(slot)
                    .map(|&i| (&menu.rows[i], self.part(i)));
                panel.row(slot, view, row, self.values[slot], self.binding);
            }
        }
        if dirty[BOTTOM_BAND] {
            panel.bottom();
        }
    }

    fn dirty(&self, previous: Option<&Self>, view: &View) -> [bool; BAND_COUNT] {
        let Some(old) = previous.filter(|o| {
            (o.tab, o.first) == (self.tab, self.first)
                && o.warnings.lines().count() == self.warnings.lines().count()
        }) else {
            return [true; BAND_COUNT];
        };
        let mut bands = [false; BAND_COUNT];
        let rebound = self.tab == 1 && old.binding != self.binding;
        bands[HEADER_BAND] = old.binding != self.binding || old.tab_hover() != self.tab_hover();
        bands[WARNING_BAND] = old.warnings != self.warnings;
        bands[HELP_BAND] = old.help(view) != self.help(view) || rebound;
        for (slot, &i) in view.indices.iter().enumerate() {
            bands[FIRST_ROW + slot] =
                old.values[slot] != self.values[slot] || old.part(i) != self.part(i) || rebound;
        }
        bands
    }
}

#[derive(Default)]
pub(super) struct Canvas {
    pub fonts: Fonts,
    id: Option<u32>,
    size: (u32, u32),
    scale: f32,
    rgba: Vec<u8>,
    previous: Option<Frame>,
}

impl Canvas {
    fn take(&mut self) -> Option<u32> {
        self.previous = None;
        self.rgba = Vec::new();
        self.id.take()
    }

    pub fn destroy(&mut self, surface: &Overlay) {
        if let Some(id) = self.take() {
            surface.canvas_destroy(id);
        }
    }

    pub fn release(&mut self, host: Host) {
        if let Some(id) = self.take() {
            let session = &host.raw().session;
            // SAFETY: shutdown has drained all passes. ABI 1.8 schedules canvas_destroy
            // on the next live surface for a canvas belonging to this mod.
            unsafe { (session.canvas_release)(session.ctx, id) };
        }
    }

    pub fn draw(&mut self, surface: &Overlay, menu: &Menu, l: &Layout, view: &View, frame: Frame) {
        if self.fonts.is_empty() {
            // Immediate-mode Overlay commands must be replayed even on idle frames.
            let mut panel = Panel::overlay(l, surface, &mut self.fonts);
            frame.paint(&mut panel, menu, view, &[true; BAND_COUNT]);
            return;
        }
        let p = l.panel;
        let size = (p.w as u32, p.h as u32);
        if self.size != size || self.scale != l.scale {
            self.destroy(surface);
            self.size = size;
            // A warning can resize the canvas without changing the glyph sizes.
            if self.scale != l.scale {
                self.fonts.clear_masks();
                self.scale = l.scale;
            }
        }
        let (w, h) = size;
        let id = match self.id {
            Some(id) => id,
            None => {
                let Some(id) = surface.canvas_create(w, h) else {
                    return;
                };
                self.id = Some(id);
                self.rgba.resize((w * h * 4) as usize, 0);
                id
            }
        };
        let ok = self.repaint(menu, l, view, frame, |y, height, bytes| {
            if height == h {
                surface.canvas_update(id, bytes, w * 4)
            } else {
                surface.canvas_update_rect(id, 0, y, w, height, bytes, w * 4)
            }
        });
        // A replaced host surface may no longer know the ID. Recreate next pass.
        if !ok || !surface.canvas_draw(id, p.x, p.y, p.w, p.h, [1.; 4]) {
            self.destroy(surface);
        }
    }

    fn repaint(
        &mut self,
        menu: &Menu,
        l: &Layout,
        view: &View,
        frame: Frame,
        mut upload: impl FnMut(u32, u32, &[u8]) -> bool,
    ) -> bool {
        if self.previous.as_ref() == Some(&frame) {
            return true;
        }
        let dirty = frame.dirty(self.previous.as_ref(), view);
        let mut panel = Panel::new(l, &mut self.rgba, &mut self.fonts);
        frame.paint(&mut panel, menu, view, &dirty);
        // Merge adjacent dirty bands. Pass the slice starting at the first changed pixel.
        let mut start = None;
        for (i, changed) in dirty.into_iter().chain([false]).enumerate() {
            if changed {
                start.get_or_insert(i);
            } else if let Some(first) = start.take() {
                let y = panel.edge(first);
                let end = panel.edge(i);
                if end > y && !upload(y, end - y, panel.bytes(y, end)) {
                    return false;
                }
            }
        }
        self.previous = Some(frame);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{
        Language, State, layout,
        tests::{SLIDER, SWITCH},
    };

    fn frame() -> Frame {
        Frame {
            tab: 0,
            first: 0,
            hover: None,
            values: [0; VISIBLE],
            warnings: Warnings::default(),
            binding: crate::keys::DEFAULT,
        }
    }

    #[test]
    fn invalidation_tracks_header_rows_help_and_both_warnings() {
        let view = View {
            tab: 0,
            first: 0,
            count: 18,
            indices: &[7, 4, 9],
        };
        let old = frame();
        let changed = |next: Frame| {
            let bands = next.dirty(Some(&old), &view);
            (0..bands.len()).filter(|&i| bands[i]).collect::<Vec<_>>()
        };
        assert!(changed(frame()).is_empty());
        assert_eq!(
            changed(Frame {
                hover: Some(Hit::Tab(1)),
                ..frame()
            }),
            [0]
        );
        assert_eq!(
            changed(Frame {
                binding: KeyChord::key(b'K'),
                ..frame()
            }),
            [0]
        );
        assert_eq!(
            changed(Frame {
                hover: Some(Hit::Row(4, Part::Prev)),
                ..frame()
            }),
            [HELP_BAND, FIRST_ROW + 1]
        );
        let mut next = frame();
        for (conflict, pose_failed) in [
            (Some("Konflikt"), false),
            (Some("Konflikt"), true),
            (None, true),
            (None, false),
        ] {
            let previous = next.clone();
            next.warnings = Warnings {
                conflict: conflict.map(Into::into),
                pose_failed,
            };
            assert_eq!(next.dirty(Some(&previous), &view), [true; BAND_COUNT]);
        }
        assert_eq!(changed(Frame { tab: 1, ..frame() }).len(), BAND_COUNT);
        assert_eq!(
            changed(Frame {
                first: 3,
                ..frame()
            })
            .len(),
            BAND_COUNT
        );
    }

    #[test]
    fn changing_the_hovered_value_also_refreshes_help() {
        let view = View {
            tab: 0,
            first: 0,
            count: 2,
            indices: &[7, 3],
        };
        let old = Frame {
            hover: Some(Hit::Row(3, Part::Value)),
            ..frame()
        };
        let mut next = old.clone();
        next.values[1] = 4;
        assert_eq!(next.help(&view), Some((3, 4)));
        let bands = next.dirty(Some(&old), &view);
        assert!(bands[HELP_BAND] && bands[FIRST_ROW + 1]);
        assert!(!bands[HEADER_BAND] && !bands[WARNING_BAND] && !bands[FIRST_ROW]);
    }

    #[test]
    fn partial_uploads_match_a_full_repaint_and_idle_frames_do_nothing() {
        let mut rows = vec![Row::Language(1, Language::Polish), Row::Slider(2, &SLIDER)];
        rows.extend((3..20).map(|id| Row::Switch(id, &SWITCH)));
        let menu = Menu::new(crate::keys::DEFAULT, rows);
        let view = State::default().view(&menu.tabs);
        let mut next = frame();
        next.warnings.conflict = Some("Konflikty klawiszy: ViceHook (F4)".into());
        next.warnings.pose_failed = true;
        let l = layout(1280., 720., next.warnings.lines().count());
        let stride = l.panel.w as usize * 4;
        let mut gpu = vec![0; stride * l.panel.h as usize];
        let mut canvas = Canvas {
            rgba: gpu.clone(),
            fonts: Fonts::load(Language::Polish, |_, _| {}),
            ..Canvas::default()
        };
        let mut paint = |canvas: &mut Canvas, frame: Frame| {
            let mut uploads = Vec::new();
            assert!(canvas.repaint(&menu, &l, &view, frame, |y, h, bytes| {
                uploads.push((y, h));
                gpu[y as usize * stride..(y + h) as usize * stride].copy_from_slice(bytes);
                true
            }));
            uploads
        };
        assert_eq!(paint(&mut canvas, next.clone()), [(0, l.panel.h as u32)]);
        assert!(canvas.repaint(&menu, &l, &view, next.clone(), |_, _, _| panic!()));
        next.warnings.conflict = Some("Konflikty klawiszy: Kerosene (F6)".into());
        let strip = l.warning.scaled(l.scale);
        assert_eq!(
            paint(&mut canvas, next.clone()),
            [(strip.y as u32, strip.h as u32)]
        );

        // Adjacent bands for help and the first two rows merge into one upload.
        next.values[0] = Language::Japanese.index().into();
        next.values[1] = 1;
        next.hover = Some(Hit::Row(view.indices[1], Part::Switch));
        let help = l.help.scaled(l.scale);
        let third = l.rows[2].bounds.scaled(l.scale);
        assert_eq!(
            paint(&mut canvas, next.clone()),
            [(help.y as u32, (third.y - help.y) as u32)]
        );
        next.hover = Some(Hit::Row(1, Part::Next));
        next.values[VISIBLE - 1] = 75;
        // The unchanged first row now separates help from the list updates.
        let second = l.rows[1].bounds.scaled(l.scale);
        let last = l.rows[VISIBLE - 1].bounds.scaled(l.scale);
        assert_eq!(
            paint(&mut canvas, next.clone()),
            [
                (help.y as u32, help.h as u32),
                (second.y as u32, second.h as u32),
                (last.y as u32, last.h as u32),
            ]
        );
        canvas.previous = None;
        canvas.rgba.fill(0);
        assert!(canvas.repaint(&menu, &l, &view, next, |_, _, _| true));
        assert!(canvas.rgba == gpu);
        canvas.id = Some(42);
        assert_eq!(canvas.take(), Some(42));
        assert!(canvas.previous.is_none() && canvas.rgba.is_empty());
        assert_eq!(canvas.take(), None);
    }
}
