//! A monster casts a spell (C mcastu.c): `castmu` and `buzzmu` here, the
//! choice of a spell in `choose`, the spells in `spells` and `insects`, and
//! the helpers of other C files they call in `effects`; sit.c `rndcurse`.

mod choose;
mod effects;
mod insects;
mod spells;

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::artifacts::SPFX_INTEL;
use nethacked_data::attack_tables::MCAST_PSI_BOLT;
use nethacked_data::mondata::type_is_pname;
use nethacked_data::WornMask;
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{an, CastLine, Messages, SaddleGlow, SpellAim};
use nethacked_types::{Attack, Buc, DamageType, ItemClass};

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::monmove::lined::{cvt_adtyp_to_mseenres, M_SEEN_COLD, M_SEEN_FIRE, M_SEEN_MAGR};
use crate::monnam::mon_pmname;
use crate::objnam::the_unique_pm;
use crate::ray::bz_ofs_ad;
use crate::world::{say, SimulationWorld};

pub(crate) use choose::is_undirected_spell;

/// C `BZ_M_SPELL(bztyp)` (hack.h:1486).
pub(crate) const fn bz_m_spell(bztyp: i32) -> i32 {
    -10 - bztyp
}

impl SimulationWorld {
    /// C `castmu(mtmp, mattk, thinks_it_foundyou, foundyou)` (mcastu.c:130):
    /// `mtmp` casts a spell at the hero, or an undirected one (from `dochug`,
    /// `thinks_it_foundyou` false). Hit when the spell was cast.
    // C: mcastu.c castmu
    pub fn castmu(
        &mut self,
        mtmp: ActorId,
        mattk: &Attack,
        thinks_it_foundyou: bool,
        foundyou: bool,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let ml = self.arena.actors[mtmp].level;
        let spell_typed = matches!(mattk.ad, DamageType::Spell | DamageType::Clerical);
        let mut spellnum = MCAST_PSI_BOLT;
        if spell_typed && ml != 0 {
            match self.castmu_choose(mtmp, mattk.ad, thinks_it_foundyou) {
                Some(s) => spellnum = s,
                None => return MAttk::MISS,
            }
        }
        let m = &self.arena.actors[mtmp];
        let seenres = self.m_seenres(mtmp, cvt_adtyp_to_mseenres(mattk.ad)) != 0;
        if m.is_cancelled || m.mspec_used != 0 || ml == 0 || seenres {
            self.cursetxt(mtmp, is_undirected_spell(spellnum), events);
            return MAttk::MISS;
        }
        // not modelled: debugpline3, wizard-mode debug output
        if spell_typed {
            let m = &mut self.arena.actors[mtmp];
            m.mspec_used = if m.level < 8 { 10 - m.level as u8 } else { 2 };
        }
        let undirected = is_undirected_spell(spellnum);
        if !foundyou && thinks_it_foundyou && !undirected {
            let rec = &self.arena.actors[mtmp];
            let who = self.canseemon(rec).then(|| self.caster_monnam(mtmp));
            let water = self.level.get_tile(self.mux(mtmp)).is_waterwall();
            say(
                events,
                &Messages::casts_at_nothing(who.as_deref(), water, self.locale),
            );
            return MAttk::MISS;
        }
        self.nomul();
        let mconf = self.arena.actors[mtmp].mon.mconf;
        if self.rn2(ml * 10) < if mconf { 100 } else { 20 } {
            if self.canseemon(&self.arena.actors[mtmp]) && !self.deaf() {
                let who = self.mon_nam(&self.arena.actors[mtmp]);
                say(events, &Messages::air_crackles(&who, self.locale));
            }
            return MAttk::MISS;
        }
        self.castmu_announce(mtmp, undirected, events);
        let Some(dmg) = self.castmu_damage(mtmp, mattk, foundyou) else {
            return MAttk::MISS;
        };
        let dmg = self.castmu_hits(mtmp, mattk, dmg, spellnum, events);
        if dmg != 0 {
            self.mdamageu(mtmp, dmg, events);
        }
        MAttk::HIT
    }

