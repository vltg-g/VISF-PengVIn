//! Reuse the original PUIP pack without repacking the title's UI archive.
//! All allocation and decoding happens before the streaming callback is registered.
use super::{Chunk, ICON, ICON_BYTES, PHOTO_BYTES, SLOT_TEX, index_slots};
use crate::{
    fappages::TEX_APP_ICON_FAPPAGES,
    pester::{PESTER_PROFILES, PROFILE_COUNT, TEX_APP_ICON_DATING},
};
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;
use std::{collections::HashMap, path::Path};

const PACK: &[u8] = include_bytes!("../../../tools/pester-ui-patcher/assets/pester_ui_pack.bin");
const SLOTS: usize = PROFILE_COUNT + 2;

struct Image {
    hash: u64,
    bytes: Box<[u8]>,
}

fn unpack(mut pack: &[u8]) -> Option<Vec<Image>> {
    let (header, rest) = pack.split_first_chunk::<12>()?;
    pack = rest;
    if &header[..8] != b"PUIP\x01\0\0\0"
        || u32::from_le_bytes(header[8..].try_into().ok()?) as usize != SLOTS
    {
        return None;
    }
    let mut images = Vec::with_capacity(SLOTS);
    for _ in 0..SLOTS {
        let (entry, payloads) = pack.split_first_chunk::<24>()?;
        let hash = u64::from_le_bytes(entry[..8].try_into().ok()?);
        let format = u32::from_le_bytes(entry[8..12].try_into().ok()?);
        let size = u32::from_le_bytes(entry[12..16].try_into().ok()?) as usize;
        let pad = u32::from_le_bytes(entry[16..20].try_into().ok()?) as usize;
        let len = u32::from_le_bytes(entry[20..24].try_into().ok()?) as usize;
        let icon = matches!(hash, TEX_APP_ICON_DATING | TEX_APP_ICON_FAPPAGES);
        let expected = if icon {
            (0x01200310, ICON_BYTES)
        } else {
            (0x00200239, PHOTO_BYTES)
        };
        if (format, size) != expected
            || len & 255 != 0
            || pad >= len
            || pad > 4095
            || hash == ICON
            || SLOT_TEX.contains(&hash)
            || images.iter().any(|p: &Image| p.hash == hash)
        {
            return None;
        }
        let (payload, rest) = payloads.split_at_checked(len)?;
        let bytes = decompress_to_vec_zlib_with_limit(&payload[..len - pad], size).ok()?;
        if bytes.len() != size {
            return None;
        }
        images.push(Image {
            hash,
            bytes: bytes.into_boxed_slice(),
        });
        pack = rest;
    }
    let complete = PESTER_PROFILES
        .iter()
        .map(|p| p.portrait_tex_id)
        .chain([TEX_APP_ICON_DATING, TEX_APP_ICON_FAPPAGES])
        .all(|id| images.iter().any(|image| image.hash == id));
    (pack.is_empty() && complete).then_some(images)
}

pub struct PesterArt {
    pub archive_len: u64,
    table: [Chunk; SLOTS],
    images: Vec<Image>,
}

impl PesterArt {
    pub fn open(title: &Path) -> Result<Self, String> {
        if !title.is_absolute() {
            return Err("missing absolute title directory".into());
        }
        let path = title.join("data/ttdb/ui/ttdb_ui.ttpf");
        let archive_len = path.metadata().map_err(|e| e.to_string())?.len();
        let images = unpack(PACK).ok_or("invalid Pester/Fappages PUIP pack")?;
        let slots: HashMap<_, _> = images
            .iter()
            .enumerate()
            .map(|(i, image)| (image.hash, (i, image.bytes.len() == ICON_BYTES)))
            .collect();
        let table: [Chunk; SLOTS] = index_slots(&path, |k| slots.get(&k).copied())
            .ok_or("unsupported Pester/Fappages UI layout")?;
        if table
            .iter()
            .any(|c| c.codec == 1 && images[c.slot].bytes.len() != PHOTO_BYTES)
        {
            return Err("unexpected UI icon compression".into());
        }
        Ok(Self {
            archive_len,
            table,
            images,
        })
    }

    /// Some stock portraits arrive decoded from BCPack rather than zlib.
    /// Both paths supply the same BC1 bytes to the phone and match screens.
    pub fn replace(&self, offset: u64, source_size: u64, bcpack_bc1: bool, out: &mut [u8]) -> bool {
        let Ok(i) = self.table.binary_search_by_key(&offset, |c| c.start) else {
            return false;
        };
        let c = self.table[i];
        let image = &self.images[c.slot];
        if (c.codec == 1) != bcpack_bc1
            || out.len() != image.bytes.len()
            || (source_size != u64::from(c.packed) && source_size != u64::from(c.padded))
        {
            return false;
        }
        out.copy_from_slice(&image.bytes);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_pack_matches_all_profile_and_icon_ids() {
        let images = unpack(PACK).unwrap();
        assert_eq!(
            images
                .iter()
                .filter(|i| i.bytes.len() == PHOTO_BYTES)
                .count(),
            50
        );
        assert_eq!(
            images
                .iter()
                .filter(|i| i.bytes.len() == ICON_BYTES)
                .count(),
            2
        );
        assert!(unpack(&PACK[..23]).is_none());
    }

    #[test]
    #[ignore = "VISF_TEST_GAME archive required; read-only"]
    fn all_pester_and_fappages_reads() {
        let title = std::env::var_os("VISF_TEST_GAME").unwrap();
        let art = PesterArt::open(Path::new(&title)).unwrap();
        let strangers = super::super::StrangersArt::open(Path::new(&title)).unwrap();
        for c in art.table {
            assert!(strangers.table.iter().all(|other| other.start != c.start));
            let expected = &art.images[c.slot].bytes;
            for size in [c.packed, c.padded].map(u64::from) {
                let mut out = vec![0xa5; expected.len()];
                let bc = c.codec == 1;
                assert!(!art.replace(c.start, size, !bc, &mut out));
                assert!(!art.replace(c.start + 1, size, bc, &mut out));
                assert!(!art.replace(c.start, 0, bc, &mut out));
                assert!(!art.replace(c.start, size, bc, &mut out[1..]));
                assert!(out.iter().all(|&b| b == 0xa5));
                assert!(art.replace(c.start, size, bc, &mut out));
                assert!(out == expected.as_ref());
            }
        }
    }
}
