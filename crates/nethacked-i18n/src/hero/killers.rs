//! Killer names that carry a name inside: an object (C `killer_xname`), a
//! monster's poison (C `mpoisons_subj`). `end.rs` holds the fixed ones.
use crate::{t_item, t_monster};
use nethacked_types::Locale;

/// C `mpoisons_subj` (mhitu.c) with the Ukrainian word of each.
const POISON_SUBJECTS: &[(&str, &str)] = &[
    ("attack", "атака"),
    ("weapon", "зброя"),
    ("contact", "дотик"),
    ("gaze", "погляд"),
    ("bite", "укус"),
    ("sting", "жало"),
];

/// The name without its article, as the object table has it.
pub(super) fn bare(name: &str) -> &str {
    ["a ", "an ", "the ", "A ", "An ", "The "]
        .iter()
        .find_map(|a| name.strip_prefix(a))
        .unwrap_or(name)
}

/// An object name as `killer_xname` gives it ("a cockatrice corpse").
pub(super) fn object_uk(name: &str) -> String {
    t_item(bare(name), Locale::Uk)
}

/// What the hero was doing, as a word: the verb of C `do_wear.c` (`Snprintf(kbuf,
/// "%s while wielding %s")`) or its resistance timing out.
fn doing_uk(head: &str) -> String {
    if head == "resistance timing out" {
        return "закінчення опірності".into();
    }
    let (verb, what) = head.split_once(' ').unwrap_or((head, ""));
    let verb = match verb {
        "removing" => "зняття",
        "losing" => "втрата",
        other => other,
    };
    format!("{verb}: {}", object_uk(what))
}

/// C `kickstr`'s "kicking <what>": terrain, or an object, which a hero without
/// boots kicks "barefoot".
fn kicking_uk(what: &str) -> String {
    if let Some(corpse) = what.strip_suffix(" barefoot") {
        return format!("копняк босоніж: {}", object_uk(corpse));
    }
    let known = match what {
        "nothing" => "порожнеча",
        "a door" => "двері",
        "a tree" => "дерево",
        "a wall" => "стіна",
        "a rock" => "скеля",
        "a throne" => "трон",
        "a fountain" => "фонтан",
        "a headstone" => "надгробок",
        "a sink" => "раковина",
        "an altar" => "вівтар",
        "a drawbridge" => "звідний міст",
        "the stairs" => "сходи",
        "a ladder" => "драбина",
        "an iron bar" => "залізні ґрати",
        "something weird" => "щось дивне",
        _ => return format!("копняк: {}", object_uk(what)),
    };
    format!("копняк: {known}")
}

/// What turned her to stone at the table: C eat.c `cprefx`'s "tasting <who> meat",
/// apply.c `use_tinning_kit`'s "trying to tin <corpse> without gloves".
fn meat_uk(name: &str) -> Option<String> {
    let tasted = (name.strip_prefix("tasting ")).and_then(|n| n.strip_suffix(" meat"));
    if let Some(mon) = tasted {
        let mon = t_monster(&mon.to_lowercase(), Locale::Uk);
        return Some(format!("проба м'яса: {mon}"));
    }
    let tinned = name.strip_prefix("trying to tin ")?;
    let corpse = tinned.strip_suffix(" without gloves")?;
    Some(format!(
        "консервування без рукавичок: {}",
        object_uk(corpse)
    ))
}

/// What it was fatal to touch or hold, in Ukrainian.
fn holding_uk(name: &str) -> Option<String> {
    // C dothrow.c:146, wield.c:150, invent.c:4357
    for (verb, uk) in [
        ("throwing ", "кидання"),
        ("wielding ", "тримання"),
        ("touching ", "дотик"),
    ] {
        let inner = name
            .strip_prefix(verb)
            .and_then(|n| n.strip_suffix(" bare-handed"));
        if let Some(inner) = inner {
            return Some(format!("{uk} голими руками: {}", object_uk(inner)));
        }
    }
    // C artifact.c touch_artifact, retouch_object
    for (verb, uk) in [("touching ", "дотик"), ("handling ", "тримання")] {
        if let Some(inner) = name.strip_prefix(verb) {
            return Some(format!("{uk}: {}", object_uk(inner)));
        }
    }
    None
}

/// A killer name of the forms the sim builds around a name, in Ukrainian;
/// `None` for any other. No commas: the end line makes them semicolons.
pub(super) fn composite_uk(name: &str) -> Option<String> {
    // C end.c done_in_by: an invisible, distorted or named monster
    let built = crate::monster_lines::riding_killer_uk(name)
        .or_else(|| crate::monster_lines::named_killer_uk(name))
        .or_else(|| crate::monster_lines::dig_killer_uk(name))
        .or_else(|| crate::monster_lines::whip_killer_uk(name))
        .or_else(|| super::polyself::unhealthy_form_uk(name))
        .or_else(|| name.strip_prefix("kicking ").map(kicking_uk))
        .or_else(|| holding_uk(name))
        .or_else(|| meat_uk(name));
    if built.is_some() {
        return built;
    }
    // C eat.c:670 eat_brains: a Rider's brain
    if let Some(rider) = name.strip_prefix("unwisely ate the brain of ") {
        let rider = t_monster(&rider.to_lowercase(), Locale::Uk);
        return Some(format!("необачно з'їдений мозок: {rider}"));
    }
    // C trap.c:5744 help_monster_out
    let helped =
        (name.strip_prefix("trying to help ")).and_then(|n| n.strip_suffix(" out of a pit"));
    if let Some(mon) = helped {
        let mon = t_monster(&bare(mon).to_lowercase(), Locale::Uk);
        return Some(format!("спроба витягти з ями: {mon}"));
    }
    // C explode.c mon_explodes: a shapeshifter that had another shape
    let morphed = (name.strip_prefix("explosion of ")).and_then(|n| n.split_once(" morphed into "));
    if let Some((mon, shape)) = morphed {
        let uk = |m: &str| t_monster(&bare(m).to_lowercase(), Locale::Uk);
        return Some(format!("вибух: {} у подобі: {}", uk(mon), uk(shape)));
    }
    // C trap.c:6365 chest_trap: a box
    if let Some(boxed) = name.strip_prefix("an exploding ") {
        return Some(format!("вибух: {}", object_uk(boxed)));
    }
    // C timeout.c:1258
    if let Some(corpse) = name.strip_prefix("tripping over ") {
        return Some(format!("спіткнення об {}", object_uk(corpse)));
    }
    // C do_wear.c:635
    if let Some((head, held)) = name.split_once(" while wielding ") {
        let held = object_uk(held);
        return Some(format!("{}; під час тримання: {held}", doing_uk(head)));
    }
    // C `poisoned`'s reason: "The soldier ant's sting"
    let (owner, subj) = name.split_once("'s ")?;
    let (_, subj_uk) = POISON_SUBJECTS.iter().find(|(en, _)| *en == subj)?;
    let owner = t_monster(&bare(owner).to_lowercase(), Locale::Uk);
    Some(format!("{owner} ({subj_uk})"))
}
