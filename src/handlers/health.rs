use actix_web::{HttpResponse, Responder};

/// Health check endpoint.
/// This is a simple GET endpoint to verify the service is running.
pub async fn health_check() -> impl Responder {
    HttpResponse::Ok().body("Service is up and running!")
}
