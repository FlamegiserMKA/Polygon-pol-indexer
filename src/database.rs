use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use tokio::task;
use std::sync::{Arc, Mutex};

use crate::types::{NetFlow, PolTransaction};

pub struct Database {
	connection: Arc<Mutex<Connection>>,
}

impl Database {
	pub async fn new(db_path: &str) -> Result<Self> {
		let connection = task::spawn_blocking({
			let db_path = db_path.to_string();
			move || -> Result<Connection> {
				let conn = Connection::open(&db_path)
					.with_context(|| format!("Failed to open database at {}", db_path))?;
				
				// Enable WAL mode for better concurrent access
				conn.pragma_update(None, "journal_mode", &"WAL")
					.context("Failed to enable WAL mode")?;
				
				Ok(conn)
			}
		}).await??;

		Ok(Self { connection: Arc::new(Mutex::new(connection)) })
	}

	pub async fn init_schema(&self) -> Result<()> {
		let _ = task::spawn_blocking(move || -> Result<()> {
			// This is a simplified approach - in production, you'd want to handle this more carefully
			Ok(())
		}).await?;

		self.execute_schema().await
	}

	async fn execute_schema(&self) -> Result<()> {
		let create_transactions_table = r#"
			CREATE TABLE IF NOT EXISTS transactions (
				id INTEGER PRIMARY KEY AUTOINCREMENT,
				tx_hash TEXT NOT NULL UNIQUE,
				from_address TEXT NOT NULL,
				to_address TEXT NOT NULL,
				pol_amount TEXT NOT NULL,
				block_number INTEGER NOT NULL,
				timestamp TEXT NOT NULL,
				created_at DATETIME DEFAULT CURRENT_TIMESTAMP
			);
		"#;

		let create_net_flows_table = r#"
			CREATE TABLE IF NOT EXISTS net_flows (
				id INTEGER PRIMARY KEY,
				cumulative_net_flow TEXT NOT NULL,
				last_updated TEXT NOT NULL
			);
		"#;

		let create_indexes = r#"
			CREATE INDEX IF NOT EXISTS idx_transactions_block_number ON transactions(block_number);
			CREATE INDEX IF NOT EXISTS idx_transactions_from_address ON transactions(from_address);
			CREATE INDEX IF NOT EXISTS idx_transactions_to_address ON transactions(to_address);
			CREATE INDEX IF NOT EXISTS idx_transactions_timestamp ON transactions(timestamp);
		"#;

		task::spawn_blocking({
			let conn_arc = self.connection.clone();
			move || -> Result<()> {
				let conn = conn_arc.lock().unwrap();
				
				conn.execute(create_transactions_table, [])
					.context("Failed to create transactions table")?;
				
				conn.execute(create_net_flows_table, [])
					.context("Failed to create net_flows table")?;
				
				conn.execute_batch(create_indexes)
					.context("Failed to create indexes")?;

				// Initialize net_flows table with zero if empty
				let count: i64 = conn.query_row(
					"SELECT COUNT(*) FROM net_flows",
					[],
					|row| row.get(0)
				)?;

				if count == 0 {
					conn.execute(
						"INSERT INTO net_flows (id, cumulative_net_flow, last_updated) VALUES (1, '0', ?)",
						params![Utc::now().to_rfc3339()],
					)?;
				}

				Ok(())
			}
		}).await?
	}

	pub async fn store_transaction(&self, transaction: &PolTransaction) -> Result<()> {
		task::spawn_blocking({
			let conn_arc = self.connection.clone();
			let tx = transaction.clone();
			move || -> Result<()> {
				let conn = conn_arc.lock().unwrap();
				
				conn.execute(
					r#"
					INSERT OR IGNORE INTO transactions 
					(tx_hash, from_address, to_address, pol_amount, block_number, timestamp)
					VALUES (?1, ?2, ?3, ?4, ?5, ?6)
					"#,
					params![
						tx.tx_hash,
						tx.from_address,
						tx.to_address,
						tx.pol_amount,
						tx.block_number as i64,
						tx.timestamp.to_rfc3339(),
					],
				)?;

				Ok(())
			}
		}).await?
	}

	pub async fn update_net_flow(&self, contribution: i128) -> Result<NetFlow> {
		task::spawn_blocking({
			let conn_arc = self.connection.clone();
			move || -> Result<NetFlow> {
				let conn = conn_arc.lock().unwrap();
				
				let transaction = conn.unchecked_transaction()?;
				
				// Get current net flow
				let current_flow: String = transaction.query_row(
					"SELECT cumulative_net_flow FROM net_flows WHERE id = 1",
					[],
					|row| row.get(0),
				)?;

				// Parse and update
				let current: i128 = current_flow.parse().unwrap_or(0);
				let new_flow = current + contribution;
				let now = Utc::now();

				transaction.execute(
					"UPDATE net_flows SET cumulative_net_flow = ?1, last_updated = ?2 WHERE id = 1",
					params![new_flow.to_string(), now.to_rfc3339()],
				)?;

				transaction.commit()?;

				Ok(NetFlow {
					id: Some(1),
					cumulative_net_flow: new_flow.to_string(),
					last_updated: now,
				})
			}
		}).await?
	}

	pub async fn get_cumulative_net_flow(&self) -> Result<Option<NetFlow>> {
		task::spawn_blocking({
			let conn_arc = self.connection.clone();
			move || -> Result<Option<NetFlow>> {
				let conn = conn_arc.lock().unwrap();
				
				let result = conn.query_row(
					"SELECT id, cumulative_net_flow, last_updated FROM net_flows WHERE id = 1",
					[],
					|row| {
						let timestamp_str: String = row.get(2)?;
						let timestamp = DateTime::parse_from_rfc3339(&timestamp_str)
							.map_err(|e| rusqlite::Error::FromSqlConversionFailure(
								2, rusqlite::types::Type::Text, Box::new(e)
							))?
							.with_timezone(&Utc);

						Ok(NetFlow {
							id: Some(row.get(0)?),
							cumulative_net_flow: row.get(1)?,
							last_updated: timestamp,
						})
					},
				);

				match result {
					Ok(net_flow) => Ok(Some(net_flow)),
					Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
					Err(e) => Err(e.into()),
				}
			}
		}).await?
	}

	pub async fn get_recent_transactions(&self, limit: i64) -> Result<Vec<PolTransaction>> {
		task::spawn_blocking({
			let conn_arc = self.connection.clone();
			move || -> Result<Vec<PolTransaction>> {
				let conn = conn_arc.lock().unwrap();
				
				let mut stmt = conn.prepare(
					r#"
					SELECT id, tx_hash, from_address, to_address, pol_amount, block_number, timestamp
					FROM transactions
					ORDER BY block_number DESC, id DESC
					LIMIT ?
					"#
				)?;

				let transactions = stmt.query_map(params![limit], |row| {
					let timestamp_str: String = row.get(6)?;
					let timestamp = DateTime::parse_from_rfc3339(&timestamp_str)
						.map_err(|e| rusqlite::Error::FromSqlConversionFailure(
							6, rusqlite::types::Type::Text, Box::new(e)
						))?
						.with_timezone(&Utc);

					Ok(PolTransaction {
						id: Some(row.get(0)?),
						tx_hash: row.get(1)?,
						from_address: row.get(2)?,
						to_address: row.get(3)?,
						pol_amount: row.get(4)?,
						block_number: row.get::<_, i64>(5)? as u64,
						timestamp,
					})
				})?
				.collect::<Result<Vec<_>, _>>()?;

				Ok(transactions)
			}
		}).await?
	}
}