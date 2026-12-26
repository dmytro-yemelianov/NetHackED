//! A new world: the hero, her things and the first level.

use super::*;

/// The alignment record the role starts with.
fn initial_record(ruleset: &Ruleset, config: &CharacterConfig) -> i32 {
    ruleset
        .role(config.role)
        .map(|r| r.initial_alignment_record)
        .unwrap_or(INITIAL_ALIGNMENT_RECORD)
}

/// A game's seed and its random stream where the world takes it over: from the
/// start, or where the character's choice left it.
pub struct Stream {
    pub seed: u64,
    pub rng: ChaCha8Rng,
}

impl From<u64> for Stream {
    fn from(seed: u64) -> Self {
        let rng = ChaCha8Rng::seed_from_u64(seed);
        Stream { seed, rng }
    }
}

impl SimulationWorld {
    /// Initialize a new deterministic simulation world with a custom character configuration and ruleset.
    pub fn new_with_character_and_ruleset(
        stream: impl Into<Stream>,
        config: CharacterConfig,
        ruleset: Arc<Ruleset>,
        ruleset_ref: RulesetRef,
    ) -> Self {
        let (level, mut arena, stream) = blank_world(stream);
        let player_id = ruleset.spawn_player_character(&config, level.stairs_up, &mut arena);
        let mut sim = Self {
            alignment_record: initial_record(&ruleset, &config),
            objects: crate::obj_classes::ObjClasses::new(&ruleset),
            ruleset,
            ruleset_ref,
            levels: Vec::new(),
            current_branch: nethacked_types::BranchId::DungeonsOfDoom,
            stored_levels: Vec::new(),
            depth: 1,
            level,
            player_id,
            worn: Default::default(),
            scheduler: SchedulerState::new(12, 0),
            object_timers: crate::object_timers::ObjectTimerQueue::default(),
            player_gold: 0,
            player_nutrition: 900,
            uhs: nethacked_core::HungerState::Normal,
            player_pw: 0,
            player_max_pw: 0,
            spells: Default::default(),
            ball_chain: Default::default(),
            clock: Default::default(),
            zapping: Default::default(),
            gods: crate::gods::HeroGods::aligned(config.alignment),
            divine_protection: 0,
            priest_cheapskate: 0,
            player_luck: 0,
            hero: starting::starting_hero(&arena.actors[player_id]),
            locale: nethacked_types::Locale::En,
            arena,
            bones_storage: Vec::new(),
            water: Default::default(),
            vibrating_square: None,
            quest_state: nethacked_core::QuestState::default(),
            hero_race: config.race,
            mysterious_force_count: 0,
            role_id: Some(config.role),
            pantheon: None,
            rng: stream.rng,
            seed: stream.seed,
            event_log: Default::default(),
            max_event_log_len: Some(DEFAULT_MAX_EVENT_LOG_LEN),
            conducts: nethacked_types::ConductTracker::default(),
            progress: crate::progress::HeroProgress::default(),
            ending: crate::end::EndState::new(0),
            moveloop: Default::default(),
            hero_props: Default::default(),
            ident: default_ident(),
            lastinvnr: default_lastinvnr(),
            pickup_encumbrance: 0,
            pending: None,
            discosort: default_discosort(),
            births: Default::default(),
            mvflags: Default::default(),
            pack_mvflags: Default::default(),
            wish_history: Default::default(),
            migrating: Vec::new(),
            kickedloc: None,
            startingpet_mid: 0,
            preferred_pet: config.pettype,
            in_mklev: false,
            hero_rooms: HeroRooms::default(),
            move_ctx: MoveContext::default(),
            mklev_globals: MklevGlobals::default(),
            vision: Default::default(),
            fresh: Default::default(),
            plight: Default::default(),
            attack: Default::default(),
            marks: Default::default(),
            worms: Default::default(),
            stored_worms: Vec::new(),
            dungeon: Default::default(),
            lev_message: None,
            achieveo: Default::default(),
            making: None,
            carry: Default::default(),
            #[cfg(feature = "oracle")]
            replay: Default::default(),
        };
        sim.newgame(player_id, &config);
        sim
    }

    /// C `u_init_misc`: `u.umonnum = u.umonster = gu.urole.mnum`.
    // C: u_init.c:991
    fn init_umonster(&mut self) {
        let role = self.role_id;
        let def = role.and_then(|r| self.ruleset.original_monster_for_role(r));
        if let Some(mnum) = def.and_then(|d| d.id) {
            let mnum = usize::from(mnum.0);
            (self.hero.umonster, self.hero.umonnum) = (mnum, mnum);
        }
    }

    /// What follows the empty world: the first level, the pet and the hero's things.
    // C: allmain.c newgame
    fn newgame(&mut self, player_id: ActorId, config: &CharacterConfig) {
        self.role_init();
        self.init_umonster();
        self.newgame_level(player_id);
        self.scheduler.turn = 0; // C's moves until u_init_role (u_init.c:645)
        self.makedog(config.pettype, &mut Vec::new()); // C allmain.c:814
        self.scheduler.turn = 1;
        self.u_init_inventory_attrs();
        self.u_init_skills_discoveries();
        self.newgame_end();
        self.moveloop_preamble();
    }

    /// The first level: `mklev` with the hero nowhere, then her on the stairs, their monster beside.
    // C: allmain.c newgame
    fn newgame_level(&mut self, player_id: ActorId) {
        self.init_objects(); // C allmain.c:783
        self.role_init_draws(); // C allmain.c:788
        self.init_dungeons(); // C allmain.c:789
        self.init_artifacts();
        self.u_init_misc(); // C allmain.c:794, before mklev
        self.arena.actors[player_id].coord = Coord::new_unchecked(0, 0);
        self.mklev(&mut Vec::new());
        self.levels = vec![self.level.clone()];
        let mut events = Vec::new();
        self.u_on_upstairs(&mut events);
        let (here, there) = (self.hero_coord(), self.hero_coord());
        events.extend(self.check_special_room(false, here, there));
        if let Some(mon) = self.mon_at(self.hero_coord()) {
            self.mnexto(mon, crate::mtravel::RLOC_NOMSG, &mut events);
        }
        self.record_events(&events);
    }

    /// Initialize a new deterministic simulation world with a custom character configuration.
    pub fn new_with_character(seed: u64, config: CharacterConfig) -> Self {
        Self::new_with_character_and_ruleset(
            seed,
            config,
            Ruleset::vanilla(),
            RulesetRef::vanilla(),
        )
    }
}

/// The empty level and arena a new game starts on, with its stream.
fn blank_world(stream: impl Into<Stream>) -> (DungeonLevel, EntityArena, Stream) {
    (DungeonLevel::default(), EntityArena::new(), stream.into())
}
