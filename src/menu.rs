//! Native VISF settings panel. Only the script thread applies edits to VISF.
//! The overlay resolves queued input against the same geometry and cursor as hover.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use pengvin_mod::actions::{ActionId, KeyChord};
use pengvin_mod::config::{Config, ConfigId};
use pengvin_mod::input::{BLOCK_KEYBOARD, BLOCK_MOUSE, MOUSE_LEFT, POINTER_IN_WINDOW, PointerView, VK_F4};
use pengvin_mod::overlay::Overlay;
use pengvin_mod::{Host, LogLevel};

use crate::{
    ChoiceEntry, Language, POSE_HOOK_BYTES_DIFFER, Slider, SwitchEntry, is_keybind_choice,
    is_layout_choice, slider_percent,
};

const ESC: u8 = 0x1b;
const DISMISS: &str = "intimacy.dismiss_all_followers";
static OPEN: AtomicBool = AtomicBool::new(false);
// Also reconcile the result of the two-pass startup migration on the first tick.
static BINDINGS_CHANGED: AtomicBool = AtomicBool::new(true);

pub fn is_open() -> bool {
    OPEN.load(Ordering::Acquire)
}

pub fn register_toggle(host: Host) -> Result<ActionId, String> {
    host.actions()
        .action("toggle_menu", "Toggle VISF Settings Menu")
        .default_key(KeyChord::key(VK_F4))
        .on_trigger(toggle_menu, 0)
        .ok_or_else(|| "VISF: could not register toggle_menu".to_owned())
}

// PengVIn dispatches actions on the script thread. Keep the guard through all input calls.
unsafe extern "C" fn toggle_menu(_: usize, _: ActionId) {
    let _ = std::panic::catch_unwind(|| {
        let Some(host) = crate::active_host() else { return };
        if is_open() {
            Menu::close(*host);
        } else if host.input().focus(true) {
            host.input().set_cursor_visible(true);
            OPEN.store(true, Ordering::Release);
        }
    });
}

