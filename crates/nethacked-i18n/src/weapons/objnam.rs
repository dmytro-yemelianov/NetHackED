//! Object names as C's `objnam.c` builds them for the weapons texts:
//! `xname`, `doname` with its worn phrase, `yname`, `Yname2` and the verb
//! forms of `otense`. Not modelled: identification (`known`, `bknown`,
//! `dknown`: the name is the object's own and a weapon always shows its
//! enchantment, M4) and user-given names.

use nethacked_types::Locale;

use crate::{capitalize_first, makeplural, t_item, Messages};

/// What C's naming functions read of an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjName<'a> {
    /// The object's own name (C `OBJ_NAME`), singular.
    pub name: &'a str,
    /// C `quan`.
    pub quan: u32,
    /// C `spe`, when `doname` shows it (a weapon or armor).
    pub spe: Option<i32>,
}

/// The phrase `doname` adds for the slot an object fills (objnam.c:1561-1645).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WornPhrase {
    None,
    /// `W_WEP`, more than one or not a weapon: "(wielded)".
    Wielded,
    /// `W_WEP`: "(weapon in right hand)", "(weapon in hands)" for a
    /// two-hander, "(wielded in right hand)" while two-weaponing,
    /// "(tethered to right hand)" for an aklys.
    InHand {
        hands: bool,
        twoweap: bool,
        tethered: bool,
    },
    /// `W_SWAPWEP` while two-weaponing: "(wielded in left hand)".
    LeftHand,
    /// `W_SWAPWEP`: "(alternate weapon; not wielded)".
    Alternate,
    /// `W_QUIVER`: 1 "in quiver", 2 "in quiver pouch", 3 "at the ready".
    Quiver(u8),
    /// Worn armor, amulet or eyewear: "(being worn)".
    BeingWorn,
    /// Armor being taken off (`doffing`): "(being doffed)".
    BeingDoffed,
    /// Armor being put on (`donning`): "(being donned)".
    BeingDonned,
    /// A worn ring: "(on left hand)", "(on right hand)".
    OnHand {
        left: bool,
    },
}

/// C `xname`: the name, plural for more than one.
pub fn xname(o: ObjName<'_>, locale: Locale) -> String {
    match locale {
        Locale::En if o.quan != 1 => makeplural(o.name),
        Locale::En => o.name.to_string(),
        Locale::Uk => t_item(o.name, locale),
    }
}

/// C `otense(obj, verb)`: the verb agreeing with the object's count.
pub fn otense(quan: u32, verb: &str) -> String {
    if quan != 1 {
        return verb.to_string();
    }
    match verb {
        "are" => "is".into(),
        "have" => "has".into(),
        _ if ["s", "x", "z", "ch", "sh", "o"]
            .iter()
            .any(|e| verb.ends_with(e)) =>
        {
            format!("{verb}es")
        }
        _ if verb.ends_with('y') && !verb.ends_with("ey") && !verb.ends_with("ay") => {
            format!("{}ies", &verb[..verb.len() - 1])
        }
        _ => format!("{verb}s"),
    }
}

/// C `Yname2(obj)`: "Your long sword".
pub fn yname2(o: ObjName<'_>, locale: Locale) -> String {
    match locale {
        Locale::En => format!("Your {}", xname(o, locale)),
        Locale::Uk => capitalize_first(&xname(o, locale)),
    }
}

/// C `aobjnam(obj, NULL)`: the count before a stack's name, "3 daggers".
pub fn aobjnam(o: ObjName<'_>, locale: Locale) -> String {
    match locale {
        Locale::En if o.quan != 1 => format!("{} {}", o.quan, xname(o, locale)),
        _ => xname(o, locale),
    }
}

/// C `Yobjnam2(obj, verb)`: "Your long sword is", "Your 3 daggers are".
pub fn yobjnam2(o: ObjName<'_>, verb: &str, locale: Locale) -> String {
    match locale {
        Locale::En => format!("Your {} {}", aobjnam(o, locale), otense(o.quan, verb)),
        Locale::Uk => format!("{} {}", yname2(o, locale), otense(o.quan, verb)),
    }
}

fn worn_phrase_en(w: WornPhrase, quan: u32) -> String {
    match w {
        WornPhrase::None => String::new(),
        WornPhrase::Wielded => " (wielded)".into(),
        WornPhrase::InHand {
            hands,
            twoweap,
            tethered,
        } => {
            let how = if tethered {
                "tethered to"
            } else if twoweap {
                "wielded in"
            } else {
                "weapon in"
            };
            let hand = if hands { "hands" } else { "right hand" };
            format!(" ({how} {hand})")
        }
        WornPhrase::LeftHand => " (wielded in left hand)".into(),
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
        WornPhrase::BeingDoffed => Messages::being_doffed(locale),
        WornPhrase::BeingDonned => Messages::being_donned(locale),
        WornPhrase::OnHand { left } => Messages::on_hand(left, locale),
        _ => "",
    }
}

fn worn_phrase_uk(w: WornPhrase) -> &'static str {
    match w {
        WornPhrase::None => "",
        WornPhrase::Wielded => " (у руці)",
        WornPhrase::InHand { tethered: true, .. } => " (прив'язано до правої руки)",
        WornPhrase::InHand { hands: true, .. } => " (зброя в обох руках)",
        WornPhrase::InHand { twoweap: true, .. } => " (у правій руці)",
        WornPhrase::InHand { .. } => " (зброя в правій руці)",
        WornPhrase::LeftHand => " (у лівій руці)",
        WornPhrase::Alternate => " (запасна зброя; не в руках)",
        WornPhrase::Quiver(1) => " (у сагайдаку)",
        WornPhrase::Quiver(2) => " (у підсумку)",
        WornPhrase::Quiver(_) => " (напоготові)",
        _ => worn_phrase_uk_en(w, Locale::Uk),
    }
}

/// C `plur(n)`.
fn plur(n: u32) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

/// C `doname(obj)`: count or article, enchantment, name and the worn
/// phrase: "a +0 dagger (weapon in right hand)".
pub fn doname(o: ObjName<'_>, w: WornPhrase, locale: Locale) -> String {
    let spe = o.spe.map(|s| format!("{s:+}"));
    match locale {
        Locale::En => {
            let body = match &spe {
                Some(s) => format!("{s} {}", xname(o, locale)),
                None => xname(o, locale),
            };
            let head = if o.quan != 1 {
                format!("{} {body}", o.quan)
            } else {
                crate::an(&body)
            };
            format!("{head}{}", worn_phrase_en(w, o.quan))
        }
        Locale::Uk => {
            let mut s = xname(o, locale);
            if let Some(e) = spe {
                s = format!("{s} {e}");
            }
            if o.quan != 1 {
                s = format!("{s} ({} шт.)", o.quan);
            }
            format!("{s}{}", worn_phrase_uk(w))
        }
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

    /// C `prinv(prefix, obj, 0)`: "b - a +0 dagger (weapon in right hand).",
    /// after `prefix` ("You ready:") when there is one.
    pub fn prinv(
        prefix: Option<&str>,
        letter: char,
        o: ObjName<'_>,
        w: WornPhrase,
        locale: Locale,
    ) -> String {
        let line = format!("{letter} - {}.", doname(o, w, locale));
        match prefix {
            Some(p) => format!("{p} {line}"),
            None => line,
        }
    }
}
