//! What a monster does in its turn (C monmove.c, mon.c, dig.c, hack.c): the
//! doors, the digging, the webs and the boulders after its step (T1); flight,
//! water and lava, the shrieker and the mind flayer, the pet in the way (T2).

use nethacked_types::Locale;

use crate::grammar::s_suffix;
use crate::monnam::{adjmonnam_cap, mon_nam, monnam_cap, y_monnam, y_monnam_cap, MonsterView, Sex};
use crate::{capitalize_first, Messages};

/// How the hero learns of a thing: C `You_see`, `You_hear`, `You_feel`
/// (pline.c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sense {
    See,
    Feel,
}

/// What a monster does to a door it stands in (C `postmov`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorChange {
    /// It unlocks a locked door and opens it.
    Unlocks,
    /// It opens a closed door.
    Opens,
    /// It breaks the door.
    Smashes,
}

/// What the hero feels of a draft (C `draft_message`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Draft {
    /// A door was eaten: "an unexpected draft".
    Unexpected,
    /// A hallucinating hero: "like you are 1-A" or, when an attribute is
    /// below 6, "4-F".
    Conscript { unfit: bool },
    /// A secret corridor opened: "a draft".
    Plain,
    /// A hallucinating hero: C's `draft_reaction[i]`, 0 to 3.
    Reaction(usize),
}

/// How the hero hears (C `You_hear`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hearing {
    /// "You hear".
    Plainly,
    /// Under water: "You barely hear".
    Barely,
    /// Unconscious: "You dream that you hear".
    Dreaming,
}

