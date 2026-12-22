//! Objects made for a place or a monster (C `mkobj.c`): gold, oil, corpses
//! and statues.

use nethacked_arena::{ActorId, ActorRecord, ItemId, ItemLocation, SavedMonsterTraits};
use nethacked_core::level_depth;
use nethacked_data::corpses::{CorpseTimeoutRecipe as Recipe, CorpseTimerOperation as Op};
use nethacked_data::monsters::CorpseTimeoutPolicy;
use nethacked_data::{ItemKindId as K, MonsterDef, MonsterSpeciesId as M, ObjIdx};
use nethacked_types::{Coord, ItemClass};

use super::species::{Mndx, TAINT_AGE};
use super::MAX_OIL_IN_FLASK;
use crate::events::GameEvent;
use crate::object_timers::{ObjectTimerError, ObjectTimerKind, ObjectTimerTarget};
use crate::priest::forget_temple_times;
use crate::world::SimulationWorld;

/// C `mkcorpstat`'s `corpstatflags`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CorpstatFlags {
    /// `CORPSTAT_INIT`: the object is initialized (a statue may hold a book).
    pub init: bool,
    /// `CORPSTAT_SPE_VAL`: the gender (1 female, 2 male, 3 neuter) and, with
    /// 4 added, a historic statue.
    pub spe: i8,
}

impl CorpstatFlags {
    /// C `CORPSTAT_FEMALE` (hack.h:1198), a value of `spe`.
    pub const FEMALE: i8 = 1;
    /// C `CORPSTAT_MALE` (hack.h:1199), a value of `spe`.
    pub const MALE: i8 = 2;
    /// C `CORPSTAT_HISTORIC` (hack.h:1191): a historic statue, added to `spe`.
    pub const HISTORIC: i8 = 4;
}

impl SimulationWorld {
    /// C `mkgold(amount, x, y)`: gold on the floor, more of it if some lies
    /// there; an `amount` of 0 is drawn for the level.
    // C: mkobj.c mkgold
    pub fn mkgold(&mut self, amount: u32, at: Coord) -> ItemId {
        // C: invent.c g_at
        let pile = self.arena.items_at_floor(at);
        let gold = pile
            .into_iter()
            .find(|id| self.arena.items[*id].class == ItemClass::Coin);
        let amount = if amount == 0 {
            let depth = level_depth(self.current_branch, self.depth);
            let mul = self.rnd(30 / (12 - depth).max(2) as u32);
            let difficulty = self.level_difficulty(self.current_branch, self.depth);
            1 + self.rnd(difficulty as u32 + 2) * mul
        } else {
            amount
        };
        let id = match gold {
            Some(id) => {
                self.arena.items[id].quantity += amount;
                id
            }
            None => {
                let id = self.mksobj_at(K::GOLD_PIECE, at, true, false);
                self.arena.items[id].quantity = amount;
                id
            }
        };
        self.set_own_weight(id);
        id
    }

    /// C `fixup_oil(potion, source)`: a potion that just became oil, or
    /// stopped being it, gets the age its kind uses (`source` is what it was
    /// made from).
    // C: mkobj.c fixup_oil
    pub fn fixup_oil(&mut self, potion: ItemId, source: Option<ItemId>) {
        let oil = source.filter(|&s| self.otyp(s) == Some(K::POT_OIL));
        let source_age = oil.map(|s| self.arena.items[s].obj.age);
        let moves = self.scheduler.turn as i64;
        let is_oil = self.otyp(potion) == Some(K::POT_OIL);
        let obj = &mut self.arena.items[potion].obj;
        match source_age {
            _ if is_oil => obj.age = source_age.unwrap_or(MAX_OIL_IN_FLASK),
            Some(age) => {
                if obj.age == age {
                    obj.age = moves;
                }
                // made from partly used oil, the potion is diluted
                if age < MAX_OIL_IN_FLASK {
                    obj.odiluted = true;
                }
            }
            None => {}
        }
    }

