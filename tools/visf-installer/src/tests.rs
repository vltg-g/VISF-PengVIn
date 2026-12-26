use super::install::*;
use std::{fs, path::Path};
use tempfile::{TempDir, tempdir_in};
use visf_locales::{LANGUAGE_KEY, Language};

fn fixture() -> (TempDir, Job) {
    let dir = tempdir_in("/tmp").unwrap();
    let job = Job {
        game: dir.path().join("game"),
        mods_root: dir.path().join("mods"),
        source: dir.path().join("bundle"),
        selected: [true, false, false],
        language: Language::default(),
        cjk: Default::default(),
    };
    fs::create_dir(&job.game).unwrap();
    let src = job.source.join("mod");
    fs::create_dir_all(src.join("packs/demo")).unwrap();
    fs::create_dir(src.join("config")).unwrap();
    for file in [
        "mod.toml",
        "libvisf_pengvin.so",
        "packs/demo/pack.json",
        "unrelated",
    ] {
        fs::write(src.join(file), "default").unwrap();
    }
    fs::write(src.join("config/visf-pengvin.toml"), "custom = 42\n").unwrap();
    (dir, job)
}

#[test]
fn fresh() {
    let (_dir, j) = fixture();
    assert!(!j.installed());
    j.run(&mut |_| {}).unwrap();
    assert!(j.installed());
    assert!(j.target().join("packs/demo/pack.json").is_file());
    assert!(!j.target().join("unrelated").exists());
    assert!(!j.target().join("overlays").exists());
    for file in configs(&j) {
        assert_eq!(language(&file), 1);
    }
    assert!(
        fs::read_to_string(configs(&j)[0].clone())
            .unwrap()
            .contains("custom = 42")
    );
    assert!(!j.mods_root.join(".pengvin/state.toml").exists());
}

#[test]
fn install_and_update_leave_mod_switches_alone() {
    let (_dir, j) = fixture();
    let manifest = include_str!("../../../mod.toml");
    let doc = toml_edit::Document::parse(manifest).unwrap();
    assert_eq!(doc["enabled"].as_bool(), Some(false));
    fs::write(j.source.join("mod/mod.toml"), manifest).unwrap();

    let villain = j.mods_root.join("villain-wear/mod.toml");
    fs::create_dir_all(villain.parent().unwrap()).unwrap();
    fs::write(&villain, "enabled = false\n").unwrap();
    let state_path = j.mods_root.join(".pengvin/state.toml");
    let state = "[enabled]\nvillain-wear = false\ncheat-menu = true\n";
    fs::create_dir_all(state_path.parent().unwrap()).unwrap();
    fs::write(&state_path, state).unwrap();
    j.run(&mut |_| {}).unwrap();
    assert_eq!(fs::read_to_string(&state_path).unwrap(), state);
    assert_eq!(
        fs::read_to_string(j.target().join("mod.toml")).unwrap(),
        manifest
    );

    let state = format!("{state}visf-pengvin = true\n");
    fs::write(&state_path, &state).unwrap();
    j.run(&mut |_| {}).unwrap();
    assert_eq!(fs::read_to_string(&state_path).unwrap(), state);
    assert_eq!(fs::read_to_string(&villain).unwrap(), "enabled = false\n");
}

fn configs(j: &Job) -> [std::path::PathBuf; 2] {
    [j.target(), j.mods_root.join(".pengvin")].map(|p| p.join("config/visf-pengvin.toml"))
}

fn language(file: &Path) -> i64 {
    let source = fs::read_to_string(file).unwrap();
    toml_edit::Document::parse(&source).unwrap()[LANGUAGE_KEY]
        .as_integer()
        .unwrap()
}

#[test]
fn fresh_writes_the_selected_language_index() {
    let (_dir, mut j) = fixture();
    for &choice in Language::ALL {
        j.language = choice;
        j.run(&mut |_| {}).unwrap();
        for cfg in configs(&j) {
            assert_eq!(language(&cfg), i64::from(choice.index()));
        }
    }
    assert_eq!(Language::ALL.len(), 13);
    assert_eq!(Language::default(), Language::English);
}

