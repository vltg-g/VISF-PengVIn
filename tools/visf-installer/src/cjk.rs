use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId};
use std::{collections::HashMap, fs, path::Path, process::Command};
use visf_locales::Language;

const NOTO: [&str; 4] = [
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto/NotoSansCJK-Regular.ttc",
];

// Same order as the JP, KR, SC and TC faces in Noto Sans CJK.
const LANGUAGES: [(Language, &str, &str); 4] = [
    (Language::Japanese, "ja", "Japanese"),
    (Language::Korean, "ko", "Korean"),
    (Language::ChineseSimplified, "zh-cn", "Chinese (Simplified)"),
    (
        Language::ChineseTraditional,
        "zh-tw",
        "Chinese (Traditional)",
    ),
];

type Face = (String, u32);

#[derive(Clone, Default)]
pub struct Fonts {
    faces: [Option<Face>; 4],
}

fn parse_fc_list(output: &str) -> impl Iterator<Item = Face> + '_ {
    output.lines().filter_map(|line| {
        let (file, index) = line.split_once('\t')?;
        let path = Path::new(file);
        // Fontconfig also lists bitmap fonts and named variable-font instances.
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        if !path.is_absolute() || !matches!(ext.as_str(), "ttf" | "ttc" | "otf" | "otc") {
            return None;
        }
        Some((file.to_owned(), u32::from(index.parse::<u16>().ok()?)))
    })
}

fn fontconfig(tag: &str, usable: impl FnMut(&Face) -> bool) -> Option<Face> {
    let output = Command::new("fc-list")
        .args(["-f", "%{file}\t%{index}\n", &format!(":lang={tag}")])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_fc_list(std::str::from_utf8(&output.stdout).ok()?).find(usable)
}

fn slot(lang: Language) -> Option<usize> {
    LANGUAGES.iter().position(|&(l, _, _)| l == lang)
}

// Probe each distinct face once. egui panics on malformed data or an invalid
// collection index, so reject that candidate before updating the UI context.
fn add_face(defs: &mut FontDefinitions, path: &str, index: u32) -> Option<[bool; 4]> {
    let name = format!("{path}#{index}");
    let mut data = FontData::from_owned(fs::read(path).ok()?);
    data.index = index;
    let data = std::sync::Arc::new(data);
    let coverage = std::panic::catch_unwind(|| {
        let mut probe = FontDefinitions::empty();
        probe.font_data.insert(name.clone(), data.clone());
        probe
            .families
            .insert(FontFamily::Proportional, vec![name.clone()]);
        let fonts =
            egui::text::Fonts::new(1., 2048, egui::epaint::AlphaFromCoverage::Linear, probe);
        LANGUAGES.map(|(lang, _, _)| {
            fonts.has_glyphs(&FontId::proportional(15.), lang.catalog().language_name)
        })
    })
    .ok()?;
    if coverage.contains(&true) {
        defs.font_data.insert(name.clone(), data);
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            defs.families.entry(family).or_default().push(name.clone());
        }
    }
    Some(coverage)
}

impl Fonts {
    pub fn load(ctx: &egui::Context) -> Self {
        let mut defs = FontDefinitions::default();
        // Noto's JP face covers all four names. Keep the per-language indices
        // for detection but register only that one face with egui.
        let noto = NOTO
            .into_iter()
            .find_map(|path| add_face(&mut defs, path, 0).map(|coverage| (path, coverage)));
        let mut checked = HashMap::new();
        let faces = std::array::from_fn(|i| {
            if let Some((path, coverage)) = noto
                && coverage[i]
            {
                return Some((path.to_owned(), i as u32));
            }
            fontconfig(LANGUAGES[i].1, |face| {
                let coverage = checked
                    .entry(face.clone())
                    .or_insert_with(|| add_face(&mut defs, &face.0, face.1).unwrap_or_default());
                coverage[i]
            })
        });
        let fonts = Self { faces };
        if fonts.any_cjk() {
            ctx.set_fonts(defs);
        }
        fonts
    }

    pub fn any_cjk(&self) -> bool {
        self.faces.iter().any(Option::is_some)
    }

