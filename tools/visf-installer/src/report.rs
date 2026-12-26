#[path = "../../../src/pengvin_build.rs"]
mod pengvin_build;
use crate::install::{CFG, Job, LIB, MANDY_OVERLAY, MOD_ID, UI_OVERLAY};
use anyhow::{Context, Result};
use pengvin_build::{Build, Channel, data_dir, explicit_nightly};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, HashSet},
    env,
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::Ipv4Addr,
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
        job.text().installer_report_saved,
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

fn redact_game_path(text: &str, path: &Path, home: &Path) -> String {
    if !path.is_absolute() || path.parent().is_none() || path == home {
        return text.to_owned();
    }
    let path = path.to_string_lossy();
    let path = path.trim_end_matches('/');
    let mut redacted = String::new();
    let mut start = 0;
    for (index, _) in text.match_indices(path) {
        let end = index + path.len();
        if text[end..].is_empty()
            || text[end..].starts_with(|c: char| c.is_whitespace() || "/\"':,;)]}>".contains(c))
        {
            redacted.push_str(&text[start..index]);
            redacted.push_str("<GAME>");
            start = end;
        }
    }
    redacted.push_str(&text[start..]);
    redacted
}

fn redact_tokens(
    text: &str,
    separator: impl Fn(char) -> bool + Copy,
    replace: impl Fn(&str) -> Option<String>,
) -> String {
    let mut redacted = String::with_capacity(text.len());
    for part in text.split_inclusive(separator) {
        let token = part.trim_end_matches(separator);
        if let Some(replacement) = replace(token) {
            redacted.push_str(&replacement);
            redacted.push_str(&part[token.len()..]);
        } else {
            redacted.push_str(part);
        }
    }
    redacted
}

fn redact_network(line: &str) -> String {
    let line = redact_tokens(
        line,
        |c| !c.is_ascii_hexdigit() && c != ':' && c != '-',
        |token| {
            let delimiter = if token.contains(':') { ':' } else { '-' };
            let mut bytes = token.split(delimiter);
            let count = bytes.clone().count();
            // Netfilter can write the entire 14-byte Ethernet header in MAC=.
            (matches!(count, 6 | 14)
                && bytes.all(|byte| byte.len() == 2 && byte.bytes().all(|b| b.is_ascii_hexdigit())))
            .then(|| "<MAC>".into())
        },
    );
    let line = redact_tokens(
        &line,
        |c| !c.is_ascii_digit() && c != '.',
        |token| {
            let ip = token.trim_matches('.');
            ip.parse::<Ipv4Addr>().ok().filter(Ipv4Addr::is_private)?;
            let prefix = token.len() - token.trim_start_matches('.').len();
            Some(format!(
                "{}<IP>{}",
                &token[..prefix],
                &token[prefix + ip.len()..]
            ))
        },
    );
    redact_tokens(&line, char::is_whitespace, |token| {
        let (key, value) = token.split_once('=')?;
        let unquoted = value.trim_start_matches(['"', '\'']);
        let start = value.len() - unquoted.len();
        let iface = unquoted.trim_end_matches(['"', '\'', ',', ';', ')', ']', '}']);
        (!iface.is_empty()
            && matches!(
                key,
                "IN" | "OUT" | "PHYSIN" | "PHYSOUT" | "IFACE" | "iface" | "interface"
            ))
        .then(|| {
            format!(
                "{key}={}<IFACE>{}",
                &value[..start],
                &value[start + iface.len()..]
            )
        })
    })
}