pub enum Row {
    Switch(ConfigId, &'static SwitchEntry),
    Choice(ConfigId, &'static ChoiceEntry, Vec<String>),
    Slider(ConfigId, &'static Slider),
    Language(ConfigId, Language),
}

pub fn apply_choice(cfg: &Config, id: ConfigId, entry: &ChoiceEntry, index: usize) {
    if entry.get() != index {
        entry.set(index);
        if is_layout_choice(entry.key) || is_keybind_choice(entry.key) {
            BINDINGS_CHANGED.store(true, Ordering::Release);
        }
    }
    // This two-value choice queues an action. Do not replay it on the next launch.
    if entry.key == DISMISS && index != 0 {
        cfg.set_choice(id, 0);
    }
}

fn cycle(index: usize, len: usize, forward: bool) -> usize {
    // A custom binding may be displayed after the last selectable option.
    if forward {
        if index >= len.saturating_sub(1) {
            0
        } else {
            index + 1
        }
    } else if index == 0 || index >= len {
        len.saturating_sub(1)
    } else {
        index - 1
    }
}

const TAB_COUNT: usize = 3;

fn tab_titles(lang: Language) -> [&'static str; TAB_COUNT] {
    let general = match lang {
        Language::Polish => "Ogólne",
        Language::English => "General",
        Language::French => "Général",
        Language::German => "Allgemein",
        Language::Italian => "Generale",
        Language::SpanishSpain | Language::SpanishMexico => "General",
        Language::PortugueseBrazil => "Geral",
        Language::Russian => "Общие",
        Language::Japanese => "一般",
        Language::Korean => "일반",
        Language::ChineseSimplified => "常规",
        Language::ChineseTraditional => "一般",
    };
    let catalog = lang.catalog();
    [
        general,
        catalog.launcher_keyboard_mouse,
        catalog.launcher_controller,
    ]
}

// Stable sort within each group keeps the registered action order for both devices.
fn tab_order(key: &str) -> (usize, u8) {
    match key {
        "intimacy.key_preset" => (1, 0),
        k if k.starts_with("intimacy.key_") => (1, 1),
        "intimacy.controller_swap" => (2, 0),
        "intimacy.rumble_level" | "intimacy.ds_haptics" | "intimacy.ds_triggers" => (2, 1),
        k if k.starts_with("intimacy.pad_") => (2, 2),
        visf_locales::LANGUAGE_KEY => (0, 0),
        "intimacy.enabled" => (0, 1),
        "intimacy.pack"
        | "intimacy.vocal_intensity"
        | "intimacy.scene_camera"
        | "intimacy.free_scene_movement"
        | "intimacy.scene_toasts" => (0, 2),
        "intimacy.auto_undress"
        | "intimacy.erect_pose"
        | "intimacy.auto_size_align"
        | "intimacy.breast_physics"
        | "intimacy.butt_physics" => (0, 3),
        "intimacy.partner_prompts"
        | "intimacy.safehouse_interactions"
        | "intimacy.mandy_sink"
        | "intimacy.mandy_bootycall" => (0, 4),
        "intimacy.flirt"
        | "intimacy.flirt_difficulty"
        | "intimacy.ambient_propositions"
        | "intimacy.strangers"
        | DISMISS => (0, 5),
        "intimacy.escort_dance"
        | "intimacy.escort_solicit"
        | "intimacy.strip_club_job"
        | "intimacy.lucia_fappages_mode" => (0, 6),
        // The pause menu's device selector concerns both devices. Keep future settings visible.
        _ => (0, 7),
    }
}

impl Row {
    fn key(&self) -> &'static str {
        match self {
            Self::Switch(_, e) => e.key,
            Self::Choice(_, e, _) => e.key,
            Self::Slider(_, e) => e.key,
            Self::Language(..) => visf_locales::LANGUAGE_KEY,
        }
    }

    fn text(&self) -> (&'static str, &'static str) {
        match self {
            Self::Switch(_, e) => (e.label, e.help),
            Self::Choice(_, e, _) => (e.label, e.help),
            Self::Slider(_, e) => (e.label, e.help),
            Self::Language(_, lang) => {
                (lang.catalog().language_label, lang.catalog().language_help)
            }
        }
    }

    fn change(&self, cfg: &Config, forward: bool) -> bool {
        match *self {
            Self::Switch(id, e) => {
                let value = !cfg.get_bool(id);
                if !cfg.set_bool(id, value) {
                    return false;
                }
                if e.get() != value {
                    e.set(value);
                }
            }
            Self::Slider(id, e) => {
                let delta = if forward { e.step } else { -e.step };
                let value = slider_percent(e, cfg.get_int(id).saturating_add(i64::from(delta)));
                if !cfg.set_int(id, i64::from(value)) {
                    return false;
                }
                if (e.get)() != value {
                    (e.set)(value);
                }
            }
            Self::Choice(id, e, ref options) => {
                // Both layout lists end with a read-only "Custom" indicator.
                // A custom key's extra label disappears once a standard bind is selected.
                let len = if is_layout_choice(e.key) {
                    options.len() - 1
                } else if is_keybind_choice(e.key) {
                    options.len().min(e.values().len())
                } else {
                    options.len()
                };
                let next = cycle(cfg.get_choice(id) as usize, len, forward);
                if !cfg.set_choice(id, next as u32) {
                    return false;
                }
                apply_choice(cfg, id, e, next);
            }
            Self::Language(id, _) => {
                let next = cycle(cfg.get_choice(id) as usize, Language::ALL.len(), forward);
                return cfg.set_choice(id, next as u32);
            }
        }
        true
    }
}

#[derive(Default)]
struct State {
    last_check: Option<Instant>,
    warning: Option<String>,
    esc_down: bool,
    left_down: bool,
    tab: usize,
    scroll: [usize; TAB_COUNT],
    pending: Vec<MouseEvent>,
    edits: Vec<(usize, bool)>,
}

#[derive(Debug, PartialEq, Eq)]
enum KeyAction {
    Pass,
    Consume,
    Close,
}

impl State {
    fn key(&mut self, vk: u8, down: bool, open: bool) -> KeyAction {
        // Consume repeats and the release of a closing Esc, even after losing focus.
        if vk == ESC && (open || self.esc_down) {
            if !std::mem::replace(&mut self.esc_down, down) && down {
                return KeyAction::Close;
            }
            return KeyAction::Consume;
        }
        if open { KeyAction::Consume } else { KeyAction::Pass }
    }

    // Keep distinct press positions even if several events precede one overlay.
    fn mouse(&mut self, left: bool, wheel: i32, pointer: Pointer) {
        let press = (left && !self.left_down).then_some(pointer);
        self.left_down = left;
        if press.is_some() || wheel != 0 {
            self.pending.push(MouseEvent { press, wheel });
        }
    }

    fn view<'a>(&self, tabs: &'a [Vec<usize>; TAB_COUNT]) -> View<'a> {
        let tab = self.tab;
        let first = self.scroll[tab];
        let count = tabs[tab].len();
        let indices = &tabs[tab][first..(first + VISIBLE).min(count)];
        View {
            tab,
            first,
            count,
            indices,
        }
    }

