mod conflicts;
mod keys;
mod language;
mod menu;
mod portrait_capture;
mod portrait_probe;
use language::Language;
use menu::{Menu, Row};

// Only the host's built-in UI font needs transliteration. Keep the canvas and catalog Unicode.
fn ascii(text: &str) -> std::borrow::Cow<'_, str> {
    deunicode::deunicode_with_tofu_cow(text, "-")
}

fn startup_notice(language: Language, binding: KeyChord, failed: bool) -> String {
    let key = keys::label(binding);
    let action = match language {
        Language::Polish => "otwiera menu",
        _ => "opens menu",
    };
    let status = if failed { "VISF hook!" } else { "VISF:" };
    let notice = format!("{status} {key} {action}");
    // Leave room for wide key names on the host's built-in HUD.
    if failed && ascii(&notice).len() > 46 {
        format!("Hook! {key} {action}")
    } else {
        notice
    }
}

#[test]
fn startup_toast_uses_the_active_shortcut_and_reports_hook_failure() {
    use pengvin_mod::input::{MOD_ALT, MOD_CTRL, MOD_SHIFT};

    let wide = KeyChord::new(0x91, MOD_CTRL | MOD_SHIFT | MOD_ALT);
    for (lang, failed, default_notice, wide_notice) in [
        (
            Language::English,
            false,
            "VISF: Shift+F4 opens menu",
            "VISF: Ctrl+Shift+Alt+Scroll Lock opens menu",
        ),
        (
            Language::Polish,
            false,
            "VISF: Shift+F4 otwiera menu",
            "VISF: Ctrl+Shift+Alt+Scroll Lock otwiera menu",
        ),
        (
            Language::English,
            true,
            "VISF hook! Shift+F4 opens menu",
            "Hook! Ctrl+Shift+Alt+Scroll Lock opens menu",
        ),
        (
            Language::Polish,
            true,
            "VISF hook! Shift+F4 otwiera menu",
            "Hook! Ctrl+Shift+Alt+Scroll Lock otwiera menu",
        ),
    ] {
        assert_eq!(
            ascii(&startup_notice(lang, keys::DEFAULT, failed)),
            default_notice
        );
        assert_eq!(ascii(&startup_notice(lang, wide, failed)), wide_notice);
        for vk in (0..=255).filter(|&vk| keys::bindable(vk)) {
            let chord = KeyChord::new(vk, MOD_CTRL | MOD_SHIFT | MOD_ALT);
            let text = startup_notice(lang, chord, failed);
            let text = ascii(&text);
            assert!(
                text.len() <= 50 && text.contains(&keys::label(chord)),
                "{text}"
            );
            assert_eq!(text.to_ascii_lowercase().contains("hook"), failed);
        }
    }
}

// Changing the choice takes effect next launch. Never reinstall hooks here.
unsafe extern "C" fn language_changed(_: usize, _: u32, index: u32) {
    if let Some(host) = active_host() {
        let notice = Language::from_index(index).catalog().restart_notice;
        host.toast(&ascii(notice), 4000);
    }
}

#[test]
fn language_toast_uses_ascii_without_changing_the_catalog() {
    let notice = Language::Polish.catalog().restart_notice;
    assert_eq!(
        ascii(notice),
        "VISF: uruchom gre ponownie, zeby wlaczyc jezyk polski."
    );
    assert!(notice.contains("włączyć"));
}

#[test]
fn generic_modifiers_check_both_left_and_right_win32_codes() {
    assert_eq!(modifier_side_vks(0x10), &[0xA0, 0xA1]); // VK_SHIFT
    assert_eq!(modifier_side_vks(0x11), &[0xA2, 0xA3]); // VK_CONTROL
    assert_eq!(modifier_side_vks(0x12), &[0xA4, 0xA5]); // VK_MENU
    for vk in [0x00, b'A', b'W', 0xA0, 0xA1, 0x20, 0xDC] {
        assert!(modifier_side_vks(vk).is_empty(), "{vk:#x} is not a generic modifier");
    }
}

#[test]
fn saved_keybind_choice_syncs_to_ini_and_stale_preset_keeps_ini() {
    // Clean install: no saved config yet, so every choice registers at its current value.
    assert_eq!(keybind_sync_decision(0, 0), ChoiceSync::Noop);
    assert_eq!(layout_sync_decision(0, 0, false), ChoiceSync::Noop);
    assert_eq!(layout_sync_decision(0, 0, true), ChoiceSync::Noop);
    assert_eq!(keybind_sync_decision(3, 3), ChoiceSync::Noop);
    assert_eq!(keybind_sync_decision(6, 3), ChoiceSync::ApplySaved);
    assert_eq!(layout_sync_decision(0, 4, false), ChoiceSync::ApplySaved);
    assert_eq!(layout_sync_decision(0, 4, true), ChoiceSync::RefreshFromIni);
    assert_eq!(layout_sync_decision(4, 4, true), ChoiceSync::Noop);
}

