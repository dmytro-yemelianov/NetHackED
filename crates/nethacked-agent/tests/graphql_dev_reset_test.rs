//! A GraphQL reset keeps the session's dev mode. Its own binary: it sets
//! `NETHACKED_DEV`, which the server reads once when it starts.

use nethacked_agent::graphql::{create_schema, AppState};

#[tokio::test]
async fn a_reset_game_still_takes_stage() {
    std::env::set_var("NETHACKED_DEV", "1");
    let schema = create_schema(AppState::new(42).unwrap());
    // the server has read it: a reset must not read it again
    std::env::remove_var("NETHACKED_DEV");
    let stage = r#"mutation { stepAction(action: "stage", text: "{}") { success } }"#;
    for reset in [
        "mutation { resetGame(seed: 1) }",
        r#"mutation { resetWithCharacter(seed: 1, role: "valkyrie") { success } }"#,
    ] {
        for query in [reset, stage] {
            let res = schema.execute(query).await;
            assert!(res.errors.is_empty(), "{query}: {:?}", res.errors);
        }
    }
}