    /// C castmu (mcastu.c:152-172): up to 40 picks of a spell that is of
    /// use; an undirected call keeps its first pick, or casts nothing.
    fn castmu_choose(&mut self, mtmp: ActorId, adtyp: DamageType, thinks: bool) -> Option<usize> {
        let mut cnt = 40;
        loop {
            let spellnum = self.choose_monster_spell(mtmp, adtyp);
            if !thinks {
                if !is_undirected_spell(spellnum) || self.spell_would_be_useless(mtmp, spellnum) {
                    // C impossible() when foundyou: a caller's error
                    return None;
                }
                return Some(spellnum);
            }
            cnt -= 1;
            if !(cnt > 0 && self.spell_would_be_useless(mtmp, spellnum)) {
                return (cnt != 0).then_some(spellnum);
            }
        }
    }

    /// C castmu (mcastu.c:216-229): "%s casts a spell%s!"
    fn castmu_announce(&mut self, mtmp: ActorId, undirected: bool, events: &mut Vec<GameEvent>) {
        let spot = self.canspotmon(&self.arena.actors[mtmp]);
        if spot || !undirected {
            let who = spot.then(|| self.caster_monnam(mtmp));
            let aim = match undirected {
                true => SpellAim::Undirected,
                false => self.spell_aim(mtmp),
            };
            say(
                events,
                &Messages::casts_a_spell(who.as_deref(), aim, self.locale),
            );
        }
    }

    /// C castmu (mcastu.c:232-245): the damage, none when it does not
    /// reach her; `None` for C's `impossible` of a ray type cast blind.
    fn castmu_damage(&mut self, mtmp: ActorId, mattk: &Attack, foundyou: bool) -> Option<i32> {
        let ml = self.arena.actors[mtmp].level;
        let mut dmg = if !foundyou {
            if !matches!(mattk.ad, DamageType::Spell | DamageType::Clerical) {
                return None; // C impossible()
            }
            0
        } else if mattk.d != 0 {
            self.d(ml / 2 + u32::from(mattk.n), u32::from(mattk.d)) as i32
        } else {
            self.d(ml / 2 + 1, 6) as i32
        };
        if self.half_spell_damage() {
            dmg = (dmg + 1) / 2;
        }
        Some(dmg)
    }

    /// C castmu's switch (mcastu.c:252-300): what is left of the damage.
    fn castmu_hits(
        &mut self,
        mtmp: ActorId,
        mattk: &Attack,
        mut dmg: i32,
        spellnum: usize,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let (u, locale) = (self.hero_coord(), self.locale);
        match mattk.ad {
            DamageType::Fire | DamageType::Cold => {
                let fire = mattk.ad == DamageType::Fire;
                let line = if fire {
                    CastLine::Flames
                } else {
                    CastLine::Frost
                };
                say(events, Messages::cast_line(line, locale));
                let seen = if fire { M_SEEN_FIRE } else { M_SEEN_COLD };
                let resists = if fire {
                    self.fire_resistance()
                } else {
                    self.cold_resistance()
                };
                if resists {
                    // not modelled: shieldeff, a display effect (M8)
                    say(events, Messages::cast_line(CastLine::Resist, locale));
                    self.monstseesu(seen);
                    dmg = 0;
                } else {
                    self.monstunseesu(seen);
                }
                if fire {
                    self.burn_away_slime(events);
                }
                self.mon_spell_hits_spot(mtmp, mattk.ad, u, events);
            }
            DamageType::MagicMissile => {
                say(events, Messages::cast_line(CastLine::Missiles, locale));
                if self.antimagic() {
                    // not modelled: shieldeff (M8)
                    let line = nethacked_i18n::ZhituLine::MissilesBounce;
                    say(events, Messages::zhitu_line(line, locale));
                    self.monstseesu(M_SEEN_MAGR);
                    dmg = 0;
                } else {
                    dmg = self.d(self.arena.actors[mtmp].level / 2 + 1, 6) as i32;
                    self.monstunseesu(M_SEEN_MAGR);
                }
                self.mon_spell_hits_spot(mtmp, mattk.ad, u, events);
            }
            DamageType::Spell | DamageType::Clerical => {
                self.mcast_spell(mtmp, dmg, spellnum, events);
                dmg = 0;
            }
            _ => {}
        }
        dmg
    }

