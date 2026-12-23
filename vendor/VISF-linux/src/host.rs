//! What the host launcher hands to the mods: its inline-detour helper (as in bbc-wardrobe) and
//! a writer for pointer slots in the mapped executable (vtable slots), done here with
//! `VirtualProtect`.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// The host's inline detour: patch `target` (whose first bytes must equal `entry`, with
/// `rip_rel` listing RIP-relative instruction offsets inside them) to jump to `hook`, and store a
/// trampoline to the original in `original`.
pub type DetourFn = fn(target: usize, entry: &[u8], rip_rel: &[usize], hook: usize, original: &AtomicUsize) -> Result<(), String>;

static DETOUR: OnceLock<DetourFn> = OnceLock::new();
static TITLE_TLS_INDEX: AtomicU32 = AtomicU32::new(u32::MAX);

/// Stores the host's detour helper (once; later calls keep the first).
pub fn set_detour(detour: DetourFn) {
    let _ = DETOUR.set(detour);
}

/// Stores the mapped title's TLS slot index (provided by `xinput1_4.dll` or `larp-loader`).
pub fn set_title_tls_index(index: u32) {
    TITLE_TLS_INDEX.store(index, Ordering::Release);
}

/// Returns the mapped title's TLS slot index, if provided by the host.
pub fn title_tls_index() -> Option<u32> {
    let idx = TITLE_TLS_INDEX.load(Ordering::Acquire);
    (idx != u32::MAX).then_some(idx)
}

/// Places an inline detour through the host's helper (see `set_detour`).
pub fn detour(target: usize, entry: &[u8], hook: usize, original: &AtomicUsize) -> Result<(), String> {
    detour_rip(target, entry, &[], hook, original)
}

/// Places an inline detour with optional RIP-relative displacement offsets inside `entry`.
pub fn detour_rip(
    target: usize,
    entry: &[u8],
    rip_rel: &[usize],
    hook: usize,
    original: &AtomicUsize,
) -> Result<(), String> {
    match DETOUR.get() {
        Some(d) => d(target, entry, rip_rel, hook, original),
        None => Err("no detour helper was given (bbc_mods::host::set_detour)".to_owned()),
    }
}

/// Reads a pointer-sized slot at `addr`.
///
/// # Safety
/// `addr` must be readable (inside the mapped executable).
pub(crate) unsafe fn read_slot(addr: usize) -> usize {
    unsafe { std::ptr::read_volatile(addr as *const usize) }
}

/// Writes a pointer-sized slot at `addr` (read-only pages are unprotected for the write).
///
/// # Safety
/// `addr` must be a pointer slot inside the mapped executable, written before other threads use it.
pub type WriteSlotFn = fn(addr: usize, value: usize) -> Result<(), String>;
pub type IsReadableFn = fn(addr: usize, len: usize) -> bool;
pub type ReadBytesFn = fn(addr: usize, out: &mut [u8]) -> bool;
pub type KeyDownFn = fn(vk: u8) -> bool;
pub type WindowFocusedFn = fn() -> bool;
pub type PadPollFn = fn(slot: u32) -> Option<PadSnapshot>;

