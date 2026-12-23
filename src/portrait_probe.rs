// Decoded phone art for Strangers, Pester and Fappages, plus the opt-in diagnostic.
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use intimacy::StrangersPortraitProbe as PortraitRange;
use pengvin_mod::events::{COMPRESSION_ZLIB, FileWatcher, PATH_DSTORAGE, ReadInfo};
use pengvin_mod::{Host, LogLevel};

const LEN: usize = 512 * 1024 / 2;
// BC1: all indices select RGB565 endpoint 0 (bright magenta).
const BLOCK: [u8; 8] = [0x1F, 0xF8, 0, 0, 0, 0, 0, 0];
const MARKER: &str = "strangers-portrait-test";
static RANGE: OnceLock<PortraitRange> = OnceLock::new();
static REPORTED: AtomicBool = AtomicBool::new(false);
static ART: OnceLock<intimacy::StrangersArt> = OnceLock::new();
static NORMAL_REPORTED: AtomicBool = AtomicBool::new(false);
static PESTER: OnceLock<intimacy::PesterArt> = OnceLock::new();
static ICON_REPORTED: AtomicBool = AtomicBool::new(false);
static PROFILE_REPORTED: AtomicBool = AtomicBool::new(false);
// PengVIn ReadInfo: BCPack flag plus BC1 mode in bits 8 and up.
const BCPACK_BC1: u32 = pengvin_mod::events::COMPRESSION_BCPACK | (1 << 8);

fn normal_read(read: &ReadInfo, out_len: usize, filled: usize) -> bool {
    read.path_kind == PATH_DSTORAGE
        && (read.compression == COMPRESSION_ZLIB
            || (read.compression == BCPACK_BC1 && out_len == LEN))
        && (out_len == LEN || out_len == 128 * 128)
        && filled == out_len
        && read.destination_size == out_len as u64
}

unsafe extern "C" fn normal_open(_: usize, path: *const u8, path_len: usize, len: u64) -> u64 {
    if path.is_null()
        || path_len == 0
        || path_len > 4096
        || !(ART.get().is_some_and(|art| art.archive_len == len)
            || PESTER.get().is_some_and(|art| art.archive_len == len))
    {
        return 0;
    }
    let path = unsafe { std::slice::from_raw_parts(path, path_len) };
    u64::from(std::str::from_utf8(path).is_ok_and(intimacy::is_strangers_ui_archive))
}

unsafe extern "C" fn normal_after_read(
    _: usize,
    token: u64,
    read: *const ReadInfo,
    out: *mut u8,
    out_len: usize,
    filled: usize,
    _: u64,
) -> i64 {
    let served = filled as i64;
    if token != 1 || read.is_null() || out.is_null() {
        return served;
    }
    let read = unsafe { &*read };
    if !normal_read(read, out_len, filled) {
        return served;
    }
    let out = unsafe { std::slice::from_raw_parts_mut(out, out_len) };
    if PESTER.get().is_some_and(|art| {
        art.replace(
            read.offset,
            read.source_size,
            read.compression == BCPACK_BC1,
            out,
        )
    }) {
        let (seen, kind) = if out_len == LEN {
            (&PROFILE_REPORTED, "portrait")
        } else {
            (&ICON_REPORTED, "icon")
        };
        if !seen.swap(true, Ordering::Relaxed) {
            tracing::info!(
                "intimacy/phone: supplied first Pester/Fappages {kind} at {:#x}",
                read.offset
            );
        }
    } else if read.compression == COMPRESSION_ZLIB
        && intimacy::strangers_enabled()
        && ART
            .get()
            .is_some_and(|art| art.replace(read.offset, read.source_size, out))
        && !NORMAL_REPORTED.swap(true, Ordering::Relaxed)
    {
        tracing::info!("intimacy/strangers: first PengVIn phone texture supplied");
    }
    served
}

