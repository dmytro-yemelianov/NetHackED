//! A monster's gaze at the hero (mhitu.c `gazemu`). H1 ported `mattacku`
//! (`mhitu/mattacku.rs`), H2 `mattackm` (`mhitm/attack.rs`).

use nethacked_arena::ActorId;
use nethacked_data::MonsterSpeciesId as Pm;
use nethacked_i18n::monnam::MonsterView;
use nethacked_i18n::{EngulfLine, Locale, Messages};
use nethacked_types::{Attack, DamageType, BOLT_LIM};

use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::monmove::lined::{cvt_adtyp_to_mseenres, M_SEEN_FIRE};
use crate::polyself::AD_FIRE;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

/// What C `gazemu` keeps of a gaze that did nothing: `react`, an index
/// into `reactions[]`, and `already`, which the monster shows the hero.
struct Reaction {
    cancelled: bool,
    react: Option<usize>,
    already: bool,
}

impl SimulationWorld {
    /// C `gazemu(mon, mattk)`: `mon` gazes at the hero; the `M_ATTK_*`
    /// bits say what happened.
    // AD_SLEE and AD_SLOW are C's `#ifdef PM_BEHOLDER`, which is not defined
    // C: mhitu.c gazemu
    pub fn gazemu(&mut self, mon: ActorId, mattk: &Attack, events: &mut Vec<GameEvent>) -> MAttk {
        let m = &self.arena.actors[mon];
        let mut r = Reaction {
            cancelled: m.is_cancelled,
            react: None,
            already: false,
        };
        let mcanseeu = self.canseemon(m) && self.couldsee(m.coord) && m.mon.mcansee;
        // assumes that hero has to see monster's gaze in order to be
        // affected, rather than monster just having to look at hero
        if self.m_seenres(mon, cvt_adtyp_to_mseenres(mattk.ad)) != 0 {
            return MAttk::MISS;
        }
        let is_medusa = self.mdat(mon).and_then(|d| d.id) == Some(Pm::MEDUSA);
        let reflectable = self.reflecting() && self.couldsee(m.coord) && is_medusa;
        if (self.hallucination() && self.rn2(4) != 0) || (self.unaware() && !reflectable) {
            r.cancelled = true;
        }
        let free = |w: &Self| w.arena.actors[mon].mspec_used == 0;
        match mattk.ad {
            DamageType::Stone => {
                if let Some(ret) = self.gaze_stones(mon, (is_medusa, reflectable), &mut r, events) {
                    return ret;
                }
            }
            DamageType::Confuse if mcanseeu && free(self) && self.rn2(5) != 0 => {
                if r.cancelled {
                    r.react = Some(0); // "confused"
                    r.already = self.arena.actors[mon].mon.mconf;
                } else {
                    self.gaze_confuses(mon, events);
                }
            }
            DamageType::Stun if mcanseeu && free(self) && self.rn2(5) != 0 => {
                if r.cancelled {
                    r.react = Some(1); // "stunned"
                    r.already = self.arena.actors[mon].mon.mstun;
                } else {
                    self.gaze_stuns(mon, events);
                }
            }
            DamageType::Blind => self.gaze_blinds(mon, mattk, &mut r, events),
            DamageType::Fire if mcanseeu && free(self) && self.rn2(5) != 0 => {
                if r.cancelled {
                    r.react = Some(self.rn1(2, 4) as usize); // "irritated" || "inflamed"
                } else {
                    self.gaze_burns(mon, events);
                }
            }
            // a gaze that missed; another type is C's impossible("Gaze attack %d?")
            _ => {}
        }
        self.gaze_reaction(mon, &r, events);
        MAttk::MISS
    }

    /// C `gazemu`'s `AD_CONF` of a gazer that is not cancelled: the hero
    /// is confused, the gazer rests its gaze.
    // C: part of mhitu.c gazemu
    fn gaze_confuses(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let conf = self.d(3, 4);
        let used = conf + self.rn2(6);
        let m = &mut self.arena.actors[mon];
        m.mspec_used = (u32::from(m.mspec_used) + used).min(255) as u8;
        if self.hero.afflictions.transient.confused == 0 {
            let view = self.monster_view(mon);
            say(events, &Messages::gaze_confuses_you(&view, self.locale));
        } else {
            say(
                events,
                Messages::engulf_line(EngulfLine::MoreConfused, self.locale),
            );
        }
        let hconf = self.hero.afflictions.transient.confused;
        self.make_confused(hconf + conf, false, events);
        self.stop_occupation(events);
    }

