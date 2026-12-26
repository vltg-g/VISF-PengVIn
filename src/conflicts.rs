//! Keyboard conflicts only. PengVIn stores gamepad bindings separately.
use crate::keys::{label, parse_chord};
use pengvin_mod::Host;
use pengvin_mod::actions::KeyChord;
use pengvin_mod::input::{
    MOD_ALT, MOD_CTRL, MOD_SHIFT, VK_CONTROL, VK_END, VK_F4, VK_F5, VK_F6, VK_F7, VK_F8, VK_F9,
    VK_INSERT, VK_MENU, VK_MULTIPLY, VK_OEM_5, VK_OEM_PLUS, VK_SHIFT,
};
use std::collections::BTreeMap;

// The SDK exposes no enumeration of other mods' actions. hotkeys.toml contains
// overrides only, so supplement those with known defaults, per action.
const DEFAULTS: &[(&str, &str, KeyChord)] = &[
    ("vicehook", "toggle_menu", KeyChord::key(VK_F4)),
    ("vise", "toggle_overlay", KeyChord::key(VK_INSERT)),
    ("villain-wear", "toggle_studio", KeyChord::key(VK_F5)),
    ("villain-wear", "anim_wheel", KeyChord::key(b'6')),
    ("villain-wear", "section_cam", KeyChord::key(VK_MULTIPLY)),
    ("villain-wear", "compare_look", KeyChord::key(b'C')),
    ("villain-wear", "cycle_focus", KeyChord::key(b'V')),
    ("villain-wear", "save_look", KeyChord::key(VK_OEM_5)),
    (
        "villain-wear",
        "wear_look",
        KeyChord::new(VK_OEM_5, MOD_SHIFT),
    ),
];

// Kerosene's PengVIn-specific auto bindings, including the spooner and favorite row.
const KEROSENE_KEYS: &[(&str, u8)] = &[
    ("menu_key", VK_F4),
    ("noclip_key", VK_F6),
    ("first_person_key", VK_F7),
    ("clean_key", VK_F8),
    ("ghost_key", VK_F9),
    ("spooner_key", VK_END),
    ("favorite_row_key", VK_OEM_PLUS),
];

