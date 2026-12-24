//! No line tells what an object is before the hero knows it. Since the looks
//! are shuffled (C `o_init.c`), an object of a type she has not discovered is
//! named by its look: "a milky potion". Every type with a look of its own
//! goes through every action that takes an object, each time in a fresh copy
//! of one world, and no line may hold the true name of a type the hero did
//! not know when the action began. The types that C names in the step that
//! discovers them are in [`TAUGHT`]: the events do not tell which line the
//! discovery came before, so each was compared with C by hand.

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_data::ItemKindId as K;
use nethacked_sim::{ActionAst, Buc, Coord, Direction, SimulationWorld, Tile};
use nethacked_types::{Alignment, ItemClass, RingHand, WaterType};

#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{act, call_nothing, carry_spe, hero, index, lines};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// The lines that still hold a true name: the trial, the kind, and the card
/// or milestone that removes the line, or why it may stay.
const EXCEPTIONS: &[(&str, K, &str)] = &[
    // C potion.c H2Opotion_dip: NH_AMBER is the color of the glow
    (
        "dip",
        K::AMBER,
        "stays: \"Your yellowish brown gem glows amber.\"",
    ),
    // C do.c doaltarobj: NH_AMBER is the color of the flash
    (
        "drop on an altar",
        K::AMBER,
        "stays: \"There is an amber flash as a yellowish brown gem hits the altar.\"",
    ),
    // C read.c seffect_stinking_cloud: C names it, then asks where, then learns it
    (
        "read",
        K::SCR_STINKING_CLOUD,
        "stays: \"You have found a scroll of stinking cloud!\"",
    ),
];

/// The types that C itself names in the step that discovers them.
const TAUGHT: &[K] = &[
    // read.c seffect_genocide: "You have found a scroll of genocide!"; the
    // engine's own lines after it go in M7
    K::SCR_GENOCIDE,
    // spell.c deadbook: "You turn the pages of the Book of the Dead...",
    // then makeknown
    K::SPE_BOOK_OF_THE_DEAD,
    // do_wear.c Amulet_on: makeknown, then on_msg
    K::AMULET_OF_CHANGE,
    K::AMULET_OF_FLYING,
    K::AMULET_OF_GUARDING,
    K::AMULET_OF_STRANGULATION,
    // do_wear.c Ring_on: learnring, then on_msg
    K::RIN_ADORNMENT,
    K::RIN_GAIN_CONSTITUTION,
    K::RIN_GAIN_STRENGTH,
    K::RIN_INVISIBILITY,
    K::RIN_LEVITATION,
    K::RIN_PROTECTION,
    K::RIN_STEALTH,
    // do_wear.c Cloak_on: makeknown, then on_msg
    K::CLOAK_OF_DISPLACEMENT,
    K::CLOAK_OF_INVISIBILITY,
    K::CLOAK_OF_PROTECTION,
    K::ELVEN_CLOAK,
];

/// The object of one trial in its own copy of the world.
struct Trial {
    w: SimulationWorld,
    obj: ItemId,
    kind: K,
    /// The true name of `kind`, in lower case.
    name: String,
    leaks: Vec<String>,
}

impl Trial {
    /// One action, and what it said of a type unknown before it; the engine
    /// may ask to call the type, and the hero calls it nothing.
    fn step(&mut self, action: ActionAst) {
        self.hear(|w| act(w, action));
        if let Some(question) = self.w.pending_question() {
            self.hear(|_| vec![question.text]);
        }
        self.hear(|w| lines(&call_nothing(w)));
    }

    /// The lines `say` gives.
    fn hear(&mut self, say: impl FnOnce(&mut SimulationWorld) -> Vec<String>) {
        let known = self.w.oc_name_known(self.kind);
        for line in say(&mut self.w) {
            let lower = line.to_lowercase();
            let taught = self.w.oc_name_known(self.kind) && TAUGHT.contains(&self.kind);
            let own = !known && !taught && says(&lower, &self.name);
            if own || says(&lower, "sack") && !self.w.oc_name_known(K::SACK) {
                self.leaks.push(line);
            }
        }
    }

    /// One action on the object, by its index in the pack.
    fn on(&mut self, action: impl Fn(usize) -> ActionAst) {
        let pack = self.w.arena.items_carried_by(self.w.player_id);
        if pack.contains(&self.obj) {
            let item = index(&self.w, self.obj);
            self.step(action(item));
        }
        while self.w.dressing().is_some() {
            self.step(ActionAst::Wait);
        }
    }

    /// Reads a new scroll of `kind`.
    fn read_scroll(&mut self, kind: K, buc: Buc) {
        let scroll = self.carry(kind, buc);
        let item = index(&self.w, scroll);
        // its own name is the trial of the scroll, not of this object
        self.w.makeknown(kind);
        self.step(ActionAst::Read(item));
    }

    /// Another object in the pack.
    fn carry(&mut self, kind: K, buc: Buc) -> ItemId {
        carry_spe(&mut self.w, kind, buc, 0)
    }

