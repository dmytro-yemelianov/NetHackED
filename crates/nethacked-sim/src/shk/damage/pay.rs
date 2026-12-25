//! The hero pays for the damage she did to a shop (card S2, C shk.c `pay_for_damage`).

use nethacked_arena::ActorId;
use nethacked_core::Reply;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, COLNO, ROWNO};

use crate::engulf::um_dist;
use crate::events::GameEvent;
use crate::mtravel::{RLOC_MSG, RLOC_NOMSG};
use crate::peace::alignment_type;
use crate::props::effects::dist2;
use crate::question::{PayDamageQuestion, PendingQuestion};
use crate::shk::keeper::Pronoun;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// What the walk of the damage list finds: the shopkeeper who asks, where he appears and
/// what this turn's damage costs.
struct Blame {
    shkp: ActorId,
    appear_here: Coord,
    cost_of_damage: i64,
}

impl SimulationWorld {
    /// This turn's damage and the nearest shopkeeper it concerns (shk.c:5189-5235).
    // C: shk.c pay_for_damage
    fn blame_for_damage(&mut self) -> Option<Blame> {
        let hero = self.hero_coord();
        let mut nearest_shk = (ROWNO * ROWNO + COLNO * COLNO) as i64;
        let mut nearest_damage = nearest_shk;
        let mut found: Option<(ActorId, Coord)> = None;
        let (mut cost_of_damage, mut picks) = (0, 0);
        for dam in self.level.damagelist.clone() {
            if dam.when != self.scheduler.turn as i64 || dam.cost == 0 {
                continue;
            }
            cost_of_damage += dam.cost;
            let damage_distance = dist2(dam.place, hero);
            for rmno in self.in_rooms(dam.place, SHOPBASE) {
                let Some(tmp_shk) = self.shop_keeper(rmno) else {
                    continue;
                };
                if let Some((_, appear_here)) = found.as_mut().filter(|f| f.0 == tmp_shk) {
                    if damage_distance < nearest_damage {
                        nearest_damage = damage_distance;
                        *appear_here = dam.place;
                    }
                    continue;
                }
                if !self.inhishop(tmp_shk) {
                    continue;
                }
                let shk_distance = dist2(self.arena.actors[tmp_shk].coord, hero);
                if shk_distance > nearest_shk {
                    continue;
                }
                if shk_distance == nearest_shk && picks != 0 {
                    picks += 1;
                    if self.rn2(picks) != 0 {
                        continue;
                    }
                } else {
                    picks = 1;
                }
                found = Some((tmp_shk, dam.place));
                nearest_shk = shk_distance;
                nearest_damage = damage_distance;
            }
        }
        let (shkp, appear_here) = found.filter(|_| cost_of_damage != 0)?;
        Some(Blame {
            shkp,
            appear_here,
            cost_of_damage,
        })
    }

    /// C `pay_for_damage(dmgstr, cant_mollify)`: the nearest shopkeeper whose shop the hero
    /// damaged this turn comes to her and asks to be paid, or pursues her. The question ends
    /// the function; `answer_pay_damage` goes on.
    // C: shk.c pay_for_damage
    pub fn pay_for_damage(
        &mut self,
        dmgstr: &str,
        cant_mollify: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let uinshp = self.hero_rooms.ushops[0] != 0;
        let Some(blame) = self.blame_for_damage() else {
            return;
        };
        let (shkp, at) = (blame.shkp, blame.appear_here);
        let animal = self.shk_is_animal(shkp);
        let plname = self.plname();
        let eshk = self.eshk_mut(shkp).expect("a shopkeeper");
        // not the best introduction to the shk...
        eshk.customer = plname;
        let following = eshk.following;
        // if the shk is already on the war path, be sure it's all out
        if self.shk_angry(shkp) || following {
            self.hot_pursuit(shkp, events);
            return;
        }
        // if the shk is not in their shop..
        let shk_at = self.arena.actors[shkp].coord;
        if self.in_rooms(shk_at, SHOPBASE).is_empty() {
            if self.cansee(shk_at) {
                self.getcad(shkp, dmgstr, at, uinshp, animal, true, events);
            }
            return;
        }
        if uinshp {
            if self.shk_leaps_to_hero(shkp, events) {
                self.getcad(shkp, dmgstr, at, uinshp, animal, true, events);
                return;
            }
        } else {
            self.shk_shows_up(shkp, at, animal, events);
        }
        let credit = self.eshk(shkp).map_or(0, |e| e.credit);
        if (um_dist(self.hero_coord(), at, 1) && !uinshp)
            || cant_mollify
            || self.money_cnt() + credit < blame.cost_of_damage
            || self.rn2(50) == 0
        {
            self.getcad(shkp, dmgstr, at, uinshp, animal, false, events);
            return;
        }
        self.ask_pay_damage(shkp, blame.cost_of_damage, animal, events);
    }

    /// C `shkp->data->msound <= MS_ANIMAL`, `MS_SILENT` included.
    fn shk_is_animal(&self, shkp: ActorId) -> bool {
        self.mdat(shkp).is_some_and(|d| d.msound.is_animal_noise())
    }