    /// C `special_corpse(num)`: it never rots, or it revives.
    // C: mkobj.c special_corpse
    fn special_corpse(&self, m: Option<Mndx>) -> bool {
        m.map(|m| &self.ruleset.monsters[m]).is_some_and(|d| {
            d.glyph == 'T' || d.corpse_timeout_policy != CorpseTimeoutPolicy::Ordinary
        })
    }

    /// C `mkcorpstat(objtype, mtmp, ptr, x, y, corpstatflags)`: a corpse or a
    /// statue of species `ptr` (an index into the ruleset's monsters) or of
    /// the monster `mtmp`, whose traits it keeps. `at` `None` is C's <0,0>, a
    /// random square; only level making asks for it, and nobody hears it.
    // C: mkobj.c mkcorpstat, save_mtraits
    pub fn mkcorpstat(
        &mut self,
        objtype: K,
        mtmp: Option<&ActorRecord>,
        ptr: Option<usize>,
        at: Option<Coord>,
        flags: CorpstatFlags,
    ) -> ItemId {
        let id = match at {
            Some(at) => self.mksobj_at(objtype, at, flags.init, false),
            None => {
                let id = self.mksobj(objtype, flags.init, false);
                self.rloco(id, &mut Vec::new());
                id
            }
        };
        // the gender and the historic statue replace what mksobj drew
        self.arena.items[id].enchantment = flags.spe;
        // via envrmt rather than flags
        self.arena.items[id].corpse_no_revive = self.attack.mkcorpstat_norevive;
        let mut ptr = ptr;
        if let Some(mtmp) = mtmp {
            let rules = std::sync::Arc::clone(&self.ruleset);
            if let Some(def) = rules.monster_for_actor(mtmp) {
                let mut traits = SavedMonsterTraits::from_actor(mtmp, def.level);
                forget_temple_times(&mut traits.actor); // mkobj.c:2160
                self.arena.items[id].saved_monster_traits = Some(Box::new(traits));
                let same = |d: &nethacked_data::MonsterDef| std::ptr::eq(d, def);
                ptr = ptr.or_else(|| rules.monsters.iter().position(same));
            }
            // a cancelled troll's corpse does not revive
            let rider = ptr.is_some_and(|m| {
                rules.monsters[m].corpse_timeout_policy == CorpseTimeoutPolicy::Rider
            });
            if mtmp.is_cancelled && !rider {
                self.arena.items[id].corpse_no_revive = true;
            }
        }
        if ptr.is_some() {
            self.override_corpsenm(id, ptr);
        }
        id
    }

