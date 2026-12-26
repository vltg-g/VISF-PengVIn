//! Native VISF settings panel. Only the script thread applies edits to VISF.
//! The overlay resolves queued input against the same geometry and cursor as hover.
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use pengvin_mod::actions::KeyChord;
use pengvin_mod::config::{Config, ConfigId};
use pengvin_mod::input::{
    BLOCK_KEYBOARD, BLOCK_MOUSE, MOUSE_LEFT, POINTER_IN_WINDOW, PointerView, VK_ESCAPE as ESC,
};
use pengvin_mod::overlay::Overlay;
use pengvin_mod::{Host, LogLevel};

use crate::{
    ChoiceEntry, Language, POSE_HOOK_BYTES_DIFFER, Slider, SwitchEntry, is_keybind_choice,
    is_layout_choice, keys, slider_percent,
};

mod canvas;
mod fonts;
mod paint;
#[path = "pengvin_build.rs"]
mod pengvin_build;
use pengvin_build::{Build, Channel, data_dir};
mod raster;
pub(crate) mod settings;

const MENU_KEY: &str = "menu_key";
const DISMISS: &str = "intimacy.dismiss_all_followers";
// A close and reopen can both precede the next overlay pass.
static DISCARD_CANVAS: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicBool = AtomicBool::new(false);

pub fn is_open() -> bool {
    OPEN.load(Ordering::Acquire)
}

pub enum Row {
    MenuKey(Language),
    Switch(AtomicBool, SwitchEntry),
    Choice(AtomicUsize, ChoiceEntry, Vec<String>),
    Slider(AtomicI32, Slider),
    Language(ConfigId, Language),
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
        MENU_KEY => (1, 0),
        "intimacy.key_preset" => (1, 1),
        k if k.starts_with("intimacy.key_") => (1, 2),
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
            Self::MenuKey(_) => MENU_KEY,
            Self::Switch(_, e) => e.key,
            Self::Choice(_, e, _) => e.key,
            Self::Slider(_, e) => e.key,
            Self::Language(..) => visf_locales::LANGUAGE_KEY,
        }
    }

    fn text(&self) -> (&'static str, &'static str) {
        match self {
            Self::MenuKey(Language::Polish) => (
                "Skrót menu VISF",
                "Kliknij wiersz i naciśnij nowy klawisz lub kombinację z Ctrl, Shift lub Alt. Esc anuluje zmianę.",
            ),
            Self::MenuKey(_) => (
                "VISF menu shortcut",
                "Click the row and press a key, optionally with Ctrl, Shift or Alt. Esc cancels the change.",
            ),
            Self::Switch(_, e) => (e.label, e.help),
            Self::Choice(_, e, _) => (e.label, e.help),
            Self::Slider(_, e) => (e.label, e.help),
            Self::Language(_, lang) => {
                (lang.catalog().language_label, lang.catalog().language_help)
            }
        }
    }

    fn change(&self, cfg: &Config, forward: bool) -> bool {
        match self {
            Self::MenuKey(_) => return false, // Captured by the key listener.
            Self::Switch(saved, e) => {
                let value = !saved.load(Ordering::Relaxed);
                if e.get() != value {
                    e.set(value);
                }
                saved.store(value, Ordering::Relaxed);
            }
            Self::Slider(saved, e) => {
                let delta = if forward { e.step } else { -e.step };
                let value = slider_percent(
                    e,
                    i64::from(saved.load(Ordering::Relaxed)) + i64::from(delta),
                );
                if (e.get)() != value {
                    (e.set)(value);
                }
                saved.store(value, Ordering::Relaxed);
            }
            Self::Choice(saved, e, options) => {
                // Both layout lists end with a read-only "Custom" indicator.
                // A custom key's extra label disappears once a standard bind is selected.
                let len = if is_layout_choice(e.key) {
                    options.len() - 1
                } else if is_keybind_choice(e.key) {
                    options.len().min(e.values().len())
                } else {
                    options.len()
                };
                let next = cycle(saved.load(Ordering::Relaxed), len, forward);
                if e.get() != next {
                    e.set(next);
                }
                // Dismiss is an action, never a persistent selection.
                if e.key != DISMISS {
                    saved.store(next, Ordering::Relaxed);
                }
            }
            Self::Language(id, _) => {
                let next = cycle(cfg.get_choice(*id) as usize, Language::ALL.len(), forward);
                return cfg.set_choice(*id, next as u32);
            }
        }
        true
    }
}

