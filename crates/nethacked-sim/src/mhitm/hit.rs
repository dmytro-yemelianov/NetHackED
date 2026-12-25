//! What the hero is told of a monster's blow at another (C mhitm.c
//! `pre_mm_attack`, `missmm`, `hitmm`, `mswingsm`, `noises`).

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_data::items::Material;
use nethacked_data::mondata::{amorphous, noncorporeal};
use nethacked_i18n::monnam::{mon_nam, mon_nam_too};
use nethacked_i18n::{Messages, MmVerb};
use nethacked_types::{Attack, AttackType as At};

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::props::effects::dist2;
use crate::weapon::is_pole;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `noises(magr, mattk)`: a fight the hero does not see, heard unless
    /// she is deaf, once while it stays as near or as far within ten turns.
    // C: mhitm.c noises
    pub(crate) fn noises(&mut self, magr: ActorId, mattk: &Attack, events: &mut Vec<GameEvent>) {
        let farq = dist2(self.arena.actors[magr].coord, self.hero_coord()) > 15;
        let moves = self.scheduler.turn as i64;
        let a = &self.attack;
        if !self.deaf() && (farq != a.far_noise || moves - a.noisetime > 10) {
            self.attack.far_noise = farq;
            self.attack.noisetime = moves;
            // You_hear: "You dream that you hear" when unaware
            if let Some(you) = self.you_hear() {
                let line =
                    Messages::you_hear_a_fight(you, mattk.at == At::Explode, farq, self.locale);
                say(events, &line);
            }
        }
    }

    /// C `pre_mm_attack(magr, mdef)`: a disguised or hidden fighter comes out
    /// even when the hero does not see it; one she sees but cannot spot is
    /// marked on the map.
    // not modelled: newsym, the map (display)
    // C: mhitm.c pre_mm_attack
    pub(crate) fn pre_mm_attack(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        for mon in [mdef, magr] {
            if self.arena.actors[mon].mon.m_ap_type != MApType::Nothing {
                self.seemimic(mon, events);
            } else {
                self.arena.actors[mon].mon.mundetected = false;
            }
        }
        if self.attack.vis {
            for mon in [magr, mdef] {
                let rec = &self.arena.actors[mon];
                if !self.canspotmon(rec) {
                    self.map_invisible(rec.coord);
                }
            }
        }
    }

    /// C `missmm(magr, mdef, mattk)`: "The jackal misses the newt.", or a
    /// seducer's pretence; unseen, a noise.
    // C: mhitm.c missmm
    pub(crate) fn missmm(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) {
        self.pre_mm_attack(magr, mdef, events);
        // the engine's record of the blow, for its observers (no C line)
        events.push(GameEvent::AttackMissed {
            attacker: magr,
            target: mdef,
        });
        if !self.attack.vis {
            self.noises(magr, mattk, events);
            return;
        }
        let friendly = !self.arena.actors[magr].is_cancelled
            && self.could_seduce(magr, mdef, Some(mattk)) != 0;
        let whom = mon_nam_too(&self.monster_view(mdef), mdef == magr, self.locale);
        let line = Messages::mon_misses_mon(&self.monster_view(magr), friendly, &whom, self.locale);
        say(events, &line);
    }

    /// C `hitmm(magr, mdef, mattk, mwep, dieroll)`: the line of a blow that
    /// lands, then its damage (`mdamagem`); the same `M_ATTK_*` bits.
    // C: mhitm.c hitmm
    pub(crate) fn hitmm(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mattk: &Attack,
        mwep: Option<ItemId>,
        dieroll: i32,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.pre_mm_attack(magr, mdef, events);
        let compat = match self.arena.actors[magr].is_cancelled {
            false => self.could_seduce(magr, mdef, Some(mattk)),
            true => 0,
        };
        let vis = self.attack.vis;
        if compat == 0 && self.shade_miss((magr, mdef), mwep, false, vis, events) {
            return MAttk::MISS; // bypass mdamagem()
        }
        if vis {
            self.hitmm_lines(magr, mdef, mattk, mwep, compat, events);
        } else {
            self.noises(magr, mattk, events);
        }
        let hp = self.arena.actors[mdef].hp;
        let res = self.mdamagem(magr, mdef, mattk, mwep, dieroll, events);
        // the engine's record of the blow, for its observers (no C line)
        events.push(GameEvent::AttackLanded {
            attacker: magr,
            target: mdef,
            damage: hp.saturating_sub(self.arena.actors.get(mdef).map_or(hp, |d| d.hp)),
            lethal: res.contains(MAttk::DEF_DIED),
        });
        res
    }

    /// C hitmm: the lines of a blow the hero sees.
    // C: mhitm.c hitmm
    fn hitmm_lines(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mattk: &Attack,
        mwep: Option<ItemId>,
        compat: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let view = self.monster_view(magr);
        if compat != 0 {
            let sees = self.arena.actors[mdef].mon.mcansee;
            let whom = mon_nam(&self.monster_view(mdef), self.locale);
            let line = Messages::seducer_hits_mon(&view, sees, &whom, compat == 2, self.locale);
            say(events, &line);
            return;
        }
        let weaponhit = mattk.at == At::Weapon || (mattk.at == At::Claw && mwep.is_some());
        let obj = mwep.and_then(|w| self.weapon_obj(w));
        let artifact = obj.as_ref().is_some_and(|o| o.artifact.is_some());
        let silverhit = weaponhit && obj.as_ref().is_some_and(|o| o.material == Material::Silver);
        let verb = match mattk.at {
            At::Bite => Some(MmVerb::Bites),
            At::Sting => Some(MmVerb::Stings),
            At::Butt => Some(MmVerb::Butts),
            At::Touch => Some(MmVerb::Touches),
            At::Tentacle => Some(MmVerb::Tentacles),
            At::Hug if self.plight.ustuck != Some(magr) => Some(MmVerb::Squeezes),
            // an artifact's own line comes with its blow
            _ => (!weaponhit || !artifact).then_some(MmVerb::Hits),
        };
        let whom = mon_nam_too(&self.monster_view(mdef), mdef == magr, self.locale);
        if let Some(verb) = verb {
            say(
                events,
                &Messages::mon_blow_at_mon(&view, verb, &whom, self.locale),
            );
        }
        if let (true, true, Some(w)) = (self.mon_hates_silver(mdef), silverhit, mwep) {
            let pd = self.mdat(mdef);
            let flesh = !pd.is_some_and(|d| noncorporeal(d) || amorphous(d));
            let weapon = self.simpleonames(w);
            let line = Messages::silver_sears_mon(
                &view,
                &weapon,
                &whom,
                (flesh, mdef == magr),
                self.locale,
            );
            say(events, &line);
        }
    }

    /// C `mswingsm(magr, mdef, otemp)`: "The kobold thrusts her orcish
    /// dagger at the newt.", when the hero sees the attacker.
    // C: mhitm.c mswingsm
    pub(crate) fn mswingsm(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        otemp: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        // flags.verbose is on
        if self.blind() || !self.mon_visible_id(magr) {
            return;
        }
        let Some(obj) = self.weapon_obj(otemp) else {
            return;
        };
        let near = dist2(self.arena.actors[magr].coord, self.arena.actors[mdef].coord) <= 2;
        let bash = is_pole(&obj) && obj.artifact.as_deref() != Some("ART_SNICKERSNEE") && near;
        let verb = self.mswings_verb(otemp, bash);
        let one_of = self.arena.items[otemp].quantity > 1;
        let his = self.mon_gender(magr);
        let name = self.xname_observe(otemp);
        let whom = mon_nam(&self.monster_view(mdef), self.locale);
        let view = self.monster_view(magr);
        let line = Messages::mon_swings_at_mon(&view, verb, one_of, his, &name, &whom, self.locale);
        say(events, &line);
    }
}