    /// C `gazemu`'s `AD_STUN` of a gazer that is not cancelled: the hero
    /// is stunned, the gazer rests its gaze.
    // C: part of mhitu.c gazemu
    fn gaze_stuns(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let stun = self.d(2, 6);
        let used = stun + self.rn2(6);
        let m = &mut self.arena.actors[mon];
        m.mspec_used = (u32::from(m.mspec_used) + used).min(255) as u8;
        let view = self.monster_view(mon);
        say(events, &Messages::stares_piercingly(&view, self.locale));
        let hstun = self.hero.afflictions.transient.stunned;
        self.make_stunned(hstun + stun, true, events);
        self.stop_occupation(events);
    }

    /// C `gazemu`'s `AD_STON`, Medusa's gaze: it turns the hero who meets
    /// it to stone, or Medusa when the hero reflects it. `Some` of what
    /// `gazemu` answers when it is done.
    // C: part of mhitu.c gazemu
    fn gaze_stones(
        &mut self,
        mon: ActorId,
        (is_medusa, reflectable): (bool, bool),
        r: &mut Reaction,
        events: &mut Vec<GameEvent>,
    ) -> Option<MAttk> {
        let m = &self.arena.actors[mon];
        let seen = self.canseemon(m);
        let (mcansee, mcan, coord) = (m.mon.mcansee, m.is_cancelled, m.coord);
        let view = self.monster_view(mon);
        if r.cancelled || !mcansee {
            if !seen {
                return None; // silently
            }
            if self.unaware() {
                // can't see attacker even though not blind
                r.react = Some(if is_medusa { 4 } else { 2 }); // irritated or puzzled
                return None;
            }
            if is_medusa && self.hallucination() && self.rn2(3) == 0 {
                say(
                    events,
                    Messages::engulf_line(EngulfLine::SerpentCut, self.locale),
                );
            } else {
                let ugly = is_medusa && mcan && r.react == Some(0);
                say(
                    events,
                    &Messages::gaze_ineffectual(&view, ugly, self.locale),
                );
            }
            return None;
        }
        if reflectable {
            return self.gaze_reflected(mon, events);
        }
        if seen && self.couldsee(coord) && !self.stone_resistance() && !self.unaware() {
            say(events, &Messages::meet_gaze(&view, self.locale));
            self.stop_occupation(events);
            if self.stone_golem_instead(events) {
                return None;
            }
            say(events, Messages::petrification_death(self.locale)); // urgent_pline
            let ptr = self.mdat(mon);
            let name = crate::monnam::mon_pmname(ptr, &self.arena.actors[mon]);
            events.extend(self.end_game(EndHow::Stoning, Killer::by(name)));
        }
        None
    }

