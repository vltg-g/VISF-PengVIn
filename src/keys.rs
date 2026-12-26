//! Keyboard notation shared by host hotkeys, conflict detection and the private menu INI.
use pengvin_mod::{
    Host, LogLevel,
    actions::KeyChord,
    input::{MOD_ALT, MOD_CTRL, MOD_SHIFT, VK_ESCAPE, VK_F4},
};
use std::{fs, io, path::Path};

const MENU_INI: &str = "visf-menu.ini";
pub const DEFAULT: KeyChord = KeyChord::new(VK_F4, MOD_SHIFT);

// Supplement intimacy's VK names with PengVIn and Kerosene spellings.
fn vk(name: &str) -> Option<u8> {
    let name = name.trim();
    match name {
        "scroll lock" | "scrolllock" => Some(0x91),
        "pause" => Some(0x13),
        "capslock" | "caps" => Some(0x14),
        "page up" => Some(0x21),
        "page down" => Some(0x22),
        "return" => Some(0x0d),
        "num 9" => Some(0x69),
        "num *" => Some(0x6a),
        "num -" => Some(0x6d),
        "num ." => Some(0x6e),
        "num /" => Some(0x6f),
        "equals" => Some(0xbb),
        "grave" => Some(0xc0),
        _ => {
            let code = name
                .strip_prefix("vk_0x")
                .or_else(|| name.strip_prefix("0x"));
            if let Some(hex) = code {
                return u8::from_str_radix(hex, 16).ok();
            }
            u8::try_from(intimacy::name_to_vk(name)?).ok()
        }
    }
}

pub fn parse_chord(text: &str) -> Option<KeyChord> {
    let text = text.trim().to_ascii_lowercase();
    if matches!(text.as_str(), "" | "none" | "unbound" | "-1") {
        return Some(KeyChord::UNBOUND);
    }
    // Kerosene spells the keypad plus key "Num +", including in chords.
    let text = text.replace("num +", "numpadadd");
    let mut modifiers = 0;
    let mut key = None;
    for part in text.split('+').map(str::trim) {
        let bit = match part {
            "ctrl" | "control" => MOD_CTRL,
            "shift" => MOD_SHIFT,
            "alt" => MOD_ALT,
            _ if key.is_none() => {
                key = Some(vk(part)?);
                continue;
            }
            _ => return None,
        };
        if modifiers & bit != 0 {
            return None;
        }
        modifiers |= bit;
    }
    Some(KeyChord::new(key?, modifiers))
}

pub fn label(chord: KeyChord) -> String {
    let mut text = String::new();
    for (bit, prefix) in [
        (MOD_CTRL, "Ctrl+"),
        (MOD_SHIFT, "Shift+"),
        (MOD_ALT, "Alt+"),
    ] {
        if chord.modifiers & bit != 0 {
            text.push_str(prefix);
        }
    }
    match chord.vk {
        0x91 => text.push_str("Scroll Lock"),
        0x13 => text.push_str("Pause"),
        0x14 => text.push_str("CapsLock"),
        _ => text.push_str(&intimacy::vk_to_name(chord.vk.into())),
    }
    text
}

pub fn bindable(vk: u8) -> bool {
    !matches!(vk, 0..=7 | 0x10..=0x12 | VK_ESCAPE | 0x5b..=0x5c | 0xa0..=0xa5 | 0xff)
}

fn menu_key(value: &str) -> Option<KeyChord> {
    parse_chord(value).filter(|key| bindable(key.vk))
}

fn from_ini(text: &str) -> Option<KeyChord> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .rev()
        .find_map(|line| {
            let (name, value) = line.split_once('=')?;
            name.trim()
                .eq_ignore_ascii_case("menu_key")
                .then(|| menu_key(value))
                .flatten()
        })
}

fn legacy_key(text: &str) -> Option<KeyChord> {
    let doc = toml_edit::Document::parse(text).ok()?;
    menu_key(
        doc.get("actions")?
            .get("visf-pengvin:toggle_menu")?
            .get("key")?
            .as_str()?,
    )
}

pub fn load(host: Host) -> KeyChord {
    let dir = Path::new(host.data_dir());
    if !dir.is_absolute() {
        return DEFAULT;
    }
    match fs::read_to_string(dir.join(MENU_INI)) {
        Ok(text) => from_ini(&text).unwrap_or(DEFAULT),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            // Only import once. PengVIn owns hotkeys.toml and lists registered actions only.
            let key = crate::pengvin_dir(&host)
                .and_then(|root| fs::read_to_string(root.join("hotkeys.toml")).ok())
                .and_then(|text| legacy_key(&text))
                .unwrap_or(DEFAULT);
            save(host, key);
            key
        }
        Err(e) => {
            host.log(
                LogLevel::Warn,
                &format!("VISF: could not read {MENU_INI}: {e}"),
            );
            DEFAULT
        }
    }
}

pub fn save(host: Host, key: KeyChord) {
    let dir = Path::new(host.data_dir());
    if !dir.is_absolute() {
        host.log(
            LogLevel::Warn,
            "VISF: menu key is session-only (missing data directory)",
        );
        return;
    }
    let path = dir.join(MENU_INI);
    let tmp = path.with_extension("ini.tmp");
    if let Err(e) =
        fs::write(&tmp, format!("menu_key={}\n", label(key))).and_then(|()| fs::rename(&tmp, path))
    {
        host.log(
            LogLevel::Warn,
            &format!("VISF: could not save {MENU_INI}: {e}"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_menu_chord_round_trips_and_existing_ini_wins() {
        assert_eq!(DEFAULT, KeyChord::new(VK_F4, MOD_SHIFT));
        assert_eq!(label(DEFAULT), "Shift+F4");
        assert_eq!(parse_chord("Shift+F4"), Some(DEFAULT));
        assert_eq!(
            from_ini(&format!("menu_key={}\n", label(DEFAULT))),
            Some(DEFAULT)
        );
        assert_eq!(
            from_ini("menu_key=F4\n").unwrap_or(DEFAULT),
            KeyChord::key(VK_F4)
        );
        assert_eq!(from_ini("").unwrap_or(DEFAULT), DEFAULT);
    }

    #[test]
    fn migrate_only_usable_keyboard_chords() {
        for (value, expected) in [
            ("Ctrl+VK_0x91", Some(KeyChord::new(0x91, MOD_CTRL))),
            ("Pause", Some(KeyChord::key(0x13))),
            ("Unbound", None),
            ("Esc", None),
            ("Ctrl", None),
            ("0xA0", None),
            ("LMB", None),
        ] {
            let legacy =
                format!("[actions.\"visf-pengvin:toggle_menu\"]\nkey = '{value}'\npad = 'A'");
            assert_eq!(legacy_key(&legacy), expected);
            assert_eq!(
                from_ini(&format!("\u{feff}menu_key = {value}\r\n")),
                expected
            );
        }
    }

    #[test]
    fn captured_keys_round_trip_in_ini() {
        for vk in (0..=255).filter(|&vk| bindable(vk)) {
            let key = KeyChord::new(vk, MOD_CTRL | MOD_SHIFT | MOD_ALT);
            assert_eq!(from_ini(&format!("menu_key={}", label(key))), Some(key));
        }
    }
}