fn load_art(title: &Path) -> Result<(), String> {
    let strangers = intimacy::StrangersArt::open(title);
    let pester = intimacy::PesterArt::open(title);
    if let (Ok(s), Ok(p)) = (&strangers, &pester)
        && s.archive_len != p.archive_len
    {
        return Err("UI archive changed while indexing".into());
    }
    match strangers {
        Ok(art) => ART
            .set(art)
            .map_err(|_| "Strangers art already initialized")?,
        Err(e) => tracing::warn!("intimacy/strangers: art unavailable: {e}"),
    }
    match pester {
        Ok(art) => PESTER
            .set(art)
            .map_err(|_| "Pester art already initialized")?,
        Err(e) => tracing::warn!("intimacy/phone: Pester/Fappages art unavailable: {e}"),
    }
    if ART.get().is_none() && PESTER.get().is_none() {
        return Err("no compatible phone art".into());
    }
    Ok(())
}

pub fn start_normal(host: Host) -> Option<u64> {
    let result: Result<u64, String> = (|| {
        let title = intimacy::find_phone_game_dir(Some(Path::new(host.title_dir())))?;
        load_art(&title)?;
        host.world()
            .watch_files(
                &FileWatcher {
                    on_open: Some(normal_open),
                    after_read: Some(normal_after_read),
                    ..FileWatcher::default()
                },
                0,
            )
            .ok_or_else(|| "PengVIn refused the phone art watcher".into())
    })();
    match result {
        Ok(handle) => {
            intimacy::set_strangers_art_ready(ART.get().is_some());
            if PESTER.get().is_some() {
                host.log(
                    LogLevel::Info,
                    "VISF phone art ready: 50 Pester portraits + 2 Pester/Fappages icons",
                );
            }
            Some(handle)
        }
        Err(reason) => {
            host.log(
                LogLevel::Warn,
                &format!("VISF phone art unavailable: {reason}"),
            );
            None
        }
    }
}

fn matches_read(range: &PortraitRange, read: &ReadInfo) -> bool {
    read.path_kind == PATH_DSTORAGE
        && read.compression == COMPRESSION_ZLIB
        && read.offset == range.offset
        && read.destination_size == LEN as u64
        && (read.source_size == u64::from(range.packed)
            || read.source_size == u64::from(range.padded))
}

fn rewrite(range: &PortraitRange, read: &ReadInfo, out: &mut [u8], filled: usize) -> bool {
    if filled != LEN || out.len() != LEN || !matches_read(range, read) {
        return false;
    }
    for block in out.chunks_exact_mut(BLOCK.len()) {
        block.copy_from_slice(&BLOCK);
    }
    true
}

fn matches_archive(range: &PortraitRange, path: &[u8], len: u64) -> bool {
    len == range.archive_len
        && std::str::from_utf8(path).is_ok_and(intimacy::is_strangers_ui_archive)
}

unsafe extern "C" fn on_open(_: usize, path: *const u8, path_len: usize, len: u64) -> u64 {
    let Some(range) = RANGE.get() else { return 0 };
    if path.is_null() || path_len == 0 || path_len > 4096 || len != range.archive_len {
        return 0;
    }
    // The host lends the path bytes for this callback.
    u64::from(matches_archive(
        range,
        unsafe { std::slice::from_raw_parts(path, path_len) },
        len,
    ))
}

unsafe extern "C" fn after_read(
    _: usize,
    token: u64,
    read: *const ReadInfo,
    out: *mut u8,
    out_len: usize,
    filled: usize,
    _: u64,
) -> i64 {
    let served = filled as i64;
    let Some(range) = RANGE.get() else {
        return served;
    };
    if token != 1 || read.is_null() || out.is_null() || out_len != LEN || filled != LEN {
        return served;
    }
    // The host lends ReadInfo and the writable, already decoded bytes for this callback.
    let read = unsafe { &*read };
    let out = unsafe { std::slice::from_raw_parts_mut(out, out_len) };
    if rewrite(range, read, out, filled) && !REPORTED.swap(true, Ordering::Relaxed) {
        tracing::info!(
            "strangers portrait test: magenta BC1 card supplied to DirectStorage (offset={:#x})",
            range.offset
        );
    }
    served
}

