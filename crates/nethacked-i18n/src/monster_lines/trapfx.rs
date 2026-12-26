//! What a trap says when it goes off (M6a T1): the hero's and the monsters'
//! lines of C trap.c `dotrap`, `mintrap` and the `trapeffect_*` of the traps
//! that shoot, squeak, close, put to sleep, rust and do magic.

use nethacked_types::Locale;

use crate::grammar::{an, s_suffix, the};
use crate::monnam::{
    a_monnam_cap, mon_nam, monnam_cap, x_monnam, Article, MonsterView, SUPPRESS_SADDLE,
};
use crate::{t_explain, Messages};

pub(crate) mod burn;

/// The text of `locale`.
fn pick(locale: Locale, en: &'static str, uk: &'static str) -> &'static str {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

/// C `a_your[madeby_u]` (trap.c:77).
fn a_your(madeby_u: bool) -> &'static str {
    match madeby_u {
        true => "your",
        false => "a",
    }
}

/// C `A_Your[madeby_u]` (trap.c:78).
fn a_your_cap(madeby_u: bool) -> &'static str {
    match madeby_u {
        true => "Your",
        false => "A",
    }
}

/// The Ukrainian name of a part of `mbodypart`'s that the traps speak of, in
/// the accusative.
pub(crate) fn part_uk(part: &str) -> &str {
    match part {
        "head" => "голову",
        "arm" => "руку",
        "foot" => "ступню",
        "spine" | "backbone" => "хребет",
        "forelimb" | "foreleg" => "передню лапу",
        "rear claw" | "rear paw" => "задню лапу",
        "rear hoof" => "заднє копито",
        "wing" => "крило",
        "fin" => "плавець",
        "tentacle" => "щупальце",
        "body" => "тіло",
        "ray" | "beam" => "промінь",
        other => other,
    }
}

/// What a bear trap closes through or over without harm (trap.c:1497, 1502).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BearMisses {
    /// A body that is no obstacle.
    Through,
    /// The hero is small.
    Over,
}

