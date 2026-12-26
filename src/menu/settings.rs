//! Private VISF preferences. Only the script thread writes the per-row values;
//! the overlay reads them without calling into the game or touching the disk.
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;
use std::sync::atomic::Ordering::Relaxed;
use std::{fs, io};

use super::{
    ConfigId, DISMISS, Host, Language, Menu, Row, is_keybind_choice, is_layout_choice, keys,
};
use crate::{
    ChoiceSync, keybind_sync_decision, layout_sync_decision, legacy_slider_percent, slider_percent,
    switch_default,
};

const FILE: &str = "visf-settings.toml";
// Pending values survive an interrupted/disabled install. Once empty, this
// marker prevents re-import even if the user deletes FILE to reset preferences.
const MIGRATION: &str = "visf-settings.migration";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Value {
    Bool(bool),
    Int(i64),
}

type Values = BTreeMap<String, Value>;

fn parse(text: &str) -> Values {
    let mut values = Values::new();
    // Both files contain flat, quoted keys with one scalar per line. A broken
    // assignment must not invalidate unrelated preferences in the same TOML.
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Ok(doc) = toml_edit::Document::parse(line) else {
            tracing::warn!("VISF: ignoring malformed settings line {}", i + 1);
            continue;
        };
        for (key, item) in doc.iter() {
            if key == visf_locales::LANGUAGE_KEY {
                continue;
            }
            let value = item
                .as_bool()
                .map(Value::Bool)
                .or_else(|| item.as_integer().map(Value::Int));
            if let Some(value) = value
                && key.starts_with("intimacy.")
                && key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.'))
            {
                if values.insert(key.to_owned(), value).is_some() {
                    tracing::warn!("VISF: duplicate {key}, using last valid assignment");
                }
            } else {
                tracing::warn!("VISF: ignoring invalid setting {key}");
            }
        }
    }
    values
}

fn read(path: &Path) -> io::Result<Option<String>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn write(path: &Path, values: &Values) -> io::Result<()> {
    let mut text = String::new();
    for (key, value) in values {
        match value {
            Value::Bool(v) => writeln!(text, "\"{key}\" = {v}"),
            Value::Int(v) => writeln!(text, "\"{key}\" = {v}"),
        }
        .unwrap();
    }
    let tmp = path.with_added_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, text)
        .and_then(|()| fs::rename(&tmp, path))
        .inspect_err(|_| {
            let _ = fs::remove_file(tmp);
        })
}

pub(crate) struct Startup {
    values: Values,
    from_private_file: bool,
}

impl Startup {
    pub(crate) fn load(dir: &Path) -> io::Result<Self> {
        let root = dir
            .parent()
            .and_then(Path::parent)
            .filter(|p| p.is_absolute())
            .ok_or_else(|| io::Error::other("missing absolute PengVIn data directory"))?;
        let migration = dir.join(MIGRATION);
        if let Some(text) = read(&dir.join(FILE))? {
            // Also handle a pre-existing private file or interruption after rename.
            if !matches!(fs::metadata(&migration), Ok(m) if m.len() == 0)
                && let Err(e) = write(&migration, &Values::new())
            {
                tracing::warn!("VISF: could not mark migration complete: {e}");
            }
            return Ok(Self {
                values: parse(&text),
                from_private_file: true,
            });
        }
        if let Some(text) = read(&migration)? {
            return Ok(Self {
                values: parse(&text),
                from_private_file: false,
            });
        }
        let legacy = root.join("config/visf-pengvin.toml");
        let values = match read(&legacy)? {
            Some(text) => parse(&text),
            None => {
                tracing::warn!("VISF: no legacy config, using defaults");
                Values::new()
            }
        };
        // Do this before cfg registration: PengVIn may later save just language.
        write(&migration, &values)?;
        Ok(Self {
            values,
            from_private_file: false,
        })
    }