fn redact_kernel(line: &str) -> String {
    let Some((prefix, message)) = line.split_once(" kernel:") else {
        return line.to_owned();
    };
    let prefix = prefix.trim_end();
    let host = prefix.split_whitespace().next_back().unwrap_or_default();
    let prefix = &prefix[..prefix.len() - host.len()];
    let mut line = if !host.is_empty() && !host.contains([':', ']']) {
        format!("{prefix}<HOST> kernel:")
    } else {
        format!("{prefix}{host} kernel:")
    };
    // Link and rename messages can carry the interface outside netfilter's key=value fields.
    if let Some((device, event)) = message.rsplit_once(": ")
        && (event.to_ascii_lowercase().starts_with("link ") || event.starts_with("renamed from "))
        && let Some(iface) = device.split_whitespace().next_back()
    {
        line.push_str(&device[..device.len() - iface.len()]);
        line.push_str("<IFACE>: ");
        if let Some(old) = event.strip_prefix("renamed from ") {
            line.push_str("renamed from <IFACE>");
            line.push_str(old.find(char::is_whitespace).map_or("", |i| &old[i..]));
        } else {
            line.push_str(event);
        }
    } else {
        line.push_str(message);
    }
    line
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

fn patches(target: &Path) -> (String, String) {
    let ui = target.join(UI_OVERLAY);
    let skin = target.join(MANDY_OVERLAY);
    let ui_present = ui.is_file();
    let skin_present = skin.is_file();
    let ui_state = ui_present.then(|| format!("{:?}", pester_ui_patcher::inspect(&ui).state));
    // The host registers the overlay by path. The patcher only recognizes known textures.
    let skin_state = if skin_present {
        use mandy_areola_patcher::PatchState;
        let inspection = mandy_areola_patcher::inspect(&skin);
        match inspection.state {
            PatchState::Patched => "present (patched)",
            PatchState::Stock => "present (stock)",
            PatchState::Unknown if inspection.mip0_sha256.is_some() => {
                "present (unrecognized texture)"
            }
            PatchState::Unknown => "present (inspection failed)",
            PatchState::NotFound => "absent",
        }
    } else {
        "absent"
    };
    (
        format!(
            "Pester UI overlay: {}, Mandy texture overlay: {}",
            ui_state.as_deref().unwrap_or("absent"),
            skin_state
        ),
        format!("overlays/ttdb_ui.ttpf: {ui_present}\noverlays/ttdb_peds_1_3.ttpf: {skin_present}"),
    )
}

fn tail(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    // Read one extra byte so the excerpt can start on a full line.
    let start = file.metadata()?.len().saturating_sub(limit + 1);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = vec![];
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        let start = bytes
            .iter()
            .position(|&b| b == b'\n')
            .map_or(bytes.len(), |i| i + 1);
        bytes.drain(..start);
    }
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
    build: Option<Build>,
    explicit_nightly: bool,
    game_build: Option<String>,
    hooks: Option<(u32, u32)>,
}

fn log_value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split_whitespace()
        .find_map(|field| field.strip_prefix(key))
        .map(|value| value.trim_matches(['"', '\'', ',', ';']))
        .filter(|value| !value.is_empty())
}

fn hook_count(line: &str, mod_log: bool) -> Option<(u32, u32)> {
    let count = if let Some((_, rest)) = line.split_once("intimacy hooks placed:") {
        rest.split_whitespace().next()?
    } else {
        let (prefix, _) = line.split_once(" hooks placed")?;
        let count = prefix.split_whitespace().next_back()?;
        let context = prefix.strip_suffix(count)?;
        if !mod_log
            && !context
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .any(|word| word == "intimacy")
        {
            return None;
        }
        count
    };
    let (placed, total) = count.split_once('/')?;
    Some((placed.parse().ok()?, total.parse().ok()?))
}

fn session_hooks(log: impl BufRead) -> io::Result<Option<(u32, u32)>> {
    let mut hooks = None;
    for line in log.split(b'\n') {
        let bytes = line?;
        let line = String::from_utf8_lossy(&bytes);
        if line
            .split_whitespace()
            .any(|field| field == pengvin_build::SESSION_START)
        {
            hooks = None;
        } else if let Some(count) = hook_count(&line.to_ascii_lowercase(), true) {
            hooks = Some(count);
        }
    }
    Ok(hooks)
}

