//! Only canvas IDs survive a pass. Never retain the borrowed Overlay or its ctx.

use super::{
    Arc, Hit, Host, KeyChord, Layout, Menu, Ordering, Overlay, POSE_HOOK_BYTES_DIFFER, Part, Row,
    VISIBLE, View, fonts::Fonts, raster::Panel, slider_percent,
};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Frame {
    tab: usize,
    first: usize,
    hover: Option<Hit>,
    values: [i64; VISIBLE],
    binding: KeyChord,
    pub warning: Option<Arc<str>>,
    pub pose_failed: bool,
}

impl Frame {
    pub fn read(
        menu: &Menu,
        host: Host,
        view: &View,
        hover: Option<Hit>,
        warning: Option<Arc<str>>,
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
            warning,
            binding,
            pose_failed: POSE_HOOK_BYTES_DIFFER.load(Ordering::Acquire),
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
            _ if self.tab == 1 => None,
            _ => view.indices.first().copied(),
        }?;
        let slot = view.indices.iter().position(|&i| i == index)?;
        Some((index, self.values[slot]))
    }

    fn paint(&self, panel: &mut Panel, menu: &Menu, view: &View, dirty: &[bool; VISIBLE + 2]) {
        if dirty[0] {
            panel.header(
                menu,
                view,
                self.tab_hover(),
                &crate::keys::label(self.binding),
            );
        }
        for (slot, &changed) in dirty[1..=VISIBLE].iter().enumerate() {
            if changed {
                let row = view
                    .indices
                    .get(slot)
                    .map(|&i| (&menu.rows[i], self.part(i)));
                panel.row(slot, view, row, self.values[slot], self.binding);
            }
        }
        if dirty[VISIBLE + 1] {
            panel.footer(
                view,
                self.help(view).map(|(i, value)| (&menu.rows[i], value)),
                self,
            );
        }
    }

    // One horizontal band each for the header, visible slots and footer.
    fn dirty(&self, previous: Option<&Self>, view: &View) -> [bool; VISIBLE + 2] {
        let Some(old) = previous.filter(|o| (o.tab, o.first) == (self.tab, self.first)) else {
            return [true; VISIBLE + 2];
        };
        let mut bands = [false; VISIBLE + 2];
        bands[0] = old.binding != self.binding || old.tab_hover() != self.tab_hover();
        for (slot, &i) in view.indices.iter().enumerate() {
            bands[slot + 1] = old.values[slot] != self.values[slot]
                || old.part(i) != self.part(i)
                || (self.tab == 1 && old.binding != self.binding);
        }
        bands[VISIBLE + 1] = old.warning != self.warning
            || old.pose_failed != self.pose_failed
            || old.help(view) != self.help(view);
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
            frame.paint(&mut panel, menu, view, &[true; VISIBLE + 2]);
            return;
        }
        let p = l.panel;
        let size = (p.w as u32, p.h as u32);
        if self.size != size || self.scale != l.scale {
            self.destroy(surface);
            self.fonts.clear_masks();
            self.size = size;
            self.scale = l.scale;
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
            warning: None,
            pose_failed: false,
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
            [2, VISIBLE + 1]
        );
        assert_eq!(
            changed(Frame {
                warning: Some("Konflikt".into()),
                ..frame()
            }),
            [VISIBLE + 1]
        );
        assert_eq!(
            changed(Frame {
                pose_failed: true,
                ..frame()
            }),
            [VISIBLE + 1]
        );
        assert_eq!(changed(Frame { tab: 1, ..frame() }).len(), VISIBLE + 2);
        assert_eq!(
            changed(Frame {
                first: 3,
                ..frame()
            })
            .len(),
            VISIBLE + 2
        );
    }

    #[test]
    fn changing_the_hovered_value_also_refreshes_its_footer() {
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
        assert!(bands[2] && bands[VISIBLE + 1]);
        assert!(!bands[0] && !bands[1]);
    }

    #[test]
    fn partial_uploads_match_a_full_repaint_and_idle_frames_do_nothing() {
        let mut rows = vec![Row::Language(1, Language::Polish), Row::Slider(2, &SLIDER)];
        rows.extend((3..20).map(|id| Row::Switch(id, &SWITCH)));
        let menu = Menu::new(crate::keys::DEFAULT, rows);
        let view = State::default().view(&menu.tabs);
        let l = layout(1280., 720.);
        let stride = l.panel.w as usize * 4;
        let mut gpu = vec![0; stride * l.panel.h as usize];
        let mut canvas = Canvas {
            rgba: gpu.clone(),
            fonts: Fonts::load(Language::Polish, |_, _| {}),
            ..Canvas::default()
        };
        let mut next = frame();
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
        next.values[0] = Language::Japanese.index().into();
        next.values[1] = 1;
        next.hover = Some(Hit::Row(view.indices[1], Part::Switch));
        let rects = paint(&mut canvas, next.clone());
        assert_eq!(rects.len(), 2);
        assert_eq!(
            rects[0].0,
            l.pixels(l.rows[0].bounds).y as u32 - l.panel.y as u32
        );
        assert_eq!(
            rects[0].1,
            l.pixels(l.rows[0].bounds).h as u32 + l.pixels(l.rows[1].bounds).h as u32
        );
        next.hover = Some(Hit::Row(1, Part::Next));
        next.values[VISIBLE - 1] = 75;
        next.warning = Some("Konflikty klawiszy: ViceHook (F4)".into());
        next.pose_failed = true;
        assert_eq!(paint(&mut canvas, next.clone()).len(), 2);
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