pub fn start(host: Host) -> Option<u64> {
    let data_dir = host.data_dir();
    if !Path::new(data_dir).is_absolute() || !Path::new(data_dir).join(MARKER).is_file() {
        return None;
    }
    let result = (|| {
        let title = intimacy::find_phone_game_dir(Some(Path::new(host.title_dir())))?;
        let range = intimacy::find_strangers_portrait_probe(&title)?;
        RANGE
            .set(range)
            .map_err(|_| "probe was already initialized".to_owned())?;
        host.world()
            .watch_files(
                &FileWatcher {
                    on_open: Some(on_open),
                    after_read: Some(after_read),
                    ..FileWatcher::default()
                },
                0,
            )
            .ok_or_else(|| "PengVIn refused the file watcher".to_owned())
    })();
    match result {
        Ok(handle) => {
            intimacy::set_strangers_portrait_probe(true);
            host.log(
                LogLevel::Info,
                "strangers portrait test: ready; open Strangers on Jason's phone",
            );
            Some(handle)
        }
        Err(reason) => {
            host.log(
                LogLevel::Warn,
                &format!("strangers portrait test: not enabled: {reason}"),
            );
            None
        }
    }
}

pub fn stop(host: Host, handle: u64) {
    intimacy::set_strangers_portrait_probe(false);
    host.world().unwatch_files(handle);
}

#[cfg(test)]
mod tests {
    use super::*;
    use pengvin_mod::events::PATH_READFILE;

    #[test]
    fn paints_only_the_exact_decoded_portrait_read() {
        let range = PortraitRange {
            archive_len: 65536,
            offset: 4096,
            packed: 12345,
            padded: 12544,
        };
        let read = ReadInfo {
            size: std::mem::size_of::<ReadInfo>() as u32,
            path_kind: PATH_DSTORAGE,
            compression: COMPRESSION_ZLIB,
            offset: range.offset,
            source_size: u64::from(range.packed),
            destination_size: LEN as u64,
            destination: 0,
            name: std::ptr::null(),
            name_len: 0,
        };
        let mut out = vec![0xAA; LEN];
        for invalid in [
            ReadInfo {
                path_kind: PATH_READFILE,
                ..read
            },
            ReadInfo {
                compression: 0,
                ..read
            },
            ReadInfo {
                offset: read.offset + 1,
                ..read
            },
            ReadInfo {
                source_size: read.source_size - 1,
                ..read
            },
            ReadInfo {
                destination_size: read.destination_size - 1,
                ..read
            },
        ] {
            assert!(!rewrite(&range, &invalid, &mut out, LEN));
        }
        assert!(!rewrite(&range, &read, &mut out, LEN - 1));
        assert!(out.iter().all(|&b| b == 0xAA));
        for source_size in [u64::from(range.packed), u64::from(range.padded)] {
            assert!(rewrite(
                &range,
                &ReadInfo {
                    source_size,
                    ..read
                },
                &mut out,
                LEN
            ));
            assert!(
                out.chunks_exact(8)
                    .all(|b| b == [0x1F, 0xF8, 0, 0, 0, 0, 0, 0])
            );
            out.fill(0xAA);
        }
    }

    #[test]
    #[ignore = "VISF_TEST_GAME: stock Xbox 1.0.2.1 archive, read-only"]
    fn stock_valeria_and_icons_without_strangers() {
        let title = std::env::var_os("VISF_TEST_GAME").unwrap();
        load_art(Path::new(&title)).unwrap();
        let path = b"data/ttdb/ui/ttdb_ui.ttpf";
        let len = Path::new(&title)
            .join(std::str::from_utf8(path).unwrap())
            .metadata()
            .unwrap()
            .len();
        let token = unsafe { normal_open(0, path.as_ptr(), path.len(), len) };
        assert_ne!(token, 0);
        assert!(!intimacy::strangers_enabled());
        // Independent stock archive offsets, not runtime lookup keys. BC1 uses BCPack mode 1.
        for (offset, packed, padded, codec, size, prefix) in [
            (
                0x2a804000,
                174572,
                174592,
                0x102,
                LEN,
                [0x7e, 0xe7, 0x5e, 0xdf],
            ),
            (
                0x11df4000,
                11620,
                12288,
                COMPRESSION_ZLIB,
                16384,
                [0x40, 0, 0, 0],
            ),
            (
                0x03f5c000,
                6759,
                6912,
                COMPRESSION_ZLIB,
                16384,
                [0x40, 0, 0, 0],
            ),
        ] {
            let read = ReadInfo {
                size: std::mem::size_of::<ReadInfo>() as u32,
                path_kind: PATH_DSTORAGE,
                compression: codec,
                offset,
                source_size: packed,
                destination_size: size as u64,
                destination: 0,
                name: std::ptr::null(),
                name_len: 0,
            };
            let check = |r: ReadInfo, filled: usize, replace: bool| {
                let mut out = vec![0xa5; size];
                assert_eq!(
                    unsafe { normal_after_read(0, token, &r, out.as_mut_ptr(), size, filled, 0) },
                    filled as i64
                );
                if replace {
                    assert_eq!(out[..4], prefix);
                } else {
                    assert!(out.iter().all(|&b| b == 0xa5));
                }
            };
            check(
                ReadInfo {
                    offset: offset + 1,
                    ..read
                },
                size,
                false,
            );
            check(
                ReadInfo {
                    source_size: packed - 1,
                    ..read
                },
                size,
                false,
            );
            check(
                ReadInfo {
                    compression: codec ^ 0x103,
                    ..read
                },
                size,
                false,
            );
            check(
                ReadInfo {
                    path_kind: PATH_READFILE,
                    ..read
                },
                size,
                false,
            );
            check(ReadInfo { ..read }, size - 1, false);
            check(
                ReadInfo {
                    source_size: padded,
                    ..read
                },
                size,
                true,
            );
            check(read, size, true);
        }
    }

