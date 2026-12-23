use crate::install::{CFG, Job, LIB, MOD_ID};
use anyhow::{Context, Result};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
use toml_edit::DocumentMut;
use zip::{ZipWriter, write::SimpleFileOptions};

pub fn export(job: &Job, home: &Path, log: &mut dyn FnMut(&str)) -> Result<()> {
    let user = env::var("USER").unwrap_or_default();
    let (path, url) = generate(job, home, &user)?;
    log(&url);
    log(&format!(
        "{}: {}",
        job.language.catalog().installer_report_saved,
        path.display()
    ));
    // Opening the form is optional. No log or archive is uploaded.
    let _ = std::thread::Builder::new().spawn(move || {
        let _ = Command::new("xdg-open").arg(url).status();
    });
    Ok(())
}

fn redact(text: &str, home: &Path, user: &str) -> String {
    let mut out = text.replace(home.to_string_lossy().as_ref(), "<HOME>");
    for name in [
        home.file_name().and_then(|n| n.to_str()).unwrap_or(""),
        user,
    ] {
        if name.is_empty() || name == "HOME" {
            continue;
        }
        // Avoid corrupting hashes and ordinary words for short login names.
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let mut masked = String::new();
        let mut start = 0;
        for (i, _) in out.match_indices(name) {
            let end = i + name.len();
            if !out[..i].ends_with(word) && !out[end..].starts_with(word) {
                masked.push_str(&out[start..i]);
                masked.push_str("<HOME>");
                start = end;
            }
        }
        masked.push_str(&out[start..]);
        out = masked;
    }
    out
}

fn manifest(path: &Path) -> Option<DocumentMut> {
    fs::read_to_string(path).ok()?.parse().ok()
}

fn version(doc: Option<&DocumentMut>) -> &str {
    doc.and_then(|d| d.get("version")?.as_str())
        .unwrap_or("unknown")
}

fn mods(root: &Path) -> (String, usize) {
    let state = manifest(&root.join(".pengvin/state.toml"));
    let switches = state
        .as_ref()
        .and_then(|d| d.get("enabled")?.as_table_like());
    let mut lines = Vec::new();
    let mut count = 0;
    if switches.is_none() {
        lines.push("No readable [enabled] overrides, using mod.toml defaults.".to_owned());
    }
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || !path.is_dir() {
            continue;
        }
        let doc = manifest(&path.join("mod.toml"));
        let enabled = switches
            .and_then(|t| t.get(&name)?.as_bool())
            .or_else(|| doc.as_ref()?.get("enabled")?.as_bool());
        if enabled == Some(true) && name != MOD_ID {
            count += 1;
        }
        let status = match enabled {
            Some(true) => "enabled",
            Some(false) => "disabled",
            None => "unknown",
        };
        lines.push(format!("{name} | {} | {status}", version(doc.as_ref())));
    }
    lines.sort();
    (lines.join("\n"), count)
}

fn pack_counts(root: &Path) -> (usize, usize) {
    let mut packs = 0;
    let mut animations = 0;
    let mut dirs = vec![root.to_owned()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if dir == root {
                    packs += 1;
                }
                dirs.push(entry.path());
            } else if kind.is_file() && entry.path().extension().is_some_and(|e| e == "panim") {
                animations += 1;
            }
        }
    }
    (packs, animations)
}

fn library(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    let size = io::copy(&mut file, &mut hash)?;
    Ok(format!("{size} bytes, SHA-256 {:x}", hash.finalize()))
}

fn patches(game: &Path) -> (String, String) {
    if !game.is_dir() {
        return (
            "Pester UI and Mandy texture: unknown (no game directory)".into(),
            String::new(),
        );
    }
    let ui = pester_ui_patcher::inspect(game);
    let skin = mandy_areola_patcher::inspect(game);
    (
        format!("Pester UI: {:?}, Mandy texture: {:?}", ui.state, skin.state),
        format!(
            "ttdb_ui.ttpf.bbc-orig: {} ({})\nttdb_peds_1_3.ttpf.bbc-orig: {} ({})",
            ui.backup_exists, ui.detail, skin.backup_exists, skin.detail
        ),
    )
}

