//! Texts of wielding, the alternate weapon, the quiver and two-weapon
//! combat (C `wield.c`).

use nethacked_types::Locale;

use super::objnam::{aobjnam, otense, xname, yname2, yobjnam2, ObjName};
use crate::{makeplural, t_item, Messages};

impl Messages {
    /// C `ready_weapon` (wield.c:178) and `doquiver_core` (wield.c:672):
    /// `You("are %s.", empty_handed())`, or "are now" after readying the
    /// wielded weapon. `gloves`: C's `uarmg`.
    pub fn now_empty_handed(now: bool, gloves: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let now = if now { "now " } else { "" };
                let how = if gloves {
                    "empty handed"
                } else {
                    "bare handed"
                };
                format!("You are {now}{how}.")
            }
            Locale::Uk if gloves => "Ваші руки в рукавицях тепер порожні.".into(),
            Locale::Uk => "Ваші руки тепер порожні.".into(),
        }
    }

    /// C `ready_weapon` (wield.c:187): `kind` is "sword", "axe" or "weapon".
    pub fn two_hander_with_shield(kind: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You cannot wield a two-handed {kind} while wearing a shield."),
            Locale::Uk => "Ви не можете тримати дворучну зброю, коли носите щит.".into(),
        }
    }

    /// C `ready_weapon` (wield.c:203): "The long sword welds itself to your
    /// dominant right hand!", "The 3 daggers weld themselves to your
    /// dominant right hand!"; a two-hander welds to "your hands".
    pub fn welds_itself(o: ObjName<'_>, bimanual: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let the = if xname(o, locale).starts_with("The ") {
                    ""
                } else {
                    "The "
                };
                let name = aobjnam(o, locale);
                let selves = if o.quan == 1 { "itself" } else { "themselves" };
                let (dominant, hand) = if bimanual {
                    ("", "hands")
                } else {
                    ("dominant right ", "hand")
                };
                let weld = otense(o.quan, "weld");
                format!("{the}{name} {weld} {selves} to your {dominant}{hand}!")
            }
            Locale::Uk => {
                let hand = if bimanual {
                    "ваших рук"
                } else {
                    "вашої провідної правої руки"
                };
                format!("{} прикипає до {hand}!", capital(&xname(o, locale)))
            }
        }
    }

    /// C `weldmsg` (wield.c:1072): "Your long sword is welded to your hand!".
    pub fn welded_to_hand(o: ObjName<'_>, bimanual: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let hand = if bimanual { "hands" } else { "hand" };
                format!("{} welded to your {hand}!", yobjnam2(o, "are", locale))
            }
            Locale::Uk => {
                let hand = if bimanual {
                    "ваших рук"
                } else {
                    "вашої руки"
                };
                format!("{} прикипів до {hand}!", yname2(o, locale))
            }
        }
    }

    /// C `dowield` (wield.c:378).
    pub fn already_wielding_that(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are already wielding that!",
            Locale::Uk => "Ви вже тримаєте це в руках!",
        }
    }

    /// C `dowield` (wield.c:444) and `doquiver_core` (wield.c:566, "ready").
    pub fn cannot_wield_that(verb: &str, locale: Locale) -> String {
        match (locale, verb) {
            (Locale::En, _) => format!("You cannot {verb} that!"),
            (Locale::Uk, "wield") => "Ви не можете взяти це в руки!".into(),
            (Locale::Uk, _) => "Ви не можете приготувати це!".into(),
        }
    }

    /// C `dowield` and `doswapweapon` (wield.c:364, 469): `cantwield`.
    pub fn dont_be_ridiculous(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Don't be ridiculous!",
            Locale::Uk => "Не будьте смішними!",
        }
    }

    /// C `doswapweapon` (wield.c:494).
    pub fn no_secondary_weapon(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have no secondary weapon readied.",
            Locale::Uk => "У вас немає запасної зброї напоготові.",
        }
    }

    /// C `cant_wield_corpse` (wield.c:147): "You wield the cockatrice corpse
    /// in your bare hands."
    pub fn wield_corpse_bare_handed(species: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You wield the {species} corpse in your bare hands."),
            Locale::Uk => format!(
                "Ви берете труп ({}) голими руками.",
                crate::t_monster(species, locale)
            ),
        }
    }

    /// C `corpse_xname(obj, NULL, CXN_ARTICLE)`: "a cockatrice corpse".
    pub fn corpse_an(species: &str, locale: Locale) -> String {
        match locale {
            Locale::En => crate::an(&format!("{species} corpse")),
            Locale::Uk => format!("труп ({})", crate::t_monster(species, locale)),
        }
    }

    /// C `ready_weapon` (wield.c:235) and `doquiver_core` (wield.c:675):
    /// `are_no_longer_twoweap`; `untwoweapon` (wield.c:909) and
    /// `ready_weapon`'s other case: `can_no_longer_twoweap`.
    pub fn no_longer_twoweap(can: bool, locale: Locale) -> &'static str {
        match (locale, can) {
            (Locale::En, false) => "You are no longer using two weapons at once.",
            (Locale::En, true) => "You can no longer wield two weapons at once.",
            (Locale::Uk, false) => "Ви більше не б'єтеся двома зброями водночас.",
            (Locale::Uk, true) => "Ви більше не можете тримати дві зброї водночас.",
        }
    }

    /// C `dotwoweapon` (wield.c:849, 858).
    pub fn twoweapon_toggled(on: bool, locale: Locale) -> &'static str {
        match (locale, on) {
            (Locale::En, true) => "You begin two-weapon combat.",
            (Locale::En, false) => "You switch to your primary weapon.",
            (Locale::Uk, true) => "Ви починаєте бій двома зброями.",
            (Locale::Uk, false) => "Ви повертаєтеся до основної зброї.",
        }
    }

    /// C `can_twoweapon` (wield.c:767-769): `role` is C's role name
    /// (`urole.name`), `None` while polymorphed.
    pub fn cannot_twoweapon_form(role: Option<&str>, locale: Locale) -> String {
        match (locale, role) {
            (Locale::En, None) => "You can't use two weapons in your current form.".into(),
            (Locale::En, Some(r)) => {
                format!("{} aren't able to use two weapons at once.", makeplural(r))
            }
            (Locale::Uk, None) => "У цій подобі ви не можете битися двома зброями.".into(),
            (Locale::Uk, Some(_)) => "Ваш фах не дозволяє битися двома зброями водночас.".into(),
        }
    }

    /// C `can_twoweapon` (wield.c:778): "Your left hand is empty.", "Your
    /// right hand is empty." or "Your hands are empty."
    pub fn hand_empty(uwep: bool, uswapwep: bool, locale: Locale) -> &'static str {
        match (locale, uwep, uswapwep) {
            (Locale::En, true, _) => "Your left hand is empty.",
            (Locale::En, false, true) => "Your right hand is empty.",
            (Locale::En, false, false) => "Your hands are empty.",
            (Locale::Uk, true, _) => "Ваша ліва рука порожня.",
            (Locale::Uk, false, true) => "Ваша права рука порожня.",
            (Locale::Uk, false, false) => "Ваші руки порожні.",
        }
    }

    /// C `can_twoweapon` (wield.c:782): "Your bow isn't a suitable primary
    /// weapon."
    pub fn not_suitable_weapon(o: ObjName<'_>, primary: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let is = if o.quan != 1 { "aren't" } else { "isn't a" };
                let which = if primary { "primary" } else { "secondary" };
                let s = if o.quan != 1 { "s" } else { "" };
                format!("{} {is} suitable {which} weapon{s}.", yname2(o, locale))
            }
            Locale::Uk => {
                let which = if primary {
                    "основна"
                } else {
                    "друга"
                };
                format!("{} не годиться як {which} зброя.", yname2(o, locale))
            }
        }
    }

    /// C `can_twoweapon` (wield.c:788).
    pub fn not_one_handed(o: ObjName<'_>, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} isn't one-handed.", yname2(o, locale)),
            Locale::Uk => format!("{} — не одноручна зброя.", yname2(o, locale)),
        }
    }

    /// C `can_twoweapon` (wield.c:790).
    pub fn twoweapon_with_shield(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can't use two weapons while wearing a shield.",
            Locale::Uk => "Ви не можете битися двома зброями, коли носите щит.",
        }
    }

    /// C `can_twoweapon` (wield.c:792).
    pub fn resists_held_second(o: ObjName<'_>, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} being held second to another weapon!",
                yobjnam2(o, "resist", locale)
            ),
            Locale::Uk => format!("{} не терпить бути другою зброєю!", yname2(o, locale)),
        }
    }

    /// C `drop_uswapwep` (wield.c:821-829): `cursed`, and `twoweap` for a
    /// cursed one.
    pub fn uswapwep_drops(o: ObjName<'_>, cursed: bool, twoweap: bool, locale: Locale) -> String {
        match (locale, cursed, twoweap) {
            (Locale::En, false, _) => {
                format!("{} from your left hand!", yobjnam2(o, "slip", locale))
            }
            (Locale::En, true, false) => format!(
                "{} your grasp and {} from your left hand!",
                yobjnam2(o, "evade", locale),
                otense(o.quan, "drop")
            ),
            (Locale::En, true, true) => {
                format!(
                    "Your left hand spasms and drops your {}!",
                    aobjnam(o, locale)
                )
            }
            (Locale::Uk, _, true) if cursed => format!(
                "Ваша ліва рука сіпається й випускає {}!",
                t_item(o.name, locale)
            ),
            (Locale::Uk, _, _) => format!("{} випадає з вашої лівої руки!", yname2(o, locale)),
        }
    }

    /// C `doquiver_core` (wield.c:540, 544).
    pub fn no_ammunition_readied(already: bool, locale: Locale) -> &'static str {
        match (locale, already) {
            (Locale::En, false) => "You now have no ammunition readied.",
            (Locale::En, true) => "You already have no ammunition readied!",
            (Locale::Uk, false) => "Тепер у вас немає набоїв напоготові.",
            (Locale::Uk, true) => "У вас і так немає набоїв напоготові!",
        }
    }

    /// C `doquiver_core` (wield.c:556).
    pub fn ready_part_of_gold(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can't ready only part of your gold.",
            Locale::Uk => "Ви не можете приготувати лише частину свого золота.",
        }
    }

    /// C `doquiver_core` (wield.c:563).
    pub fn ammunition_already_readied(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "That ammunition is already readied!",
            Locale::Uk => "Ці набої вже напоготові!",
        }
    }

    /// C `doquiver_core` (wield.c:661): `prinv`'s prefix for `Q`.
    pub fn you_ready(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You ready:",
            Locale::Uk => "Ви готуєте:",
        }
    }
}

