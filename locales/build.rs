//! Compile UTF-8 TOML into typed, static strings and checked format! calls.
//! No file access, allocation or CString conversion during native label lookups.
use std::{collections::BTreeMap, env, fmt::Write, fs, path::PathBuf};

type Entries = BTreeMap<(String, String), String>;

fn read(code: &str) -> Entries {
    let source = fs::read_to_string(format!("{code}.toml")).unwrap();
    let doc = toml_edit::Document::parse(&source).unwrap();
    let mut entries = Entries::new();
    for (section, table) in doc.iter() {
        assert!(
            matches!(section, "text" | "native" | "format"),
            "{code}: {section}"
        );
        for (key, item) in table.as_table().unwrap().iter() {
            let value = item.as_str().unwrap();
            assert!(!value.contains('\0'), "{code}: NUL in {key}");
            entries.insert((section.into(), key.into()), value.into());
        }
    }
    entries
}

fn main() {
    println!("cargo:rerun-if-changed=.");
    let en = read("en");
    let mut translations = BTreeMap::new();
    for entry in fs::read_dir(".").unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "toml") {
            continue;
        }
        let code = path.file_stem().unwrap().to_str().unwrap();
        if matches!(code, "Cargo" | "en") {
            continue;
        }
        let entries = read(code);
        for key in entries.keys() {
            assert!(en.contains_key(key), "{code}: unknown key {key:?}");
        }
        translations.insert(code.to_owned(), entries);
    }

    let mut out = String::from("pub struct Catalog { pub code: &'static str,\n");
    for (section, key) in en.keys() {
        let ty = match section.as_str() {
            "text" => "str",
            "native" => "std::ffi::CStr",
            _ => continue,
        };
        writeln!(out, "pub {key}: &'static {ty},").unwrap();
    }
    out.push_str("}\nimpl Catalog {\n");
    // The English placeholder order defines the API. Translations can reorder,
    // repeat or omit named arguments. Rust checks the actual format strings.
    for (id @ (section, key), value) in &en {
        if section != "format" {
            continue;
        }
        write!(out, "pub fn {key}(&self").unwrap();
        let mut args = Vec::new();
        for field in value.split('{').skip(1) {
            let name = field.split([':', '}']).next().unwrap();
            assert!(!name.is_empty(), "use named arguments in {key}");
            if !args.contains(&name) {
                args.push(name);
                write!(out, ", {name}: impl std::fmt::Display").unwrap();
            }
        }
        out.push_str(") -> String { match self.code {\n");
        for (code, entries) in &translations {
            if let Some(local) = entries.get(id) {
                writeln!(out, "{code:?} => format!({local:?}),").unwrap();
            }
        }
        writeln!(out, "_ => format!({value:?}), }} }}").unwrap();
    }
    out.push_str("}\n");
    translations.insert("en".into(), en.clone());
    for (code, entries) in translations {
        let name = code.to_ascii_uppercase().replace('-', "_");
        writeln!(
            out,
            "pub static {name}: Catalog = Catalog {{ code: {code:?},"
        )
        .unwrap();
        for (id @ (section, key), base) in &en {
            if section == "format" {
                continue;
            }
            let prefix = if section == "native" { "c" } else { "" };
            let value = entries.get(id).unwrap_or(base);
            writeln!(out, "{key}: {prefix}{value:?},").unwrap();
        }
        out.push_str("};\n");
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("catalogs.rs"),
        out,
    )
    .unwrap();
}
