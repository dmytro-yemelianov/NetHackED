//! NetHackED GraphQL HTTP Server & GraphiQL Explorer for autonomous agent swarms.

use nethacked_agent::graphql::{create_router, create_schema, AppState};
use nethacked_agent::netconfig::{resolve_bind_addr, token_from_env};

#[tokio::main]
async fn main() {
    let port = std::env::var("PORT").unwrap_or_else(|_| "4000".to_string());
    let args: Vec<String> = std::env::args().collect();
    let addr = resolve_bind_addr(
        &args,
        std::env::var("NETHACKED_BIND").ok(),
        &format!("127.0.0.1:{port}"),
    );

    let state = AppState::serving(42).expect("start the game session");
    let app = create_router(create_schema(state), token_from_env());

    println!("🗡️ NetHackED GraphQL Server listening on http://{addr}");
    println!("📊 GraphiQL Interactive Explorer: http://{addr}/graphql");

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("bind GraphQL address");
    axum::serve(listener, app)
        .await
        .expect("GraphQL server error");
}
