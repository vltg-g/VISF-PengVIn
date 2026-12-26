# VISF-PengVIn Installer for Linux

Build with `cargo build --release --locked` in this directory. Both sibling patcher crates are linked into `target/release/visf-installer`. Run `cargo test --release` for isolated unit tests under /tmp.

After building the mod and installer in release mode, run `bash tools/package-release.sh OUTPUT_DIRECTORY` from the repository root to create the release ZIP and tar.gz. Both include `packaging/README.md` as `visf-pengvin/README.md`.

Place the executable beside the unpacked VISF-PengVIn v0.1.6-wip release folder. Its `packs/` directory contains 25 packs and 196 positions.

```
visf-installer
visf-pengvin/
  libvisf_pengvin.so
  mod.toml
  packs/
  README.md                 (Launcher mod card; optional for older bundles)
  config/visf-pengvin.toml  (optional)
```

The installer looks for the package in mod/, visf-pengvin/ and the executable directory, in that order. Close the game and check the detected path before installing. Both patches are off by default. Selected patches create copies in the installed mod’s `overlays/` directory (`ttdb_ui.ttpf` and `ttdb_peds_1_3.ttpf`) without modifying game files. Install / Update removes the corresponding overlay when a patch is unchecked.

After a fresh installation, enable VISF Intimacy in the PengVIn Launcher. The installer leaves all Launcher switches in .pengvin/state.toml as they are.

Updates merge package files into `visf-pengvin/` under PengVIn’s `[title]` → `mods` directory (default `~/.local/share/PengVIn/mods/`). Use **Mod folder → Browse...** to choose a different mods directory or its existing `visf-pengvin/` subfolder. Choose one of 13 languages in the dropdown (English is the default): Polski (0), English (1), Français (2), Deutsch (3), Italiano (4), Español (España) (5), Español (México) (6), Português (Brasil) (7), Русский (8), Japanese (9), Korean (10), Chinese Simplified (11) and Chinese Traditional (12). The installer checks for system Noto Sans CJK first, then uses `fc-list` to look for other CJK fonts. Languages with font support appear under their native names. If a font is missing, the entry uses a Latin name. Selecting it keeps the installer in English and shows a font tip with a copyable command on supported distributions. Restart the installer after adding the font.

Installing or updating the mod writes the selected index to `"intimacy.language"` in both `visf-pengvin/config/visf-pengvin.toml` and PengVIn’s active `.pengvin/config/visf-pengvin.toml`. Other settings and comments stay in their respective files. Existing config files and the Launcher’s settings record are backed up beside the originals with unique .bak names. PengVIn refreshes setting labels when the mod starts. Patch-only operations leave the language unchanged.

Operations run in sequence. A later failure does not roll back completed steps. Technical messages are in English.