#[test]
fn keybind_and_layout_choices_are_classified_by_config_key() {
    assert!(is_keybind_choice("intimacy.key_move_mod"));
    assert!(is_keybind_choice("intimacy.pad_move_mod"));
    assert!(!is_keybind_choice("intimacy.key_preset"));
    assert!(!is_keybind_choice("intimacy.controller_swap"));
    assert!(is_layout_choice("intimacy.key_preset"));
    assert!(is_layout_choice("intimacy.controller_swap"));
    assert!(!is_layout_choice("intimacy.key_move_mod"));
}

#[test]
fn legacy_config_switches_migrate_to_slider_percentages() {
    let entry = Slider {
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
    for (saved, expected) in [("true", Some(100)), ("false", Some(0)), ("75", None)] {
        let config = toml_edit::Document::parse(format!("\"{}\" = {saved}", entry.key)).unwrap();
        assert_eq!(legacy_slider_percent(&entry, &config), expected);
    }
    assert_eq!(slider_percent(&entry, 78), 80);
    assert_eq!(slider_percent(&entry, i64::MAX), 200);
}

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, Once, OnceLock, RwLock};

use bbc_mods::host::PadSnapshot;
use bbc_mods::switches::{ChoiceEntry, Slider, SwitchEntry};
use pengvin_mod::actions::KeyChord;
use pengvin_mod::config::ConfigId;
use pengvin_mod::detours::{
    DetourDesc, HOOK_BUSY, HOOK_BYTES_DIFFER, HOOK_INVALID, HOOK_NO_MEMORY, HOOK_NOT_FOUND,
    HOOK_OK, HOOK_TAKEN, HOOK_UNSUPPORTED,
};
use pengvin_mod::input::{
    MOUSE_LEFT, MOUSE_MIDDLE, MOUSE_RIGHT, MOUSE_X1, MOUSE_X2, PAD_A, PAD_B, PAD_DPAD_DOWN,
    PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP, PAD_LEFT_SHOULDER, PAD_LEFT_THUMB, PAD_MENU,
    PAD_RIGHT_SHOULDER, PAD_RIGHT_THUMB, PAD_VIEW, PAD_X, PAD_Y,
};
use pengvin_mod::overlay::Overlay;
use pengvin_mod::{Host, LogLevel, NativeMod, declare_mod};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

static HOST: RwLock<Option<Host>> = RwLock::new(None);

// Keep the read lock through the entire API call. Nested callbacks (including
// tracing) must not wait behind a shutdown writer while holding another read.
struct HostGuard(std::sync::RwLockReadGuard<'static, Option<Host>>);

impl std::ops::Deref for HostGuard {
    type Target = Host;

    fn deref(&self) -> &Host {
        self.0.as_ref().expect("HostGuard holds a live host")
    }
}

fn active_host() -> Option<HostGuard> {
    let guard = HOST.try_read().ok()?;
    guard.as_ref()?;
    Some(HostGuard(guard))
}

fn detach_host() -> Option<Host> {
    HOST.write().unwrap_or_else(|e| e.into_inner()).take()
}

static POSE_HOOK_BYTES_DIFFER: AtomicBool = AtomicBool::new(false);
static DETOUR_HANDLES: OnceLock<Mutex<Vec<u64>>> = OnceLock::new();
static MIRRORED_SWITCHES: OnceLock<Vec<SwitchEntry>> = OnceLock::new();
static MIRRORED_CHOICES: OnceLock<Vec<ChoiceEntry>> = OnceLock::new();
static MIRRORED_SLIDERS: OnceLock<Vec<Slider>> = OnceLock::new();

struct MsgVisitor {
    message: String,
    fields: String,
}

impl MsgVisitor {
    fn new() -> Self {
        Self {
            message: String::new(),
            fields: String::new(),
        }
    }

    fn push_field(&mut self, name: &str, value: String) {
        if name == "message" {
            self.message = value;
        } else {
            if !self.fields.is_empty() {
                self.fields.push(' ');
            }
            self.fields.push_str(name);
            self.fields.push('=');
            self.fields.push_str(&value);
        }
    }

    fn finish(self) -> String {
        if self.fields.is_empty() {
            self.message
        } else if self.message.is_empty() {
            self.fields
        } else {
            format!("{} ({})", self.message, self.fields)
        }
    }
}

impl Visit for MsgVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.push_field(field.name(), format!("{value:?}"));
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.push_field(field.name(), value.to_owned());
    }
}

struct HostTracingSubscriber;

