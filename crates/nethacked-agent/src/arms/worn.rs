//! The see-worn commands: `)` `[` `=` `"` `(` `*` (C `invent.c doprwep`,
//! `doprarm`, `doprring`, `dopramulet`, `doprtool`, `doprinuse`). One
//! object is told as `prinv`'s line; several are `display_inventory`'s
//! in-use menu, shown as a page. Not modelled: the `m` prefix and the item
//! actions a pick in that menu offers (`itemactions`), `uskin` (M7) and lit
//! lamps (M8).

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::WornMask;
use nethacked_i18n::{InUse, Messages};
use nethacked_sim::SimulationWorld;
use nethacked_types::ItemClass;

use super::Arm;
use crate::command::{Command, Plan, Prompt, PromptKind, Reply};
use crate::getobj::{carried_ids, Answers};
use crate::naming::{doname, xprname};
use crate::session::AgentSession;

/// The slots C rates as in use, least to most (C `inuse_classify`), each
/// with its heading class: 2 armor, 3 weapons, 4 accessories. The rings are a right-handed
/// hero's: the off hand's first.
const RATINGS: [(WornMask, u8); 14] = [
    (WornMask::W_ARMU, 2),
    (WornMask::W_ARMF, 2),
    (WornMask::W_ARMG, 2),
    (WornMask::W_ARMH, 2),
    (WornMask::W_ARMS, 2),
    (WornMask::W_ARMC, 2),
    (WornMask::W_ARM, 2),
    (WornMask::W_QUIVER, 3),
    (WornMask::W_SWAPWEP, 3),
    (WornMask::W_WEP, 3),
    (WornMask::W_TOOL, 4),
    (WornMask::W_RINGL, 4),
    (WornMask::W_RINGR, 4),
    (WornMask::W_AMUL, 4),
];

impl AgentSession {
    /// The arm of a see-worn command.
    pub(super) fn see_worn(&self, cmd: Command, answers: &mut Answers) -> Arm {
        let w = self.world();
        let loc = w.locale;
        let slot = |m| w.worn().slot(m);
        let (ids, label, none): (Vec<ItemId>, _, &str) = match cmd {
            Command::SeeWeapon => return Ok(Plan::Tell(doprwep(w))),
            // C: invent.c doprarm (uarm, uarmc, uarms, uarmh, uarmg, uarmf, uarmu)
            Command::SeeArmor => {
                use ArmorSlot::*;
                let order = [Suit, Cloak, Shield, Helmet, Gloves, Boots, Shirt];
                let ids = order.into_iter().filter_map(|s| w.worn_in(s)).collect();
                (ids, None, Messages::not_wearing_any_armor(loc))
            }
            // C: invent.c doprring (uright, then uleft)
            Command::SeeRings => {
                let ids: Vec<_> = [WornMask::W_RINGR, WornMask::W_RINGL]
                    .into_iter()
                    .filter_map(slot)
                    .collect();
                let label = if ids.len() == 1 {
                    InUse::Ring
                } else {
                    InUse::Rings
                };
                (ids, Some(label), Messages::not_wearing_any_rings(loc))
            }
            // C: invent.c dopramulet
            Command::SeeAmulet => {
                let ids = slot(WornMask::W_AMUL).into_iter().collect();
                (
                    ids,
                    Some(InUse::Amulet),
                    Messages::not_wearing_an_amulet(loc),
                )
            }
            // C: invent.c doprtool, tool_being_used
            Command::SeeTools => {
                let ids = carried_ids(w).into_iter().filter(|id| tool_in_use(w, *id));
                (ids.collect(), None, Messages::not_using_any_tools(loc))
            }
            _ => return doprinuse(w, cmd, answers),
        };
        match ids.as_slice() {
            [] => Ok(Plan::Tell(vec![none.into()])),
            // C display_pickinv: one object of interest is a message line
            [id] => Ok(Plan::Tell(vec![xprname(w, *id, true)])),
            _ => in_use_page(w, cmd, &ids, label, false, answers),
        }
    }
}

/// C `doprwep`: "You are empty handed." with nothing wielded, else
/// `prinv(uwep)` and, while two-weaponing, `prinv(uswapwep)`.
// C: invent.c doprwep
fn doprwep(w: &SimulationWorld) -> Vec<String> {
    let Some(uwep) = w.uwep() else {
        let gloves = w.worn_in(ArmorSlot::Gloves).is_some();
        // not modelled: nohands forms, "not wielding anything" (M7)
        return vec![Messages::unwielded(false, gloves, w.locale).into()];
    };
    let mut lines = vec![xprname(w, uwep, true)];
    if let Some(swap) = w.uswapwep().filter(|_| w.worn().twoweap()) {
        lines.push(xprname(w, swap, true));
    }
    lines
}

