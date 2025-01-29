use crate::graphql::schema::AppSchema;
use actix_web::{
    web::{self, Payload},
    HttpRequest, HttpResponse,
};
use async_graphql::{http::GraphQLPlaygroundConfig, Schema};
use async_graphql_actix_web::{GraphQLRequest, GraphQLResponse, GraphQLSubscription};
use std::sync::Arc;

pub async fn graphql_handler(
    schema: web::Data<Arc<AppSchema>>,
    req: GraphQLRequest,
) -> GraphQLResponse {
    if let Ok(_body) = serde_json::to_string(&req.0) {
    } else {
        println!("Failed to serialize GraphQL request");
    }

    schema.execute(req.into_inner()).await.into()
}

pub async fn graphql_ws_handler(
    schema: web::Data<Arc<AppSchema>>,
    req: HttpRequest,
    payload: Payload,
) -> HttpResponse {
    match GraphQLSubscription::new(Schema::clone(&*schema)).start(&req, payload) {
        Ok(response) => response,
        Err(e) => {
            println!("WebSocket connection error: {:?}", e);
            HttpResponse::InternalServerError().body(format!("WebSocket error: {:?}", e))
        }
    }
}

pub async fn graphql_playground() -> HttpResponse {
    HttpResponse::Ok()
        .content_type("text/html; charset=utf-8")
        .body(async_graphql::http::playground_source(
            GraphQLPlaygroundConfig::new("/graphql").subscription_endpoint("/graphql/ws"),
        ))
}