impl Subscriber for HostTracingSubscriber {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        *metadata.level() <= Level::INFO
    }

    fn new_span(&self, _span: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _span: &Id, _values: &Record<'_>) {}

    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let Some(host) = active_host() else {
            return;
        };
        let level = match *event.metadata().level() {
            Level::ERROR => LogLevel::Error,
            Level::WARN => LogLevel::Warn,
            Level::INFO => LogLevel::Info,
            Level::DEBUG | Level::TRACE => LogLevel::Debug,
        };
        let mut visitor = MsgVisitor::new();
        event.record(&mut visitor);
        let body = visitor.finish();
        if !body.is_empty() {
            host.log(level, &format!("[{}] {body}", event.metadata().target()));
        }
    }

    fn enter(&self, _span: &Id) {}

    fn exit(&self, _span: &Id) {}
}

#[test]
fn tracing_without_host_skips_event_formatting() {
    struct Unexpected;
    impl fmt::Debug for Unexpected {
        fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
            panic!("formatted an event without a live host");
        }
    }

    assert!(detach_host().is_none());
    tracing::subscriber::with_default(HostTracingSubscriber, || {
        tracing::info!(value = ?Unexpected);
    });
}

fn hook_err_name(code: u32) -> &'static str {
    match code {
        HOOK_OK => "HOOK_OK",
        HOOK_INVALID => "HOOK_INVALID",
        HOOK_BYTES_DIFFER => "HOOK_BYTES_DIFFER",
        HOOK_UNSUPPORTED => "HOOK_UNSUPPORTED",
        HOOK_NO_MEMORY => "HOOK_NO_MEMORY",
        HOOK_BUSY => "HOOK_BUSY",
        HOOK_TAKEN => "HOOK_TAKEN",
        HOOK_NOT_FOUND => "HOOK_NOT_FOUND",
        _ => "HOOK_UNKNOWN",
    }
}

fn is_readable_shim(addr: usize, len: usize) -> bool {
    active_host().is_some_and(|h| h.memory().is_readable(addr, len))
}

fn read_bytes_shim(addr: usize, out: &mut [u8]) -> bool {
    active_host().is_some_and(|h| h.memory().read(addr, out))
}

fn mouse_button_mask(vk: u8) -> u32 {
    match vk {
        0x01 => MOUSE_LEFT,
        0x02 => MOUSE_RIGHT,
        0x04 => MOUSE_MIDDLE,
        0x05 => MOUSE_X1,
        0x06 => MOUSE_X2,
        _ => 0,
    }
}

/// Left/right virtual-key codes of a generic Win32 modifier. PengVIn on Linux reports modifiers
/// only as their side-specific codes (`0xA0`/`0xA1` Shift, `0xA2`/`0xA3` Ctrl, `0xA4`/`0xA5` Alt)
/// and never the generic `VK_SHIFT`/`VK_CONTROL`/`VK_MENU` that keybinds like `kb_move_mod = Shift`
/// or `Ctrl+E` test for, so a generic query must check both sides.
fn modifier_side_vks(vk: u8) -> &'static [u8] {
    match vk {
        0x10 => &[0xA0, 0xA1], // VK_SHIFT -> VK_LSHIFT | VK_RSHIFT
        0x11 => &[0xA2, 0xA3], // VK_CONTROL -> VK_LCONTROL | VK_RCONTROL
        0x12 => &[0xA4, 0xA5], // VK_MENU (Alt) -> VK_LMENU | VK_RMENU
        _ => &[],
    }
}

fn key_down_shim(vk: u8) -> bool {
    // VISF also polls held keys and mouse buttons independently of event consumption.
    if menu::is_open() {
        return false;
    }
    let mask = mouse_button_mask(vk);
    if mask != 0 {
        return active_host().is_some_and(|h| {
            let table = h.raw().input_more;
            (unsafe { (table.mouse_buttons)(table.ctx) } & mask) != 0
        });
    }
    let sides = modifier_side_vks(vk);
    active_host().is_some_and(|h| {
        if sides.is_empty() {
            h.input().is_key_down(vk)
        } else {
            sides.iter().any(|&side| h.input().is_key_down(side))
        }
    })
}

fn window_focused_shim() -> bool {
    active_host().is_none_or(|h| h.input().window_focused())
}