    fn frame<'a>(
        &mut self,
        menu: &'a Menu,
        layout: &Layout,
        pos: Option<Point>,
    ) -> (View<'a>, Option<Hit>, Vec<Click>) {
        let mut clicks = Vec::new();
        for event in self.pending.drain(..) {
            let tab = self.tab;
            let indices = &menu.tabs[tab];
            let first = &mut self.scroll[tab];
            *first = first
                .saturating_add_signed(-(event.wheel as isize) * 3)
                .min(indices.len().saturating_sub(VISIBLE));
            if let Some(press) = event.press {
                let pos = press.pixels(layout);
                let hit = layout.hit(pos, &indices[*first..], &menu.rows);
                clicks.push(Click {
                    pos,
                    tab,
                    scroll: *first,
                    hit,
                });
                match hit {
                    Some(Hit::Tab(next)) => self.tab = next,
                    Some(Hit::Row(index, part)) => {
                        if let Some(forward) = part.direction() {
                            self.edits.push((index, forward));
                        }
                    }
                    None => {}
                }
            }
        }
        let view = self.view(&menu.tabs);
        // Highlight the press for this frame, then follow the live pointer again.
        let pos = clicks.last().map_or(pos, |click| click.pos);
        let hover = layout.hit(pos, view.indices, &menu.rows);
        (view, hover, clicks)
    }
}

struct MouseEvent {
    press: Option<Pointer>,
    wheel: i32,
}

struct Click {
    pos: Option<Point>,
    tab: usize,
    scroll: usize,
    hit: Option<Hit>,
}

struct View<'a> {
    tab: usize,
    first: usize,
    count: usize,
    indices: &'a [usize],
}

pub struct Menu {
    rows: Vec<Row>,
    tabs: [Vec<usize>; TAB_COUNT],
    titles: [&'static str; TAB_COUNT],
    language: Language,
    toggle_id: ActionId,
    state: Mutex<State>,
}

impl Menu {
    pub fn new(toggle_id: ActionId, rows: Vec<Row>) -> Self {
        // Keep edits indexed by the original registry, even after changing tabs.
        let mut tabs: [Vec<usize>; TAB_COUNT] = Default::default();
        let mut language = Language::default();
        for (index, row) in rows.iter().enumerate() {
            if let Row::Language(_, lang) = row {
                language = *lang;
            }
            tabs[tab_order(row.key()).0].push(index);
        }
        for indices in &mut tabs {
            indices.sort_by_key(|&i| tab_order(rows[i].key()).1);
        }
        Self {
            rows,
            tabs,
            titles: tab_titles(language),
            language,
            toggle_id,
            state: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn close(host: Host) {
        if OPEN.swap(false, Ordering::AcqRel) {
            host.input().set_cursor_visible(false);
            host.input().focus(false);
        }
    }

    pub fn on_key(&self, host: Host, vk: u8, down: bool) -> bool {
        let action = self.state().key(vk, down, is_open());
        match action {
            KeyAction::Pass => return false,
            KeyAction::Consume => {}
            KeyAction::Close => Self::close(host),
        }
        true
    }

    pub fn on_mouse(&self, host: Host, buttons: u8, wheel: i32) -> bool {
        let left = u32::from(buttons) & MOUSE_LEFT != 0;
        let pointer = if left && is_open() {
            Pointer::read(host)
        } else {
            Pointer::Missing
        };
        let mut state = self.state();
        if !is_open() {
            state.left_down = left;
            return false;
        }
        state.mouse(left, wheel, pointer);
        true
    }

    pub fn tick(&self, host: Host) {
        if is_open() {
            host.input().block_title(BLOCK_KEYBOARD | BLOCK_MOUSE);
        }
        let cfg = host.config();
        // Keep edits already resolved by the overlay even if Esc closed the menu.
        let edits = std::mem::take(&mut self.state().edits);
        for (index, forward) in edits {
            if !self.rows[index].change(&cfg, forward) {
                host.log(
                    LogLevel::Warn,
                    &format!("VISF: could not save {}", self.rows[index].text().0),
                );
            }
        }
        let changed = BINDINGS_CHANGED.swap(false, Ordering::AcqRel);
        if changed {
            // Presets rewrite several keys; individual edits change the detected preset.
            for row in &self.rows {
                if let Row::Choice(id, e, options) = row
                    && (is_layout_choice(e.key) || is_keybind_choice(e.key))
                {
                    let actual = e.get();
                    if actual < options.len() && actual != cfg.get_choice(*id) as usize {
                        cfg.set_choice(*id, actual as u32);
                    }
                }
            }
        }

        // Read files on the script thread, outside the input lock and never per frame.
        let mut state = self.state();
        if !is_open() {
            state.last_check = None;
            state.warning = None;
        } else if changed || state.last_check.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
            state.last_check = Some(Instant::now());
            drop(state);
            let menu = host.actions_ext().get_binding(self.toggle_id).map(|(key, _)| key);
            let warning = crate::conflicts::warning(host, menu, self.language);
            self.state().warning = warning;
        }
    }
}

// Logical pixels. Drawing and hit testing use the same transform and row boundaries.
const WIDTH: f32 = 960.0;
const HEADER: f32 = 122.0;
const ROW: f32 = 46.0;
const VISIBLE: usize = 14;
const FOOTER: f32 = HEADER + ROW * VISIBLE as f32;
const HEIGHT: f32 = FOOTER + 122.0;
const PREV: f32 = 588.0;
const NEXT: f32 = 882.0;
const BUTTON: f32 = 42.0;
const CENTER: f32 = WIDTH * 0.6;
const TITLE: &str = concat!("VISF-PengVIn v", env!("CARGO_PKG_VERSION"));

type Color = [f32; 4];
const TEXT: Color = [0.94, 0.96, 1.0, 1.0];
const MUTED: Color = [0.71, 0.77, 0.84, 1.0];
const ACCENT: Color = [0.32, 0.9, 0.78, 1.0];
const WARNING: Color = [1.0, 0.72, 0.32, 1.0];
const HOVER: Color = [0.10, 0.21, 0.24, 1.0];
const EDGE: Color = [0.22, 0.29, 0.37, 1.0];
const PANEL: Color = [0.045, 0.063, 0.09, 0.99];

type Point = (f32, f32);

#[derive(Clone, Copy)]
enum Pointer {
    Window(f32, f32),
    Output(Point),
    Missing,
}

impl Pointer {
    fn read(host: Host) -> Self {
        let api = &host.raw().input_more;
        let mut view = PointerView {
            size: size_of::<PointerView>() as u32,
            ..Default::default()
        };
        // SAFETY: pointer_view accepts a sized output on any thread. Older hosts supply a stub.
        if unsafe { (api.pointer_view)(api.ctx, &mut view) } {
            return Self::from_view(view);
        }
        // The legacy API already reports window-relative output pixels.
        host.input()
            .pointer_pos()
            .map_or(Self::Missing, Self::Output)
    }