    /// The hero is in the shop: a shopkeeper two or three squares away leaps to her. Whether
    /// he still is not next to her (C `pursue`).
    // C: shk.c pay_for_damage
    fn shk_leaps_to_hero(&mut self, shkp: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let far = |w: &Self, n| um_dist(w.hero_coord(), w.arena.actors[shkp].coord, n);
        if far(self, 1) && !far(self, 3) {
            let shk = self.shknam_cap(shkp);
            say(events, &Messages::shk_leaps_towards_you(&shk, self.locale));
            self.mnexto(shkp, RLOC_NOMSG, events);
        }
        far(self, 1)
    }

    /// The hero is outside: the shopkeeper shows up at the damage, and yanks whoever stands
    /// there out of his way.
    // not modelled: SetVoice (M8); wait_synch and sleep(1), the pause after his cry: no
    // frontend pauses inside a command (M8)
    // C: shk.c pay_for_damage
    fn shk_shows_up(
        &mut self,
        shkp: ActorId,
        at: Coord,
        animal: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if self.mon_at(at).is_some() {
            if animal {
                self.growl(shkp, events);
            } else if !self.deaf() && !self.muteshk(shkp) {
                if let Some(you) = self.you_hear() {
                    say(events, &Messages::shk_angry_voice(you, self.locale));
                }
                say(events, Messages::shk_out_of_my_way(self.locale));
            }
        }
        self.mnearto(shkp, at, true, RLOC_MSG, events);
    }

    /// C's `y_n("You did %ld %s worth of damage!  Pay?")`.
    // C: shk.c pay_for_damage
    fn ask_pay_damage(
        &mut self,
        shkp: ActorId,
        cost: i64,
        animal: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if self.invis() {
            let shk = self.shkname(shkp);
            say(events, &Messages::shk_sees_invisible(&shk, self.locale));
        }
        let cad = if animal { "" } else { self.cad(true) };
        let unit = self.currency(cost);
        self.pending = Some(PendingQuestion::PayDamage(PayDamageQuestion {
            prompt: Messages::shk_pay_for_damage(cad, cost, &unit, self.locale),
            shkp,
            cost,
            spent: 0,
            zap: None,
        }));
    }

    /// The answer to [`Self::ask_pay_damage`]: `y` pays, any other sends the shopkeeper after
    /// the hero.
    // C: shk.c pay_for_damage
    pub(crate) fn answer_pay_damage(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::PayDamage(q)) = self.pending.take() else {
            return events;
        };
        if matches!(reply, Reply::Text(_) | Reply::Picks(_)) {
            // C yn_function waits for one of its answers
            say(&mut events, &q.prompt);
            self.pending = Some(PendingQuestion::PayDamage(q));
            return events;
        }
        if reply == Reply::Yes {
            self.pays_for_damage(q.shkp, q.cost, &mut events);
        } else {
            self.refuses_to_pay_damage(q.shkp, &mut events);
        }
        if let Some(rest) = q.zap {
            self.zap_after_payment(rest, &mut events);
        }
        self.scheduler.hero_act(q.spent);
        events
    }

    /// The hero pays, and the shopkeeper goes home, calm.
    // C: shk.c pay_for_damage
    fn pays_for_damage(&mut self, shkp: ActorId, cost: i64, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let was_seen = self.canseemon(&self.arena.actors[shkp]);
        let was_outside = !self.inhishop(shkp);
        let from = self.arena.actors[shkp].coord;
        let cost = self.check_credit(cost, shkp, events);
        if cost > 0 {
            self.money2mon(shkp, cost, events);
        }
        say(events, &Messages::shk_mollified(&self.shkname(shkp), loc));
        // move shk back to his home loc
        self.home_shk(shkp, false, events);
        self.pacify_shk(shkp, false);
        // home_shk() suppresses rloc()'s vanish/appear messages
        let m = &self.arena.actors[shkp];
        if m.coord == from {
            return;
        }
        let (is_seen, spotted) = (self.canseemon(m), self.canspotmon(m));
        let shk = self.shknam_cap(shkp);
        if was_outside && spotted {
            let his = self.noit_pronoun(shkp, Pronoun::His);
            say(events, &Messages::shk_returns_to_shop(&shk, his, loc));
        } else if is_seen || was_seen {
            say(events, &Messages::shk_shifts(&shk, was_seen, is_seen, loc));
        }
    }

    /// She will not pay: the shopkeeper pursues her.
    // not modelled: SetVoice (M8)
    // C: shk.c pay_for_damage
    fn refuses_to_pay_damage(&mut self, shkp: ActorId, events: &mut Vec<GameEvent>) {
        if self.shk_is_animal(shkp) {
            self.growl(shkp, events);
        } else if !self.deaf() && !self.muteshk(shkp) {
            say(events, Messages::shk_youll_pay(self.locale));
        } else {
            let his = self.noit_pronoun(shkp, Pronoun::His);
            let (shk, hand) = (self.shknam_cap(shkp), self.mon_hand(shkp));
            let neck = self.body_part(self.player_id, Part::Neck);
            say(
                events,
                &Messages::shk_lunges(&shk, his, hand, neck, self.locale),
            );
        }
        self.hot_pursuit(shkp, events);
        self.adjalign_now(-alignment_type(self.hero_alignment()).signum());
    }
}