fn f32_to_i16_axis(v: f32) -> i16 {
    (v.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16
}

fn f32_to_u8_trig(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn pad_poll_shim(slot: u32) -> Option<PadSnapshot> {
    let pad = active_host()?.input().pad_state(slot)?;
    let b = pad.buttons;
    let mut xinput: u16 = 0;
    if b & PAD_DPAD_UP != 0 {
        xinput |= 0x0001;
    }
    if b & PAD_DPAD_DOWN != 0 {
        xinput |= 0x0002;
    }
    if b & PAD_DPAD_LEFT != 0 {
        xinput |= 0x0004;
    }
    if b & PAD_DPAD_RIGHT != 0 {
        xinput |= 0x0008;
    }
    if b & PAD_MENU != 0 {
        xinput |= 0x0010;
    }
    if b & PAD_VIEW != 0 {
        xinput |= 0x0020;
    }
    if b & PAD_LEFT_THUMB != 0 {
        xinput |= 0x0040;
    }
    if b & PAD_RIGHT_THUMB != 0 {
        xinput |= 0x0080;
    }
    if b & PAD_LEFT_SHOULDER != 0 {
        xinput |= 0x0100;
    }
    if b & PAD_RIGHT_SHOULDER != 0 {
        xinput |= 0x0200;
    }
    if b & PAD_A != 0 {
        xinput |= 0x1000;
    }
    if b & PAD_B != 0 {
        xinput |= 0x2000;
    }
    if b & PAD_X != 0 {
        xinput |= 0x4000;
    }
    if b & PAD_Y != 0 {
        xinput |= 0x8000;
    }
    Some(PadSnapshot {
        buttons: xinput,
        left_trigger: f32_to_u8_trig(pad.left_trigger),
        right_trigger: f32_to_u8_trig(pad.right_trigger),
        thumb_lx: f32_to_i16_axis(pad.left_x),
        thumb_ly: f32_to_i16_axis(pad.left_y),
        thumb_rx: f32_to_i16_axis(pad.right_x),
        thumb_ry: f32_to_i16_axis(pad.right_y),
    })
}

fn write_slot_shim(addr: usize, value: usize) -> Result<(), String> {
    let Some(host) = active_host() else {
        return Err("visf-pengvin: HOST not initialized".to_owned());
    };
    let bytes = value.to_ne_bytes();
    if unsafe { host.memory_ext().patch_live(addr, None, &bytes) } {
        return Ok(());
    }
    if unsafe { host.memory().write(addr, &bytes) } {
        Ok(())
    } else {
        Err(format!("patch_live and memory().write failed at {addr:#x}"))
    }
}

fn detour_shim(
    target: usize,
    entry: &[u8],
    _rip_rel: &[usize],
    hook: usize,
    original: &AtomicUsize,
) -> Result<(), String> {
    let Some(host) = active_host() else {
        return Err("visf-pengvin: HOST not initialized".to_owned());
    };

    // DetourDesc accepts expected_len == 0 or 5..=32.
    let exp_slice = if entry.len() > 32 {
        if !host.memory().is_readable(target, entry.len()) {
            return Err(format!("target {target:#x} not readable ({} bytes)", entry.len()));
        }
        let got = unsafe { std::slice::from_raw_parts(target as *const u8, entry.len()) };
        if got != entry {
            return Err(format!("entry bytes differ at {target:#x} ({} bytes)", entry.len()));
        }
        &entry[..32]
    } else if entry.len() >= 5 {
        entry
    } else {
        &[]
    };

    let desc = DetourDesc {
        size: std::mem::size_of::<DetourDesc>() as u32,
        flags: 0,
        target,
        expected: if exp_slice.is_empty() {
            std::ptr::null()
        } else {
            exp_slice.as_ptr()
        },
        expected_len: exp_slice.len(),
        detour: hook,
        out_original: original.as_ptr(),
    };

    let mut handle = 0u64;
    let detours = host.raw().detours;
    let code = unsafe { (detours.install)(detours.ctx, &raw const desc, &raw mut handle) };
    if code == HOOK_OK {
        if handle != 0
            && let Ok(mut handles) = DETOUR_HANDLES.get_or_init(|| Mutex::new(Vec::new())).lock()
        {
            handles.push(handle);
        }
        if original.load(Ordering::Acquire) == 0 {
            return Err(format!(
                "detours.install returned HOOK_OK but left original=0 at {target:#x}"
            ));
        }
        return Ok(());
    }

    // Fallback to exclusive ABI v1.0 install_detour_into only when detours table isn't supported.
    if code == HOOK_INVALID {
        let exp = (!exp_slice.is_empty()).then_some(exp_slice);
        if unsafe { host.hooks().install_detour_into(target, exp, hook, original) }
            && original.load(Ordering::Acquire) != 0
        {
            return Ok(());
        }
    }

    let mut error = format!(
        "detours.install failed at {target:#x}: {} ({code})",
        hook_err_name(code)
    );
    if code == HOOK_BYTES_DIFFER {
        if target.checked_sub(host.title_base()) == Some(0x04DA_5740) {
            POSE_HOOK_BYTES_DIFFER.store(true, Ordering::Release);
        }
        let n = entry.len().min(16);
        let mut found = [0u8; 16];
        if host.memory().read(target, &mut found[..n]) {
            error.push_str(&format!(" live={:02x?}", &found[..n]));
        } else {
            error.push_str(" live=<unreadable>");
        }
        error.push_str(&format!(" expected={:02x?}", &entry[..n]));

        let detours_more = host.raw().detours_more;
        let mut orig = [0u8; 16];
        if n != 0
            && unsafe { (detours_more.original_bytes)(detours_more.ctx, target, orig.as_mut_ptr(), n) }
        {
            error.push_str(&format!(" orig={:02x?}", &orig[..n]));
        }
    }
    Err(error)
}

unsafe extern "C" fn on_bool_change(user: usize, _id: u32, value: bool) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if let Some(entry) = MIRRORED_SWITCHES.get().and_then(|v| v.get(user))
            && entry.get() != value
        {
            entry.set(value);
        }
    }));
}

