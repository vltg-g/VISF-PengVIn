use pengvin_mod::config::{Config, ConfigChoiceFn};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Polish,
    English,
}

/// Index of the default choice in `["PL", "EN"]` — English for a clean install.
pub const DEFAULT_CHOICE: u32 = 1;

impl Language {
    pub fn from_index(index: u32) -> Self {
        match index {
            0 => Self::Polish,
            _ => Self::English,
        }
    }

    pub fn restart_notice(self) -> &'static str {
        match self {
            Self::Polish => "VISF: uruchom grę ponownie, żeby włączyć język polski.",
            Self::English => "VISF: restart the game to switch to English.",
        }
    }
}

// PengVIn copies labels during init and then seals the registry. Read the saved
// choice before installing anything; never re-install hooks in a UI callback.
pub fn register(cfg: Config, callback: ConfigChoiceFn) -> Option<Language> {
    let id = cfg.register_choice(
        "intimacy.language",
        "Język / Language",
        "Zmiana języka moda wymaga ponownego uruchomienia gry. / Restart the game to apply.",
        &["PL", "EN"],
        DEFAULT_CHOICE,
        Some(callback),
        0,
    )?;
    Some(Language::from_index(cfg.get_choice(id)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_order_and_invalid_fallback() {
        assert_eq!(Language::from_index(0), Language::Polish);
        assert_eq!(Language::from_index(1), Language::English);
        assert_eq!(Language::from_index(u32::MAX), Language::English);
        assert_eq!(Language::from_index(DEFAULT_CHOICE), Language::English);
        assert!(Language::Polish.restart_notice().contains("ponownie"));
        assert!(Language::English.restart_notice().contains("restart"));
    }
}