impl Messages {
    /// C `dotrap` (trap.c:3021): `pline("Air currents pull you down into %s
    /// %s!", a_your[], trapname(ttype, TRUE))`.
    pub fn air_currents_pull_into(madeby_u: bool, trap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "Air currents pull you down into {} {trap}!",
                a_your(madeby_u)
            ),
            Locale::Uk => format!(
                "Потоки повітря тягнуть вас униз: {}!",
                t_explain(trap, locale)
            ),
        }
    }

    /// C `dotrap` (trap.c:3031): `You("%s over %s %s.", ..)`; an arrow trap
    /// that is not hers is "an" (`an`).
    pub fn go_over_trap(verb: &str, owner: (bool, bool), trap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You {verb} over {} {trap}.", owner_of(owner)),
            Locale::Uk => format!("Ви минаєте згори: {}.", t_explain(trap, locale)),
        }
    }

    /// C `dotrap` (trap.c:3042): `You("escape %s %s.", ..)`.
    pub fn escape_trap(owner: (bool, bool), trap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You escape {} {trap}.", owner_of(owner)),
            Locale::Uk => format!("Ви уникаєте пастки: {}.", t_explain(trap, locale)),
        }
    }

    /// C `trapeffect_arrow_trap` (trap.c:1203) and `trapeffect_dart_trap`
    /// (trap.c:1268): the rest of `You_hear("a loud click!")`, or "a soft
    /// click.".
    pub fn hear_trap_click(you: &str, loud: bool, locale: Locale) -> String {
        match (locale, loud) {
            (Locale::En, true) => format!("{you} a loud click!"),
            (Locale::En, false) => format!("{you} a soft click."),
            (Locale::Uk, true) => format!("{you} гучне клацання!"),
            (Locale::Uk, false) => format!("{you} тихе клацання."),
        }
    }

    /// C `trapeffect_arrow_trap` (trap.c:1211), `trapeffect_dart_trap`
    /// (trap.c:1276).
    pub fn trap_shoots_at_you(dart: bool, locale: Locale) -> &'static str {
        match (locale, dart) {
            (Locale::En, false) => "An arrow shoots out at you!",
            (Locale::En, true) => "A little dart shoots out at you!",
            (Locale::Uk, false) => "У вас вилітає стріла!",
            (Locale::Uk, true) => "У вас вилітає маленький дротик!",
        }
    }

    /// C `trapeffect_arrow_trap` (trap.c:1234) and the dart trap's.
    pub fn mon_triggers_nothing(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} triggers a trap but nothing happens."),
            Locale::Uk => format!("{who} зачіпає пастку, але нічого не стається."),
        }
    }

    /// C `trapeffect_rocktrap` (trap.c:1335): `ceiling` is C's.
    pub fn trap_door_opens_empty(ceiling: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "A trap door in {} opens, but nothing falls out!",
                the(ceiling)
            ),
            Locale::Uk => "Люк угорі відчиняється, але нічого не випадає!".into(),
        }
    }

    /// C `trapeffect_rocktrap` (trap.c:1347): `rock` is `xname(otmp)`,
    /// `head` `body_part(HEAD)`.
    pub fn trap_door_drops(ceiling: &str, rock: &str, head: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "A trap door in {} opens and {} falls on your {head}!",
                the(ceiling),
                an(rock)
            ),
            Locale::Uk => format!(
                "Люк угорі відчиняється, і на вашу {} падає {rock}!",
                part_uk(head)
            ),
        }
    }

    /// C `trapeffect_rocktrap` (trap.c:1353): `helm` is `helm_simple_name`.
    pub fn unfortunately_wearing(helm: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Unfortunately, you are wearing {}.", an(helm)),
            Locale::Uk => "На жаль, на вас шолом.".into(),
        }
    }

    /// C `trapeffect_rocktrap` (trap.c:1357).
    pub fn fortunately_hard_helmet(locale: Locale) -> &'static str {
        pick(
            locale,
            "Fortunately, you are wearing a hard helmet.",
            "На щастя, на вас твердий шолом.",
        )
    }

    /// C `trapeffect_rocktrap` (trap.c:1360): `hat` is `Yname2(uarmh)`.
    pub fn does_not_protect_you(hat: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{hat} does not protect you."),
            Locale::Uk => format!("Вас не захищає: {hat}."),
        }
    }

    /// C `trapeffect_rocktrap` (trap.c:1363).
    pub fn passes_harmlessly_through_you(locale: Locale) -> &'static str {
        pick(
            locale,
            "It passes harmlessly through you.",
            "Він проходить крізь вас без шкоди.",
        )
    }

    /// C `trapeffect_rocktrap` (trap.c:1385).
    pub fn trap_door_above_mon(mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("A trap door above {who} opens, but nothing falls out!"),
            Locale::Uk => format!("Над {who} відчиняється люк, але нічого не випадає!"),
        }
    }

    /// C `trapeffect_sqky_board` (trap.c:1424, 1426): she floats over the
    /// board.
    pub fn notice_loose_board(hallu: bool, locale: Locale) -> &'static str {
        match (locale, hallu) {
            (Locale::En, true) => "You notice a crease in the linoleum.",
            (Locale::En, false) => "You notice a loose board below you.",
            (Locale::Uk, true) => "Ви помічаєте складку на лінолеумі.",
            (Locale::Uk, false) => "Ви помічаєте під собою розхитану дошку.",
        }
    }

    /// C `trapeffect_sqky_board` (trap.c:1433): `note` is `trapnote`'s, and
    /// `None` for a deaf hero.
    pub fn board_beneath_you(note: Option<&str>, locale: Locale) -> String {
        match (locale, note) {
            (Locale::En, Some(note)) => format!("A board beneath you squeaks {note} loudly."),
            (Locale::En, None) => "A board beneath you vibrates.".into(),
            (Locale::Uk, Some(note)) => format!("Дошка під вами гучно рипить ({note})."),
            (Locale::Uk, None) => "Дошка під вами вібрує.".into(),
        }
    }

    /// C `trapeffect_sqky_board` (trap.c:1450).
    pub fn board_beneath_mon(mon: &MonsterView, note: &str, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("A board beneath {who} squeaks {note} loudly."),
            Locale::Uk => format!("Дошка під {who} гучно рипить ({note})."),
        }
    }

    /// C `trapeffect_sqky_board` (trap.c:1456).
    pub fn mon_cringes(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} stops momentarily and appears to cringe."),
            Locale::Uk => format!("{who} на мить завмирає і наче щулиться."),
        }
    }

    /// C `trapeffect_sqky_board` (trap.c:1471): `You_hear("%s squeak %s.")`.
    pub fn hear_squeak(you: &str, note: &str, near: bool, locale: Locale) -> String {
        match (locale, near) {
            (Locale::En, true) => format!("{you} {note} squeak nearby."),
            (Locale::En, false) => format!("{you} {note} squeak in the distance."),
            (Locale::Uk, true) => format!("{you} рипіння поблизу ({note})."),
            (Locale::Uk, false) => format!("{you} рипіння вдалині ({note})."),
        }
    }

    /// C `trapeffect_bear_trap` (trap.c:1497, 1502).
    pub fn bear_trap_misses(madeby_u: bool, how: BearMisses, locale: Locale) -> String {
        let trap = a_your_cap(madeby_u);
        match (locale, how) {
            (Locale::En, BearMisses::Through) => {
                format!("{trap} bear trap closes harmlessly through you.")
            }
            (Locale::En, BearMisses::Over) => {
                format!("{trap} bear trap closes harmlessly over you.")
            }
            (Locale::Uk, BearMisses::Through) => "Капкан без шкоди змикається крізь вас.".into(),
            (Locale::Uk, BearMisses::Over) => "Капкан без шкоди змикається над вами.".into(),
        }
    }

    /// C `trapeffect_bear_trap` (trap.c:1508, 1513): on the foot of the hero,
    /// or of her `steed`.
    pub fn bear_trap_closes(
        madeby_u: bool,
        steed: Option<&MonsterView>,
        foot: &str,
        locale: Locale,
    ) -> String {
        let trap = a_your_cap(madeby_u);
        let whose = steed.map(|m| mon_nam(m, locale));
        match (locale, whose) {
            (Locale::En, Some(who)) => {
                format!("{trap} bear trap closes on {} {foot}!", s_suffix(&who))
            }
            (Locale::En, None) => format!("{trap} bear trap closes on your {foot}!"),
            (Locale::Uk, Some(who)) => {
                format!("Капкан змикається, вхопивши {}: {who}!", part_uk(foot))
            }
            (Locale::Uk, None) => format!("Капкан змикається, вхопивши вашу {}!", part_uk(foot)),
        }
    }

    /// C `trapeffect_bear_trap` (trap.c:1516): an owlbear or a bugbear.
    pub fn howl_in_anger(locale: Locale) -> &'static str {
        pick(locale, "You howl in anger!", "Ви виєте від люті!")
    }

    /// C `trapeffect_bear_trap` (trap.c:1518): `boots` is `Yname2(uarmf)`.
    pub fn boots_protect_leg(boots: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{boots} protects your leg."),
            Locale::Uk => format!("Вашу ногу захищає взуття: {boots}."),
        }
    }

    /// C `trapeffect_bear_trap` (trap.c:1534): or, `evades`, 1547.
    pub fn mon_in_bear_trap(
        mon: &MonsterView,
        madeby_u: bool,
        evades: bool,
        locale: Locale,
    ) -> String {
        let (who, a) = (monnam_cap(mon, locale), a_your(madeby_u));
        match (locale, evades) {
            (Locale::En, false) => format!("{who} is caught in {a} bear trap!"),
            (Locale::En, true) => format!("{who} evades {a} bear trap!"),
            (Locale::Uk, false) => format!("{who} потрапляє в капкан!"),
            (Locale::Uk, true) => format!("{who} уникає капкана!"),
        }
    }

    /// C `trapeffect_bear_trap` (trap.c:1542): the rest of `You_hear`.
    pub fn hear_angry_bear(you: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you} the roaring of an angry bear!"),
            Locale::Uk => format!("{you} ревіння розлюченого ведмедя!"),
        }
    }

    /// C `trapeffect_slp_gas_trap` (trap.c:1572, 1575).
    pub fn cloud_of_gas(sleeps: bool, locale: Locale) -> &'static str {
        match (locale, sleeps) {
            (Locale::En, true) => "A cloud of gas puts you to sleep!",
            (Locale::En, false) => "You are enveloped in a cloud of gas!",
            (Locale::Uk, true) => "Хмара газу присипляє вас!",
            (Locale::Uk, false) => "Вас огортає хмара газу!",
        }
    }

    /// C `trapeffect_slp_gas_trap` (trap.c:1587), `steedintrap` (trap.c:3137).
    pub fn mon_suddenly_asleep(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} suddenly falls asleep!"),
            Locale::Uk => format!("{who} раптом засинає!"),
        }
    }

    /// C `trapeffect_poly_trap` (trap.c:2474-2481): how the hero comes to
    /// the trap. `steed` is what she leads onto it.
    pub fn onto_polymorph_trap(
        sitting: bool,
        steed: Option<(&MonsterView, bool)>,
        verb: &str,
        locale: Locale,
    ) -> String {
        let steed = steed.map(|(view, named)| {
            let article = if named { Article::None } else { Article::The };
            x_monnam(view, article, None, SUPPRESS_SADDLE, false, locale)
        });
        match (locale, sitting, steed) {
            (Locale::En, true, _) => "You trigger a polymorph trap!".into(),
            (Locale::En, _, Some(who)) => format!("You lead {who} onto a polymorph trap!"),
            (Locale::En, _, None) => format!("You {verb} onto a polymorph trap!"),
            (Locale::Uk, true, _) => "Ви активуєте пастку поліморфізму!".into(),
            (Locale::Uk, _, Some(who)) => format!("Ви заводите у пастку поліморфізму: {who}!"),
            (Locale::Uk, _, None) => "Ви ступаєте в пастку поліморфізму!".into(),
        }
    }

    /// C `trapeffect_poly_trap` (trap.c:2484): `boots` is `Yname2(uarmf)`.
    pub fn boots_warp(boots: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{boots} warps strangely."),
            Locale::Uk => format!("Дивно викривляється: {boots}."),
        }
    }

    /// C `trapeffect_poly_trap` (trap.c:2492, 2498).
    pub fn feel_polymorph_trap(changes: bool, locale: Locale) -> &'static str {
        match (locale, changes) {
            (Locale::En, false) => "You feel momentarily different.",
            (Locale::En, true) => "You feel a change coming over you.",
            (Locale::Uk, false) => "На мить ви почуваєтеся інакше.",
            (Locale::Uk, true) => "Ви відчуваєте, що змінюєтеся.",
        }
    }

    /// C `mintrap` (trap.c:3757).
    pub fn mon_pulls_free(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} pulls free..."),
            Locale::Uk => format!("{who} вивільняється..."),
        }
    }

    /// C `mintrap` (trap.c:3765).
    pub fn mon_climbs_out_of_pit(mon: &MonsterView, easily: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, easily) {
            (Locale::En, true) => format!("{who} climbs easily out of the pit."),
            (Locale::En, false) => format!("{who} climbs out of the pit."),
            (Locale::Uk, true) => format!("{who} легко вилазить з ями."),
            (Locale::Uk, false) => format!("{who} вилазить з ями."),
        }
    }

    /// C `mintrap` (trap.c:3768): `trap` is `trapname`.
    pub fn mon_pulls_free_of(mon: &MonsterView, trap: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} pulls free of the {trap}."),
            Locale::Uk => format!("{who} вивільняється: {}.", t_explain(trap, locale)),
        }
    }

    /// C `mintrap` (trap.c:3776, 3783): a metallivore in a trap; a bear trap
    /// or the spikes of a pit.
    pub fn mon_eats_trap(mon: &MonsterView, spikes: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, spikes) {
            (Locale::En, false) => format!("{who} eats a bear trap!"),
            (Locale::En, true) => format!("{who} munches on some spikes!"),
            (Locale::Uk, false) => format!("{who} з'їдає капкан!"),
            (Locale::Uk, true) => format!("{who} гризе шипи!"),
        }
    }

    /// C `use_defensive` (muse.c:1047): "The gnome jumps into a trap door!"
    pub fn mon_goes_into_trap(mon: &MonsterView, verb: &str, trap: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} {verb} into a {trap}!"),
            Locale::Uk => format!("{who} {verb} сюди: {}!", t_explain(trap, locale)),
        }
    }

    /// C `mintrap` (trap.c:3833).
    pub fn trapped_mon_appears(mon: &MonsterView, locale: Locale) -> String {
        let who = a_monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} appears."),
            Locale::Uk => format!("{who} з'являється."),
        }
    }

    /// C `use_defensive` (muse.c:944, 956): `hole`, or else a pit.
    pub fn mon_has_dug(mon: &MonsterView, hole: bool, surface: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, hole) {
            (Locale::En, false) => format!("{who} has made a pit in the {surface}."),
            (Locale::En, true) => format!("{who} has made a hole in the {surface}."),
            (Locale::Uk, false) => format!("{who} викопує тут яму."),
            (Locale::Uk, true) => format!("{who} пробиває тут діру."),
        }
    }

    /// C `use_defensive` (muse.c:958).
    pub fn mon_goes_through(mon: &MonsterView, dives: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, dives) {
            (Locale::En, true) => format!("{who} dives through..."),
            (Locale::En, false) => format!("{who} falls through..."),
            (Locale::Uk, true) => format!("{who} пірнає крізь неї..."),
            (Locale::Uk, false) => format!("{who} провалюється..."),
        }
    }

    /// C `use_defensive` (muse.c:962): the rest of `You_hear`.
    pub fn hear_crash_through(you: &str, surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you} something crash through the {surface}."),
            Locale::Uk => format!("{you}, як щось провалюється вниз."),
        }
    }
}

/// "an" for an arrow trap that is not the hero's (`.1`), else
/// `a_your[madeby_u]` (trap.c:3032, 3042).
fn owner_of((madeby_u, arrow): (bool, bool)) -> &'static str {
    match (madeby_u, arrow) {
        (false, true) => "an",
        _ => a_your(madeby_u),
    }
}
