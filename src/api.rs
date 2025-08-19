use actix_web::{web, App, HttpResponse, HttpServer, Result, middleware::Logger};
use serde_json::json;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::info;

use crate::database::Database;

pub struct ApiServer {
    database: Arc<RwLock<Database>>,
}

impl ApiServer {
    pub fn new(database: Arc<RwLock<Database>>) -> Self {
        Self { database }
    }

    pub async fn start(&self, port: u16) -> Result<(), std::io::Error> {
        info!("Starting API server on port {}", port);

        let db = self.database.clone();

        HttpServer::new(move || {
            App::new()
                .app_data(web::Data::new(db.clone()))
                .wrap(Logger::default())
                .route("/health", web::get().to(health_check))
                .route("/net-flow", web::get().to(get_net_flow))
                .route("/transactions", web::get().to(get_recent_transactions))
                .route("/stats", web::get().to(get_stats))
        })
        .bind(("0.0.0.0", port))?
        .run()
        .await
    }
}

async fn health_check() -> HttpResponse {
    HttpResponse::Ok().json(json!({
        "status": "healthy",
        "service": "polygon-pol-indexer"
    }))
}

async fn get_net_flow(db: web::Data<Arc<RwLock<Database>>>) -> HttpResponse {
    let database = db.read().await;
    
    match database.get_cumulative_net_flow().await {
        Ok(Some(net_flow)) => HttpResponse::Ok().json(json!({
            "cumulative_net_flow": net_flow.cumulative_net_flow,
            "last_updated": net_flow.last_updated,
            "status": "success"
        })),
        Ok(None) => HttpResponse::Ok().json(json!({
            "cumulative_net_flow": "0",
            "last_updated": null,
            "status": "no_data",
            "message": "No transactions processed yet"
        })),
        Err(e) => HttpResponse::InternalServerError().json(json!({
            "error": format!("Database error: {}", e),
            "status": "error"
        }))
    }
}

async fn get_recent_transactions(
    db: web::Data<Arc<RwLock<Database>>>,
    query: web::Query<TransactionQuery>
) -> HttpResponse {
    let database = db.read().await;
    let limit = query.limit.unwrap_or(10).min(100); // Max 100 transactions

    match database.get_recent_transactions(limit as i64).await {
        Ok(transactions) => HttpResponse::Ok().json(json!({
            "transactions": transactions,
            "count": transactions.len(),
            "status": "success"
        })),
        Err(e) => HttpResponse::InternalServerError().json(json!({
            "error": format!("Database error: {}", e),
            "status": "error"
        }))
    }
}

async fn get_stats(db: web::Data<Arc<RwLock<Database>>>) -> HttpResponse {
    let database = db.read().await;

    // Get net flow
    let net_flow_result = database.get_cumulative_net_flow().await;
    
    // Get recent transactions count
    let recent_transactions_result = database.get_recent_transactions(10).await;

    match (net_flow_result, recent_transactions_result) {
        (Ok(net_flow), Ok(recent_transactions)) => {
            HttpResponse::Ok().json(json!({
                "net_flow": net_flow,
                "recent_transactions_count": recent_transactions.len(),
                "recent_transactions": recent_transactions,
                "status": "success"
            }))
        },
        (Err(e), _) | (_, Err(e)) => {
            HttpResponse::InternalServerError().json(json!({
                "error": format!("Database error: {}", e),
                "status": "error"
            }))
        }
    }
}

#[derive(serde::Deserialize)]
struct TransactionQuery {
    limit: Option<u32>,
}