unsafe extern "C" fn on_choice_change(user: usize, id: u32, index: u32) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if let Some(entry) = MIRRORED_CHOICES.get().and_then(|v| v.get(user))
            && let Some(host) = active_host()
            && host.config().get_choice(id) == index
        {
            menu::apply_choice(&host.config(), id, entry, index as usize);
        }
    }));
}

unsafe extern "C" fn on_slider_change(user: usize, _id: u32, percent: i64) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if let Some(entry) = MIRRORED_SLIDERS.get().and_then(|list| list.get(user)) {
            let percent = slider_percent(entry, percent);
            if (entry.get)() != percent {
                (entry.set)(percent);
            }
        }
    }));
}

fn slider_percent(entry: &Slider, percent: i64) -> i32 {
    let clamped = percent.clamp(i64::from(entry.min), i64::from(entry.max)) as i32;
    let offset = clamped - entry.min;
    (entry.min + (offset + entry.step / 2) / entry.step * entry.step).min(entry.max)
}

fn legacy_slider_percent(entry: &Slider, config: &toml_edit::Document<String>) -> Option<i32> {
    let on = config.get(entry.key)?.as_bool()?;
    Some(if on { entry.legacy_on } else { entry.min })
}

/// Choices backed by `intimacy-keys.ini` (KB+M `intimacy.key_*` and controller `intimacy.pad_*`),
/// excluding the layout presets that rewrite the whole file.
fn is_keybind_choice(key: &str) -> bool {
    !is_layout_choice(key) && (key.starts_with("intimacy.key_") || key.starts_with("intimacy.pad_"))
}

/// Choices that rewrite every entry in `intimacy-keys.ini` at once (all KB+M keys, or all pad
/// binds), so a preset saved in PengVIn's config next to newer keybind values is stale.
fn is_layout_choice(key: &str) -> bool {
    key == "intimacy.key_preset" || key == "intimacy.controller_swap"
}

/// What the startup mirror does for one choice whose saved PengVIn config index (`saved`) differs
/// from the value `intimacy-keys.ini` holds now (`cur`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChoiceSync {
    /// Both agree (or the config never saved this choice): nothing to do.
    Noop,
    /// The config is the source of truth: apply `saved` (e.g. `kb_move_mod = Mouse4` picked in
    /// PengVIn's Mod Menu) to `intimacy-keys.ini`.
    ApplySaved,
    /// Keep the ini value and refresh the saved config entry from it instead.
    RefreshFromIni,
}

fn keybind_sync_decision(saved: usize, cur: usize) -> ChoiceSync {
    if saved == cur { ChoiceSync::Noop } else { ChoiceSync::ApplySaved }
}

/// A layout preset saved in the config is only applied when the config holds no pending keybind
/// edits; otherwise the keybinds were chosen after the preset (or the preset value is a stale
/// title-side persist) and resetting the whole ini from it would discard them.
fn layout_sync_decision(saved: usize, cur: usize, keybind_edits_applied: bool) -> ChoiceSync {
    if saved == cur {
        ChoiceSync::Noop
    } else if keybind_edits_applied {
        ChoiceSync::RefreshFromIni
    } else {
        ChoiceSync::ApplySaved
    }
}

fn switch_default(key: &str, legacy: Option<bool>) -> bool {
    // This opt-in belongs to PengVIn config only. Never inherit a Windows mods.ini opt-in.
    key != "intimacy.ambient_propositions" && legacy.unwrap_or(true)
}

#[test]
fn ambient_switch_defaults_off_without_changing_existing_switches() {
    assert!(!switch_default("intimacy.ambient_propositions", None));
    assert!(!switch_default("intimacy.ambient_propositions", Some(true)));
    assert!(switch_default("intimacy.flirt", None));
    assert!(!switch_default("intimacy.flirt", Some(false)));
}

// The host gives each mod .pengvin/data/<mod_id>.
fn pengvin_dir(host: &Host) -> Option<&Path> {
    Path::new(host.data_dir()).parent()?.parent()
}

