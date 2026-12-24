//! 100% Native in-game In-Game Choice Dialog (`FeedsRoot.ModalDialogFeed`, Channel 7).
//!
//! Uses the game's own `modal_dialogue_template` (`11f05000_bin.dat`):
//! - `ModalItemCtor` (`0x14237F610`), `PostModalDialog` (`0x14225CCB0`), `DismissFeedItem` (`0x14225D290`).
//! - Labels served natively through `bbc_mods::pause_entries::set_label` (`0xBEBE_5000..0xBEBE_5004`).
//! - Input handled natively by the game's own `uiScreenHotkeyBehavior` (`AcceptButton`, `OptionButton`,
//!   `BackButton`), which automatically displays Keyboard key caps / Xbox glyphs / PlayStation glyphs
//!   via `larp-game::prompts` and works seamlessly on Keyboard+Mouse AND Controller.
//! - Button events observed cleanly via `UIEventBus::Dispatch` (`0x14224CD60`, channel `0` =
//!   `UI_EVENT_CHANNEL_FEED`, `FeedAccept` / `FeedOption` / `FeedBack`).

use crate::locale::tr;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicUsize, Ordering};

use crate::rva::{is_valid_ptr, rd};

pub static ORIG_UI_EVENT_DISPATCH: AtomicUsize = AtomicUsize::new(0);

// Disjoint custom label hashes (`native_screen` 0xBEBE_0xxx, `undress` 1xxx, `radio` 2xxx, `wardrobe` 3xxx-4xxx).
pub const TXT_KITCHEN_TITLE: u32 = 0xBEBE_5000;
pub const TXT_KITCHEN_BODY: u32 = 0xBEBE_5001;
pub const TXT_CHOICE_BIKINI: u32 = 0xBEBE_5002;
pub const TXT_CHOICE_NUDE: u32 = 0xBEBE_5003;
pub const TXT_CHOICE_DECLINE: u32 = 0xBEBE_5004;
pub const TXT_CRIB_BODY: u32 = 0xBEBE_5005;
pub const TXT_ESCORT_TITLE: u32 = 0xBEBE_5006;
pub const TXT_ESCORT_BODY: u32 = 0xBEBE_5007;
pub const TXT_CHOICE_KEEP_OUTFIT: u32 = 0xBEBE_5008;
pub const TXT_CHOICE_KEEP_OUTFITS_MALE: u32 = 0xBEBE_5009;
pub const TXT_STREET_TITLE: u32 = 0xBEBE_500A;
pub const TXT_STREET_BODY: u32 = 0xBEBE_500B;
pub const TXT_STREET_KEEP_OUTFIT: u32 = 0xBEBE_500C;
pub const TXT_STREET_NAKED: u32 = 0xBEBE_500D;
pub const TXT_STREET_DECLINE: u32 = 0xBEBE_500E;
pub const TXT_FLIRT_TITLE: u32 = 0xBEBE_5010;
pub const TXT_FLIRT_BODY: u32 = 0xBEBE_5011;
pub const TXT_FLIRT_SMOOTH: u32 = 0xBEBE_5012;
pub const TXT_FLIRT_BOLD: u32 = 0xBEBE_5013;
pub const TXT_FLIRT_BACK: u32 = 0xBEBE_5014;
pub const TXT_CLUB_CLOCKIN_TITLE: u32 = 0xBEBE_5020;
pub const TXT_CLUB_CLOCKIN_BODY: u32 = 0xBEBE_5021;
pub const TXT_CLUB_CLOCKIN_LINGERIE: u32 = 0xBEBE_5022;
pub const TXT_CLUB_CLOCKIN_KEEP: u32 = 0xBEBE_5023;
pub const TXT_CLUB_CLOCKIN_CANCEL: u32 = 0xBEBE_5024;
pub const TXT_CLUB_OFFER_TITLE: u32 = 0xBEBE_5025;
pub const TXT_CLUB_OFFER_BODY: u32 = 0xBEBE_5026;
pub const TXT_CLUB_OFFER_LAP: u32 = 0xBEBE_5027;
pub const TXT_CLUB_OFFER_VIP: u32 = 0xBEBE_5028;
pub const TXT_CLUB_OFFER_CANCEL: u32 = 0xBEBE_5029;
pub const TXT_CLUB_UPSELL_TITLE: u32 = 0xBEBE_502A;
pub const TXT_CLUB_UPSELL_BODY: u32 = 0xBEBE_502B;
pub const TXT_CLUB_UPSELL_HAPPY: u32 = 0xBEBE_502C;
pub const TXT_CLUB_UPSELL_STRIP: u32 = 0xBEBE_502D;
pub const TXT_CLUB_UPSELL_CANCEL: u32 = 0xBEBE_502E;
pub const TXT_LUCIA_LISTING_TITLE: u32 = 0xBEBE_5030;
pub const TXT_LUCIA_LISTING_BODY: u32 = 0xBEBE_5031;
pub const TXT_LUCIA_LISTING_STD: u32 = 0xBEBE_5032;
pub const TXT_LUCIA_LISTING_VIP: u32 = 0xBEBE_5033;
pub const TXT_LUCIA_LISTING_PAUSE: u32 = 0xBEBE_5034;
pub const TXT_INCALL_COUCH_TITLE: u32 = 0xBEBE_5035;
pub const TXT_INCALL_COUCH_BODY: u32 = 0xBEBE_5036;
pub const TXT_INCALL_COUCH_LAP: u32 = 0xBEBE_5037;
pub const TXT_INCALL_COUCH_VIP: u32 = 0xBEBE_5038;
pub const TXT_INCALL_COUCH_CANCEL: u32 = 0xBEBE_5039;
pub const TXT_INCALL_STAND_TITLE: u32 = 0xBEBE_5040;
pub const TXT_INCALL_STAND_BODY: u32 = 0xBEBE_5041;
pub const TXT_INCALL_STAND_DANCE: u32 = 0xBEBE_5042;
pub const TXT_INCALL_STAND_VIP: u32 = 0xBEBE_5043;
pub const TXT_INCALL_STAND_CANCEL: u32 = 0xBEBE_5044;

