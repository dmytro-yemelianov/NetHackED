//! The APIs and the dungeon: a level by its name, the status line, the
//! overview, the level's own name and the depth that is told.

use nethacked_agent::bones::{
    create_bones_router, load_remote_bones_for_current_depth, sync_bones_on_death, BonesClient,
    GraveyardState,
};
use nethacked_agent::{AgentSession, Answer, Command, PromptKind, Reply};
use nethacked_data::{CharacterConfig, RoleId};
use nethacked_sim::{EndHow, Killer};
use nethacked_types::BranchId;
use serde_json::json;

fn dev() -> AgentSession {
    let mut s = AgentSession::new(1).expect("session");
    s.set_dev(true);
    s
}

fn goto(s: &mut AgentSession, name: &str) {
    s.stage(&json!({ "goto": name }).to_string()).expect(name);
}

#[test]
fn a_stage_takes_a_level_by_its_name() {
    let mut s = dev();
    goto(&mut s, "oracle");
    assert_eq!(s.world().current_branch, BranchId::DungeonsOfDoom);
    assert!((5..=9).contains(&s.world().shown_level()));
    // the first level of a dungeon, by the dungeon's name
    goto(&mut s, "the Gnomish Mines");
    assert_eq!(s.world().current_branch, BranchId::GnomishMines);
    goto(&mut s, "castle");
    assert_eq!(s.world().current_branch, BranchId::DungeonsOfDoom);
}

#[test]
fn a_stage_refuses_a_level_before_anything_changes() {
    let mut s = dev();
    let at = s.world().u_uz();
    let dagger = s.world().invent().len();
    for stage in [
        json!({"goto": "nowhere", "items": [{"name": "dagger"}]}),
        json!({"goto": "astral"}),
        json!({"goto": "oracle", "room": {"vault": {}}}),
    ] {
        assert!(s.stage(&stage.to_string()).is_err(), "{stage}");
    }
    assert_eq!(s.world().u_uz(), at);
    assert_eq!(s.world().invent().len(), dagger);
}

#[test]
fn the_depth_told_is_the_one_c_shows() {
    let mut s = dev();
    // Mines 1 is deeper than the number in its branch
    goto(&mut s, "Gnomish Mines");
    let shown = s.world().shown_level();
    assert!(shown > 1);
    assert_eq!(s.get_observation().depth, shown);
    // the Quest shows the number in it
    goto(&mut s, "The Quest");
    assert_eq!(s.get_observation().depth, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_bones_server_files_a_grave_by_the_depth() {
    let state = std::sync::Arc::new(std::sync::Mutex::new(GraveyardState::default()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, create_bones_router(state))
            .await
            .unwrap();
    });
    let client = BonesClient::new(&format!("127.0.0.1:{}", addr.port()));
    // two dungeons' first levels would share the number in the branch
    let mut s = dev();
    goto(&mut s, "Gnomish Mines");
    s.world_mut().depth = 2;
    let depth = s.world().depth(s.world().u_uz());
    assert_ne!(depth, 2);
    let grave = sync_bones_on_death(s.world_mut(), &client, "hill orc").expect("upload");
    assert_eq!(grave.expect("a bones level").depth, depth as u32);
    let found = load_remote_bones_for_current_depth(s.world_mut(), &client).expect("fetch");
    assert!(found.is_some(), "the grave of this level is found again");
    assert!(s.world().bones_storage.iter().all(|b| b.depth == 2));
}

/// A dev game with the hero on `name`, the Amulet in her pack.
fn with_amulet_on(name: &str) -> AgentSession {
    let mut s = dev();
    let stage = json!({"goto": name, "items": [{"name": "Amulet of Yendor"}]});
    s.stage(&stage.to_string()).expect(name);
    s
}

#[test]
fn the_status_line_names_the_level_as_c_does() {
    let mut s = dev();
    goto(&mut s, "The Quest");
    assert_eq!(s.status().dlvl, "Home 1");
    goto(&mut s, "Gnomish Mines");
    let depth = s.world().shown_level();
    assert_eq!(s.status().dlvl, format!("Dlvl:{depth}"));
    goto(&mut s, "Fort Ludios");
    assert_eq!(s.status().dlvl, "Fort Ludios");
    assert_eq!(with_amulet_on("earth").status().dlvl, "Earth");
    assert_eq!(with_amulet_on("astral").status().dlvl, "Astral Plane");
}

/// The summary's line of an end by a jackal.
fn died_line(mut s: AgentSession) -> String {
    let w = s.world_mut();
    w.end_game(EndHow::Died, Killer::an("jackal"));
    let mut answers = Vec::new();
    for _ in 0..30 {
        match s.command(Command::Disclose, &answers) {
            Reply::Ask(p) => answers.push(match p.kind {
                PromptKind::Page { .. } => Answer::Cancel,
                _ => Answer::YesNo('n'),
            }),
            Reply::Ended(summary) => {
                let all = format!("{summary:?}");
                let at = all.find("You died in").expect("the line");
                return all[at..].split('"').next().unwrap_or("").to_string();
            }
            other => panic!("unexpected reply {other:?}"),
        }
    }
    panic!("the disclosure never ended")
}

#[test]
fn the_death_screen_names_the_astral_plane() {
    let line = died_line(with_amulet_on("astral"));
    assert!(
        line.starts_with("You died in The Astral Plane with "),
        "{line}"
    );
    let mut s = dev();
    goto(&mut s, "Fort Ludios");
    let line = died_line(s);
    assert!(line.starts_with("You died in Fort Ludios with "), "{line}");
}

// C: do.c goto_level (on_level(&u.uz, &qstart_level) && !ok_to_quest())
#[test]
fn a_stage_that_the_quest_refuses_leaves_the_game_as_it_was() {
    let config = CharacterConfig {
        role: RoleId::Barbarian,
        ..Default::default()
    };
    let mut s = AgentSession::new_with_character(1, config).expect("session");
    s.set_dev(true);
    goto(&mut s, "Bar-strt");
    let before = serde_json::to_string(s.world()).unwrap();
    let stage = json!({"items": [{"name": "dagger"}], "hp": 5, "goto": "Bar-goal"});
    let why = s.stage(&stage.to_string()).expect_err("no go-ahead yet");
    assert_eq!(why, "A mysterious force prevents you from descending.");
    assert_eq!(serde_json::to_string(s.world()).unwrap(), before);
}