fn mirror_switches_to_pengvin_config(
    host: Host,
    language: Language,
    language_id: ConfigId,
) -> Menu {
    const VOCAL_INTENSITY_KEY: &str = "intimacy.vocal_intensity";

    let switches = bbc_mods::switches::all_switches();
    let choices = bbc_mods::switches::all_choices();
    let _ = MIRRORED_SWITCHES.set(switches);
    let _ = MIRRORED_CHOICES.set(choices);
    let _ = MIRRORED_SLIDERS.set(bbc_mods::switches::all_sliders());

    let saved_config = pengvin_dir(&host)
        .and_then(|root| std::fs::read_to_string(root.join("config/visf-pengvin.toml")).ok())
        .and_then(|text| toml_edit::Document::parse(text).ok());

    let cfg = host.config();
    let mut rows = vec![Row::Language(language_id, language)];
    let mut applied = 0usize;
    let mut keys_applied = 0usize;
    let mut regs = Vec::new();
    let mut register_choice = |idx, entry: &'static ChoiceEntry| {
        let owned = entry.values();
        if owned.is_empty() {
            return;
        }
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        let cur = entry.get().min(refs.len() - 1);
        if let Some(id) = cfg.register_choice(
            entry.key,
            entry.label,
            entry.help,
            &refs,
            cur as u32,
            Some(on_choice_change),
            idx,
        ) {
            regs.push((entry, id, owned));
        }
    };
    let mut vocal_intensity = MIRRORED_CHOICES
        .get()
        .into_iter()
        .flatten()
        .enumerate()
        .find(|(_, entry)| entry.key == VOCAL_INTENSITY_KEY);
    if let Some(list) = MIRRORED_SWITCHES.get() {
        for (idx, entry) in list.iter().enumerate() {
            let cur = entry.get();
            // Keep legacy mods.ini preferences as the fallback for clean PengVIn configs.
            let default = switch_default(entry.key, entry.saved_value());
            if let Some(id) = cfg.register_bool(
                entry.key,
                entry.label,
                entry.help,
                default,
                Some(on_bool_change),
                idx,
            ) {
                let saved = cfg.get_bool(id);
                if saved != cur {
                    entry.set(saved);
                    applied += 1;
                }
                rows.push(Row::Switch(id, entry));
            }
            // Register this choice next to the framework switch in PengVIn's menu.
            if entry.key == "intimacy.enabled"
                && let Some((idx, choice)) = vocal_intensity.take()
            {
                register_choice(idx, choice);
            }
        }
    }
    if let Some(list) = MIRRORED_CHOICES.get() {
        // Register every choice first (the host restores the saved config values into the
        // registry here), then sync keybinds before presets: a keybind picked in PengVIn's
        // Mod Menu must win over a stale preset saved next to it.
        let other_choices = list
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.key != VOCAL_INTENSITY_KEY);
        for (idx, entry) in vocal_intensity.into_iter().chain(other_choices) {
            register_choice(idx, entry);
        }

        // Pass 1: keybinds -> `intimacy-keys.ini`.
        for &(entry, id, ref options) in &regs {
            let len = options.len();
            if !is_keybind_choice(entry.key) {
                continue;
            }
            let cur = entry.get().min(len - 1);
            let saved = (cfg.get_choice(id) as usize).min(len - 1);
            if keybind_sync_decision(saved, cur) != ChoiceSync::ApplySaved {
                continue;
            }
            entry.set(saved);
            if entry.get() == saved {
                applied += 1;
                keys_applied += 1;
            } else {
                // That index no longer selects a bind (e.g. it pointed at the "Własny (...)"
                // placeholder); keep the ini and refresh the config from it.
                let now = entry.get().min(len - 1);
                let _ = cfg.set_choice(id, now as u32);
                host.log(
                    LogLevel::Warn,
                    &format!(
                        "visf-pengvin: saved keybind {} = {} not applicable, keeping {}",
                        entry.key, saved, now
                    ),
                );
            }
        }

        // Pass 2: layout presets and every other choice.
        for &(entry, id, ref options) in &regs {
            let len = options.len();
            if is_keybind_choice(entry.key) {
                continue;
            }
            let cur = entry.get().min(len - 1);
            let saved = (cfg.get_choice(id) as usize).min(len - 1);
            let decision = if is_layout_choice(entry.key) {
                layout_sync_decision(saved, cur, keys_applied > 0)
            } else {
                layout_sync_decision(saved, cur, false)
            };
            match decision {
                ChoiceSync::Noop => {}
                ChoiceSync::ApplySaved => {
                    entry.set(saved);
                    applied += 1;
                }
                ChoiceSync::RefreshFromIni => {
                    let _ = cfg.set_choice(id, cur as u32);
                    host.log(
                        LogLevel::Info,
                        &format!(
                            "visf-pengvin: saved preset {} = {} predates the keybinds applied from the config; keeping {}",
                            entry.key, saved, cur
                        ),
                    );
                }
            }
        }
    }
    if let Some(list) = MIRRORED_SLIDERS.get() {
        for (idx, entry) in list.iter().enumerate() {
            let cur = (entry.get)();
            let legacy = saved_config.as_ref().and_then(|doc| legacy_slider_percent(entry, doc));
            if let Some(id) = cfg.register_int(
                entry.key,
                entry.label,
                entry.help,
                i64::from(legacy.unwrap_or(cur)),
                i64::from(entry.min),
                i64::from(entry.max),
                i64::from(entry.step),
                Some(on_slider_change),
                idx,
            ) {
                let saved = cfg.get_int(id);
                let percent = legacy.unwrap_or_else(|| slider_percent(entry, saved));
                if percent != cur || legacy.is_some() {
                    (entry.set)(percent);
                    applied += 1;
                }
                if legacy.is_some() || saved != i64::from(percent) {
                    let _ = cfg.set_int(id, i64::from(percent));
                }
                rows.push(Row::Slider(id, entry));
            }
        }
    }
    rows.extend(regs.into_iter().map(|(entry, id, labels)| Row::Choice(id, entry, labels)));
    let count = rows.len();
    let enabled_now = MIRRORED_SWITCHES
        .get()
        .and_then(|v| v.iter().find(|e| e.key == "intimacy.enabled"))
        .map(|e| e.get());
    host.log(
        LogLevel::Info,
        &format!(
            "visf-pengvin: mirrored {count} setting(s) into PengVIn config and VISF settings menu (applied={applied} value(s), keybinds={keys_applied}, intimacy.enabled={enabled_now:?})"
        ),
    );
    rows.push(Row::MenuKey(language));
    Menu::new(keys::load(host), rows)
}

