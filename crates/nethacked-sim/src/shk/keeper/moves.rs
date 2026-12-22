//! The shopkeeper's moves (card S1, C shk.c): `shk_move`, `after_shk_move`, `block_door`
//! and `block_entry`.

use nethacked_arena::ActorId;
use nethacked_data::ItemKindId as K;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DoorState, Tile};

use super::Pronoun;
use crate::events::GameEvent;
use crate::monmove::online2;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

/// Where `shk_move` sends the keeper: `appr`, the goal, `uondoor` and `avoid` of C.
struct Goal {
    appr: i32,
    gg: Coord,
    uondoor: bool,
    avoid: bool,
}

/// C `shk.x, shk.y` and its kin as a square.
fn sq(c: nethacked_arena::MCoord) -> Coord {
    Coord::new_unchecked(c.x.max(0) as usize, c.y.max(0) as usize)
}

impl SimulationWorld {
    /// C `shk_move(shkp)`: the shopkeeper's move: he fixes his shop, deals with the hero
    /// next to him, then goes to his post, after the hero or out of her way. 1 he moved, 0
    /// he did not, -1 `m_move` moves him (he follows her), -2 he died.
    // C: shk.c shk_move
    pub fn shk_move(&mut self, shkp: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        let om = self.arena.actors[shkp].coord;
        if self.inhishop(shkp) {
            self.shk_fixes_damage(shkp, events); // remove_damage(shkp, FALSE)
        }
        let hero = self.hero_coord();
        let udist = dist2(om, hero);
        let grid_bug = self.mdat(shkp).and_then(|d| d.id) == Some(M::GRID_BUG);
        if udist < 3 && (!grid_bug || om.x == hero.x || om.y == hero.y) {
            if let Some(ret) = self.shk_next_to_hero(shkp, udist, events) {
                return ret;
            }
        }
        let goal = match self.shk_goal(shkp, om, udist) {
            Ok(goal) => goal,
            Err(ret) => return ret,
        };
        let in_his_shop = self.inhishop(shkp);
        let Goal {
            appr,
            gg,
            uondoor,
            avoid,
        } = goal;
        let z = self.move_special(shkp, in_his_shop, appr, uondoor, avoid, om, gg, events);
        if z > 0 {
            self.after_shk_move(shkp, events);
        }
        z
    }

    /// C `shk_move` with the hero next to the keeper: an angry one attacks; one who
    /// follows her asks to be paid. `Some` ends the move.
    // not modelled: SetVoice (M8); mbodypart(shkp, HAND) is `mon_hand` (M7)
    // C: shk.c shk_move
    fn shk_next_to_hero(
        &mut self,
        shkp: ActorId,
        udist: i64,
        events: &mut Vec<GameEvent>,
    ) -> Option<i32> {
        let angry = !self.arena.actors[shkp].is_peaceful;
        if angry || (self.conflict() && !self.resist_conflict(shkp)) {
            if self.displaced() {
                let line = Messages::shk_displaced_image(&self.shkname(shkp), self.locale);
                say(events, &line);
            }
            self.mattacku(shkp, events);
            return Some(0);
        }
        let e = self.eshk(shkp)?;
        if !e.following {
            return None;
        }
        let (plname, loc, speaks) = (
            self.plname(),
            self.locale,
            !self.deaf() && !self.muteshk(shkp),
        );
        // C strncmp(eshkp->customer, svp.plname, PL_NSIZ)
        if e.customer != plname {
            if speaks {
                let (hello, customer) = (self.shk_hello(Some(shkp)), e.customer.clone());
                say(
                    events,
                    &Messages::shk_looking_for(hello, &plname, &customer, true, loc),
                );
            }
            self.arena.actors[shkp].mon.eshk.as_deref_mut()?.following = false;
            return Some(0);
        }
        let moves = self.scheduler.turn as i64;
        if moves > self.move_ctx.followmsg + 4 {
            let line = if speaks {
                Messages::shk_forgot_to_pay(self.shk_hello(Some(shkp)), &plname, true, loc)
            } else {
                let (shk, his) = (self.shknam_cap(shkp), self.noit_pronoun(shkp, Pronoun::His));
                Messages::shk_holds_out_hand(&shk, his, self.mon_hand(shkp), loc)
            };
            say(events, &line);
            self.move_ctx.followmsg = moves;
            if self.rn2(9) == 0 {
                say(
                    events,
                    &Messages::shk_dislikes_nonpayers(&self.shknam_cap(shkp), loc),
                );
                self.rile_shk(shkp);
            }
        }
        (udist < 2).then_some(0)
    }

