//! Armor that no longer fits a new shape (D2; C worn.c `mon_break_armor`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{mondata, ItemKindId as K, MonsterSize, WornMask};
use nethacked_i18n::monnam::{mon_nam, Sex};
use nethacked_i18n::{Burst, BurstSound, DismountLine, Messages, MonGender, SaddleLine};

use crate::events::GameEvent;
use crate::mgear::species::{breakarm, has_horns, sliparm, wrapping_allowed};
use crate::steed::Dismount;
use crate::world::{say, SimulationWorld};

/// C's pronoun of a monster in the words of `nethacked_i18n::monnam`.
pub(super) fn sex(g: MonGender) -> Sex {
    match g {
        MonGender::Male => Sex::Male,
        MonGender::Female => Sex::Female,
        MonGender::Neuter => Sex::Neuter,
        MonGender::Group => Sex::Group,
    }
}

impl SimulationWorld {
    /// C `mon_break_armor(mon, polyspot)`: in its new shape `mon` bursts out
    /// of body armor, cloak and shirt if it is big, slips out of them if it
    /// is small; then gloves and shield for no hands, the helmet for horns,
    /// boots for no feet, and the saddle. A mummy wrapping stays on where it
    /// fits.
    // C: worn.c mon_break_armor
    pub fn mon_break_armor(&mut self, mon: ActorId, polyspot: bool, events: &mut Vec<GameEvent>) {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let Some(mdat) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return;
        };
        let vis = self.cansee(self.arena.actors[mon].coord);
        let tiny = mondata::nohands(mdat) || mondata::verysmall(mdat);
        // C mhim(mon), mhis(mon): each may draw for a hallucinating hero
        let pronouns = (sex(self.mon_gender(mon)), sex(self.mon_gender(mon)));
        let ctx = (vis, (pronouns.1, pronouns.0), polyspot);
        if breakarm(mdat) {
            self.burst_out(mon, mdat, ctx, events);
        } else if sliparm(mdat) {
            self.slip_out(mon, mdat, ctx, events);
        }
        if tiny {
            self.drop_hand_gear(mon, ctx, events);
        }
        let helm = self.which_armor(mon, WornMask::W_ARMH);
        // flimsy test for horns matches polyself handling
        if let Some(o) = helm.filter(|o| tiny || (has_horns(mdat) && !self.is_flimsy(*o))) {
            let surface = self.surface(self.arena.actors[mon].coord).to_owned();
            self.lose(
                mon,
                o,
                Burst::HelmetFalls(surface),
                Some(BurstSound::Clank),
                ctx,
                events,
            );
        }
        if tiny || mondata::slithy(mdat) || mdat.glyph == 'C' {
            if let Some(o) = self.which_armor(mon, WornMask::W_ARMF) {
                let how = match mondata::is_whirly(mdat) {
                    true => Burst::BootsFallAway,
                    false => Burst::BootsOff(mondata::verysmall(mdat)),
                };
                self.lose(mon, o, how, None, ctx, events);
            }
        }
        if !self.can_saddle(mon) {
            if let Some(o) = self.which_armor(mon, WornMask::W_SADDLE) {
                self.m_lose_armor(mon, o, polyspot, events);
                self.say_burst(mon, Burst::SaddleFalls, None, ctx, events);
            }
        }
        if self.is_usteed(mon) && (!self.can_saddle(mon) || !self.can_ride(mon)) {
            self.no_longer_ridden(mon, events);
        }
    }

    /// `mon_break_armor` of a steed whose new shape nobody rides.
    // C: part of mon_break_armor (worn.c)
    fn no_longer_ridden(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let who = mon_nam(&self.monster_view(mon), self.locale);
        self.dismount_says(DismountLine::NoLongerRide(&who), events);
        let stony = self.mdat(mon).is_some_and(mondata::touch_petrifies);
        if stony && !self.stone_resistance() && self.rnl(3) != 0 {
            let line = SaddleLine::Touch(&who);
            say(events, &Messages::saddle_line(line, self.locale));
            let killer = format!("falling off {}", self.a_steed(mon));
            self.instapetrify(&killer, events);
            if self.ending.game.is_some() {
                return;
            }
        }
        self.dismount_steed(Dismount::Fell, events);
    }

    /// `mon_break_armor` for a form without hands or very small: the gloves
    /// and the shield fall. [caller needs to handle weapon checks]
    // C: part of mon_break_armor (worn.c)
    fn drop_hand_gear(&mut self, mon: ActorId, ctx: Ctx, events: &mut Vec<GameEvent>) {
        if let Some(o) = self.which_armor(mon, WornMask::W_ARMG) {
            let wep = self.arena.actors[mon].mon.mw.is_some();
            self.lose(mon, o, Burst::DropsGloves(wep), None, ctx, events);
        }
        if let Some(o) = self.which_armor(mon, WornMask::W_ARMS) {
            let clank = Some(BurstSound::Clank);
            self.lose(mon, o, Burst::DropsShield, clank, ctx, events);
        }
    }

    /// `mon_break_armor` for a form too big for its armor: body armor and an
    /// ordinary cloak tear and are gone, an artifact cloak falls off.
    // C: part of mon_break_armor (worn.c)
    fn burst_out(
        &mut self,
        mon: ActorId,
        mdat: &nethacked_data::MonsterDef,
        ctx: Ctx,
        events: &mut Vec<GameEvent>,
    ) {
        if let Some(o) = self.which_armor(mon, WornMask::W_ARM) {
            if !self.merges_with_scales(o, mdat) {
                self.say_burst(
                    mon,
                    Burst::BreaksArmor,
                    Some(BurstSound::Cracking),
                    ctx,
                    events,
                );
            }
            self.m_useup(mon, o, events);
        }
        if let Some(o) = self.cloak_that_does_not_fit(mon, mdat) {
            let cloak = self.cloak_simple_name(Some(o)).to_owned();
            if self.arena.items[o].artifact_id.is_some() {
                self.lose(mon, o, Burst::CloakFallsOff(cloak), None, ctx, events);
            } else {
                self.say_burst(
                    mon,
                    Burst::CloakTears(cloak),
                    Some(BurstSound::Ripping),
                    ctx,
                    events,
                );
                self.m_useup(mon, o, events);
            }
        }
        if let Some(o) = self.which_armor(mon, WornMask::W_ARMU) {
            self.say_burst(
                mon,
                Burst::ShirtRips,
                Some(BurstSound::Ripping),
                ctx,
                events,
            );
            self.m_useup(mon, o, events);
        }
    }

    /// `mon_break_armor` for a form that slips out of its armor.
    // C: part of mon_break_armor (worn.c)
    fn slip_out(
        &mut self,
        mon: ActorId,
        mdat: &nethacked_data::MonsterDef,
        ctx: Ctx,
        events: &mut Vec<GameEvent>,
    ) {
        // sliparm checks whirly, noncorporeal, and small or under
        let passes_thru_clothes = mdat.size > MonsterSize::Small;
        if let Some(o) = self.which_armor(mon, WornMask::W_ARM) {
            self.lose(
                mon,
                o,
                Burst::ArmorFallsAround,
                Some(BurstSound::Thud),
                ctx,
                events,
            );
        }
        if let Some(o) = self.cloak_that_does_not_fit(mon, mdat) {
            let cloak = self.cloak_simple_name(Some(o)).to_owned();
            let how = match mondata::is_whirly(mdat) {
                true => Burst::CloakFallsUnsupported(cloak),
                false => Burst::ShrinksOutOf(cloak),
            };
            self.lose(mon, o, how, None, ctx, events);
        }
        if let Some(o) = self.which_armor(mon, WornMask::W_ARMU) {
            let how = match passes_thru_clothes {
                true => Burst::SeepsThroughShirt,
                false => Burst::TooSmallForShirt,
            };
            self.lose(mon, o, how, None, ctx, events);
        }
    }

    /// The cloak, unless it is a mummy wrapping, which adapts to small and
    /// very big sizes.
    fn cloak_that_does_not_fit(
        &self,
        mon: ActorId,
        mdat: &nethacked_data::MonsterDef,
    ) -> Option<ItemId> {
        let o = self.which_armor(mon, WornMask::W_ARMC)?;
        (self.otyp(o) != Some(K::MUMMY_WRAPPING) || !wrapping_allowed(mdat)).then_some(o)
    }

    /// C `Is_dragon_scales(otmp) && mdat == Dragon_scales_to_pm(otmp)`, or
    /// the same of scale mail: a dragon merges with its own armor.
    fn merges_with_scales(&self, o: ItemId, mdat: &nethacked_data::MonsterDef) -> bool {
        let (Some(k), Some(id)) = (self.otyp(o), mdat.id) else {
            return false;
        };
        let k = k.obj_index().index();
        let dragons =
            id.0.checked_sub(nethacked_data::MonsterSpeciesId::GRAY_DRAGON.0);
        let scales = K::GRAY_DRAGON_SCALES.obj_index().index();
        let mail = K::GRAY_DRAGON_SCALE_MAIL.obj_index().index();
        let last = nethacked_data::MonsterSpeciesId::YELLOW_DRAGON.0;
        dragons
            .is_some_and(|n| id.0 <= last && (k == scales + n as usize || k == mail + n as usize))
    }

    /// The armor drops where `mon` stands, after its line.
    fn lose(
        &mut self,
        mon: ActorId,
        o: ItemId,
        what: Burst,
        heard: Option<BurstSound>,
        ctx: Ctx,
        events: &mut Vec<GameEvent>,
    ) {
        self.say_burst(mon, what, heard, ctx, events);
        self.m_lose_armor(mon, o, ctx.2, events);
    }

    /// The line the hero sees, or what she hears out of sight.
    fn say_burst(
        &mut self,
        mon: ActorId,
        what: Burst,
        heard: Option<BurstSound>,
        ctx: Ctx,
        events: &mut Vec<GameEvent>,
    ) {
        if ctx.0 {
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::armor_bursts(&view, &what, ctx.1, self.locale),
            );
        } else if let (Some(sound), Some(you)) = (heard, self.you_hear()) {
            say(events, &Messages::burst_heard(you, sound, self.locale));
        }
    }
}

/// What `mon_break_armor` knows of the whole: whether the hero sees the
/// square, C's `mhis` and `mhim`, and `polyspot`.
type Ctx = (bool, (Sex, Sex), bool);
