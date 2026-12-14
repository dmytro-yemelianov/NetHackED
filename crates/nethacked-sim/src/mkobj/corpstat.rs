//! Objects made for a place or a monster (C `mkobj.c`): gold, oil, corpses
//! and statues.

use nethacked_arena::{ActorId, ActorRecord, ItemId, ItemLocation, SavedMonsterTraits};
use nethacked_core::level_depth;
use nethacked_data::corpses::{CorpseTimeoutRecipe as Recipe, CorpseTimerOperation as Op};
use nethacked_data::mondata;
use nethacked_data::monsters::CorpseTimeoutPolicy;
use nethacked_data::{AttackType, DamageType, ItemKindId as K, MonsterDef, MonsterSpeciesId as M};
use nethacked_types::{Coord, ItemClass};

use super::species::{Mndx, TAINT_AGE};
use super::MAX_OIL_IN_FLASK;
use crate::object_timers::{ObjectTimerError, ObjectTimerKind, ObjectTimerTarget};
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
    /// the monster `mtmp`, whose traits it keeps. Not modelled: `rloco`, the
    /// random spot of `at` `None`, which leaves it at `Limbo` (M6), and
    /// `mkcorpstat_norevive` and `zombify`, which a death sets (M5).
    // C: mkobj.c mkcorpstat
    pub fn mkcorpstat(
        &mut self,
        objtype: K,
        mtmp: Option<&ActorRecord>,
        ptr: Option<usize>,
        at: Option<Coord>,
        flags: CorpstatFlags,
    ) -> ItemId {
        let id = self.mksobj(objtype, flags.init, false);
        if let Some(at) = at {
            self.place_object(id, at);
        }
        // the gender and the historic statue replace what mksobj drew
        self.arena.items[id].enchantment = flags.spe;
        let mut ptr = ptr;
        if let Some(mtmp) = mtmp {
            let rules = std::sync::Arc::clone(&self.ruleset);
            if let Some(def) = rules.monster_for_actor(mtmp) {
                let traits = SavedMonsterTraits::from_actor(mtmp, def.level);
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
    /// leaves where it stood: its corpse, a zombie's or mummy's old one of its
    /// living kind, or a gold golem's gold. `None` for a species that leaves
    /// nothing. Not modelled: the special drops of dragons, unicorns, the other
    /// golems, the puddings and the long worm, `oname` of a given name,
    /// `bypass_obj`, burying, and `stackobj` (M5b, M6).
    // C: mon.c make_corpse
    pub fn make_corpse(&mut self, mon: ActorId) -> Option<ItemId> {
        let mtmp = self.arena.actors.get(mon)?.clone();
        let rules = std::sync::Arc::clone(&self.ruleset);
        let def = rules.monster_for_actor(&mtmp)?;
        let id = if def.id == Some(M::GOLD_GOLEM) {
            // good luck gives more coins
            let amount = 200 - self.rnl(101);
            self.mkgold(amount, mtmp.coord)
        } else {
            self.kill_corpse(&mtmp, def)?
        };
        // an unseen monster's corpse stays unseen. What mksobj made is unseen
        // already; the gold may have joined a pile that the hero knows
        if self.blind() && !self.sensemon(&mtmp) {
            self.clear_dknown(id);
        }
        Some(id)
    }

    /// Create a corpse from an actor record (for wand kills where the monster
    /// is already gone from the arena).
    pub fn make_corpse_from_record(&mut self, mtmp: &ActorRecord) -> Option<ItemId> {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let def = rules.monster_for_actor(mtmp);
        let def = def?;
        // Check corpse_chance (C's corpse_chance logic)
        // C: G_NOCORPSE gen flag checked first
        let rules = std::sync::Arc::clone(&self.ruleset);
        let mndx = rules.monsters.iter().position(|d| std::ptr::eq(d, def));
        if mndx.is_some_and(|m| self.no_corpse(m)) {
            return None;
        }
        let mcloned = mtmp.mon.mcloned;
        let big = mondata::bigmonst(def) || def.id == Some(M::LIZARD);
        let corpse_chance = if def.id == Some(M::VLAD_THE_IMPALER) || def.glyph == 'L' {
            false
        } else if let Some(boom) = def.attacks.iter().find(|a| a.at == AttackType::Boom) {
            let (n, d) = match (boom.n, boom.d) {
                (0, 0) => (0, 0),
                (0, d) => (def.level + 1, u32::from(d)),
                (n, d) => (u32::from(n), u32::from(d)),
            };
            if d > 0 {
                let _tmp = self.d(n, d);
            }
            false
        } else if (big && !mcloned)
            || mondata::is_golem(def)
            || mondata::is_mplayer(def)
            || mondata::is_rider(def)
            || mtmp.mon.isshk
        {
            true
        } else {
            let rare = u32::from(def.frequency < 2);
            let tmp = 2 + rare + u32::from(mondata::verysmall(def));
            self.rn2(tmp) == 0
        };
        if !corpse_chance {
            return None;
        }
        let id = if def.id == Some(M::GOLD_GOLEM) {
            // good luck gives more coins
            let amount = 200 - self.rnl(101);
            self.mkgold(amount, mtmp.coord)
        } else {
            self.kill_corpse(mtmp, def)?
        };
        // an unseen monster's corpse stays unseen. What mksobj made is unseen
        // already; the gold may have joined a pile that the hero knows
        if self.blind() && !self.sensemon(mtmp) {
            self.clear_dknown(id);
        }
        Some(id)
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
        if !undead && self.no_corpse(mndx) {
            return None;
        }
        // C: `mtmp->female`, else male unless the species is neuter. A record
        // of unknown sex (an old save) stays unknown.
        let spe = match mtmp.sex {
            Some(nethacked_arena::ActorSex::Female) => 1,
            Some(nethacked_arena::ActorSex::Male) if !def.has_flag("neuter") => 2,
            _ => 0,
        };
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
        _events: &mut Vec<crate::events::GameEvent>,
    ) {
        // The monster is already gone from the arena (killed by the wand),
        // so create the corpse directly from the stored defender record.
        self.make_corpse_from_record(&drop.defender);
    }

    /// The species its caller wants instead of the drawn one; a corpse that
    /// is or was special gets a new timer.
    // C: mkobj.c mkcorpstat
    fn override_corpsenm(&mut self, id: ItemId, ptr: Option<Mndx>) {
        let old = self.corpsenm(id);
        self.put_corpsenm(id, ptr);
        self.set_own_weight(id);
        let special = self.special_corpse(old) || self.special_corpse(ptr);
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
            self.arena.items[id].obj.oname = Some(name.to_owned());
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
