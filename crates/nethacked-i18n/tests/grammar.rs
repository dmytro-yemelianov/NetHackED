//! C's English grammar (`objnam.c`): the table recorded from C
//! (`tests/oracle/grammar/cases.jsonl`) and the branches the table does not reach.

use nethacked_i18n::grammar::{
    an, cap_an, cap_the, just_an, makeplural, makesingular, otense, the, vtense,
};

/// Runs `port` over every row of the table for C function `name`. There are 1,648
/// rows for each function and none is skipped.
fn replay(name: &str, port: fn(&str) -> String) {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/oracle/grammar/cases.jsonl"
    );
    let text = std::fs::read_to_string(path).expect("cases.jsonl");
    let (mut rows, mut wrong) = (0, Vec::new());
    for line in text.lines() {
        let v: serde_json::Value = serde_json::from_str(line).expect("case");
        if v["fn"] != name {
            continue;
        }
        rows += 1;
        let arg = v["args"][0].as_str().expect("arg");
        let (want, got) = (v["ok"].as_str().expect("ok"), port(arg));
        if got != want {
            wrong.push(format!("{name}({arg:?}) = {got:?}, C has {want:?}"));
        }
    }
    // the oracle adds rows for `makesingular` only (GR0 R12)
    let recorded = if name == "makesingular" { 4497 } else { 1648 };
    assert_eq!(rows, recorded, "rows of {name}");
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn an_matches_recorded_c() {
    replay("an", an);
    replay("an", nethacked_i18n::an);
}

// C: objnam.c just_an, an, An: each branch, beyond the table.
#[test]
fn an_beyond_the_table() {
    for (s, want) in [
        ("", "an []"),
        ("x", "an x"),
        ("u", "a u"),
        ("F sharp", "an F sharp"),
        ("the One Ring", "the One Ring"),
        ("Molten Lava", "Molten Lava"),
        ("ice", "ice"),
        ("ice box", "an ice box"),
        ("one-eyed newt", "a one-eyed newt"),
        ("one", "a one"),
        ("oner", "an oner"),
        ("eucalyptus leaf", "a eucalyptus leaf"),
        ("Ukulele", "a Ukulele"),
        ("useful tool", "a useful tool"),
        ("xylophone", "an xylophone"),
        ("xenon", "a xenon"),
    ] {
        assert_eq!(an(s), want);
    }
    assert_eq!(just_an("iron bars"), "");
    assert_eq!(cap_an("orc"), "An orc");
    assert_eq!(cap_an("iron bars"), "Iron bars");
}

// C: objnam.c the, The; rumors.c CapitalMon
#[test]
fn the_takes_each_branch() {
    for (s, want) in [
        ("", "the []"),
        // already there: only its first letter changes
        ("The Orb of Fate", "the Orb of Fate"),
        ("THE orb", "tHE orb"),
        ("dagger", "the dagger"),
        ("+1 Sting", "the +1 Sting"),
        // CapitalMon, full words only
        ("Elvenking", "the Elvenking"),
        ("Kop Sergeant", "the Kop Sergeant"),
        ("Angel corpse", "the Angel corpse"),
        ("Archon's corpse", "the Archon's corpse"),
        ("Angela", "Angela"),
        ("elvenkings", "the elvenkings"),
        // a capitalized adjective, unless there is an apostrophe
        ("Hawaiian shirt", "the Hawaiian shirt"),
        ("Foo-bar", "the Foo-bar"),
        ("Medusa's corpse", "Medusa's corpse"),
        // a proper name
        ("Excalibur", "Excalibur"),
        ("Vorpal Blade", "Vorpal Blade"),
        ("Foo-Bar", "Foo-Bar"),
        // "of", but not inside a user-given name
        ("Amulet of Yendor", "the Amulet of Yendor"),
        ("Ring of X named Bob", "the Ring of X named Bob"),
        ("Ring named Lord of Rings", "Ring named Lord of Rings"),
        ("Ring called Lord of Rings", "Ring called Lord of Rings"),
        ("Ring called A of B named C", "Ring called A of B named C"),
        (
            "Platinum Yendorian Express Card",
            "the Platinum Yendorian Express Card",
        ),
        (
            "Foo named Platinum Yendorian Express Card",
            "Foo named Platinum Yendorian Express Card",
        ),
    ] {
        assert_eq!(the(s), want);
    }
    assert_eq!(cap_the("dagger"), "The dagger");
    assert_eq!(cap_the("the dagger"), "The dagger");
    assert_eq!(cap_the("Excalibur"), "Excalibur");
}

// C: objnam.c vtense, the subject
#[test]
fn vtense_reads_the_number_of_its_subject() {
    let plural = [
        "boots",
        "boots of speed",
        "scrolls labeled FOO",
        "rings called x",
        "arrows named y",
        "arrows from below",
        " of boots",
        "teeth",
        "FEET",
        "mycelia",
        "algae",
        "they",
        "You",
    ];
    for subj in plural {
        assert_eq!(vtense(Some(subj), "glow"), "glow", "{subj}");
    }
    let singular = [
        "",
        "a pair of boots",
        "An arrows",
        "pair of boots",
        "scroll labeled FOOS",
        "dagger",
        "lotus",
        "glass",
        "s",
        "erinys",
        "the invisible Erinys",
        "detect monsters",
        "he",
    ];
    for subj in singular {
        assert_eq!(vtense(Some(subj), "glow"), "glows", "{subj}");
    }
    // "erinys" only as a whole word
    assert_eq!(vtense(Some("xerinys"), "glow"), "glow");
}