// Verified `UI_EVENT_CHANNEL_FEED` (`channel == 0`) button event hashes (`0x1427E6650`, `0x1428B9857`).
const UI_CHANNEL_FEED: u32 = 0;
const HASH_FEED_ACCEPT: u32 = 0x9840_1679; // joaat("feedaccept") -> AcceptButton (A / Cross / Enter)
const HASH_FEED_OPTION: u32 = 0x13AC_F073; // joaat("feedoption") -> OptionButton (X / Square / X)
const HASH_FEED_BACK: u32 = 0xE925_4527;   // joaat("feedback")   -> BackButton   (B / Circle / Backspace)

const CHOICE_NONE: u8 = 0;
const CHOICE_BIKINI: u8 = 1;
const CHOICE_NUDE: u8 = 2;
const CHOICE_DECLINE: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KitchenChoice {
    Bikini,
    Nude,
    Decline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlirtApproach {
    Smooth,
    Bold,
    WalkAway,
}

const MODAL_KIND_CRIB: u8 = 0;
const MODAL_KIND_MISSION: u8 = 1;
const MODAL_KIND_STREET: u8 = 2;
const MODAL_KIND_FLIRT: u8 = 3;
const MODAL_KIND_CLUB_CLOCKIN: u8 = 4;
const MODAL_KIND_CLUB_OFFER: u8 = 5;
const MODAL_KIND_CLUB_UPSELL: u8 = 6;
const MODAL_KIND_LUCIA_LISTING: u8 = 7;
const MODAL_KIND_INCALL_COUCH: u8 = 8;
const MODAL_KIND_INCALL_STANDING: u8 = 9;

const MODAL_KIND_GUESTS: u8 = 10;
const TXT_GUESTS: u32 = 0xBEBE_5050;
const TXT_GUEST_BODY: u32 = 0xBEBE_5051;
const TXT_PAIR: u32 = 0xBEBE_5052;
const TXT_TRIO: u32 = 0xBEBE_5053;
const TXT_CANCEL: u32 = 0xBEBE_5054;

static PAIR_GUEST: std::sync::Mutex<Option<crate::bootycall::GuestSelection>> = std::sync::Mutex::new(None);

static MODAL_HANDLE: AtomicU32 = AtomicU32::new(0);
static MODAL_PENDING_OPEN: AtomicBool = AtomicBool::new(false);
static MODAL_FROM_MISSION: AtomicBool = AtomicBool::new(false);
static MODAL_KIND: AtomicU8 = AtomicU8::new(MODAL_KIND_CRIB);
static PENDING_CHOICE: AtomicU8 = AtomicU8::new(CHOICE_NONE);

/// Registers all native text labels for the Mandy kitchen choice modal via `bbc-mods`'s text lookup hook.
pub fn register_labels() {
    bbc_mods::pause_entries::set_label(TXT_GUESTS, Some(tr().menu_guests));
    bbc_mods::pause_entries::set_label(TXT_PAIR, Some(tr().menu_pair));
    bbc_mods::pause_entries::set_label(TXT_TRIO, Some(tr().menu_trio));
    bbc_mods::pause_entries::set_label(TXT_CANCEL, Some(tr().menu_cancel));
    bbc_mods::pause_entries::set_label(TXT_KITCHEN_TITLE, Some(tr().menu_kitchen_title));
    bbc_mods::pause_entries::set_label(
        TXT_KITCHEN_BODY,
        Some(tr().menu_kitchen_body),
    );
    bbc_mods::pause_entries::set_label(
        TXT_CRIB_BODY,
        Some(tr().menu_crib_body),
    );
    bbc_mods::pause_entries::set_label(TXT_CHOICE_BIKINI, Some(tr().menu_choice_bikini));
    bbc_mods::pause_entries::set_label(TXT_CHOICE_KEEP_OUTFIT, Some(tr().menu_choice_keep_outfit));
    bbc_mods::pause_entries::set_label(TXT_CHOICE_KEEP_OUTFITS_MALE, Some(tr().menu_choice_keep_outfits_male));
    bbc_mods::pause_entries::set_label(TXT_CHOICE_NUDE, Some(tr().menu_choice_nude));
    bbc_mods::pause_entries::set_label(TXT_CHOICE_DECLINE, Some(tr().menu_choice_decline));
    bbc_mods::pause_entries::set_label(TXT_ESCORT_TITLE, Some(tr().menu_escort_title));
    bbc_mods::pause_entries::set_label(
        TXT_ESCORT_BODY,
        Some(tr().menu_escort_body),
    );
    bbc_mods::pause_entries::set_label(TXT_STREET_TITLE, Some(tr().menu_street_title));
    bbc_mods::pause_entries::set_label(
        TXT_STREET_BODY,
        Some(tr().menu_street_body),
    );
    bbc_mods::pause_entries::set_label(TXT_STREET_KEEP_OUTFIT, Some(tr().menu_street_keep_outfit));
    bbc_mods::pause_entries::set_label(TXT_STREET_NAKED, Some(tr().menu_street_naked));
    bbc_mods::pause_entries::set_label(TXT_STREET_DECLINE, Some(tr().menu_street_decline));
    bbc_mods::pause_entries::set_label(TXT_FLIRT_TITLE, Some(tr().menu_flirt_title));
    bbc_mods::pause_entries::set_label(TXT_FLIRT_BODY, Some(tr().menu_flirt_body));
    bbc_mods::pause_entries::set_label(TXT_FLIRT_SMOOTH, Some(tr().menu_flirt_smooth));
    bbc_mods::pause_entries::set_label(TXT_FLIRT_BOLD, Some(tr().menu_flirt_bold));
    bbc_mods::pause_entries::set_label(TXT_FLIRT_BACK, Some(tr().menu_flirt_back));
    bbc_mods::pause_entries::set_label(TXT_CLUB_CLOCKIN_TITLE, Some(tr().menu_club_clockin_title));
    bbc_mods::pause_entries::set_label(
        TXT_CLUB_CLOCKIN_BODY,
        Some(tr().menu_club_clockin_body),
    );
    bbc_mods::pause_entries::set_label(TXT_CLUB_CLOCKIN_LINGERIE, Some(tr().menu_club_clockin_lingerie));
    bbc_mods::pause_entries::set_label(TXT_CLUB_CLOCKIN_KEEP, Some(tr().menu_club_clockin_keep));
    bbc_mods::pause_entries::set_label(TXT_CLUB_CLOCKIN_CANCEL, Some(tr().menu_choice_decline));
    bbc_mods::pause_entries::set_label(TXT_CLUB_OFFER_TITLE, Some(tr().menu_club_offer_title));
    bbc_mods::pause_entries::set_label(
        TXT_CLUB_OFFER_BODY,
        Some(tr().menu_club_offer_body),
    );
    bbc_mods::pause_entries::set_label(TXT_CLUB_OFFER_LAP, Some(tr().menu_club_offer_lap));
    bbc_mods::pause_entries::set_label(TXT_CLUB_OFFER_VIP, Some(tr().menu_club_offer_vip));
    bbc_mods::pause_entries::set_label(TXT_CLUB_OFFER_CANCEL, Some(tr().menu_club_offer_cancel));
    bbc_mods::pause_entries::set_label(TXT_CLUB_UPSELL_TITLE, Some(tr().menu_club_upsell_title));
    bbc_mods::pause_entries::set_label(
        TXT_CLUB_UPSELL_BODY,
        Some(tr().menu_club_upsell_body),
    );
    bbc_mods::pause_entries::set_label(TXT_CLUB_UPSELL_HAPPY, Some(tr().menu_club_upsell_happy));
    bbc_mods::pause_entries::set_label(TXT_CLUB_UPSELL_STRIP, Some(tr().menu_club_upsell_strip));
    bbc_mods::pause_entries::set_label(TXT_CLUB_UPSELL_CANCEL, Some(tr().menu_club_upsell_cancel));
    bbc_mods::pause_entries::set_label(TXT_LUCIA_LISTING_TITLE, Some(tr().menu_lucia_listing_title));
    bbc_mods::pause_entries::set_label(
        TXT_LUCIA_LISTING_BODY,
        Some(tr().menu_lucia_listing_body),
    );
    bbc_mods::pause_entries::set_label(TXT_LUCIA_LISTING_STD, Some(tr().menu_lucia_listing_std));
    bbc_mods::pause_entries::set_label(TXT_LUCIA_LISTING_VIP, Some(tr().menu_lucia_listing_vip));
    bbc_mods::pause_entries::set_label(TXT_LUCIA_LISTING_PAUSE, Some(tr().menu_lucia_listing_pause));
    bbc_mods::pause_entries::set_label(TXT_INCALL_COUCH_TITLE, Some(tr().menu_incall_couch_title));
    bbc_mods::pause_entries::set_label(TXT_INCALL_COUCH_CANCEL, Some(tr().menu_choice_decline));
    bbc_mods::pause_entries::set_label(TXT_INCALL_STAND_TITLE, Some(tr().menu_incall_couch_title));
    bbc_mods::pause_entries::set_label(TXT_INCALL_STAND_CANCEL, Some(tr().menu_choice_decline));
}

/// Maps a `UI_EVENT_CHANNEL_FEED` hash payload to a `KitchenChoice`.
#[inline]
pub(crate) fn map_feed_event_hash(hash: u32) -> Option<KitchenChoice> {
    match hash {
        HASH_FEED_ACCEPT => Some(KitchenChoice::Bikini),
        HASH_FEED_OPTION => Some(KitchenChoice::Nude),
        HASH_FEED_BACK => Some(KitchenChoice::Decline),
        _ => None,
    }
}

/// Returns true if our native kitchen choice modal is currently open or queued to open.
pub fn is_modal_open() -> bool {
    MODAL_HANDLE.load(Ordering::Acquire) != 0 || MODAL_PENDING_OPEN.load(Ordering::Acquire)
}

pub fn has_unconsumed_choice() -> bool {
    PENDING_CHOICE.load(Ordering::Acquire) != CHOICE_NONE
}

pub fn open_guest_choice(first: &'static str, second: &'static str) -> bool {
    if is_modal_open() || has_unconsumed_choice() { return false; }
    let body = tr().menu_guest_choice(first, second);
    bbc_mods::pause_entries::set_dynamic_label(TXT_GUEST_BODY, Some(&body));
    PENDING_CHOICE.store(CHOICE_NONE, Ordering::Release);
    MODAL_FROM_MISSION.store(false, Ordering::Release);
    MODAL_KIND.store(MODAL_KIND_GUESTS, Ordering::Release);
    MODAL_PENDING_OPEN.store(true, Ordering::Release);
    crate::undress::request_open_modal(TXT_GUESTS, TXT_GUEST_BODY, TXT_PAIR, TXT_TRIO, TXT_CANCEL);
    true
}

pub fn take_guest_choice() -> Option<KitchenChoice> {
    take_choice_for_kind(MODAL_KIND_GUESTS)
}

/// Queues the existing kitchen/mission choices.
pub fn open_kitchen_choice_modal(from_mission: bool) {
    if is_modal_open() {
        return;
    }
    PENDING_CHOICE.store(CHOICE_NONE, Ordering::Release);
    MODAL_FROM_MISSION.store(from_mission, Ordering::Release);
    MODAL_KIND.store(if from_mission { MODAL_KIND_MISSION } else { MODAL_KIND_CRIB }, Ordering::Release);
    MODAL_PENDING_OPEN.store(true, Ordering::Release);
    crate::undress::request_open_modal(
        TXT_KITCHEN_TITLE,
        TXT_KITCHEN_BODY,
        TXT_CHOICE_BIKINI,
        TXT_CHOICE_NUDE,
        TXT_CHOICE_DECLINE,
    );
    tracing::info!("intimacy: queued native in-game modal choice dialog (from_mission={from_mission})");
}

/// Queues opening the game's native Modal Choice Dialog for any companion safehouse hangout (`from_mission = false`).
pub fn open_companion_crib_choice_modal(display_name: &str, is_mandy: bool, is_male_partner: bool) {
    open_companion_choice(display_name, is_mandy, is_male_partner, None);
}

pub fn open_companion_choice(display_name: &str, is_mandy: bool, is_male_partner: bool, pair: Option<crate::bootycall::GuestSelection>) {
    if is_modal_open() { return; }
    if let Ok(mut selected) = PAIR_GUEST.lock() { *selected = pair; }
    if is_mandy {
        open_crib_choice_modal();
        return;
    }
    if let Ok(title) = std::ffi::CString::new(display_name.to_uppercase()) {
        bbc_mods::pause_entries::set_label(TXT_ESCORT_TITLE, Some(Box::leak(title.into_boxed_c_str())));
    }
    let pronoun = if is_male_partner { tr().native_ui_him } else { tr().native_ui_her };
    if let Ok(body) = std::ffi::CString::new(tr().menu_partner_choice(display_name, pronoun)) {
        bbc_mods::pause_entries::set_label(TXT_ESCORT_BODY, Some(Box::leak(body.into_boxed_c_str())));
    }
    let accept_lbl = if is_male_partner { TXT_CHOICE_KEEP_OUTFITS_MALE } else { TXT_CHOICE_KEEP_OUTFIT };
    PENDING_CHOICE.store(CHOICE_NONE, Ordering::Release);
    MODAL_FROM_MISSION.store(false, Ordering::Release);
    MODAL_KIND.store(MODAL_KIND_CRIB, Ordering::Release);
    MODAL_PENDING_OPEN.store(true, Ordering::Release);
    crate::undress::request_open_modal(
        TXT_ESCORT_TITLE,
        TXT_ESCORT_BODY,
        accept_lbl,
        TXT_CHOICE_NUDE,
        TXT_CHOICE_DECLINE,
    );
    tracing::info!(
        "intimacy: queued native in-game companion crib modal choice dialog ({display_name}, male={is_male_partner})"
    );
}

/// Queues opening the game's native Modal Choice Dialog for Street Escort client negotiation.
pub fn open_street_escort_modal(keep_outfit_usd: u32, naked_usd: u32, walk_up: bool) {
    if is_modal_open() {
        return;
    }
    let (body, outfit, naked) = if walk_up {
        (tr().ambient_street_body, tr().ambient_outfit(keep_outfit_usd), tr().ambient_naked(naked_usd))
    } else {
        (tr().menu_street_body, tr().menu_car_outfit(keep_outfit_usd), tr().menu_car_naked(naked_usd))
    };
    bbc_mods::pause_entries::set_label(TXT_STREET_BODY, Some(body));
    if let Ok(a) = std::ffi::CString::new(outfit) {
        bbc_mods::pause_entries::set_label(TXT_STREET_KEEP_OUTFIT, Some(Box::leak(a.into_boxed_c_str())));
    }
    if let Ok(o) = std::ffi::CString::new(naked) {
        bbc_mods::pause_entries::set_label(TXT_STREET_NAKED, Some(Box::leak(o.into_boxed_c_str())));
    }
    PENDING_CHOICE.store(CHOICE_NONE, Ordering::Release);
    MODAL_FROM_MISSION.store(false, Ordering::Release);
    MODAL_KIND.store(MODAL_KIND_STREET, Ordering::Release);
    MODAL_PENDING_OPEN.store(true, Ordering::Release);
    crate::undress::request_open_modal(
        TXT_STREET_TITLE,
        TXT_STREET_BODY,
        TXT_STREET_KEEP_OUTFIT,
        TXT_STREET_NAKED,
        TXT_STREET_DECLINE,
    );
    tracing::info!(
        "intimacy: queued native in-game street escort negotiation modal (${keep_outfit_usd} / ${naked_usd})"
    );
}

/// Queues opening the game's native Modal Choice Dialog for Jason's Club or Street Flirt interaction.
pub fn open_flirt_choice_modal(is_club: bool, club_name: Option<&str>, approached: bool) {
    if is_modal_open() {
        return;
    }
    let title_cstr: &'static std::ffi::CStr = match (is_club, club_name) {
        (true, Some("Jack of Hearts")) => c"JACK OF HEARTS",
        (true, Some("Delights Cabaret")) => c"DELIGHTS CABARET",
        (true, Some("NINE1NINE")) => c"NINE1NINE",
        (true, Some("The Vault")) => c"THE VAULT",
        (true, Some("Doigt d'Or")) => c"DOIGT D'OR",
        (true, Some("Malibu Club")) => c"MALIBU CLUB",
        (true, Some("Vice Strip Club")) => c"VICE STRIP CLUB",
        (true, Some("Shore Club")) => c"SHORE CLUB",
        (true, Some("The Rusty Anchor")) => c"THE RUSTY ANCHOR",
        (true, Some("Thirty Wolf")) => c"THIRTY WOLF",
        (true, Some("Jacob's Tavern")) => c"JACOB'S TAVERN",
        (true, _) => tr().native_ui_club_flirt,
        (false, _) => tr().native_ui_vice_city_flirt,
    };
    let body_cstr: &'static std::ffi::CStr = if approached {
        tr().ambient_intro
    } else if is_club {
        tr().flirt_club_intro
    } else {
        tr().flirt_street_intro
    };
    let smooth_cstr: &'static std::ffi::CStr = if approached {
        tr().ambient_smooth
    } else if is_club {
        tr().flirt_club_smooth
    } else {
        tr().flirt_street_smooth
    };
    let bold_cstr: &'static std::ffi::CStr = if approached {
        tr().ambient_bold
    } else if is_club {
        tr().flirt_club_bold
    } else {
        tr().flirt_street_bold
    };
    bbc_mods::pause_entries::set_label(TXT_FLIRT_TITLE, Some(title_cstr));
    bbc_mods::pause_entries::set_label(TXT_FLIRT_BODY, Some(body_cstr));
    bbc_mods::pause_entries::set_label(TXT_FLIRT_SMOOTH, Some(smooth_cstr));
    bbc_mods::pause_entries::set_label(TXT_FLIRT_BOLD, Some(bold_cstr));
    PENDING_CHOICE.store(CHOICE_NONE, Ordering::Release);
    MODAL_FROM_MISSION.store(false, Ordering::Release);
    MODAL_KIND.store(MODAL_KIND_FLIRT, Ordering::Release);
    MODAL_PENDING_OPEN.store(true, Ordering::Release);
    crate::undress::request_open_modal(
        TXT_FLIRT_TITLE,
        TXT_FLIRT_BODY,
        TXT_FLIRT_SMOOTH,
        TXT_FLIRT_BOLD,
        TXT_FLIRT_BACK,
    );
    tracing::info!("intimacy: queued native in-game flirt modal choice dialog (is_club={is_club}, club={club_name:?})");
}

