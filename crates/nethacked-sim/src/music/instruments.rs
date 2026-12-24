//! What each instrument does when the hero improvises on it (the switch of
//! music.c `do_improvisation`).

use nethacked_arena::ItemId;
use nethacked_data::{DamageType, ItemKindId as K, Prop};
use nethacked_i18n::{Messages, Riff, ShakenPlace};
use nethacked_types::{COLNO, ROWNO};

use super::improvise::Improvised;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::progress::A_DEX;
use crate::question::Aim;
use crate::ray::bz_ofs_ad;
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// Plays the instrument that C's `itmp` is; whether it took time.
    // C: music.c do_improvisation
    pub(super) fn plays(&mut self, play: Improvised, events: &mut Vec<GameEvent>) -> bool {
        match play.kind {
            K::MAGIC_FLUTE => self.plays_magic_flute(play, events),
            K::WOODEN_FLUTE => self.plays_wooden_flute(play, events),
            K::FIRE_HORN | K::FROST_HORN => {
                self.consume_obj_charge(play.instr, true, events);
                let prompt = Messages::in_what_direction(self.locale);
                self.ask_direction(prompt.into(), play.instr, Aim::Horn);
                return false; // horn_aimed goes on
            }
            K::TOOLED_HORN => self.plays_tooled_horn(play, events),
            K::BUGLE => self.plays_bugle(play, events),
            K::MAGIC_HARP => self.plays_magic_harp(play, events),
            K::WOODEN_HARP => self.plays_wooden_harp(play, events),
            K::DRUM_OF_EARTHQUAKE => self.plays_quake_drum(play, events),
            K::LEATHER_DRUM => self.plays_leather_drum(play, events),
            _ => return false, // C's impossible()
        }
        true
    }

    /// Makes monsters fall asleep.
    // C: music.c do_improvisation
    fn plays_magic_flute(&mut self, play: Improvised, events: &mut Vec<GameEvent>) {
        self.consume_obj_charge(play.instr, true, events);
        let (deaf, hallu) = (self.deaf(), self.hallucination());
        say(
            events,
            &Messages::soft_music(deaf, hallu, play.same, self.locale),
        );
        self.put_monsters_to_sleep(self.hero_level() as i64 * 5, events);
        self.exercise(Attr::Dex, true, events);
    }

    /// Whether a wooden flute or harp charms.
    // C: music.c do_improvisation
    fn plays_with_skill(&mut self, play: Improvised) -> bool {
        let dex = self.hero_attr(A_DEX).max(1) as u32;
        let skill = i64::from(self.rn2(dex)) + self.hero_level() as i64;
        play.do_spec && skill > 25
    }

    /// May charm snakes.
    // C: music.c do_improvisation
    fn plays_wooden_flute(&mut self, play: Improvised, events: &mut Vec<GameEvent>) {
        let trills = self.plays_with_skill(play);
        let line = if self.deaf() {
            let (feels, name) = (self.you_feel(), self.yname_observe(play.instr));
            Messages::you_feel_flute(feels, &name, trills, self.locale)
        } else {
            let verb = if trills { "trill" } else { "toot" };
            let flute = self.tobjnam_en(play.instr, verb);
            Messages::flute_toots(&flute, trills, play.same, self.locale)
        };
        say(events, &line);
        if trills {
            self.charm_snakes(self.hero_level() as i64 * 3, events);
        }
        self.exercise(Attr::Dex, true, events);
    }

    /// `do_improvisation`'s fire and frost horns once `getdir` has answered,
    /// `None` for no direction. It takes her turn in any case.
    // C: music.c do_improvisation
    pub(crate) fn horn_aimed(
        &mut self,
        instr: ItemId,
        dir: Option<(i32, i32, i32)>,
        events: &mut Vec<GameEvent>,
    ) {
        let Some((dx, dy, dz)) = dir else {
            let horn = self.tobjnam_en(instr, "vibrate");
            say(events, &Messages::horn_vibrates(&horn, self.locale));
            return;
        };
        if (dx, dy, dz) == (0, 0, 0) {
            let damage = self.zapyourself(instr, true, events);
            let uhim = match self.poly_gender() {
                0 => "him",
                1 => "her",
                _ => "it",
            };
            let killer = Killer::by(format!("using a magical horn on {uhim}self"));
            // fire or frost damage
            if damage != 0 && self.losehp(damage, killer, events) {
                return;
            }
        } else {
            self.horn_blasts(instr, (dx, dy), events);
        }
        if let Some(kind) = self.otyp(instr) {
            self.makeknown(kind);
        }
    }

    /// The ray of a fire or a frost horn.
    // C: music.c do_improvisation
    fn horn_blasts(&mut self, instr: ItemId, dir: (i32, i32), events: &mut Vec<GameEvent>) {
        let ad = match self.otyp(instr) {
            Some(K::FROST_HORN) => DamageType::Cold,
            _ => DamageType::Fire,
        };
        let typ = bz_ofs_ad(ad).unwrap_or(0);
        if !self.blind() {
            let blast = self.flash_str(typ, false);
            say(
                events,
                &Messages::blasts_out_of_the_horn(&blast, self.locale),
            );
        }
        self.attack.current_wand = Some(instr);
        let nd = self.rn1(6, 6);
        self.ubuzz(typ, nd, dir, events);
        self.attack.current_wand = None;
    }

    /// C `ubuzz(type, nd)`: the hero's ray of `typ` with `nd` dice, from where
    /// she stands; `dir` is C's `u.dx` and `u.dy`, which the engine does not
    /// keep.
    // C: zap.c ubuzz
    pub(crate) fn ubuzz(
        &mut self,
        typ: i32,
        nd: i32,
        (dx, dy): (i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        let at = self.hero_coord();
        self.dobuzz(typ, nd, at, dx, dy, true, false, false, events);
    }

    /// Awakens or scares monsters.
    // C: music.c do_improvisation
    fn plays_tooled_horn(&mut self, play: Improvised, events: &mut Vec<GameEvent>) {
        let line = Messages::frightful_sound(self.deaf(), play.same, self.locale);
        say(events, &line);
        self.awaken_monsters(self.hero_level() as i64 * 30, events);
        self.exercise(Attr::Wis, false, events);
    }

    /// Awakens and attracts soldiers.
    // C: music.c do_improvisation
    fn plays_bugle(&mut self, play: Improvised, events: &mut Vec<GameEvent>) {
        let deaf = self.deaf();
        let name = match deaf {
            true => String::new(),
            false => self.yname_observe(play.instr),
        };
        let line = Messages::loud_noise(deaf, play.same, &name, self.locale);
        say(events, &line);
        self.awaken_soldiers(None, events);
        self.exercise(Attr::Wis, false, events);
    }

    /// Charms monsters.
    // C: music.c do_improvisation
    fn plays_magic_harp(&mut self, play: Improvised, events: &mut Vec<GameEvent>) {
        self.consume_obj_charge(play.instr, true, events);
        let line = if self.deaf() {
            Messages::you_feel_soothed(self.you_feel(), true, self.locale)
        } else {
            let harp = self.tobjnam_en(play.instr, "produce");
            Messages::attractive_music(&harp, play.same, self.locale)
        };
        say(events, &line);
        self.charm_monsters((self.hero_level() as i64 - 1) / 3 + 1, events);
        self.exercise(Attr::Dex, true, events);
    }

    /// May calm nymphs.
    // C: music.c do_improvisation
    fn plays_wooden_harp(&mut self, play: Improvised, events: &mut Vec<GameEvent>) {
        let lilting = self.plays_with_skill(play);
        let line = if self.deaf() {
            Messages::you_feel_soothed(self.you_feel(), false, self.locale)
        } else {
            let harp = self.yname2_observe(play.instr);
            Messages::harp_twangs(&harp, lilting, play.same, self.locale)
        };
        say(events, &line);
        if lilting {
            self.calm_nymphs(self.hero_level() as i64 * 3, events);
        }
        self.exercise(Attr::Dex, true, events);
    }

    /// Creates several pits.
    // C: music.c do_improvisation
    fn plays_quake_drum(&mut self, play: Improvised, events: &mut Vec<GameEvent>) {
        self.consume_obj_charge(play.instr, true, events);
        say(events, Messages::thunderous_rolling(self.locale));
        let place = self.generic_lvl_desc();
        say(events, &Messages::level_is_shaking(place, self.locale));
        self.do_earthquake((self.hero_level() as i32 - 1) / 3 + 1, events);
        if self.ending.game.is_some() {
            return;
        }
        // shake up monsters in a much larger radius...
        self.awaken_monsters((ROWNO * COLNO) as i64, events);
        self.makeknown(K::DRUM_OF_EARTHQUAKE);
    }

    /// C `generic_lvl_desc()`: what kind of place shakes.
    // C: music.c generic_lvl_desc
    fn generic_lvl_desc(&self) -> ShakenPlace {
        let (top, uz) = (&self.dungeon.topology, self.u_uz());
        if self.at_level(top.astral_level) {
            ShakenPlace::Astral
        } else if self.in_endgame() {
            ShakenPlace::Plane
        } else if self.is_sanctum() {
            ShakenPlace::Sanctum
        } else if uz.dnum == top.sokoban_dnum {
            ShakenPlace::Puzzle
        } else if self.In_V_tower(uz) {
            ShakenPlace::Tower
        } else {
            ShakenPlace::Dungeon
        }
    }

    /// Awakens monsters; an empty drum of earthquake is only good for a riff.
    // C: music.c do_improvisation
    fn plays_leather_drum(&mut self, play: Improvised, events: &mut Vec<GameEvent>) {
        if play.mundane {
            let riff = if self.rn2(2) != 0 {
                Riff::Butcher
            } else if self.rn2(2) != 0 {
                Riff::Manage
            } else {
                Riff::PullOff
            };
            let beat = self.rn2(Messages::BEATS);
            say(events, &Messages::plays_a_riff(riff, beat, self.locale));
        } else {
            let deaf = self.deaf();
            let line = Messages::deafening_row(deaf, play.same, self.locale);
            say(events, &line);
            if !deaf {
                let turns = self.rn1(20, 30);
                self.incr_itimeout(Prop::Deaf, turns);
            }
            self.exercise(Attr::Wis, false, events);
        }
        let reach = if play.mundane { 5 } else { 40 };
        self.awaken_monsters(self.hero_level() as i64 * reach, events);
    }

    /// `Tobjnam` with its verb; bare in Ukrainian, whose lines have their own.
    pub(crate) fn tobjnam_en(&mut self, id: ItemId, verb: &str) -> String {
        let verb = (self.locale == nethacked_types::Locale::En).then_some(verb);
        self.tobjnam_observe(id, verb)
    }
}
