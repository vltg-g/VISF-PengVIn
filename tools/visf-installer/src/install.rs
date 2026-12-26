use anyhow::{Context, Result, bail, ensure};
use mandy_areola_patcher as mandy;
use pester_ui_patcher as pester;
use std::{
    fs,
    path::{Path, PathBuf},
};
use visf_locales::{LANGUAGE_KEY, Language};

pub(crate) const LIB: &str = "libvisf_pengvin.so";
pub(crate) const CFG: &str = "config/visf-pengvin.toml";
pub(crate) const MOD_ID: &str = "visf-pengvin";
pub(crate) const UI_OVERLAY: &str = "overlays/ttdb_ui.ttpf";
pub(crate) const MANDY_OVERLAY: &str = "overlays/ttdb_peds_1_3.ttpf";

pub fn detect(home: &Path, xdg: Option<PathBuf>) -> Option<PathBuf> {
    config_path(home, xdg, &["game"])
}

pub fn detect_mods(home: &Path, xdg: Option<PathBuf>) -> PathBuf {
    config_path(home, xdg, &["title", "mods"])
        .unwrap_or_else(|| home.join(".local/share/PengVIn/mods"))
}

// The picker accepts either the launcher's mods root or this mod's own directory.
pub fn selected_root(mut path: PathBuf) -> PathBuf {
    if path.ends_with(MOD_ID) {
        path.pop();
    }
    path
}

fn config_path(home: &Path, xdg: Option<PathBuf>, keys: &[&str]) -> Option<PathBuf> {
    xdg.filter(|p| p.is_absolute())
        .into_iter()
        .chain([home.join(".config")])
        .find_map(|dir| {
            let text = fs::read_to_string(dir.join("PengVIn/config.toml")).ok()?;
            let doc = toml_edit::Document::parse(&text).ok()?;
            let item = keys
                .iter()
                .try_fold(doc.as_item(), |item, key| item.get(*key))?;
            let path = Path::new(item.as_str()?);
            if let Ok(rest) = path.strip_prefix("~") {
                Some(home.join(rest))
            } else {
                path.is_absolute().then(|| path.to_owned())
            }
        })
}

#[derive(Clone)]
pub struct Job {
    pub game: PathBuf,
    pub mods_root: PathBuf,
    pub source: PathBuf,
    pub selected: [bool; 3],
    pub language: Language,
    pub cjk: crate::cjk::Fonts,
}