// C: objnam.c vtense, its label sing; otense
#[test]
fn vtense_inflects_the_verb() {
    for (verb, want) in [
        ("are", "is"),
        ("ARE", "IS"),
        ("have", "has"),
        ("Have", "Has"),
        ("buzz", "buzzes"),
        ("fix", "fixes"),
        ("pass", "passes"),
        ("catch", "catches"),
        ("VANISH", "VANISHES"),
        ("laugh", "laughs"),
        ("do", "does"),
        ("echo", "echos"),
        ("fly", "flies"),
        ("play", "plays"),
        ("glow", "glows"),
    ] {
        assert_eq!(vtense(None, verb), want);
        assert_eq!(otense(false, verb), want);
        assert_eq!(otense(true, verb), verb);
    }
}

#[test]
fn makeplural_matches_recorded_c() {
    replay("makeplural", makeplural);
    replay("makeplural", nethacked_i18n::makeplural);
}

#[test]
fn makesingular_matches_recorded_c() {
    replay("makesingular", makesingular);
}

// C: objnam.c makeplural, singplur_lookup, badman, ch_ksound
#[test]
fn makeplural_beyond_the_table() {
    for (s, want) in [
        ("", "s"),
        ("  dagger", "daggers"),
        ("he", "they"),
        ("It", "They"),
        ("her", "them"),
        ("HIS", "Their"),
        ("pair of boots", "pair of boots"),
        ("slice", "slices"),
        ("slice of cake", "slices of cake"),
        ("mongoose", "mongooses"),
        ("hovercraft", "hovercraft"),
        ("musk ox", "musk oxes"),
        ("muskox", "muskoxen"),
        ("K", "K's"),
        ("F-16", "F-16's"),
        ("ya", "ya"),
        ("big ya", "big ya"),
        ("papaya", "papayas"),
        ("KNIFE", "KNIVES"),
        ("caveman", "cavemen"),
        ("shaman", "shamans"),
        ("nerf", "nerfs"),
        ("wolf", "wolves"),
        ("elf mummy named Bo", "elf mummies named Bo"),
        ("cliff", "cliffs"),
        ("mycelium", "mycelia"),
        ("vertebra", "vertebrae"),
        ("wumpus", "wumpuses"),
        ("pus", "puses"),
        ("bus", "buses"),
        ("basis", "bases"),
        ("gateau", "gateaux"),
        ("bureau", "bureaus"),
        ("matzoh", "matzot"),
        ("Matza", "Matzot"),
        ("codex", "codices"),
        ("index", "indexes"),
        ("stomach", "stomachs"),
        ("leech", "leeches"),
        ("tomato", "tomatoes"),
        ("dingo", "dingoes"),
        ("ruby", "rubies"),
        ("key", "keys"),
    ] {
        assert_eq!(makeplural(s), want, "{s:?}");
    }
}

// C: objnam.c makesingular, singplur_lookup, badman
#[test]
fn makesingular_beyond_the_table() {
    for (s, want) in [
        ("", ""),
        ("  daggers", "dagger"),
        ("They", "It"),
        ("them", "it"),
        ("their", "its"),
        ("slice", "slice"),
        ("cookies", "cookie"),
        ("2 pies", "2 pie"),
        ("harpies", "harpy"),
        ("genies", "genie"),
        ("progenies", "progeny"),
        ("zombies", "zombie"),
        ("valkyries", "valkyrie"),
        ("wolves of doom", "wolf of doom"),
        ("cloves of garlic", "clove of garlic"),
        ("nerves", "nerve"),
        ("wumpuses", "wumpus"),
        ("nurses", "nurse"),
        ("tomatoes", "tomato"),
        ("dingoes", "dingo"),
        ("lotus", "lotus"),
        ("hezrous", "hezrou"),
        ("glass", "glass"),
        ("lens", "lens"),
        ("big lens", "big lens"),
        ("CAVEMEN", "CAVEMAN"),
        ("specimen", "specimen"),
        ("matzot", "matzo"),
        ("algae", "alga"),
        ("gateaux", "gateau"),
        ("mycelia", "mycelium"),
        ("militia", "militia"),
        ("knives", "knife"),
    ] {
        assert_eq!(makesingular(s), want, "{s:?}");
    }
}

// The callers pass names of any script; C works on bytes.
#[test]
fn grammar_takes_other_scripts() {
    for f in [an, the, makeplural, makesingular] {
        assert!(f("кинджал").contains("кинджал"));
        assert!(f("ґman").contains('ґ'));
    }
    assert_eq!(vtense(Some("стрілиs"), "glow"), "glow");
}
