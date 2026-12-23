# VISF - VI Sex Framework for PengVIn (Linux)

Unofficial Linux / PengVIn port of [VISF](https://github.com/fxceless/VISF) (`visf-pengvin`):
a native `.so` mod for PengVIn that brings the VISF intimacy framework to PengVIn's Linux title.

- Dual PL + EN build in one library: English is the default for a clean install, with switching
  between EN and PL (`intimacy.language`).
- Input fixes for the Linux/PengVIn host: mouse, scroll wheel and modifier keys behave correctly
  in the mod's screens.
- Settings are mirrored/synced with PengVIn's own mod config, so the mod is configured from
  PengVIn's settings UI rather than a separate file.

## Repository layout

| Path | Contents |
|---|---|
| `pl/visf-pengvin/` | The PengVIn mod crate (`libvisf_pengvin.so`), vendored `pengvin-mod`, `mod.toml` |
| `pl/VISF-linux/` | `bbc-mods` host layer and the Polish `intimacy` backend (buildable) |
| `en/VISF-linux/mods/intimacy/` | English backend sources and assets |
| `pl/VISF-linux/tools/pester-ui-patcher/assets/`, `en/VISF-linux/tools/...` | UI pack data used by the mod |
| `LICENSE` | GPL-3.0 |

`packs/` (animation packs) are **not** in git — they are only shipped in the release archives.

## Installation

1. Download `visf-pengvin.zip` (or `visf-pengvin.tar.gz`) from GitHub Releases and extract it
   so that the `visf-pengvin/` folder sits directly in your PengVIn mods folder:

   ```text
   ~/.local/share/PengVIn/mods/visf-pengvin/
   ├── mod.toml
   ├── libvisf_pengvin.so
   ├── packs/                # animation packs (*.panim + pack.json), release archive only
   └── README.md
   ```

   If you use a custom mods folder (`title.mods` in `~/.config/PengVIn/config.toml`), unpack it
   there instead: `<your mods folder>/visf-pengvin/`. Keep `packs/` next to
   `libvisf_pengvin.so` — the mod looks for it inside its own folder.

2. Enable the mod in **PengVIn Launcher → Mods**: switch **VISF Intimacy** on. It ships disabled
   in `mod.toml` (`enabled = false`); the toggle is stored in `.pengvin/state.toml` and takes
   effect on the next launch.

3. In game, all settings live under **Pause → Settings → PengVIn → Mods → Intimacy**
   (master switch `intimacy.enabled`, default off). Settings are stored in
   `~/.local/share/PengVIn/mods/.pengvin/config/visf-pengvin.toml`.

### Language

On a clean install the mod runs in **English** (`"intimacy.language" = 1`).

- In game: **Pause → Settings → PengVIn → Mods → Intimacy → Language** (`intimacy.language`),
  choose `EN` or `PL`, then restart the game — the choice is read at startup.
- Or edit the config with the game closed: in `.pengvin/config/visf-pengvin.toml` set
  `"intimacy.language" = 1` for English or `0` for Polish.

Keybinds (`intimacy.key_*`, `intimacy.pad_*`) are stored in
`~/.local/share/PengVIn/mods/.pengvin/data/visf-pengvin/intimacy-keys.ini` and hot-reloaded.
Logs: `~/.local/share/PengVIn/mods/.pengvin/logs/visf-pengvin.log`.

## Building from source

Requires Rust 1.98+ (edition 2024).

```bash
cd pl/visf-pengvin
cargo build --release --locked
```

The output is `pl/visf-pengvin/target/release/libvisf_pengvin.so`. `cargo test` in the same
directory runs the unit tests.

To assemble a release folder, copy `pl/visf-pengvin/mod.toml`, the built
`libvisf_pengvin.so` and a `packs/` directory into a `visf-pengvin/` folder.

## Known port differences

- **No VISF page in the game's pause menu** — every switch and choice is configured in
  PengVIn's own **Pause → Settings → PengVIn → Mods** tab (mirrored into PengVIn's config).
- **No USB haptics** — USB haptic/trigger feedback is not available in this Linux port.
- **WGC → `card_grab`** — portrait/screenshot capture that upstream does through Windows
  Graphics Capture uses PengVIn's GPU `card_grab` API instead.

## Credits & License

- Based on upstream **VISF** by [fxceless](https://github.com/fxceless/VISF), licensed under
  GPL-3.0-or-later. All game-specific work originates there.
- Please **do not open Linux / PengVIn issues in the upstream VISF repository** — report port
  problems in this repository instead.
- `pl/visf-pengvin/vendor/pengvin-mod` is a vendored copy of the `pengvin-mod` crate from
  **PengVIn 0.3.1** (commit `2aba0df3`) for the mod ABI; PengVIn is available at
  <https://radicle.network/nodes/oak.radicle.garden/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b>.
- This repository is licensed under **GPL-3.0-or-later** — see [LICENSE](LICENSE).
