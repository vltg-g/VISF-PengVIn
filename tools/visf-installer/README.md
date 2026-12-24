# VISF-PengVIn Installer for Linux

Build with `cargo build --release --locked` in this directory. Both sibling patcher crates are linked into `target/release/visf-installer`. Run `cargo test --release` for isolated unit tests under /tmp.

Place the executable beside the unpacked VISF-PengVIn v0.1.5-wip release folder. Its `packs/` directory contains 25 packs and 196 positions.

```
visf-installer
visf-pengvin/
  libvisf_pengvin.so
  mod.toml
  packs/
  README.md                 (optional)
  config/visf-pengvin.toml  (optional)
```

The installer looks for the package in mod/, visf-pengvin/ and the executable directory, in that order. Close the game and check the detected path before installing. Both patches are off by default. Selected patches create copies in the installed mod’s `overlays/` directory (`ttdb_ui.ttpf` and `ttdb_peds_1_3.ttpf`) without modifying game files. Install / Update removes the corresponding overlay when a patch is unchecked.

After a fresh installation, enable VISF Intimacy in the PengVIn Launcher. The installer leaves all Launcher switches in .pengvin/state.toml as they are.

Updates merge package files into `visf-pengvin/` under PengVIn’s `[title]` → `mods` directory (default `~/.local/share/PengVIn/mods/`). Use **Mod folder → Browse...** to choose a different mods directory or its existing `visf-pengvin/` subfolder. Choose one of 13 languages in the dropdown (English is the default): Polski (0), English (1), Français (2), Deutsch (3), Italiano (4), Español (España) (5), Español (México) (6), Português (Brasil) (7), Русский (8), Japanese (9), Korean (10), Chinese Simplified (11) and Chinese Traditional (12). The CJK entries are listed under Latin names because egui’s default fonts have no CJK glyphs. Installing or updating the mod writes the selected index to `"intimacy.language"` in both `visf-pengvin/config/visf-pengvin.toml` and PengVIn’s active `.pengvin/config/visf-pengvin.toml`. Other settings and comments stay in their respective files. Existing config files and the Launcher’s settings record are backed up beside the originals with unique .bak names. PengVIn refreshes setting labels when the mod starts. Patch-only operations leave the language unchanged.

Operations run in sequence. A later failure does not roll back completed steps. Technical messages are in English.