#[test]
fn fresh_polish_without_template() {
    let (_dir, mut j) = fixture();
    fs::remove_dir_all(j.source.join("mod/config")).unwrap();
    j.language = Language::Polish;
    j.run(&mut |_| {}).unwrap();
    for cfg in configs(&j) {
        assert_eq!(language(&cfg), 0);
    }
}

#[test]
fn update_keeps_settings_and_unique_backups() {
    let (_dir, mut j) = fixture();
    let schema = j.mods_root.join(".pengvin/settings/visf-pengvin.toml");
    fs::create_dir_all(schema.parent().unwrap()).unwrap();
    fs::write(&schema, "schema").unwrap();
    for (i, cfg) in configs(&j).iter().enumerate() {
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(cfg, format!("# keep\n\"intimacy.language\" = 1 # choice\n\"intimacy.pack\" = {i}\n[other]\nkey = true\n")).unwrap();
    }
    for choice in [Language::Polish, Language::English] {
        j.language = choice;
        j.run(&mut |_| {}).unwrap();
        for (i, cfg) in configs(&j).iter().enumerate() {
            assert_eq!(language(cfg), i64::from(choice.index()));
            assert_eq!(
                fs::read_to_string(cfg).unwrap(),
                format!(
                    "# keep\n\"intimacy.language\" = {} # choice\n\"intimacy.pack\" = {i}\n[other]\nkey = true\n",
                    choice.index()
                )
            );
        }
        assert_eq!(fs::read_to_string(&schema).unwrap(), "schema");
    }
    for cfg in configs(&j).into_iter().chain([schema.clone()]) {
        let backups: Vec<_> = fs::read_dir(cfg.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().unwrap() == "bak")
            .collect();
        assert_eq!(backups.len(), 2);
        if cfg != schema {
            assert!(backups.iter().any(|p| language(p) == 0));
            assert!(backups.iter().any(|p| language(p) == 1));
        }
    }
}