    /// C `Monnam(mtmp)`.
    pub(crate) fn caster_monnam(&self, mtmp: ActorId) -> String {
        monnam_cap(&self.monster_view(mtmp), self.locale)
    }

    /// Where `mtmp` takes the hero to be, as mcastu.c's lines tell it
    /// (mcastu.c:219-228): `Invis` unperceived, `Displaced`, or at her.
    pub(crate) fn spell_aim(&self, mtmp: ActorId) -> SpellAim {
        let m = &self.arena.actors[mtmp];
        let u = self.hero_coord();
        let away = (i32::from(m.mon.mux), i32::from(m.mon.muy)) != (u.x as i32, u.y as i32);
        let perceives = self
            .mdat(mtmp)
            .is_some_and(nethacked_data::mondata::perceives);
        if self.invis() && !perceives && away {
            SpellAim::NearYou
        } else if self.displaced() && away {
            SpellAim::Displaced
        } else {
            SpellAim::AtYou
        }
    }

    /// C `buzzmu(mtmp, mattk)` (mcastu.c:989): a ray spell at the hero, cast
    /// from afar when lined up.
    // C: mcastu.c buzzmu
    pub fn buzzmu(&mut self, mtmp: ActorId, mattk: &Attack, events: &mut Vec<GameEvent>) -> MAttk {
        // don't print constant stream of curse messages for 'normal'
        // spellcasting monsters at range
        let Some(ofs) = bz_ofs_ad(mattk.ad) else {
            return MAttk::MISS;
        };
        let seenres = self.m_seenres(mtmp, cvt_adtyp_to_mseenres(mattk.ad)) != 0;
        if self.arena.actors[mtmp].is_cancelled || seenres {
            self.cursetxt(mtmp, false, events);
            return MAttk::MISS;
        }
        if self.lined_up(mtmp) && self.rn2(3) != 0 {
            self.nomul();
            if self.canseemon(&self.arena.actors[mtmp]) {
                let (who, flash) = (self.caster_monnam(mtmp), self.flash_str(ofs, false));
                say(events, &Messages::zaps_you(&who, &flash, self.locale));
            }
            self.attack.buzzer = Some(mtmp);
            let at = self.arena.actors[mtmp].coord;
            let (dx, dy) = (i32::from(self.attack.tbx), i32::from(self.attack.tby));
            let nd = i32::from(mattk.n);
            self.buzz(bz_m_spell(ofs), nd, at, dx.signum(), dy.signum(), events);
            self.attack.buzzer = None;
            return MAttk::HIT;
        }
        MAttk::MISS
    }

    /// C `rndcurse()` (sit.c:569): a few random objects of the pack are
    /// cursed, or lose their blessing.
    // C: sit.c rndcurse
    pub fn rndcurse(&mut self, events: &mut Vec<GameEvent>) {
        if self.u_wield_art("ART_MAGICBANE") && self.rn2(20) != 0 {
            say(events, Messages::malignant_aura(true, self.locale));
            return;
        }
        // not modelled: shieldeff when Antimagic (M8)
        say(events, Messages::malignant_aura(false, self.locale));
        // gold isn't subject to being cursed or blessed
        let coin = |w: &Self, id| w.arena.items[id].class == ItemClass::Coin;
        let pack: Vec<_> = self
            .invent()
            .into_iter()
            .filter(|&id| !coin(self, id))
            .collect();
        let sources = u32::from(self.antimagic()) + u32::from(self.half_spell_damage());
        let mut cnt = self.rnd(6 / (sources + 1));
        if !pack.is_empty() {
            while cnt > 0 {
                let onum = self.rnd(pack.len() as u32) as usize;
                cnt -= 1;
                // what she has dropped by now is not there any more
                let mut held = { self.invent().into_iter() }.filter(|&id| !coin(self, id));
                let Some(otmp) = held.nth(onum - 1) else {
                    continue;
                };
                if self.arena.items[otmp].buc == Buc::Cursed {
                    continue; // next target
                }
                if self.spec_ability(otmp, SPFX_INTEL) && self.rn2(10) < 8 {
                    let it = self.tobjnam_en(otmp, "resist");
                    say(events, &Messages::it_resists(&it, self.locale));
                    continue;
                }
                if self.arena.items[otmp].buc == Buc::Blessed {
                    self.buc_of_lit(otmp, Self::unbless, events);
                } else {
                    self.buc_of_lit(otmp, Self::curse, events);
                    self.book_cursed(otmp, events);
                    if self.uswapwep() == Some(otmp) && self.worn().twoweap() {
                        self.drop_uswapwep(events); // C curse
                    }
                }
            }
            // not modelled: update_inventory, frontends draw every step
        }
        self.saddle_cursed(events);
    }

