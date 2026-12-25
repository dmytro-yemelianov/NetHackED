//! A trapped box: found, taken apart, or gone off (trap.c), card T4.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::RoleId;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{ChestLine, Gait, GasLook, LuckyTrap, Messages, UntrapLine};
use nethacked_types::{Coord, DamageType, MAXULEV};

use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::helpless::MultiReason;
use crate::monmove::gait::gait;
use crate::monmove::lined::M_SEEN_ELEC;
use crate::progress::{A_CON, A_STR};
use crate::question::untrap::UntrapStage;
use crate::trap::parts::Part;
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// C `CLR_MAX` (color.h) and `SIZE(blindgas)` (trap.c).
const CLR_MAX: u32 = 16;
const BLINDGAS: u32 = 6;

/// The shop that an exploding box stands in.
struct ShopAt {
    shkp: ActorId,
    /// The hero is in it.
    insider: bool,
}

impl SimulationWorld {
    /// `untrap`'s `confused`.
    pub(super) fn untrap_confused(&self) -> bool {
        self.confusion() || self.hallucination()
    }

    /// Whether her fingers slip: `disarm_box`, and `untrap` at a door.
    /// `ch` is her chance; the roll is made unless she is sure to fail.
    // C: trap.c disarm_box, untrap
    pub(super) fn untrap_slips(&mut self, force: bool, ch: i32) -> bool {
        if force {
            return false;
        }
        let sides = 75 + self.hero_level_difficulty() / 2;
        self.untrap_confused() || self.fumbling() || self.rnd(sides as u32) as i32 > ch
    }

    /// C `disarm_box(box, force, confused)`.
    // C: trap.c disarm_box
    pub(crate) fn disarm_box(&mut self, b: ItemId, force: bool, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if !self.arena.items[b].trapped {
            let name = self.xname_observe(b);
            say(events, &Messages::box_was_not_trapped(&name, loc));
            self.arena.items[b].trap_known = true; // known not trapped
            return;
        }
        let mut ch = self.acurr(Attr::Dex) + self.hero_level() as i32;
        if self.role_is(RoleId::Rogue) {
            ch *= 2;
        }
        if self.untrap_slips(force, ch) {
            self.chest_trap(b, Part::Finger, true, events);
            if self.ending.game.is_some() {
                return;
            }
        } else {
            say(events, Messages::untrap_line(UntrapLine::DisarmIt, loc));
            let item = &mut self.arena.items[b];
            (item.trapped, item.trap_known) = (false, true);
            crate::end::more_experienced(&mut self.progress, 8, 0);
            self.newexplevel(events);
        }
        self.exercise(Attr::Dex, true, events);
    }

    /// C `untrap_box(box, force, confused)`: she looks for a trap on the box,
    /// and may take it apart ([`Self::disarm_box`]).
    // C: trap.c untrap_box
    pub(crate) fn untrap_box(&mut self, b: ItemId, force: bool, events: &mut Vec<GameEvent>) {
        let (loc, confused) = (self.locale, self.untrap_confused());
        let item = &self.arena.items[b];
        let (trapped, tknown, dknown) = (item.trapped, item.trap_known, item.obj.dknown);
        if tknown && !trapped {
            let name = self.the_xname_observe(b);
            return say(events, &Messages::know_box_not_trapped(&name, loc));
        }
        let level = self.hero_level();
        let finds = (trapped && (force || (!confused && self.rn2(MAXULEV + 1 - level) < 10)))
            || tknown
            || (!force && confused && self.rn2(3) == 0);
        let name = self.the_xname_observe(b);
        if !finds {
            say(events, &Messages::no_traps_on_box(&name, loc));
            return;
        }
        say(events, &Messages::trap_on_box(&name, tknown && dknown, loc));
        self.arena.items[b].trap_known = true;
        self.observe_object(b);
        if !confused {
            self.exercise(Attr::Wis, true, events);
        }
        let prompt = Messages::disarm_it_question(loc).to_string();
        self.ask_untrap(prompt, UntrapStage::DisarmBox { b }, force);
    }