#[test]
fn invalid_config_aborts_before_package_replacement() {
    let (_dir, j) = fixture();
    j.run(&mut |_| {}).unwrap();
    fs::write(j.source.join("mod/libvisf_pengvin.so"), "new").unwrap();
    for cfg in configs(&j) {
        fs::write(&cfg, "invalid = [").unwrap();
        assert!(j.run(&mut |_| {}).is_err());
        assert_eq!(fs::read_to_string(&cfg).unwrap(), "invalid = [");
        assert_eq!(
            fs::read(j.target().join("libvisf_pengvin.so")).unwrap(),
            b"default"
        );
        fs::remove_file(cfg).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn config_symlink_is_rejected_without_template() {
    let (dir, j) = fixture();
    fs::remove_dir_all(j.source.join("mod/config")).unwrap();
    fs::create_dir_all(j.mods_root.join(".pengvin")).unwrap();
    std::os::unix::fs::symlink(dir.path(), j.mods_root.join(".pengvin/config")).unwrap();
    assert!(j.run(&mut |_| {}).is_err());
    assert!(!dir.path().join("visf-pengvin.toml").exists());
    assert!(!j.installed());
}

#[test]
fn missing_files() {
    let (_dir, mut j) = fixture();
    for (i, name) in [(1, "ttdb_ui.ttpf"), (2, "ttdb_peds_1_3.ttpf")] {
        j.selected[i] = true;
        assert!(j.run(&mut |_| {}).unwrap_err().to_string().contains(name));
        j.selected[i] = false;
    }
    fs::remove_dir_all(j.source.join("mod/packs")).unwrap();
    assert!(
        j.run(&mut |_| {})
            .unwrap_err()
            .to_string()
            .contains("Missing mod")
    );
    assert!(!j.target().exists());
}

#[test]
fn unchecked_patches_remove_only_their_overlays() {
    let (_dir, mut j) = fixture();
    j.run(&mut |_| {}).unwrap();
    let ui = j.target().join(UI_OVERLAY);
    let mandy = j.target().join(MANDY_OVERLAY);
    let other = j.target().join("overlays/other.ttpf");
    fs::create_dir_all(ui.parent().unwrap()).unwrap();
    for path in [&ui, &mandy, &other] {
        fs::write(path, "overlay").unwrap();
    }
    let stock = j.game.join("ttdb_ui.ttpf");
    fs::write(&stock, "stock").unwrap();
    j.run(&mut |_| {}).unwrap();
    assert!(!ui.exists() && !mandy.exists());
    assert_eq!(fs::read(&other).unwrap(), b"overlay");
    assert_eq!(fs::read(&stock).unwrap(), b"stock");

    fs::write(&mandy, "overlay").unwrap();
    j.selected = [false; 3];
    assert!(j.can_run());
    j.run(&mut |_| {}).unwrap();
    assert!(!mandy.exists());
    assert!(!j.can_run());
}

#[test]
fn failed_patch_keeps_game_and_existing_overlay_intact() {
    let (_dir, mut j) = fixture();
    for (index, rel, source) in [
        (1, UI_OVERLAY, "data/ttdb/ui/ttdb_ui.ttpf"),
        (2, MANDY_OVERLAY, "data/ttdb/peds/ttdb_peds_1_3.ttpf"),
        (1, UI_OVERLAY, "ttdb_ui.ttpf"),
        (2, MANDY_OVERLAY, "ttdb_peds_1_3.ttpf"),
    ] {
        let source = j.game.join(source);
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "invalid archive").unwrap();
        let out = j.target().join(rel);
        fs::create_dir_all(out.parent().unwrap()).unwrap();
        fs::write(&out, "previous overlay").unwrap();
        j.selected = [false; 3];
        j.selected[index] = true;
        let mut lines = Vec::new();
        assert!(j.run(&mut |line| lines.push(line.to_owned())).is_err());
        assert!(!lines.is_empty(), "patcher must be reached");
        assert_eq!(fs::read(&source).unwrap(), b"invalid archive");
        assert!(!pester_ui_patcher::backup_path_for(&source).exists());
        assert_eq!(fs::read(&out).unwrap(), b"previous overlay");
        assert_eq!(fs::read_dir(out.parent().unwrap()).unwrap().count(), 1);
        fs::remove_file(source).unwrap();
    }
}

#[test]
fn config_search() {
    let (dir, _) = fixture();
    let xdg = dir.path().join("xdg");
    for (p, value) in [
        (dir.path().join(".config"), "/tmp/game"),
        (xdg.clone(), "~/game"),
    ] {
        fs::create_dir_all(p.join("PengVIn")).unwrap();
        fs::write(p.join("PengVIn/config.toml"), format!("game = '{value}'")).unwrap();
    }
    assert_eq!(
        detect(dir.path(), Some(xdg)).unwrap(),
        dir.path().join("game")
    );
    assert_eq!(detect(dir.path(), None).unwrap(), Path::new("/tmp/game"));
}

#[test]
fn patch_only_does_not_change_the_language() {
    let (_dir, mut j) = fixture();
    j.run(&mut |_| {}).unwrap();
    j.language = Language::Polish;
    j.selected = [false, true, false];
    let err = j.run(&mut |_| {}).unwrap_err();
    assert!(err.to_string().contains("Brakuje pliku gry"));
    for path in configs(&j) {
        assert_eq!(language(&path), 1);
    }
}

fn read_report(path: &Path) -> std::collections::BTreeMap<String, String> {
    use std::io::Read;
    let mut zip = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut file = zip.by_index(i).unwrap();
            let mut text = String::new();
            file.read_to_string(&mut text).unwrap();
            (file.name().to_owned(), text)
        })
        .collect()
}