impl LogDetails {
    fn observe(&mut self, line: &str, lower: &str) {
        if self.build.is_none() {
            self.build = Build::from_line(line);
        }
        self.explicit_nightly |= explicit_nightly(line);
        if self.explicit_nightly
            && let Some(build) = &mut self.build
        {
            build.mark_nightly();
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
        if let Some(count) = hook_count(lower, false) {
            self.hooks = Some(count);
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
    clean: &impl Fn(&str) -> String,
) -> io::Result<(String, LogDetails)> {
    const SECTIONS: [&str; 3] = ["--- HEAD ---\n", "--- FILTERED ---\n", "--- TAIL ---\n"];
    let headings_len = SECTIONS.iter().map(|section| section.len()).sum();
    let budget = limit.saturating_sub(headings_len);
    let tail_limit = budget / 3;
    let bytes = tail(path, tail_limit as u64)?;
    let tail = String::from_utf8_lossy(&bytes);
    let tail_lines: Vec<_> = tail.lines().rev().take(LOG_LINES).collect();
    let mut tail_text = String::new();
    for line in tail_lines.into_iter().rev() {
        append_line(&mut tail_text, &redact_network(&clean(line)), tail_limit);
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
        let in_filtered = matches && !spam && !seen.contains(line.as_ref());
        if in_head || in_filtered {
            let redacted = redact_network(&clean(&line));
            if in_head {
                append_line(&mut head, &redacted, budget / 2);
            }
            if in_filtered && append_line(&mut filtered, &redacted, filter_limit) {
                seen.insert(line.to_string());
            }
        }
        if in_head || (matches && !spam) || lower.contains("game_build=") || explicit_nightly(&line)
        {
            details.observe(&line, &lower);
        }
        if lower.contains("failed to hook") || lower.contains("hook_bytes_differ") {
            failures.insert(line.into_owned());
        }
    }

    if limit < headings_len {
        return Ok((String::new(), details));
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

fn logs(
    home: &Path,
    xdg_state: Option<PathBuf>,
    clean: &impl Fn(&str) -> String,
) -> (String, LogDetails, BTreeSet<String>) {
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
        let header = clean(&format!("--- {} ---\n", path.display()));
        let Some(limit) = limit.checked_sub(header.len() + 1) else {
            continue;
        };
        let excerpt = if kernel {
            let kernel_limit = limit.min(KERNEL_LIMIT);
            let Ok(bytes) = tail(&path, kernel_limit as u64) else {
                continue;
            };
            let mut excerpt = String::new();
            for line in String::from_utf8_lossy(&bytes).lines() {
                if !line.contains("UFW BLOCK") {
                    let redacted = redact_network(&clean(&redact_kernel(line)));
                    append_line(&mut excerpt, &redacted, kernel_limit);
                }
            }
            excerpt
        } else {
            let Ok((text, details)) = scan_log(&path, limit, &mut failures, clean) else {
                continue;
            };
            hooks = hooks.or(details.hooks);
            if (build
                .as_ref()
                .is_none_or(|previous: &LogDetails| previous.build.is_none())
                && details.build.is_some())
                || (build.is_none() && details.game_build.is_some())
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

fn xdg_download_dir(home: &Path) -> Option<PathBuf> {
    let config = fs::read_to_string(home.join(".config/user-dirs.dirs")).ok()?;
    let value = config.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "XDG_DOWNLOAD_DIR").then(|| value.trim())
    })?;
    let value = value.strip_prefix('"')?.strip_suffix('"')?;
    let relative = value.strip_prefix("$HOME/");
    let mut chars = relative.unwrap_or(value).chars();
    let mut path = String::new();
    while let Some(c) = chars.next() {
        path.push(if c == '\\' { chars.next()? } else { c });
    }
    let path = if relative.is_some() {
        home.join(path.trim_start_matches('/'))
    } else {
        PathBuf::from(path)
    };
    // XDG uses $HOME/ to mark a disabled directory.
    (path.is_absolute() && path != home).then_some(path)
}

fn pengvin_compatibility(version: &str, channel: Channel) -> String {
    if channel == Channel::Nightly {
        return format!(
            "Nightly is a moving target. Tested builds work with ABI 1.8, but future commits may break compatibility.\nPengVIn {version} (nightly)"
        );
    }
    if channel == Channel::Unknown {
        return format!(
            "WARNING: unsupported PengVIn build (PengVIn 0.3.2+ stable required)\nPengVIn {version} (unknown channel)"
        );
    }
    let base = version.split(['-', '+']).next().unwrap_or(version);
    let mut parts = base.split('.').map(str::parse::<u64>);
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(Ok(0)), Some(Ok(3)), Some(Ok(2 | 3)), None) => {
            format!("PengVIn {version} (compatible)")
        }
        (Some(Ok(major)), Some(Ok(minor)), Some(Ok(patch)), None)
            if (major, minor, patch) > (0, 3, 3) =>
        {
            format!("PengVIn {version} (newer than tested; 0.3.2+ required)")
        }
        _ => format!(
            "WARNING: unsupported PengVIn build (PengVIn 0.3.2+ stable required)\nPengVIn {version}"
        ),
    }
}

pub(crate) fn generate(job: &Job, home: &Path, user: &str) -> Result<(PathBuf, String)> {
    let target = job.target();
    let doc = manifest(&target.join("mod.toml"));
    let version = version(doc.as_ref());
    let lib = library(&target.join(LIB)).unwrap_or_else(|e| format!("missing or unreadable ({e})"));
    let (packs, panims) = pack_counts(&target.join("packs"));
    let (list, others, conflicts) = mods(&job.mods_root);
    let (patch, details) = patches(&target);
    let xdg_state = env::var_os("XDG_STATE_HOME").map(PathBuf::from);
    let resolved_game = job
        .game
        .canonicalize()
        .ok()
        .filter(|path| path != &job.game);
    let clean = |s: &str| {
        let text = redact_game_path(s, &job.game, home);
        let text = match &resolved_game {
            Some(path) => redact_game_path(&text, path, home),
            None => text,
        };
        redact(&text, home, user)
    };
    let (logs, log_details, failures) = logs(home, xdg_state, &clean);
    let mod_log = job.mods_root.join(".pengvin/logs/visf-pengvin.log");
    // A session without a count must never inherit hooks from an older game log.
    let count = match File::open(mod_log) {
        Ok(file) => session_hooks(BufReader::new(file)).ok().flatten(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => log_details.hooks,
        Err(_) => None,
    };
    let hooks = count.map_or_else(
        || "unavailable (no count in logs)".into(),
        |(placed, total)| format!("{placed}/{total}"),
    );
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
    let conflict_status = if conflicts.is_empty() {
        "Known conflicts enabled: none\n".to_owned()
    } else {
        format!("CONFLICTING MODS ENABLED: {}\n", conflicts.join(", "))
    };
    let build = log_details.build.as_ref();
    let data = data_dir(home, env::var_os("XDG_DATA_HOME").map(PathBuf::from));
    let pengvin_version = build.map_or("unknown", |build| build.version.as_str());
    let channel = build.map_or(Channel::Unknown, |build| build.channel(&data));
    let compatibility = pengvin_compatibility(pengvin_version, channel);
    let commit = build
        .and_then(|build| build.commit.as_deref())
        .unwrap_or("unknown");
    let game_build = log_details.game_build.as_deref().unwrap_or("unknown");
    let failures = failures
        .iter()
        .map(|line| redact_network(&clean(line)))
        .collect::<Vec<_>>()
        .join("\n");
    let kernel =
        fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_else(|_| "unknown".into());
    let report = format!(
        "{conflict_status}{warning}{summary}\nInstaller {} | OS {} {} | kernel {}\n\n\
        {LIB}: {lib}\nmod.toml: present={}, version={version}\npacks/: {packs} directories, {panims} .panim files\n\
        {details}\n\nPengVIn & Hooks\n{compatibility} commit={commit}\nGame build: {game_build}\nIntimacy hooks placed: {hooks}\n{failures}\n\nMods (directory | version | status)\n{list}\n",
        env!("CARGO_PKG_VERSION"),
        env::consts::OS,
        env::consts::ARCH,
        kernel.trim(),
        target.join("mod.toml").is_file()
    );

    let mut tmp = xdg_download_dir(home)
        .into_iter()
        .chain([home.join("Downloads"), home.join("Pobrane")])
        .find_map(|dir| tempfile::NamedTempFile::new_in(dir).ok())
        .map_or_else(|| tempfile::NamedTempFile::new_in(home), Ok)?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let path = tmp
        .path()
        .with_file_name(format!("visf-bug-report-{stamp}.zip"));
    let mut zip = ZipWriter::new(tmp.as_file_mut());
    let mut add = |name: &str, text: &str| -> Result<()> {
        zip.start_file(name, SimpleFileOptions::default())?;
        zip.write_all(text.as_bytes())?;
        Ok(())
    };
    add("report.txt", &clean(&report))?;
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
                &clean(&fs::read_to_string(&path).with_context(|| path.display().to_string())?),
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
    fn only_latest_session_supplies_hooks() {
        let old = "[INFO] [intimacy] intimacy: 46/46 hooks placed + pad=true\n";
        let start = "[INFO] VISF_SESSION_START utc_unix=1798300000 pid=42\n";
        let parse = |s: &str| session_hooks(s.as_bytes()).unwrap();
        assert_eq!(parse(&format!("{old}{start}")), None);
        for separator in ["", start] {
            assert_eq!(
                parse(&format!("{old}{separator}45/46 hooks placed\n")),
                Some((45, 46))
            );
        }
    }

    #[test]
    fn mandy_presence_is_independent_of_texture_recognition() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            patches(dir.path())
                .0
                .contains("Mandy texture overlay: absent")
        );
        let path = dir.path().join(MANDY_OVERLAY);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"invalid archive").unwrap();
        assert!(
            patches(dir.path())
                .0
                .contains("Mandy texture overlay: present (inspection failed)")
        );
    }

