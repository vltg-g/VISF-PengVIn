use crate::install::{CFG, Job, LIB, MOD_ID};
use anyhow::{Context, Result};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, HashSet},
    env,
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write},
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

const CONFLICTING_MODS: [&str; 4] = ["vise", "vicehook", "kerosene", "villain"];

fn mods(root: &Path) -> (String, usize, Vec<String>) {
    let state = manifest(&root.join(".pengvin/state.toml"));
    let switches = state
        .as_ref()
        .and_then(|d| d.get("enabled")?.as_table_like());
    let mut lines = Vec::new();
    let mut count = 0;
    let mut conflicts = Vec::new();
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
            if CONFLICTING_MODS
                .iter()
                .any(|id| name.eq_ignore_ascii_case(id))
            {
                conflicts.push(name.clone());
            }
        }
        let status = match enabled {
            Some(true) => "enabled",
            Some(false) => "disabled",
            None => "unknown",
        };
        lines.push(format!("{name} | {} | {status}", version(doc.as_ref())));
    }
    lines.sort();
    conflicts.sort_unstable();
    (lines.join("\n"), count, conflicts)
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

const LOG_LINES: usize = 150;
const LOG_LIMIT: usize = 256 * 1024;
const KERNEL_LIMIT: usize = 64 * 1024;
const LOG_TERMS: [&str; 14] = [
    "error",
    "warn",
    "fatal",
    "[seh]",
    "panic",
    "hook_",
    "detour",
    "failed to hook",
    "intimacy",
    "visf",
    "script_hook",
    "watchdog",
    "version=",
    "commit=",
];

#[derive(Default)]
struct LogDetails {
    version: Option<String>,
    commit: Option<String>,
    game_build: Option<String>,
    hooks: Option<(u32, u32)>,
}

fn log_value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split_whitespace()
        .find_map(|field| field.strip_prefix(key))
        .map(|value| value.trim_matches(['"', '\'', ',', ';']))
        .filter(|value| !value.is_empty())
}

impl LogDetails {
    fn observe(&mut self, line: &str, lower: &str) {
        let commit = log_value(line, "commit=");
        if lower.contains("pengvin") || commit.is_some() || lower.starts_with("version=") {
            if self.version.is_none() {
                self.version = log_value(line, "version=").map(str::to_owned);
            }
            if self.commit.is_none() {
                self.commit = commit.map(str::to_owned);
            }
        }
        if self.game_build.is_none() {
            // PengVIn's startup banner prints a build label followed by the executable hash.
            self.game_build = ["game build", "build"]
                .into_iter()
                .find_map(|label| {
                    let rest = lower.strip_prefix(label)?;
                    rest.starts_with([' ', '\t', ':', '='])
                        .then(|| line[label.len()..].trim_start_matches([' ', '\t', ':', '=']))
                })
                .or_else(|| log_value(line, "game_build="))
                .filter(|build| !build.is_empty())
                .map(str::to_owned);
        }
        if let Some((placed, total)) = lower
            .split_once("intimacy: ")
            .and_then(|(_, message)| message.split_once(" hooks placed"))
            .and_then(|(count, _)| count.split_whitespace().last())
            .and_then(|count| count.split_once('/'))
            .and_then(|(placed, total)| Some((placed.parse().ok()?, total.parse().ok()?)))
        {
            self.hooks = Some((placed, total));
        }
    }
}

