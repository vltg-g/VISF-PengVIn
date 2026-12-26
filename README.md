# VISF — VI Sex Framework (Linux / PengVIn Port)

> **Work In Progress (WIP):** Unofficial Linux/PengVIn port of [`fxceless/VISF`](https://github.com/fxceless/VISF). Supports **BOTH playable protagonists** (Jason & Lucia — including Jason ↔ Lucia mutual intimacy & Character-Swapped Mandy & Vicki), the **Native Jack of Hearts Strip Club Job** (clock-in, solid stage unlock, real brass pole snapping with 9 grounded pole moves, off-stage tipping patrons, and fade-to-black 2F VIP booth private dances + VISF happy endings), **Club & Street Flirting ("Rizz")** with native rejection odds, **Real Crib Furniture** across 15 safehouses (beds, couches, chairs, tables, and kitchen counters), **Public & Alley Walls** anywhere in Leonida, **Parked Car Sex & Open Pickup Truck Beds**, **Pester** (50 women for Jason, the same women plus 12 men for Lucia), **Fappages** (10 female escorts for Jason / 10 male escorts or reversed incall for Lucia), **Contacts & WhatUp!** (Mandy & Lucia for Jason / 6 story males for Lucia), **Strangers**, and **196 pair and trio animations across 25 drop-in `.panim` packs**. More partners, story hooks, animation packs, and customization options will be added in future updates.

> [!IMPORTANT]
> 
> **Supported PengVIn Versions:** Works on **PengVIn 0.3.2+** — both **stable** (`0.3.2`–`0.3.3`) and **nightly** (`0.3.3`, tested on `2a07e65b`). Future nightly updates may occasionally break mods until updated.
>
> **Works Alongside:**
> - **Kerosene `0.15+`** — Compatible out of the box (tested on `0.15.0-alpha-pengvin.1`). If Kerosene's `auto` shortcuts overlap with `F6`–`F9`, rebind them or set them to `none` in Kerosene's `settings.ini`.
> - **Villain Wear `0.2.4+`** — Compatible.
> - **ViceHook `0.29.2`** — Compatible (opens with `F4`; VISF uses `Shift+F4`).
> - **VISE `0.9.10`** — Compatible (`vise.anim.pose` hasn't been tested with VISF active).
>
> Need to change the VISF menu shortcut? Rebind it right inside the `Shift+F4` menu (**Keyboard & Mouse** tab).
>
> **No Support for Third-Party Mods or Upstream Issues:** Do not open Linux/PengVIn issues in the upstream repository. We also do not provide support or compatibility for other mods or external frameworks/loaders.

VISF (VI Sex Framework) is a native pair and trio animation framework for an Xbox title running on PengVIn (Linux) — built with native engine integration (zero savegame mutation, native PengVIn overlays, full keyboard, mouse, and controller support).

## Languages

VISF supports all **13 languages** of the Xbox title. **English (`en`)** is the default and fallback. The other languages are Polish (`pl`), French (`fr`), German (`de`), Italian (`it`), Spanish (Spain, `es-ES`), Spanish (Mexico, `es-MX`), Brazilian Portuguese (`pt-BR`), Russian (`ru`), Japanese (`ja`), Korean (`ko`), Simplified Chinese (`zh-CN`), and Traditional Chinese (`zh-TW`).

Choose a language from the **Language** dropdown in `visf-installer`, the **General** tab of the in-game `Shift+F4` settings menu, or under **PengVIn Launcher → Mods → Language** after the first launch. Restart the game to apply changes made in the Launcher.

## What's New in `v0.1.6-wip`

- **Compatible with other popular mods:** Now works alongside **Kerosene `0.15+`**, **VISE**, **ViceHook**, and **Villain Wear `0.2.4+`** out of the box.
- **PengVIn stable & nightly support:** Tested and working on both **PengVIn `0.3.2`–`0.3.3` stable** and **`0.3.3` nightly**.
- **Redesigned `Shift+F4` settings menu:** Cleaner layout, sharper text, warnings and controls help moved to the top, and proper scaling across screen resolutions. The header now shows your PengVIn version (`stable` / `nightly`).
- **Custom menu shortcut & conflict hints:** The default shortcut moved from `F4` to **`Shift+F4`** to avoid overlapping with other mods. You can rebind it right in the menu and see conflicting keys from other mods as you edit.
- **Updated scene shortcut:** **End Scene** now defaults to **`Backspace`** (still `LB+B` on controller).
- **Startup notification:** A short notice appears once your character finishes loading, so you know VISF is ready.
- **Cleaner text in all 13 languages:** Fixed the `F8` description (Quick Start with the nearest NPC) and removed leftover Windows-only references across all translations.
- **Animation & stability fixes:** Improved character positioning during animations and fixed a stability issue if the mod fails to load.
- **Installer font support:** Better support for Japanese, Korean, and Chinese systems — falls back to a readable font with a helpful hint if needed.

## What's New in `v0.1.5-wip`

- **Native file overlays (PengVIn ABI 1.8):** Optional texture patches are now generated as copies in `visf-pengvin/overlays/` instead of patching game archives in-place. The installer removes the corresponding overlay when a patch is unchecked on Install / Update.
- **In-game Settings Menu:** Press `Shift+F4` to open the native VISF settings panel and `Shift+F4` or `Esc` to close it. Settings are organized into three tabs: **General**, **Keyboard & Mouse**, and **Controller**.
- **Version Display:** The current VISF version is shown in the in-game settings menu and in `visf-installer`.

## What's New in `v0.1.4-wip`

- **PengVIn `0.3.2` (stable) support:** Updated target runtime checks, installer diagnostics, and documentation for `0.3.2`.
- **`pengvin-mod` SDK `0.3.2` / ABI `1.8`:** Vendored SDK bumped to `0.3.2` (adds `HostApi` support for `PhoneApi` and `FilesApi`).
- **Content unchanged:** Still ships **196 positions across 25 `.panim` packs**.

## What's New in `v0.1.3-wip`

- **16 new Foot Play positions:** Brings the full collection to **196 positions across 25 packs**:
  - **Balance** (`foot_balance`) adds 14 positions for Jason and one woman, from *Raised Leg* through *Shoulder Rest*. Use Quick Start on level ground or use a bed.
  - **Table** (`foot_edge`) adds *Table Edge* for the same pair. Use a supported table or kitchen counter.
  - **Together** (`foot_tandem`) adds *Kneeling Kiss* for Lucia and one invited female guest.
  - During a compatible scene, use **Next Pack** (`\` or `LB + X`) to reach the pack, then hold `LB` and press `D-pad Right` / `D-pad Left` (or `]` / `[`) to move between positions.
- **18 new MFF trio positions:** Jason now has **23** positions with two female guests in one looping list starting from *Reverse Seat* (`LB + D-pad Right / Left` or `]` / `[`).
- **Ambient NPC Propositions:** Lucia can receive offers from men on foot in clubs or on the street (negotiate a rate or wave them off — no car or dancing required). Jason can be approached by women in clubs (both opening lines get a +15 percentage point bonus when she initiates; follow-ups use the normal interest system). Mission and script-owned NPCs are skipped using short movement commands that expire cleanly when declined, cancelled, or disabled.
  - **Defaults to OFF.** Enable `intimacy.ambient_propositions` in **PengVIn Launcher → Mods** or `config/visf-pengvin.toml`. Mission guards are verified on **PengVIn `0.3.2` (stable)**.
- **Lucia Trio Alignment:** With two male guests, Lucia adjusts her reach to each guest in *Kneeling Together*, *Kneeling Turn*, and *Low Squat* (following the guest when sides swap). With two female guests, *Entwined*, *Three Together*, and *Close Embrace* have revised hand placement, head spacing, and floor contact. Thanks to `mxft` for `#124`.
- **Phone message ordering (`Fappages`, `Pester`, `Mandy`):** Reversed insertion order across all chat states so the selectable reply / newest message sits at the bottom and history flows upward.
- **Phone exit routing (`Fappages`, `Pester`):** Pressing `Escape` now returns cleanly to the phone app launcher instead of closing the phone or leaving an empty Messages screen. Contacts and WhatUp! keep their existing behavior.
- **`NextPack` keybind:** Default is **`\` (Backslash) only** across all presets (`Insert` was removed to avoid colliding with PengVIn's built-in `Partial press` overlay; existing default INI entries migrate automatically). In the TKL preset, `NudgeTarget` moved to `N`.
- **Diagnostics:** `HOOK_BYTES_DIFFER` now logs up to 16 bytes of `live=`, `expected=`, and `orig=`. Bug reports exported from `visf-installer` include PengVIn version/commit, game build, hook status, and detected conflicts, and save ZIPs to your Downloads folder.

## Current Features

- **Multiple Guests & Trio** — Invite two compatible contacts across phone apps. With two compatible guests nearby and on foot, use **Spend Time**, **Quick Start** (`F8` / `LB + D-pad Up`), or **Use Bed** to choose **Pair**, **Trio**, or **Cancel**. Trio uses `threesome_mff` for Jason with two women, `threesome_mmf` for Lucia with two men, or `threesome_fff` for Lucia with two women. Lucia can also use `pair_ff` with an invited female companion. Stage and pack changes stay within the selected cast.
- **Movable Cameras** — During a scene, tap `LB + RB` or `F6` to cycle to either POV or Cinematic Close-Up. Release the bumpers, then look around with the right stick and zoom with `LT / RT`. On PC, use the mouse and scroll wheel.
- **Free Scene Movement** — On by default. Configure it in `config/visf-pengvin.toml` / **PengVIn Launcher → Mods** to move the whole scene through walls, furniture, and floors. With Whole Scene selected, press `RB + L3` or `Numpad 5` to reset.
- **Partner Prompts** — Toggle **Jason & Lucia Prompts** in **PengVIn Launcher → Mods** / config to show or hide Spend Time and partner prompts at furniture, by walls, and inside or near parked cars (defaults to on). You can still send an invited partner home, use manual shortcuts, and interact with other contacts.
- **Vocal Intensity** — Configurable in **PengVIn Launcher → Mods** or as `intimacy.vocal_intensity` in `config/visf-pengvin.toml` (`0` soft, `1` normal [default], `2` wild).
- **Physics Sliders & Wall Alignment** — Independent breast and buttock physics sliders from `0%` to `200%` in `5%` steps (legacy on/off settings migrate to `100%` and `0%`). Wall positions align automatically with the wall, with buttock movement capped at `45%` on *Wall Seduction*, *Wall Pinned & Lifted*, and *Wall Pressed From Behind*.

### Dedicated SFM First-Person POV Pack (`sfm_pov_pack`, 7 Positions) & Whole-Pack Skipping Hotkeys
- Adds a standalone 7-stage First-Person POV pack (*SFM Doggy POV*, *Kneeling Blowjob POV*, *Mating Press POV*, *Cowgirl Ride POV*, *Reverse Cowgirl POV*, *Prone Bone POV*, *Standing Rear POV*).
- **Scoped Auto-POV Camera:** Entering `sfm_pov_pack` saves your current 3rd-person camera mode, activates pose-aware SFM First-Person POV + automatic upper-body & chest-hair hiding (`BODYUPPERS` + chest/body hair hidden cleanly with zero obstruction), stays active while swiping through all 7 POV stages, and immediately restores your 3rd-person camera and upper body upon leaving the pack or exiting the scene.
- **Instant Whole-Pack Skipping:** Jump whole packs anytime mid-scene with **`\` (Next Pack)** & **`Delete` (Previous Pack)** on keyboard, or `LB + X` / `L1 + Square` (Next Pack) & `LB + A` / `L1 + Cross` (Previous Pack) on controller (all customizable via `config/visf-pengvin.toml` / `intimacy-keys.ini`).

### Lucia Reversed Escort / Stripper Incall App & Apartment Client Shows (Lucia, Mandy & Vicki)
- **Reversed Fappages Listing & Client Requests:** Play as Lucia (or Character-Swapped Mandy/Vicki) and open Fappages to manage your own live incall listing (Row 0: Standard $250–$450, VIP High-Roller $400–$750, or Paused) and accept any of 9 paying male clients via reversed WhatUp! chat (with ambient incoming client phone alerts; switch back to legacy Hire Male Escorts anytime in **PengVIn Launcher → Mods** / config via **Lucia Fappages Mode**).
- **Apartment Pole Shows + Live 3D Cash Tips:** Approach your Crosstown apartment stripper pole with a paying client (`[Y / E] Dance on Pole for Client`) — he plays `makeitrain`, tosses live 3D `anm_paper` flying dollar bills, tips real Wallet cash (+$25–$75), and pays his full booking rate on completion (>= 8s).
- **Private Floor / Twerk & Strip Shows (Works Without a Pole in Any Safehouse):** Press `[Y / E] Entertain <Name> (Dance / VIP)` (or `T` / `LB + D-Pad Down`) in any apartment or house to perform a private twerk & strip show for live 3D cash tips and full payout — no stripper pole required.
- **Apartment Couch / Chair Lap Dances & Full VIP Upsell:** Use any safehouse couch or chair with a paying client to launch a native paired `1m_1f` Private Lap Dance (`[Y / E]` Next Move, `[X / G]` VIP Happy Ending +$250 / Strip, `[B]` Finish & Collect Cash) or jump straight into a Full VIP VISF Session for real persisted Wallet cash (zero deduction on Send Home).

### Native Jack of Hearts Strip Club Job (Lucia, Mandy & Vicki)
- **Clock-In & Outfit Choice:** Walk inside Jack of Hearts as Lucia (including Character-Swapped Mandy & Vicki) to clock in via a native 3-choice modal (*Put on Work Outfit* / *Keep Current Outfit* / *Not Now*), automatically clearing ambient stage pole dancers for your shift and restoring your original outfit cleanly on clock-out.
- **Solid Standable & Jumpable Stage + Real Brass Pole Snapping:** Unlocks the main Jack of Hearts stage as a solid standable/jumpable surface (`ProcessPedBlockingVolumePushOut`, `IsJumpOrClimbBlocked`, `IsPosInRestrictedClimbZone`, and `VolumeLock` stage jump/climb bits), probes and caches the real physical brass pole cylinders (<= 0.060 m radius) and stage deck height, selects an open-deck approach yaw from any starting angle, and runs 9 grounded native flat-stage pole loops (`[Y / E]` Dance / Next Move, `[X / G]` Strip Top → Strip Naked → Restore, `[B]` Stop) with zero floating or floor clipping.
- **Off-Stage Patrons & Native 3D Cash Tips:** Nearby male patrons gather around the stage perimeter (staying off the stage deck), cheer, toss native 3D `anm_paper` flying dollar bills, and credit real persisted cash tips straight into Lucia's wallet.
- **Private Dances & VISF Happy Endings (2F VIP Booths):** Offer a Private Dance to any patron on shift for an immersive fade-to-black teleport to a real Jack of Hearts 2F VIP booth with seated patron, native lap-dance loop, optional Happy Ending upsell jumping straight into a full VISF paired scene, and a clean Leave Private Booth fade-back return to where you were last standing.

### Car Sex Refinements (Front Seat, Backseat & Car Hood)
- Fixed Car Hood alignment so Lucia positions cleanly on top of the vehicle hood, and re-calibrated seated driver placement and per-vehicle roof/windshield/backseat clearance so heads and limbs stay cleanly inside smaller cabins and backseats.

### Jason ↔ Lucia Mutual Intimacy (Direct In-Person + WhatUp! Contact)
- Walk up to live Lucia (as Jason) or Jason (as Lucia) anywhere in free-roam — inside safehouses, at furniture, or near parked cars/walls — for immediate native *Use \<Furniture/Car/Wall\> with Lucia/Jason* and *Spend Time With Lucia/Jason* prompts.
- Also adds Lucia to Jason's native Contacts & WhatUp! apps with anti-clone live protagonist adoption and `APPLY_OUTFIT` anti-redress protection so NPC Lucia/Jason stay cleanly stripped with zero flashing clothes and restore their exact original outfit on exit.

### Club & Street Flirting ("Rizz") with Native Rejection Odds & Outdoor Dismissal (Free-Roam as Jason)
- Approach any adult female NPC inside Vice City clubs or out on the streets for a native **Flirt** prompt (`[Y / E]`), opening a native 3-choice modal (*Smooth Talk* / *Ask Her Back to Your Place* / *Never Mind*) with native ambient speech lines and realistic acceptance/rejection odds (higher in clubs than on the street).
- Accepted NPCs join your native `CPedGroup`, auto-match exact skin-tone nipples, areolas, and whitelisted `fr1` genitals via a 613-entry female head skin-tone table, work with all crib furniture, walls, cars, and pickup truck beds, and can be dismissed anywhere (indoors or outdoors) via native *Send \<Name\> Home*.

### Lucia Street Escort, Stripper Pole Dancing & Street Twerk (Lucia, Mandy & Vicki)
- **Native Stripper Pole Dancing:** Walk up to real stripper poles (including Jack of Hearts stage poles on shift and Lucia's apartment pole) for native `CUiPrompt` controls (`[Y / E]` Dance / Next Move, `[X / G]` Strip Top / Strip Naked / Restore, `[B]` Stop) with VI CBBE & jiggle physics.
- **Street Twerk & Paid Client Pickups (Works on ANY Outdoor Street in Leonida):** Stand on foot outdoors as Lucia (or Character-Swapped Mandy/Vicki) with no active companion and nearby road traffic or a parked car (~10–48 m), then press **`T`** on keyboard (release `Shift` / `Ctrl` / `Alt`) or **`LB + D-Pad Down`** on controller (if also running VI OBody, rebind OBody since it defaults to `LB + D-Pad Down`). *Note: this is separate from the Lucia Emotes wheel (`EMOTES` tab plays solo emotes only — use `T` / `LB + D-Pad Down` to solicit paid street clients).*
- **Client Flow & Controls:** While twerking, use `[Y / E]` Next Twerk Style, `[X / G]` Strip Top / Naked / Restore, or `[B]` Stop Twerking. When a male driver spots you, he pulls over, gets out, and walks up — press `[Y / E]` to negotiate ($200 Keep Outfit / $350 Nude via the game's native choice modal) or `[X / G]` to wave him off, then `[Y / E]` to board the passenger seat as he drives to a secluded spot (or press `[X / G]` *Tell Client to Park Here* anytime). Roadside clients give extra time to respond and stay fully clothed; pickup odds recalculate without resetting the timer.
- **Secluded-Spot Car, Hood, Wall & Street Sessions + Real Payout:** Once parked at the secluded spot, start inside the car (`[X / G]` Front Seat, `[B]` Backseat / Truck Bed) or step out of the car so he follows you on foot (`CPedGroup`) for paid Car Hood / Trunk / Truck Bed / Side, Wall, or open Street scenes (`[Y / E]`), crediting real persisted cash (+$200 / +$350) on completion.

### Playable Lucia Protagonist Support (Including Character-Swapped Mandy & Vicki)
- Full playable Lucia support with automatic protagonist switching: when playing as Lucia, Contacts & WhatUp! unlocks 6 story male contacts (Dre'Quan, Boobie Ike, Brian Heder, Raul Bautista, Cal Hampton, Real Dimez), Fappages switches to the 10-man Men's Edition, and Pester switches to the 12-man roster (with `CONTACT_LUCIA` on the Match screen).
- Skin-tone-matched `mr1` male NPC genitals (Caucasian, Deep Brown/Black, Olive/Latino, Fair/Asian) with 6-bone erection posing, 42-slot full strip, male-to-female cunnilingus/facesitting/69 oral tracking, 5 Lucia packs (46 positions), all 15 safehouses + multi-floor arrival, true native `REL_PLAYER_ALLY` + `CPedGroup` companion AI, and automatic Character-Swapped Mandy (`0x1EE1_EFB2` / `0x768F_20FB`) & Vicki (`0x0D0F_4C0D` / stage chest) anatomy detection.

### Configuration & Customizable Keybinds (`config/visf-pengvin.toml` / `intimacy-keys.ini`)
- Open the native VISF settings panel with `Shift+F4` and close it with `Shift+F4` or `Esc`. Use its **General**, **Keyboard & Mouse**, and **Controller** tabs to configure VISF in-game. Settings are also available in **PengVIn Launcher → Mods** or via `config/visf-pengvin.toml` (settings sync automatically to `intimacy-keys.ini` on launch).
- Live hot-reloading keybinds (~1.5s) supporting single keys, 2-input KB+M combos (`Ctrl+E`, `Alt+WheelUp`), mouse buttons (`LMB`/`RMB`/`MMB`/`Mouse4`/`Mouse5`), scroll wheel zoom (`WheelUp`/`WheelDown`), `Shift`/`Ctrl`/`Alt` modifier mapping via `key_down_shim`, `kb_move_mod` hold-to-move/rotate (`Shift` by default), and arbitrary 2-button controller combos (`LB+Y`, `LT+X`, `L3+Y`, plus PlayStation aliases via standard `ioPad` input; direct USB DualSense haptics, adaptive triggers, and rumble are not included).
- **Device-Aware Native `CUiPrompt` Keycap Icons & Flag 13 Coexistence:** Renders real native keycap icons with zero fake bracket text, live-switching between KB+M keycaps and controller icons as you switch devices, plus native in-scene gameplay control lock (`CControlMgr::UpdateIdleCheck`).

### Native Paired & Trio Animation Engine
- Live runtime skeleton pose driver (`crSkeleton::PoseAndUpdateFused`), smooth cross-fade stage transitions, playback speed control, and live actor alignment nudging.
- Real-time 3D spring-damper breast & booty jiggle physics (`SEC_L/R_Full_Breast`, `MH_L/R_Butt`, `BM_pelvisRear`) and male genital rig posing (`MH_C_PenisBase..Tip`).
- Dynamic FaceEngine facial expressions (eye-gaze, eyelids, mouth/jaw, oral mouth-lock) and native in-game VOFX voice audio.
- Scene Orbit & POV Camera (Game, Free Orbit, Jason POV, Partner POV, Cinematic Close-Up) with non-invasive raw mouse sharing.
- **Whole-Scene Positioning & Clean HUD:** Move, lift, and rotate both actors together cleanly out of furniture/walls on controller (`RB` + sticks/D-Pad) or keyboard (`Numpad`), automatic `WorldProbe` floor/wall boundary clearance & lying-stage floor lift, stabilized SMH/SecMo hair physics, plus a **Scene Status Notifications** toggle in config for a clean HUD.
- **Atomic outfit stripping & restoration** — strips actors cleanly for scenes and restores every worn piece atomically on exit.

### 25 Included Drop-In `.panim` Animation Packs (196 Positions)
- `foot_balance` (*Balance*) — 14 positions
- `foot_edge` (*Table*) — 1 position
- `foot_tandem` (*Together*) — 1 position
- `foot_furniture` — 1 position
- `foot_pleasure` — 3 positions
- `foot_worship` — 3 positions
- `pair_ff` — 2 positions
- `threesome_fff` — 3 positions
- `threesome_mff` — 23 positions
- `threesome_mmf` — 3 positions
- `sfm_pov_pack` — 7 dedicated First-Person SFM POV positions (*Doggy POV*, *Kneeling Blowjob POV*, *Mating Press POV*, *Cowgirl Ride POV*, *Reverse Cowgirl POV*, *Prone Bone POV*, *Standing Rear POV*) with automatic scoped SFM POV camera & upper-body/chest-hair hiding
- `lucia_pleasure_bed` — 14 female-pleasure bed positions (*Kiss & Breast Caress*, *Clit/Nipple Foreplay*, *Fingering*, *Cunnilingus*, *Facesitting*, *Cowgirl*, *Missionary*, *Spooning*, *Carry*)
- `lucia_femdom_riding` — 12 femdom & riding bed positions (*Facesitting* series, *Dominant 69*, *Femdom Cowgirl*, *Reverse Cowgirl*, *Amazon*)
- `lucia_furniture_pleasure` — 8 couch & chair pleasure positions (*Couch Cunnilingus*, *Femdom Riding*, *Reverse Cowgirl*, *Chair Lap Riding*)
- `lucia_table_pleasure` — 6 table & counter pleasure positions (*Table Cunnilingus*, *Tabletop Riding & Penetration*)
- `lucia_wall_pleasure` — 6 wall pleasure positions (*Pinned Carry*, *Wall Cunnilingus*, *Wall Penetration*)
- `mandy_bedroom_core` — 11 positions (*Standing Kiss & Foreplay*, *Kneeling Oral*, *Missionary Slow/Fast*, *Mating Press*, *Cowgirl*, *Reverse Cowgirl*, *Doggystyle Slow/Fast*, *Spooning*, *Standing Face-to-Face*)
- `billyy_extended` — 8 extended positions (*Lotus*, *Side-by-Side*, *Prone*, *Standing From Behind*, *69*, *Laying Oral*, *Cunnilingus*, *Amazon*)
- `crib_bed_extra` — 10 bed & pickup truck bed positions (*Bed Edge Foreplay/Oral/Penetration*, *Cunnilingus*, *69*, *Titjob*, *Missionary*, *Bedtime Mating*)
- `crib_couch` — 10 couch & sofa positions (*Sofa Oral*, *Cowgirl Slow/Fast*, *Reverse Cowgirl*, *Leg-Up Ride*, *Couch From Behind*, *Sitting*, *Sideways*, *Lap Ride*)
- `crib_chair` — 10 chair positions (*Seated Oral*, *Deepthroat*, *Kneeling Blowjob*, *Cowgirl*, *Lean Back*, *Squatting Ride*, *Reverse Cowgirl*, *Bent Over*, *Missionary*, *Lap Cowgirl*)
- `crib_table` — 12 table, counter, car hood & trunk positions (*Table Edge Oral/Deepthroat*, *Bent Over*, *From Behind*, *Missionary*, *Leg Up*, *Leaning Back*, *Wheelbarrow*, *Counter Sex*, *Tabletop Missionary*)
- `public_wall` — 12 public/alley wall & car side positions (*Wall Kneeling Oral*, *Deepthroat*, *From Behind*, *Bent Over*, *Pinned & Lifted*, *Carrying Leg Up*, *Standing Leg Up*, *Kneeling Behind*, *Face-to-Face*, *Pressed From Behind*, *Seduction*)
- `car_front` — 8 seated front-seat cabin positions (*Kneeling Oral*, *Leaning Oral*, *Handjob & Lick*, *Seated Ride*, *Lap Ride*, *Cowgirl*, *Lean Back Ride*, *Reverse CG*)
- `car_rear` — 8 seated backseat bench positions (*Oral*, *Kneeling Oral*, *Cowgirl*, *Low Lap Ride*, *Lean Back Ride*, *Sitting Close*, *Sideways*, *Bench Ride*)

### Real Crib Furniture, Public Walls & Parked Car Sex (All Following Companions)
- **Crib Furniture:** Walk up to real beds, couches, chairs, tables, or kitchen counters inside safehouses with any following companion (Mandy, Fappages escorts, or Pester dates) to get native *Use Bed / Couch / Chair / Table / Counter with \<Name\>* prompts (`[Y / E]`), validated via `CObjectPool` + `CBuildingPool` + `WorldProbe`.
- **Public & Alley Walls:** Press up against any real vertical wall anywhere in Leonida with a following companion for *Use Wall with \<Name\>* (`[Y / E]`).
- **Parked Car Sex & Open Pickup Truck Beds:** Stop completely in any parked car with your companion for `[X / G]` *Use Front Seat* and `[B]` *Use Backseat* (sedans/SUVs/vans) or `[B]` *Use Truck Bed* (open-bed pickup trucks, using full Bed poses right on top of the truck bed) — keeping `[Y]` 100% free to enter/exit vehicles. On foot beside a parked vehicle, press `[X / G]` for *Use Car Hood*, *Use Car Trunk*, *Use Truck Bed*, or *Use Car Side*.

### Pester — Native In-Game Dating App / Tinder Parody (Free-Roam as Jason)
- Injects a native **Pester** app tile & home screen banner onto Jason's smartphone alongside Fappages and WhatUp!, using the game's actual `app_dating` (`UiDatingApp`) DataModel and screens.
- Swipe through 50 curated unique Vice City women (17 Gym & Workout + 3 Ocean Beach bikini + 14 Day Release `bil_fun` + 16 Vice City Club & Nightlife women, zero duplicates with Fappages) with 512×1024 profile photos (requires the optional `pester-ui-patcher`), bios, and real Vice City pickup locations (Ajax Gym, Venus Fitness, Zenith Gym, Dynamix Fitness, Ocean Beach, Jack of Hearts, Delights, Vice City nightlife spots).
- Dislike loops seamlessly through all 50 profiles without ever removing anyone (0% rejections on Pester); Like opens the game's native *"IT'S A MATCH!"* screen (`SCRN_App_Dating_Match`) with Jason's avatar alongside her photo and a native *Message \<Name\> on WhatUp!* prompt.
- Free ($0) WhatUp! meetup handoff dispatches her real in-game 3D ped (`model_key` + gym/beach `outfit_id`) to meet at her Vice City gym/beach or walk right up to Jason's crib, complete with skin-tone-matched nipples, areolas, and whitelisted `FEM_GENITALS`.

### Fappages — Native Smartphone Backpages Parody App (Free-Roam as Jason)
- Injects a native **Fappages** app tile & banner onto Jason's smartphone home screen with full keyboard, mouse, and controller support.
- Browse 10 Vice City escorts (Pricilla Pace, MonaLi$a, Vicki, Lexi, Zaria, Vanessa, Jada, Malena, Nicole, Serena) with native in-game portraits, classifieds listings, and a native *Text \<Name\> to Book ($...)* prompt that opens a real WhatUp! booking chat.
- Escorts walk up to Jason's crib (or meet at their club for pickup), feature skin-tone-matched nipples, areolas, and female genitals, and deduct their listed rate from Jason's real cash wallet when sent home.

### Mandy — Pipework (`COM_KBOS_NEIGHB`) Mission Hook & WhatUp! Bootycall
- **Pipework Hook:** Offers a native in-game choice modal to stay with Mandy after fixing her sink instead of Jason rejecting her, then hands control back cleanly to the mission when finished.
- **Post-Pipework Contacts & WhatUp!:** Automatically unlocks after completing *Pipework* (`COM_KBOS_NEIGHB`) while playing as Jason (stays hidden on pre-Pipework saves), with stock `CONTACT_MANDY` avatar, native typing indicator, reply, and `Text_Alert` chime.
- **Mode A (Away From Home):** Spawns Mandy outside her Key Lento house with a GPS route; drive over to pick her up — she joins Jason's native `CPedGroup` companion AI, boards and rides in vehicles naturally, and follows you home.
- **Mode B (At Jason's Crib):** Mandy walks right up the stairs to your deck/house in ~5 seconds via native navmesh.
- **Native Safehouse Prompts:** On foot at any safehouse near Mandy (or any Pester / Fappages companion), press the displayed native prompt key/button (e.g. `F` / `E` / `Y` for *Spend Time With*, `B` / `MOUSE3` / `X` for *Send Home* — respects custom bindings automatically). With two compatible guests nearby, *Spend Time* opens the native **Pair / Trio / Cancel** menu. Prompts hide inside vehicles so `F`/`Y` exits cars cleanly.

### Strangers on Jason's Phone (`card_grab` Capture)
- Strangers is included in `libvisf_pengvin.so` with no separate setup required (falls back to the game path in PengVIn's `config.toml` when locating the phone archive). In **PengVIn Launcher → Mods** / `config/visf-pengvin.toml`, enable **Intimacy Framework** and **Strangers (Jason's Phone)** (off by default). Leave **Club & Street Flirting (Jason)** on to meet new contacts.
- After a successful flirt, open Strangers on Jason's phone. Like a card to message the contact through WhatUp! and invite her back in her saved outfit. Press `Y` or `Delete` twice on a card to remove it. Restart to reuse a deleted slot.
- Up to 31 contacts and their portraits stay in the local `strangers` folder. Portraits are captured via `card_grab`. If capture fails, the contact stays saved without a new photo.

## Installation

### Installer (recommended)
1. Close the game, download `visf-pengvin.tar.gz` (or `.zip`) from GitHub Releases, extract it anywhere (keeping `visf-installer` next to `visf-pengvin/`), and launch `visf-installer` by double-clicking it or running `./visf-installer` in a terminal.
2. Pick your language and click **Install / Update** to install the mod and all **25 packs (196 positions)**. Optional texture patches are off by default — confirm your game folder and check them before installing if you want them. The installer generates patched copies under `visf-pengvin/overlays/` for PengVIn ABI 1.8 and leaves the original game archives untouched.
3. Open **PengVIn Launcher → Mods** and enable **VISF Intimacy**.

### Manual
1. Close the game and copy `visf-pengvin/` to `~/.local/share/PengVIn/mods/visf-pengvin/` (or your custom `title.mods` directory from PengVIn's `config.toml`).
2. *(Optional)* Download `pester-ui-patcher` (portraits & app icons in `ttdb_ui.ttpf`) and `mandy-areola-patcher` (Mandy's chest texture in `ttdb_peds_1_3.ttpf`), run `chmod +x pester-ui-patcher mandy-areola-patcher`, and create an `overlays/` directory inside the installed mod folder. Use `--patch-copy <src.ttpf> <out.ttpf>` with the original archive as input and `overlays/ttdb_ui.ttpf` or `overlays/ttdb_peds_1_3.ttpf` inside the mod folder as output. PengVIn ABI 1.8 loads these overlays without modifying the game archives.
3. Open **PengVIn Launcher → Mods** and enable **VISF Intimacy**.

### Via PengVIn Launcher (Builds from Source, Requires Rust)
1. Open **PengVIn Launcher → Mods → Browse → Sources**.
2. Paste `https://github.com/vltg-g/VISF-PengVIn` and click **+ Add**.
3. Click **Done**, select **VISF Intimacy**, and install it. Enable the mod before starting the game.

Check for **25 `pack.json` files** and **196 `.panim` files** under `visf-pengvin/packs/`. If an older source install reports *animation not found*, refresh the source and update the mod. The Launcher leaves game archives untouched.

## Known Issues

- Custom character scaling may break animation alignment. Use default scale (`1.0`) for proper alignment.
- Occasional dots/spots on skin: switch the in-game RT preset to Minimal and back to Full (no restart needed on PengVIn 0.3.3+; restart required on 0.3.2).

## Bug Reports

Click **Export Bug Report** in `visf-installer` to save a ZIP with anonymized diagnostics and logs (automatically saved to your Downloads folder) and open the GitHub bug report template. Please include your PengVIn version (confirm reproduction on a clean **PengVIn 0.3.2+** stable setup) and review the ZIP before attaching it to your issue.

## Building from Source

Requires Rust and Cargo. Both `pengvin-mod` (PengVIn `0.3.2`) and the upstream `VISF-linux` crates are vendored inside `vendor/`, so no external checkout is required.

```bash
cargo build --release --locked
```
Output library: `target/release/libvisf_pengvin.so`

Build the native GUI installer from the repository root:
```bash
cargo build --release --locked --manifest-path tools/visf-installer/Cargo.toml
```
Output executable: `tools/visf-installer/target/release/visf-installer`

Build the standalone patchers separately:
```bash
cargo build --release --locked --manifest-path tools/pester-ui-patcher/Cargo.toml
cargo build --release --locked --manifest-path tools/mandy-areola-patcher/Cargo.toml
```

Run tests in both languages:
```bash
cargo test --locked
VISF_TEST_LANGUAGE=pl cargo test --locked
cargo test --locked --manifest-path tools/visf-installer/Cargo.toml
```

## In-Game Controls (Customizable via `config/visf-pengvin.toml` / `intimacy-keys.ini`)

| Action | Keyboard | Controller |
| --- | --- | --- |
| Jack of Hearts Strip Club Shift (Clock In / Stage Pole / Private Dance / VIP Booth) | Native `CUiPrompt` (`E` / `G` / `B`) & Choice Modal | Native `CUiPrompt` (`Y` / `X` / `B`) & Choice Modal |
| Lucia Street Twerk & Solicitation (Any Outdoor Street) | `T` (on foot outdoors as Lucia/Mandy/Vicki, no `Shift`/`Ctrl`/`Alt`, no active companion) | `LB + D-Pad Down` (rebind VI OBody if using both) |
| Stripper Pole / Street Client Prompts | Native `CUiPrompt` (`E` / `G` / `B`) | Native `CUiPrompt` (`Y` / `X` / `B`) |
| Open Strangers / Pester / Fappages / WhatUp! | Phone controls (`Up` → select tile) | Phone controls (`D-Pad Up` → select tile) |
| Pester Swipe (Like / Dislike / Back) | Native on-screen hotkeys (`Enter` / `Backspace` / arrows) | Native on-screen buttons (`A` / `X` / `B`) |
| Start with Partner at Safehouse / Crib Furniture / Public Wall | Prompt key (`E` / `F`) | `Y` (on foot near partner/furniture/wall) |
| Parked Car — Front Seat / Hood / Trunk / Truck Bed / Side | Prompt key (`G` / `B`) | `X` (inside parked car or beside exterior) |
| Parked Car — Backseat / Open Pickup Truck Bed | Prompt key (`R` / `B`) | `B` (inside parked car — keeps `Y` free to exit) |
| Send Partner Home | Prompt key (`G` / `B`) | `X` (on foot at safehouse away from furniture) |
| Accept Mandy after Pipework Sink | Native Choice Modal / `F7` | Native Choice Modal |
| Quick Start (Pair / Trio / Cancel with two compatible guests) | `F8` | `LB + D-Pad Up` |
| Next / Previous Animation Stage | `]` / `[` or `PgUp` / `PgDn` | `LB + D-Pad Right / Left` |
| Next / Previous Whole Animation Pack | `\` (Next) / `Delete` (Prev) | `LB + X` / `L1 + Square` (Next), `LB + A` / `L1 + Cross` (Prev) |
| Speed Up / Slow Down | `+` / `-` | `LB + D-Pad Up / Down` |
| Cycle Scene Camera (Orbit / POV / Close-Up) | `F6` | `LB + RB` |
| Orbit Camera Pitch / Yaw / Zoom | Mouse / Scroll or `I`/`J`/`K`/`L` + `O`/`P` | Right Stick + `LT`/`RT` |
| Move / Lift / Rotate Whole Scene | `Numpad 4/6/8/2/7/9`, `/` `*` (`Numpad 0` target, `5` reset) | Hold `RB` + Left Stick (move), `RB` + Right Stick/D-Pad (height & rotate), `RB` + `L3`/`R3` (reset) |
| Cycle Undress Level | `F9` | `LB + Y` |
| Adjust Erection Angle | `Numpad 1` / `3` | — |
| Hide Scene Status Notifications | `config/visf-pengvin.toml` / PengVIn Launcher | `config/visf-pengvin.toml` / PengVIn Launcher |
| End Scene Cleanly | `Backspace` | `LB + B` |

> **`NextPack` note:** `Insert` is intentionally not bound by default because PengVIn uses `Insert` for its built-in `Partial press` overlay. Use `\` (Backslash) to jump to the next pack (in the TKL preset, `NudgeTarget` moved to `N`).  
> **Street Solicitation note:** Street Twerk & Solicitation works on any outdoor street across Leonida — stand on foot outdoors near road traffic or a parked car (~10–48 m) with no active companion and press `T` (KB, without holding `Shift`/`Ctrl`/`Alt`) or `LB + D-Pad Down` (Controller). Using the `EMOTES` radial wheel plays solo animations only and does not attract street clients.

## Credits & License

- **Upstream:** [`fxceless/VISF`](https://github.com/fxceless/VISF) — GPL-3.0-or-later (including community contributions such as `mxft`'s `#124`).
- **License:** Licensed under **GPL-3.0-or-later** — see `LICENSE`. Contains zero copyrighted game files, textures, or executables.
