//! Painting is split at row boundaries so a hover never needs to repaint the list.
use super::{
    CENTER, FOOTER, HEADER, HEIGHT, Language, Menu, Part, Rect, Row, VISIBLE, View, WIDTH,
    canvas::Frame,
    raster::{Align::*, Color, Panel},
    split_line,
};

const TEXT: Color = [231, 238, 246, 255];
const MUTED: Color = [170, 189, 207, 255];
const ACCENT: Color = [91, 222, 198, 255];
const WARNING: Color = [255, 197, 112, 255];
const HOVER: Color = [24, 55, 64, 255];
const EDGE: Color = [57, 78, 96, 255];
const BUTTON: Color = [35, 51, 68, 255];
const PANEL: Color = [15, 23, 34, 255];
const INSET: Color = [20, 32, 46, 255];
const POSE_WARNING: &str =
    "PoseAndUpdateFused (+0x4da5740): HOOK_BYTES_DIFFER (2). Disable Kerosene and restart.";

impl Row {
    fn value_label(&self, value: i64) -> Option<&str> {
        match self {
            Self::Choice(_, _, labels) => {
                Some(labels.get(value as usize).map_or("—", String::as_str))
            }
            Self::Language(..) => Some(Language::from_index(value as u32).catalog().language_name),
            _ => None,
        }
    }
}