    #[test]
    fn pengvin_compatibility_distinguishes_tested_newer_and_unsupported_builds() {
        for version in [
            "0.3.2",
            "0.3.3",
            "0.3.2-hotfix",
            "0.3.3-hotfix",
            "0.3.3-hotfix.1",
            "0.3.3+868b0c82",
        ] {
            assert_eq!(
                pengvin_compatibility(version, Channel::Stable),
                format!("PengVIn {version} (compatible)")
            );
        }
        for version in ["0.3.4", "0.3.10", "0.4.0", "1.0.0", "0.3.4-hotfix"] {
            assert_eq!(
                pengvin_compatibility(version, Channel::Stable),
                format!("PengVIn {version} (newer than tested; 0.3.2+ required)")
            );
        }
        for version in ["0.2.99", "0.3.0", "0.3.1", "unknown", "0.3", "0.3.2.1"] {
            assert_eq!(
                pengvin_compatibility(version, Channel::Stable),
                format!(
                    "WARNING: unsupported PengVIn build (PengVIn 0.3.2+ stable required)\nPengVIn {version}"
                )
            );
        }
    }

    #[test]
    fn log_details_preserve_pengvin_version_suffixes() {
        for version in [
            "0.3.2-hotfix",
            "0.3.3-hotfix",
            "0.3.3-hotfix.1",
            "0.3.3+868b0c82",
            "0.3.4-hotfix",
            "0.3.3-nightly",
            "0.3.3-NIGHTLY",
        ] {
            let mut details = LogDetails::default();
            let line = format!("PengVIn version={version} commit=868b0c82");
            details.observe(&line, &line.to_ascii_lowercase());
            let build = details.build.unwrap();
            assert_eq!(build.version, version);
            assert_eq!(build.commit.as_deref(), Some("868b0c82"));
        }
    }

    #[test]
    fn explicit_channel_message_can_follow_the_banner() {
        let mut details = LogDetails::default();
        for line in [
            "PengVIn version=0.3.3 commit=2a07e65b (dirty)",
            "PengVIn channel=unstable",
        ] {
            details.observe(line, &line.to_ascii_lowercase());
        }
        let build = details.build.unwrap();
        assert_eq!(build.commit.as_deref(), Some("2a07e65b"));
        assert_eq!(build.channel(Path::new("")), Channel::Nightly);
        assert!(pengvin_compatibility(&build.version, Channel::Nightly).contains("(nightly)"));
        assert!(
            pengvin_compatibility(&build.version, Channel::Unknown).contains("unknown channel")
        );
    }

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