    pub fn has_cjk(&self, lang: Language) -> bool {
        slot(lang).is_some_and(|i| self.faces[i].is_some())
    }

    pub fn missing(&self, lang: Language) -> bool {
        slot(lang).is_some() && !self.has_cjk(lang)
    }

    pub fn name(&self, lang: Language) -> &'static str {
        if let Some(i) = slot(lang)
            && !self.has_cjk(lang)
        {
            return LANGUAGES[i].2;
        }
        lang.catalog().language_name
    }
}

pub fn install_command(release: &str) -> Option<&'static str> {
    let (mut id, mut like) = ("", "");
    for line in release.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim().trim_matches(['"', '\'']);
        match key.trim() {
            "ID" => id = value,
            "ID_LIKE" => like = value,
            _ => {}
        }
    }
    for distro in std::iter::once(id).chain(like.split_whitespace()) {
        match distro {
            "steamos" => return None,
            "arch" | "cachyos" | "manjaro" | "endeavouros" => {
                return Some("sudo pacman -S noto-fonts-cjk");
            }
            "debian" | "ubuntu" => return Some("sudo apt install fonts-noto-cjk"),
            "fedora" | "rhel" => return Some("sudo dnf install google-noto-sans-cjk-fonts"),
            "opensuse" | "opensuse-leap" | "opensuse-tumbleweed" | "suse" => {
                return Some("sudo zypper install noto-sans-cjk-fonts");
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fontconfig_output() {
        assert_eq!(parse_fc_list("").next(), None);
        let invalid = "garbage\n\t2\n/a.ttf\t-1\n/b.ttc\tx\n/c.pcf.gz\t0\n/d.otf\t65536";
        assert_eq!(parse_fc_list(invalid).next(), None);
        let lines = "bad\n/fonts/Noto Sans.ttc\t3\n/fonts/JP.otf\t0\n";
        assert_eq!(
            parse_fc_list(lines).collect::<Vec<_>>(),
            [
                ("/fonts/Noto Sans.ttc".into(), 3),
                ("/fonts/JP.otf".into(), 0)
            ]
        );
    }

    #[test]
    fn commands_by_distribution() {
        for (release, command) in [
            ("ID=arch", "sudo pacman -S noto-fonts-cjk"),
            ("ID=\"cachyos\"", "sudo pacman -S noto-fonts-cjk"),
            ("ID=debian", "sudo apt install fonts-noto-cjk"),
            ("ID='ubuntu'", "sudo apt install fonts-noto-cjk"),
            ("ID=fedora", "sudo dnf install google-noto-sans-cjk-fonts"),
            ("ID=opensuse", "sudo zypper install noto-sans-cjk-fonts"),
            (
                "ID_LIKE=\"other rhel\"\nID=other",
                "sudo dnf install google-noto-sans-cjk-fonts",
            ),
            (
                "ID=other\nID_LIKE='suse'",
                "sudo zypper install noto-sans-cjk-fonts",
            ),
        ] {
            assert_eq!(install_command(release), Some(command), "{release}");
        }
        for release in ["ID_LIKE=arch\nID=\"steamos\"", "ID=unknown", ""] {
            assert_eq!(install_command(release), None);
        }
    }

    #[test]
    fn names_and_hints_follow_each_language() {
        let mut fonts = Fonts::default();
        assert!(!fonts.any_cjk());
        assert_eq!(fonts.name(Language::Polish), "Polski");
        assert!(!fonts.missing(Language::Polish));
        for (i, (lang, latin, native)) in [
            (Language::Japanese, "Japanese", "日本語"),
            (Language::Korean, "Korean", "한국어"),
            (
                Language::ChineseSimplified,
                "Chinese (Simplified)",
                "简体中文",
            ),
            (
                Language::ChineseTraditional,
                "Chinese (Traditional)",
                "繁體中文",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(fonts.name(lang), latin);
            assert!(fonts.missing(lang));
            fonts.faces[i] = Some(("test.ttc".into(), i as u32));
            assert!(fonts.any_cjk());
            assert!(fonts.has_cjk(lang));
            assert_eq!(fonts.name(lang), native);
            assert!(!fonts.missing(lang));
        }
    }
}