/// C `tool_being_used`: the blindfold slot, a wielded tool, or a tied leash.
fn tool_in_use(w: &SimulationWorld, id: ItemId) -> bool {
    let tool = w
        .arena
        .items
        .get(id)
        .is_some_and(|i| i.class == ItemClass::Tool);
    w.owornmask(id).intersects(WornMask::W_TOOL)
        || (tool && w.uwep() == Some(id))
        || w.leash_in_use(id)
}

/// C `is_inuse`: worn, wielded, readied or a tool in use.
fn in_use(w: &SimulationWorld, id: ItemId) -> bool {
    let mask = WornMask(WornMask::W_ARMOR.0 | WornMask::W_ACCESSORY.0 | WornMask::W_WEAPONS.0);
    w.owornmask(id).intersects(mask) || tool_in_use(w, id)
}

/// C `inuse_classify`: the rating (bigger first) and heading class.
fn classify(w: &SimulationWorld, id: ItemId) -> (usize, u8) {
    let mask = match w.owornmask(id) {
        // the left hand is her main one
        WornMask::W_RINGL if w.lefty() => WornMask::W_RINGR,
        WornMask::W_RINGR if w.lefty() => WornMask::W_RINGL,
        mask => mask,
    };
    let found = RATINGS.iter().position(|(m, _)| mask.intersects(*m));
    found.map_or((0, 1), |i| (i + 1, RATINGS[i].1))
}

/// C `display_pickinv` in in-use order: "Inventory in use", then each
/// heading class's heading (`label` in place of "Accessories") and its
/// objects, the most important first; "bare hands (no weapon)" in the
/// weapon slot when `hands`.
// C: invent.c dispinv_with_action, display_pickinv
fn in_use_page(
    w: &SimulationWorld,
    cmd: Command,
    ids: &[ItemId],
    label: Option<InUse>,
    hands: bool,
    answers: &mut Answers,
) -> Arm {
    if answers.take().is_some() {
        return Ok(Plan::Show(Vec::new()));
    }
    let loc = w.locale;
    let gloves = w.worn_in(ArmorSlot::Gloves).is_some();
    let mut rows: Vec<(usize, u8, String)> = ids
        .iter()
        .map(|id| {
            let (rating, class) = classify(w, *id);
            let letter = crate::naming::letter(w, *id);
            (rating, class, format!("{letter} - {}", doname(w, *id)))
        })
        .collect();
    if hands {
        let row = format!("- - {}", Messages::no_weapon_hands(gloves, loc));
        rows.push((10, 3, row));
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    let mut lines = vec![Messages::in_use_heading(InUse::Top, loc).to_string()];
    let mut class = 0;
    for (_, c, row) in rows {
        if c != class {
            let heading = match c {
                1 => InUse::Miscellaneous,
                2 => InUse::Armor,
                3 => InUse::Weapons,
                _ => label.unwrap_or(InUse::Accessories),
            };
            lines.push(Messages::in_use_heading(heading, loc).into());
            class = c;
        }
        lines.push(row);
    }
    Err(Reply::Ask(Prompt {
        id: format!("display_inventory:{}", cmd_name(cmd)),
        text: String::new(),
        kind: PromptKind::Page { lines },
    }))
}

// C: invent.c doprinuse
fn doprinuse(w: &SimulationWorld, cmd: Command, answers: &mut Answers) -> Arm {
    let ids: Vec<_> = carried_ids(w)
        .into_iter()
        .filter(|id| in_use(w, *id))
        .collect();
    if ids.is_empty() {
        let none = Messages::not_wearing_or_wielding(w.locale);
        return Ok(Plan::Tell(vec![none.into()]));
    }
    let hands = w.uwep().is_none();
    in_use_page(w, cmd, &ids, None, hands, answers)
}

/// C's command name of a see-worn command.
fn cmd_name(cmd: Command) -> &'static str {
    match cmd {
        Command::SeeWeapon => "seeweapon",
        Command::SeeArmor => "seearmor",
        Command::SeeRings => "seerings",
        Command::SeeAmulet => "seeamulet",
        Command::SeeTools => "seetools",
        _ => "seeall",
    }
}