/// Queues one round of the "work for it" chat after she turned Jason down: her line and two replies.
pub fn open_flirt_chat_modal(
    title: &'static std::ffi::CStr,
    her_line: &'static std::ffi::CStr,
    accept: &'static std::ffi::CStr,
    option: &'static std::ffi::CStr,
) {
    if is_modal_open() {
        return;
    }
    bbc_mods::pause_entries::set_label(TXT_FLIRT_TITLE, Some(title));
    bbc_mods::pause_entries::set_label(TXT_FLIRT_BODY, Some(her_line));
    bbc_mods::pause_entries::set_label(TXT_FLIRT_SMOOTH, Some(accept));
    bbc_mods::pause_entries::set_label(TXT_FLIRT_BOLD, Some(option));
    PENDING_CHOICE.store(CHOICE_NONE, Ordering::Release);
    MODAL_FROM_MISSION.store(false, Ordering::Release);
    MODAL_KIND.store(MODAL_KIND_FLIRT, Ordering::Release);
    MODAL_PENDING_OPEN.store(true, Ordering::Release);
    crate::undress::request_open_modal(
        TXT_FLIRT_TITLE,
        TXT_FLIRT_BODY,
        TXT_FLIRT_SMOOTH,
        TXT_FLIRT_BOLD,
        TXT_FLIRT_BACK,
    );
}