#[derive(Default)]
struct State {
    last_check: Option<Instant>,
    warning: Option<Arc<str>>,
    binding: KeyChord,
    capturing: bool,
    save_binding: bool,
    consumed: Vec<u8>,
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
    Open,
    Close,
}

impl State {
    fn key(&mut self, chord: KeyChord, down: bool, repeats: u16, open: bool) -> KeyAction {
        use KeyAction::*;
        let vk = chord.vk;
        // The release may arrive after we've closed or after a modifier was released.
        if let Some(i) = self.consumed.iter().position(|&held| held == vk) {
            if !down {
                self.consumed.swap_remove(i);
            }
            return Consume;
        }
        if !down || repeats != 0 {
            return if open { Consume } else { Pass };
        }
        if !open && chord != self.binding {
            return Pass;
        }
        self.consumed.push(vk);
        if !open {
            return Open;
        }
        if self.capturing {
            if vk == ESC {
                self.capturing = false;
            } else if keys::bindable(vk) {
                self.capturing = false;
                self.binding = chord;
                self.save_binding = true;
                self.last_check = None;
            }
            return Consume;
        }
        if vk == ESC || self.binding == chord {
            Close
        } else {
            Consume
        }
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

    fn scroll_by(&mut self, menu: &Menu, wheel: i32) {
        if wheel != 0 {
            self.capturing = false;
            let first = &mut self.scroll[self.tab];
            *first = first
                .saturating_add_signed(-(wheel as isize) * 3)
                .min(menu.tabs[self.tab].len().saturating_sub(VISIBLE));
        }
    }

    fn click(&mut self, hit: Option<Hit>) {
        self.capturing = matches!(hit, Some(Hit::Row(_, Part::Bind))) && is_open();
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

struct MouseEvent {
    press: Option<Pointer>,
    wheel: i32,
}

struct Click {
    panel: Rect,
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

fn detect_pengvin_version() -> Option<Build> {
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state"))
        })?;
    let runs = state.join("PengVIn/runs");
    if let Ok(file) = File::open(runs.join("last.log")) {
        return read_build_banner(file);
    }
    let (_, path) = fs::read_dir(runs)
        .ok()?
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            if path.extension().is_none_or(|ext| ext != "log")
                || path.to_string_lossy().ends_with(".kernel.log")
            {
                return None;
            }
            let meta = path.metadata().ok()?;
            if !meta.is_file() || meta.len() == 0 {
                return None;
            }
            Some((meta.modified().ok()?, path))
        })
        .max()?;
    read_build_banner(File::open(path).ok()?)
}

fn read_build_banner(file: File) -> Option<Build> {
    // The build banner is at the start, even in very large run logs.
    BufReader::new(file.take(16 * 1024))
        .split(b'\n')
        .map_while(Result::ok)
        .find_map(|line| Build::from_line(&String::from_utf8_lossy(&line)))
}

fn pengvin_version_label(version: Option<&str>, channel: Channel) -> String {
    let version = version.unwrap_or("unknown");
    let suffix = match channel {
        Channel::Stable => " (stable)",
        Channel::Nightly => " (nightly)",
        Channel::Unknown => "",
    };
    format!("PengVIn {version}{suffix}")
}

fn pengvin_build() -> Option<&'static Build> {
    static BUILD: OnceLock<Option<Build>> = OnceLock::new();
    BUILD.get_or_init(detect_pengvin_version).as_ref()
}

