use pengvin_mod::{
    Host,
    config::{ConfigChoiceFn, ConfigId},
};
use std::path::Path;
use visf_locales::LANGUAGE_KEY;

// The installer and the backend use this same append-only enum and choice order.
pub use visf_locales::Language;
pub const DEFAULT_CHOICE: u32 = Language::English.index();

fn saved_choice(text: &str) -> Option<Language> {
    let doc = toml_edit::Document::parse(text).ok()?;
    let index = u32::try_from(doc.get(LANGUAGE_KEY)?.as_integer()?).ok()?;
    Some(Language::from_index(index))
}

// PengVIn copies the label before it returns the first choice handle. Use the
// saved file for that label alone. The SDK controls the actual session choice.
pub fn register(host: Host, callback: ConfigChoiceFn) -> Option<(Language, ConfigId)> {
    let initial = Path::new(host.data_dir())
        .parent()
        .and_then(Path::parent)
        .and_then(|dir| std::fs::read_to_string(dir.join("config/visf-pengvin.toml")).ok())
        .and_then(|text| saved_choice(&text))
        .unwrap_or_default()
        .catalog();
    let options: Vec<_> = Language::ALL
        .iter()
        .map(|lang| lang.catalog().language_name)
        .collect();
    let cfg = host.config();
    let id = cfg.register_choice(
        LANGUAGE_KEY,
        initial.language_label,
        initial.language_help,
        &options,
        DEFAULT_CHOICE,
        Some(callback),
        0,
    )?;
    Some((Language::from_index(cfg.get_choice(id)), id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_order_and_invalid_fallback() {
        assert_eq!(Language::ALL.len(), 13);
        assert_eq!(Language::from_index(0), Language::Polish);
        assert_eq!(Language::from_index(1), Language::English);
        assert_eq!(Language::from_index(2), Language::French);
        assert_eq!(Language::from_index(12), Language::ChineseTraditional);
        assert_eq!(Language::from_index(13), Language::English);
        assert_eq!(Language::from_index(u32::MAX), Language::English);
        assert_eq!(Language::from_index(DEFAULT_CHOICE), Language::English);
        let names: Vec<_> = Language::ALL
            .iter()
            .map(|lang| lang.catalog().language_name)
            .collect();
        assert_eq!(names[0], "Polski");
        assert_eq!(names[1], "English");
        assert_eq!(names[9], "日本語");
        assert_eq!(names[12], "繁體中文");
        for (index, &language) in Language::ALL.iter().enumerate() {
            assert_eq!(
                saved_choice(&format!(r#""intimacy.language" = {index}"#)),
                Some(language)
            );
        }
        assert!(
            Language::Polish
                .catalog()
                .restart_notice
                .contains("ponownie")
        );
        assert!(
            Language::English
                .catalog()
                .restart_notice
                .contains("restart")
        );
        assert_eq!(
            saved_choice(r#""intimacy.language" = 0"#),
            Some(Language::Polish)
        );
        for text in [
            "",
            "invalid",
            r#""intimacy.language" = -1"#,
            r#""intimacy.language" = 999"#,
        ] {
            assert_eq!(saved_choice(text).unwrap_or_default(), Language::English);
        }
    }
}