#[derive(Clone, Copy, Debug, Default)]
pub struct PadSnapshot {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

#[cfg(not(windows))]
static WRITE_SLOT: OnceLock<WriteSlotFn> = OnceLock::new();
#[cfg(not(windows))]
static IS_READABLE: OnceLock<IsReadableFn> = OnceLock::new();
#[cfg(not(windows))]
static READ_BYTES: OnceLock<ReadBytesFn> = OnceLock::new();
#[cfg(not(windows))]
static KEY_DOWN: OnceLock<KeyDownFn> = OnceLock::new();
#[cfg(not(windows))]
static WINDOW_FOCUSED: OnceLock<WindowFocusedFn> = OnceLock::new();
#[cfg(not(windows))]
static PAD_POLL: OnceLock<PadPollFn> = OnceLock::new();
#[cfg(not(windows))]
static MODULE_DIR: OnceLock<std::path::PathBuf> = OnceLock::new();
#[cfg(not(windows))]
static DATA_DIR: OnceLock<std::path::PathBuf> = OnceLock::new();

#[cfg(not(windows))]
pub fn set_write_slot(f: WriteSlotFn) {
    let _ = WRITE_SLOT.set(f);
}

#[cfg(not(windows))]
pub fn set_is_readable(f: IsReadableFn) {
    let _ = IS_READABLE.set(f);
}

#[cfg(not(windows))]
pub fn set_read_bytes(f: ReadBytesFn) {
    let _ = READ_BYTES.set(f);
}

#[cfg(not(windows))]
pub fn set_key_down(f: KeyDownFn) {
    let _ = KEY_DOWN.set(f);
}

#[cfg(not(windows))]
pub fn set_window_focused(f: WindowFocusedFn) {
    let _ = WINDOW_FOCUSED.set(f);
}

#[cfg(not(windows))]
pub fn set_pad_poll(f: PadPollFn) {
    let _ = PAD_POLL.set(f);
}

#[cfg(not(windows))]
pub fn set_module_dir(dir: std::path::PathBuf) {
    let _ = MODULE_DIR.set(dir);
}

#[cfg(not(windows))]
pub fn set_data_dir(dir: std::path::PathBuf) {
    let _ = DATA_DIR.set(dir);
}

#[cfg(not(windows))]
pub fn module_dir() -> Option<std::path::PathBuf> {
    MODULE_DIR.get().cloned()
}

#[cfg(not(windows))]
pub fn data_dir() -> Option<std::path::PathBuf> {
    DATA_DIR.get().cloned()
}

#[cfg(not(windows))]
pub fn is_readable(addr: usize, len: usize) -> bool {
    if addr < 0x1_0000 || addr >= 0x0000_7FFF_FFFF_0000 || addr.checked_add(len).is_none() {
        return false;
    }
    match IS_READABLE.get() {
        Some(f) => f(addr, len),
        None => true,
    }
}

#[cfg(not(windows))]
pub fn read_bytes(addr: usize, out: &mut [u8]) -> bool {
    if out.is_empty() {
        return true;
    }
    if addr < 0x1_0000 || addr >= 0x0000_7FFF_FFFF_0000 || addr.checked_add(out.len()).is_none() {
        return false;
    }
    match READ_BYTES.get() {
        Some(f) => f(addr, out),
        None => false,
    }
}

#[cfg(not(windows))]
pub fn key_down(vk: u8) -> bool {
    match KEY_DOWN.get() {
        Some(f) => f(vk),
        None => false,
    }
}

#[cfg(not(windows))]
pub fn window_focused() -> bool {
    match WINDOW_FOCUSED.get() {
        Some(f) => f(),
        None => true,
    }
}

#[cfg(not(windows))]
pub fn pad_poll(slot: u32) -> Option<PadSnapshot> {
    PAD_POLL.get().and_then(|f| f(slot))
}

pub unsafe fn write_slot(addr: usize, value: usize) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Memory::{PAGE_PROTECTION_FLAGS, PAGE_READWRITE, VirtualProtect};
        let mut old: PAGE_PROTECTION_FLAGS = 0;
        let size = std::mem::size_of::<usize>();
        if unsafe { VirtualProtect(addr as *const _, size, PAGE_READWRITE, &mut old) } == 0 {
            return Err(format!("VirtualProtect failed at {addr:#x}"));
        }
        unsafe { std::ptr::write_volatile(addr as *mut usize, value) };
        let mut ignored: PAGE_PROTECTION_FLAGS = 0;
        unsafe { VirtualProtect(addr as *const _, size, old, &mut ignored) };
        Ok(())
    }
    #[cfg(not(windows))]
    {
        match WRITE_SLOT.get() {
            Some(f) => f(addr, value),
            None => Err("no write_slot helper was given (bbc_mods::host::set_write_slot)".to_owned()),
        }
    }
}
