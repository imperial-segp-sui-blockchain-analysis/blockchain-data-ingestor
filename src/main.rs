use actix_web::{web, App, HttpServer, HttpResponse};
use async_graphql::http::GraphQLPlaygroundConfig;
use std::env;
use std::sync::Arc;

use blockchain_data_ingestor::graphql::schema;
use blockchain_data_ingestor::handlers;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    dotenv::dotenv().ok(); // Load environment variables from a .env file if available.

    let port = env::var("PORT").unwrap_or_else(|_| "8000".to_string());
    let schema = schema::create_schema();
    let schema = Arc::new(schema);

    println!(
        "GraphQL service running at http://localhost:{}/graphql",
        port
    );
    println!(
        "GraphQL playground available at http://localhost:{}/playground",
        port
    );

    HttpServer::new(move || {
        App::new()
            .app_data(web::Data::new(schema.clone()))
            // GraphQL endpoint
            .route(
                "/graphql",
                web::post().to(handlers::graphql::graphql_handler),
            )
            // GraphQL Playground endpoint
            .route(
                "/playground",
                web::get().to(graphql_playground),
            )
            // Health check endpoint
            .route("/health", web::get().to(handlers::health::health_check))
    })
    .bind(format!("0.0.0.0:{}", port))?
    .run()
    .await
}

/// GraphQL Playground handler function
async fn graphql_playground() -> HttpResponse {
    HttpResponse::Ok()
        .content_type("text/html; charset=utf-8")
        .body(async_graphql::http::playground_source(
            GraphQLPlaygroundConfig::new("/graphql"),
        ))
}