    fn from_view(view: PointerView) -> Self {
        // Use the entire HUD window, including bars. The title's picture is a separate rect.
        if view.flags & POINTER_IN_WINDOW != 0 {
            Self::Window(view.x, view.y)
        } else {
            Self::Missing
        }
    }

    fn pixels(self, layout: &Layout) -> Option<Point> {
        match self {
            Self::Window(x, y) => Some((x * layout.width, y * layout.height)),
            Self::Output(pos) => Some(pos),
            Self::Missing => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Rect {
    fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    fn center(self) -> Point {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    fn contains(self, (x, y): Point) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }
}

struct RowLayout {
    bounds: Rect,
    switch: Rect,
    prev: Rect,
    value: Rect,
    next: Rect,
}

struct Layout {
    width: f32,
    height: f32,
    panel: Rect,
    scale: f32,
    tabs: [Rect; TAB_COUNT],
    rows: [RowLayout; VISIBLE],
}

fn layout(width: f32, height: f32) -> Layout {
    let scale = (width / (WIDTH + 48.0))
        .min(height / (HEIGHT + 56.0))
        .min((height / 1080.0).max(0.9));
    let panel = Rect::new(
        (width - WIDTH * scale) / 2.0,
        (height - HEIGHT * scale) / 2.0,
        WIDTH * scale,
        HEIGHT * scale,
    );
    let stride = (WIDTH - 32.0) / TAB_COUNT as f32;
    let tabs =
        std::array::from_fn(|i| Rect::new(20.0 + i as f32 * stride, 70.0, stride - 8.0, 40.0));
    let rows = std::array::from_fn(|i| {
        let bounds = Rect::new(16.0, HEADER + i as f32 * ROW, WIDTH - 40.0, ROW);
        let y = bounds.center().1;
        RowLayout {
            bounds,
            switch: Rect::new(NEXT + BUTTON - 54.0, y - 13.0, 54.0, 26.0),
            prev: Rect::new(PREV, y - 17.0, BUTTON, 34.0),
            value: Rect::new(PREV + BUTTON, y - 17.0, NEXT - PREV - BUTTON, 34.0),
            next: Rect::new(NEXT, y - 17.0, BUTTON, 34.0),
        }
    });
    Layout {
        width,
        height,
        panel,
        scale,
        tabs,
        rows,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Label,
    Switch,
    Prev,
    Next,
    Value,
}

impl Part {
    fn direction(self) -> Option<bool> {
        match self {
            Self::Label => None,
            Self::Prev => Some(false),
            Self::Switch | Self::Next | Self::Value => Some(true),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Tab(usize),
    Row(usize, Part),
}

impl Layout {
    fn pixels(&self, r: Rect) -> Rect {
        let s = self.scale;
        Rect::new(
            self.panel.x + r.x * s,
            self.panel.y + r.y * s,
            r.w * s,
            r.h * s,
        )
    }

    fn hit(&self, pos: Option<Point>, indices: &[usize], rows: &[Row]) -> Option<Hit> {
        let pos = pos?;
        let contains = |r| self.pixels(r).contains(pos);
        if let Some(tab) = self.tabs.iter().position(|&r| contains(r)) {
            return Some(Hit::Tab(tab));
        }
        for (r, &index) in self.rows.iter().zip(indices) {
            if !contains(r.bounds) {
                continue;
            }
            // The whole boolean row, including the switch, is one target.
            let part = if matches!(rows[index], Row::Switch(..)) {
                Part::Switch
            } else if contains(r.prev) {
                Part::Prev
            } else if contains(r.next) {
                Part::Next
            } else if contains(r.value) && !matches!(rows[index], Row::Slider(..)) {
                Part::Value
            } else {
                Part::Label
            };
            return Some(Hit::Row(index, part));
        }
        None
    }
}

struct Panel<'a> {
    surface: &'a Overlay,
    layout: &'a Layout,
    font: f32,
}

impl Panel<'_> {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, color: Color, radius: f32) {
        self.fill(Rect::new(x, y, w, h), color, radius);
    }

    fn fill(&self, rect: Rect, color: Color, radius: f32) {
        let r = self.layout.pixels(rect);
        self.surface
            .rect(r.x, r.y, r.w, r.h, color, radius * self.layout.scale);
    }

    // Center text vertically and shrink long localized labels within their column.
    #[allow(clippy::too_many_arguments)]
    fn text(&self, x: f32, y: f32, width: f32, text: &str, size: f32, color: Color, align: i32) {
        let l = self.layout;
        let mut scale = self.font * size / 19.0;
        let (w, mut h) = self.surface.measure(text, scale);
        if w > width * l.scale {
            scale *= width * l.scale / w;
            h = self.surface.measure(text, scale).1;
        }
        self.surface.text(
            l.panel.x + x * l.scale,
            l.panel.y + y * l.scale - h / 2.0,
            text,
            scale,
            color,
            align,
        );
    }

    fn help(&self, (label, mut help): (&str, &str), lines: usize) {
        let width = WIDTH - 72.0;
        self.text(36.0, FOOTER + 24.0, width, label, 18.0, ACCENT, 0);
        let fits = |s: &str| {
            self.surface.measure(s, self.font * 17.0 / 19.0).0 <= width * self.layout.scale
        };
        for i in 0..lines {
            if help.is_empty() {
                break;
            }
            let (line, rest) = split_line(help, fits);
            let y = FOOTER + 50.0 + i as f32 * 23.0;
            if i + 1 == lines && !rest.is_empty() {
                self.text(36.0, y, width, &format!("{line}..."), 17.0, MUTED, 0);
            } else {
                self.text(36.0, y, width, line, 17.0, MUTED, 0);
            }
            help = rest;
        }
    }

    fn tabs(&self, titles: &[&str; TAB_COUNT], active: usize, hover: Option<Hit>) {
        for (i, &rect) in self.layout.tabs.iter().enumerate() {
            let (bg, fg) = if i == active {
                (ACCENT, PANEL)
            } else if hover == Some(Hit::Tab(i)) {
                (HOVER, ACCENT)
            } else {
                (EDGE, TEXT)
            };
            self.fill(rect, bg, 6.0);
            let (x, y) = rect.center();
            self.text(x, y, rect.w - 24.0, titles[i], 18.0, fg, 1);
        }
    }

    fn row(&self, cfg: &Config, row: &Row, r: &RowLayout, hover: Option<Part>) {
        let y = r.bounds.center().1;
        if hover.is_some() {
            self.fill(r.bounds, HOVER, 6.0);
            self.rect(r.bounds.x, y - 14.0, 3.0, 28.0, ACCENT, 1.5);
        }
        let (label, _) = row.text();
        if let Row::Switch(id, _) = row {
            let track = r.switch;
            self.text(36.0, y, track.x - 54.0, label, 19.0, TEXT, 0);
            let on = cfg.get_bool(*id);
            self.fill(track, if on { ACCENT } else { EDGE }, track.h / 2.0);
            let x = if on {
                track.x + track.w - 23.0
            } else {
                track.x + 3.0
            };
            self.rect(x, y - 10.0, 20.0, 20.0, if on { PANEL } else { TEXT }, 10.0);
            return;
        }

        self.text(36.0, y, r.prev.x - 54.0, label, 19.0, TEXT, 0);
        let slider = matches!(row, Row::Slider(..));
        for (rect, part, symbol) in [
            (r.prev, Part::Prev, if slider { "-" } else { "<" }),
            (r.next, Part::Next, if slider { "+" } else { ">" }),
        ] {
            let hot = hover == Some(part);
            self.fill(rect, if hot { ACCENT } else { EDGE }, 6.0);
            self.text(
                rect.center().0,
                y,
                rect.w,
                symbol,
                21.0,
                if hot { PANEL } else { TEXT },
                1,
            );
        }
        let center = r.value.center().0;

        let value = match row {
            Row::Choice(id, _, labels) => labels
                .get(cfg.get_choice(*id) as usize)
                .map_or("?", String::as_str),
            Row::Language(id, _) => {
                Language::from_index(cfg.get_choice(*id))
                    .catalog()
                    .language_name
            }
            Row::Slider(id, e) => {
                let v = slider_percent(e, cfg.get_int(*id));
                let fraction = (v - e.min) as f32 / (e.max - e.min) as f32;
                self.rect(center - 100.0, y + 12.0, 200.0, 3.0, EDGE, 1.5);
                self.rect(center - 100.0, y + 12.0, 200.0 * fraction, 3.0, ACCENT, 1.5);
                self.text(center, y - 3.0, 180.0, &format!("{v}%"), 18.0, TEXT, 1);
                return;
            }
            Row::Switch(..) => unreachable!(),
        };
        self.text(center, y, r.value.w - 16.0, value, 18.0, ACCENT, 1);
    }
}

// Split at a word boundary when possible, and still wrap unspaced CJK text.
fn split_line(text: &str, fits: impl Fn(&str) -> bool) -> (&str, &str) {
    if text.is_empty() || fits(text) {
        return (text, "");
    }
    let mut lo = 0;
    let mut hi = text.len() - 1;
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if fits(&text[..text.floor_char_boundary(mid)]) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let lo = text.floor_char_boundary(lo);
    if text[lo..].starts_with(char::is_whitespace) && lo > 0 {
        return (&text[..lo], text[lo..].trim_start());
    }
    let end = text[..lo]
        .rfind(char::is_whitespace)
        .filter(|&i| i > 0)
        .unwrap_or(lo.max(text.ceil_char_boundary(1)));
    (&text[..end], text[end..].trim_start())
}

impl Menu {
    pub fn draw(&self, host: Host, surface: &Overlay) {
        // Esc can arrive before the first overlay after a press. Resolve it without repainting.
        if (!is_open() && self.state().pending.is_empty())
            || surface.width <= 0.0
            || surface.height <= 0.0
        {
            return;
        }
        let l = layout(surface.width, surface.height);
        let pos = Pointer::read(host).pixels(&l);
        let mut state = self.state();
        let (view, hover, clicks) = state.frame(self, &l, pos);
        let warning = state.warning.clone();
        drop(state);
        for click in clicks {
            let (x, y) = click.pos.unwrap_or((f32::NAN, f32::NAN));
            let (index, key) = match click.hit {
                Some(Hit::Row(i, _)) => (Some(i), self.rows[i].key()),
                _ => (None, "-"),
            };
            host.log(LogLevel::Debug, &format!(
                "VISF menu click surface_w={} surface_h={} pointer_x={x:.2} pointer_y={y:.2} panel_rect={:?} tab={} scroll={} hit_index={index:?} key={key} hit={:?} frame_pointer_pos={:?}",
                surface.width, surface.height, l.panel, click.tab, click.scroll, click.hit, host.input().pointer_pos()
            ));
        }
        if !is_open() {
            return;
        }
        let View {
            tab,
            first,
            count,
            indices,
        } = view;
        let end = first + indices.len();
        let s = l.scale;
        let panel = Panel {
            surface,
            layout: &l,
            font: surface.text_scale(19.0 * s / surface.height),
        };
        surface.rect(
            0.0,
            0.0,
            surface.width,
            surface.height,
            [0.0, 0.0, 0.02, 0.48],
            0.0,
        );
        let p = l.panel;
        surface.rect(p.x, p.y, p.w, p.h, PANEL, 14.0 * s);
        surface.outline(p.x, p.y, p.w, p.h, EDGE, 14.0 * s, 1.5 * s);
        surface.push_clip(p.x, p.y, p.w, p.h);
        let pose_hook_failed = POSE_HOOK_BYTES_DIFFER.load(Ordering::Acquire);
        let title_y = if pose_hook_failed { 26.0 } else { 38.0 };
        panel.rect(24.0, title_y - 14.0, 4.0, 28.0, ACCENT, 2.0);
        panel.text(42.0, title_y, 450.0, TITLE, 26.0, TEXT, 0);
        panel.text(
            CENTER,
            title_y,
            160.0,
            &format!("{}-{} / {}", (first + 1).min(count), end, count),
            17.0,
            MUTED,
            1,
        );
        let binding = host.actions_ext().format_binding(self.toggle_id);
        let hint = binding.map_or_else(|| "Esc".to_owned(), |key| format!("{key} / Esc"));
        panel.text(924.0, title_y, 260.0, &hint, 17.0, ACCENT, 2);
        if pose_hook_failed {
            panel.text(
                24.0,
                55.0,
                WIDTH - 48.0,
                "PoseAndUpdateFused (+0x4da5740): HOOK_BYTES_DIFFER (2). Disable Kerosene and restart.",
                17.0,
                WARNING,
                0,
            );
        }
        panel.tabs(&self.titles, tab, hover);
        panel.rect(16.0, HEADER - 3.0, WIDTH - 32.0, 1.0, EDGE, 0.0);
        let cfg = host.config();
        for (r, &index) in l.rows.iter().zip(indices) {
            let part = match hover {
                Some(Hit::Row(i, part)) if i == index => Some(part),
                _ => None,
            };
            panel.row(&cfg, &self.rows[index], r, part);
        }

        if count > VISIBLE {
            let track = FOOTER - HEADER;
            let unit = track / count as f32;
            panel.rect(WIDTH - 16.0, HEADER, 4.0, track, EDGE, 2.0);
            panel.rect(
                WIDTH - 16.0,
                HEADER + unit * first as f32,
                4.0,
                unit * VISIBLE as f32,
                ACCENT,
                2.0,
            );
        }
        panel.rect(16.0, FOOTER + 3.0, WIDTH - 32.0, 1.0, EDGE, 0.0);
        let help = match hover {
            Some(Hit::Row(i, _)) => Some(i),
            _ if tab == 1 => None,
            _ => indices.first().copied(),
        };
        if let Some(i) = help {
            panel.help(self.rows[i].text(), if warning.is_some() { 2 } else { 3 });
        }
        if let Some(text) = warning {
            panel.text(36.0, FOOTER + 100.0, WIDTH - 72.0, &text, 17.0, WARNING, 0);
        }
        surface.pop_clip();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_escape_closes_via_raw_keys_and_its_release_is_consumed() {
        use KeyAction::*;
        let mut state = State::default();
        assert_eq!(state.key(ESC, true, false), Pass);
        assert_eq!(state.key(VK_F4, true, false), Pass);
        assert_eq!(state.key(VK_F4, true, true), Consume);
        assert_eq!(state.key(b'W', true, true), Consume);
        assert_eq!(state.key(ESC, true, true), Close);
        assert_eq!(state.key(ESC, true, false), Consume);
        assert_eq!(state.key(ESC, false, false), Consume);
        assert_eq!(state.key(b'W', true, false), Pass);
        assert_eq!(state.key(ESC, true, false), Pass);
    }

    const SWITCH: SwitchEntry = SwitchEntry {
        group: "",
        key: "intimacy.enabled",
        label: "",
        help: "",
        kind: bbc_mods::switches::SwitchKind::Rust {
            get: || false,
            set: |_| {},
        },
    };

    const SLIDER: Slider = Slider {
        key: "intimacy.breast_physics",
        label: "",
        help: "",
        min: 0,
        max: 200,
        step: 5,
        legacy_on: 100,
        get: || 100,
        set: |_| {},
    };

    #[test]
    fn switch_label_and_track_hit_the_same_row_at_window_scale() {
        let menu = Menu::new(1, (1..=16).map(|id| Row::Switch(id, &SWITCH)).collect());
        for (w, h) in [
            (1280., 720.),
            (1920., 1080.),
            (2560., 1440.),
            (3440., 1440.),
            (800., 600.),
        ] {
            let l = layout(w, h);
            let mut state = State::default();
            state.mouse(false, -100, Pointer::Missing);
            for (slot, r) in l.rows.iter().enumerate() {
                let track = l.pixels(r.switch);
                let bounds = l.pixels(r.bounds);
                for (x, y) in [
                    (bounds.x + 30., bounds.center().1),
                    track.center(),
                    (track.x + track.w - 1., track.center().1),
                    (bounds.center().0, bounds.y + 0.1),
                    (bounds.center().0, bounds.y + bounds.h - 0.1),
                ] {
                    let pointer = Pointer::from_view(PointerView {
                        flags: POINTER_IN_WINDOW,
                        x: x / w,
                        y: y / h,
                        picture: [0.1, 0., 0.9, 1.],
                        ..Default::default()
                    });
                    let pos = pointer.pixels(&l);
                    state.mouse(true, 0, pointer);
                    state.mouse(true, 0, pointer);
                    state.mouse(false, 0, Pointer::Missing);
                    let (view, hover, clicks) = state.frame(&menu, &l, pos);
                    assert_eq!(view.first, 2);
                    assert_eq!(hover, Some(Hit::Row(slot + 2, Part::Switch)));
                    assert_eq!(clicks.len(), 1);
                    assert_eq!(clicks[0].hit, hover);
                    assert_eq!(state.edits, [(slot + 2, true)]);
                    state.edits.clear();
                }
            }
        }
        assert_eq!(
            Pointer::from_view(PointerView::default()).pixels(&layout(1920., 1080.)),
            None
        );
    }

    #[test]
    fn only_drawn_buttons_change_sliders_and_language_is_first() {
        let menu = Menu::new(
            1,
            vec![
                Row::Slider(1, &SLIDER),
                Row::Language(2, Language::Polish),
            ],
        );
        assert_eq!(menu.tabs[0], [1, 0]);
        assert_eq!(menu.titles, ["Ogólne", "Klawiatura i mysz", "Kontroler"]);
        let l = layout(2560., 1440.);
        let mut state = State::default();
        for (slot, index) in [(0, 1), (1, 0)] {
            let r = &l.rows[slot];
            for (rect, part) in [(r.prev, Part::Prev), (r.next, Part::Next)] {
                let pointer = Pointer::Output(l.pixels(rect).center());
                state.mouse(true, 0, pointer);
                state.mouse(false, 0, Pointer::Missing);
                let (_, hover, _) = state.frame(&menu, &l, Some(l.pixels(rect).center()));
                assert_eq!(hover, Some(Hit::Row(index, part)));
            }
            assert_eq!(state.edits, [(index, false), (index, true)]);
            state.edits.clear();
        }
        for area in [l.rows[1].value, l.rows[1].bounds, l.rows[2].next] {
            state.mouse(true, 0, Pointer::Output(l.pixels(area).center()));
            state.mouse(false, 0, Pointer::Missing);
            state.frame(&menu, &l, None);
        }
        assert!(state.edits.is_empty());
        for y in [HEADER - 1., FOOTER + 1.] {
            assert!(
                l.hit(
                    Some(l.pixels(Rect::new(CENTER, y, 0., 0.)).center()),
                    &menu.tabs[0],
                    &menu.rows
                )
                .is_none()
            );
        }
    }

    #[test]
    fn tabs_keep_scroll_and_queue_registry_indices_across_resize() {
        const KEY: SwitchEntry = SwitchEntry {
            key: "intimacy.key_move_mod",
            ..SWITCH
        };
        const PAD: SwitchEntry = SwitchEntry {
            key: "intimacy.pad_move_mod",
            ..SWITCH
        };
        let menu = Menu::new(
            1,
            (0..18)
                .flat_map(|i| {
                    [
                        Row::Switch(3 * i + 1, &SWITCH),
                        Row::Switch(3 * i + 2, &KEY),
                        Row::Switch(3 * i + 3, &PAD),
                    ]
                })
                .collect(),
        );
        let mut state = State::default();
        for (tab, wheel, expected) in [
            (0, -1, 3),
            (1, -100, 4),
            (2, 0, 0),
            (0, 0, 3),
            (1, 0, 4),
            (1, 100, 0),
        ] {
            let l = layout(1920., 1080.);
            state.mouse(true, 0, Pointer::Output(l.pixels(l.tabs[tab]).center()));
            state.mouse(false, wheel, Pointer::Missing);
            let (view, hover, _) = state.frame(&menu, &l, Some(l.pixels(l.tabs[tab]).center()));
            assert_eq!(hover, Some(Hit::Tab(tab)));
            assert_eq!((view.tab, view.first, view.count), (tab, expected, 18));
            let (x, y) = l.pixels(l.rows[VISIBLE - 1].switch).center();
            state.mouse(true, 0, Pointer::Window(x / l.width, y / l.height));
            state.mouse(false, 0, Pointer::Missing);
            let resized = layout(2560., 1440.);
            let last = resized.pixels(resized.rows[VISIBLE - 1].switch).center();
            state.frame(&menu, &resized, Some(last));
            assert_eq!(state.edits, [((expected + VISIBLE - 1) * 3 + tab, true)]);
            state.edits.clear();
        }
    }

    #[test]
    fn separate_presses_before_one_frame_keep_their_own_targets() {
        let menu = Menu::new(1, vec![Row::Switch(1, &SWITCH), Row::Switch(2, &SWITCH)]);
        let l = layout(2560., 1440.);
        let mut state = State::default();
        for r in &l.rows[..2] {
            state.mouse(true, 0, Pointer::Output(l.pixels(r.switch).center()));
            state.mouse(false, 0, Pointer::Missing);
        }
        let (_, hover, clicks) = state.frame(&menu, &l, None);
        assert_eq!(state.edits, [(0, true), (1, true)]);
        assert_eq!(hover, Some(Hit::Row(1, Part::Switch)));
        assert_eq!(clicks[1].hit, hover);
        assert_eq!(state.frame(&menu, &l, None).1, None);
    }

    #[test]
    fn choices_wrap_both_ways_including_custom_and_language_rows() {
        assert_eq!(cycle(0, 1, false), 0);
        assert_eq!(cycle(0, 3, false), 2);
        assert_eq!(cycle(2, 3, true), 0);
        assert_eq!(cycle(3, 3, false), 2);
        assert_eq!(cycle(3, 3, true), 0);
        assert_eq!(cycle(12, Language::ALL.len(), true), 0);
        assert_eq!(cycle(0, Language::ALL.len(), false), 12);
    }

    #[test]
    fn help_wraps_at_words_and_between_unicode_characters() {
        let fits = |s: &str| s.chars().count() <= 5;
        assert_eq!(split_line("Za mało miejsca", fits), ("Za", "mało miejsca"));
        assert_eq!(split_line("A B C D", fits), ("A B C", "D"));
        assert_eq!(split_line("仮名漢字設定", fits), ("仮名漢字設", "定"));
        assert_eq!(split_line("ąść", |_| false), ("ą", "ść"));
    }
}
