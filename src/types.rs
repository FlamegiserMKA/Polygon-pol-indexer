use ethereum_types::{Address, U256};
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolTransaction {
    pub id: Option<i64>,
    pub tx_hash: String,
    pub from_address: String,
    pub to_address: String,
    pub pol_amount: String, // Store as string to avoid precision loss
    pub block_number: u64,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetFlow {
    pub id: Option<i64>,
    pub cumulative_net_flow: String, // Store as string to avoid precision loss
    pub last_updated: DateTime<Utc>,
}
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct BlockData {
    pub number: U256,
    pub timestamp: U256,
    pub transactions: Vec<TransactionData>,
}
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct TransactionData {
    pub hash: String,
    pub from: Address,
    pub to: Option<Address>,
    pub input: Vec<u8>,
    pub logs: Vec<LogData>,
}
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct LogData {
    pub address: Address,
    pub topics: Vec<String>,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct PolTransfer {
    pub from: Address,
    pub to: Address,
    pub amount: U256,
}

impl PolTransfer {
    pub fn involves_binance(&self, binance_addresses: &[Address]) -> bool {
        binance_addresses.contains(&self.from) || binance_addresses.contains(&self.to)
    }

    pub fn net_flow_contribution(&self, binance_addresses: &[Address]) -> i128 {
        let amount = self.amount.as_u128() as i128;
        
        match (binance_addresses.contains(&self.from), binance_addresses.contains(&self.to)) {
            (true, false) => -amount, // From Binance (outflow)
            (false, true) => amount,  // To Binance (inflow)
            _ => 0, // Both or neither are Binance addresses
        }
    }
}