impl Messages {
    /// The opening of C `You_hear`.
    // C: pline.c You_hear
    pub fn you_hear(how: Hearing, locale: Locale) -> &'static str {
        match (locale, how) {
            (Locale::En, Hearing::Plainly) => "You hear",
            (Locale::En, Hearing::Barely) => "You barely hear",
            (Locale::En, Hearing::Dreaming) => "You dream that you hear",
            (Locale::Uk, Hearing::Plainly) => "Ви чуєте",
            (Locale::Uk, Hearing::Barely) => "Ви ледь чуєте",
            (Locale::Uk, Hearing::Dreaming) => "Вам сниться, що ви чуєте",
        }
    }

    /// The opening of C `You_see` and `You_feel`: "You dream
    /// that you see" for an unconscious hero, "You sense" for a blind one
    /// who is told what she sees.
    // C: pline.c You_see, You_feel
    pub fn you_sense(sense: Sense, dreams: bool, blind: bool, locale: Locale) -> &'static str {
        match (locale, sense, dreams, blind) {
            (Locale::En, Sense::See, true, _) => "You dream that you see",
            (Locale::En, Sense::See, false, true) => "You sense",
            (Locale::En, Sense::See, false, false) => "You see",
            (Locale::En, Sense::Feel, true, _) => "You dream that you feel",
            (Locale::En, Sense::Feel, false, _) => "You feel",
            (Locale::Uk, Sense::See, true, _) => "Вам сниться, що ви бачите",
            (Locale::Uk, Sense::See, false, true) => "Ви відчуваєте",
            (Locale::Uk, Sense::See, false, false) => "Ви бачите",
            (Locale::Uk, Sense::Feel, true, _) => "Вам сниться, що ви відчуваєте",
            (Locale::Uk, Sense::Feel, false, _) => "Ви відчуваєте",
        }
    }

    /// C `mb_trapped` (monmove.c:58).
    pub fn door_explodes(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "KABOOM!!  You see a door explode.",
            Locale::Uk => "БАБАХ!!  Ви бачите, як вибухають двері.",
        }
    }

    /// C `mb_trapped` (monmove.c:60): a "distant" explosion farther than
    /// seven squares, else a "nearby" one. `you` is [`Messages::you_sense`].
    pub fn door_explosion_heard(you: &str, distant: bool, locale: Locale) -> String {
        match (locale, distant) {
            (Locale::En, true) => format!("{you} a distant explosion."),
            (Locale::En, false) => format!("{you} a nearby explosion."),
            (Locale::Uk, true) => format!("{you} далекий вибух."),
            (Locale::Uk, false) => format!("{you} близький вибух."),
        }
    }

    /// C `m_break_boulder` (monmove.c:152): a priest "mutters a prayer",
    /// anyone else "an incantation".
    pub fn mon_mutters(mon: &MonsterView, prayer: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, prayer) {
            (Locale::En, true) => format!("{who} mutters a prayer."),
            (Locale::En, false) => format!("{who} mutters an incantation."),
            (Locale::Uk, true) => format!("{who} бурмоче молитву."),
            (Locale::Uk, false) => format!("{who} бурмоче закляття."),
        }
    }

    /// C `m_break_boulder` (monmove.c:160).
    pub fn boulder_falls_apart(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The boulder falls apart.",
            Locale::Uk => "Валун розсипається.",
        }
    }

    /// C `maybe_spin_web` (monmove.c:1286): "Something spins a web." for a
    /// spinner the hero does not spot.
    pub fn spins_a_web(mon: Option<&MonsterView>, locale: Locale) -> String {
        let who = match (mon, locale) {
            (Some(view), _) => capitalize_first(&y_monnam(view, locale)),
            (None, Locale::En) => "Something".to_string(),
            (None, Locale::Uk) => "Щось".to_string(),
        };
        match locale {
            Locale::En => format!("{who} spins a web."),
            Locale::Uk => format!("{who} плете павутину."),
        }
    }

    /// C `postmov` (monmove.c:1551): a fog cloud or a light "flows" under
    /// the door, anything else amorphous "oozes".
    pub fn mon_under_the_door(mon: &MonsterView, flows: bool, locale: Locale) -> String {
        let who = y_monnam_cap(mon, locale);
        match (locale, flows) {
            (Locale::En, true) => format!("{who} flows under the door."),
            (Locale::En, false) => format!("{who} oozes under the door."),
            (Locale::Uk, true) => format!("{who} протікає під дверима."),
            (Locale::Uk, false) => format!("{who} просочується під дверима."),
        }
    }

    /// C `postmov` (monmove.c:1567, 1585, 1609): the hero sees the monster
    /// at the door.
    pub fn mon_at_door(mon: &MonsterView, change: DoorChange, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let what = match (locale, change) {
            (Locale::En, DoorChange::Unlocks) => "unlocks and opens a door",
            (Locale::En, DoorChange::Opens) => "opens a door",
            (Locale::En, DoorChange::Smashes) => "smashes down a door",
            (Locale::Uk, DoorChange::Unlocks) => "відмикає й відчиняє двері",
            (Locale::Uk, DoorChange::Opens) => "відчиняє двері",
            (Locale::Uk, DoorChange::Smashes) => "вибиває двері",
        };
        format!("{who} {what}.")
    }

    /// C `postmov` (monmove.c:1570-1614): the hero sees the door but not the
    /// monster, or only hears it. `you` is [`Messages::you_sense`].
    pub fn door_changes(you: &str, change: DoorChange, locale: Locale) -> String {
        match (locale, change) {
            (Locale::En, DoorChange::Unlocks) => format!("{you} a door unlock and open."),
            (Locale::En, DoorChange::Opens) => format!("{you} a door open."),
            (Locale::En, DoorChange::Smashes) => format!("{you} a door crash open."),
            (Locale::Uk, DoorChange::Unlocks) => {
                format!("{you}, як двері відмикаються й відчиняються.")
            }
            (Locale::Uk, DoorChange::Opens) => format!("{you}, як двері відчиняються."),
            (Locale::Uk, DoorChange::Smashes) => format!("{you}, як двері з тріском вилітають."),
        }
    }

    /// C `mdig_tunnel` (dig.c:1470). `you` is [`Messages::you_sense`].
    pub fn crashing_rock(you: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you} crashing rock."),
            Locale::Uk => format!("{you} гуркіт каміння."),
        }
    }

    /// C `draft_message` (dig.c:1515-1541). `you` is [`Messages::you_sense`]
    /// of [`Sense::Feel`].
    pub fn draft(you: &str, draft: Draft, locale: Locale) -> String {
        const EN: [&str; 4] = ["enlisting", "marching", "protesting", "fleeing"];
        const UK: [&str; 4] = [
            "записуєтеся до війська",
            "марширувате",
            "протестуєте",
            "тікаєте",
        ];
        let class = |unfit: bool| if unfit { "4-F" } else { "1-A" };
        match (locale, draft) {
            (Locale::En, Draft::Unexpected) => format!("{you} an unexpected draft."),
            (Locale::En, Draft::Conscript { unfit }) => {
                format!("{you} like you are {}.", class(unfit))
            }
            (Locale::En, Draft::Plain) => format!("{you} a draft."),
            (Locale::En, Draft::Reaction(i)) => format!("{you} like {}.", EN[i.min(3)]),
            (Locale::Uk, Draft::Unexpected) => format!("{you} несподіваний протяг."),
            (Locale::Uk, Draft::Conscript { unfit }) => {
                format!("{you}, ніби ви {}.", class(unfit))
            }
            (Locale::Uk, Draft::Plain) => format!("{you} протяг."),
            (Locale::Uk, Draft::Reaction(i)) => format!("{you}, ніби {}.", UK[i.min(3)]),
        }
    }
}

