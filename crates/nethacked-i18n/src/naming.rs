//! The texts of calling types and naming objects (C `do_name.c` `docall`,
//! `do_oname`, `namefloorobj`, `docallcmd`; `o_init.c` `rename_disco`; D2).

use nethacked_types::{Buc, ItemClass, Locale};

use crate::grammar::{an, cap_the};
use crate::objnam::{self, ObjKind, ObjView};
use crate::{capitalize_first, Messages};

/// C's `docall_xname(obj)`: one of it, without what the player would not call
/// a type by, with its article: "a brilliant blue potion".
// C: do_name.c docall_xname
pub fn docall_xname(o: &ObjView, locale: Locale) -> String {
    let mut otemp = ObjView {
        oname: None,
        quan: 1,
        // in case water is already known, convert "[un]holy water" to "water"
        buc: Buc::Uncursed,
        ..o.clone()
    };
    // attributes that are doname() caliber but get formatted by xname()
    match (otemp.typ.class, otemp.typ.kind) {
        (ItemClass::Weapon, _) => otemp.poisoned = false,
        (ItemClass::Potion, _) => otemp.diluted = false,
        (_, ObjKind::Towel | ObjKind::Statue) => {
            otemp.spe = 0; // not wet or historic
            otemp.historic = false;
        }
        (_, ObjKind::Tin) => otemp.known = false, // no tin type, no monster
        (_, ObjKind::Figurine) => otemp.monster = None,
        (ItemClass::Ball, _) => otemp.owt = otemp.oc_weight, // not "very heavy"
        // 6*20, neither a small glob nor a large one: "medium"
        (_, ObjKind::Glob) => otemp.owt = 120,
        _ => {}
    }
    match locale {
        Locale::En => an(&objnam::xname(&otemp, locale)),
        Locale::Uk => objnam::xname(&otemp, locale),
    }
}

/// The question about the object `o` between `ask` and `end`.
fn question(
    (ask, end): (&str, &str),
    o: &ObjView,
    func: objnam::NameFn<'_>,
    last_r: &str,
    locale: Locale,
) -> String {
    let altfunc: objnam::NameFn<'_> = &objnam::simpleonames;
    objnam::safe_qbuf(ask, end, o, func, Some(altfunc), last_r, locale)
}

/// What `docallcmd`'s menu names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameWhat {
    /// C's `m`: a monster.
    Monster,
    /// C's `i`: one object.
    Object,
    /// C's `o`: its type.
    Type,
    /// C's `f`.
    FloorType,
    /// C's `d`.
    Discovery,
    /// C's `a`: the level she is on.
    Level,
}