    #[test]
    fn normal_read_requires_exact_shape() {
        let mut read = ReadInfo {
            size: std::mem::size_of::<ReadInfo>() as u32,
            path_kind: PATH_DSTORAGE,
            compression: COMPRESSION_ZLIB,
            offset: 4096,
            source_size: 12544,
            destination_size: 16384,
            destination: 0,
            name: std::ptr::null(),
            name_len: 0,
        };
        assert!(normal_read(&read, 16384, 16384));
        assert!(!normal_read(&read, 16384, 16383));
        read.compression = 0;
        assert!(!normal_read(&read, 16384, 16384));
    }

    #[test]
    fn claims_only_the_indexed_ui_archive() {
        let range = PortraitRange {
            archive_len: 65536,
            offset: 4096,
            packed: 12345,
            padded: 12544,
        };
        assert!(matches_archive(
            &range,
            br"G:\.\DATA\TTDB\UI\TTDB_UI.TTPF",
            range.archive_len
        ));
        assert!(!matches_archive(
            &range,
            br"T:\data\ttdb\ui\ttdb_ui.ttpf",
            range.archive_len
        ));
        assert!(!matches_archive(
            &range,
            br"G:\data\ttdb\ui\ttdb_ui.ttpf.bbc-orig",
            range.archive_len
        ));
        assert!(!matches_archive(
            &range,
            br"G:\data\ttdb\ui\ttdb_ui.ttpf",
            range.archive_len - 1
        ));
        assert!(!matches_archive(&range, &[0xFF], range.archive_len));
    }

    #[test]
    #[ignore = "requires VISF_TEST_GAME pointing at an installed title; read-only"]
    fn installed_archive_is_indexed_and_its_read_is_rewritten() {
        let title = std::env::var_os("VISF_TEST_GAME").expect("set VISF_TEST_GAME");
        let range = intimacy::find_strangers_portrait_probe(Path::new(&title))
            .expect("index installed archive");
        eprintln!(
            "archive={} offset={:#x} packed={} padded={}",
            range.archive_len, range.offset, range.packed, range.padded
        );
        let request = ReadInfo {
            size: std::mem::size_of::<ReadInfo>() as u32,
            path_kind: PATH_DSTORAGE,
            compression: COMPRESSION_ZLIB,
            offset: range.offset,
            source_size: u64::from(range.packed),
            destination_size: LEN as u64,
            destination: 0,
            name: std::ptr::null(),
            name_len: 0,
        };
        RANGE
            .set(range)
            .ok()
            .expect("only this test uses the callback state");
        let mut output = vec![0xAA; LEN];
        let ui = b"G:/data/ttdb/ui/ttdb_ui.ttpf";
        let token = unsafe { on_open(0, ui.as_ptr(), ui.len(), RANGE.get().unwrap().archive_len) };
        assert_ne!(token, 0);
        let served = unsafe { after_read(0, token, &request, output.as_mut_ptr(), LEN, LEN, 0) };
        assert_eq!(served, LEN as i64);
        assert!(output.chunks_exact(8).all(|block| block == BLOCK));
    }
}
