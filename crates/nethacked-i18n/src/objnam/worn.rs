//! The phrases `doname_base` adds for the slot an object fills.

use nethacked_types::Locale;

use crate::grammar::makeplural;
use crate::Messages;

/// The phrase `doname` adds for the slot an object fills (objnam.c:1388-1645).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WornPhrase {
    #[default]
    None,
    /// `W_WEP`, more than one or not a weapon: "(wielded)".
    Wielded,
    /// `W_WEP`: "(weapon in right hand)", "(weapon in hands)" for a
    /// two-hander, "(wielded in right hand)" while two-weaponing,
    /// "(tethered to right hand)" for an aklys; `left` for a left-handed
    /// hero, `hand` her `body_part(HAND)`.
    InHand {
        hands: bool,
        left: bool,
        twoweap: bool,
        tethered: bool,
        hand: &'static str,
    },
    /// `W_SWAPWEP` while two-weaponing: "(wielded in left hand)", the right one's for a
    /// left-handed hero.
    OffHand { left: bool, hand: &'static str },
    /// `W_SWAPWEP`: "(alternate weapon; not wielded)".
    Alternate,
    /// `W_QUIVER`: 1 "in quiver", 2 "in quiver pouch", 3 "at the ready".
    Quiver(u8),
    /// Worn armor, amulet or eyewear: "(being worn)".
    BeingWorn,
    /// A dragon's own scales: (embedded in your skin).
    Embedded,
    /// Armor being taken off (`doffing`): "(being doffed)".
    BeingDoffed,
    /// Armor being put on (`donning`): "(being donned)".
    BeingDonned,
    /// A worn ring: "(on left hand)", "(on right hand)".
    OnHand { left: bool, hand: &'static str },
}

/// What of her punishment an object is: `doname` tells it (objnam.c:1543).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    Ball,
    Chain,
}

/// " (chained to you)", " (attached to you)".
pub(super) fn bound_words(bound: Bound, locale: Locale) -> &'static str {
    match (locale, bound) {
        (Locale::En, Bound::Ball) => " (chained to you)",
        (Locale::En, Bound::Chain) => " (attached to you)",
        (Locale::Uk, Bound::Ball) => " (прикуто до вас)",
        (Locale::Uk, Bound::Chain) => " (закріплено на вас)",
    }
}

fn worn_phrase_en(w: WornPhrase, quan: u32) -> String {
    match w {
        WornPhrase::None => String::new(),
        WornPhrase::Wielded => " (wielded)".into(),
        WornPhrase::InHand {
            hands,
            left,
            twoweap,
            tethered,
            hand,
        } => {
            let how = if tethered {
                "tethered to"
            } else if twoweap {
                "wielded in"
            } else {
                "weapon in"
            };
            match (hands, left) {
                (true, _) => format!(" ({how} {})", makeplural(hand)),
                (false, true) => format!(" ({how} left {hand})"),
                (false, false) => format!(" ({how} right {hand})"),
            }
        }
        WornPhrase::OffHand { left, hand } => {
            format!(
                " (wielded in {} {hand})",
                if left { "left" } else { "right" }
            )
        }
        WornPhrase::OnHand { left, hand } => {
            format!(" (on {} {hand})", if left { "left" } else { "right" })
        }
        WornPhrase::Alternate => {
            format!(" (alternate weapon{}; not wielded)", plur(quan))
        }
        WornPhrase::Quiver(q) => {
            let what =
                ["in quiver", "in quiver pouch", "at the ready"][usize::from(q.clamp(1, 3)) - 1];
            format!(" ({what})")
        }
        _ => worn_phrase_uk_en(w, Locale::En).into(),
    }
}

/// The phrases of the slots other than the weapon's, in either language.
fn worn_phrase_uk_en(w: WornPhrase, locale: Locale) -> &'static str {
    match w {
        WornPhrase::BeingWorn => Messages::being_worn(locale),
        WornPhrase::Embedded => match locale {
            Locale::En => " (embedded in your skin)",
            Locale::Uk => " (вросло у вашу шкіру)",
        },
        WornPhrase::BeingDoffed => Messages::being_doffed(locale),
        WornPhrase::BeingDonned => Messages::being_donned(locale),
        _ => "",
    }
}

fn worn_phrase_uk(w: WornPhrase) -> &'static str {
    match w {
        WornPhrase::OnHand { left: true, .. } => " (на лівій руці)",
        WornPhrase::OnHand { left: false, .. } => " (на правій руці)",
        WornPhrase::None => "",
        WornPhrase::Wielded => " (у руці)",
        WornPhrase::InHand {
            tethered: true,
            left,
            ..
        } => match left {
            true => " (прив'язано до лівої руки)",
            false => " (прив'язано до правої руки)",
        },
        WornPhrase::InHand { hands: true, .. } => " (зброя в обох руках)",
        WornPhrase::InHand {
            twoweap: true,
            left,
            ..
        }
        | WornPhrase::OffHand { left, .. } => match left {
            true => " (у лівій руці)",
            false => " (у правій руці)",
        },
        WornPhrase::InHand { left: true, .. } => " (зброя в лівій руці)",
        WornPhrase::InHand { .. } => " (зброя в правій руці)",
        WornPhrase::Alternate => " (запасна зброя; не в руках)",
        WornPhrase::Quiver(1) => " (у сагайдаку)",
        WornPhrase::Quiver(2) => " (у підсумку)",
        WornPhrase::Quiver(_) => " (напоготові)",
        _ => worn_phrase_uk_en(w, Locale::Uk),
    }
}

/// C `plur(n)`.
pub(super) fn plur(n: u32) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

impl Messages {
    /// `doname`'s phrase for the slot an object fills (objnam.c:1388-1645),
    /// for `quan` of it.
    pub fn worn_phrase(w: WornPhrase, quan: u32, locale: Locale) -> String {
        match locale {
            Locale::En => worn_phrase_en(w, quan),
            Locale::Uk => worn_phrase_uk(w).into(),
        }
    }
}