fn log_paths(home: &Path, xdg_state: Option<PathBuf>) -> Vec<(PathBuf, bool)> {
    let state_dirs = xdg_state
        .filter(|p| p.is_absolute())
        .into_iter()
        .chain([home.join(".local/state")])
        .flat_map(|dir| ["PengVIn", "PengVIn/runs", "PengVIn/logs"].map(|subdir| dir.join(subdir)));
    let other_dirs = [
        ".local/share/PengVIn",
        ".local/share/PengVIn/logs",
        ".cache/PengVIn/logs",
    ];
    let mut files = Vec::new();
    for dir in state_dirs.chain(other_dirs.map(|dir| home.join(dir))) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "log")
                && let Ok(target) = path.canonicalize()
                && let Ok(meta) = target.metadata()
                && meta.is_file()
                && meta.len() > 0
                && let Ok(time) = meta.modified()
            {
                files.push((time, path == target, path, target));
            }
        }
    }
    files.sort_unstable_by(|a, b| b.cmp(a));
    let mut seen = HashSet::new();
    files
        .into_iter()
        .filter_map(|(_, _, path, target)| {
            seen.insert(target).then(|| {
                let kernel = path.to_string_lossy().ends_with(".kernel.log");
                (path, kernel)
            })
        })
        .take(8)
        .collect()
}

fn append_line(output: &mut String, line: &str, limit: usize) -> bool {
    if line.len() >= limit.saturating_sub(output.len()) {
        return false;
    }
    output.push_str(line);
    output.push('\n');
    true
}

fn scan_log(
    path: &Path,
    limit: usize,
    failures: &mut BTreeSet<String>,
) -> io::Result<(String, LogDetails)> {
    const SECTIONS: [&str; 3] = ["--- HEAD ---\n", "--- FILTERED ---\n", "--- TAIL ---\n"];
    let budget = limit.saturating_sub(SECTIONS.iter().map(|section| section.len()).sum());
    let tail_limit = budget / 3;
    // Read one extra byte to tell whether the excerpt starts on a line boundary.
    let bytes = tail(path, tail_limit as u64 + 1)?;
    let bytes = if bytes.len() > tail_limit {
        bytes
            .splitn(2, |&byte| byte == b'\n')
            .nth(1)
            .unwrap_or_default()
    } else {
        &bytes
    };
    let tail = String::from_utf8_lossy(bytes);
    let tail_lines: Vec<_> = tail.lines().rev().take(LOG_LINES).collect();
    let mut tail_text = String::new();
    for line in tail_lines.into_iter().rev() {
        append_line(&mut tail_text, line, tail_limit);
    }

    let mut details = LogDetails::default();
    let mut head = String::new();
    let mut filtered = String::new();
    let mut seen = HashSet::new();
    let filter_limit = budget - tail_text.len();
    for (index, line) in BufReader::new(File::open(path)?).split(b'\n').enumerate() {
        let bytes = line?;
        let line = String::from_utf8_lossy(bytes.strip_suffix(b"\r").unwrap_or(&bytes));
        let lower = line.to_ascii_lowercase();
        let in_head = index < LOG_LINES;
        let matches = LOG_TERMS.iter().any(|term| lower.contains(term));
        let spam = lower.contains("stream_pager::vram") || lower.contains("presentx");
        if in_head {
            append_line(&mut head, &line, budget / 2);
        }
        if matches
            && !spam
            && !seen.contains(line.as_ref())
            && append_line(&mut filtered, &line, filter_limit)
        {
            seen.insert(line.to_string());
        }
        if in_head || (matches && !spam) || lower.contains("game_build=") {
            details.observe(&line, &lower);
        }
        if lower.contains("failed to hook") || lower.contains("hook_bytes_differ") {
            failures.insert(line.into_owned());
        }
    }

    let mut text = String::from(SECTIONS[0]);
    text.push_str(&head);
    text.push_str(SECTIONS[1]);
    let filter_end = (filter_limit - head.len()).min(filtered.len());
    if let Some(end) = filtered.as_bytes()[..filter_end]
        .iter()
        .rposition(|&b| b == b'\n')
    {
        text.push_str(&filtered[..=end]);
    }
    text.push_str(SECTIONS[2]);
    text.push_str(&tail_text);
    Ok((text, details))
}

