//! Painting is split at row boundaries so a hover never needs to repaint the list.
use std::borrow::Cow;

use super::{
    raster::{Align::*, Color, Panel},
    split_line, Language, Menu, Part, Rect, Row, View, Warnings, BOTTOM_BAND, CENTER, FIRST_ROW,
    HEADER_BAND, HELP_BAND, HELP_HEADER, HELP_LINE, LIST_HEIGHT, MAX_HELP_LINES, VISIBLE,
    WARNING_BAND, WARNING_LINE, WIDTH,
};

const VALUE_SIZE: f32 = 18.;
const HELP_SIZE: f32 = 17.;
const HELP_WIDTH: f32 = WIDTH - 72.;

const TEXT: Color = [231, 238, 246, 255];
const MUTED: Color = [170, 189, 207, 255];
const ACCENT: Color = [91, 222, 198, 255];
const WARNING: Color = [255, 197, 112, 255];
const HOVER: Color = [24, 55, 64, 255];
const EDGE: Color = [57, 78, 96, 255];
const BUTTON: Color = [35, 51, 68, 255];
const PANEL: Color = [15, 23, 34, 255];
const INSET: Color = [20, 32, 46, 255];

const VERSION_AREA: Rect = Rect::new(242., 2., 120., 64.);
pub(super) const HINT_X: f32 = WIDTH - 422.;

pub(super) fn pengvin_area(version_width: f32) -> Rect {
    let x = VERSION_AREA.x + version_width.min(VERSION_AREA.w) + 20.;
    Rect::new(x, 2., HINT_X - 16. - x, 64.)
}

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
            self.fill(Rect::new(x, 0., 1., self.layout.logical_height), EDGE, 0.);
        }
    }

    pub fn header(&mut self, menu: &Menu, view: &View, hover: Option<usize>, binding: &str) {
        self.band(HEADER_BAND, PANEL);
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
        let version = concat!("v", env!("CARGO_PKG_VERSION"));
        let version_width = self.width(version, self.px(16.)) / self.layout.scale;
        self.text(VERSION_AREA, version, 16., MUTED, Left);
        self.text(
            pengvin_area(version_width),
            &menu.pengvin_label,
            16.,
            MUTED,
            Left,
        );
        let hint = format!("{binding} / Esc");
        self.text(
            Rect::new(HINT_X, 0., 384., 64.),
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
        self.band(FIRST_ROW + slot, PANEL);
        self.frame_edges();
        let r = &self.layout.rows[slot];
        let Some((row, hover)) = row else { return };
        let y = r.bounds.center().1;
        if view.count > VISIBLE {
            let list_y = self.layout.rows[0].bounds.y;
            let unit = LIST_HEIGHT / view.count as f32;
            self.fill(Rect::new(WIDTH - 14., list_y, 4., LIST_HEIGHT), EDGE, 2.);
            self.fill(
                Rect::new(
                    WIDTH - 14.,
                    list_y + unit * view.first as f32,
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
        let area = r.value_area();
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
            self.text(area, label, VALUE_SIZE, ACCENT, Center);
        }
    }

    pub fn warnings(&mut self, warnings: &Warnings) {
        let strip = self.layout.warning;
        if strip.h == 0. {
            return;
        }
        self.band(WARNING_BAND, [46, 37, 29, 255]);
        self.fill(Rect::new(16., strip.y + 5., 3., strip.h - 10.), WARNING, 1.);
        for (i, text) in warnings.lines().enumerate() {
            self.text(
                Rect::new(
                    36.,
                    strip.y + i as f32 * WARNING_LINE,
                    WIDTH - 72.,
                    WARNING_LINE,
                ),
                text,
                17.,
                WARNING,
                Left,
            );
        }
        self.frame_edges();
    }

    // Use the same snapped column and text metrics as row(). Only choices
    // too wide at normal size need a second copy, in full, above the list.
    pub fn help_lines<'a>(&mut self, row: &'a Row, value: i64) -> Vec<(Cow<'a, str>, Color)> {
        let column = self.layout.rows[0].value_area().scaled(self.layout.scale).w;
        let selection = row
            .value_label(value)
            .filter(|s| self.width(s, self.px(VALUE_SIZE)) > column);
        let limit = Rect::new(36., 0., HELP_WIDTH, HELP_LINE)
            .scaled(self.layout.scale)
            .w;
        let px = self.px(HELP_SIZE);
        let mut lines = Vec::with_capacity(MAX_HELP_LINES);
        for (mut rest, color) in [(selection.unwrap_or(""), TEXT), (row.text().1, MUTED)] {
            while !rest.is_empty() && lines.len() < MAX_HELP_LINES {
                let (line, tail) = split_line(rest, |s| self.width(s, px) <= limit);
                let text = if lines.len() + 1 == MAX_HELP_LINES && !tail.is_empty() {
                    Cow::Owned(format!("{line}…"))
                } else {
                    Cow::Borrowed(line)
                };
                lines.push((text, color));
                rest = tail;
            }
        }
        lines
    }

    pub fn help(&mut self, view: &View, help: Option<(&Row, i64)>) {
        self.band(HELP_BAND, INSET);
        let y = self.layout.help.y;
        self.fill(Rect::new(0., y, WIDTH, 1.), EDGE, 0.);
        let range = format!(
            "{}–{}  /  {}",
            (view.first + 1).min(view.count),
            view.first + view.indices.len(),
            view.count
        );
        self.text(
            Rect::new(WIDTH - 186., y + 8., 150., 28.),
            &range,
            16.,
            MUTED,
            Right,
        );
        if let Some((row, value)) = help {
            let label = row.text().0;
            self.text(
                Rect::new(36., y + 8., HELP_WIDTH - 160., 28.),
                label,
                18.,
                ACCENT,
                Left,
            );
            let mut area = Rect::new(36., y + HELP_HEADER, HELP_WIDTH, HELP_LINE);
            for (line, color) in self.help_lines(row, value) {
                self.text(area, &line, HELP_SIZE, color, Left);
                area.y += HELP_LINE;
            }
        }
        self.frame_edges();
    }

    pub fn bottom(&mut self) {
        self.band(BOTTOM_BAND, PANEL);
        self.fill(
            Rect::new(0., self.layout.logical_height - 1., WIDTH, 1.),
            EDGE,
            0.,
        );
        self.frame_edges();
    }
}