#[test]
fn export_without_logs_masks_home_and_respects_mod_switches() {
    let (dir, j) = fixture();
    let home = dir.path();
    j.run(&mut |_| {}).unwrap();
    let state = "[enabled]\nvisf-pengvin = true\nextra = true\noff = false\n";
    let switches = j.mods_root.join(".pengvin/state.toml");
    fs::write(&switches, state).unwrap();
    for (name, default) in [("visf-pengvin", false), ("extra", false), ("off", true)] {
        let path = j.mods_root.join(name);
        fs::create_dir_all(&path).unwrap();
        fs::write(
            path.join("mod.toml"),
            format!("version = '1.2'\nenabled = {default}"),
        )
        .unwrap();
    }
    fs::write(j.target().join(LIB), b"abc").unwrap();
    fs::write(j.target().join("packs/demo/a.panim"), "").unwrap();
    let private = format!("path = '{}/foo'\nuser = 'example-login'", home.display());
    for path in configs(&j) {
        fs::write(path, &private).unwrap();
    }
    let overlay = j.target().join(UI_OVERLAY);
    fs::create_dir_all(overlay.parent().unwrap()).unwrap();
    fs::write(&overlay, "patched").unwrap();

    let (path, url) = crate::report::generate(&j, home, "example-login").unwrap();
    assert_eq!(path.parent(), Some(home));
    assert!(
        path.file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("visf-bug-report-")
    );
    assert_eq!(path.extension().unwrap(), "zip");
    assert!(url.contains("template=bug_report.yml") && url.contains("&body=") && url.len() < 1500);
    let entries = read_report(&path);
    assert_eq!(entries.len(), 3);
    assert!(!entries.contains_key("logs.txt"));
    for text in entries.values() {
        assert!(!text.contains(home.to_str().unwrap()) && !text.contains("example-login"));
    }
    for name in [CFG, ".pengvin/config/visf-pengvin.toml"] {
        assert_eq!(entries[name], "path = '<HOME>/foo'\nuser = '<HOME>'");
    }
    let report = &entries["report.txt"];
    for expected in [
        "Other enabled mods detected",
        "WARNING: unsupported PengVIn build (PengVIn 0.3.2+ stable required)",
        "PengVIn unknown (unknown channel) commit=unknown",
        "Known conflicts enabled: none",
        "other enabled mods: 1",
        "Intimacy hooks placed: unavailable (no count in logs)",
        "extra | 1.2 | enabled",
        "off | 1.2 | disabled",
        "visf-pengvin | 1.2 | enabled",
        "1 directories, 1 .panim",
        "3 bytes, SHA-256 ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        "overlays/ttdb_ui.ttpf: true",
        "overlays/ttdb_peds_1_3.ttpf: false",
    ] {
        assert!(report.contains(expected), "{report}");
    }
    assert_eq!(fs::read_to_string(overlay).unwrap(), "patched");
    assert_eq!(fs::read_to_string(switches).unwrap(), state);
    for path in configs(&j) {
        assert_eq!(fs::read_to_string(path).unwrap(), private);
    }
}

#[test]
fn export_masks_the_game_directory_under_home() {
    let (dir, mut job) = fixture();
    let home = dir.path();
    job.game = home.join("Games/custom game library");
    fs::create_dir_all(&job.game).unwrap();
    let runs = home.join(".local/state/PengVIn/runs");
    fs::create_dir_all(&runs).unwrap();
    fs::write(
        runs.join("game.log"),
        format!(
            "INFO pengvin_hle::modules::files: virtual drive drive=G root={}\n",
            job.game.display()
        ),
    )
    .unwrap();

    let (path, _) = crate::report::generate(&job, home, "example-login").unwrap();
    let entries = read_report(&path);
    let logs = &entries["logs.txt"];
    assert!(logs.contains("virtual drive drive=G root=<GAME>\n"));
    assert!(!logs.contains("custom game library"));
}

