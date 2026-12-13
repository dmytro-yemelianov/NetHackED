use nethacked_sim::oracle::{self, *};

#[test]
fn scratch_walk_room() {
    let t = oracle::load("walk-room");
    let (w, skipped) = world_with_skipped(&t);
    println!("{skipped:#?}");
    for line in block_of(&w).iter().filter(|l| !l.starts_with("level row")) {
        println!("{}", &line[..line.len().min(300)]);
    }
    let r = replay_calls(&t, "onscary", stub_call("onscary"));
    println!("{}", r.summary());
    let r = replay_calls(&t, "mfndpos", stub_call("mfndpos"));
    println!("{}", r.summary());
    let r = replay_turns(&t);
    println!("{}", r.summary());
}