    /// C `shk_move`'s goal: the hero to follow or to watch, else his post, from which
    /// he stands aside for a customer at the door. `Err` ends the move.
    // not modelled: holetime(), a hero digging through the shop's floor (M6)
    // C: shk.c shk_move
    fn shk_goal(&mut self, shkp: ActorId, om: Coord, udist: i64) -> Result<Goal, i32> {
        let e = self.eshk(shkp).ok_or(0)?;
        let (post, shd, following) = (sq(e.shk), sq(e.shd), e.following);
        let owes = e.robbed != 0 || e.billct() != 0 || e.debit != 0;
        let billct = e.billct();
        let hero = self.hero_coord();
        let mut goal = Goal {
            appr: 1,
            gg: post,
            uondoor: false,
            avoid: false,
        };
        let satdoor = post == om;
        let z: i64 = -1; // holetime()
        if following || (z >= 0 && z * z <= udist) {
            if udist > 4 && following && billct == 0 {
                return Err(-1); // leave it to m_move
            }
            goal.gg = hero;
        } else if !self.arena.actors[shkp].is_peaceful {
            // Move towards the hero if the shopkeeper can see them.
            if self.arena.actors[shkp].mon.mcansee && self.m_canseeu(shkp) {
                goal.gg = hero;
            }
        } else if !self.invis() && self.hero.mount.is_none() {
            let (pick, mattock) = (K::PICK_AXE, K::DWARVISH_MATTOCK);
            goal.uondoor = hero == shd;
            let badinv = if goal.uondoor {
                let carries = self.carrying(pick).is_some() || self.carrying(mattock).is_some();
                let floor = self.sobj_at(pick, hero) || self.sobj_at(mattock, hero);
                let badinv = carries || (self.fast() && floor);
                if satdoor && badinv {
                    return Err(0);
                }
                goal.avoid = !badinv;
                badinv
            } else {
                goal.avoid = self.hero_rooms.ushops[0] != 0 && dist2(post, hero) > 8;
                false
            };
            if (!owes || goal.avoid) && dist2(om, post) < 3 {
                if !badinv && !online2(om, hero) {
                    return Err(0);
                }
                if satdoor {
                    (goal.appr, goal.gg) = (0, Coord::new_unchecked(0, 0));
                }
            }
        }
        Ok(goal)
    }

    /// C `after_shk_move(shkp)`: a keeper back in his shop, whose bill the hero left
    /// behind when she entered it while he was away (`bill_left`, C's `bill_p` of -1000),
    /// takes his bill up again, and her occupancy is computed again.
    // C: shk.c after_shk_move
    pub fn after_shk_move(&mut self, shkp: ActorId, events: &mut Vec<GameEvent>) {
        if !self.eshk(shkp).is_some_and(|e| e.bill_left) || !self.inhishop(shkp) {
            return;
        }
        // reset bill_p, need to re-calc player's occupancy too
        if let Some(e) = self.arena.actors[shkp].mon.eshk.as_deref_mut() {
            e.bill_left = false;
        }
        // only re-check occupancy if game hasn't just ended
        if self.game_end().is_none() {
            let u = self.hero_coord();
            events.extend(self.check_special_room(false, u, u));
        }
    }

    /// C `IS_SHOP(roomno)` of `block_door` and `block_entry` (shk.c:5796, 5837): C gives
    /// it the room's number with its offset, as `in_rooms` returns it, so it asks the
    /// room `roomno` of `svr.rooms`.
    fn is_shop_number(&self, roomno: u8) -> bool {
        self.svr_room(usize::from(roomno))
            .is_some_and(|r| r.rtype >= SHOPBASE)
    }

    /// C `block_door(x, y)`: the keeper at his post blocks a diagonal step out of his
    /// shop's door at `at` while the hero owes him.
    // C: shk.c block_door
    pub fn block_door(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let roomno = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
        if !self.is_shop_number(roomno) || !matches!(self.level.get_tile(at), Tile::Door { .. }) {
            return false;
        }
        if roomno != self.hero_rooms.ushops[0] {
            return false;
        }
        let Some(shkp) = self.shop_keeper(roomno).filter(|&s| self.inhishop(s)) else {
            return false;
        };
        let Some(e) = self.eshk(shkp) else {
            return false;
        };
        let at_post = self.arena.actors[shkp].coord == sq(e.shk);
        // Actually, the shk should be made to block _any_ door, including a door the
        // player digs, if the shk is within a 'jumping' distance.
        if at_post
            && sq(e.shd) == at
            && !self.mon_helpless(shkp)
            && (e.debit != 0 || e.billct() != 0 || e.robbed != 0)
        {
            let line = Messages::shk_blocks_way(&self.shknam_cap(shkp), self.invis(), self.locale);
            say(events, &line);
            return true;
        }
        false
    }

    /// C `block_entry(x, y)`: the keeper at his post blocks the hero, on his broken door,
    /// from stepping diagonally to `at` beside him, while she is invisible, rides or
    /// carries a digging tool.
    // C: shk.c block_entry
    pub fn block_entry(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let hero = self.hero_coord();
        if !matches!(
            self.level.get_tile(hero),
            Tile::Door {
                state: DoorState::Broken,
                ..
            }
        ) {
            return false;
        }
        let roomno = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
        if !self.is_shop_number(roomno) {
            return false;
        }
        let Some(shkp) = self.shop_keeper(roomno).filter(|&s| self.inhishop(s)) else {
            return false;
        };
        let Some(e) = self.eshk(shkp) else {
            return false;
        };
        if sq(e.shd) != hero {
            return false;
        }
        let s = sq(e.shk);
        let beside = at.x + 1 == s.x || at.x == s.x + 1 || at.y + 1 == s.y || at.y == s.y + 1;
        let barred = self.invis()
            || self.carrying(K::PICK_AXE).is_some()
            || self.carrying(K::DWARVISH_MATTOCK).is_some()
            || self.hero.mount.is_some();
        if self.arena.actors[shkp].coord == s && !self.mon_helpless(shkp) && beside && barred {
            let line = Messages::shk_blocks_way(&self.shknam_cap(shkp), self.invis(), self.locale);
            say(events, &line);
            return true;
        }
        false
    }
}