    pub(crate) fn into_menu(self, host: Host, language: Language, id: ConfigId) -> Menu {
        let mut rows = vec![Row::Language(id, language), Row::MenuKey(language)];
        for entry in bbc_mods::switches::all_switches() {
            let default = switch_default(entry.key, entry.saved_value());
            rows.push(Row::Switch(default.into(), entry));
        }
        for entry in bbc_mods::switches::all_sliders() {
            rows.push(Row::Slider((entry.get)().into(), entry));
        }
        for entry in bbc_mods::switches::all_choices() {
            let options = entry.values();
            if !options.is_empty() {
                let current = entry.get().min(options.len() - 1);
                rows.push(Row::Choice(current.into(), entry, options));
            }
        }
        tracing::info!(
            "VISF: {} private settings, PengVIn manages language",
            rows.len() - 2
        );
        if let Err(e) = self.restore(Path::new(host.data_dir()), &rows) {
            tracing::warn!("VISF: could not finalize {FILE}: {e}");
        }
        Menu::new(keys::load(host), rows)
    }

    fn restore(mut self, dir: &Path, rows: &[Row]) -> io::Result<()> {
        if !rows
            .iter()
            .any(|r| matches!(r, Row::Switch(..) | Row::Slider(..) | Row::Choice(..)))
        {
            tracing::warn!("VISF: no registered VISF settings, deferring restore");
            return Ok(());
        }
        for row in rows {
            let key = row.key();
            let saved = self.values.remove(key);
            match row {
                Row::Switch(v, entry) => {
                    match saved {
                        Some(Value::Bool(b)) => v.store(b, Relaxed),
                        Some(_) => tracing::warn!("VISF: expected bool for {key}"),
                        None => {}
                    }
                    let value = v.load(Relaxed);
                    if entry.get() != value {
                        entry.set(value);
                    }
                }
                Row::Slider(v, entry) => {
                    let percent = match saved {
                        Some(Value::Bool(on)) => legacy_slider_percent(entry, on),
                        Some(Value::Int(n)) => {
                            let percent = slider_percent(entry, n);
                            if i64::from(percent) != n {
                                tracing::warn!("VISF: adjusted {key} from {n} to {percent}");
                            }
                            percent
                        }
                        None => continue,
                    };
                    if (entry.get)() != percent || matches!(saved, Some(Value::Bool(_))) {
                        (entry.set)(percent);
                    }
                    v.store(percent, Relaxed);
                }
                Row::Choice(v, _, _) if key == DISMISS => v.store(0, Relaxed),
                Row::Choice(v, _, options) => match saved {
                    Some(Value::Int(i)) if (0..options.len() as i64).contains(&i) => {
                        v.store(i as usize, Relaxed)
                    }
                    Some(_) => tracing::warn!("VISF: invalid choice for {key}"),
                    None => {}
                },
                Row::Language(..) | Row::MenuKey(_) => {}
            }
        }
        for key in self.values.keys() {
            tracing::warn!("VISF: ignoring unknown setting {key}");
        }

        // A saved bind wins over a stale preset that would undo it.
        let mut keys_applied = false;
        for row in rows {
            if let Row::Choice(v, entry, _) = row
                && is_keybind_choice(entry.key)
            {
                let saved = v.load(Relaxed);
                if keybind_sync_decision(saved, entry.get()) == ChoiceSync::ApplySaved {
                    entry.set(saved);
                    if entry.get() == saved {
                        keys_applied = true;
                    } else {
                        tracing::warn!("VISF: keeping INI bind for {}", entry.key);
                    }
                }
            }
        }
        for row in rows {
            if let Row::Choice(v, entry, _) = row
                && !is_keybind_choice(entry.key)
                && entry.key != DISMISS
            {
                let saved = v.load(Relaxed);
                if layout_sync_decision(
                    saved,
                    entry.get(),
                    is_layout_choice(entry.key) && keys_applied,
                ) == ChoiceSync::ApplySaved
                {
                    entry.set(saved);
                }
            }
        }
        let changed = refresh_bindings(rows);
        if !self.from_private_file || changed {
            write(&dir.join(FILE), &snapshot(rows))?;
            if !self.from_private_file {
                write(&dir.join(MIGRATION), &Values::new())?;
                tracing::info!("VISF: initialized {FILE}");
            }
        }
        Ok(())
    }
}

pub(super) fn refresh_bindings(rows: &[Row]) -> bool {
    let mut changed = false;
    for row in rows {
        if let Row::Choice(v, entry, options) = row
            && (is_layout_choice(entry.key) || is_keybind_choice(entry.key))
        {
            let actual = entry.get();
            if actual < options.len() && v.swap(actual, Relaxed) != actual {
                changed = true;
            }
        }
    }
    changed
}

