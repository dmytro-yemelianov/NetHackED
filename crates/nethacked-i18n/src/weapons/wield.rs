//! Texts of wielding, the alternate weapon, the quiver and two-weapon
//! combat (C `wield.c`).

use nethacked_types::Locale;

use crate::grammar::{cap_the, otense};
use crate::objnam::{
    aobjnam, doname, is_plural, xname, yname2, yobjnam, yobjnam2, ObjView, Whose, WornPhrase,
};
use crate::{makeplural, Messages};

/// How a hero without a weapon is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyHands {
    /// Gloves imply hands.
    Gloved,
    /// Hands, but no weapon and no gloves.
    Bare,
    /// The phrasing for paws or a lack of hands.
    Nothing,
}

impl EmptyHands {
    /// C `empty_handed()`.
    // C: wield.c empty_handed
    fn en(self) -> &'static str {
        match self {
            EmptyHands::Gloved => "empty handed",
            EmptyHands::Bare => "bare handed",
            EmptyHands::Nothing => "not wielding anything",
        }
    }
}

impl Messages {
    /// C `ready_weapon(NULL)` with nothing wielded: "You are already %s."
    // C: wield.c ready_weapon
    pub fn already_empty_handed(how: EmptyHands, locale: Locale) -> String {
        match (locale, how) {
            (Locale::En, _) => format!("You are already {}.", how.en()),
            (Locale::Uk, EmptyHands::Gloved) => "Ваші руки в рукавицях і так порожні.".into(),
            (Locale::Uk, EmptyHands::Bare) => "Ваші руки і так порожні.".into(),
            (Locale::Uk, EmptyHands::Nothing) => "Ви і так нічого не тримаєте.".into(),
        }
    }

    /// C `do_takeoff` (W_WEP): "You are no longer wielding either weapon."
    /// (two-weapon) or "You are %s." (`empty_handed()`), `doprwep`'s too.
    // C: do_wear.c do_takeoff; invent.c doprwep
    pub fn unwielded(twoweap: bool, how: EmptyHands, locale: Locale) -> String {
        match (locale, how) {
            (Locale::En, _) if twoweap => "You are no longer wielding either weapon.".into(),
            (Locale::En, _) => format!("You are {}.", how.en()),
            (Locale::Uk, _) if twoweap => "Ви більше не тримаєте жодної зброї.".into(),
            (Locale::Uk, EmptyHands::Gloved) => "Ваші руки порожні.".into(),
            (Locale::Uk, EmptyHands::Bare) => "Ви з голими руками.".into(),
            (Locale::Uk, EmptyHands::Nothing) => "Ви нічого не тримаєте.".into(),
        }
    }

