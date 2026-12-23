use super::*;

const THREE: &str = "# scenario: door-open-07\n\
    # end-moves: 2\n\
    rng rnl(20)=16 @doopen_indir lock.c:904\n\
    msg The door resists!\n\
    msg\n\
    cmd yn l\n";

#[test]
fn parses_header_end_keys_draws_and_text() {
    let t = parse(THREE).unwrap();
    assert_eq!(t.header["scenario"], "door-open-07");
    assert_eq!(t.end["moves"], "2");
    let rnl = Draw {
        func: "rnl".into(),
        args: vec![20],
        result: 16,
        site: "doopen_indir lock.c:904".into(),
    };
    assert_eq!(rnl.file(), "lock.c");
    assert_eq!(draws(&t), [rnl]);
    assert_eq!(messages(&t), ["The door resists!", ""]);
    assert_eq!(t.events[3], TraceEvent::Cmd("yn l".into()));
}

#[test]
fn parses_two_argument_draws_and_rejects_unknown_lines() {
    let t = parse("rng d(2,6)=7 @dmgval weapon.c:283").unwrap();
    assert_eq!(draws(&t)[0].args, [2, 6]);
    assert!(parse("rng rn2(5)").is_err());
    assert!(parse("bogus").unwrap_err().contains("line 1"));
}

#[test]
fn parses_step_marks_draw_counts_and_probe_lines() {
    let t = parse(
        "step init_objects ident=2\nrng rn2(2)=1 @randomize_gem_colors o_init.c:89\n\
         step role_init ident=2\ndraws 12\n\
         probe type 5 name=\"long sword\" descr=\"\" quan=2\n",
    )
    .unwrap();
    assert_eq!(
        steps(&t),
        [
            ("init_objects".to_string(), 2),
            ("role_init".to_string(), 2)
        ]
    );
    assert_eq!(t.events[3], TraceEvent::Draws(12));
    let p = &probes(&t)[0];
    assert_eq!(probe_field(p, "name"), Some("long sword"));
    assert_eq!(probe_field(p, "descr"), Some(""));
    assert_eq!(probe_field(p, "quan"), Some("2"));
    assert_eq!(probe_field(p, "color"), None);
    assert!(parse("step init_objects").is_err());
    assert!(parse("draws many").is_err());
}

#[test]
fn parses_the_state_lines_of_the_monster_oracle() {
    let t = parse(
        "level dlvl=1 w=80 h=21\nsq 3 4 typ=23\nmon 5 species=13 x=3 y=4\n\
         mongone 5\nhero x=1 y=2\nvitals 13 born=1 died=0 flags=0\n\
         call makemon - ptr=13 x=0 y=0 mmflags=0x0\nposs 4,5 info=0\n\
         ret makemon 7\nret postmov -\n",
    )
    .unwrap();
    let tags: Vec<&str> = t
        .events
        .iter()
        .map(|e| match e {
            TraceEvent::State { tag, .. } => tag.as_str(),
            _ => "?",
        })
        .collect();
    assert_eq!(
        tags,
        ["level", "sq", "mon", "mongone", "hero", "vitals", "call", "poss", "ret", "ret"]
    );
    assert_eq!(
        t.events[6],
        TraceEvent::State {
            tag: "call".into(),
            text: "makemon - ptr=13 x=0 y=0 mmflags=0x0".into()
        }
    );
    assert!(parse("levelx 1").is_err());
}

#[test]
fn every_stored_trace_parses() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/oracle/traces");
    let mut n = 0;
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        if path.extension().is_some_and(|x| x == "trace") {
            let text = std::fs::read_to_string(&path).unwrap();
            parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            n += 1;
        }
    }
    assert!(n >= 60, "only {n} traces");
}

#[test]
fn a_startup_trace_marks_the_steps_of_newgame() {
    let t = load("startup-wizard-01");
    let names: Vec<String> = steps(&t).into_iter().map(|(n, _)| n).collect();
    assert_eq!(
        names,
        [
            "init_objects",
            "role_init",
            "init_dungeons",
            "init_artifacts",
            "u_init_misc",
            "mklev",
            "makedog",
            "u_init_inventory_attrs",
            "u_init_skills_discoveries"
        ]
    );
    // the kept steps keep their draws; the others give one count each
    let counts = t
        .events
        .iter()
        .filter(|e| matches!(e, TraceEvent::Draws(_)))
        .count();
    assert_eq!(counts, 6);
    assert!(draws(&t).iter().any(|d| d.site.starts_with("shuffle ")));
    // every type and the kit, as probe lines
    let probes = probes(&t);
    let types = probes.iter().filter(|p| p.starts_with("type ")).count();
    assert_eq!(types, 480);
    let pack = probes.iter().find(|p| p.starts_with("pack ")).unwrap();
    assert_eq!(probe_field(pack, "name"), Some("quarterstaff"));
}

#[test]
fn strength_reads_as_x_prints_it() {
    let got: Vec<i32> = ["3", "18", "18/03", "18/**", "19", "25"]
        .map(strength)
        .into();
    assert_eq!(got, [3, 18, 21, 118, 119, 125]);
}

#[test]
fn a_tape_returns_c_results_and_counts_down() {
    let mut w = SimulationWorld::new_with_seed(5);
    let t = parse("rng rnl(20)=16 @a lock.c:1\nrng rn2(19)=3 @b attrib.c:2").unwrap();
    w.attach_tape(draws(&t));
    assert_eq!(w.rnl(20), 16);
    assert_eq!(w.tape_left(), 1);
    assert_eq!(w.rn1(19, 10), 13);
    assert_eq!(w.tape_left(), 0);
}

#[test]
#[should_panic(expected = "C drew rnl(20)=16 at a lock.c:1")]
fn a_tape_panics_on_another_call() {
    let mut w = SimulationWorld::new_with_seed(5);
    w.attach_tape(draws(&parse("rng rnl(20)=16 @a lock.c:1").unwrap()));
    w.rn2(20);
}

#[test]
#[should_panic(expected = "C has no draw left")]
fn a_used_up_tape_panics() {
    let mut w = SimulationWorld::new_with_seed(5);
    w.attach_tape(Vec::new());
    w.rnd(6);
}

#[test]
fn the_sex_of_a_neuter_is_not_compared() {
    use nethacked_data::MonsterSpeciesId as M;
    let line = |species: M, female: i64| {
        let mut f = super::state::Fields::new();
        f.insert("species".into(), species.0.into());
        f.insert("female".into(), female.into());
        f
    };
    let diff = |m| super::monsters::compare_mon(&line(m, 0), &line(m, 1));
    assert!(diff(M::EARTH_ELEMENTAL).is_empty());
    assert_eq!(diff(M::HILL_ORC), ["female"]);
}

#[test]
fn a_draw_through_a_pointer_to_rn2_is_read_as_rn2() {
    let t = parse("rng RND(2834)=277 @? ?:0\n").unwrap();
    let d = &draws(&t)[0];
    assert_eq!((d.func.as_str(), d.args[0], d.result), ("rn2", 2834, 277));
}