#[test]
fn export_prefers_xdg_download_dir_then_localized_fallbacks() {
    let (dir, job) = fixture();
    let home = dir.path();
    let config = home.join(".config/user-dirs.dirs");
    fs::create_dir(config.parent().unwrap()).unwrap();
    fs::write(&config, "XDG_DOWNLOAD_DIR=\"$HOME/Custom Downloads\"\n").unwrap();

    for folder in ["Custom Downloads", "Downloads", "Pobrane"] {
        fs::create_dir(home.join(folder)).unwrap();
    }
    for folder in ["Custom Downloads", "Downloads", "Pobrane", ""] {
        let expected = home.join(folder);
        let (path, _) = crate::report::generate(&job, home, "example-login").unwrap();
        assert_eq!(path.parent(), Some(expected.as_path()));
        fs::remove_file(path).unwrap();
        if !folder.is_empty() {
            fs::remove_dir(expected).unwrap();
        }
    }
}

#[test]
fn export_never_reuses_game_log_hooks_after_a_new_mod_session() {
    let (dir, j) = fixture();
    let runs = dir.path().join(".local/state/PengVIn/runs");
    let logs = j.mods_root.join(".pengvin/logs");
    fs::create_dir_all(&runs).unwrap();
    fs::create_dir_all(&logs).unwrap();
    fs::write(runs.join("run.log"), "[intimacy] 46/46 hooks placed").unwrap();
    fs::write(
        logs.join("visf-pengvin.log"),
        "46/46 hooks placed\n[INFO] VISF_SESSION_START utc_unix=1798300000 pid=42\n",
    )
    .unwrap();
    let (path, _) = crate::report::generate(&j, dir.path(), "example-login").unwrap();
    assert!(read_report(&path)["report.txt"].contains("Intimacy hooks placed: unavailable"));
}

#[test]
fn export_marks_stable_nightly_and_unknown_builds() {
    for (version, commit, channel, expected, warning) in [
        (
            "0.3.2",
            "abcd1234",
            Some("main"),
            "PengVIn 0.3.2 (compatible)",
            false,
        ),
        (
            "0.3.3",
            "868b0c82",
            Some("main"),
            "PengVIn 0.3.3 (compatible)",
            false,
        ),
        (
            "0.3.4",
            "abcd",
            Some("main"),
            "PengVIn 0.3.4 (newer than tested; 0.3.2+ required)",
            false,
        ),
        (
            "0.3.3",
            "2a07e65b",
            Some("unstable"),
            "PengVIn 0.3.3 (nightly)",
            false,
        ),
        (
            "0.3.3",
            "12345678",
            None,
            "PengVIn 0.3.3 (unknown channel)",
            true,
        ),
    ] {
        let (dir, j) = fixture();
        let home = dir.path();
        let runs = home.join(".local/state/PengVIn/runs");
        fs::create_dir_all(&runs).unwrap();
        fs::write(
            runs.join("run.log"),
            format!("PengVIn version={version} commit={commit} (dirty)\n"),
        )
        .unwrap();
        if let Some(channel) = channel {
            let release = format!("{commit:0<40}");
            let build = home
                .join(".local/share/PengVIn/versions")
                .join(format!("{}-abcdef01", &release[..12]));
            fs::create_dir_all(&build).unwrap();
            fs::write(build.join("channel"), format!("{channel} {release}\n")).unwrap();
        }
        let (path, _) = crate::report::generate(&j, home, "example-login").unwrap();
        let entries = read_report(&path);
        let report = &entries["report.txt"];
        assert!(
            report.contains(&format!("{expected} commit={commit}")),
            "{report}"
        );
        assert_eq!(
            report.contains("WARNING: unsupported PengVIn build"),
            warning,
            "{report}"
        );
    }
}