fn capital(s: &str) -> String {
    crate::capitalize_first(s)
}

impl Messages {
    /// C `ready_weapon` (wield.c:225): an aklys.
    pub fn secure_the_tether(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You secure the tether.",
            Locale::Uk => "Ви закріплюєте прив'язь.",
        }
    }
}

impl Messages {
    /// C `wield_tool` (wield.c:699): "You can't apply your pick-axe while
    /// wearing it."
    pub fn cant_tool_while_wearing(
        verb: &str,
        o: ObjName<'_>,
        more_than_1: bool,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let it = if more_than_1 { "them" } else { "it" };
                format!(
                    "You can't {verb} your {} while wearing {it}.",
                    xname(o, locale)
                )
            }
            Locale::Uk => format!(
                "Ви не можете цього зробити, поки носите {}.",
                xname(o, locale)
            ),
        }
    }

    /// C `wield_tool` (wield.c:711): "Since your weapon is welded to your
    /// hand, you cannot apply that pick-axe."
    pub fn tool_weapon_welded(hands: bool, verb: &str, o: ObjName<'_>, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let hand = if hands { "hands" } else { "hand" };
                let that = if o.quan > 1 { "those" } else { "that" };
                format!(
                    "Since your weapon is welded to your {hand}, you cannot {verb} {that} {}.",
                    xname(o, locale)
                )
            }
            Locale::Uk => format!(
                "Ваша зброя прикипіла до руки, тож ви не можете взяти {}.",
                xname(o, locale)
            ),
        }
    }

    /// C `wield_tool` (wield.c:720).
    pub fn cant_hold_strongly(more_than_1: bool, locale: Locale) -> &'static str {
        match (locale, more_than_1) {
            (Locale::En, false) => "You can't hold it strongly enough.",
            (Locale::En, true) => "You can't hold them strongly enough.",
            (Locale::Uk, _) => "Ви не можете тримати це достатньо міцно.",
        }
    }

    /// C `wield_tool` (wield.c:725).
    pub fn tool_two_hander_with_shield(verb: &str, weapon: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let what = if weapon { "weapon" } else { "tool" };
                format!("You cannot {verb} a two-handed {what} while wearing a shield.")
            }
            Locale::Uk => "Ви не можете взяти дворучний предмет, коли носите щит.".into(),
        }
    }

    /// C `wield_tool` (wield.c:744): "You now wield a pick-axe."
    pub fn now_wield(o: ObjName<'_>, w: super::WornPhrase, locale: Locale) -> String {
        let name = super::objnam::doname(o, w, locale);
        match locale {
            Locale::En => format!("You now wield {name}."),
            Locale::Uk => format!("Тепер ви тримаєте {name}."),
        }
    }
}
