//! What digging in a town costs the hero (card S2): shk.c `shopdig`, dig.c `watch_dig`.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{is_silent, is_watch, nolimbs};
use nethacked_data::MonsterSound as Ms;
use nethacked_i18n::{Gait, Messages};
use nethacked_types::{Coord, Tile};

use crate::engulf::um_dist;
use crate::events::GameEvent;
use crate::monmove::gait::gait;
use crate::mtravel::RLOC_MSG;
use crate::peace::alignment_type;
use crate::shk::cstr;
use crate::sight::UTrapType;
use crate::throw::closed_door;
use crate::vault::typ::{is_wall, typ_of, DOOR};
use crate::world::{say, SimulationWorld};
use crate::{RoleId, WornMask};

/// C `lang` of `shopdig`: what a shopkeeper can say.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lang {
    CannotSpeak,
    AnimalNoises,
    Speaks,
}

impl SimulationWorld {
    /// C `shopdig(fall)`: the hero digs in a shop; with `fall` the hole is through, and the
    /// keeper takes her pack before she falls.
    // C: shk.c shopdig
    pub fn shopdig(&mut self, fall: bool, events: &mut Vec<GameEvent>) {
        let rmno = cstr(&self.hero_rooms.ushops).first().copied().unwrap_or(0);
        let Some(shkp) = self.shop_keeper(rmno) else {
            return;
        };
        if !self.inhishop(shkp) {
            self.feels_like_a_thief(events);
            return;
        }
        let lang = self.shk_lang(shkp);
        if !fall {
            if lang == Lang::Speaks && !self.deaf() && !self.muteshk(shkp) {
                // not modelled: SetVoice (M8)
                let pit = self.plight.utraptype == UTrapType::Pit;
                let female = self.flags_female();
                say(
                    events,
                    &Messages::shk_mind_the_floor(pit, female, self.locale),
                );
            }
            self.feels_like_a_thief(events);
            return;
        }
        let far = um_dist(self.hero_coord(), self.arena.actors[shkp].coord, 5);
        let owes = |e: &nethacked_arena::Eshk| e.billct() > 0 || e.debit != 0;
        if !far && !self.mon_helpless(shkp) && self.eshk(shkp).is_some_and(owes) {
            self.shk_grabs_backpack(shkp, lang, events);
        }
    }

    fn shk_lang(&self, shkp: ActorId) -> Lang {
        match self.mdat(shkp) {
            _ if self.mon_helpless(shkp) => Lang::CannotSpeak,
            Some(d) if is_silent(d) => Lang::CannotSpeak,
            Some(d) if d.msound.is_animal_noise() => Lang::AnimalNoises,
            Some(d) if d.msound as u8 >= Ms::Humanoid as u8 => Lang::Speaks,
            _ => Lang::CannotSpeak,
        }
    }

    /// A knight who digs in a shop loses alignment.
    // C: shk.c shopdig
    fn feels_like_a_thief(&mut self, events: &mut Vec<GameEvent>) {
        if self.role_is(RoleId::Knight) {
            say(events, Messages::like_a_common_thief(self.locale));
            self.adjalign_now(-alignment_type(self.hero_alignment()).signum());
        }
    }

    /// The hole is through: the keeper comes next to the hero and takes her pack.
    // not modelled: a leash in use, obj->leashmon, which stays hers (M7)
    // C: shk.c shopdig
    fn shk_grabs_backpack(&mut self, shkp: ActorId, lang: Lang, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let knocks = self.mdat(shkp).is_some_and(nolimbs);
        let shk = self.shknam_cap(shkp);
        let mut leaps = None;
        if !self.m_next2u(shkp) {
            self.mnexto(shkp, RLOC_MSG, events);
            // for some reason the shopkeeper can't come next to you
            if !self.m_next2u(shkp) {
                if lang == Lang::Speaks {
                    say(events, &Messages::shk_curses_you(&shk, loc));
                } else if lang == Lang::AnimalNoises {
                    self.growl(shkp, events);
                }
                self.rile_shk(shkp);
                return;
            }
            leaps = Some(self.mdat(shkp).map_or(Gait::Walks, gait));
        }
        let line = Messages::shk_grabs_backpack(&shk, leaps, knocks, loc);
        say(events, &line);
        // C's gold is the head of `invent`; the engine's purse is a count
        if self.player_gold > 0 {
            let gold = self.purse_coins(self.player_gold);
            self.add_to_minv(shkp, gold, events);
        }
        let kept = !(WornMask::W_SWAPWEP.0 | WornMask::W_QUIVER.0);
        for obj in self.invent() {
            if self.worn.owornmask(obj).0 & kept != 0
                || (self.worn.uswapwep == Some(obj) && self.worn.twoweap())
                || self.attack.current_wand == Some(obj)
            {
                continue;
            }
            self.setnotworn_said(obj, events);
            self.freeinv(obj, events);
            self.subfrombill(obj, shkp, events);
            self.add_to_minv(shkp, obj, events); // may free obj
        }
    }

    /// C `watch_dig(mtmp, x, y, zap)`: a watchman who sees the hero damage a door or a wall
    /// of the town at `at`; `None` looks for one. `zap`: with a wand or a spell of digging.
    // not modelled: SetVoice (M8)
    // C: dig.c watch_dig
    pub fn watch_dig(
        &mut self,
        mtmp: Option<ActorId>,
        at: Coord,
        zap: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let tile = self.level.get_tile(at);
        let (typ, _) = typ_of(tile);
        let sdoor = matches!(tile, Tile::SecretDoor { .. });
        let tree = matches!(tile, Tile::Tree { .. });
        let feature = tree || matches!(tile, Tile::Fountain { .. });
        if !self.in_town(at) || !(closed_door(tile) || sdoor || is_wall(typ) || feature) {
            return;
        }
        let watchman = mtmp.or_else(|| self.get_iter_mons(Self::watchman_canseeu));
        if watchman.is_none() {
            return;
        }
        if zap || self.carry.digging.warned {
            say(events, Messages::watch_halt_vandal(self.locale));
            self.angry_guards(self.deaf(), events);
        } else {
            let line = if feature {
                Messages::watch_stop_damaging_feature(tree, self.locale)
            } else {
                Messages::watch_stop_damaging(typ == DOOR, self.locale)
            };
            say(events, line);
            self.carry.digging.warned = true;
        }
        if self.is_digging() {
            self.stop_occupation(events);
        }
    }

    /// C `watchman_canseeu(mtmp)`: a peaceful watchman who sees the hero.
    // C: dig.c watchman_canseeu
    fn watchman_canseeu(&self, mtmp: ActorId) -> bool {
        let m = &self.arena.actors[mtmp];
        self.mdat(mtmp).is_some_and(is_watch)
            && m.mon.mcansee
            && self.m_canseeu(mtmp)
            && m.is_peaceful
    }
}
