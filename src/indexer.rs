use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use ethereum_types::{Address, U256};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use tracing::{debug, error, info, warn};
use web3::{
	types::{BlockId, BlockNumber, Log, Transaction, H256},
	Web3,
};

use crate::config::{get_binance_addresses, get_pol_token_address, get_transfer_event_signature};
use crate::database::Database;
use crate::types::{PolTransaction, PolTransfer};

pub struct PolygonIndexer {
	web3: Web3<web3::transports::Http>,
	database: Arc<RwLock<Database>>,
	binance_addresses: Vec<Address>,
	pol_token_address: Address,
	transfer_event_signature: H256,
}

impl PolygonIndexer {
	pub fn new(rpc_url: String, database: Arc<RwLock<Database>>) -> Self {
		let transport = web3::transports::Http::new(&rpc_url)
			.expect("Failed to create HTTP transport");
		let web3 = Web3::new(transport);
		
		let binance_addresses = get_binance_addresses();
		let pol_token_address = get_pol_token_address();
		
		// Convert hex string to H256
		let transfer_event_signature = {
			let sig_str = get_transfer_event_signature();
			let sig_bytes = hex::decode(&sig_str[2..]) // Remove 0x prefix
				.expect("Invalid transfer event signature");
			H256::from_slice(&sig_bytes)
		};

		Self {
			web3,
			database,
			binance_addresses,
			pol_token_address,
			transfer_event_signature,
		}
	}

	pub async fn start(&self) -> Result<()> {
		info!("Starting Polygon blockchain indexer");
		info!("Monitoring POL token address: {:?}", self.pol_token_address);
		info!("Monitoring {} Binance addresses", self.binance_addresses.len());

		let mut current_block = self.get_latest_block_number().await?;
		info!("Starting from block: {}", current_block);

		loop {
			match self.process_new_blocks(&mut current_block).await {
				Ok(processed) => {
					if processed > 0 {
						info!("Processed {} new blocks, current block: {}", processed, current_block);
					}
				}
				Err(e) => {
					error!("Error processing blocks: {}", e);
					// Wait before retrying
					tokio::time::sleep(Duration::from_secs(10)).await;
				}
			}

			// Poll for new blocks every 2 seconds
			tokio::time::sleep(Duration::from_secs(2)).await;
		}
	}

	async fn get_latest_block_number(&self) -> Result<u64> {
		let block_number = self
			.web3
			.eth()
			.block_number()
			.await
			.context("Failed to get latest block number")?;
		
		Ok(block_number.as_u64())
	}

	async fn process_new_blocks(&self, current_block: &mut u64) -> Result<u32> {
		let latest_block = self.get_latest_block_number().await?;
		
		if latest_block <= *current_block {
			return Ok(0); // No new blocks
		}

		let mut processed = 0;
		let mut next_block = *current_block + 1;

		// Process blocks in batches to avoid overwhelming the RPC
		while next_block <= latest_block && processed < 10 {
			match self.process_block(next_block).await {
				Ok(transaction_count) => {
					if transaction_count > 0 {
						info!("Block {} processed: {} POL transactions found", next_block, transaction_count);
					} else {
						debug!("Block {} processed: no POL transactions", next_block);
					}
					next_block += 1;
					processed += 1;
				}
				Err(e) => {
					warn!("Failed to process block {}: {}", next_block, e);
					// Skip this block and continue
					next_block += 1;
					processed += 1;
				}
			}
		}

		*current_block = next_block - 1;
		Ok(processed)
	}

	async fn process_block(&self, block_number: u64) -> Result<u32> {
		let block = self
			.web3
			.eth()
			.block_with_txs(BlockId::Number(BlockNumber::Number(block_number.into())))
			.await
			.context("Failed to fetch block")?
			.context("Block not found")?;

		let block_timestamp = DateTime::from_timestamp(block.timestamp.as_u64() as i64, 0)
			.unwrap_or_else(Utc::now);

		let mut transaction_count = 0;

		// Process all transactions in the block
		for tx in block.transactions {
			if let Ok(count) = self.process_transaction(&tx, block_number, block_timestamp).await {
				transaction_count += count;
			}
		}

		Ok(transaction_count)
	}

	async fn process_transaction(
		&self,
		tx: &Transaction,
		block_number: u64,
		block_timestamp: DateTime<Utc>,
	) -> Result<u32> {
		// Get transaction receipt to access logs
		let receipt = self
			.web3
			.eth()
			.transaction_receipt(tx.hash)
			.await
			.context("Failed to get transaction receipt")?;

		let Some(receipt) = receipt else {
			return Ok(0);
		};

		let logs = receipt.logs;

		let mut processed_transfers = 0;

		// Look for POL token Transfer events
		for log in logs {
			if let Ok(transfer) = self.parse_transfer_log(&log).await {
				if transfer.involves_binance(&self.binance_addresses) {
					// Store the transaction
					let pol_transaction = PolTransaction {
						id: None,
						tx_hash: format!("{:?}", tx.hash),
						from_address: format!("{:?}", transfer.from),
						to_address: format!("{:?}", transfer.to),
						pol_amount: transfer.amount.to_string(),
						block_number,
						timestamp: block_timestamp,
					};

					{
						let db = self.database.write().await;
						db.store_transaction(&pol_transaction).await?;
					}

					// Update cumulative net-flow
					let contribution = transfer.net_flow_contribution(&self.binance_addresses);
					if contribution != 0 {
						let db = self.database.write().await;
						let net_flow = db.update_net_flow(contribution).await?;
						
						info!(
							"Net-flow updated: {} POL (contribution: {} POL) - Tx: {}",
							net_flow.cumulative_net_flow,
							contribution,
							pol_transaction.tx_hash
						);
					}

					processed_transfers += 1;
				}
			}
		}

		Ok(processed_transfers)
	}

	async fn parse_transfer_log(&self, log: &Log) -> Result<PolTransfer> {
		// Check if this is a Transfer event from the POL token contract
		if log.address != self.pol_token_address {
			return Err(anyhow::anyhow!("Not a POL token log"));
		}

		if log.topics.is_empty() || log.topics[0] != self.transfer_event_signature {
			return Err(anyhow::anyhow!("Not a Transfer event"));
		}

		if log.topics.len() < 3 {
			return Err(anyhow::anyhow!("Invalid Transfer event format"));
		}

		// Parse Transfer event: Transfer(address indexed from, address indexed to, uint256 value)
		// topics[0] = event signature
		// topics[1] = from address (padded to 32 bytes)
		// topics[2] = to address (padded to 32 bytes)
		// data = value (32 bytes)

		let from = Address::from(log.topics[1]);
		let to = Address::from(log.topics[2]);
		
		if log.data.0.len() != 32 {
			return Err(anyhow::anyhow!("Invalid transfer amount data"));
		}

		let amount = U256::from_big_endian(&log.data.0);

		Ok(PolTransfer { from, to, amount })
	}
}