/// Queues opening the game's native Modal Choice Dialog for clocking in at a strip club.
pub fn open_club_clockin_modal(club_name: &str) {
    if is_modal_open() {
        return;
    }
    if let Ok(t) = std::ffi::CString::new(club_name.to_uppercase()) {
        bbc_mods::pause_entries::set_label(TXT_CLUB_CLOCKIN_TITLE, Some(Box::leak(t.into_boxed_c_str())));
    }
    PENDING_CHOICE.store(CHOICE_NONE, Ordering::Release);
    MODAL_FROM_MISSION.store(false, Ordering::Release);
    MODAL_KIND.store(MODAL_KIND_CLUB_CLOCKIN, Ordering::Release);
    MODAL_PENDING_OPEN.store(true, Ordering::Release);
    crate::undress::request_open_modal(
        TXT_CLUB_CLOCKIN_TITLE,
        TXT_CLUB_CLOCKIN_BODY,
        TXT_CLUB_CLOCKIN_LINGERIE,
        TXT_CLUB_CLOCKIN_KEEP,
        TXT_CLUB_CLOCKIN_CANCEL,
    );
    tracing::info!("intimacy[club]: queued native clock-in modal for '{club_name}'");
}

/// Queues opening the game's native Modal Choice Dialog for inviting a club patron to a VIP booth.
pub fn open_club_offer_modal(lap_usd: u32, vip_usd: u32) {
    if is_modal_open() {
        return;
    }
    if let Ok(a) = std::ffi::CString::new(tr().menu_lap_price(lap_usd)) {
        bbc_mods::pause_entries::set_label(TXT_CLUB_OFFER_LAP, Some(Box::leak(a.into_boxed_c_str())));
    }
    if let Ok(o) = std::ffi::CString::new(tr().menu_vip_price(vip_usd)) {
        bbc_mods::pause_entries::set_label(TXT_CLUB_OFFER_VIP, Some(Box::leak(o.into_boxed_c_str())));
    }
    PENDING_CHOICE.store(CHOICE_NONE, Ordering::Release);
    MODAL_FROM_MISSION.store(false, Ordering::Release);
    MODAL_KIND.store(MODAL_KIND_CLUB_OFFER, Ordering::Release);
    MODAL_PENDING_OPEN.store(true, Ordering::Release);
    crate::undress::request_open_modal(
        TXT_CLUB_OFFER_TITLE,
        TXT_CLUB_OFFER_BODY,
        TXT_CLUB_OFFER_LAP,
        TXT_CLUB_OFFER_VIP,
        TXT_CLUB_OFFER_CANCEL,
    );
    tracing::info!("intimacy[club]: queued native private dance offer modal (${lap_usd} / ${vip_usd})");
}

