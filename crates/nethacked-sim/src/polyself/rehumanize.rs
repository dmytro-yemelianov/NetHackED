//! Back to the hero's own form (C polyself.c `rehumanize`, `polyman`).

use nethacked_arena::MApType;
use nethacked_data::mondata::{has_head, mindless};
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::roles::race_stats;
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::monnam::mon_nam;
use nethacked_i18n::{grammar::otense, Messages, RiderLine, SelfTouch};

use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::mkobj::species::Mndx;
use crate::sight::UTrapType;
use crate::trap::parts::Part;
use crate::wear::STRANGLE_TURNS;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `rehumanize`: the form's time or its hit points ran out. Dies while
    /// Unchanging and when the old form was unhealthy: a caller looks at
    /// `ending.game`.
    // C: polyself.c rehumanize
    pub(crate) fn rehumanize(&mut self, events: &mut Vec<GameEvent>) {
        let was_flying = self.flying();
        // You can't revert back while unchanging
        if self.unchanging() {
            if self.arena.actors[self.player_id].hp < 1 {
                let killer = Killer::bare("killed while stuck in creature form");
                events.extend(self.end_game(EndHow::Died, killer));
                // life-saved: don't rehumanize after all
                return;
            }
            self.unchanging_fails(events);
        }
        // dying as a shifted vampire reverts to human, not to vampire. The
        // form's light goes with it: the lights are read off the forms.
        let adj = race_stats(self.hero_race).adjective;
        let line = Messages::return_to_form(adj, self.locale);
        self.polyman(&line, events);
        if self.ending.game.is_some() {
            return;
        }
        if self.uhp().0 < 1 {
            // some bit of code reduced u.uhp instead of u.mh while poly'd
            say(events, Messages::old_form_unhealthy(self.locale));
            let killer = Killer::by(format!("reverting to unhealthy {adj} form"));
            events.extend(self.end_game(EndHow::Died, killer));
            if self.ending.game.is_some() {
                return;
            }
        }
        self.nomul();
        self.vision.full_recalc = true;
        self.encumber_msg(events);
        if let Some(steed) = self.usteed().filter(|_| was_flying && !self.flying()) {
            let who = mon_nam(&self.monster_view(steed), self.locale);
            let surface = self.surface(self.hero_coord());
            self.rider_says(RiderLine::ReturnGently(&who, surface), events);
        }
        self.retouch_equipment(2, events);
        if self.worn.uarmg.is_none() {
            self.selftouch(SelfTouch::NoLongerResistant, events);
        }
    }

    /// `rehumanize`'s amulet of unchanging, which a living form overrides.
    // C: part of polyself.c rehumanize
    fn unchanging_fails(&mut self, events: &mut Vec<GameEvent>) {
        let uamul = self.worn.uamul;
        let Some(uamul) = uamul.filter(|&a| self.otyp(a) == Some(K::AMULET_OF_UNCHANGING)) else {
            return;
        };
        let fail = otense(self.is_plural(uamul), "fail");
        let line = Messages::amulet_fails(&self.simpleonames(uamul), &fail, self.locale);
        say(events, &line);
        self.observe_object(uamul);
        self.makeknown(K::AMULET_OF_UNCHANGING);
    }

    /// C `polyman(fmt, arg)`: the hero is her own kind again, with `line`
    /// said once she is.
    // C: polyself.c polyman
    pub(crate) fn polyman(&mut self, line: &str, events: &mut Vec<GameEvent>) {
        let sticking = self.youmonst_data().is_some_and(sticks)
            && self.plight.ustuck.is_some()
            && !self.plight.uswallow;
        let was_mimicking = self.arena.actors[self.player_id].mon.m_ap_type != MApType::Nothing;
        let was_blind = self.blind();
        if self.hero.upolyd() {
            self.restore_own_form();
        }
        self.set_uasmon(events);
        (self.hero.mh, self.hero.mhmax, self.hero.mtimedone) = (0, 0, 0);
        self.skinback(false, events);
        self.plight.uundetected = false;
        if sticking {
            self.uunstick(events);
        }
        self.find_ac();
        if was_mimicking {
            if self.hero_helpless() {
                self.unmul("", events);
            }
            let you = &mut self.arena.actors[self.player_id].mon;
            you.m_ap_type = MApType::Nothing;
            you.mappearance = 0;
        }
        say(events, line);
        self.polyman_genocided(events);
        if self.ending.game.is_none() {
            self.polyman_settles(was_blind, events);
        }
    }

    /// `polyman`: the attributes, the sex and the hit points kept while she
    /// was polymorphed.
    // C: part of polyself.c polyman
    fn restore_own_form(&mut self) {
        let (hp, max) = self.uhp();
        self.progress.attr_base = self.hero.macurr;
        self.progress.attr_max = self.hero.mamax;
        self.hero.umonnum = self.hero.umonster;
        self.set_flags_female(self.hero.mfemale);
        self.set_uhp(hp, max); // the player's own are u.uhp again
    }

    /// `polyman`: she foolishly genocided herself while poly'd.
    // C: part of polyself.c polyman
    fn polyman_genocided(&mut self, events: &mut Vec<GameEvent>) {
        if !self.ugenocided() {
            return;
        }
        // intervening activity might have clobbered genocide info
        let kptr = self.dealloc_killer(Prop::Polymorph);
        let killer = kptr.filter(|k| !k.name.is_empty());
        let killer = killer.unwrap_or_else(|| Killer::by("self-genocide"));
        events.extend(self.end_game(EndHow::Genocided, killer));
    }

    /// The end of `polyman`: the weapons, the pit, the eyes, the neck and
    /// the ground of the hero in her own form.
    // C: part of polyself.c polyman
    fn polyman_settles(&mut self, was_blind: bool, events: &mut Vec<GameEvent>) {
        if self.worn.twoweap && !self.could_twoweap() {
            self.untwoweapon(events);
        }
        if self.plight.utrap > 0 && self.plight.utraptype == UTrapType::Pit {
            let tim = self.rn1(6, 2) as u32; // time to escape resets
            self.set_utrap(tim, UTrapType::Pit);
        }
        if was_blind && !self.blind() {
            // reverting from eyeless
            self.hero.afflictions.transient.blinded = 1;
            self.make_blinded(0, true, events); // remove blindness
        }
        self.check_strangling(true, events);
        if !self.levitation()
            && self.plight.ustuck.is_none()
            && self.is_pool_or_lava(self.hero_coord())
        {
            self.spoteffects_here(true, events);
        }
        self.see_monsters(events);
    }

    /// C `ugenocided()`: the hero's role or her race is genocided.
    // C: polyself.c ugenocided
    pub(crate) fn ugenocided(&self) -> bool {
        let own = self.own_kinds().into_iter().flatten();
        own.into_iter().any(|m| self.is_genod(m))
    }

    /// C `gu.urole.mnum` and `gu.urace.mnum`: the hero's role and her race as
    /// species.
    pub(crate) fn own_kinds(&self) -> [Option<Mndx>; 2] {
        let race = race_stats(self.hero_race).noun;
        let race = self.ruleset.monster(race).and_then(|d| d.id);
        let race = race.map(|id| usize::from(id.0));
        let role = self.role_id.map(|_| self.hero.umonster);
        [role, race]
    }

    /// C `uunstick`: she no longer holds the monster she held.
    // C: polyself.c uunstick
    pub(crate) fn uunstick(&mut self, events: &mut Vec<GameEvent>) {
        let Some(mtmp) = self.plight.ustuck else {
            return; // C impossible(): "uunstick: no ustuck?"
        };
        self.set_ustuck(None);
        let line = Messages::no_longer_in_clutches(&self.monster_view(mtmp), self.locale);
        say(events, &line);
    }

    /// C `skinback(silently)`: the scales a dragon's form took into its skin
    /// are armor again.
    // C: polyself.c skinback
    pub(crate) fn skinback(&mut self, silently: bool, events: &mut Vec<GameEvent>) {
        let Some(uskin) = self.worn.uskin else {
            return;
        };
        let old_light = self.arti_light_radius(uskin);
        if !silently {
            say(events, Messages::skin_returns(self.locale));
        }
        self.worn.uarm = Some(uskin);
        self.worn.uskin = None;
        // undo save/restore hack
        self.arena.items[uskin].obj.owornmask = WornMask::W_ARM.bits();
        if self.artifact_light(uskin) {
            self.maybe_adjust_light(uskin, old_light, events);
        }
    }

    /// C `check_strangling(on)`: a new form's neck meets the amulet of
    /// strangulation, or slips out of it.
    // C: polyself.c check_strangling
    pub(crate) fn check_strangling(&mut self, on: bool, events: &mut Vec<GameEvent>) {
        let can_be = self.can_be_strangled(self.player_id);
        let was_strangled = self.strangled();
        if !on {
            if was_strangled && !can_be {
                self.hero_props.get_mut(Prop::Strangled).intrinsic = 0;
                say(events, Messages::no_longer_strangled(self.locale));
            }
            return;
        }
        // when Strangled is already set, polymorphing from one vulnerable
        // form into another causes the counter to be reset
        let uamul = self.worn.uamul;
        let choker = uamul.filter(|&a| self.otyp(a) == Some(K::AMULET_OF_STRANGULATION));
        let Some(uamul) = choker.filter(|_| can_be) else {
            return;
        };
        self.hero_props.get_mut(Prop::Strangled).intrinsic = STRANGLE_TURNS & TIMEOUT;
        let neck = self.body_part(self.player_id, Part::Neck);
        let amulet = self.simpleonames(uamul);
        let line = Messages::amulet_constricts(&amulet, was_strangled, neck, self.locale);
        say(events, &line);
        self.makeknown(K::AMULET_OF_STRANGULATION);
    }

    /// C `can_be_strangled(mon)`: a head, and a mind or a breath to lose.
    // C: mondata.c can_be_strangled
    pub(crate) fn can_be_strangled(&self, mon: nethacked_arena::ActorId) -> bool {
        let Some(ptr) = self.mdat(mon) else {
            return mon == self.player_id; // a hero of no known role has a neck
        };
        if !has_head(ptr) {
            return false;
        }
        let nonbreathing = if mon == self.player_id {
            self.breathless()
        } else {
            let mamul = self.which_armor(mon, WornMask::W_AMUL);
            nethacked_data::mondata::breathless(ptr)
                || self.otyp(mamul) == Some(K::AMULET_OF_MAGICAL_BREATHING)
        };
        !mindless(ptr) || !nonbreathing
    }
}
