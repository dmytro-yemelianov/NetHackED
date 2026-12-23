//! The object probabilities (C `o_init.c`): the class totals and the gem
//! probabilities that follow the level the hero is on.

use nethacked_data::{ItemKindId as K, ObjIdx};
use nethacked_types::{BranchId, ItemClass};

use crate::dungeon::d_level;
use crate::obj_classes::weight;
use crate::world::SimulationWorld;

/// The levels C's ledger counts before Gehennom, and before every dungeon
/// after it, at least (dungeon.lua: the Dungeons of Doom have 25 levels or
/// more, Gehennom 20 or more).
const DOOM_LEVELS: usize = 25;
const DOOM_AND_GEHENNOM_LEVELS: usize = 45;

/// C `ledger_no(dlev)` before the dungeon is made: the level's number among all levels. Past
/// level 26, where the numbers differ, every gem has its chance.
// C: dungeon.c ledger_no
pub(crate) fn ledger_no((branch, depth): (BranchId, usize)) -> usize {
    let start = match branch {
        BranchId::DungeonsOfDoom | BranchId::RogueLevel => 0,
        BranchId::Gehennom | BranchId::WizardsTower => DOOM_LEVELS,
        _ => DOOM_AND_GEHENNOM_LEVELS,
    };
    start + depth
}

impl SimulationWorld {
    /// C `oinit` (o_init.c:395): level-dependent initialization, run on every
    /// level arrival.
    // C: o_init.c oinit
    pub(crate) fn oinit(&mut self) {
        self.setgemprobs(Some((self.current_branch, self.depth)));
    }

    /// C `setgemprobs(dlev)` (o_init.c:54): the valuable gems are found from
    /// deeper levels on, the others share their chances (`None` is C's null
    /// level, depth 0). A gem the ruleset leaves out or gives no weight has
    /// none.
    // C: o_init.c setgemprobs
    pub fn setgemprobs(&mut self, level: Option<(BranchId, usize)>) {
        let lev = level.map_or(0, |at| {
            let ledger = self.ledger_no(d_level(at));
            // `maxledgerno` is the made dungeon's
            let most = self.made_dungeon().map(|d| i32::from(d.maxledgerno()));
            ledger.min(most.unwrap_or(ledger))
        });
        let bases = K::DILITHIUM_CRYSTAL.obj_index().0; // bases[GEM_CLASS]
        let last = K::JADE.obj_index().0; // LAST_REAL_GEM
        let first = bases + 9u16.saturating_sub(lev as u16 / 3);
        for j in bases..=last {
            let prob = if j < first || !self.ruleset_makes(ObjIdx(j)) {
                0
            } else {
                (171 + j - first) / (last + 1 - first)
            };
            self.set_oc_prob_at(ObjIdx(j), prob as i16);
        }
        self.total_class_probs(ItemClass::Gem);
    }

    /// Whether the ruleset has the C type and gives it any weight.
    fn ruleset_makes(&self, idx: ObjIdx) -> bool {
        idx.kind()
            .and_then(|kind| self.ruleset.item_by_id(kind))
            .is_some_and(|def| weight(def) > 0)
    }

    /// C `init_oclass_probs` (o_init.c:242): each class's total probability.
    /// C's `impossible` case, a class whose total is 0, is a pack that turned
    /// the class off: it stays off, and `mkobj` decides.
    // C: o_init.c init_oclass_probs
    pub fn init_oclass_probs(&mut self) {
        let mut done = Vec::new();
        for idx in self.objects.indices() {
            let class = self.objects.row(idx).class;
            if !done.contains(&class) {
                done.push(class);
                self.total_class_probs(class);
            }
        }
    }

    /// The sum of `oc_prob` over the class, rocks and stones included.
    fn total_class_probs(&mut self, class: ItemClass) {
        let rows = self.objects.indices().map(|idx| self.objects.row(idx));
        let total = rows
            .filter(|r| r.class == class)
            .map(|r| i32::from(r.prob))
            .sum();
        self.set_oclass_prob_total(class, total);
    }
}
