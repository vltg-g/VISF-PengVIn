//! Keyboard conflicts only. PengVIn stores gamepad bindings separately.
use pengvin_mod::Host;
use pengvin_mod::actions::KeyChord;
use pengvin_mod::input::{
    MOD_ALT, MOD_CTRL, MOD_SHIFT, VK_CONTROL, VK_F4, VK_F6, VK_F7, VK_F8, VK_F9, VK_MENU, VK_SHIFT,
};

const KEROSENE_KEYS: [(&str, u8); 5] = [
    ("menu_key", VK_F4),
    ("clean_key", VK_F6),
    ("ghost_key", VK_F7),
    ("noclip_key", VK_F8),
    ("first_person_key", VK_F9),
];

// Supplement intimacy's VK names with PengVIn and Kerosene spellings.
fn vk(name: &str) -> Option<u8> {
    let name = name.trim().to_ascii_lowercase();
    match name.as_str() {
        "scroll lock" | "scrolllock" => Some(0x91),
        "pause" => Some(0x13),
        "capslock" | "caps" => Some(0x14),
        "page up" => Some(0x21),
        "page down" => Some(0x22),
        "return" => Some(0x0d),
        "num 9" => Some(0x69),
        "num *" => Some(0x6a),
        "num +" => Some(0x6b),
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
            u8::try_from(intimacy::name_to_vk(&name)?).ok()
        }
    }
}

