# VISF localization

The mod, native backend and installer share this crate. Cargo compiles the catalogs into the binaries. The release needs no external translation files.

- `en.toml` defines the keys and fallback values. An omitted key in another catalog inherits its English value. The build rejects unknown keys and NUL bytes.
- `[text]` supplies Rust strings. `[native]` supplies static NUL-terminated C strings for the phone and native menus. `[format]` generates methods with named Rust placeholders. Their argument order follows the first occurrence of each name in the English text. Keep this order stable in English. Translations may reorder or omit placeholders.
- Keep game control tokens such as `~INPUT_CELLPHONE_SELECT~`, model IDs, setting keys, INI values and pack metadata unchanged. In particular, `pack.rs` classifies animations using the original `label` in each `pack.json`.

To add a language, create `<code>.toml` with its native `language_name` in `[text]` and append a variant to `languages!` in `lib.rs`. The catalog constant is the uppercase code with hyphens replaced by underscores. Keep Polish at index 0 and English at index 1. Both menus use the registry order.

Set the session language before initializing any native data. The game retains pointers to registered strings, so changes in the Launcher apply on the next launch. Run `cargo test --locked` and `VISF_TEST_LANGUAGE=pl cargo test --locked` from the repository root.