    /// C `ready_weapon` (wield.c:178) and `doquiver_core` (wield.c:672):
    /// `You("are %s.", empty_handed())`, or "are now" after readying the
    /// wielded weapon.
    pub fn now_empty_handed(now: bool, how: EmptyHands, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let now = if now { "now " } else { "" };
                format!("You are {now}{}.", how.en())
            }
            Locale::Uk => match how {
                EmptyHands::Gloved => "Ваші руки в рукавицях тепер порожні.".into(),
                EmptyHands::Bare => "Ваші руки тепер порожні.".into(),
                EmptyHands::Nothing => "Тепер ви не тримаєте нічого.".into(),
            },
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
    /// dominant right hand!", the left one's for a `lefty`; a two-hander welds to "your hands".
    pub fn welds_itself(
        o: &ObjView,
        whose: Whose,
        bimanual: bool,
        lefty: bool,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let tmp = xname(o, locale);
                let the = if !tmp.starts_with("The ") && cap_the(&tmp).starts_with("The ") {
                    "The "
                } else {
                    ""
                };
                let name = aobjnam(o, whose, Some("weld"), locale);
                let selves = if o.quan == 1 { "itself" } else { "themselves" };
                let (dominant, hand) = match (bimanual, lefty) {
                    (true, _) => ("", "hands"),
                    (false, true) => ("dominant left ", "hand"),
                    (false, false) => ("dominant right ", "hand"),
                };
                format!("{the}{name} {selves} to your {dominant}{hand}!")
            }
            Locale::Uk => {
                let hand = match (bimanual, lefty) {
                    (true, _) => "ваших рук",
                    (false, true) => "вашої провідної лівої руки",
                    (false, false) => "вашої провідної правої руки",
                };
                format!("{} прикипає до {hand}!", capital(&xname(o, locale)))
            }
        }
    }

    /// C `weldmsg` (wield.c:1072): "Your long sword is welded to your hand!".
    pub fn welded_to_hand(o: &ObjView, whose: Whose, bimanual: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let hand = if bimanual { "hands" } else { "hand" };
                let name = yobjnam2(o, whose, Some("are"), locale);
                format!("{name} welded to your {hand}!")
            }
            Locale::Uk => {
                let hand = if bimanual {
                    "ваших рук"
                } else {
                    "вашої руки"
                };
                format!("{} прикипів до {hand}!", yname2(o, whose, locale))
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

    /// C `do_attack` (uhitm.c:543): the first blow with an odd weapon.
    pub fn begin_bashing(name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You begin bashing monsters with {name}."),
            Locale::Uk => "Ви починаєте бити чудовиськ тим, що тримаєте в руках.".into(),
        }
    }

    /// C `do_attack` (uhitm.c:545): the first blow with no weapon.
    pub fn begin_bare_handed(monk: bool, gloved: bool, hands: &str, locale: Locale) -> String {
        let verb = crate::ing_suffix(if monk { "strike" } else { "bash" });
        let how = if gloved { "gloved" } else { "bare" };
        match locale {
            Locale::En => format!("You begin {verb} monsters with your {how} {hands}."),
            Locale::Uk => "Ви починаєте бити чудовиськ голими руками.".into(),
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
    /// right hand is empty." or "Your hands are empty.", of a left-handed hero too.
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
    pub fn not_suitable_weapon(o: &ObjView, whose: Whose, primary: bool, locale: Locale) -> String {
        let name = yname2(o, whose, locale);
        match locale {
            Locale::En => {
                let is = if is_plural(o, whose) {
                    "aren't"
                } else {
                    "isn't a"
                };
                let which = if primary { "primary" } else { "secondary" };
                let s = if o.quan != 1 { "s" } else { "" };
                format!("{name} {is} suitable {which} weapon{s}.")
            }
            Locale::Uk => {
                let which = if primary {
                    "основна"
                } else {
                    "друга"
                };
                format!("{name} не годиться як {which} зброя.")
            }
        }
    }

    /// C `can_twoweapon` (wield.c:788).
    pub fn not_one_handed(o: &ObjView, whose: Whose, locale: Locale) -> String {
        let name = yname2(o, whose, locale);
        match locale {
            Locale::En => format!("{name} isn't one-handed."),
            Locale::Uk => format!("{name} — не одноручна зброя."),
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
    pub fn resists_held_second(o: &ObjView, whose: Whose, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} being held second to another weapon!",
                yobjnam2(o, whose, Some("resist"), locale)
            ),
            Locale::Uk => format!(
                "{} не терпить бути другою зброєю!",
                yname2(o, whose, locale)
            ),
        }
    }

    /// C `drop_uswapwep` (wield.c:821-829): `cursed`, and `twoweap` for a
    /// cursed one.
    pub fn uswapwep_drops(
        o: &ObjView,
        whose: Whose,
        cursed: bool,
        twoweap: bool,
        locale: Locale,
    ) -> String {
        let slips = |verb| yobjnam2(o, whose, Some(verb), locale);
        match (locale, cursed, twoweap) {
            (Locale::En, false, _) => format!("{} from your left hand!", slips("slip")),
            (Locale::En, true, false) => format!(
                "{} your grasp and {} from your left hand!",
                slips("evade"),
                otense(is_plural(o, whose), "drop")
            ),
            (Locale::En, true, true) => format!(
                "Your left hand spasms and drops {}!",
                yobjnam(o, whose, None, locale)
            ),
            (Locale::Uk, _, true) if cursed => {
                format!("Ваша ліва рука сіпається й випускає {}!", xname(o, locale))
            }
            (Locale::Uk, _, _) => {
                format!("{} випадає з вашої лівої руки!", yname2(o, whose, locale))
            }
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
        o: &ObjView,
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
    pub fn tool_weapon_welded(hands: bool, verb: &str, o: &ObjView, locale: Locale) -> String {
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
    pub fn now_wield(o: &ObjView, w: WornPhrase, locale: Locale) -> String {
        let name = doname(&o.worn_as(w), locale);
        match locale {
            Locale::En => format!("You now wield {name}."),
            Locale::Uk => format!("Тепер ви тримаєте {name}."),
        }
    }
}
