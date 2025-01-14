mod graphql;
mod handlers;
mod rpc;

use actix_web::{web, App, HttpServer};
use async_graphql::{EmptyMutation, EmptySubscription, Schema};
use graphql::schema::QueryRoot;
use std::env;
use std::sync::Arc;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    dotenv::dotenv().ok(); // Load environment variables from a .env file if available.

    let port = env::var("PORT").unwrap_or_else(|_| "8000".to_string());
    let schema = Schema::build(QueryRoot, EmptyMutation, EmptySubscription).finish();
    let schema = Arc::new(schema);

    println!(
        "GraphQL service running at http://localhost:{}/graphql",
        port
    );

    HttpServer::new(move || {
        App::new()
            .app_data(web::Data::new(schema.clone()))
            .route(
                "/graphql",
                web::post().to(handlers::graphql::graphql_handler),
            )
            .route("/health", web::get().to(handlers::health::health_check))
    })
    .bind(format!("0.0.0.0:{}", port))?
    .run()
    .await
}