fn ini_keys(ini: &str, defaults: &[(&str, u8)]) -> Vec<KeyChord> {
    let mut keys: Vec<_> = defaults.iter().map(|&(_, vk)| KeyChord::key(vk)).collect();
    for line in ini.trim_start_matches('\u{feff}').lines() {
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let name = name.trim();
        let value = value.trim();
        if let Some(i) = defaults.iter().position(|&(k, _)| k == name) {
            keys[i] = if value.eq_ignore_ascii_case("auto") {
                KeyChord::key(defaults[i].1)
            } else {
                parse_chord(value).unwrap_or_default()
            };
        } else if (name.ends_with("_key") || name.starts_with("keybind."))
            && !name.starts_with(['#', ';'])
            && let Some(key) = parse_chord(value.split('|').next().unwrap_or_default())
        {
            keys.push(key);
        }
    }
    keys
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

pub fn warning(host: Host, menu: KeyChord, language: crate::Language) -> Option<String> {
    let root = crate::pengvin_dir(&host)?;
    // A package can be enabled in mod.toml before it has any state or host hotkeys.
    let packages: Vec<_> = std::fs::read_dir(root.parent()?)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    let conflicts = scan(
        &packages,
        |path| std::fs::read_to_string(root.join(path)).ok(),
        menu,
        &shortcuts(),
    )?;
    let prefix = match language {
        crate::Language::Polish => "Konflikty klawiszy",
        _ => "Key conflicts",
    };
    Some(format!("{prefix}: {conflicts}"))
}

fn scan(
    packages: &[String],
    read: impl Fn(&str) -> Option<String>,
    menu: KeyChord,
    shortcuts: &[KeyChord],
) -> Option<String> {
    let state = read("state.toml").and_then(|s| toml_edit::Document::parse(s).ok());
    let enabled = state
        .as_ref()
        .and_then(|doc| doc.get("enabled")?.as_table_like())
        .filter(|table| table.iter().all(|(_, v)| v.is_bool()));
    let active = |id: &str| {
        if id.is_empty() || id == "visf-pengvin" || id.starts_with('.') || id.contains(['/', '\\'])
        {
            return false;
        }
        // Like PengVIn, use the manifest only in the absence of an explicit override.
        enabled
            .and_then(|table| table.get(id)?.as_bool())
            .unwrap_or_else(|| {
                read(&format!("../{id}/mod.toml"))
                    .and_then(|s| toml_edit::Document::parse(s).ok())
                    .and_then(|doc| doc.get("enabled")?.as_bool())
                    .unwrap_or(false)
            })
    };

    let hotkeys = read("hotkeys.toml").and_then(|text| toml_edit::Document::parse(text).ok());
    let mut by_mod: BTreeMap<&str, BTreeMap<&str, KeyChord>> = BTreeMap::new();
    // Include mods with only private INI keys and no host action entries.
    for id in packages {
        by_mod.entry(id).or_default();
    }
    if let Some(enabled) = enabled {
        for (id, value) in enabled.iter() {
            if value.as_bool() == Some(true) {
                by_mod.entry(id).or_default();
            }
        }
    }
    for &(id, action, key) in DEFAULTS {
        by_mod.entry(id).or_default().insert(action, key);
    }
    by_mod.entry("kerosene").or_default();
    if let Some(actions) = hotkeys
        .as_ref()
        .and_then(|doc| doc.get("actions")?.as_table_like())
    {
        for (name, entry) in actions.iter() {
            if let Some((id, action)) = name.split_once(':')
                && !action.is_empty()
                && let Some(key) = entry
                    .get("key")
                    .and_then(|v| v.as_str())
                    .and_then(parse_chord)
            {
                // Even an explicit Unbound replaces the default.
                by_mod.entry(id).or_default().insert(action, key);
            }
        }
    }

    let mut conflicts = Vec::new();
    for (id, actions) in by_mod {
        if !active(id) {
            continue;
        }
        let mut keys = Vec::new();
        let mut check = |key: KeyChord| {
            if key.is_bound() && (key == menu || shortcuts.contains(&key)) && !keys.contains(&key) {
                keys.push(key);
            }
        };
        actions.into_values().for_each(&mut check);
        if id == "kerosene" {
            let ini = read("data/Kerosene/settings.ini").unwrap_or_default();
            ini_keys(&ini, KEROSENE_KEYS).into_iter().for_each(check);
        } else if let Some(ini) = read(&format!("data/{id}/settings.ini")) {
            ini_keys(&ini, &[]).into_iter().for_each(check);
        }
        if !keys.is_empty() {
            let name = match id {
                "kerosene" => "Kerosene",
                "vicehook" => "ViceHook",
                "vise" => "VISE",
                "villain-wear" => "Villain Wear",
                other => other,
            };
            let labels: Vec<_> = keys.into_iter().map(label).collect();
            conflicts.push(format!("{name} ({})", labels.join(", ")));
        }
    }
    (!conflicts.is_empty()).then(|| conflicts.join(" | "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::DEFAULT;
    use pengvin_mod::input::VK_F11;

    const BOTH: &str = "[enabled]\nvicehook = true\nkerosene = true";
    const REBOUND: &str = "\u{feff}menu_key = Scroll Lock\r\nclean_key=none\nghost_key=-1\nnoclip_key=NONE\nfirst_person_key=-1";

    fn detect(
        read: impl Fn(&str) -> Option<String>,
        menu: KeyChord,
        shortcuts: &[KeyChord],
    ) -> Option<String> {
        scan(&[], read, menu, shortcuts)
    }

    fn files<'a>(
        state: &'a str,
        hotkeys: &'a str,
        ini: &'a str,
    ) -> impl Fn(&str) -> Option<String> + 'a {
        move |path| match path {
            "state.toml" => Some(state.into()),
            "hotkeys.toml" => Some(hotkeys.into()),
            "data/Kerosene/settings.ini" => Some(ini.into()),
            "../manifest-only/mod.toml" => Some("enabled = true".into()),
            _ => None,
        }
    }

    #[test]
    fn disabled_missing_or_invalid_state_is_silent() {
        assert_eq!(detect(|_| None, DEFAULT, &shortcuts()), None);
        for state in [
            "[enabled]\nvicehook = false\nkerosene = false",
            "[enabled]\nother = true",
            "[enabled\nvicehook = true",
            "[enabled]\nvicehook = true\nkerosene = 'yes'",
        ] {
            assert_eq!(detect(files(state, "", ""), DEFAULT, &shortcuts()), None);
        }
    }

    #[test]
    fn default_menu_conflicts_only_with_matching_modified_chords() {
        let read = files(BOTH, "", "");
        assert_eq!(detect(&read, DEFAULT, &[]), None);
        assert_eq!(
            detect(read, DEFAULT, &shortcuts()).as_deref(),
            Some("Kerosene (F6, F7, F8, F9)")
        );
        let hotkeys = r#"[actions."vicehook:toggle_menu"]
key = "Shift+F4""#;
        assert_eq!(
            detect(files(BOTH, hotkeys, ""), DEFAULT, &[]).as_deref(),
            Some("ViceHook (Shift+F4)")
        );
    }

    #[test]
    fn missing_overrides_use_defaults_for_enabled_mods_only() {
        let read = |path: &str| (path == "state.toml").then(|| BOTH.to_owned());
        assert_eq!(
            detect(read, KeyChord::key(VK_F4), &shortcuts()).as_deref(),
            Some("Kerosene (F4, F6, F7, F8, F9) | ViceHook (F4)")
        );
        let read = files("[enabled]\nvise=true\nvillain-wear=true", "", "");
        assert_eq!(
            detect(read, KeyChord::key(VK_INSERT), &[KeyChord::key(VK_F5)]).as_deref(),
            Some("Villain Wear (F5) | VISE (Insert)")
        );
    }

    #[test]
    fn all_active_actions_use_live_menu_and_ignore_self_disabled_pad_and_duplicates() {
        let state = "[enabled]\nvise=true\nvisf-pengvin=true\nother=true\noff=false";
        let hotkeys = r#"[actions]
"vise:toggle_overlay" = {key = "Pause"}
"other:one" = {key = "Ctrl+F9"}
"other:two" = {key = "Ctrl+VK_0x78"}
"other:three" = {key = "VK_0x13"}
"off:menu" = {key = "Pause"}
"visf-pengvin:toggle_menu" = {key = "Pause"}
"other:pad" = {pad = "F4"}
"manifest-only:action" = {key = "F4"}"#;
        let read = files(state, hotkeys, "");
        assert_eq!(
            detect(
                &read,
                KeyChord::key(0x13),
                &[KeyChord::new(VK_F9, MOD_CTRL)]
            )
            .as_deref(),
            Some("other (Ctrl+F9, Pause) | VISE (Pause)")
        );
        assert_eq!(
            detect(&read, KeyChord::key(VK_F4), &[]).as_deref(),
            Some("manifest-only (F4)")
        );
        assert_eq!(
            detect(read, KeyChord::key(VK_INSERT), &[KeyChord::key(VK_F9)]),
            None
        );
    }

    #[test]
    fn enabled_mod_with_only_private_ini_keys_is_scanned() {
        let read = |path: &str| match path {
            "state.toml" => Some("[enabled]\ncustom=true\noff=false\nvisf-pengvin=true".into()),
            "data/custom/settings.ini" => {
                Some("menu_key=F4\nkeyboard_pad=F7\nkeybind.1=Ctrl+Num +|none|0".into())
            }
            "data/off/settings.ini" | "data/visf-pengvin/settings.ini" => {
                panic!("inactive or own mod")
            }
            _ => None,
        };
        assert_eq!(
            detect(
                read,
                KeyChord::key(VK_F4),
                &[KeyChord::new(0x6b, MOD_CTRL), KeyChord::key(VK_F7)]
            )
            .as_deref(),
            Some("custom (F4, Ctrl+NumpadAdd)")
        );
    }

    #[test]
    fn package_defaults_apply_only_without_an_explicit_state_override() {
        let packages = ["sample".to_owned()];
        for (state, expected) in [("", Some("sample (F4)")), ("[enabled]\nsample=false", None)] {
            let read = |path: &str| match path {
                "state.toml" => Some(state.into()),
                "../sample/mod.toml" => Some("enabled=true".into()),
                "data/sample/settings.ini" => Some("menu_key=F4".into()),
                _ => None,
            };
            assert_eq!(
                scan(&packages, read, KeyChord::key(VK_F4), &[]).as_deref(),
                expected
            );
        }
    }

    #[test]
    fn overrides_include_unbound_and_modifiers() {
        let hotkeys = r#"[actions."vicehook:toggle_menu"]
key = "Unbound"
[actions."vise:toggle_overlay"]
key = "Ctrl+F4""#;
        let read = files("[enabled]\nvise=true\nvicehook=true", hotkeys, "");
        assert_eq!(detect(read, DEFAULT, &[KeyChord::key(VK_INSERT)]), None);
    }

    #[test]
    fn scroll_lock_matches_hex_and_stale_visf_override_is_ignored() {
        let hotkeys = r#"[actions."vicehook:toggle_menu"]
key = "VK_0x91"
[actions."visf-pengvin:toggle_menu"]
key = "0X91""#;
        let read = files(BOTH, hotkeys, REBOUND);
        assert_eq!(
            detect(&read, KeyChord::key(0x91), &[]).as_deref(),
            Some("Kerosene (Scroll Lock) | ViceHook (Scroll Lock)")
        );
        assert_eq!(detect(read, KeyChord::key(VK_F11), &[]), None);
    }

    #[test]
    fn kerosene_auto_custom_and_malformed_lines_are_independent() {
        let ini = "bad line\nmenu_key=F4\nmenu_key=-1\nclean_key=???\nghost_key=auto\nnoclip_key=f6\nwaypoint_key=F5\nkeybind.1=Ctrl+F9|none|0|0|page|row";
        assert_eq!(
            detect(
                files(BOTH, "[broken", ini),
                KeyChord::key(VK_F4),
                &[
                    KeyChord::key(VK_F6),
                    KeyChord::key(VK_F9),
                    KeyChord::key(VK_F5),
                    KeyChord::new(VK_F9, MOD_CTRL)
                ]
            )
            .as_deref(),
            Some("Kerosene (F6, F9, F5, Ctrl+F9) | ViceHook (F4)")
        );
    }
}
