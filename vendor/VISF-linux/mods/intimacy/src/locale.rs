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

pub(crate) fn pack_label<'a>(id: &str, fallback: &'a str) -> &'a str {
    let catalog = tr();
    match id {
        "foot_balance" => catalog.foot_balance,
        "foot_edge" => catalog.foot_edge,
        "foot_tandem" => catalog.foot_tandem,
        _ => fallback,
    }
}

pub(crate) fn foot_stage_label(pack: &str, stage: &str) -> Option<&'static str> {
    let catalog = tr();
    Some(match (pack, stage) {
        ("foot_balance", "01_raised_leg") => catalog.foot_raised_leg,
        ("foot_balance", "02_ankle_hold") => catalog.foot_ankle_hold,
        ("foot_balance", "03_standing_step") => catalog.foot_standing_step,
        ("foot_balance", "04_seated_balance") => catalog.foot_seated_balance,
        ("foot_balance", "05_reclining_hold") => catalog.foot_reclining_hold,
        ("foot_balance", "06_forward_lean") => catalog.foot_forward_lean,
        ("foot_balance", "07_seated_across") => catalog.foot_seated_across,
        ("foot_balance", "08_seated_behind") => catalog.foot_seated_behind,
        ("foot_balance", "09_kneeling_reach") => catalog.foot_kneeling_reach,
        ("foot_balance", "10_folded_knees") => catalog.foot_folded_knees,
        ("foot_balance", "11_chest_rest") => catalog.foot_chest_rest,
        ("foot_balance", "12_high_rest") => catalog.foot_high_rest,
        ("foot_balance", "13_playful_touch") => catalog.foot_playful_touch,
        ("foot_balance", "14_shoulder_rest") => catalog.foot_shoulder_rest,
        ("foot_edge", "01_table_edge") => catalog.foot_table_edge,
        ("foot_tandem", "01_kneeling_kiss") => catalog.foot_kneeling_kiss,
        _ => return None,
    })
}

#[test]
fn foot_play_labels_cover_every_bundled_stage() {
    let Some(root) = crate::pack::bundled_packs_root() else { return };
    let check = |title: &str, original: &str| {
        assert!(!title.is_empty());
        if tr().code == "pl" {
            assert_ne!(title, original);
        } else {
            assert_eq!(title, original);
        }
    };
    for id in ["foot_balance", "foot_edge", "foot_tandem"] {
        let pack = crate::pack::load_pack_dir(&root.join(id)).unwrap();
        check(pack_label(id, ""), &pack.name);
        for stage in &pack.stages {
            check(foot_stage_label(id, &stage.id).unwrap(), &stage.label);
        }
    }
    assert_eq!(pack_label("custom", "Custom"), "Custom");
    assert_eq!(foot_stage_label("custom", "01_raised_leg"), None);
    assert_eq!(foot_stage_label("foot_balance", "custom"), None);
}
