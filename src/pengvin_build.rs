//! Shared PengVIn build identification for the menu and diagnostic report.
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) const SESSION_START: &str = "VISF_SESSION_START";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Channel {
    Stable,
    Nightly,
    #[default]
    Unknown,
}

#[derive(Debug)]
pub(super) struct Build {
    pub version: String,
    pub commit: Option<String>,
    explicit_nightly: bool,
}

pub(super) fn data_dir(home: &Path, xdg_data: Option<PathBuf>) -> PathBuf {
    xdg_data
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".local/share"))
        .join("PengVIn")
}

impl Build {
    pub fn from_line(line: &str) -> Option<Self> {
        if !line
            .split_whitespace()
            .any(|field| field.eq_ignore_ascii_case("PengVIn"))
        {
            return None;
        }
        let value = |key| {
            line.split_whitespace()
                .find_map(|field| field.strip_prefix(key))
                .map(|value| value.trim_matches(['"', '\'', ',', ';']))
                .filter(|value| !value.is_empty())
        };
        let version = value("version=")?;
        let commit = value("commit=").map(|value| value.trim_end_matches("(dirty)").to_owned());
        Some(Self {
            version: version.to_owned(),
            commit,
            explicit_nightly: explicit_nightly(line),
        })
    }

    #[allow(dead_code, reason = "Used by the installer report, not the menu")]
    pub fn mark_nightly(&mut self) {
        self.explicit_nightly = true;
    }

    pub fn channel(&self, data: &Path) -> Channel {
        if self.explicit_nightly {
            return Channel::Nightly;
        }
        let Some(commit) = self.commit.as_deref() else {
            return Channel::Unknown;
        };
        installed_channel(data, commit)
    }
}

// Only explicit PengVIn build/channel statements are evidence about the run.
pub(super) fn explicit_nightly(line: &str) -> bool {
    let mut fields = line.split_whitespace();
    if !fields.any(|field| field.eq_ignore_ascii_case("PengVIn")) {
        return false;
    }
    fields.any(|field| {
        let field = field
            .trim_matches(['"', '\'', ',', ';', '(', ')'])
            .to_ascii_lowercase();
        if let Some(version) = field.strip_prefix("version=") {
            return version.contains("nightly") || version.contains("unstable");
        }
        field.strip_prefix("channel=").is_some_and(|channel| {
            matches!(channel.trim_matches(['"', '\'']), "nightly" | "unstable")
        })
    })
}

fn installed_channel(data: &Path, commit: &str) -> Channel {
    if commit.is_empty() || !commit.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Channel::Unknown;
    }
    let mut found = None;
    for entry in fs::read_dir(data.join("versions"))
        .into_iter()
        .flatten()
        .flatten()
    {
        if !entry.file_name().to_string_lossy().starts_with(commit)
            || !entry.file_type().is_ok_and(|kind| kind.is_dir())
        {
            continue;
        }
        let channel = fs::read_to_string(entry.path().join("channel")).ok();
        let mut fields = channel.as_deref().unwrap_or_default().split_whitespace();
        let channel = match (fields.next(), fields.next(), fields.next()) {
            (Some("main"), Some(release), None) if release.starts_with(commit) => Channel::Stable,
            (Some("unstable"), Some(release), None) if release.starts_with(commit) => {
                Channel::Nightly
            }
            _ => Channel::Unknown,
        };
        if found.is_some_and(|previous| previous != channel) {
            return Channel::Unknown;
        }
        found = Some(channel);
    }
    found.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_parses_commit_and_dirty_suffix() {
        for suffix in ["", " (dirty)", "(dirty)"] {
            let build = Build::from_line(&format!("PengVIn version=0.3.3 commit=2a07e65b{suffix}"))
                .unwrap();
            assert_eq!(build.version, "0.3.3");
            assert_eq!(build.commit.as_deref(), Some("2a07e65b"));
        }
        assert!(Build::from_line("Other version=0.3.3 commit=2a07e65b").is_none());
        assert!(Build::from_line("PengVIn version=").is_none());
    }

    #[test]
    fn xdg_data_path_is_absolute_or_falls_back_to_home() {
        let home = Path::new("/home/example");
        assert_eq!(
            data_dir(home, Some(PathBuf::from("/custom/data"))),
            Path::new("/custom/data/PengVIn")
        );
        for xdg in [None, Some(PathBuf::from("relative"))] {
            assert_eq!(data_dir(home, xdg), home.join(".local/share/PengVIn"));
        }
    }

    #[test]
    fn explicit_nightly_overrides_missing_installation() {
        for line in [
            "PengVIn version=0.3.3-NIGHTLY",
            "PengVIn version=0.3.3 channel=unstable",
        ] {
            let build = Build::from_line(line).unwrap();
            assert_eq!(build.channel(Path::new("")), Channel::Nightly);
        }
    }

    #[test]
    fn explicit_nightly_ignores_log_prose() {
        assert!(!explicit_nightly("WARNING: PengVIn nightly is untested"));
    }

    #[test]
    fn channel_matches_logged_commit_only() {
        let data =
            std::env::temp_dir().join(format!("visf-pengvin-channel-{}", std::process::id()));
        let stable = data.join("versions/868b0c824a88-6f69a481");
        let nightly = data.join("versions/2a07e65b1234-abcdef01");
        let missing = data.join("versions/123456789abc-abcdef01");
        for path in [&stable, &nightly, &missing, &data.join("current")] {
            fs::create_dir_all(path).unwrap();
        }
        fs::write(
            stable.join("channel"),
            "main 868b0c824a88fde6517187d9b02a0397a2e3ffbc\n",
        )
        .unwrap();
        fs::write(
            nightly.join("channel"),
            "unstable 2a07e65b123456789abcdef0123456789abcdef0\n",
        )
        .unwrap();
        fs::write(data.join("current/channel"), "main abcdef01\n").unwrap();
        for (commit, expected) in [
            ("868b0c82", Channel::Stable),
            ("2a07e65b", Channel::Nightly),
            ("abcdef01", Channel::Unknown),
            ("12345678", Channel::Unknown),
        ] {
            let build =
                Build::from_line(&format!("PengVIn version=0.3.3 commit={commit}")).unwrap();
            assert_eq!(build.channel(&data), expected);
        }
        fs::write(nightly.join("channel"), "experimental 2a07e65b1234\n").unwrap();
        assert_eq!(installed_channel(&data, "2a07e65b"), Channel::Unknown);
        fs::remove_dir_all(data).unwrap();
    }
}