    /// C `gazemu`'s Medusa whose gaze the hero reflects: it may come back
    /// and turn her to stone.
    // C: part of mhitu.c gazemu
    fn gaze_reflected(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> Option<MAttk> {
        let useeit = self.canseemon(&self.arena.actors[mon]);
        let view = self.monster_view(mon);
        if useeit {
            let whose = Messages::whose_gaze(&view, self.locale);
            self.ureflects("%s gaze is reflected by your %s.", Some(&whose), events);
        }
        let away = |o: &MonsterView, what: &str, loc: Locale| {
            Messages::gaze_reflected_away(o, what, true, loc)
        };
        let reflects = match useeit {
            true => self.mon_reflects_say(mon, away, events),
            false => self.mon_reflects(mon).is_some(),
        };
        if reflects {
            return None;
        }
        if !self.m_canseeu(mon) {
            // probably you're invisible
            if useeit {
                let his = self.mhis(mon);
                say(
                    events,
                    &Messages::didnt_notice_reflection(&view, his, self.locale),
                );
            }
            return None;
        }
        if useeit {
            say(events, &Messages::turned_to_stone(&view, self.locale));
        }
        self.attack.stoned = true;
        self.killed(mon, events);
        if !self.deadmonster(mon) {
            return None;
        }
        Some(MAttk::AGR_DIED)
    }

    /// C `gazemu`'s `AD_BLND`: a radiance that blinds the hero who sees
    /// it, and stuns her when it does.
    // C: part of mhitu.c gazemu
    fn gaze_blinds(
        &mut self,
        mon: ActorId,
        mattk: &Attack,
        r: &mut Reaction,
        events: &mut Vec<GameEvent>,
    ) {
        let m = &self.arena.actors[mon];
        let near = dist2(m.coord, self.hero_coord()) <= i64::from(BOLT_LIM * BOLT_LIM);
        if !(self.canseemon(m) && !self.resists_blnd_hero() && near) {
            return;
        }
        if r.cancelled {
            r.react = Some(self.rn1(2, 2) as usize); // "puzzled" || "dazzled"
            r.already = !self.arena.actors[mon].mon.mcansee;
            // Archons gaze every round; we don't want cancelled ones
            // giving the "seems puzzled/dazzled" message that often
            let archon = self.mdat(mon).and_then(|d| d.id) == Some(Pm::ARCHON);
            if self.arena.actors[mon].is_cancelled && archon && self.rn2(5) != 0 {
                r.react = None;
            }
            return;
        }
        let blnd = self.d(u32::from(mattk.n), u32::from(mattk.d));
        let view = self.monster_view(mon);
        say(events, &Messages::blinded_by_radiance(&view, self.locale));
        self.make_blinded(blnd, false, events);
        self.stop_occupation(events);
        // not blind at this point implies you're wearing the Eyes of the
        // Overworld; make them block this particular stun attack too
        if !self.blind() {
            say(events, Messages::vision_quickly_clears(self.locale));
        } else {
            let oldstun = self.hero.afflictions.transient.stunned;
            let newstun = self.rnd(3);
            self.make_stunned(oldstun.max(newstun), true, events);
        }
    }

    /// C `gazemu`'s `AD_FIRE` of an uncancelled gazer: a fiery gaze that
    /// burns the hero, her armor and what she carries.
    // not modelled: shieldeff (display)
    // C: part of mhitu.c gazemu
    fn gaze_burns(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let mut dmg = self.d(2, 6) as i32;
        let orig_dmg = dmg;
        let lev = self.arena.actors[mon].level;
        let view = self.monster_view(mon);
        say(events, &Messages::fiery_gaze(&view, self.locale));
        self.stop_occupation(events);
        if self.fire_resistance() {
            say(
                events,
                Messages::engulf_line(EngulfLine::FireNotHot, self.locale),
            );
            self.monstseesu(M_SEEN_FIRE);
            let dam = self.d(12, 6) as i32;
            self.ugolemeffects(AD_FIRE, dam, events);
            dmg = 0;
        } else {
            self.monstunseesu(M_SEEN_FIRE);
        }
        self.burn_away_slime(events);
        if lev > self.rn2(20) {
            self.burnarmor(self.player_id, events);
        }
        if lev > self.rn2(20) {
            self.destroy_items(self.player_id, DamageType::Fire, orig_dmg, events);
            let invent = self.invent();
            self.ignite_items(&invent, events);
        }
        if dmg != 0 {
            self.mdamageu(mon, dmg, events);
        }
    }

    /// The end of C `gazemu`: the gazer shows how a gaze that did nothing
    /// left it, a hallucinating hero sees it at random.
    // C: part of mhitu.c gazemu
    fn gaze_reaction(&mut self, mon: ActorId, r: &Reaction, events: &mut Vec<GameEvent>) {
        let Some(mut react) = r.react else {
            return;
        };
        if self.hallucination() && self.rn2(3) != 0 {
            react = self.rn2(Messages::reactions_len() as u32) as usize;
        }
        // cancelled/hallucinatory feedback; monster might look "confused",
        // "stunned",&c but we don't actually set corresponding attribute
        let degree = if self.rn2(3) == 0 {
            0
        } else if r.already {
            1
        } else if self.rn2(2) == 0 {
            2
        } else {
            3
        };
        let view = self.monster_view(mon);
        say(
            events,
            &Messages::looks_reaction(&view, degree, react, self.locale),
        );
    }
}