/// Queues opening the game's native Modal Choice Dialog for mid-dance VIP Happy Ending upsell or strip.
pub fn open_club_upsell_modal(bonus_usd: u32, strip_label: &str) {
    if is_modal_open() {
        return;
    }
    if let Ok(a) = std::ffi::CString::new(tr().menu_upgrade_price(bonus_usd)) {
        bbc_mods::pause_entries::set_label(TXT_CLUB_UPSELL_HAPPY, Some(Box::leak(a.into_boxed_c_str())));
    }
    if let Ok(o) = std::ffi::CString::new(strip_label) {
        bbc_mods::pause_entries::set_label(TXT_CLUB_UPSELL_STRIP, Some(Box::leak(o.into_boxed_c_str())));
    }
    PENDING_CHOICE.store(CHOICE_NONE, Ordering::Release);
    MODAL_FROM_MISSION.store(false, Ordering::Release);
    MODAL_KIND.store(MODAL_KIND_CLUB_UPSELL, Ordering::Release);
    MODAL_PENDING_OPEN.store(true, Ordering::Release);
    crate::undress::request_open_modal(
        TXT_CLUB_UPSELL_TITLE,
        TXT_CLUB_UPSELL_BODY,
        TXT_CLUB_UPSELL_HAPPY,
        TXT_CLUB_UPSELL_STRIP,
        TXT_CLUB_UPSELL_CANCEL,
    );
    tracing::info!("intimacy[club]: queued native VIP booth upsell modal (+${bonus_usd}, strip='{strip_label}')");
}

