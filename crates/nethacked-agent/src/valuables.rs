//! The valuables an escape or an ascension counts: C `end.c get_valuables`,
//! `sort_valuables` and `really_done`'s points and list.

use std::collections::BTreeMap;

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_sim::{EndHow, GameEnd, SimulationWorld};
use nethacked_types::ItemClass;

/// C `struct valuable_data`: the kind first seen in a slot, and the count.
#[derive(Clone, Copy)]
struct Valuable {
    typ: K,
    count: i64,
}

/// C `gv.valuables`: the gems (every glass in one slot after the real
/// gems), then the amulets, each by slot in `objects[]` order.
#[derive(Default)]
struct Valuables {
    gems: BTreeMap<K, Valuable>,
    amulets: BTreeMap<K, Valuable>,
}

/// C `LAST_REAL_GEM + 1`: the one slot of every glass gem.
const GLASS_SLOT: K = K(K::JADE.0 + 1);

/// C `objects[]`'s kind of a carried item; `None` for a pack's own kind.
fn kind_of(w: &SimulationWorld, item: &ItemRecord) -> Option<K> {
    let def = match &item.definition {
        Some(identity) => w.ruleset.item_for_definition(identity),
        None => w.ruleset.item(&item.name),
    };
    def?.id
}

/// C `objects[typ].oc_cost`.
fn cost(w: &SimulationWorld, typ: K) -> i64 {
    w.ruleset.item_by_id(typ).map_or(0, |d| i64::from(d.cost))
}

impl Valuables {
    // C: end.c get_valuables
    fn collect(w: &SimulationWorld, list: &[ItemId], out: &mut Self) {
        for id in list {
            let Some(obj) = w.arena.items.get(*id) else {
                continue;
            };
            let contents = w.arena.items_in_container(*id);
            if !contents.is_empty() {
                Self::collect(w, &contents, out);
                continue;
            }
            if obj.artifact_id.is_some() {
                continue;
            }
            let Some(typ) = kind_of(w, obj) else {
                continue;
            };
            let (slots, slot) = match obj.class {
                ItemClass::Amulet if (K::AMULET_OF_ESP..=K::AMULET_OF_YENDOR).contains(&typ) => {
                    (&mut out.amulets, typ)
                }
                ItemClass::Gem
                    if (K::DILITHIUM_CRYSTAL..=K::WORTHLESS_VIOLET_GLASS).contains(&typ) =>
                {
                    (&mut out.gems, typ.min(GLASS_SLOT))
                }
                _ => continue,
            };
            let quan = i64::from(obj.quantity);
            slots
                .entry(slot)
                .and_modify(|v| v.count = v.count.saturating_add(quan))
                .or_insert(Valuable { typ, count: quan });
        }
    }

    fn of(w: &SimulationWorld) -> Self {
        let mut out = Self::default();
        Self::collect(w, &w.invent(), &mut out);
        out
    }

    /// C `sort_valuables` on each list: most first, ties in slot order.
    fn sorted(&self) -> Vec<Valuable> {
        let mut out = Vec::new();
        for list in [&self.gems, &self.amulets] {
            let mut v: Vec<Valuable> = list.values().copied().collect();
            v.sort_by_key(|x| std::cmp::Reverse(x.count));
            out.extend(v);
        }
        out
    }
}

fn counts(how: EndHow) -> bool {
    matches!(how, EndHow::Escaped | EndHow::Ascended)
}

/// C `really_done`'s points: the sim's `u.urexp`, then after an escape or
/// an ascension each carried valuable's count times its cost, and the points
/// of the artifacts.
pub(crate) fn final_points(w: &SimulationWorld, end: &GameEnd) -> i64 {
    if !counts(end.how) {
        return end.score;
    }
    let add = |sum: i64, v: Valuable| sum.saturating_add(v.count.saturating_mul(cost(w, v.typ)));
    let score = Valuables::of(w).sorted().into_iter().fold(end.score, add);
    let pack = w.invent();
    score.saturating_add(w.artifact_points(&pack))
}

/// C `objnam.c GemStone`: a gem C names with " stone" after it. C tests
/// `oc_material == GEMSTONE`; in `objects.h` that is exactly the 22 real gems,
/// dilithium crystal through jade, so the range stands for the material.
fn gem_stone(typ: K) -> bool {
    const BARE: [K; 7] = [
        K::DILITHIUM_CRYSTAL,
        K::RUBY,
        K::DIAMOND,
        K::SAPPHIRE,
        K::BLACK_OPAL,
        K::EMERALD,
        K::OPAL,
    ];
    typ == K::FLINT || ((K::DILITHIUM_CRYSTAL..=K::JADE).contains(&typ) && !BARE.contains(&typ))
}

// C: end.c really_done (the list of valuables after an escape or an
// ascension)
pub(crate) fn valuables_lines(w: &SimulationWorld, end: &GameEnd) -> Vec<String> {
    if !counts(end.how) {
        return Vec::new();
    }
    let loc = w.locale;
    let line = |v: Valuable| {
        let def = w.ruleset.item_by_id(v.typ);
        let is_gem = def.is_some_and(|d| d.class == ItemClass::Gem);
        if is_gem && v.typ > K::JADE {
            return Messages::glass_pieces(v.count, loc);
        }
        let name = def.map_or("", |d| d.name.as_str());
        let worth = v.count.saturating_mul(cost(w, v.typ));
        let stone = is_gem && gem_stone(v.typ);
        Messages::valuable_worth(v.count, name, stone, worth, loc)
    };
    Valuables::of(w).sorted().into_iter().map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // C: end.c really_done and artifact_score: 5/2 of an artifact's price,
    // also in a bag, for one who got out
    #[test]
    fn an_artifact_carried_out_is_worth_points() {
        use nethacked_arena::ItemLocation;
        let mut w = SimulationWorld::new_with_seed(1);
        for id in w.invent() {
            w.arena.items.remove(id);
        }
        let place = ItemLocation::CarriedBy(w.player_id);
        let mut bell = nethacked_data::create_item_record(
            K::BELL_OF_OPENING,
            place,
            nethacked_types::Buc::Uncursed,
        );
        bell.obj.dknown = true;
        w.arena.spawn_item(bell);
        let end = |how| GameEnd {
            how,
            killer: nethacked_sim::Killer::by("test"),
            turn: 1,
            depth: 1,
            deepest: 1,
            maxlvl: 1,
            score: 100,
            done_money: 0,
        };
        let price = cost(&w, K::BELL_OF_OPENING);
        assert_eq!(price, 5000);
        assert_eq!(final_points(&w, &end(EndHow::Escaped)), 100 + 12500);
        assert_eq!(final_points(&w, &end(EndHow::Died)), 100);
    }

    // C objnam.c GemStone: flint and the GEMSTONE gems other than the seven
    // with bare names; glass and gray stones are neither.
    #[test]
    fn gem_stone_follows_c() {
        assert!(gem_stone(K::JACINTH));
        assert!(gem_stone(K::JADE));
        assert!(gem_stone(K::FLINT));
        for bare in [K::DILITHIUM_CRYSTAL, K::RUBY, K::DIAMOND, K::OPAL] {
            assert!(!gem_stone(bare));
        }
        assert!(!gem_stone(K(K::JADE.0 + 1)));
        assert!(!gem_stone(K::LUCKSTONE));
    }
}