    /// Something to hit, two steps east.
    fn target(&mut self) {
        let at = Coord::new_unchecked(12, 5);
        self.w.spawn_monster_by_name("newt", at).unwrap();
    }
}

/// Whether `line` holds `name` as whole words ("ya" is an arrow).
fn says(line: &str, name: &str) -> bool {
    line.match_indices(name).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + name.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

fn zap(item: usize) -> ActionAst {
    ActionAst::ZapSelectedWand {
        item_index: item as u32,
        expected_item: None,
        dir: Direction::East,
        energy: 0,
    }
}

fn throw(item: usize) -> ActionAst {
    ActionAst::Throw {
        item,
        count: None,
        shotlimit: None,
        dir: Some(Direction::East),
    }
}

/// The hero stands on an altar.
fn altar(t: &mut Trial) {
    let align = Alignment::Neutral;
    let here = t.w.hero_coord();
    t.w.level.set_tile(here, Tile::altar(align));
}

fn put_on(item: usize) -> ActionAst {
    let hand = Some(RingHand::Left);
    ActionAst::PutOn { item, hand }
}

fn dip(t: &mut Trial, into_water: WaterType) {
    let buc = match into_water {
        WaterType::Holy => Buc::Blessed,
        WaterType::Unholy => Buc::Cursed,
        WaterType::Plain => Buc::Uncursed,
    };
    let water = t.carry(K::POT_WATER, buc);
    let potion = Some(index(&t.w, water));
    t.on(|item| ActionAst::Dip {
        item_index: Some(item),
        potion,
    });
}

/// The object goes into a sack and out, then a sack's dagger into it.
fn container(t: &mut Trial) {
    let sack = t.carry(K::SACK, Buc::Uncursed);
    let container_index = index(&t.w, sack);
    t.on(|item_index| ActionAst::PutInContainer {
        item_index,
        container_index,
    });
    let container_index = index(&t.w, sack);
    t.step(ActionAst::TakeFromContainer {
        container_index,
        item_index: 0,
    });
    let dagger = t.carry(K::DAGGER, Buc::Uncursed);
    let item_index = index(&t.w, dagger);
    t.on(|container_index| ActionAst::PutInContainer {
        item_index,
        container_index,
    });
    t.on(|container_index| ActionAst::TakeFromContainer {
        container_index,
        item_index: 0,
    });
}

/// A trial's name and what it does.
type Action = (&'static str, fn(&mut Trial));

/// Where a blessing or a curse changes the lines.
const USING: &[Action] = &[
    ("read", |t| t.on(ActionAst::Read)),
    ("quaff", |t| t.on(|i| ActionAst::Quaff(Some(i)))),
    ("zap", |t| {
        t.target();
        t.on(zap);
    }),
    ("zap when spent", |t| {
        t.w.arena.items[t.obj].enchantment = -1;
        t.on(zap);
    }),
    ("put on", |t| {
        t.on(put_on);
        t.on(ActionAst::TakeOff);
    }),
    ("wear", |t| {
        t.on(ActionAst::Wear);
        t.on(ActionAst::TakeOff);
    }),
    ("drop on an altar", |t| {
        altar(t);
        t.on(ActionAst::Drop);
        t.step(ActionAst::PickUp);
    }),
];

const HANDLING: &[Action] = &[
    ("pick up some", |t| {
        t.on(ActionAst::Drop);
        t.step(ActionAst::PickUpSome {
            picks: vec![(0, 0)],
        });
    }),
    ("pick up a heavy load", |t| {
        t.on(ActionAst::Drop);
        t.w.progress.attr_base[0] = 3; // C A_STR
        t.w.arena.items[t.obj].weight = 700;
        t.step(ActionAst::PickUp);
        t.step(ActionAst::Answer(nethacked_core::Reply::Yes));
    }),
    ("adjust", |t| {
        t.step(ActionAst::Adjust {
            from: t.w.inv_letter(t.obj),
            to: 'Q',
            count: None,
        });
    }),
    ("wield", |t| {
        t.on(ActionAst::Wield);
        t.on(ActionAst::Drop);
        t.step(ActionAst::WieldHands);
    }),
    ("quiver", |t| {
        t.step(ActionAst::Quiver(t.obj));
        t.step(ActionAst::Fire(Direction::East));
    }),
    ("throw", |t| {
        t.target();
        t.on(throw);
    }),
    ("container", container),
    ("drop and pick up", |t| {
        t.on(ActionAst::Drop);
        t.step(ActionAst::PickUp);
    }),
    ("eat", |t| t.on(ActionAst::Eat)),
    ("identify menu", |t| {
        // something else to choose from, so that she is asked
        t.carry(K::DAGGER, Buc::Uncursed);
        t.read_scroll(K::SCR_IDENTIFY, Buc::Cursed);
        let question = t.w.pending_question().unwrap();
        t.hear(|_| question.rows.into_iter().map(|row| row.text).collect());
        t.step(ActionAst::Answer(Reply::Quit));
    }),
    ("gift to a unicorn", |t| {
        let at = Coord::new_unchecked(11, 5);
        t.w.spawn_monster_by_name("gray unicorn", at).unwrap();
        t.on(throw);
    }),
    ("call and name", |t| {
        let questions = [
            t.w.docall_prompt(t.obj),
            t.w.do_oname_prompt(t.obj).ok(),
            t.w.rename_disco_prompt(t.kind.obj_index()),
        ];
        t.hear(|_| questions.into_iter().flatten().collect());
        let name = || "thing".to_string();
        t.on(|item| ActionAst::CallType { item, name: name() });
        t.on(|item| ActionAst::NameItem { item, name: name() });
        // it has a name now: the question holds the look no more
        t.on(|item| ActionAst::CallType {
            item,
            name: String::new(),
        });
    }),
    ("call on the floor", |t| {
        t.on(ActionAst::Drop);
        let question = t.w.namefloorobj_prompt(None);
        t.hear(|_| question.into_iter().collect());
        t.step(ActionAst::CallFloor {
            name: String::new(),
            at: None,
        });
        let rows = t.w.callable_discoveries();
        t.hear(|_| rows.iter().map(|row| row.text().to_string()).collect());
    }),
];

const CHANGING: &[Action] = &[
    ("dip", |t| dip(t, WaterType::Plain)),
    ("dip in holy water", |t| dip(t, WaterType::Holy)),
    ("dip in unholy water", |t| dip(t, WaterType::Unholy)),
    ("rub", |t| t.on(ActionAst::Rub)),
    ("apply", |t| {
        t.on(ActionAst::Apply);
        t.on(ActionAst::Apply);
    }),
    ("sacrifice", |t| {
        altar(t);
        t.on(ActionAst::Sacrifice);
    }),
    ("enchant weapon", |t| {
        t.on(ActionAst::Wield);
        t.read_scroll(K::SCR_ENCHANT_WEAPON, Buc::Uncursed);
    }),
    ("enchant armor", |t| {
        t.on(ActionAst::Wear);
        t.read_scroll(K::SCR_ENCHANT_ARMOR, Buc::Uncursed);
    }),
    ("charge", |t| {
        t.read_scroll(K::SCR_CHARGING, Buc::Blessed);
        let letter = t.w.inv_letter(t.obj).to_string();
        t.step(ActionAst::Answer(Reply::Text(letter)));
    }),
];

/// The types the hero must recognize by their look, and their true names.
fn looks(w: &SimulationWorld) -> Vec<(K, String)> {
    let shown = |kind: K| {
        let name = w.ruleset.item_by_id(kind)?.name.to_lowercase();
        let look = w.oc_descr(kind)?.to_lowercase();
        // the Amulet of Yendor looks like itself
        Some((kind, name)).filter(|(_, name)| !look.contains(name.as_str()))
    };
    let of_c = |kind: &K| !format!("{kind:?}").starts_with("ART_");
    K::all().filter(of_c).filter_map(shown).collect()
}

/// The enchantment or the charges of an object of `class`.
fn spe(class: ItemClass, buc: Buc) -> i8 {
    match (class, buc) {
        (ItemClass::Wand, _) => 3,
        (ItemClass::Ring, Buc::Cursed) => -2,
        (ItemClass::Ring, _) => 2,
        _ => 0,
    }
}

/// Runs `actions` on every unknown type of each blessing in `bucs`.
fn try_all(actions: &[Action], bucs: &[Buc]) {
    let world = hero();
    let unknown = looks(&world).into_iter();
    let unknown = unknown.filter(|(kind, _)| !world.oc_name_known(*kind));
    let mut leaks = Vec::new();
    for (kind, name) in unknown {
        let class = world.ruleset.item_by_id(kind).unwrap().class;
        for (buc, (action, run)) in bucs
            .iter()
            .flat_map(|b| actions.iter().map(move |a| (*b, a)))
        {
            let mut w = world.clone();
            let obj = carry_spe(&mut w, kind, buc, spe(class, buc));
            let name = name.clone();
            let mut t = Trial {
                w,
                obj,
                kind,
                name,
                leaks: Vec::new(),
            };
            run(&mut t);
            let excepted = |(a, k, _): &(&str, K, &str)| a == action && *k == kind;
            if !t.leaks.is_empty() && !EXCEPTIONS.iter().any(excepted) {
                leaks.push(format!("{action} {kind:?}: {:?}", t.leaks));
            }
        }
    }
    assert!(
        leaks.is_empty(),
        "{} leaks\n{}",
        leaks.len(),
        leaks.join("\n")
    );
}

const ANY_BUC: [Buc; 3] = [Buc::Uncursed, Buc::Blessed, Buc::Cursed];

#[test]
fn using_an_unknown_object_names_its_look() {
    try_all(USING, &ANY_BUC);
}

#[test]
fn handling_an_unknown_object_names_its_look() {
    try_all(HANDLING, &[Buc::Uncursed]);
}

#[test]
fn changing_an_unknown_object_names_its_look() {
    try_all(CHANGING, &[Buc::Uncursed]);
}