impl Messages {
    /// The title of `docallcmd`'s menu (do_name.c:550).
    pub fn what_to_name(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "What do you want to name?",
            Locale::Uk => "Що ви хочете назвати?",
        }
    }

    /// A row of `docallcmd`'s menu (do_name.c:531-544).
    pub fn name_what(what: NameWhat, locale: Locale) -> &'static str {
        let (en, uk) = match what {
            NameWhat::Monster => return Self::name_a_monster(locale),
            NameWhat::Object => (
                "a particular object in inventory",
                "одну з речей у вашій торбі",
            ),
            NameWhat::Type => (
                "the type of an object in inventory",
                "тип речі у вашій торбі",
            ),
            NameWhat::FloorType => (
                "the type of an object upon the floor",
                "тип речі на підлозі",
            ),
            NameWhat::Discovery => (
                "the type of an object on discoveries list",
                "тип речі зі списку відкриттів",
            ),
            NameWhat::Level => (
                "record an annotation for the current level",
                "записати назву для цього рівня",
            ),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// `namefloorobj`'s goal (do_name.c:691) in `getpos`'s line
    /// (getpos.c:861).
    pub fn move_cursor_to_object(over: bool, locale: Locale) -> &'static str {
        match locale {
            Locale::En if over => "Move cursor to object on map (or '.' for one over you):",
            Locale::Uk if over => {
                "Наведіть курсор на річ на карті (або '.' для тієї, що над вами):"
            }
            Locale::En => "Move cursor to object on map (or '.' for one under you):",
            Locale::Uk => "Наведіть курсор на річ на карті (або '.' для тієї, що під вами):",
        }
    }

    /// `docall`'s question (do_name.c:651): "Call a brilliant blue potion:".
    // not modelled: "Call a stream of %s fluid:", the water of a sink (M7)
    pub fn call_type(o: &ObjView, locale: Locale) -> String {
        let (frame, last_r) = match locale {
            Locale::En => (("Call ", ":"), "thing"),
            Locale::Uk => (("Як назвати: ", "?"), "річ"),
        };
        question(frame, o, &docall_xname, last_r, locale)
    }

    /// `do_oname`'s question (do_name.c:302): "What do you want to name this
    /// dagger?"; `plural` is C's `is_plural(obj)`.
    pub fn name_item(o: &ObjView, plural: bool, locale: Locale) -> String {
        let (frame, last_r) = match locale {
            Locale::En if plural => (("What do you want to name these ", "?"), "item"),
            Locale::En => (("What do you want to name this ", "?"), "item"),
            Locale::Uk => (("Яке ім'я дати: ", "?"), "предмет"),
        };
        question(frame, o, &objnam::xname, last_r, locale)
    }

    /// `do_oname` of a novel (do_name.c:298); `who` is C's `Ysimple_name2`.
    pub fn has_published_name(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} already has a published name."),
            Locale::Uk => format!("{}: назву вже опубліковано.", capitalize_first(who)),
        }
    }

    /// `do_oname` of an artifact's name that she may not give.
    // C: do_name.c do_oname
    pub fn hand_slips_engraving(hand: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("While engraving, your {hand} slips."),
            Locale::Uk => "Під час гравіювання ваша рука зісковзує.".into(),
        }
    }

    /// `do_oname`: what came of it.
    // C: do_name.c do_oname
    pub fn you_engrave_name(name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You engrave: \"{name}\"."),
            Locale::Uk => format!("Ви гравіюєте: «{name}»."),
        }
    }

    /// `readobjnam`: an artifact that is denied her; `hands`, "hands".
    // C: objnam.c readobjnam
    pub fn wish_disappears(hands: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("For a moment, you feel something in your {hands}, but it disappears!")
            }
            Locale::Uk => "На мить ви щось відчуваєте в руках, але воно зникає!".into(),
        }
    }

    /// `do_oname` of an artifact (do_name.c:322).
    pub fn resists_the_attempt(who: Option<&str>, locale: Locale) -> String {
        match (locale, who) {
            (Locale::En, who) => {
                format!("{} resists the attempt.", who.unwrap_or("The artifact"))
            }
            (Locale::Uk, Some(who)) => format!("{who} опирається вашій спробі."),
            (Locale::Uk, None) => "Артефакт опирається вашій спробі.".into(),
        }
    }

    /// `docallcmd` of an object the hero has not seen (do_name.c:577).
    pub fn never_recognize_another(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You would never recognize another one.",
            Locale::Uk => "Іншої такої речі ви ніколи б не впізнали.",
        }
    }

    /// `silly_thing` for a call of the Amulet of Yendor or of an imitation
    /// not known as one (invent.c:2128).
    pub fn amulet_dislikes_names(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The Amulet doesn't like being called names.",
            Locale::Uk => "Амулет не любить, коли його обзивають.",
        }
    }

    /// `namefloorobj` without an object (do_name.c:706).
    pub fn no_object_there(under_you: bool, locale: Locale) -> &'static str {
        match (locale, under_you) {
            (Locale::En, true) => "There doesn't seem to be any object under you.",
            (Locale::En, false) => "There doesn't seem to be any object there.",
            (Locale::Uk, true) => "Здається, під вами немає жодної речі.",
            (Locale::Uk, false) => "Здається, там немає жодної речі.",
        }
    }

    /// `namefloorobj` while hallucinating (do_name.c:741): the object calls
    /// the hero names.
    pub fn decides_to_call_you(what: &str, plural: bool, name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let verb = if plural { "decide" } else { "decides" };
                format!("{} {verb} to call you \"{name}.\"", cap_the(what))
            }
            Locale::Uk => {
                let what = capitalize_first(what);
                let verb = if plural {
                    "вирішують"
                } else {
                    "вирішує"
                };
                format!("{what} {verb} назвати вас «{name}».")
            }
        }
    }

    /// `namefloorobj` of a type that takes no name (do_name.c:745).
    pub fn cant_be_assigned_a_type_name(what: &str, plural: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let that = if plural { "Those" } else { "That" };
                format!("{that} {what} can't be assigned a type name.")
            }
            Locale::Uk => format!(
                "{}: цьому типу не можна дати назву.",
                capitalize_first(what)
            ),
        }
    }

    /// `namefloorobj` of an object the hero has not seen up close
    /// (do_name.c:748).
    pub fn dont_know_well_enough(what: &str, plural: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let (that, it) = if plural {
                    ("those", "them")
                } else {
                    ("that", "it")
                };
                format!("You don't know {that} {what} well enough to name {it}.")
            }
            Locale::Uk => format!(
                "{}: ви знаєте це недостатньо, щоб дати назву.",
                capitalize_first(what)
            ),
        }
    }

    /// `rename_disco` when no discovery takes a name (o_init.c:1183).
    pub fn no_nameable_discoveries(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "None of your discoveries can be assigned names...",
            Locale::Uk => "Жодному з ваших відкриттів не можна дати назву...",
        }
    }

    /// The title of `rename_disco`'s menu (o_init.c:1185).
    pub fn pick_a_type_to_name(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Pick an object type to name",
            Locale::Uk => "Оберіть тип речі, який назвати",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objnam::TypeView;

    fn seen(class: ItemClass, kind: ObjKind, actual: &str) -> ObjView {
        ObjView {
            quan: 3,
            dknown: true,
            oname: Some("Bob".into()),
            typ: TypeView {
                class,
                kind,
                actual: Some(actual.into()),
                name_known: true,
                ..TypeView::default()
            },
            ..ObjView::default()
        }
    }

    #[test]
    fn a_called_object_is_one_without_its_own_marks() {
        let mut dart = seen(ItemClass::Weapon, ObjKind::Plain, "dart");
        dart.poisoned = true;
        assert_eq!(docall_xname(&dart, Locale::En), "a dart");
        let mut potion = seen(ItemClass::Potion, ObjKind::Water, "water");
        potion.diluted = true;
        potion.bknown = true;
        potion.buc = Buc::Blessed;
        assert_eq!(docall_xname(&potion, Locale::En), "a potion of water");
        let mut ball = seen(ItemClass::Ball, ObjKind::Plain, "heavy iron ball");
        (ball.owt, ball.oc_weight) = (960, 480);
        assert_eq!(docall_xname(&ball, Locale::En), "a heavy iron ball");
        let mut glob = seen(ItemClass::Food, ObjKind::Glob, "glob of gray ooze");
        glob.owt = 20;
        assert_eq!(
            docall_xname(&glob, Locale::En),
            "a medium glob of gray ooze"
        );
    }

    #[test]
    fn a_question_has_at_most_127_characters() {
        let mut ring = seen(ItemClass::Ring, ObjKind::Plain, "adornment");
        ring.typ.name_known = false;
        ring.typ.uname = Some("x".repeat(62));
        let q = Messages::call_type(&ring, Locale::En);
        assert_eq!(q, format!("Call a ring called {}:", "x".repeat(62)));
        ring.oname = Some("y".repeat(62));
        ring.quan = 1;
        let q = Messages::name_item(&ring, false, Locale::En);
        assert!(q.starts_with("What do you want to name this ring called x"));
        assert!(q.ends_with('?') && q.chars().count() <= 127, "{q}");
    }
}
