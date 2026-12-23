use std::sync::OnceLock;
use visf_locales::{Catalog, Language};

// Native labels and the phone data models retain pointers for the entire session.
static ACTIVE: OnceLock<&'static Catalog> = OnceLock::new();

pub fn set_language(language: Language) {
    ACTIVE.get_or_init(|| language.catalog());
}

pub(crate) fn tr() -> &'static Catalog {
    ACTIVE.get_or_init(|| {
        #[cfg(test)]
        if std::env::var("VISF_TEST_LANGUAGE").as_deref() == Ok("pl") {
            return Language::Polish.catalog();
        }
        Language::default().catalog()
    })
}