#[test]
fn export_includes_log_sections_and_redacts_diagnostics() {
    let (dir, mut j) = fixture();
    let home = &dir.path().join("home");
    let game = j.game;
    j.game = dir.path().join("custom game library");
    std::os::unix::fs::symlink(&game, &j.game).unwrap();
    let runs = home.join(".local/state/PengVIn/runs");
    fs::create_dir_all(&runs).unwrap();
    fs::create_dir(home.join("Downloads")).unwrap();
    for (name, enabled) in [("ViSe", true), ("VICEHOOK", false), ("villain-extra", true)] {
        let dir = j.mods_root.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("mod.toml"), format!("enabled = {enabled}")).unwrap();
    }
    let mismatch = format!(
        "intimacy: FAILED TO HOOK entry HOOK_BYTES_DIFFER live=90 expected=91 orig=92 path={} example-login",
        home.display()
    );
    let game_log = runs.join("example-login.log");
    fs::write(
        &game_log,
        format!(
            "PengVIn version=0.3.2-nightly commit=abcd\nbuild          retail (1234)\nstartup only\nvirtual drive root=\"{}/data\"\n{}\n{mismatch}\n{mismatch}\nWARN stream_pager::vram spam\nERROR PresentX spam\n2026-12-24T07:10:24Z INFO pengvin_runtime::mods: [intimacy] 12/13 hooks placed + pad=true mod_id=\"visf-pengvin\"\nINFO another mod: 5/5 hooks placed\n{}\ntail only root={}/data peer=172.31.5.6:8080 mac=aa-bb-cc-dd-ee-ff iface=\"wlan-private\"\n",
            j.game.display(),
            "quiet line\n".repeat(16_000),
            "quiet line\n".repeat(16_000),
            game.display(),
        ),
    )
    .unwrap();
    std::os::unix::fs::symlink(&game_log, runs.join("last.log")).unwrap();
    fs::write(
        runs.join("example-login.kernel.log"),
        format!(
            "old kernel line\n{} [UFW BLOCK] IN=blocked-iface\n\
            gru 24 08:11:19 test-machine kernel: [UFW BLOCK] IN=blocked-iface SRC=10.4.3.2\n\
            gru 24 08:11:21 test-machine kernel: [UFW AUDIT] IN=private-iface OUT= MAC=01:23:45:67:89:ab:cd:ef:12:34:56:78:08:00 SRC=192.168.12.3 DST=8.8.8.8\n\
            gru 24 08:11:22 test-machine kernel: r8169 0000:03:00.0 private-iface: Link is Down\n\
            gru 24 08:11:23 test-machine kernel: kernel tail path={}/driver.log\n",
            "k".repeat(70 * 1024),
            j.game.display(),
        ),
    )
    .unwrap();
    let (path, url) = crate::report::generate(&j, home, "example-login").unwrap();
    assert!(path.starts_with(home.join("Downloads")));
    let entries = read_report(&path);
    let logs = &entries["logs.txt"];
    for section in ["HEAD", "FILTERED", "TAIL"] {
        assert_eq!(logs.matches(&format!("--- {section} ---")).count(), 1);
    }
    for expected in [
        "startup only",
        "virtual drive root=\"<GAME>/data\"",
        "tail only root=<GAME>/data peer=<IP>:8080 mac=<MAC> iface=\"<IFACE>\"",
        "gru 24 08:11:21 <HOST> kernel: [UFW AUDIT] IN=<IFACE> OUT= MAC=<MAC> SRC=<IP> DST=8.8.8.8",
        "<HOST> kernel: r8169 0000:03:00.0 <IFACE>: Link is Down",
        "<HOST> kernel: kernel tail path=<GAME>/driver.log",
    ] {
        assert!(logs.contains(expected), "missing {expected}");
    }
    for omitted in [
        "old kernel line",
        "last.log",
        "PresentX spam",
        "vram spam",
        "test-machine",
        "UFW BLOCK",
        "blocked-iface",
        "private-iface",
        "wlan-private",
        "10.4.3.2",
        "192.168.12.3",
        "172.31.5.6",
        "01:23:45",
        "aa-bb-cc",
        j.game.to_str().unwrap(),
        game.to_str().unwrap(),
    ] {
        assert!(!logs.contains(omitted), "found {omitted}");
    }
    assert_eq!(logs.matches("HOOK_BYTES_DIFFER").count(), 1);
    assert!(logs.len() <= 256 * 1024);
    assert!(url.contains("12%2F13") && !url.contains("example-login"));
    let report = &entries["report.txt"];
    assert!(report.starts_with("CONFLICTING MODS ENABLED: ViSe\n"));
    for expected in [
        "PengVIn & Hooks",
        "Tested builds work with ABI 1.8, but future commits may break compatibility.",
        "PengVIn 0.3.2-nightly (nightly) commit=abcd",
        "Game build: retail (1234)",
        "Intimacy hooks placed: 12/13",
        "HOOK_BYTES_DIFFER live=90 expected=91 orig=92 path=<HOME> <HOME>",
    ] {
        assert!(report.contains(expected), "{report}");
    }
    for text in [logs, report] {
        assert!(!text.contains("example-login") && !text.contains(home.to_str().unwrap()));
    }
}

