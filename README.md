# VISF — VI Sex Framework (Linux / PengVIn Port)

> **Work In Progress (WIP):** Unofficial Linux/PengVIn port of [fxceless/VISF](https://github.com/fxceless/VISF) based on **v0.1.25-wip**. Supports both playable protagonists (Jason & Lucia), the Jack of Hearts strip club job, club & street flirting, safehouse furniture, public walls, parked car sex & pickup truck beds, Pester, Fappages, Contacts & WhatUp!, Strangers, and 15 drop-in `.panim` animation packs.

> **Important — Upstream Support:** This is an **unofficial community port**. Do **not** open issues or ask for Linux/PengVIn support in the upstream `fxceless/VISF` repository.

> **Compatibility Warning:** Running VISF alongside other mods may cause conflicts. If you hit unexpected behavior, test VISF standalone first.

---

## Port Differences (vs. Windows VODKA/LARP)

- **Configuration:** There is no VISF page inside the in-game pause menu. Configure the mod in PengVIn Launcher → Mods or via `config/visf-pengvin.toml` (synced automatically to `intimacy-keys.ini` on launch).
- **Language:** English by default (`intimacy.language = 1`), with an optional Polish translation (`0`).
- **Input & Mouse:** Fixed wheel zoom, mouse button mapping (`LMB`/`RMB`/`MMB`/`Mouse4`/`Mouse5`), and `Shift`/`Ctrl`/`Alt` modifier mapping in `key_down_shim`.
- **Haptics:** Direct USB DualSense haptics are not included (standard controller input via `ioPad` works).
- **Strangers Portraits:** Uses `card_grab` instead of Windows Graphics Capture (WGC).

---

## Installation (Pre-built Release)

1. Download `visf-pengvin.zip` or `visf-pengvin.tar.gz` from the **Releases** tab (animation `packs/` are included in the release archives, not in the git repo).
2. Extract the archive into your PengVIn mods directory:
   ```text
   ~/.local/share/PengVIn/mods/visf-pengvin/
   ```
   *(or your custom `title.mods` directory)*
3. Verify the layout contains `libvisf_pengvin.so`, `mod.toml`, and `packs/` (15 folders).
4. Open **PengVIn Launcher → Mods** and enable **VISF**.
5. Optional: change language in config (`intimacy.language = 1` for EN, `0` for PL) and restart the game.

---

## Building from Source

Requires Rust and Cargo. The `pengvin-mod` crate (PengVIn 0.3.1) is vendored inside `pl/visf-pengvin/vendor/pengvin-mod`, so no external checkout is required.

```bash
cd pl/visf-pengvin
cargo build --release --locked
```

Output library: `target/release/libvisf_pengvin.so`

To run unit tests:
```bash
cargo test --locked
```

---

## Features (v0.1.25-wip Base)

- **Native Paired Animation Engine:** Live runtime skeleton pose driver (`crSkeleton::PoseAndUpdateFused`), smooth stage cross-fades, playback speed control, live nudging, spring-damper breast/butt jiggle physics, male genital rig posing, dynamic FaceEngine expressions, native VOFX voice audio, and atomic outfit strip/restore.
- **Playable Protagonists (Jason & Lucia):** Full Jason ↔ Lucia mutual intimacy (direct in-person and via WhatUp!), plus character-swapped Mandy & Vicki support. When playing as Lucia, Contacts & WhatUp! unlocks 6 story male contacts, Fappages switches to the Men's Edition, and Pester expands with the male roster.
- **Jack of Hearts Strip Club Job (Lucia/Mandy/Vicki):** Clock-in with outfit choice, unlocked standable stage, brass pole snapping with 9 grounded moves, off-stage tipping patrons with 3D flying bills, and fade-to-black 2F VIP booth private dances + happy endings.
- **Lucia Reversed Escort / Incall & Street Solicitation:** Manage your own Fappages listing and host paying clients at your apartment (pole shows, floor twerk/strip shows, couch/chair lap dances, full VIP upsell), or press `T` / `LB + D-Pad Down` outdoors to solicit street clients for paid car/wall/street sessions.
- **Club & Street Flirting ("Rizz"):** Approach adult female NPCs for a native 3-choice flirt modal with realistic acceptance/rejection odds and skin-tone-matched anatomy.
- **Real Crib Furniture, Public Walls & Parked Cars:** Works across 15 safehouses (beds, couches, chairs, tables, kitchen counters), vertical walls anywhere in Leonida, and parked vehicles (front seat, backseat, hood, trunk, car side, open pickup truck beds).
- **Phone Apps:**
  - **Pester:** Native dating app parody (50 women for Jason; +12 men for Lucia) with WhatUp! meetup handoff.
  - **Fappages:** Native classifieds app (10 female escorts for Jason / 10 male escorts or reversed incall for Lucia).
  - **Contacts & WhatUp!:** Post-Pipework Mandy bootycall and mission hook, plus story contacts.
  - **Strangers (opt-in):** Save up to 31 flirted contacts and their portraits locally in the `strangers` folder.
- **Customizable Keybinds:** Live hot-reloading via `intimacy-keys.ini` (synced from `config/visf-pengvin.toml` on startup) supporting single keys, 2-input KB+M combos, mouse buttons, scroll wheel, and controller combos.
- **15 Included Drop-In `.panim` Animation Packs:** Located in `packs/` in the release archive (`mandy_bedroom_core`, `billyy_extended`, `crib_bed_extra`, `crib_couch`, `crib_chair`, `crib_table`, `public_wall`, `car_front`, `car_rear`, `lucia_pleasure_bed`, `lucia_femdom_riding`, `lucia_furniture_pleasure`, `lucia_table_pleasure`, `lucia_wall_pleasure`, `sfm_pov_pack`).

---

## In-Game Controls

*(Customizable via `config/visf-pengvin.toml` / `intimacy-keys.ini`)*

| Action | Keyboard | Controller |
| :--- | :--- | :--- |
| Jack of Hearts Shift / Pole / Street Client Prompts | Native `CUiPrompt` (`E` / `G` / `B`) | Native `CUiPrompt` (`Y` / `X` / `B`) |
| Lucia Street Twerk & Solicitation | `T` (outdoors, no modifiers, no companion) | `LB + D-Pad Down` |
| Open Strangers / Pester / Fappages / WhatUp! | Phone controls (`Up` → select tile) | Phone controls (`D-Pad Up` → select tile) |
| Pester Swipe (Like / Dislike / Back) | `Enter` / `Backspace` / arrows | `A` / `X` / `B` |
| Start with Partner / Furniture / Wall | Prompt key (`E` / `F`) | `Y` |
| Parked Car — Front Seat / Hood / Trunk / Side | Prompt key (`G` / `B`) | `X` |
| Parked Car — Backseat / Pickup Truck Bed | Prompt key (`R` / `B`) | `B` |
| Send Partner Home | Prompt key (`G` / `B`) | `X` |
| Quick Start | `F8` | `LB + D-Pad Up` |
| Next / Previous Animation Stage | `]` / `[` or `PgUp` / `PgDn` | `LB + D-Pad Right` / `Left` |
| Next / Previous Whole Pack | `\` or `Insert` / `Delete` | `LB + X` / `LB + A` |
| Speed Up / Slow Down | `+` / `-` | `LB + D-Pad Up` / `Down` |
| Cycle Scene Camera (Orbit / POV / Close-Up) | `F6` | `LB + RB` |
| Orbit Camera Pitch / Yaw / Zoom | Mouse / Scroll or `I`/`J`/`K`/`L` + `O`/`P` | Right Stick + `LT`/`RT` |
| Move / Lift / Rotate Whole Scene | `Numpad 4/6/8/2/7/9`, `/` `*` (`0` target, `5` reset) | Hold `RB` + Left/Right Stick or D-Pad (`L3`/`R3` reset) |
| Cycle Undress Level | `F9` | `LB + Y` |
| Adjust Erection Angle | `Numpad 1` / `3` | — |
| End Scene Cleanly | `Backspace` or `F10` | `LB + B` |

---

## Known Limitations (WIP)

- **Animation clipping:** Not all packs and stages have been individually polished for hand placement and collision clipping yet.
- **No savegame persistence for Pester matches:** Match history resets on restart/reload by design so VISF never mutates save files.
- **No custom UI/body texture patchers on Linux:** Pester portraits, custom phone icons, and Mandy's chest texture require patching game archives with the upstream Windows tools if you want them. Without those patches, the apps still work using stock placeholders.
- **Shared intimate audio & text-only WhatUp!:** In-scene audio uses the shared native VOFX pool, and phone meetups are text-only.
- **Experimental Lucia Street Escort:** Smaller vehicles can still clip in front-seat positions.

---

## Credits & License

- **Upstream:** [fxceless/VISF](https://github.com/fxceless/VISF) — GPL-3.0-or-later.
- **Vendored dependency:** `pengvin-mod` from [PengVIn 0.3.1](https://radicle.network/nodes/oak.radicle.garden/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b) (`2aba0df3`) — GPL-3.0-or-later.
- **License:** Licensed under **GPL-3.0-or-later** — see [`LICENSE`](LICENSE). Contains zero copyrighted game files, textures, or executables.