impl Panel<'_> {
    fn frame_edges(&mut self) {
        for x in [0., WIDTH - 1.] {
            self.fill(Rect::new(x, 0., 1., HEIGHT), EDGE, 0.);
        }
    }

    pub fn header(&mut self, menu: &Menu, view: &View, hover: Option<usize>, binding: &str) {
        self.band(0, PANEL);
        // Subtle slate-to-teal gradient and three diagonal facets.
        for y in 0..64 {
            let t = y as u8 / 4;
            self.fill(
                Rect::new(0., y as f32, WIDTH, 1.),
                [22 - t / 2, 48 - t, 59 - t, 255],
                0.,
            );
            for i in 0..3 {
                let x = CENTER + (i as f32 - 1.) * 24. + (32. - y as f32) * 0.6;
                self.fill(
                    Rect::new(x, y as f32, 11., 1.),
                    [27 - t / 2, 61 - t, 70 - t, 255],
                    0.,
                );
            }
        }
        self.fill(Rect::new(0., 0., WIDTH, 1.), EDGE, 0.);
        self.fill(Rect::new(32., 19., 4., 28.), ACCENT, 2.);
        self.text(
            Rect::new(50., 0., 190., 64.),
            "VISF-PengVIn",
            27.,
            TEXT,
            Left,
        );
        self.text(
            Rect::new(242., 2., 200., 64.),
            concat!("v", env!("CARGO_PKG_VERSION")),
            16.,
            MUTED,
            Left,
        );
        let hint = format!("{binding} / Esc");
        self.text(
            Rect::new(WIDTH - 422., 0., 384., 64.),
            &hint,
            18.,
            ACCENT,
            Right,
        );

        for (i, &tab) in self.layout.tabs.iter().enumerate() {
            let (bg, fg) = if i == view.tab {
                ([26, 66, 72, 255], ACCENT)
            } else if hover == Some(i) {
                (BUTTON, TEXT)
            } else {
                (INSET, MUTED)
            };
            self.fill(tab, bg, 7.);
            if i == view.tab {
                self.fill(
                    Rect::new(tab.x + 24., tab.y + tab.h - 2., tab.w - 48., 2.),
                    ACCENT,
                    1.,
                );
            }
            self.text(
                Rect::new(tab.x + 10., tab.y, tab.w - 20., tab.h),
                menu.titles[i],
                19.,
                fg,
                Center,
            );
        }
        self.frame_edges();
    }

    pub fn row(
        &mut self,
        slot: usize,
        view: &View,
        row: Option<(&Row, Option<Part>)>,
        value: i64,
        binding: super::KeyChord,
    ) {
        self.band(slot + 1, PANEL);
        self.frame_edges();
        let r = &self.layout.rows[slot];
        let Some((row, hover)) = row else { return };
        let y = r.bounds.center().1;
        if view.count > VISIBLE {
            let unit = (FOOTER - HEADER) / view.count as f32;
            self.fill(
                Rect::new(WIDTH - 14., HEADER, 4., FOOTER - HEADER),
                EDGE,
                2.,
            );
            self.fill(
                Rect::new(
                    WIDTH - 14.,
                    HEADER + unit * view.first as f32,
                    4.,
                    unit * VISIBLE as f32,
                ),
                ACCENT,
                2.,
            );
        }
        if hover.is_some() {
            self.fill(r.bounds, HOVER, 6.);
            self.fill(Rect::new(r.bounds.x, y - 14., 3., 28.), ACCENT, 1.5);
        } else {
            self.fill(
                Rect::new(36., r.bounds.y, WIDTH - 78., 1.),
                [31, 44, 58, 255],
                0.,
            );
        }
        let end = if matches!(row, Row::Switch(..)) {
            r.switch.x
        } else {
            r.prev.x
        };
        self.text(
            Rect::new(36., y - 18., end - 56., 36.),
            row.text().0,
            19.,
            TEXT,
            Left,
        );

        if matches!(row, Row::Switch(..)) {
            let on = value != 0;
            let track = r.switch;
            self.fill(track, if on { ACCENT } else { EDGE }, track.h / 2.);
            let x = track.x + if on { track.w - 23. } else { 3. };
            self.fill(
                Rect::new(x, y - 10., 20., 20.),
                if on { PANEL } else { TEXT },
                10.,
            );
            return;
        }
        if let Row::MenuKey(lang) = row {
            let area = Rect::new(
                r.prev.x,
                r.value.y,
                r.next.x + r.next.w - r.prev.x,
                r.value.h,
            );
            let prompt = if value == 0 {
                crate::keys::label(binding)
            } else if *lang == Language::Polish {
                "Naciśnij klawisz…".to_owned()
            } else {
                "Press a key…".to_owned()
            };
            self.fill(area, if value != 0 { ACCENT } else { BUTTON }, 6.);
            self.text(
                area,
                &prompt,
                18.,
                if value != 0 { PANEL } else { TEXT },
                Center,
            );
            return;
        }
        let slider = matches!(row, Row::Slider(..));
        for (rect, part, symbol) in [
            (r.prev, Part::Prev, if slider { "-" } else { "<" }),
            (r.next, Part::Next, if slider { "+" } else { ">" }),
        ] {
            let hot = hover == Some(part);
            self.fill(rect, if hot { ACCENT } else { BUTTON }, 6.);
            self.text(rect, symbol, 22., if hot { PANEL } else { TEXT }, Center);
        }
        if hover == Some(Part::Value) {
            self.fill(r.value, BUTTON, 5.);
        }
        let area = Rect::new(r.value.x + 10., r.value.y, r.value.w - 20., r.value.h);
        if let Row::Slider(_, e) = row {
            let fraction = (value as i32 - e.min) as f32 / (e.max - e.min) as f32;
            let bar = Rect::new(area.x + 8., y - 2., area.w - 88., 5.);
            self.fill(bar, EDGE, 2.5);
            self.fill(
                Rect {
                    w: bar.w * fraction,
                    ..bar
                },
                ACCENT,
                2.5,
            );
            self.fill(
                Rect::new(bar.x + bar.w * fraction - 6., y - 6., 12., 12.),
                ACCENT,
                6.,
            );
            self.text(area, &format!("{value}%"), 18., TEXT, Right);
        } else if let Some(label) = row.value_label(value) {
            self.text(area, label, 18., ACCENT, Center);
        }
    }

    pub fn footer(&mut self, view: &View, help: Option<(&Row, i64)>, frame: &Frame) {
        self.band(VISIBLE + 1, INSET);
        self.fill(Rect::new(0., FOOTER, WIDTH, 1.), EDGE, 0.);
        let width = WIDTH - 72.;
        let range = format!(
            "{}–{}  /  {}",
            (view.first + 1).min(view.count),
            view.first + view.indices.len(),
            view.count
        );
        self.text(
            Rect::new(WIDTH - 186., FOOTER + 8., 150., 28.),
            &range,
            16.,
            MUTED,
            Right,
        );
        if let Some((row, value)) = help {
            let (label, description) = row.text();
            self.text(
                Rect::new(36., FOOTER + 8., width - 160., 28.),
                label,
                18.,
                ACCENT,
                Left,
            );
            let px = self.px(17.);
            let limit = width * self.layout.scale;
            // Give the unabridged selection the full width before wrapping the help.
            let mut i = 0;
            for (mut rest, color) in [
                (row.value_label(value).unwrap_or(""), TEXT),
                (description, MUTED),
            ] {
                while !rest.is_empty() && i < 3 {
                    let (line, tail) = split_line(rest, |s| self.width(s, px) <= limit);
                    let area = Rect::new(36., FOOTER + 36. + i as f32 * 21., width, 21.);
                    if i == 2 && !tail.is_empty() {
                        self.text(area, &format!("{line}…"), 17., color, Left);
                    } else {
                        self.text(area, line, 17., color, Left);
                    }
                    rest = tail;
                    i += 1;
                }
            }
        }
        let warnings = [
            frame.warning.as_deref(),
            frame.pose_failed.then_some(POSE_WARNING),
        ];
        let active = warnings.iter().flatten().count();
        let strip = Rect::new(0., HEIGHT - 48., WIDTH, 48.);
        self.fill(
            strip,
            if active > 0 { [46, 37, 29, 255] } else { PANEL },
            0.,
        );
        self.fill(Rect::new(0., strip.y, WIDTH, 1.), EDGE, 0.);
        if active > 0 {
            self.fill(Rect::new(16., strip.y + 8., 3., 32.), WARNING, 1.);
            let h = strip.h / active as f32;
            for (i, text) in warnings.into_iter().flatten().enumerate() {
                self.text(
                    Rect::new(36., strip.y + i as f32 * h, width, h),
                    text,
                    17.,
                    WARNING,
                    Left,
                );
            }
        }
        self.fill(Rect::new(0., HEIGHT - 1., WIDTH, 1.), EDGE, 0.);
        self.frame_edges();
    }
}
