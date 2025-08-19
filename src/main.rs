use anyhow::{Result};
use clap::{Parser, Subcommand};
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info};

mod database;
mod indexer;
mod api;
mod types;
mod config;

use database::Database;
use indexer::PolygonIndexer;
use api::ApiServer;

#[derive(Parser)]
#[command(name = "polygon-pol-indexer")]
#[command(about = "A real-time Polygon blockchain POL token indexer")]
struct Cli {
	#[command(subcommand)]
	command: Commands,
}

#[derive(Subcommand)]
enum Commands {
	/// Start the indexer service
	Start {
		/// Polygon RPC endpoint URL
		#[arg(long, default_value = "https://polygon-rpc.com")]
		rpc_url: String,
		/// Database file path
		#[arg(long, default_value = "polygon_indexer.db")]
		db_path: String,
		/// API server port
		#[arg(long, default_value = "8080")]
		port: u16,
	},
	/// Query current cumulative net-flow
	Query {
		/// Database file path
		#[arg(long, default_value = "polygon_indexer.db")]
		db_path: String,
	},
	/// Initialize database schema
	Init {
		/// Database file path
		#[arg(long, default_value = "polygon_indexer.db")]
		db_path: String,
	},
}

#[tokio::main]
async fn main() -> Result<()> {
	// Initialize tracing
	tracing_subscriber::fmt::init();

	let cli = Cli::parse();

	match cli.command {
		Commands::Start { rpc_url, db_path, port } => {
			start_indexer(rpc_url, db_path, port).await
		}
		Commands::Query { db_path } => {
			query_net_flow(db_path).await
		}
		Commands::Init { db_path } => {
			init_database(db_path).await
		}
	}
}

async fn start_indexer(rpc_url: String, db_path: String, port: u16) -> Result<()> {
	info!("Starting Polygon POL Token Indexer");
	info!("RPC URL: {}", rpc_url);
	info!("Database: {}", db_path);
	info!("API Port: {}", port);

	// Initialize database
	let db = Arc::new(RwLock::new(Database::new(&db_path).await?));
	{
		let db_guard = db.write().await;
		db_guard.init_schema().await?;
	}

	// Prepare indexer and API server futures
	let indexer = PolygonIndexer::new(rpc_url, Arc::clone(&db));
	let api_server = ApiServer::new(Arc::clone(&db));

	let indexer_future = indexer.start();
	let api_future = async move { api_server.start(port).await.map_err(anyhow::Error::from) };

	// Run both concurrently in the same task
	tokio::try_join!(indexer_future, api_future)?;

	Ok(())
}

async fn query_net_flow(db_path: String) -> Result<()> {
	let db = Database::new(&db_path).await?;
	
	match db.get_cumulative_net_flow().await? {
		Some(net_flow) => {
			println!("Current Cumulative Net-Flow: {} POL", net_flow.cumulative_net_flow);
			println!("Last Updated: {}", net_flow.last_updated);
		}
		None => {
			println!("No net-flow data available yet");
		}
	}

	Ok(())
}

async fn init_database(db_path: String) -> Result<()> {
	info!("Initializing database schema at: {}", db_path);
	
	let db = Database::new(&db_path).await?;
	db.init_schema().await?;
	
	info!("Database schema initialized successfully");
	Ok(())
}