pub(super) fn log_session_start(host: Host) {
    let utc = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let build = pengvin_build();
    host.log(
        LogLevel::Info,
        &format!(
            "{} utc_unix={utc} pid={} PengVIn version={} commit={}",
            pengvin_build::SESSION_START,
            std::process::id(),
            build.map_or("unknown", |b| &b.version),
            build.and_then(|b| b.commit.as_deref()).unwrap_or("unknown"),
        ),
    );
}

fn detect_pengvin_label() -> String {
    let build = pengvin_build();
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let data = data_dir(&home, std::env::var_os("XDG_DATA_HOME").map(PathBuf::from));
    pengvin_version_label(
        build.map(|build| build.version.as_str()),
        build.map_or(Channel::Unknown, |build| build.channel(&data)),
    )
}

pub struct Menu {
    pengvin_label: String,
    rows: Vec<Row>,
    tabs: [Vec<usize>; TAB_COUNT],
    titles: [&'static str; TAB_COUNT],
    pub(super) language: Language,
    state: Mutex<State>,
    canvas: Mutex<canvas::Canvas>,
}

impl Menu {
    pub fn new(binding: KeyChord, rows: Vec<Row>) -> Self {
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
            pengvin_label: detect_pengvin_label(),
            rows,
            tabs,
            titles: tab_titles(language),
            language,
            state: Mutex::new(State {
                binding,
                ..State::default()
            }),
            canvas: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn binding(&self) -> KeyChord {
        self.state().binding
    }

    fn canvas(&self) -> MutexGuard<'_, canvas::Canvas> {
        self.canvas.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn load_fonts(&mut self, host: Host) {
        let fonts = fonts::Fonts::load(self.language, |level, msg| host.log(level, msg));
        self.canvas().set_fonts(fonts);
    }

    pub fn shutdown(&self, host: Host) {
        Self::close(host);
        self.canvas().release(host);
    }

    fn close(host: Host) {
        if OPEN.swap(false, Ordering::AcqRel) {
            DISCARD_CANVAS.store(true, Ordering::Release);
            host.input().set_cursor_visible(false);
            host.input().focus(false);
        }
    }

    pub fn on_key(&self, host: Host, vk: u8, down: bool, repeats: u16, modifiers: u8) -> bool {
        let action = self
            .state()
            .key(KeyChord::new(vk, modifiers), down, repeats, is_open());
        match action {
            KeyAction::Pass => return false,
            KeyAction::Consume => {}
            KeyAction::Open => {
                if host.input().focus(true) {
                    host.input().set_cursor_visible(true);
                    OPEN.store(true, Ordering::Release);
                }
            }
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
        let mut state = self.state();
        let edits = std::mem::take(&mut state.edits);
        let save = std::mem::take(&mut state.save_binding).then_some(state.binding);
        drop(state);
        if let Some(key) = save {
            keys::save(host, key);
        }
        let mut dirty = false;
        let mut bindings_changed = false;
        for (index, forward) in edits {
            let row = &self.rows[index];
            if !row.change(&cfg, forward) {
                host.log(
                    LogLevel::Warn,
                    &format!("VISF: could not save {}", row.key()),
                );
            } else if !matches!(row, Row::Language(..)) && row.key() != DISMISS {
                dirty = true;
                if is_layout_choice(row.key()) || is_keybind_choice(row.key()) {
                    // A second queued edit must already see the result of a preset.
                    settings::refresh_bindings(&self.rows);
                    bindings_changed = true;
                }
            }
        }
        if dirty {
            settings::save(host, &self.rows);
        }

        // Read files on the script thread, outside the input lock and never per frame.
        let mut state = self.state();
        if !is_open() {
            state.last_check = None;
            state.warning = None;
        } else if bindings_changed
            || state
                .last_check
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
        {
            state.last_check = Some(Instant::now());
            let menu = state.binding;
            drop(state);
            let warning = crate::conflicts::warning(host, menu, self.language);
            self.state().warning = warning.map(Arc::from);
        }
    }
}

// A single snapshot determines both the geometry and the content of this pass.
#[derive(Clone, Default, PartialEq, Eq)]
struct Warnings {
    conflict: Option<Arc<str>>,
    pose_failed: bool,
}

impl Warnings {
    fn lines(&self) -> impl Iterator<Item = &str> {
        const POSE_WARNING: &str =
            "PoseAndUpdateFused (+0x4da5740): HOOK_BYTES_DIFFER (2). Disable Kerosene and restart.";
        [
            self.conflict.as_deref(),
            self.pose_failed.then_some(POSE_WARNING),
        ]
        .into_iter()
        .flatten()
    }
}

// Logical pixels. Drawing and hit testing use the same transform and row boundaries.
const WIDTH: f32 = 1160.0;
const HEADER: f32 = 132.0;
const ROW: f32 = 46.0;
const VISIBLE: usize = 14;
const WARNING_LINE: f32 = 28.0;
const HELP_HEADER: f32 = 36.;
const HELP_LINE: f32 = 21.;
const HELP_BOTTOM: f32 = 10.;
const MAX_HELP_LINES: usize = 4;
const LIST_HEIGHT: f32 = ROW * VISIBLE as f32;
const MARGIN: f32 = 12.0;

// Horizontal repaint bands, in display order. The warning band can be empty.
const HEADER_BAND: usize = 0;
const WARNING_BAND: usize = 1;
const HELP_BAND: usize = 2;
const FIRST_ROW: usize = 3;
const BOTTOM_BAND: usize = FIRST_ROW + VISIBLE;
const BAND_COUNT: usize = BOTTOM_BAND + 1;

const PREV: f32 = WIDTH - 420.0;
const NEXT: f32 = WIDTH - 84.0;
const BUTTON: f32 = 42.0;
const CENTER: f32 = WIDTH / 2.0;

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
    const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    fn center(self) -> Point {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    // Snap both edges, including shared edges, exactly as the rasterizer does.
    fn scaled(self, scale: f32) -> Self {
        let x = (self.x * scale).round();
        let y = (self.y * scale).round();
        Self::new(
            x,
            y,
            ((self.x + self.w) * scale).round() - x,
            ((self.y + self.h) * scale).round() - y,
        )
    }

    fn contains(self, (x, y): Point) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }
}

#[cfg_attr(test, derive(Clone))]
struct RowLayout {
    bounds: Rect,
    switch: Rect,
    prev: Rect,
    value: Rect,
    next: Rect,
}

impl RowLayout {
    fn value_area(&self) -> Rect {
        Rect::new(
            self.value.x + 10.,
            self.value.y,
            self.value.w - 20.,
            self.value.h,
        )
    }
}

#[cfg_attr(test, derive(Clone))]
struct Layout {
    width: f32,
    height: f32,
    panel: Rect,
    scale: f32,
    tabs: [Rect; TAB_COUNT],
    warning: Rect,
    help: Rect,
    logical_height: f32,
    rows: [RowLayout; VISIBLE],
}

fn help_height(lines: usize) -> f32 {
    HELP_HEADER + HELP_LINE * lines.clamp(1, MAX_HELP_LINES) as f32 + HELP_BOTTOM
}

// Fit the largest possible help block once. Text wrapping depends on the
// rounded pixel size, so the resulting line count must never feed back into scale.
fn layout(width: f32, height: f32, warning_lines: usize) -> Layout {
    let warning = Rect::new(0., HEADER, WIDTH, WARNING_LINE * warning_lines as f32);
    let max_height = HEADER + warning.h + help_height(MAX_HELP_LINES) + LIST_HEIGHT + MARGIN;
    let scale = (width / (WIDTH + 48.0))
        .min(height / (max_height + 56.0))
        .min((height / 1080.0).clamp(0.9, 3.0));
    layout_at_scale(width, height, warning, scale, MAX_HELP_LINES)
}

fn layout_at_scale(width: f32, height: f32, warning: Rect, scale: f32, lines: usize) -> Layout {
    let help = Rect::new(0., warning.y + warning.h, WIDTH, help_height(lines));
    let list_y = help.y + help.h;
    let logical_height = list_y + LIST_HEIGHT + MARGIN;
    let mut panel = Rect::new(0.0, 0.0, WIDTH, logical_height).scaled(scale);
    panel.x = ((width - panel.w) / 2.0).round();
    panel.y = ((height - panel.h) / 2.0).round();
    let stride = 284.0;
    let tabs = std::array::from_fn(|i| {
        let x = CENTER + (i as f32 - TAB_COUNT as f32 / 2.0) * stride;
        Rect::new(x + 4.0, 76.0, stride - 8.0, 44.0)
    });
    let rows = std::array::from_fn(|i| {
        let bounds = Rect::new(16.0, list_y + i as f32 * ROW, WIDTH - 40.0, ROW);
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
        warning,
        help,
        logical_height,
        rows,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Bind,
    Label,
    Switch,
    Prev,
    Next,
    Value,
}

impl Part {
    fn direction(self) -> Option<bool> {
        match self {
            Self::Label | Self::Bind => None,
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
        let mut px = r.scaled(self.scale);
        px.x += self.panel.x;
        px.y += self.panel.y;
        px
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
            let part = if matches!(rows[index], Row::MenuKey(_)) {
                Part::Bind
            } else if matches!(rows[index], Row::Switch(..)) {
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

// Split at a word boundary when possible, and still wrap unspaced CJK text.
fn split_line(text: &str, mut fits: impl FnMut(&str) -> bool) -> (&str, &str) {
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
    // Only the overlay changes tab/scroll. Resolve each press against the
    // view after preceding events, releasing state before measuring any text.
    fn frame(
        &self,
        pointer: Pointer,
        mut prepare: impl FnMut(&View) -> (Layout, canvas::Frame),
    ) -> (View<'_>, Layout, canvas::Frame, Vec<Click>) {
        let pending = std::mem::take(&mut self.state().pending);
        let mut clicks = Vec::new();
        let mut prepared = None;
        for event in pending {
            let view = {
                let mut state = self.state();
                state.scroll_by(self, event.wheel);
                state.view(&self.tabs)
            };
            if event.wheel != 0 {
                prepared = None;
            }
            let Some(press) = event.press else { continue };
            let (layout, _) = prepared.get_or_insert_with(|| prepare(&view));
            let pos = press.pixels(layout);
            let hit = layout.hit(pos, view.indices, &self.rows);
            clicks.push(Click {
                panel: layout.panel,
                pos,
                tab: view.tab,
                scroll: view.first,
                hit,
            });
            self.state().click(hit);
            if matches!(hit, Some(Hit::Tab(_))) {
                prepared = None;
            }
        }
        let state = self.state();
        let view = state.view(&self.tabs);
        let (binding, capturing) = (state.binding, state.capturing);
        drop(state);
        let (layout, mut frame) = prepared.unwrap_or_else(|| prepare(&view));
        // Highlight the press for this frame, then follow the live pointer again.
        let pos = clicks
            .last()
            .map_or_else(|| pointer.pixels(&layout), |click| click.pos);
        frame.hover = layout.hit(pos, view.indices, &self.rows);
        frame.set_input(self, &view, binding, capturing);
        (view, layout, frame, clicks)
    }

    pub fn draw(&self, host: Host, surface: &Overlay) {
        if DISCARD_CANVAS.swap(false, Ordering::AcqRel) {
            self.canvas().destroy(surface);
        }
        // Esc can arrive before the first overlay after a press. Resolve it without repainting.
        if !is_open() && self.state().pending.is_empty() {
            return;
        }
        let pointer = Pointer::read(host);
        let warnings = Warnings {
            conflict: self.state().warning.clone(),
            pose_failed: POSE_HOOK_BYTES_DIFFER.load(Ordering::Acquire),
        };
        let l = layout(surface.width, surface.height, warnings.lines().count());
        if !surface.width.is_finite()
            || !surface.height.is_finite()
            || l.panel.w < 1.0
            || l.panel.h < 1.0
        {
            self.canvas().destroy(surface);
            return;
        }
        let (view, l, frame, clicks) = self.frame(pointer, |view| {
            let frame = canvas::Frame::read(self, host, view, warnings.clone());
            let layout = self.canvas().fit_help(surface, self, &l, view, &frame);
            (layout, frame)
        });
        for click in clicks {
            let (x, y) = click.pos.unwrap_or((f32::NAN, f32::NAN));
            let (index, key) = match click.hit {
                Some(Hit::Row(i, _)) => (Some(i), self.rows[i].key()),
                _ => (None, "-"),
            };
            host.log(LogLevel::Debug, &format!(
                "VISF menu click surface_w={} surface_h={} pointer_x={x:.2} pointer_y={y:.2} panel_rect={:?} tab={} scroll={} hit_index={index:?} key={key} hit={:?} frame_pointer_pos={:?}",
                surface.width, surface.height, click.panel, click.tab, click.scroll, click.hit, host.input().pointer_pos()
            ));
        }
        if !is_open() {
            return;
        }
        self.canvas().draw(surface, self, &l, &view, frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pengvin_version_labels() {
        for (version, channel, expected) in [
            (Some("0.3.2"), Channel::Stable, "PengVIn 0.3.2 (stable)"),
            (Some("0.3.3"), Channel::Nightly, "PengVIn 0.3.3 (nightly)"),
            (Some("0.3.3"), Channel::Unknown, "PengVIn 0.3.3"),
            (None, Channel::Unknown, "PengVIn unknown"),
        ] {
            assert_eq!(pengvin_version_label(version, channel), expected);
        }
    }

    #[test]
    fn nightly_label_fits_header() {
        let mut fonts = fonts::Fonts::load(Language::default(), |_, _| {});
        if !fonts.is_empty() {
            let label = pengvin_version_label(Some("0.3.3"), Channel::Nightly);
            for (w, h) in [(800., 600.), (1280., 720.), (1920., 1080.), (3840., 2160.)] {
                let scale = layout(w, h, 2).scale;
                let px = (16. * scale).round() as u16;
                let version = fonts.width(concat!("v", env!("CARGO_PKG_VERSION")), px) / scale;
                let area = paint::pengvin_area(version);
                assert!(area.x >= 242. + version);
                assert!(fonts.width(&label, px) <= area.w * scale);
                assert!(area.x + area.w <= paint::HINT_X - 15.);
            }
        }
    }

    #[test]
    fn menu_shortcut_is_a_single_click_target_above_the_keyboard_preset() {
        const PRESET: SwitchEntry = SwitchEntry {
            key: "intimacy.key_preset",
            ..SWITCH
        };
        let menu = Menu::new(
            keys::DEFAULT,
            vec![
                Row::Switch(false.into(), PRESET),
                Row::MenuKey(Language::Polish),
            ],
        );
        assert_eq!(menu.tabs[1], [1, 0]);
        let l = layout(1920., 1080., 0);
        let r = &l.rows[0];
        for rect in [r.bounds, r.prev, r.value, r.next] {
            assert_eq!(
                l.hit(Some(l.pixels(rect).center()), &menu.tabs[1], &menu.rows),
                Some(Hit::Row(1, Part::Bind))
            );
        }
        assert_eq!(Part::Bind.direction(), None);
    }

    #[test]
    fn rebind_ignores_modifiers_and_repeats_until_release() {
        use KeyAction::*;
        let mut state = State {
            binding: keys::DEFAULT,
            ..State::default()
        };
        let key = KeyChord::new(b'K', pengvin_mod::input::MOD_CTRL);
        assert_eq!(state.key(keys::DEFAULT, true, 0, false), Open);
        assert_eq!(state.key(keys::DEFAULT, true, 1, true), Consume);
        assert_eq!(state.key(keys::DEFAULT, false, 0, true), Consume);
        state.capturing = true;
        assert_eq!(state.key(KeyChord::key(0xa2), true, 0, true), Consume);
        assert!(state.capturing);
        assert_eq!(state.key(key, true, 0, true), Consume);
        assert_eq!(state.binding, key);
        assert!(!state.capturing && state.save_binding);
        assert_eq!(state.key(key, true, 1, true), Consume);
        assert_eq!(state.key(KeyChord::key(b'K'), false, 0, true), Consume);
        assert_eq!(state.key(key, true, 0, true), Close);
        assert_eq!(state.key(key, false, 0, false), Consume);
        assert_eq!(state.key(keys::DEFAULT, true, 0, false), Pass);
        assert_eq!(state.key(KeyChord::key(b'K'), true, 0, false), Pass);
        assert_eq!(state.key(key, true, 0, false), Open);
    }

    #[test]
    fn escape_cancels_capture_then_closes_and_consumes_release() {
        use KeyAction::*;
        let mut state = State {
            binding: keys::DEFAULT,
            capturing: true,
            ..State::default()
        };
        let esc = KeyChord::key(ESC);
        assert_eq!(state.key(esc, true, 0, true), Consume);
        assert!(!state.capturing && !state.save_binding);
        assert_eq!(state.key(esc, false, 0, true), Consume);
        assert_eq!(state.key(esc, true, 0, true), Close);
        assert_eq!(state.key(esc, true, 1, false), Consume);
        assert_eq!(state.key(esc, false, 0, false), Consume);
        assert_eq!(state.key(esc, true, 0, false), Pass);
    }

    pub(super) const SWITCH: SwitchEntry = SwitchEntry {
        group: "",
        key: "intimacy.enabled",
        label: "",
        help: "",
        kind: bbc_mods::switches::SwitchKind::Rust {
            get: || false,
            set: |_| {},
        },
    };

    pub(super) const SLIDER: Slider = Slider {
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

    fn frame_at<'a>(
        menu: &'a Menu,
        l: &Layout,
        pos: Option<Point>,
    ) -> (View<'a>, Option<Hit>, Vec<Click>) {
        let pointer = pos.map_or(Pointer::Missing, Pointer::Output);
        let (view, _, frame, clicks) =
            menu.frame(pointer, |_| (l.clone(), canvas::Frame::default()));
        (view, frame.hover, clicks)
    }

    #[test]
    fn switch_label_and_track_hit_the_same_row_at_window_scale() {
        let menu = Menu::new(
            keys::DEFAULT,
            (1..=16)
                .map(|_| Row::Switch(false.into(), SWITCH))
                .collect(),
        );
        for (w, h, warnings, lines) in [
            (1280., 720.),
            (1920., 1080.),
            (2560., 1440.),
            (3440., 1440.),
            (800., 600.),
        ]
        .into_iter()
        .flat_map(|(w, h)| {
            (0..=2).flat_map(move |warnings| {
                (1..=MAX_HELP_LINES).map(move |lines| (w, h, warnings, lines))
            })
        }) {
            let base = layout(w, h, warnings);
            let l = layout_at_scale(w, h, base.warning, base.scale, lines);
            let strip = l.pixels(l.warning);
            let help = l.pixels(l.help);
            assert_eq!(strip.h == 0., warnings == 0);
            assert_eq!(strip.y + strip.h, help.y);
            assert_eq!(help.y + help.h, l.pixels(l.rows[0].bounds).y);
            for area in [strip, help] {
                assert_eq!(l.hit(Some(area.center()), &menu.tabs[0], &menu.rows), None);
            }
            menu.state().mouse(false, -100, Pointer::Missing);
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
                    menu.state().mouse(true, 0, pointer);
                    menu.state().mouse(true, 0, pointer);
                    menu.state().mouse(false, 0, Pointer::Missing);
                    let (view, hover, clicks) = frame_at(&menu, &l, pos);
                    assert_eq!(view.first, 2);
                    assert_eq!(hover, Some(Hit::Row(slot + 2, Part::Switch)));
                    assert_eq!(clicks.len(), 1);
                    assert_eq!(clicks[0].hit, hover);
                    assert_eq!(menu.state().edits, [(slot + 2, true)]);
                    menu.state().edits.clear();
                }
            }
        }
        assert_eq!(
            Pointer::from_view(PointerView::default()).pixels(&layout(1920., 1080., 0)),
            None
        );
    }

    #[test]
    fn only_drawn_buttons_change_sliders_and_language_is_first() {
        let menu = Menu::new(
            keys::DEFAULT,
            vec![
                Row::Slider(100.into(), SLIDER),
                Row::Language(2, Language::Polish),
            ],
        );
        assert_eq!(menu.tabs[0], [1, 0]);
        assert_eq!(menu.titles, ["Ogólne", "Klawiatura i mysz", "Kontroler"]);
        let l = layout(2560., 1440., 0);
        for (slot, index) in [(0, 1), (1, 0)] {
            let r = &l.rows[slot];
            for (rect, part) in [(r.prev, Part::Prev), (r.next, Part::Next)] {
                let pointer = Pointer::Output(l.pixels(rect).center());
                menu.state().mouse(true, 0, pointer);
                menu.state().mouse(false, 0, Pointer::Missing);
                let (_, hover, _) = frame_at(&menu, &l, Some(l.pixels(rect).center()));
                assert_eq!(hover, Some(Hit::Row(index, part)));
            }
            assert_eq!(menu.state().edits, [(index, false), (index, true)]);
            menu.state().edits.clear();
        }
        for area in [l.rows[1].value, l.rows[1].bounds, l.rows[2].next] {
            menu.state()
                .mouse(true, 0, Pointer::Output(l.pixels(area).center()));
            menu.state().mouse(false, 0, Pointer::Missing);
            frame_at(&menu, &l, None);
        }
        assert!(menu.state().edits.is_empty());
        for y in [l.rows[0].bounds.y - 1., l.logical_height - MARGIN + 1.] {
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
            keys::DEFAULT,
            (0..18)
                .flat_map(|_| {
                    [
                        Row::Switch(false.into(), SWITCH),
                        Row::Switch(false.into(), KEY),
                        Row::Switch(false.into(), PAD),
                    ]
                })
                .collect(),
        );
        for (tab, wheel, expected) in [
            (0, -1, 3),
            (1, -100, 4),
            (2, 0, 0),
            (0, 0, 3),
            (1, 0, 4),
            (1, 100, 0),
        ] {
            let l = layout(1920., 1080., 0);
            menu.state()
                .mouse(true, 0, Pointer::Output(l.pixels(l.tabs[tab]).center()));
            menu.state().mouse(false, wheel, Pointer::Missing);
            let (view, hover, _) = frame_at(&menu, &l, Some(l.pixels(l.tabs[tab]).center()));
            assert_eq!(hover, Some(Hit::Tab(tab)));
            assert_eq!((view.tab, view.first, view.count), (tab, expected, 18));
            let (x, y) = l.pixels(l.rows[VISIBLE - 1].switch).center();
            menu.state()
                .mouse(true, 0, Pointer::Window(x / l.width, y / l.height));
            menu.state().mouse(false, 0, Pointer::Missing);
            let resized = layout(2560., 1440., 0);
            let last = resized.pixels(resized.rows[VISIBLE - 1].switch).center();
            frame_at(&menu, &resized, Some(last));
            assert_eq!(
                menu.state().edits,
                [((expected + VISIBLE - 1) * 3 + tab, true)]
            );
            menu.state().edits.clear();
        }
    }

    #[test]
    fn separate_presses_before_one_frame_keep_their_own_targets() {
        let menu = Menu::new(
            keys::DEFAULT,
            vec![
                Row::Switch(false.into(), SWITCH),
                Row::Switch(false.into(), SWITCH),
            ],
        );
        let l = layout(2560., 1440., 0);
        for r in &l.rows[..2] {
            menu.state()
                .mouse(true, 0, Pointer::Output(l.pixels(r.switch).center()));
            menu.state().mouse(false, 0, Pointer::Missing);
        }
        let (_, hover, clicks) = frame_at(&menu, &l, None);
        assert_eq!(menu.state().edits, [(0, true), (1, true)]);
        assert_eq!(hover, Some(Hit::Row(1, Part::Switch)));
        assert_eq!(clicks[1].hit, hover);
        assert_eq!(frame_at(&menu, &l, None).1, None);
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