impl Job {
    // Keep the selected mod language even when the installer needs English labels.
    pub fn text(&self) -> &'static visf_locales::Catalog {
        if self.cjk.missing(self.language) {
            Language::English.catalog()
        } else {
            self.language.catalog()
        }
    }

    pub fn target(&self) -> PathBuf {
        self.mods_root.join(MOD_ID)
    }

    pub fn installed(&self) -> bool {
        let target = self.target();
        target.join(LIB).is_file() && target.join("mod.toml").is_file()
    }

    pub fn can_run(&self) -> bool {
        self.selected.contains(&true)
            || [UI_OVERLAY, MANDY_OVERLAY]
                .iter()
                .any(|path| self.target().join(path).is_file())
    }

    pub fn run(&self, log: &mut dyn FnMut(&str)) -> Result<()> {
        let text = self.text();
        let [install, ui, skin] = self.selected;
        ensure!(self.can_run(), text.installer_select_component);
        if ui || skin {
            ensure!(self.game.is_dir(), text.installer_choose_folder);
        }
        let a = pester::resolve_ttpf(&self.game);
        let b = mandy::resolve_ttpf(&self.game);
        for (enabled, file) in [(ui, &a), (skin, &b)] {
            ensure!(
                !enabled || file.is_file(),
                text.installer_missing_file(file.display())
            );
        }
        let target = self.target();
        for rel in [UI_OVERLAY, MANDY_OVERLAY] {
            validate_destination(&target, Path::new(rel))?;
        }
        if install {
            self.install(log)?;
        }
        for (enabled, rel) in [(ui, UI_OVERLAY), (skin, MANDY_OVERLAY)] {
            let out = target.join(rel);
            if !enabled && out.try_exists()? {
                fs::remove_file(&out).with_context(|| out.display().to_string())?;
                log(&format!("Removed {rel}"));
            }
        }
        if ui {
            log("Pester UI • ttdb_ui.ttpf");
            let out = target.join(UI_OVERLAY);
            let stage = overlay_stage(&out)?;
            pester::write_patched_copy(&a, stage.path(), &mut *log).map_err(anyhow::Error::msg)?;
            stage.persist(&out)?;
            log("Pester UI OK");
        }
        if skin {
            log("Mandy • ttdb_peds_1_3.ttpf");
            let out = target.join(MANDY_OVERLAY);
            let stage = overlay_stage(&out)?;
            mandy::write_patched_copy(&b, stage.path(), &mut *log).map_err(anyhow::Error::msg)?;
            stage.persist(&out)?;
            log("Mandy OK");
        }
        Ok(())
    }

    fn install(&self, log: &mut dyn FnMut(&str)) -> Result<()> {
        let text = self.text();
        let src = ["mod", MOD_ID, "."]
            .map(|p| self.source.join(p))
            .into_iter()
            .find(|p| {
                p.join(LIB).is_file() && p.join("mod.toml").is_file() && p.join("packs").is_dir()
            })
            .with_context(|| text.installer_missing_package(LIB, self.source.display()))?;
        fs::create_dir_all(&self.mods_root)
            .with_context(|| self.mods_root.display().to_string())?;
        let root = self.mods_root.canonicalize()?;
        let dest = root.join(MOD_ID);
        let src = src.canonicalize()?;
        ensure!(
            !dest.starts_with(&src) && !src.starts_with(&dest),
            text.installer_overlap
        );
        log(text.installer_preparing);
        let stage = tempfile::tempdir_in(&root)?;
        let mut files = Vec::new();
        for name in ["packs", "README.md", LIB, "mod.toml"] {
            if name == "README.md" && !src.join(name).try_exists()? {
                continue;
            }
            collect(&src, Path::new(name), &mut files)?;
        }
        ensure!(
            files.iter().any(|p| p.starts_with("packs")),
            text.installer_empty_packs
        );
        for rel in &files {
            let from = src.join(rel);
            let path = stage.path().join(rel);
            fs::create_dir_all(path.parent().context("Invalid package path")?)?;
            fs::copy(&from, &path).with_context(|| text.installer_copy_failed(from.display()))?;
            validate_destination(&dest, rel)?;
        }

        // PengVIn loads a flat table from the shared .pengvin/config directory.
        // Keep the mod-local copy in sync without mixing their other settings.
        let local = dest.join(CFG);
        let active = root.join(".pengvin").join(CFG);
        let schema = root.join(".pengvin/settings/visf-pengvin.toml");
        for path in [&local, &active, &schema] {
            validate_destination(&root, path.strip_prefix(&root)?)?;
        }
        let template = src.join(CFG);
        let local_source = if local.try_exists()? {
            &local
        } else {
            validate_destination(&src, Path::new(CFG))?;
            &template
        };
        let configs = [
            (&local, stage_config(stage.path(), local_source, self)?),
            (&active, stage_config(stage.path(), &active, self)?),
        ];
        for cfg in [&local, &active, &schema] {
            if cfg.try_exists()? {
                let mut backup = tempfile::Builder::new()
                    .prefix("visf-pengvin.toml.")
                    .suffix(".bak")
                    .tempfile_in(cfg.parent().context("Invalid config path")?)?;
                std::io::copy(&mut fs::File::open(&cfg)?, &mut backup)?;
                let (_, path) = backup.keep()?;
                log(&text.installer_backup(path.display()));
            }
        }
        for rel in files {
            let out = dest.join(&rel);
            fs::create_dir_all(out.parent().context("Invalid destination")?)?;
            fs::rename(stage.path().join(rel), &out)
                .with_context(|| text.installer_install_failed(out.display()))?;
        }
        for (path, staged) in configs {
            fs::create_dir_all(path.parent().context("Invalid config directory")?)?;
            staged
                .persist(path)
                .with_context(|| text.installer_install_failed(path.display()))?;
        }
        log("VISF-PengVIn OK");
        Ok(())
    }
}

fn overlay_stage(out: &Path) -> Result<tempfile::NamedTempFile> {
    let dir = out.parent().context("Invalid overlay path")?;
    fs::create_dir_all(dir)?;
    Ok(tempfile::NamedTempFile::new_in(dir)?)
}

fn collect(root: &Path, rel: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    let path = root.join(rel);
    let meta = fs::symlink_metadata(&path)?;
    if meta.is_dir() && rel.starts_with("packs") {
        for entry in fs::read_dir(path)? {
            collect(root, &rel.join(entry?.file_name()), files)?;
        }
    } else if meta.is_file() && rel != Path::new("packs") {
        files.push(rel.to_owned());
    } else {
        bail!("Invalid package entry: {}", path.display());
    }
    Ok(())
}

fn validate_destination(root: &Path, rel: &Path) -> Result<()> {
    for ancestor in rel.ancestors() {
        let path = root.join(ancestor);
        ensure!(
            !path.is_symlink(),
            "Refusing symbolic link: {}",
            path.display()
        );
        if path.try_exists()? {
            ensure!(
                if ancestor == rel {
                    path.is_file()
                } else {
                    path.is_dir()
                },
                "Conflicting path: {}",
                path.display()
            );
        }
    }
    Ok(())
}

fn stage_config(dir: &Path, source: &Path, job: &Job) -> Result<tempfile::NamedTempFile> {
    use std::io::Write;
    use toml_edit::{DocumentMut, Item, Value};

    let mut doc = if source.try_exists()? {
        fs::read_to_string(source)?
            .parse::<DocumentMut>()
            .with_context(|| job.text().installer_invalid_config(source.display()))?
    } else {
        DocumentMut::new()
    };

    let index = i64::from(job.language.index());
    let mut value = Value::from(index);
    if let Some(previous) = doc.get(LANGUAGE_KEY) {
        let old = previous
            .as_value()
            .context("Invalid intimacy.language setting")?;
        *value.decor_mut() = old.decor().clone();
    }
    doc[LANGUAGE_KEY] = Item::Value(value);
    let mut staged = tempfile::NamedTempFile::new_in(dir)?;
    write!(staged, "{doc}")?;
    Ok(staged)
}