    /// C `chest_trap(obj, bodypart, disarm)`: the trap of a box that the hero
    /// does something to. True if the box is destroyed. She may be dead
    /// after it, which the caller asks.
    // not modelled: bot, the status line in the middle of a move (M8)
    // C: trap.c chest_trap
    pub(crate) fn chest_trap(
        &mut self,
        obj: ItemId,
        bodypart: Part,
        disarm: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let loc = self.locale;
        let at = self.get_obj_location(obj).unwrap_or(self.hero_coord());
        // for xname(); will be set to true below; the trap is one-shot
        let item = &mut self.arena.items[obj];
        (item.trap_known, item.trapped) = (false, false);
        say(
            events,
            match disarm {
                true => Messages::untrap_line(UntrapLine::SetItOff, loc),
                false => Messages::chest_line(ChestLine::TriggerATrap, loc),
            },
        );
        let luck = self.luck();
        if luck > -13 && self.rn2((13 + luck) as u32) > 7 {
            // trap went off, but good luck prevents damage
            let what = match self.rn2(13) {
                11.. => LuckyTrap::Dud,
                9..=10 => LuckyTrap::Grounded,
                7..=8 => LuckyTrap::FizzlesOut,
                4..=6 => LuckyTrap::NeedleMisses,
                _ => LuckyTrap::GasBlowsAway,
            };
            say(events, Messages::but_luckily(what, loc));
        } else if self.chest_trap_harms(obj, at, bodypart, events) {
            return true;
        }
        if let Some(item) = self.arena.items.get_mut(obj) {
            item.trap_known = true; // hero knows chest is no longer trapped
        }
        false
    }

    /// `chest_trap` when luck does not save her: the trap by a roll. True if
    /// the box is destroyed.
    // C: trap.c chest_trap
    fn chest_trap_harms(
        &mut self,
        obj: ItemId,
        at: Coord,
        bodypart: Part,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let luck = self.luck();
        let roll = match self.rn2(20) {
            0 => self.rn2(26),
            _ if luck >= 13 => 0,
            _ => self.rn2((13 - luck) as u32),
        };
        match roll {
            21.. => return self.chest_explodes(obj, at, events),
            17..=20 => self.chest_poison_gas(obj, at, events),
            13..=16 => self.chest_needle(bodypart, events),
            9..=12 => self.dofiretrap(Some(obj), events),
            6..=8 => self.chest_shocks(events),
            3..=5 => self.chest_freezes(events),
            _ => self.chest_colored_gas(obj, events),
        }
        false
    }

    /// `chest_trap`, 17 to 20: noxious gas.
    // C: trap.c chest_trap
    fn chest_poison_gas(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let name = self.the_xname_observe(obj);
        say(events, &Messages::noxious_gas_from(&name, loc));
        if self.rn2(3) == 0 {
            self.create_gas_cloud(at, 1, 8, events);
        } else {
            let told = Messages::missile_was_poisoned("gas cloud", loc);
            let killer = (A_STR, "cloud of poison gas");
            if self.poisoned(("gas cloud", &told), killer, (15, false), events) {
                return;
            }
        }
        self.exercise(Attr::Con, false, events);
    }

    /// `chest_trap`, 13 to 16: a poisoned needle.
    // C: trap.c chest_trap
    fn chest_needle(&mut self, bodypart: Part, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let part = self.body_part(self.player_id, bodypart);
        say(events, &Messages::needle_pricks(part, loc));
        let told = Messages::missile_was_poisoned("needle", loc);
        let killer = (A_CON, "poisoned needle");
        if !self.poisoned(("needle", &told), killer, (10, false), events) {
            self.exercise(Attr::Con, false, events);
        }
    }

    /// `chest_trap`, 6 to 8: electricity.
    // not modelled: shieldeff (M8)
    // C: trap.c chest_trap
    fn chest_shocks(&mut self, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let orig_dmg = self.d(4, 4) as i32;
        say(events, Messages::chest_line(ChestLine::Jolted, loc));
        let resists = self.shock_resistance();
        if resists {
            say(events, Messages::chest_line(ChestLine::NotAffected, loc));
            self.monstseesu(M_SEEN_ELEC);
        } else {
            self.monstunseesu(M_SEEN_ELEC);
        }
        self.destroy_items(self.player_id, DamageType::Elec, orig_dmg, events);
        if !resists {
            self.losehp(orig_dmg, Killer::an("electric shock"), events);
        }
    }

    /// `chest_trap`, 3 to 5: paralysis.
    // C: trap.c chest_trap
    fn chest_freezes(&mut self, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if self.free_action() {
            say(events, Messages::momentarily_stiffen(loc));
            return;
        }
        say(events, Messages::chest_line(ChestLine::FrozenInPlace, loc));
        let turns = self.d(5, 6);
        self.nomul_wake(turns, true);
        self.moveloop.multi_reason = Some(MultiReason::FrozenByATrap);
        self.exercise(Attr::Dex, false, events);
    }