/// What lava does to a monster (C `minliquid_core`, mon.c:1028-1049; the
/// first three by `on_fire`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InLava {
    BoilsAway,
    MeltsAway,
    BurnsToACrisp,
    /// A fire resistant one at its last point.
    Surrenders,
    BurnsSlightly,
}

/// Why the hero stops before a pet or a peaceful monster (C `do_attack`,
/// `domove_swap_with_pet`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    InTheWay,
    NoDiagonal,
    NoRoomByTheBoulder,
    WontFitThrough,
    /// It is held by a trap: "that " and its name, or "a " and the name of
    /// one the hero had not seen.
    CantMoveOutOf(String),
    WontSwap,
}

/// What a mind flayer's blast finds (C `mind_blast`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locks {
    Telepathy,
    LatentTelepathy,
    Mind,
}

impl Messages {
    /// C `bee_eat_jelly` (monmove.c:405); `item` has its article.
    pub fn bee_eats(mon: &MonsterView, item: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} eats {item}."),
            Locale::Uk => format!("{who} з'їдає {item}."),
        }
    }

    /// C `monflee` (monmove.c:493): a paralyzed or sessile monster.
    pub fn mon_flinches(mon: &MonsterView, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} seems to flinch.",
                adjmonnam_cap(mon, "immobile", locale)
            ),
            Locale::Uk => format!(
                "{} ніби здригається.",
                adjmonnam_cap(mon, "нерухомий", locale)
            ),
        }
    }

    /// C `monflee` (monmove.c:517).
    pub fn mon_turns_to_flee(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} turns to flee."),
            Locale::Uk => format!("{who} кидається навтьоки."),
        }
    }

    /// C `mind_blast` (monmove.c:588).
    pub fn mon_concentrates(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} concentrates."),
            Locale::Uk => format!("{who} зосереджується."),
        }
    }

    /// C `mind_blast` (monmove.c:590-596): far away, or over the hero, and
    /// soothing from a peaceful one.
    pub fn psychic_wave(far: bool, soothing: bool, locale: Locale) -> &'static str {
        match (locale, far, soothing) {
            (Locale::En, true, _) => "You sense a faint wave of psychic energy.",
            (Locale::En, false, false) => "A wave of psychic energy pours over you!",
            (Locale::En, false, true) => "It feels quite soothing.",
            (Locale::Uk, true, _) => "Ви відчуваєте слабку хвилю психічної енергії.",
            (Locale::Uk, false, false) => "Хвиля психічної енергії накриває вас!",
            (Locale::Uk, false, true) => "Це досить заспокоює.",
        }
    }

    /// C `mind_blast` (monmove.c:615).
    pub fn locks_on_to_you(what: Locks, locale: Locale) -> &'static str {
        match (locale, what) {
            (Locale::En, Locks::Telepathy) => "It locks on to your telepathy!",
            (Locale::En, Locks::LatentTelepathy) => "It locks on to your latent telepathy!",
            (Locale::En, Locks::Mind) => "It locks on to your mind!",
            (Locale::Uk, Locks::Telepathy) => "Вона чіпляється за вашу телепатію!",
            (Locale::Uk, Locks::LatentTelepathy) => "Вона чіпляється за вашу приховану телепатію!",
            (Locale::Uk, Locks::Mind) => "Вона чіпляється за ваш розум!",
        }
    }

    /// C `mind_blast` (monmove.c:639).
    pub fn locks_on_to(mon: &MonsterView, locale: Locale) -> String {
        let whom = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("It locks on to {whom}."),
            Locale::Uk => format!("Вона чіпляється за {whom}."),
        }
    }

    /// C `m_respond_shrieker` (mon.c:4092).
    pub fn mon_shrieks(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} shrieks."),
            Locale::Uk => format!("{who} верещить."),
        }
    }

    /// C `minliquid_core` (mon.c:997): an iron golem in water.
    pub fn mon_rusts(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} rusts."),
            Locale::Uk => format!("{who} іржавіє."),
        }
    }

    /// C `minliquid_core` (mon.c:1028-1049).
    pub fn mon_in_lava(mon: &MonsterView, what: InLava, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let does = match (locale, what) {
            (Locale::En, InLava::BoilsAway) => "boils away",
            (Locale::En, InLava::MeltsAway) => "melts away",
            (Locale::En, InLava::BurnsToACrisp) => "burns to a crisp",
            (Locale::En, InLava::Surrenders) => "surrenders to the fire",
            (Locale::En, InLava::BurnsSlightly) => "burns slightly",
            (Locale::Uk, InLava::BoilsAway) => "википає",
            (Locale::Uk, InLava::MeltsAway) => "розтає",
            (Locale::Uk, InLava::BurnsToACrisp) => "згоряє дотла",
            (Locale::Uk, InLava::Surrenders) => "скоряється вогню",
            (Locale::Uk, InLava::BurnsSlightly) => "трохи обпікається",
        };
        format!("{who} {does}.")
    }

    /// C `minliquid_core` (mon.c:1083, 1086): it drowns as it moves, or the
    /// hero drowned it.
    pub fn mon_drowns(mon: &MonsterView, by_you: bool, locale: Locale) -> String {
        match (locale, by_you) {
            (Locale::En, false) => format!("{} drowns.", monnam_cap(mon, locale)),
            (Locale::En, true) => format!("You drown {}.", mon_nam(mon, locale)),
            (Locale::Uk, false) => format!("{} тоне.", monnam_cap(mon, locale)),
            (Locale::Uk, true) => format!("Ви топите: {}.", mon_nam(mon, locale)),
        }
    }

    /// C `minliquid_core` (mon.c:1091): the engulfer of the hero drowns.
    pub fn engulfer_sinks(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} sinks as water rushes in and flushes you out."),
            Locale::Uk => format!("{who} тоне, вода вривається й вимиває вас назовні."),
        }
    }

    /// C `split_mon` (potion.c:2908): `heat` is whose heat split it: the
    /// name of a monster, or `None` for the hero's.
    pub fn mon_multiplies(
        mon: &MonsterView,
        heat: Option<Option<&MonsterView>>,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(mon, locale);
        let reason = heat_reason(heat, locale);
        match locale {
            Locale::En => format!("{who} multiplies{reason}!"),
            Locale::Uk => format!("{who} розмножується{reason}!"),
        }
    }

    /// C `release_hero` (monmove.c:369).
    pub fn you_get_released(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You get released!",
            Locale::Uk => "Вас відпускають!",
        }
    }

    /// C `mon_yells` (monmove.c:113-124): a deaf hero sees the gesture
    /// (`gesture`: "waves her arms", "shakes its head"), one who hears it the
    /// shout, an unseen one "someone".
    pub fn mon_yells(mon: Option<&MonsterView>, gesture: Option<&str>, locale: Locale) -> String {
        let who = |m| crate::monnam::a_monnam_cap(m, locale);
        match (locale, mon, gesture) {
            (Locale::En, Some(m), Some(g)) => format!("{} angrily {g}!", who(m)),
            (Locale::En, Some(m), None) => format!("{} yells:", who(m)),
            (Locale::En, None, _) => "You hear someone yell:".to_string(),
            (Locale::Uk, Some(m), Some(g)) => format!("{} сердито {g}!", who(m)),
            (Locale::Uk, Some(m), None) => format!("{} кричить:", who(m)),
            (Locale::Uk, None, _) => "Ви чуєте, як хтось кричить:".to_string(),
        }
    }

    /// C `mon_yells` (monmove.c:110-114): "shakes %s head" for a monster
    /// without limbs, else "waves %s arms" (`mhis`, `mbodypart`).
    // not modelled: mbodypart, a monster's own head and arms, such as a
    // blob's "cerebral area" (polyself.c:1983) (M7)
    pub fn angry_gesture(nolimbs: bool, his: Sex, locale: Locale) -> String {
        let his = his.his(locale);
        match (locale, nolimbs) {
            (Locale::En, true) => format!("shakes {his} head"),
            (Locale::En, false) => format!("waves {his} arms"),
            (Locale::Uk, true) => "хитає головою".to_string(),
            (Locale::Uk, false) => "махає руками".to_string(),
        }
    }

    /// C `do_attack` (uhitm.c:500) and `domove_swap_with_pet` (hack.c:2126-
    /// 2160): the hero stops before `mon`.
    pub fn you_stop_before(mon: &MonsterView, why: &Stop, locale: Locale) -> String {
        let who = y_monnam_cap(mon, locale);
        let en = |rest: &str| format!("You stop.  {who} {rest}");
        let uk = |rest: &str| format!("Ви зупиняєтеся.  {who} {rest}");
        match (locale, why) {
            (Locale::En, Stop::InTheWay) => en("is in the way!"),
            (Locale::En, Stop::NoDiagonal) => en("can't move diagonally."),
            (Locale::En, Stop::NoRoomByTheBoulder) => {
                en("won't fit into the same spot that you're at.")
            }
            (Locale::En, Stop::WontFitThrough) => en("won't fit through."),
            (Locale::En, Stop::CantMoveOutOf(trap)) => en(&format!("can't move out of {trap}.")),
            (Locale::En, Stop::WontSwap) => en("doesn't want to swap places."),
            (Locale::Uk, Stop::InTheWay) => uk("заважає пройти!"),
            (Locale::Uk, Stop::NoDiagonal) => uk("не може рухатися навскіс."),
            (Locale::Uk, Stop::NoRoomByTheBoulder) => uk("не вміститься поруч із вами."),
            (Locale::Uk, Stop::WontFitThrough) => uk("не пролізе."),
            (Locale::Uk, Stop::CantMoveOutOf(trap)) => uk(&format!("не може вибратися: {trap}.")),
            (Locale::Uk, Stop::WontSwap) => uk("не хоче мінятися місцями."),
        }
    }

    /// C `do_attack` (uhitm.c:505).
    pub fn doesnt_seem_to_move(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} doesn't seem to move!"),
            Locale::Uk => format!("{who} ніби не рухається!"),
        }
    }

    /// C `domove_swap_with_pet` (hack.c:2169): "frighten" a monster that is
    /// not peaceful; `who` is [`crate::monnam::swapped_nam`].
    pub fn you_frighten(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You frighten {who}."),
            Locale::Uk => format!("Ви лякаєте: {who}."),
        }
    }

    /// C `domove_swap_with_pet` (hack.c:2214).
    pub fn guilty_about_your_pet(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel guilty about losing your pet like this.",
            Locale::Uk => "Ви почуваєтеся винними, що отак втратили свого улюбленця.",
        }
    }
}

/// C `split_mon`'s `reason`: whose heat it was, `Some(None)` the hero's.
pub(super) fn heat_reason(heat: Option<Option<&MonsterView>>, locale: Locale) -> String {
    match (locale, heat) {
        (_, None) => String::new(),
        (Locale::En, Some(None)) => " from your heat".to_string(),
        (Locale::En, Some(Some(m))) => format!(" from {} heat", s_suffix(&mon_nam(m, locale))),
        (Locale::Uk, Some(None)) => " від вашого тепла".to_string(),
        (Locale::Uk, Some(Some(m))) => format!(" від тепла: {}", mon_nam(m, locale)),
    }
}