fn register_ttdb_overlays(host: Host) {
    for (file, target) in [
        ("overlays/ttdb_ui.ttpf", "data/ttdb/ui/ttdb_ui.ttpf"),
        ("overlays/ttdb_peds_1_3.ttpf", "data/ttdb/peds/ttdb_peds_1_3.ttpf"),
    ] {
        let source = [host.mod_dir(), host.data_dir()]
            .into_iter()
            .filter(|dir| !dir.is_empty())
            .filter_map(|dir| std::path::absolute(PathBuf::from(dir).join(file)).ok())
            .find(|path| path.is_file());
        let Some(source) = source else {
            continue;
        };
        let Some(source) = source.to_str() else {
            host.log(LogLevel::Warn, &format!("VISF overlay failed: {file} (non-UTF-8 path)"));
            continue;
        };

        if host.files().overlay(target, source).is_some() {
            host.log(LogLevel::Info, &format!("VISF overlay registered: {target}"));
        } else {
            host.log(LogLevel::Warn, &format!("VISF overlay failed: {target}"));
        }
    }
}

#[derive(Default)]
struct StartupToast {
    armed: AtomicBool,
    once: Once,
}

impl StartupToast {
    fn tick(&self, player_ready: bool) {
        // PengVIn 0.3.2 passes PLAYER_PED != 0. Remember even a brief ready
        // tick until the HUD thread has a drawable surface.
        if player_ready && !self.armed.load(Ordering::Relaxed) {
            self.armed.store(true, Ordering::Release);
        }
    }

    fn show(&self, width: f32, height: f32, enqueue: impl FnOnce()) {
        if self.armed.load(Ordering::Acquire)
            && width.is_finite()
            && height.is_finite()
            && width > 0.
            && height > 0.
        {
            self.once.call_once(enqueue);
        }
    }
}

#[test]
fn startup_waits_for_a_player_and_drawable_hud() {
    let toast = StartupToast::default();
    toast.tick(false);
    toast.show(1920., 1080., || panic!());
    toast.tick(true);
    toast.tick(false);
    toast.show(0., 1080., || panic!());
    toast.show(1920., f32::NAN, || panic!());
    let mut count = 0;
    toast.show(1920., 1080., || count += 1);
    toast.tick(true);
    toast.show(1920., 1080., || panic!());
    assert_eq!(count, 1);
}

struct VisfPengvinMod {
    menu: Menu,
    startup_toast: StartupToast,
    portrait_probe: Option<u64>,
    strangers_art: Option<u64>,
}

impl NativeMod for VisfPengvinMod {
    const HAS_OVERLAY: bool = true;
    const HAS_KEY_LISTENER: bool = true;
    const HAS_MOUSE_LISTENER: bool = true;