    /// `chest_trap`, 0 to 2: a coloured gas, which stuns.
    // C: trap.c chest_trap
    fn chest_colored_gas(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let blind = self.blind();
        let look = match blind {
            true => GasLook::Felt(self.rn2(BLINDGAS)),
            false => self.rndcolor(),
        };
        let name = self.the_xname_observe(obj);
        say(events, &Messages::gas_billows_from(look, &name, loc));
        let t = &self.hero.afflictions.transient;
        let (stunned, hallucinating) = (t.stunned, t.hallucinating);
        let already = self.stunned(); // the form's, too
        if !already && self.hallucination() {
            say(events, Messages::chest_line(ChestLine::Groovy, loc));
        } else if !already {
            let gait = self.youmonst_data().map_or(Gait::Walks, gait);
            let verb = Messages::stagger(gait, "stagger", loc);
            let dizzy = (!self.halluc_resistance()).then_some(blind);
            say(events, &Messages::stagger_from_gas(&verb, dizzy, loc));
        }
        let stun = self.rn1(7, 16) as u32;
        self.make_stunned(stunned + stun, false, events);
        let halluc = self.rn1(5, 16) as u32;
        self.make_hallucinated(hallucinating + halluc, false, events);
    }

    /// C `rndcolor()`: a colour's name; `NO_COLOR` is "colorless".
    // not modelled: hcolor of a hallucinating hero, by the display's own
    // generator (M8)
    // C: trap.c rndcolor
    fn rndcolor(&mut self) -> GasLook {
        GasLook::Color(self.rn2(CLR_MAX))
    }

    /// The shop of the box at `at`, if its keeper is there.
    // C: trap.c chest_trap
    fn chest_shop(&mut self, at: Coord) -> Option<ShopAt> {
        if !self.costly_spot(at) {
            return None;
        }
        let room = self.in_rooms(at, SHOPBASE).first().copied()?;
        let shkp = self.shop_keeper(room)?;
        let ushop = self.hero_rooms.ushops[0];
        let insider = ushop != 0 && self.inside_shop(self.hero_coord()) != 0 && room == ushop;
        Some(ShopAt { shkp, insider })
    }

    /// `chest_trap`, 21 to 25: the box at `at` explodes, with all that lies
    /// there. True if the box is destroyed: one she carries is not.
    // C: trap.c chest_trap
    fn chest_explodes(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let shop = self.chest_shop(at);
        let line = self.tobjnam_observe(obj, Some(Messages::box_explodes(self.locale)));
        say(events, &format!("{line}!"));
        // killer_xname leaves out the player's names; it has its own article:
        // "an exploding a chest"
        let killer = format!("an exploding {}", self.killer_xname_observe(obj));
        let killer = Killer::by(killer.replacen(" a ", " ", 1));
        let bill = (shop.as_ref()).map(|s| self.arena.actors[s.shkp].is_peaceful);
        let mut loss = 0;
        if let Some(peaceful) = bill {
            loss += self.stolen_value(obj, at, peaceful, true, events);
        }
        self.delete_contents(obj);
        // unpunish() in advance if either ball or chain is going to be destroyed
        if self.bc_lies_at(at) {
            self.unpunish(events);
        }
        // destroy everything at the spot (the Amulet, the invocation tools,
        // and Rider corpses will remain intact)
        let chestgone = self.arena.items[obj].location == ItemLocation::Floor(at);
        for otmp in self.arena.items_at_floor(at) {
            if let Some(peaceful) = bill {
                loss += self.stolen_value(otmp, at, peaceful, true, events);
            }
            self.delobj(otmp, events);
        }
        self.wake_nearby(false, events);
        let dmg = self.d(6, 6) as i32;
        let dmg = maybe_half_phys(dmg, self.half_physical_damage());
        if self.losehp(dmg, killer, events) {
            return chestgone;
        }
        self.exercise(Attr::Str, false, events);
        if let Some(shop) = shop.filter(|_| loss != 0) {
            let unit = self.currency(loss);
            if shop.insider {
                let line = Messages::owe_for_destroyed(loss, &unit, self.locale);
                say(events, &line);
            } else {
                let line = Messages::caused_damage_worth(loss, &unit, self.locale);
                say(events, &line);
                self.make_angry_shk(shop.shkp, at, events);
            }
        }
        chestgone
    }
}