    /// `rndcurse`: the steed's saddle is an extended part of the hero's pack.
    // C: part of sit.c rndcurse
    fn saddle_cursed(&mut self, events: &mut Vec<GameEvent>) {
        let Some(steed) = self.usteed().filter(|_| self.rn2(4) == 0) else {
            return;
        };
        let saddle = self.which_armor(steed, WornMask::W_SADDLE);
        let Some(saddle) = saddle.filter(|&s| !self.is_cursed(s)) else {
            return; // skip if already cursed
        };
        if self.arena.items[saddle].buc == Buc::Blessed {
            self.unbless(saddle);
        } else {
            self.curse(saddle);
        }
        let color = match self.is_cursed(saddle) {
            true => SaddleGlow::Black,
            false => SaddleGlow::Brown,
        };
        self.saddle_glows(saddle, color, events);
    }

    /// A saddle glows as its curse changes; what the hero knows of it then.
    // C: sit.c rndcurse; read.c seffect_remove_curse
    pub(crate) fn saddle_glows(
        &mut self,
        saddle: ItemId,
        color: SaddleGlow,
        events: &mut Vec<GameEvent>,
    ) {
        let seen = !self.blind();
        if seen {
            let who = self.yobjnam2_observe(saddle, None);
            let glows = Messages::yobjnam2_glows(&who, self.is_plural(saddle), self.locale);
            say(
                events,
                &Messages::saddle_glows_color(&glows, color, self.locale),
            );
        }
        self.arena.items[saddle].obj.bknown = seen && !self.hallucination(); // bypass set_bknown()
    }

    /// C `death_inflicted_by(outbuf, deathreason, mtmp)` (mcastu.c:358):
    /// the cause of a death, then " inflicted by `<monster>`" when a monster
    /// caused it, and " imitating `<form>`" for a shape changer.
    // C: mcastu.c death_inflicted_by
    pub fn death_inflicted_by(&mut self, deathreason: &str, mon: Option<ActorId>) -> String {
        let mut outbuf = deathreason.to_string();
        let Some(mtmp) = mon else {
            return outbuf;
        };
        let rec = &self.arena.actors[mtmp];
        let mptr = self.mdat(mtmp).cloned();
        let cham = rec.mon.cham.as_ref();
        let champtr = cham
            .and_then(|c| self.ruleset.monster_for_species(c))
            .cloned();
        let real = champtr.clone().or_else(|| mptr.clone());
        let mut realnm = mon_pmname(real.as_ref(), rec);
        let fakenm = mon_pmname(mptr.as_ref(), rec);
        let unique = mptr.as_ref().is_some_and(the_unique_pm);
        if !real.as_ref().is_some_and(type_is_pname) && !unique {
            realnm = an(&realnm);
        }
        let the = if unique { "the " } else { "" };
        outbuf += &format!(" inflicted by {the}{realnm}");
        if champtr.is_some() && cham != rec.species.as_ref() {
            outbuf += &format!(" imitating {}", an(&fakenm));
        }
        outbuf
    }
}