#[test]
fn custom_mods_folder() {
    let (dir, mut job) = fixture();
    let home = dir.path();
    let standard = home.join(".local/share/PengVIn/mods");
    assert_eq!(detect_mods(home, None), standard);
    let config = home.join(".config/PengVIn/config.toml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, "[title]\nmods = 'relative'").unwrap();
    assert_eq!(detect_mods(home, None), standard);
    fs::write(&config, "[title]\nmods = '~/custom mods'").unwrap();
    job.mods_root = detect_mods(home, None);
    assert_eq!(job.target(), home.join("custom mods/visf-pengvin"));
    let xdg = home.join("xdg");
    fs::create_dir_all(xdg.join("PengVIn")).unwrap();
    fs::write(xdg.join("PengVIn/config.toml"), "title.mods = '/mnt/mods'").unwrap();
    assert_eq!(detect_mods(home, Some(xdg)), Path::new("/mnt/mods"));
}

#[test]
fn browse_accepts_parent_and_mod_directory() {
    let (dir, mut job) = fixture();
    let root = dir.path().join("custom/mods");
    let target = root.join(MOD_ID);
    for picked in [&root, &target] {
        job.mods_root = selected_root(picked.clone());
        assert_eq!(job.target(), target);
        job.run(&mut |_| {}).unwrap();
        assert!(target.join("packs/demo/pack.json").is_file());
        assert!(root.join(".pengvin/config/visf-pengvin.toml").is_file());
        assert!(!target.join(MOD_ID).exists());
    }
}

#[test]
#[ignore = "requires VISF_TEST_GAME_DIR with local stock TTPF archives"]
fn patches_stock_archives_into_mod_overlays() {
    use sha2::{Digest, Sha256};

    let (_dir, mut j) = fixture();
    j.game = std::env::var_os("VISF_TEST_GAME_DIR").unwrap().into();
    let sources = [
        pester_ui_patcher::resolve_ttpf(&j.game),
        mandy_areola_patcher::resolve_ttpf(&j.game),
    ];
    let digest = |path: &Path| {
        let mut hash = Sha256::new();
        std::io::copy(&mut fs::File::open(path).unwrap(), &mut hash).unwrap();
        hash.finalize()
    };
    let before = sources.each_ref().map(|path| digest(path));
    let backups = sources
        .each_ref()
        .map(|path| pester_ui_patcher::backup_path_for(path).exists());
    j.selected = [true, true, true];
    j.run(&mut |_| {}).unwrap();
    let ui = j.target().join(UI_OVERLAY);
    let mandy = j.target().join(MANDY_OVERLAY);
    assert_eq!(
        pester_ui_patcher::inspect(&ui).state,
        pester_ui_patcher::PatchState::Patched
    );
    assert_eq!(
        mandy_areola_patcher::inspect(&mandy).state,
        mandy_areola_patcher::PatchState::Patched
    );
    j.selected = [true, true, false];
    j.run(&mut |_| {}).unwrap();
    assert!(ui.is_file() && !mandy.exists());
    j.selected = [true, false, false];
    j.run(&mut |_| {}).unwrap();
    assert!(!ui.exists());
    assert_eq!(sources.each_ref().map(|path| digest(path)), before);
    assert_eq!(
        sources
            .each_ref()
            .map(|path| pester_ui_patcher::backup_path_for(path).exists()),
        backups
    );
}