fn snapshot(rows: &[Row]) -> Values {
    let mut values = Values::new();
    for row in rows {
        let value = match row {
            Row::Switch(v, _) => Value::Bool(v.load(Relaxed)),
            Row::Slider(v, _) => Value::Int(i64::from(v.load(Relaxed))),
            Row::Choice(v, ..) => Value::Int(v.load(Relaxed) as i64),
            Row::Language(..) | Row::MenuKey(_) => continue,
        };
        values.insert(row.key().to_owned(), value);
    }
    values
}

pub(super) fn save(host: Host, rows: &[Row]) {
    if let Err(e) = write(&Path::new(host.data_dir()).join(FILE), &snapshot(rows)) {
        tracing::warn!("VISF: could not save {FILE}: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::tests::{SLIDER, SWITCH};
    use bbc_mods::switches::{ChoiceEntry, ChoiceKind};
    use std::sync::atomic::AtomicUsize;

    fn fixture(test: impl FnOnce(&Path, &Path)) {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "visf-settings-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Relaxed)
        ));
        let dir = root.join("data/visf-pengvin");
        fs::create_dir(&root).unwrap();
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir(root.join("config")).unwrap();
        test(&dir, &root.join("config/visf-pengvin.toml"));
        fs::remove_dir_all(root).unwrap();
    }

    const CHOICE: ChoiceEntry = ChoiceEntry {
        group: "",
        key: "intimacy.pack",
        label: "",
        help: "",
        kind: ChoiceKind::Rust {
            values: Vec::new,
            get: || 0,
            set: |_| {},
        },
    };

    fn rows(on: bool, percent: i32, index: usize) -> Vec<Row> {
        vec![
            Row::Switch(on.into(), SWITCH),
            Row::Slider(percent.into(), SLIDER),
            Row::Choice(index.into(), CHOICE, vec![String::new(); 3]),
            Row::Language(1, Language::English),
            Row::MenuKey(Language::English),
        ]
    }

    fn restored(dir: &Path) -> Values {
        let defaults = rows(true, 100, 0);
        Startup::load(dir).unwrap().restore(dir, &defaults).unwrap();
        snapshot(&defaults)
    }

    #[test]
    fn legacy_config_switches_migrate_to_slider_percentages() {
        for (saved, expected) in [("true", 100), ("false", 0), ("75", 75)] {
            fixture(|dir, legacy| {
                fs::write(legacy, format!("\"{}\" = {saved}", SLIDER.key)).unwrap();
                assert_eq!(restored(dir)[SLIDER.key], Value::Int(expected));
            });
        }
        assert_eq!(slider_percent(&SLIDER, 78), 80);
        assert_eq!(slider_percent(&SLIDER, i64::MAX), 200);
    }

    #[test]
    fn private_file_round_trips_only_visf_preferences() {
        fixture(|dir, _| {
            assert_eq!(restored(dir), snapshot(&rows(true, 100, 0)));
            let edited = snapshot(&rows(false, 85, 2));
            write(&dir.join(FILE), &edited).unwrap();
            let text = fs::read_to_string(dir.join(FILE)).unwrap();
            let doc = toml_edit::Document::parse(&text).unwrap();
            assert_eq!(doc.len(), 3);
            assert_eq!(doc[SWITCH.key].as_bool(), Some(false));
            assert_eq!(doc[SLIDER.key].as_integer(), Some(85));
            assert_eq!(doc[CHOICE.key].as_integer(), Some(2));
            assert_eq!(restored(dir), edited);
        });
    }

    #[test]
    fn migration_survives_host_rewrite_and_bad_lines_without_replaying_actions() {
        fixture(|dir, legacy| {
            fs::write(
                legacy,
                r#"
"intimacy.language" = 0
"intimacy.enabled" = false
"intimacy.pack" =
"intimacy.removed" = 7
"intimacy.dismiss_all_followers" = 1
"intimacy.breast_physics" = false
"#,
            )
            .unwrap();
            let startup = Startup::load(dir).unwrap();
            fs::write(legacy, "\"intimacy.language\" = 1\n").unwrap();
            startup.restore(dir, &[]).unwrap();
            assert!(!dir.join(FILE).exists());
            let mut list = rows(true, 100, 0);
            let action = ChoiceEntry {
                key: DISMISS,
                kind: ChoiceKind::Rust {
                    values: Vec::new,
                    get: || 0,
                    set: |_| panic!("action replayed"),
                },
                ..CHOICE
            };
            list.push(Row::Choice(0.into(), action, vec![String::new(); 2]));
            Startup::load(dir).unwrap().restore(dir, &list).unwrap();
            let mut expected = snapshot(&rows(false, 0, 0));
            expected.insert(DISMISS.into(), Value::Int(0));
            assert_eq!(
                parse(&fs::read_to_string(dir.join(FILE)).unwrap()),
                expected
            );
            assert_eq!(
                fs::read_to_string(legacy).unwrap(),
                "\"intimacy.language\" = 1\n"
            );
            assert_eq!(fs::metadata(dir.join(MIGRATION)).unwrap().len(), 0);
        });
    }

    #[test]
    fn private_file_even_if_empty_and_later_reset_never_reimport() {
        fixture(|dir, legacy| {
            fs::write(
                legacy,
                "\"intimacy.enabled\" = false\n\"intimacy.pack\" = 2",
            )
            .unwrap();
            fs::write(dir.join(FILE), "").unwrap();
            assert_eq!(restored(dir), snapshot(&rows(true, 100, 0)));
            fs::remove_file(dir.join(FILE)).unwrap();
            assert_eq!(restored(dir), snapshot(&rows(true, 100, 0)));
        });
    }

    #[test]
    fn wrong_type_and_out_of_range_choice_keep_defaults_while_slider_snaps() {
        fixture(|dir, legacy| {
            fs::write(
                legacy,
                "\"intimacy.enabled\" = 0\n\"intimacy.pack\" = 3\n\"intimacy.breast_physics\" = 78",
            )
            .unwrap();
            assert_eq!(restored(dir), snapshot(&rows(true, 80, 0)));
            fs::write(legacy, "\"intimacy.pack\" = 1").unwrap();
            assert_eq!(restored(dir), snapshot(&rows(true, 80, 0)));
        });
    }

    #[test]
    fn failed_rename_preserves_pending_migration_for_retry() {
        fixture(|dir, legacy| {
            fs::write(legacy, "\"intimacy.enabled\" = false").unwrap();
            let pending = Startup::load(dir).unwrap();
            fs::remove_file(legacy).unwrap();
            let blocked = dir.join(FILE);
            fs::create_dir(&blocked).unwrap();
            assert!(pending.restore(dir, &rows(true, 100, 0)).is_err());
            assert!(Startup::load(dir).is_err());
            fs::remove_dir(blocked).unwrap();
            assert_eq!(restored(dir), snapshot(&rows(false, 100, 0)));
        });
    }

    #[test]
    fn migrated_bind_wins_over_stale_preset_and_refreshes_private_copy() {
        static BIND: AtomicUsize = AtomicUsize::new(0);
        let bind = ChoiceEntry {
            key: "intimacy.key_move_mod",
            kind: ChoiceKind::Rust {
                values: Vec::new,
                get: || BIND.load(Relaxed),
                set: |i| BIND.store(i, Relaxed),
            },
            ..CHOICE
        };
        let preset = ChoiceEntry {
            key: "intimacy.key_preset",
            kind: ChoiceKind::Rust {
                values: Vec::new,
                get: || if BIND.load(Relaxed) == 0 { 0 } else { 4 },
                set: |_| panic!("stale preset"),
            },
            ..CHOICE
        };
        fixture(|dir, legacy| {
            fs::write(
                legacy,
                "\"intimacy.key_move_mod\" = 1\n\"intimacy.key_preset\" = 0",
            )
            .unwrap();
            let list = [
                Row::Choice(0.into(), preset, vec![String::new(); 5]),
                Row::Choice(0.into(), bind, vec![String::new(); 2]),
            ];
            Startup::load(dir).unwrap().restore(dir, &list).unwrap();
            assert_eq!(BIND.load(Relaxed), 1);
            let values = parse(&fs::read_to_string(dir.join(FILE)).unwrap());
            assert_eq!(values[preset.key], Value::Int(4));
            assert_eq!(values[bind.key], Value::Int(1));
        });
    }
}