/// Queues opening the native 3-choice modal to manage Lucia's own Fappages escort listing tier.
pub fn open_lucia_listing_modal(status_summary: &str) {
    if is_modal_open() {
        return;
    }
    if let Ok(b) = std::ffi::CString::new(tr().menu_listing_status(status_summary)) {
        bbc_mods::pause_entries::set_label(TXT_LUCIA_LISTING_BODY, Some(Box::leak(b.into_boxed_c_str())));
    }
    PENDING_CHOICE.store(CHOICE_NONE, Ordering::Release);
    MODAL_FROM_MISSION.store(false, Ordering::Release);
    MODAL_KIND.store(MODAL_KIND_LUCIA_LISTING, Ordering::Release);
    MODAL_PENDING_OPEN.store(true, Ordering::Release);
    crate::undress::request_open_modal(
        TXT_LUCIA_LISTING_TITLE,
        TXT_LUCIA_LISTING_BODY,
        TXT_LUCIA_LISTING_STD,
        TXT_LUCIA_LISTING_VIP,
        TXT_LUCIA_LISTING_PAUSE,
    );
    tracing::info!("intimacy/fappages: queued native Lucia listing modal ({status_summary})");
}

/// Queues opening the native 3-choice modal when Lucia interacts with an apartment Couch/Chair
/// alongside a paying incall client (Private Lap Dance vs Full VIP Session).
pub fn open_incall_couch_modal(client_name: &str, rate_usd: u32, already_paid_base: bool, upsell_usd: u32) {
    if is_modal_open() {
        return;
    }
    if let Ok(t) = std::ffi::CString::new(client_name.to_uppercase()) {
        bbc_mods::pause_entries::set_label(TXT_INCALL_COUCH_TITLE, Some(Box::leak(t.into_boxed_c_str())));
    }
    if let Ok(b) = std::ffi::CString::new(tr().menu_couch_choice(client_name)) {
        bbc_mods::pause_entries::set_label(TXT_INCALL_COUCH_BODY, Some(Box::leak(b.into_boxed_c_str())));
    }
    let lap_str = if already_paid_base {
        tr().menu_lap_bonus.to_owned()
    } else {
        tr().menu_lap_offer(rate_usd)
    };
    let vip_str = if already_paid_base {
        tr().menu_vip_upgrade(upsell_usd)
    } else {
        tr().menu_vip_offer(rate_usd)
    };
    if let Ok(l) = std::ffi::CString::new(lap_str) {
        bbc_mods::pause_entries::set_label(TXT_INCALL_COUCH_LAP, Some(Box::leak(l.into_boxed_c_str())));
    }
    if let Ok(v) = std::ffi::CString::new(vip_str) {
        bbc_mods::pause_entries::set_label(TXT_INCALL_COUCH_VIP, Some(Box::leak(v.into_boxed_c_str())));
    }
    PENDING_CHOICE.store(CHOICE_NONE, Ordering::Release);
    MODAL_FROM_MISSION.store(false, Ordering::Release);
    MODAL_KIND.store(MODAL_KIND_INCALL_COUCH, Ordering::Release);
    MODAL_PENDING_OPEN.store(true, Ordering::Release);
    crate::undress::request_open_modal(
        TXT_INCALL_COUCH_TITLE,
        TXT_INCALL_COUCH_BODY,
        TXT_INCALL_COUCH_LAP,
        TXT_INCALL_COUCH_VIP,
        TXT_INCALL_COUCH_CANCEL,
    );
    tracing::info!(
        "intimacy[incall]: queued apartment couch modal for '{client_name}' (rate=${rate_usd}, paid_base={already_paid_base})"
    );
}

/// Queues opening the native 3-choice modal when Lucia interacts with a paying incall client on
/// foot in any apartment/house (Private Twerk & Strip Show vs Full VIP VISF Session — works with
/// or without a stripper pole!).
pub fn open_incall_standing_modal(client_name: &str, rate_usd: u32, already_paid_base: bool, upsell_usd: u32) {
    open_incall_standing_choice(client_name, rate_usd, already_paid_base, upsell_usd, None);
}

