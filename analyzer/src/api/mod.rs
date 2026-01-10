pub mod handlers;

use axum::{
    routing::{get, post},
    Router,
};
use tower_http::cors::CorsLayer;

use handlers::{analyze_handler, analyze_file_handler, health_handler};

/// Create the API router with all routes configured
pub fn create_router() -> Router {
    Router::new()
        .route("/analyze", post(analyze_handler))
        .route("/analyze-file", post(analyze_file_handler))
        .route("/health", get(health_handler))
        .layer(CorsLayer::permissive())
}

/// Start the API server on the specified port
pub async fn serve(port: u16) -> anyhow::Result<()> {
    let app = create_router();
    
    let addr = format!("0.0.0.0:{}", port);
    println!("Starting API server on http://{}", addr);
    
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;
    
    Ok(())
}