fn tail(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    let start = file.metadata()?.len().saturating_sub(limit);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = vec![];
    file.take(limit).read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn logs(home: &Path) -> (String, String) {
    let mut files = vec![];
    for dir in [
        ".local/state/PengVIn",
        ".local/state/PengVIn/runs",
        ".local/state/PengVIn/logs",
        ".local/share/PengVIn",
        ".local/share/PengVIn/logs",
        ".cache/PengVIn/logs",
    ] {
        for entry in fs::read_dir(home.join(dir)).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "log")
                && let Ok(meta) = entry.metadata()
                && meta.is_file()
                && let Ok(time) = meta.modified()
            {
                files.push((time, path));
            }
        }
    }
    files.sort_unstable_by(|a, b| b.cmp(a));
    let mut remaining = 200 * 1024;
    let mut output = String::new();
    let mut hooks = None;
    for (_, path) in files.into_iter().take(8) {
        if remaining == 0 {
            break;
        }
        let kernel = path.to_string_lossy().ends_with(".kernel.log");
        let limit = if kernel {
            remaining.min(64 * 1024)
        } else {
            remaining
        };
        let Ok(bytes) = tail(&path, limit) else {
            continue;
        };
        if bytes.is_empty() {
            continue;
        }
        remaining -= bytes.len() as u64;
        let text = String::from_utf8_lossy(&bytes);
        // Only use a numeric VISF hook count from the most recent game log.
        if hooks.is_none() && !kernel {
            hooks = Some(
                text.lines()
                    .rev()
                    .find_map(|line| {
                        let (placed, total) = line
                            .split_once("intimacy: ")?
                            .1
                            .split_once(" hooks placed")?
                            .0
                            .split_once('/')?;
                        Some(format!(
                            "{}/{}",
                            placed.parse::<u32>().ok()?,
                            total.parse::<u32>().ok()?
                        ))
                    })
                    .unwrap_or_else(|| "unknown".into()),
            );
        }
        output.push_str(&format!("--- {} ---\n{text}\n", path.display()));
    }
    (output, hooks.unwrap_or_else(|| "unknown".into()))
}

fn issue_url(summary: &str) -> String {
    let body = utf8_percent_encode(summary, NON_ALPHANUMERIC);
    format!(
        "https://github.com/vltg-g/VISF-PengVIn/issues/new?template=bug_report.yml&title=%5BBug%5D%20VISF-PengVIn&body={body}&diagnostics={body}"
    )
}

pub(crate) fn generate(job: &Job, home: &Path, user: &str) -> Result<(PathBuf, String)> {
    let target = job.target();
    let doc = manifest(&target.join("mod.toml"));
    let version = version(doc.as_ref());
    let lib = library(&target.join(LIB)).unwrap_or_else(|e| format!("missing or unreadable ({e})"));
    let (packs, panims) = pack_counts(&target.join("packs"));
    let (list, others) = mods(&job.mods_root);
    let (patch, details) = patches(&job.game);
    let (logs, hooks) = logs(home);
    let clean = |s: &str| redact(s, home, user);
    let short: String = clean(version)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || ".-+_".contains(*c))
        .take(48)
        .collect();
    let summary = format!(
        "VISF {short}, packs: {packs}, other enabled mods: {others}, hooks (log): {hooks}, {patch}"
    );
    let warning = if others > 0 {
        "WARNING: Other enabled mods detected\n"
    } else {
        ""
    };
    let kernel =
        fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_else(|_| "unknown".into());
    let report = format!(
        "{warning}{summary}\nInstaller {} | OS {} {} | kernel {}\n\n\
        {LIB}: {lib}\nmod.toml: present={}, version={version}\npacks/: {packs} directories, {panims} .panim files\n\
        {details}\n\nMods (directory | version | status)\n{list}\n",
        env!("CARGO_PKG_VERSION"),
        env::consts::OS,
        env::consts::ARCH,
        kernel.trim(),
        target.join("mod.toml").is_file()
    );

    let downloads = home.join("Downloads");
    let mut tmp = tempfile::NamedTempFile::new_in(&downloads)
        .or_else(|_| tempfile::NamedTempFile::new_in(home))?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let path = tmp
        .path()
        .with_file_name(format!("visf-bug-report-{stamp}.zip"));
    let mut zip = ZipWriter::new(tmp.as_file_mut());
    let mut add = |name: &str, text: &str| -> Result<()> {
        zip.start_file(name, SimpleFileOptions::default())?;
        zip.write_all(clean(text).as_bytes())?;
        Ok(())
    };
    add("report.txt", &report)?;
    for (name, root) in [
        (CFG, target),
        (
            ".pengvin/config/visf-pengvin.toml",
            job.mods_root.join(".pengvin"),
        ),
    ] {
        let path = root.join(CFG);
        if path.symlink_metadata().is_ok_and(|m| m.is_file()) {
            add(
                name,
                &fs::read_to_string(&path).with_context(|| path.display().to_string())?,
            )?;
        }
    }
    if !logs.is_empty() {
        add("logs.txt", &logs)?;
    }
    zip.finish()?.sync_all()?;
    tmp.persist_noclobber(&path)?;
    Ok((path, issue_url(&summary)))
}
