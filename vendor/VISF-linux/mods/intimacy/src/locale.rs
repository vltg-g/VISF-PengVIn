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

// Keep the manifest label intact for audio and facial animation classification.
pub(crate) fn trio_label<'a>(anchor: Option<&str>, id: &str, fallback: &'a str) -> &'a str {
    if anchor != Some("trio_mff") {
        return fallback;
    }
    let catalog = tr();
    match id {
        "01_reverse_seat" => catalog.mff_reverse_seat,
        "02_high_arch" => catalog.mff_high_arch,
        "03_kneeling_chain" => catalog.mff_kneeling_chain,
        "04_standing_pivot" => catalog.mff_standing_pivot,
        "05_leaning_back" => catalog.mff_leaning_back,
        "06_open_hold" => catalog.mff_open_hold,
        "07_standing_reach" => catalog.mff_standing_reach,
        "08_tandem_ride" => catalog.mff_tandem_ride,
        "09_riding_kiss" => catalog.mff_riding_kiss,
        "10_face_to_face" => catalog.mff_face_to_face,
        "11_prone" => catalog.mff_prone,
        "12_kneeling_caress" => catalog.mff_kneeling_caress,
        "13_double_touch" => catalog.mff_double_touch,
        "14_close_caress" => catalog.mff_close_caress,
        "15_holding_hands" => catalog.mff_holding_hands,
        "16_standing_embrace" => catalog.mff_standing_embrace,
        "17_kiss_and_hold" => catalog.mff_kiss_and_hold,
        "18_three_way_kiss" => catalog.mff_three_way_kiss,
        "19_reclining_kiss" => catalog.mff_reclining_kiss,
        "20_seated_kiss_right" => catalog.mff_seated_kiss_right,
        "21_seated_kiss_left" => catalog.mff_seated_kiss_left,
        "22_side_embrace" => catalog.mff_side_embrace,
        "23_resting_together" => catalog.mff_resting_together,
        _ => fallback,
    }
}

#[test]
fn mff_toasts_cover_every_bundled_stage() {
    let Some(root) = crate::pack::bundled_packs_root() else { return };
    let pack = crate::pack::load_pack_dir(&root.join("threesome_mff")).unwrap();
    let anchor = Some(pack.anchor_type.as_str());
    for stage in &pack.stages {
        let title = trio_label(anchor, &stage.id, "");
        assert!(!title.is_empty(), "missing translation for {}", stage.id);
        if tr().code == "pl" {
            assert_ne!(title, stage.label);
        } else {
            assert_eq!(title, stage.label);
        }
    }
    assert_eq!(trio_label(anchor, "custom", "Custom"), "Custom");
    assert_eq!(trio_label(Some("trio_fff"), "01_reverse_seat", "Other"), "Other");
}