pub fn open_incall_standing_choice(client_name: &str, rate_usd: u32, already_paid_base: bool, upsell_usd: u32, pair: Option<crate::bootycall::GuestSelection>) {
    if is_modal_open() { return; }
    if let Ok(mut selected) = PAIR_GUEST.lock() { *selected = pair; }
    if let Ok(t) = std::ffi::CString::new(client_name.to_uppercase()) {
        bbc_mods::pause_entries::set_label(TXT_INCALL_STAND_TITLE, Some(Box::leak(t.into_boxed_c_str())));
    }
    if let Ok(b) = std::ffi::CString::new(tr().menu_show_choice(client_name)) {
        bbc_mods::pause_entries::set_label(TXT_INCALL_STAND_BODY, Some(Box::leak(b.into_boxed_c_str())));
    }
    let dance_str = if already_paid_base {
        tr().menu_twerk_tips.to_owned()
    } else {
        tr().menu_show_offer(rate_usd)
    };
    let vip_str = if already_paid_base {
        tr().menu_vip_upgrade(upsell_usd)
    } else {
        tr().menu_vip_offer(rate_usd)
    };
    if let Ok(d) = std::ffi::CString::new(dance_str) {
        bbc_mods::pause_entries::set_label(TXT_INCALL_STAND_DANCE, Some(Box::leak(d.into_boxed_c_str())));
    }
    if let Ok(v) = std::ffi::CString::new(vip_str) {
        bbc_mods::pause_entries::set_label(TXT_INCALL_STAND_VIP, Some(Box::leak(v.into_boxed_c_str())));
    }
    PENDING_CHOICE.store(CHOICE_NONE, Ordering::Release);
    MODAL_FROM_MISSION.store(false, Ordering::Release);
    MODAL_KIND.store(MODAL_KIND_INCALL_STANDING, Ordering::Release);
    MODAL_PENDING_OPEN.store(true, Ordering::Release);
    crate::undress::request_open_modal(
        TXT_INCALL_STAND_TITLE,
        TXT_INCALL_STAND_BODY,
        TXT_INCALL_STAND_DANCE,
        TXT_INCALL_STAND_VIP,
        TXT_INCALL_STAND_CANCEL,
    );
    tracing::info!(
        "intimacy[incall]: queued apartment standing show modal for '{client_name}' (rate=${rate_usd}, paid_base={already_paid_base})"
    );
}

/// Queues opening the game's native Modal Choice Dialog for Mandy's safehouse hangout (`from_mission = false`).
pub fn open_crib_choice_modal() {
    if is_modal_open() {
        return;
    }
    PENDING_CHOICE.store(CHOICE_NONE, Ordering::Release);
    MODAL_FROM_MISSION.store(false, Ordering::Release);
    MODAL_KIND.store(MODAL_KIND_CRIB, Ordering::Release);
    MODAL_PENDING_OPEN.store(true, Ordering::Release);
    crate::undress::request_open_modal(
        TXT_KITCHEN_TITLE,
        TXT_CRIB_BODY,
        TXT_CHOICE_BIKINI,
        TXT_CHOICE_NUDE,
        TXT_CHOICE_DECLINE,
    );
    tracing::info!("intimacy: queued native in-game crib hangout modal choice dialog");
}

/// Called by `undress.rs` on the script thread right after `post_modal_dialog_locked` returns.
pub(crate) fn on_modal_posted(handle: u32) {
    if handle != 0 {
        MODAL_HANDLE.store(handle, Ordering::Release);
        tracing::info!("intimacy: native in-game modal choice dialog opened (handle={handle})");
        if MODAL_FROM_MISSION.load(Ordering::Acquire) {
            crate::mandy_sink::acquire_modal_pause_token();
        }
    } else {
        // Unwind a pending guest or companion choice through the regular cancel path.
        if matches!(MODAL_KIND.load(Ordering::Acquire), MODAL_KIND_GUESTS | MODAL_KIND_CRIB | MODAL_KIND_INCALL_STANDING) {
            PENDING_CHOICE.store(CHOICE_DECLINE, Ordering::Release);
        }
        tracing::warn!("intimacy: post_modal_dialog_locked returned 0 (feed manager not ready)");
    }
    MODAL_PENDING_OPEN.store(false, Ordering::Release);
}

/// Queues dismissing our native modal dialog cleanly if it is open and releases any Phase A pause token.
pub fn dismiss_kitchen_choice_modal() {
    MODAL_PENDING_OPEN.store(false, Ordering::Release);
    crate::mandy_sink::release_modal_pause_token();
    let handle = MODAL_HANDLE.swap(0, Ordering::AcqRel);
    if handle != 0 {
        crate::undress::request_dismiss_modal(handle);
        tracing::info!("intimacy: queued dismiss for native modal (handle={handle})");
    }
}

/// Takes a mission or crib choice and the selected guests, if opened from the guest chooser.
/// Only consumes Mission/Crib choices (leaves StreetEscort, Flirt & StripClub choices for their own consumers).
pub fn take_choice() -> Option<(KitchenChoice, bool, Option<crate::bootycall::GuestSelection>)> {
    if is_modal_open() { return None; }
    let kind = MODAL_KIND.load(Ordering::Acquire);
    if kind != MODAL_KIND_CRIB && kind != MODAL_KIND_MISSION {
        return None;
    }
    let raw = PENDING_CHOICE.swap(CHOICE_NONE, Ordering::AcqRel);
    let choice = match raw {
        CHOICE_BIKINI => KitchenChoice::Bikini,
        CHOICE_NUDE => KitchenChoice::Nude,
        CHOICE_DECLINE => KitchenChoice::Decline,
        _ => return None,
    };
    let mission = MODAL_FROM_MISSION.load(Ordering::Acquire);
    let pair = PAIR_GUEST.lock().ok()?.take().filter(|_| !mission);
    Some((choice, mission, pair))
}