fn parse_chord(text: &str) -> Option<KeyChord> {
    let text = text.trim().to_ascii_lowercase();
    if matches!(text.as_str(), "" | "none" | "unbound" | "-1") {
        return Some(KeyChord::UNBOUND);
    }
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

fn kerosene_keys(ini: &str) -> [KeyChord; 5] {
    let mut keys = KEROSENE_KEYS.map(|(_, default)| KeyChord::key(default));
    for line in ini.trim_start_matches('\u{feff}').lines() {
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let Some(i) = KEROSENE_KEYS
            .iter()
            .position(|(key, _)| name.trim() == *key)
        else {
            continue;
        };
        let value = value.trim();
        keys[i] = if value == "-1" || value.eq_ignore_ascii_case("none") {
            KeyChord::UNBOUND
        } else if value.eq_ignore_ascii_case("auto") {
            KeyChord::key(KEROSENE_KEYS[i].1)
        } else {
            KeyChord::key(vk(value).unwrap_or(0))
        };
    }
    keys
}

fn label(chord: KeyChord) -> String {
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
    if chord.vk == 0x91 {
        text.push_str("Scroll Lock");
    } else {
        text.push_str(&intimacy::vk_to_name(chord.vk.into()));
    }
    text
}

fn shortcuts() -> Vec<KeyChord> {
    intimacy::shortcut_keys()
        .into_iter()
        .flat_map(|pair| [pair.0, pair.1])
        .filter_map(|chord| {
            let modifiers = match u8::try_from(chord.modifier).ok()? {
                0 => 0,
                VK_CONTROL => MOD_CTRL,
                VK_SHIFT => MOD_SHIFT,
                VK_MENU => MOD_ALT,
                _ => return None,
            };
            Some(KeyChord::new(u8::try_from(chord.key).ok()?, modifiers))
        })
        .collect()
}

pub fn warning(
    host: Host,
    live_menu: Option<KeyChord>,
    language: crate::Language,
) -> Option<String> {
    let root = crate::pengvin_dir(&host)?;
    let conflicts = detect(
        |path| std::fs::read_to_string(root.join(path)).ok(),
        live_menu,
        &shortcuts(),
    )?;
    let prefix = match language {
        crate::Language::Polish => "Konflikty klawiszy",
        _ => "Key conflicts",
    };
    Some(format!("{prefix}: {conflicts}"))
}

fn detect(
    read: impl Fn(&str) -> Option<String>,
    live_menu: Option<KeyChord>,
    shortcuts: &[KeyChord],
) -> Option<String> {
    let state = toml_edit::Document::parse(read("state.toml")?).ok()?;
    let enabled = state.get("enabled")?.as_table_like()?;
    // A non-boolean entry invalidates PengVIn's entire map of enabled mods.
    if enabled.iter().any(|(_, value)| !value.is_bool()) {
        return None;
    }
    let active = |id: &str| enabled.get(id).and_then(|v| v.as_bool()) == Some(true);
    if !active("vicehook") && !active("kerosene") {
        return None;
    }

    let hotkeys = read("hotkeys.toml").and_then(|text| toml_edit::Document::parse(text).ok());
    let saved_menu = |id: &str| {
        hotkeys
            .as_ref()
            .and_then(|doc| doc.get("actions")?.get(id)?.get("key")?.as_str())
            .and_then(parse_chord)
            .unwrap_or(KeyChord::key(VK_F4))
    };
    // A live binding (including Unbound) takes precedence over the saved override.
    let menu = live_menu.unwrap_or_else(|| saved_menu("visf-pengvin:toggle_menu"));
    let overlaps = |key: KeyChord| key.is_bound() && (key == menu || shortcuts.contains(&key));
    let mut conflicts = Vec::new();
    if active("vicehook") {
        let key = saved_menu("vicehook:toggle_menu");
        if overlaps(key) {
            conflicts.push(format!("ViceHook ({})", label(key)));
        }
    }
    if active("kerosene") {
        let ini = read("data/Kerosene/settings.ini").unwrap_or_default();
        let mut keys = Vec::new();
        for key in kerosene_keys(&ini) {
            if overlaps(key) && !keys.contains(&key) {
                keys.push(key);
            }
        }
        if !keys.is_empty() {
            let labels: Vec<_> = keys.into_iter().map(label).collect();
            conflicts.push(format!("Kerosene ({})", labels.join(", ")));
        }
    }
    (!conflicts.is_empty()).then(|| conflicts.join(" | "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pengvin_mod::input::{VK_F5, VK_F11};

    const BOTH: &str = "[enabled]\nvicehook = true\nkerosene = true";
    const VICE: &str = "[enabled]\nvicehook = true\nkerosene = false";
    const KERO: &str = "[enabled]\nvicehook = false\nkerosene = true";
    const REBOUND: &str = "\u{feff}menu_key = Scroll Lock\r\nclean_key=none\nghost_key=-1\nnoclip_key=NONE\nfirst_person_key=-1";

    fn files<'a>(
        state: &'a str,
        hotkeys: &'a str,
        ini: &'a str,
    ) -> impl Fn(&str) -> Option<String> + 'a {
        move |path| match path {
            "state.toml" => Some(state.into()),
            "hotkeys.toml" => Some(hotkeys.into()),
            "data/Kerosene/settings.ini" => Some(ini.into()),
            _ => panic!("unexpected path {path}"),
        }
    }

    #[test]
    fn disabled_missing_or_invalid_state_is_silent() {
        assert_eq!(detect(|_| None, None, &shortcuts()), None);
        for state in [
            "[enabled]\nvicehook = false\nkerosene = false",
            "[enabled]\nother = true",
            "[enabled\nvicehook = true",
            "[enabled]\nvicehook = true\nkerosene = 'yes'",
        ] {
            assert_eq!(detect(files(state, "", ""), None, &shortcuts()), None);
        }
    }

    #[test]
    fn missing_overrides_use_defaults_for_enabled_mods_only() {
        for (state, expected) in [
            (VICE, "ViceHook (F4)"),
            (KERO, "Kerosene (F4, F6, F7, F8, F9)"),
            (BOTH, "ViceHook (F4) | Kerosene (F4, F6, F7, F8, F9)"),
        ] {
            let read = |path: &str| (path == "state.toml").then(|| state.to_owned());
            assert_eq!(detect(read, None, &shortcuts()).as_deref(), Some(expected));
        }
    }

    #[test]
    fn rebinds_and_unbound_slots_do_not_conflict() {
        let hotkeys = r#"[actions."vicehook:toggle_menu"]
key = "f11"
pad = "Unbound""#;
        assert_eq!(
            detect(files(BOTH, hotkeys, REBOUND), None, &shortcuts()),
            None
        );
        let unbound = r#"[actions."visf-pengvin:toggle_menu"]
key = "Unbound""#;
        assert_eq!(detect(files(VICE, unbound, ""), None, &shortcuts()), None);
    }

    #[test]
    fn scroll_lock_matches_hex_and_live_menu_supersedes_disk() {
        let hotkeys = r#"[actions."vicehook:toggle_menu"]
key = "VK_0x91"
[actions."visf-pengvin:toggle_menu"]
key = "0X91""#;
        let read = files(BOTH, hotkeys, REBOUND);
        assert_eq!(
            detect(&read, None, &[]).as_deref(),
            Some("ViceHook (Scroll Lock) | Kerosene (Scroll Lock)")
        );
        assert_eq!(detect(&read, Some(KeyChord::key(VK_F11)), &[]), None);
        assert_eq!(detect(read, Some(KeyChord::UNBOUND), &[]), None);
    }

    #[test]
    fn compare_actual_shortcuts_across_actions_including_modifiers() {
        let hotkeys = r#"[actions."vicehook:toggle_menu"]
key = "ctrl+VK_0x78""#;
        let read = files(
            BOTH,
            hotkeys,
            "menu_key=none\nclean_key=0x75\nghost_key=auto\nnoclip_key=F6",
        );
        let keys = [
            KeyChord::key(VK_F5),
            KeyChord::key(VK_F6),
            KeyChord::new(VK_F9, MOD_CTRL),
        ];
        assert_eq!(
            detect(&read, None, &keys).as_deref(),
            Some("ViceHook (Ctrl+F9) | Kerosene (F6)")
        );
        assert_eq!(
            detect(read, None, &[KeyChord::key(VK_F9)]).as_deref(),
            Some("Kerosene (F9)")
        );
    }

    #[test]
    fn malformed_overrides_do_not_panic_or_hide_valid_lines() {
        let ini = "bad line\nmenu_key=F4\nmenu_key=-1\nclean_key=???\nghost_key=f6";
        assert_eq!(
            detect(files(BOTH, "[broken", ini), None, &[KeyChord::key(VK_F6)]).as_deref(),
            Some("ViceHook (F4) | Kerosene (F6)")
        );
    }
}
