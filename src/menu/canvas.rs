//! Only canvas IDs survive a pass. Never retain the borrowed Overlay or its ctx.

use super::{
    BAND_COUNT, BOTTOM_BAND, FIRST_ROW, HEADER_BAND, HELP_BAND, Hit, Host, KeyChord, Language,
    Layout, Menu, Ordering, Overlay, Part, Row, VISIBLE, View, WARNING_BAND, Warnings,
    fonts::Fonts, layout_at_scale, raster::Panel,
};

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Frame {
    tab: usize,
    first: usize,
    pub(super) hover: Option<Hit>,
    values: [i64; VISIBLE],
    binding: KeyChord,
    warnings: Warnings,
}

impl Frame {
    pub fn read(menu: &Menu, host: Host, view: &View, warnings: Warnings) -> Self {
        let cfg = host.config();
        let mut values = [0; VISIBLE];
        for (value, &index) in values.iter_mut().zip(view.indices) {
            *value = match &menu.rows[index] {
                Row::MenuKey(_) => 0, // Set after processing clicks.
                Row::Switch(v, _) => i64::from(v.load(Ordering::Relaxed)),
                Row::Choice(v, ..) => v.load(Ordering::Relaxed) as i64,
                Row::Slider(v, _) => i64::from(v.load(Ordering::Relaxed)),
                Row::Language(id, _) => i64::from(cfg.get_choice(*id)),
            };
        }
        Self {
            tab: view.tab,
            first: view.first,
            values,
            warnings,
            ..Self::default()
        }
    }

    pub fn set_input(&mut self, menu: &Menu, view: &View, binding: KeyChord, capturing: bool) {
        self.binding = binding;
        if let Some(slot) = view
            .indices
            .iter()
            .position(|&i| matches!(menu.rows[i], Row::MenuKey(_)))
        {
            self.values[slot] = i64::from(capturing);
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
        bands[HELP_BAND] = old.help(view) != self.help(view);
        for (slot, &i) in view.indices.iter().enumerate() {
            bands[FIRST_ROW + slot] =
                old.values[slot] != self.values[slot] || old.part(i) != self.part(i) || rebound;
        }
        bands
    }
}

// Rows and their order are immutable for the session. Tab and scroll
// identify the visible slice. Hover and the menu shortcut never affect wrapping.
#[derive(PartialEq)]
struct HelpKey {
    tab: usize,
    first: usize,
    values: [i64; VISIBLE],
    language: Language,
    scale: f32,
    overlay_scale: Option<f32>,
}

#[derive(Default)]
pub(super) struct Canvas {
    fonts: Fonts,
    help: Option<(HelpKey, usize)>,
    id: Option<u32>,
    size: (u32, u32),
    scale: f32,
    rgba: Vec<u8>,
    previous: Option<Frame>,
}

impl Canvas {
    pub fn set_fonts(&mut self, fonts: Fonts) {
        self.fonts = fonts;
        self.help = None;
        self.previous = None;
    }