    fn init(host: Host) -> Result<Self, String> {
        // The SDK skips shutdown if init fails or panics.
        struct InitGuard;
        impl Drop for InitGuard {
            fn drop(&mut self) {
                detach_host();
            }
        }
        *HOST.write().unwrap_or_else(|e| e.into_inner()) = Some(host);
        let init_guard = InitGuard;
        let _ = tracing::subscriber::set_global_default(HostTracingSubscriber);

        let mod_dir = host.mod_dir();
        if !mod_dir.is_empty() {
            bbc_mods::host::set_module_dir(PathBuf::from(mod_dir));
        }
        let data_dir = host.data_dir();
        if PathBuf::from(data_dir).is_absolute() {
            let dir = PathBuf::from(data_dir);
            match std::fs::create_dir_all(&dir) {
                Ok(()) => bbc_mods::host::set_data_dir(dir),
                Err(e) => host.log(LogLevel::Warn, &format!("VISF data directory unavailable: {e}")),
            }
        }

        register_ttdb_overlays(host);

        bbc_mods::host::set_is_readable(is_readable_shim);
        bbc_mods::host::set_read_bytes(read_bytes_shim);
        bbc_mods::host::set_write_slot(write_slot_shim);
        bbc_mods::host::set_detour(detour_shim);
        bbc_mods::host::set_key_down(key_down_shim);
        bbc_mods::host::set_window_focused(window_focused_shim);
        bbc_mods::host::set_pad_poll(pad_poll_shim);

        let base = host.title_base();
        let size = host.title_image_size();
        let ts = host.title_timestamp();
        host.log(
            LogLevel::Info,
            &format!(
                "visf-pengvin: init title_base={base:#x} size={size:#x} timestamp={ts:#x} mod_dir={} data_dir={}",
                host.mod_dir(),
                host.data_dir(),
            ),
        );

        let (language, language_id) = language::register(host, language_changed)
            .ok_or_else(|| "VISF: could not register intimacy.language".to_owned())?;
        host.log(LogLevel::Info, &format!("VISF active language: {language:?}"));
        intimacy::set_language(language);
        let strangers_art = portrait_probe::start_normal(host);
        let portrait_probe = portrait_probe::start(host);
        intimacy::set_strangers_capture(portrait_capture::capture);
        POSE_HOOK_BYTES_DIFFER.store(false, Ordering::Release);
        intimacy::install(base);
        let mut menu = mirror_switches_to_pengvin_config(host, language, language_id);
        menu.load_fonts(host);
        host.log(LogLevel::Info, "visf-pengvin: intimacy::install finished");

        std::mem::forget(init_guard);
        Ok(Self {
            menu,
            startup_toast: StartupToast::default(),
            portrait_probe,
            strangers_art,
        })
    }

    fn tick(&self, _frame: u32, _dt: f64, player_ready: bool) {
        self.startup_toast.tick(player_ready);
        if let Some(host) = active_host() {
            self.menu.tick(*host);
        }
    }

    fn overlay(&self, surface: &Overlay) {
        if let Some(host) = active_host() {
            // The host starts the expiry timer on enqueue, before rendering toasts.
            self.startup_toast
                .show(surface.width, surface.height, || {
                    let failed = POSE_HOOK_BYTES_DIFFER.load(Ordering::Acquire);
                    let notice = startup_notice(self.menu.language, self.menu.binding(), failed);
                    host.toast(&ascii(&notice), 4000);
                });
            self.menu.draw(*host, surface);
        }
    }

    fn on_key(&self, vk: u8, down: bool, repeats: u16, modifiers: u8) -> bool {
        active_host().is_some_and(|host| self.menu.on_key(*host, vk, down, repeats, modifiers))
    }

    fn on_mouse(&self, buttons: u8, dx: i32, dy: i32, wheel: i32) -> bool {
        let Some(host) = active_host() else { return false };
        if self.menu.on_mouse(*host, buttons, wheel) {
            return true;
        }
        intimacy::on_mouse_buttons(buttons);
        intimacy::on_mouse_event(dx, dy, wheel);
        false
    }

    fn shutdown(&self) {
        // Drain in-flight calls before cleanup. Only this stack retains the API.
        let Some(host) = detach_host() else { return };
        self.menu.shutdown(host);
        intimacy::set_strangers_enabled(false);
        intimacy::stop_strangers_capture();
        intimacy::set_strangers_art_ready(false);
        if let Some(handle) = self.strangers_art {
            host.world().unwatch_files(handle);
        }
        if let Some(handle) = self.portrait_probe {
            portrait_probe::stop(host, handle);
        }
        if let Some(mutex) = DETOUR_HANDLES.get()
            && let Ok(mut handles) = mutex.lock()
        {
            let detours = host.raw().detours;
            for handle in handles.drain(..) {
                unsafe { (detours.remove)(detours.ctx, handle) };
            }
        }
    }
}

declare_mod!(VisfPengvinMod);