/// Takes any completed player choice from the native Club / Street Flirt modal dialog.
pub fn take_flirt_choice() -> Option<FlirtApproach> {
    if MODAL_KIND.load(Ordering::Acquire) != MODAL_KIND_FLIRT {
        return None;
    }
    let raw = PENDING_CHOICE.swap(CHOICE_NONE, Ordering::AcqRel);
    match raw {
        CHOICE_BIKINI => Some(FlirtApproach::Smooth),
        CHOICE_NUDE => Some(FlirtApproach::Bold),
        CHOICE_DECLINE => Some(FlirtApproach::WalkAway),
        _ => None,
    }
}

fn take_choice_for_kind(expected_kind: u8) -> Option<KitchenChoice> {
    if is_modal_open() || MODAL_KIND.load(Ordering::Acquire) != expected_kind {
        return None;
    }
    let raw = PENDING_CHOICE.swap(CHOICE_NONE, Ordering::AcqRel);
    match raw {
        CHOICE_BIKINI => Some(KitchenChoice::Bikini),
        CHOICE_NUDE => Some(KitchenChoice::Nude),
        CHOICE_DECLINE => Some(KitchenChoice::Decline),
        _ => None,
    }
}

/// Cancel only the dialog this interaction owns, including any undelivered choice.
pub(super) fn cancel_offer_modal(street: bool) {
    let expected = if street { MODAL_KIND_STREET } else { MODAL_KIND_FLIRT };
    if MODAL_KIND.load(Ordering::Acquire) == expected {
        dismiss_kitchen_choice_modal();
        PENDING_CHOICE.store(CHOICE_NONE, Ordering::Release);
    }
}

/// Takes any completed player choice from the native Street Escort negotiation modal.
pub fn take_street_escort_choice() -> Option<KitchenChoice> {
    take_choice_for_kind(MODAL_KIND_STREET)
}

/// Takes any completed player choice from the native Strip Club clock-in modal.
pub fn take_club_clockin_choice() -> Option<KitchenChoice> {
    take_choice_for_kind(MODAL_KIND_CLUB_CLOCKIN)
}

/// Takes any completed player choice from the native Strip Club private-dance offer modal.
pub fn take_club_offer_choice() -> Option<KitchenChoice> {
    take_choice_for_kind(MODAL_KIND_CLUB_OFFER)
}

/// Takes any completed player choice from the native Strip Club mid-dance VIP upsell modal.
pub fn take_club_upsell_choice() -> Option<KitchenChoice> {
    take_choice_for_kind(MODAL_KIND_CLUB_UPSELL)
}

/// Takes any completed player choice from Lucia's native Fappages listing tier modal.
pub fn take_lucia_listing_choice() -> Option<KitchenChoice> {
    take_choice_for_kind(MODAL_KIND_LUCIA_LISTING)
}

/// Takes any completed player choice from Lucia's apartment couch/chair paying-client modal.
pub fn take_incall_couch_choice() -> Option<KitchenChoice> {
    take_choice_for_kind(MODAL_KIND_INCALL_COUCH)
}

/// Takes any completed player choice from Lucia's apartment standing paying-client modal.
pub fn take_incall_standing_choice() -> Option<KitchenChoice> {
    let choice = take_choice_for_kind(MODAL_KIND_INCALL_STANDING)?;
    let pair = PAIR_GUEST.lock().ok()?.take();
    if pair.is_some_and(|selection| !selection.guests.pair_ready()) {
        return Some(KitchenChoice::Decline);
    }
    Some(choice)
}

/// Detour of `UIEventBus::Dispatch(bus, uiEvent*)` (`0x14224CD60`).
/// Intercepts `UI_EVENT_CHANNEL_FEED` (`channel == 0`) button events ONLY while our native kitchen
/// choice modal is open, records the chosen option, dismisses the modal cleanly, and swallows the
/// event so no vanilla feed handler reacts to our custom modal.
pub extern "win64" fn hook_ui_event_dispatch(bus: usize, event: usize) {
    if is_modal_open() && is_valid_ptr(event) {
        let channel = unsafe { rd::<u32>(event + 0x08) }.unwrap_or(u32::MAX);
        if channel == UI_CHANNEL_FEED {
            let data = unsafe { rd::<usize>(event + 0x18) }.unwrap_or(0);
            if is_valid_ptr(data) {
                let hash = unsafe { rd::<u32>(data + 0x08) }.unwrap_or(0);
                if let Some(choice) = map_feed_event_hash(hash) {
                    let code = match choice {
                        KitchenChoice::Bikini => CHOICE_BIKINI,
                        KitchenChoice::Nude => CHOICE_NUDE,
                        KitchenChoice::Decline => CHOICE_DECLINE,
                    };
                    PENDING_CHOICE.store(code, Ordering::Release);
                    dismiss_kitchen_choice_modal();
                    tracing::info!("intimacy: native modal choice received -> {choice:?} (hash={hash:#010x})");
                    return;
                }
            }
        }
    }

    let orig_addr = ORIG_UI_EVENT_DISPATCH.load(Ordering::Acquire);
    if orig_addr != 0 {
        let orig: extern "win64" fn(usize, usize) = unsafe { std::mem::transmute(orig_addr) };
        orig(bus, event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_native_feed_event_hashes() {
        assert_eq!(map_feed_event_hash(HASH_FEED_ACCEPT), Some(KitchenChoice::Bikini));
        assert_eq!(map_feed_event_hash(HASH_FEED_OPTION), Some(KitchenChoice::Nude));
        assert_eq!(map_feed_event_hash(HASH_FEED_BACK), Some(KitchenChoice::Decline));
        assert_eq!(map_feed_event_hash(0xDEAD_BEEF), None);
    }
}