    pub fn fit_help(
        &mut self,
        surface: &Overlay,
        menu: &Menu,
        l: &Layout,
        view: &View,
        frame: &Frame,
    ) -> Layout {
        // Clear before measuring so the paint pass can reuse the new masks.
        if self.scale != l.scale {
            self.fonts.clear_masks();
            self.scale = l.scale;
            self.previous = None;
        }
        let mut panel = if self.fonts.is_empty() {
            Panel::overlay(l, surface, &mut self.fonts)
        } else {
            Panel::new(l, &mut [], &mut self.fonts)
        };
        let key = HelpKey {
            tab: view.tab,
            first: view.first,
            values: frame.values,
            language: menu.language,
            scale: l.scale,
            overlay_scale: panel.overlay_scale(),
        };
        let lines = if let Some((old, lines)) = &self.help
            && *old == key
        {
            *lines
        } else {
            let mut lines = 1;
            for (&index, value) in view.indices.iter().zip(frame.values) {
                lines = lines.max(panel.help_lines(&menu.rows[index], value).len());
                if lines == super::MAX_HELP_LINES {
                    break;
                }
            }
            self.help = Some((key, lines));
            lines
        };
        layout_at_scale(l.width, l.height, l.warning, l.scale, lines)
    }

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
        if self.size != size {
            self.destroy(surface);
            self.size = size;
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

    const PACK: crate::ChoiceEntry = crate::ChoiceEntry {
        group: "",
        key: "intimacy.pack",
        label: "Pakiet",
        help: "Wybierz pakiet animacji.",
        kind: bbc_mods::switches::ChoiceKind::Rust {
            values: Vec::new,
            get: || 0,
            set: |_| {},
        },
    };

    // Deterministic host text metrics even on a machine without system fonts.
    fn surface() -> Overlay {
        use pengvin_mod::overlay::{MeshVertex, Utf8};
        macro_rules! stub {
            ($($arg:ty),* $(; $ret:ty = $value:expr)?) => {{
                unsafe extern "C" fn callback(_: usize, $(_: $arg),*) $(-> $ret)? { $($value)? }
                callback
            }};
        }
        unsafe extern "C" fn measure(_: usize, text: Utf8, scale: f32, w: *mut f32, h: *mut f32) {
            // SAFETY: Overlay::measure supplies two live f32 outputs.
            unsafe {
                *w = text.len as f32 * 8. * scale;
                *h = 16. * scale;
            }
        }
        let shape = stub!(f32, f32, f32, f32, f32, f32, f32, f32, f32);
        let image = stub!(Utf8,f32,f32,f32,f32,f32,f32,f32,f32; i32 = 1);
        let draw = stub!(u32,f32,f32,f32,f32,f32,f32,f32,f32; i32 = 1);
        Overlay {
            size: size_of::<Overlay>() as u32,
            ctx: 0,
            width: 1920.,
            height: 1080.,
            rect: shape,
            line: shape,
            outline: stub!(f32, f32, f32, f32, f32, f32, f32, f32, f32, f32),
            text: stub!(f32, f32, Utf8, f32, f32, f32, f32, f32, i32),
            measure,
            image,
            image_add: image,
            push_clip: stub!(f32, f32, f32, f32),
            pop_clip: stub!(),
            canvas_create: stub!(u32,u32; u32 = 1),
            canvas_update: stub!(u32,*const u8,usize,u32; i32 = 1),
            canvas_draw: draw,
            canvas_draw_add: draw,
            canvas_destroy: stub!(u32),
            image_release: stub!(Utf8; i32 = 1),
            image_load_memory: stub!(u64,*const u8,usize,*mut u32,*mut u32; i32 = 1),
            image_draw_memory: stub!(u64,f32,f32,f32,f32,f32,f32,f32,f32,i32; i32 = 1),
            image_release_memory: stub!(u64; i32 = 1),
            canvas_update_rect: stub!(u32,u32,u32,u32,u32,*const u8,usize,u32; i32 = 1),
            circle: stub!(f32, f32, f32, f32, f32, f32, f32, f32),
            triangle: stub!(f32, f32, f32, f32, f32, f32, f32, f32, f32, f32),
            rect_gradient: stub!(f32, f32, f32, f32, *const [f32; 4]),
            draw_mesh: stub!(u32, *const MeshVertex, usize, *const u32, usize),
        }
    }

    #[test]
    fn help_fits_the_visible_values_and_keeps_rows_still_on_hover() {
        use crate::menu::{FIRST_ROW, HELP_BAND, Pointer};
        let menu = Menu::new(
            crate::keys::DEFAULT,
            vec![
                Row::Switch(false.into(), SWITCH),
                Row::Choice(
                    0.into(),
                    PACK,
                    vec!["Krótki".into(), "W".repeat(165), "W".repeat(900)],
                ),
                Row::Slider(100.into(), SLIDER),
            ],
        );
        let surface = surface();
        let base = layout(surface.width, surface.height, 0);
        let view = menu.state().view(&menu.tabs);
        for fonts in [Fonts::default(), Fonts::load(Language::Polish, |_, _| {})] {
            let mut canvas = Canvas::default();
            canvas.set_fonts(fonts);
            let mut f = frame();
            let short = canvas.fit_help(&surface, &menu, &base, &view, &f);
            assert_eq!(short.help.h, 67.);
            canvas.draw(&surface, &menu, &short, &view, f.clone());
            f.values[1] = 1;
            let long = canvas.fit_help(&surface, &menu, &base, &view, &f);
            assert_eq!(long.scale, short.scale);
            assert!((109.0..=130.0).contains(&long.help.h));
            if canvas.fonts.is_empty() {
                let mut panel = Panel::overlay(&long, &surface, &mut canvas.fonts);
                let lines = panel.help_lines(&menu.rows[1], 1);
                assert_eq!(lines.len(), 3);
                assert_eq!(format!("{}{}", lines[0].0, lines[1].0), "W".repeat(165));
                assert_eq!(lines[2].0, PACK.help);
                assert_ne!(lines[0].1, lines[2].1);
            }
            canvas.draw(&surface, &menu, &long, &view, f.clone());
            if !canvas.fonts.is_empty() {
                assert_eq!(canvas.size, (long.panel.w as u32, long.panel.h as u32));
                let panel = Panel::new(&long, &mut canvas.rgba, &mut canvas.fonts);
                assert_eq!(panel.edge(HELP_BAND), long.help.scaled(long.scale).y as u32);
                assert_eq!(
                    panel.edge(FIRST_ROW),
                    long.rows[0].bounds.scaled(long.scale).y as u32
                );
                assert_eq!(panel.edge(BAND_COUNT), canvas.size.1);
            }
            for (slot, &index) in view.indices.iter().enumerate() {
                let pos = long.pixels(long.rows[slot].next).center();
                let (_, l, current, _) = menu.frame(Pointer::Output(pos), |v| {
                    (canvas.fit_help(&surface, &menu, &base, v, &f), f.clone())
                });
                assert!(matches!(current.hover, Some(Hit::Row(i, _)) if i == index));
                assert_eq!(l.pixels(l.rows[slot].next).center(), pos);
                f = current;
            }
            f.values[1] = 2;
            assert_eq!(
                canvas.fit_help(&surface, &menu, &base, &view, &f).help.h,
                130.
            );
            f.values[1] = 0;
            assert_eq!(
                canvas.fit_help(&surface, &menu, &base, &view, &f).help.h,
                67.
            );
        }
    }

    #[test]
    fn a_queued_scroll_or_tab_change_remeasures_before_the_next_press() {
        use crate::menu::Pointer;
        const LONG: crate::SwitchEntry = crate::SwitchEntry {
            key: "intimacy.enabled",
            help: "Ten długi opis przełącznika zajmuje dwie linie. Po przewinięciu listy znika z widoku i pierwszy wiersz przesuwa się do góry razem z pozostałymi.",
            ..SWITCH
        };
        let mut rows = vec![Row::Switch(false.into(), LONG)];
        rows.extend((2..=16).map(|_| Row::Switch(false.into(), SWITCH)));
        rows.push(Row::MenuKey(Language::English));
        let menu = Menu::new(crate::keys::DEFAULT, rows);
        let surface = surface();
        let base = layout(surface.width, surface.height, 0);
        let mut canvas = Canvas::default();
        let mut prepare = |v: &View| {
            let f = frame();
            (canvas.fit_help(&surface, &menu, &base, v, &f), f)
        };
        let (_, tall, _, _) = menu.frame(Pointer::Missing, &mut prepare);
        let short = layout_at_scale(base.width, base.height, base.warning, base.scale, 1);
        assert!(tall.help.h > short.help.h);
        let top = short.pixels(short.rows[0].bounds);
        let press = Pointer::Output((top.x + 5., top.y + 1.));
        menu.state().mouse(false, -1, Pointer::Missing);
        menu.state().mouse(true, 0, press);
        menu.state().mouse(false, 0, Pointer::Missing);
        menu.state().mouse(
            true,
            0,
            Pointer::Output(short.pixels(short.tabs[1]).center()),
        );
        menu.state().mouse(false, 0, Pointer::Missing);
        menu.state().mouse(true, 0, press);
        let (view, l, f, clicks) = menu.frame(Pointer::Missing, prepare);
        assert_eq!(clicks[0].hit, Some(Hit::Row(2, Part::Switch)));
        assert_eq!(clicks[1].hit, Some(Hit::Tab(1)));
        assert_eq!(clicks[2].hit, Some(Hit::Row(16, Part::Bind)));
        assert_eq!(view.tab, 1);
        assert_eq!(f.hover, clicks[2].hit);
        assert_eq!(l.help.h, short.help.h);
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
        let mut rows = vec![
            Row::Language(1, Language::Polish),
            Row::Slider(100.into(), SLIDER),
        ];
        rows.extend((3..20).map(|_| Row::Switch(false.into(), SWITCH)));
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
