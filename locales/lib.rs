//! Shared by the mod, its native UI and the standalone installer.
include!(concat!(env!("OUT_DIR"), "/catalogs.rs"));

pub const LANGUAGE_KEY: &str = "intimacy.language";

// Append only. The order is PengVIn's persisted choice index, not alphabetical.
macro_rules! languages {
    ($($variant:ident => $catalog:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        #[repr(u32)]
        pub enum Language { $($variant),+ }

        impl Language {
            pub const ALL: &[Self] = &[$(Self::$variant),+];

            pub fn catalog(self) -> &'static Catalog {
                match self { $(Self::$variant => &$catalog),+ }
            }
        }
    };
}

languages! {
    Polish => PL,
    English => EN,
    French => FR,
    German => DE,
    Italian => IT,
    SpanishSpain => ES_ES,
    SpanishMexico => ES_MX,
    PortugueseBrazil => PT_BR,
    Russian => RU,
    Japanese => JA,
    Korean => KO,
    ChineseSimplified => ZH_CN,
    ChineseTraditional => ZH_TW,
}

impl Default for Language {
    fn default() -> Self {
        Self::English
    }
}

impl Language {
    pub fn from_index(index: u32) -> Self {
        Self::ALL.get(index as usize).copied().unwrap_or_default()
    }

    pub const fn index(self) -> u32 {
        self as u32
    }

    // egui's bundled default fonts have no CJK glyphs, so the installer lists
    // CJK languages under their Latin names. Native UIs keep `language_name`.
    pub fn installer_name(self) -> &'static str {
        match self {
            Self::Japanese => "Japanese (ja)",
            Self::Korean => "Korean (ko)",
            Self::ChineseSimplified => "Chinese Simplified (zh-CN)",
            Self::ChineseTraditional => "Chinese Traditional (zh-TW)",
            _ => self.catalog().language_name,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_language_choices() {
        let expected = [
            (0, Language::Polish, "pl"),
            (1, Language::English, "en"),
            (2, Language::French, "fr"),
            (3, Language::German, "de"),
            (4, Language::Italian, "it"),
            (5, Language::SpanishSpain, "es-ES"),
            (6, Language::SpanishMexico, "es-MX"),
            (7, Language::PortugueseBrazil, "pt-BR"),
            (8, Language::Russian, "ru"),
            (9, Language::Japanese, "ja"),
            (10, Language::Korean, "ko"),
            (11, Language::ChineseSimplified, "zh-CN"),
            (12, Language::ChineseTraditional, "zh-TW"),
        ];
        assert_eq!(Language::ALL.len(), expected.len());
        for (index, language, code) in expected {
            assert_eq!(language.index(), index);
            assert_eq!(Language::from_index(index), language);
            assert_eq!(language.catalog().code, code);
        }
        assert_eq!(Language::default(), Language::English);
        for &language in Language::ALL {
            assert_eq!(Language::from_index(language.index()), language);
            assert!(!language.catalog().language_name.is_empty());
            assert!(!language.catalog().restart_notice.is_empty());
            assert!(!language.catalog().launcher_enabled_label.is_empty());
        }
        assert_eq!(Language::from_index(u32::MAX), Language::English);
        assert_eq!(Language::from_index(13), Language::English);
    }

    #[test]
    fn installer_names_avoid_cjk_glyphs() {
        for &language in Language::ALL {
            let name = language.installer_name();
            assert!(
                !name.chars().any(|c| ('\u{2E80}'..='\u{9FFF}').contains(&c)
                    || ('\u{AC00}'..='\u{D7AF}').contains(&c)
                    || ('\u{F900}'..='\u{FAFF}').contains(&c)),
                "{}: {name}",
                language.catalog().code
            );
        }
        assert_eq!(Language::Polish.installer_name(), "Polski");
        assert_eq!(Language::French.installer_name(), "Français");
        assert_eq!(Language::Japanese.installer_name(), "Japanese (ja)");
        assert_eq!(Language::Korean.installer_name(), "Korean (ko)");
        assert_eq!(
            Language::ChineseSimplified.installer_name(),
            "Chinese Simplified (zh-CN)"
        );
        assert_eq!(
            Language::ChineseTraditional.installer_name(),
            "Chinese Traditional (zh-TW)"
        );
    }

    #[test]
    fn every_catalog_formats_every_call() {
        for &language in Language::ALL {
            let code = language.catalog().code;
            let text = language.catalog();
            let check = |value: String| {
                assert!(!value.contains('{') && !value.contains('}'), "{code}: {value}");
                assert!(!value.is_empty(), "{code}: empty");
            };
            let value = text.strangers_message("Rosie");
            assert!(value.contains("Rosie"), "{code}: {value}");
            check(text.scene_speed(1.25));
            check(text.companion_tip(10, "Alex", 42));
            check(text.installer_skipped("x.bak"));
            check(text.installer_missing_file("a.ttpf"));
            check(text.installer_missing_package("lib.so", "/pkg"));
            check(text.installer_invalid_config("cfg.toml"));
            check(text.installer_backup("b.bak"));
            check(text.installer_copy_failed("c"));
            check(text.installer_install_failed("d"));
        }
    }

    #[test]
    fn both_catalogs_supply_native_and_formatted_labels() {
        let en = Language::English.catalog();
        let pl = Language::Polish.catalog();
        assert_eq!((en.code, pl.code), ("en", "pl"));
        assert_eq!((en.language_name, pl.language_name), ("English", "Polski"));
        assert_eq!(en.launcher_enabled_label, "Intimacy Framework");
        assert_eq!(pl.launcher_enabled_label, "Sceny intymne");
        assert_eq!(en.whatup_msg_typing, c"Mandy is typing...");
        assert_eq!(pl.whatup_msg_typing, c"Mandy pisze...");
        assert_eq!(en.strangers_message("Rosie"), "Message Rosie on WhatUp!");
        assert_eq!(pl.strangers_message("Rosie"), "Napisz na WhatUp! – Rosie");
        assert_eq!(en.scene_speed(1.25), "Speed: 1.2x");
        assert_eq!(pl.scene_speed(1.25), "Tempo: 1.2x");
        assert_eq!(
            pl.companion_tip(10, "Alex", 42),
            "Napiwek od Alex: +$10! (Gotówka: $42)"
        );
    }
}