    /// C `make_corpse(mtmp, CORPSTAT_NONE)`: what the dead monster `mon`
    /// leaves where it stood, in C's order: a dragon's scales, a unicorn's
    /// horn or a long worm's tooth beside its corpse; a zombie's, mummy's or
    /// vampire's old corpse of its living kind; a golem's remains; a
    /// pudding's glob, which runs into the globs around it; else its corpse.
    /// `None` for a species that leaves nothing.
    // C: mon.c make_corpse
    pub fn make_corpse(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> Option<ItemId> {
        self.make_corpse_as(mon, false, events)
    }

    /// [`Self::make_corpse`] with C's `CORPSTAT_BURIED`: a plain corpse goes
    /// under the ground.
    // not modelled: bypass_obj of context.bypasses (M7)
    // C: mon.c make_corpse
    pub(crate) fn make_corpse_as(
        &mut self,
        mon: ActorId,
        burythem: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<ItemId> {
        let mtmp = self.arena.actors.get(mon)?.clone();
        let rules = std::sync::Arc::clone(&self.ruleset);
        let def = rules.monster_for_actor(&mtmp)?;
        let mndx = rules.monsters.iter().position(|d| std::ptr::eq(d, def))?;
        let pm = def.id;
        if pm.is_some_and(is_pudding_species) {
            self.arena.actors[mon].mon.mgivenname = None; // free_mgivenname
            return self.pudding_glob(pm?, mtmp.coord, events);
        }
        let (obj, christen) = match self.golem_remains(&mtmp, def, mndx) {
            Some(remains) => {
                // don't christen obj (free_mgivenname), but a statue
                let christen = pm == Some(M::STONE_GOLEM);
                if !christen {
                    self.arena.actors[mon].mon.mgivenname = None;
                }
                (remains, christen)
            }
            None => {
                self.corpse_extras(mon, &mtmp, pm, events);
                let obj = self.kill_corpse(&mtmp, def);
                if burythem && self.undead_to_corpse(mndx) == mndx {
                    let obj = obj?;
                    let (_, dealloc) = self.bury_an_obj(obj, events);
                    return (!dealloc).then_some(obj);
                }
                (obj, true)
            }
        };
        // All special cases should precede the G_NOCORPSE check
        let obj = obj?;
        if let Some(name) = mtmp.mon.mgivenname.as_deref().filter(|_| christen) {
            self.oname(obj, name);
        }
        // an unseen monster's corpse stays unseen. What mksobj made is unseen
        // already; the gold may have joined a pile that the hero knows
        if self.blind() && !self.sensemon(&mtmp) {
            self.clear_dknown(obj);
        }
        self.stackobj(obj, events); // 'obj' remains valid if stacking happens
        Some(obj)
    }

    /// A pudding's glob, which runs into the globs next to it: expired
    /// puddings congeal into a large blob. Like dragons, relies on the
    /// order remaining consistent.
    // C: mon.c make_corpse
    fn pudding_glob(&mut self, pm: M, at: Coord, events: &mut Vec<GameEvent>) -> Option<ItemId> {
        let nth = M::BLACK_PUDDING.0 - pm.0;
        let kind = ObjIdx(K::GLOB_OF_BLACK_PUDDING.obj_index().0 - nth).kind()?;
        let mut obj = Some(self.mksobj_at(kind, at, true, false));
        while let Some(glob) = obj {
            let Some(otmp) = self.obj_nexto(glob) else {
                break;
            };
            self.pudding_merge_message(glob, otmp, events);
            obj = self.obj_meld(glob, otmp, events);
        }
        obj // newsym
    }

    /// The corpse of `make_corpse`'s default and undead cases, through
    /// `mkcorpstat`.
    // C: mon.c make_corpse
    fn kill_corpse(&mut self, mtmp: &ActorRecord, def: &MonsterDef) -> Option<ItemId> {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let mndx = rules.monsters.iter().position(|d| std::ptr::eq(d, def))?;
        // a zombie, mummy or vampire leaves its living kind's corpse
        let ptr = self.undead_to_corpse(mndx);
        let undead = ptr != mndx;
        if !undead && self.mv_no_corpse(mndx) {
            return None;
        }
        let spe = corpse_gender(mtmp, def);
        let keep = undead || nethacked_data::corpses::keep_monster_traits(mtmp, def);
        let flags = CorpstatFlags { init: true, spe };
        let id = self.mkcorpstat(
            K::CORPSE,
            keep.then_some(mtmp),
            Some(ptr),
            Some(mtmp.coord),
            flags,
        );
        if undead {
            // this is an *OLD* corpse
            let item = &mut self.arena.items[id];
            item.obj.age -= TAINT_AGE + 1;
            item.corpse_age += TAINT_AGE as u32 + 1;
        }
        Some(id)
    }

    /// The quest artifact a dead nemesis drops. C's nemesis carries it from
    /// its level (M7), so it takes no draw here.
    pub(crate) fn drop_nemesis_artifact(&mut self, art: K, at: Coord) -> Option<ItemId> {
        let record = self.ruleset.create_item_record_by_id(
            art,
            ItemLocation::Floor(at),
            nethacked_types::Buc::Blessed,
        )?;
        if let Some(artifact) = &record.artifact_id {
            self.arena.artifact_history.insert(artifact.clone());
        }
        let id = self.arena.spawn_item(record);
        self.unknow_object(id);
        Some(id)
    }

    /// A kill that a wand made, after the zap: C's `xkilled`, without its
    /// line, which the zap gave. The monster is the one of the same birth.
    // C: zap.c bhitm (killed)
    pub(crate) fn leave_kill_drop(
        &mut self,
        drop: crate::actions::wand::ports::KillDrop,
        events: &mut Vec<crate::events::GameEvent>,
    ) {
        let birth = drop.defender.mon.birth;
        let mon = self
            .fmon()
            .into_iter()
            .find(|id| self.arena.actors[*id].mon.birth == birth);
        if let Some(mon) = mon {
            self.xkilled(mon, crate::mdeath::XKILL_NOMSG, events);
        }
    }

    /// The species its caller wants instead of the drawn one; a corpse that
    /// is or was special, or that is to rise as a zombie, gets a new timer.
    // C: mkobj.c mkcorpstat
    fn override_corpsenm(&mut self, id: ItemId, ptr: Option<Mndx>) {
        let old = self.corpsenm(id);
        self.put_corpsenm(id, ptr);
        self.set_own_weight(id);
        let special = self.attack.zombify || self.special_corpse(old) || self.special_corpse(ptr);
        if let (Some(K::CORPSE), Some(m), true) = (self.otyp(id), ptr, special) {
            self.cancel_object_timers(ObjectTimerTarget::Active(id));
            let place = self.birthplace();
            self.start_corpse_timeout(id, m, place);
        }
    }

    /// C `mk_named_object(objtype, ptr, x, y, nm)`: a named corpse, or a named
    /// statue, which holds no book.
    // C: mkobj.c mk_named_object
    pub fn mk_named_object(
        &mut self,
        objtype: K,
        ptr: Option<usize>,
        at: Option<Coord>,
        name: Option<&str>,
    ) -> ItemId {
        let flags = CorpstatFlags {
            init: objtype != K::STATUE,
            spe: 0,
        };
        let id = self.mkcorpstat(objtype, None, ptr, at, flags);
        if let Some(name) = name {
            self.oname(id, name);
        }
        id
    }

    /// Installs a corpse's sampled timers in order: each start, and each
    /// cancellation. A corpse in an ice box keeps none.
    pub(crate) fn install_corpse_timers(
        &mut self,
        id: ItemId,
        operations: Vec<Op>,
    ) -> Result<(), ObjectTimerError> {
        let target = ObjectTimerTarget::Active(id);
        for operation in operations {
            match operation {
                Op::Cancel => {
                    self.cancel_object_timers(target);
                }
                Op::Start(recipe) => {
                    let (sampled_at, delay, kind) = match recipe {
                        Recipe::Rot { sampled_at, delay } => {
                            (sampled_at, delay, ObjectTimerKind::RotCorpse)
                        }
                        Recipe::Revive { sampled_at, delay } => {
                            (sampled_at, delay, ObjectTimerKind::ReviveMonster)
                        }
                        Recipe::UnsupportedRider => continue,
                    };
                    self.start_object_timer_at(target, kind, sampled_at.checked_add_signed(delay))?;
                }
            }
        }
        if nethacked_arena::frozen_in_ice_box(&self.arena.items[id], |parent| {
            self.arena.items.get(parent)
        }) {
            self.cancel_object_timers(target);
        }
        Ok(())
    }
}

/// C `make_corpse`'s `CORPSTAT_FEMALE` for `mtmp->female`, else
/// `CORPSTAT_MALE` unless the species is neuter. A record of unknown sex (an
/// old save) stays unknown.
// C: mon.c make_corpse
pub(super) fn corpse_gender(mtmp: &ActorRecord, def: &MonsterDef) -> i8 {
    match mtmp.sex {
        Some(nethacked_arena::ActorSex::Female) => CorpstatFlags::FEMALE,
        Some(nethacked_arena::ActorSex::Male) if !nethacked_data::mondata::is_neuter(def) => {
            CorpstatFlags::MALE
        }
        _ => 0,
    }
}

/// C `PM_GRAY_OOZE`, `PM_BROWN_PUDDING`, `PM_GREEN_SLIME`, `PM_BLACK_PUDDING`:
/// the cases of `make_corpse` that leave a glob.
// C: mon.c make_corpse
fn is_pudding_species(pm: M) -> bool {
    matches!(
        pm,
        M::GRAY_OOZE | M::BROWN_PUDDING | M::GREEN_SLIME | M::BLACK_PUDDING
    )
}