fn logs(home: &Path, xdg_state: Option<PathBuf>) -> (String, LogDetails, BTreeSet<String>) {
    let files = log_paths(home, xdg_state);
    let mut output = String::new();
    let mut build = None;
    let mut hooks = None;
    let mut failures = BTreeSet::new();
    // Game logs need space for three sections. Redistribute unused space to later files.
    let weight = |kernel| if kernel { 1 } else { 3 };
    let mut total_weight: usize = files.iter().map(|&(_, kernel)| weight(kernel)).sum();
    for (path, kernel) in files {
        let limit = (LOG_LIMIT - output.len()) * weight(kernel) / total_weight;
        total_weight -= weight(kernel);
        let header = format!("--- {} ---\n", path.display());
        let Some(limit) = limit.checked_sub(header.len() + 1) else {
            continue;
        };
        let excerpt = if kernel {
            let Ok(bytes) = tail(&path, limit.min(KERNEL_LIMIT) as u64) else {
                continue;
            };
            let text = String::from_utf8_lossy(&bytes);
            let end = text.floor_char_boundary(text.len().min(limit.min(KERNEL_LIMIT)));
            text[..end].to_owned()
        } else {
            let Ok((text, details)) = scan_log(&path, limit, &mut failures) else {
                continue;
            };
            hooks = hooks.or(details.hooks);
            if build.is_none()
                && (details.version.is_some()
                    || details.commit.is_some()
                    || details.game_build.is_some())
            {
                build = Some(details);
            }
            text
        };
        output.push_str(&header);
        output.push_str(&excerpt);
        output.push('\n');
    }
    let mut details = build.unwrap_or_default();
    details.hooks = hooks;
    (output, details, failures)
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
    let (list, others, conflicts) = mods(&job.mods_root);
    let (patch, details) = patches(&job.game);
    let xdg_state = env::var_os("XDG_STATE_HOME").map(PathBuf::from);
    let (logs, log_details, failures) = logs(home, xdg_state);
    let hooks = log_details.hooks.map_or_else(
        || "unknown".into(),
        |(placed, total)| format!("{placed}/{total}"),
    );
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
    let conflict_warning = if conflicts.is_empty() {
        String::new()
    } else {
        format!("CONFLICTING MODS ENABLED: {}\n", conflicts.join(", "))
    };
    let pengvin_version = log_details.version.as_deref().unwrap_or("unknown");
    let unsupported = if log_details
        .version
        .as_deref()
        .is_some_and(|version| version != "0.3.1")
    {
        "WARNING: unsupported PengVIn build\n"
    } else {
        ""
    };
    let commit = log_details.commit.as_deref().unwrap_or("unknown");
    let game_build = log_details.game_build.as_deref().unwrap_or("unknown");
    let failures = failures.into_iter().collect::<Vec<_>>().join("\n");
    let kernel =
        fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_else(|_| "unknown".into());
    let report = format!(
        "{conflict_warning}{warning}{summary}\nInstaller {} | OS {} {} | kernel {}\n\n\
        {LIB}: {lib}\nmod.toml: present={}, version={version}\npacks/: {packs} directories, {panims} .panim files\n\
        {details}\n\nPengVIn & Hooks\n{unsupported}PengVIn version={pengvin_version} commit={commit}\nGame build: {game_build}\nIntimacy hooks placed: {hooks}\n{failures}\n\nMods (directory | version | status)\n{list}\n",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_nonempty_logs_in_absolute_xdg_and_default_state_directories() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let xdg = temp.path().join("state");
        let mut expected = Vec::new();
        for state in [&xdg, &home.join(".local/state")] {
            for subdir in ["PengVIn", "PengVIn/runs", "PengVIn/logs"] {
                let dir = state.join(subdir);
                fs::create_dir_all(&dir).unwrap();
                let log = dir.join("run.log");
                fs::write(&log, "game log\n").unwrap();
                fs::write(dir.join("empty.log"), "").unwrap();
                expected.push((log, false));
            }
        }
        let mut paths = log_paths(&home, Some(xdg));
        paths.sort_unstable();
        expected.sort_unstable();
        assert_eq!(paths, expected);
        let paths = log_paths(&home, Some(PathBuf::from("relative")));
        assert_eq!(paths.len(), 3);
        assert!(paths.iter().all(|(path, _)| path.starts_with(&home)));
    }
}
