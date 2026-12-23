mod portrait_probe;
mod portrait_capture;

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use bbc_mods::host::PadSnapshot;
use bbc_mods::switches::{ChoiceEntry, SwitchEntry};
use pengvin_mod::detours::{
    DetourDesc, HOOK_BUSY, HOOK_BYTES_DIFFER, HOOK_INVALID, HOOK_NO_MEMORY, HOOK_NOT_FOUND,
    HOOK_OK, HOOK_TAKEN, HOOK_UNSUPPORTED,
};
use pengvin_mod::input::{
    PAD_A, PAD_B, PAD_DPAD_DOWN, PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP, PAD_LEFT_SHOULDER,
    PAD_LEFT_THUMB, PAD_MENU, PAD_RIGHT_SHOULDER, PAD_RIGHT_THUMB, PAD_VIEW, PAD_X, PAD_Y,
};
use pengvin_mod::{Host, LogLevel, NativeMod, declare_mod};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

static HOST: OnceLock<Host> = OnceLock::new();
static DETOUR_HANDLES: OnceLock<Mutex<Vec<u64>>> = OnceLock::new();
static MIRRORED_SWITCHES: OnceLock<Vec<SwitchEntry>> = OnceLock::new();
static MIRRORED_CHOICES: OnceLock<Vec<ChoiceEntry>> = OnceLock::new();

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
        let Some(host) = HOST.get() else {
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
    HOST.get().is_some_and(|h| h.memory().is_readable(addr, len))
}

fn read_bytes_shim(addr: usize, out: &mut [u8]) -> bool {
    HOST.get().is_some_and(|h| h.memory().read(addr, out))
}

fn key_down_shim(vk: u8) -> bool {
    HOST.get().is_some_and(|h| h.input().is_key_down(vk))
}

fn window_focused_shim() -> bool {
    HOST.get().is_none_or(|h| h.input().window_focused())
}

fn f32_to_i16_axis(v: f32) -> i16 {
    (v.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16
}

fn f32_to_u8_trig(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn pad_poll_shim(slot: u32) -> Option<PadSnapshot> {
    let pad = HOST.get()?.input().pad_state(slot)?;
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
    let Some(host) = HOST.get() else {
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
    let Some(host) = HOST.get() else {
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

    Err(format!(
        "detours.install failed at {target:#x}: {} ({code})",
        hook_err_name(code)
    ))
}

unsafe extern "C" fn on_bool_change(user: usize, _id: u32, value: bool) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if let Some(entry) = MIRRORED_SWITCHES.get().and_then(|v| v.get(user)) {
            entry.set(value);
        }
    }));
}

unsafe extern "C" fn on_choice_change(user: usize, _id: u32, index: u32) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if let Some(entry) = MIRRORED_CHOICES.get().and_then(|v| v.get(user)) {
            entry.set(index as usize);
        }
    }));
}

fn mirror_switches_to_pengvin_config(host: Host) {
    let switches = bbc_mods::switches::all_switches();
    let choices = bbc_mods::switches::all_choices();
    let _ = MIRRORED_SWITCHES.set(switches);
    let _ = MIRRORED_CHOICES.set(choices);

    let cfg = host.config();
    let mut count = 0usize;
    let mut applied = 0usize;
    if let Some(list) = MIRRORED_SWITCHES.get() {
        for (idx, entry) in list.iter().enumerate() {
            let cur = entry.get();
            // Keep legacy mods.ini preferences as the fallback for clean PengVIn configs.
            let default = entry.saved_value().unwrap_or(true);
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
                count += 1;
            }
        }
    }
    if let Some(list) = MIRRORED_CHOICES.get() {
        for (idx, entry) in list.iter().enumerate() {
            let owned = entry.values();
            if owned.is_empty() {
                continue;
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
                let is_keybind = entry.key.starts_with("intimacy.key_")
                    || entry.key.starts_with("intimacy.pad_");
                if !is_keybind {
                    let saved = (cfg.get_choice(id) as usize).min(refs.len() - 1);
                    if saved != cur {
                        entry.set(saved);
                        applied += 1;
                    }
                }
                count += 1;
            }
        }
    }
    let enabled_now = MIRRORED_SWITCHES
        .get()
        .and_then(|v| v.iter().find(|e| e.key == "intimacy.enabled"))
        .map(|e| e.get());
    host.log(
        LogLevel::Info,
        &format!(
            "visf-pengvin: mirrored {count} setting(s) into Pause -> Settings -> PengVIn -> Mods (applied={applied} value(s), intimacy.enabled={enabled_now:?})"
        ),
    );
}

struct VisfPengvinMod {
    host: Host,
    portrait_probe: Option<u64>,
    strangers_art: Option<u64>,
}

impl NativeMod for VisfPengvinMod {
    const HAS_MOUSE_LISTENER: bool = true;

    fn init(host: Host) -> Result<Self, String> {
        let _ = HOST.set(host);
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

        let strangers_art = portrait_probe::start_normal(host);
        let portrait_probe = portrait_probe::start(host);
        intimacy::set_strangers_capture(portrait_capture::capture);
        intimacy::install(base);
        mirror_switches_to_pengvin_config(host);
        host.log(LogLevel::Info, "visf-pengvin: intimacy::install finished");

        Ok(Self { host, portrait_probe, strangers_art })
    }

    fn on_mouse(&self, _buttons: u8, dx: i32, dy: i32, wheel: i32) -> bool {
        intimacy::on_mouse_event(dx, dy, wheel);
        false
    }

    fn shutdown(&self) {
        intimacy::set_strangers_enabled(false);
        intimacy::stop_strangers_capture();
        intimacy::set_strangers_art_ready(false);
        if let Some(handle) = self.strangers_art {
            self.host.world().unwatch_files(handle);
        }
        if let Some(handle) = self.portrait_probe {
            portrait_probe::stop(self.host, handle);
        }
        if let Some(mutex) = DETOUR_HANDLES.get()
            && let Ok(mut handles) = mutex.lock()
        {
            let detours = self.host.raw().detours;
            for handle in handles.drain(..) {
                unsafe { (detours.remove)(detours.ctx, handle) };
            }
        }
    }
}

declare_mod!(VisfPengvinMod);
