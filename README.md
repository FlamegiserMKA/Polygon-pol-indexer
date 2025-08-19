# Polygon POL Token Indexer

A real-time blockchain data indexing system for the Polygon network, specifically designed to track POL token transfers and calculate cumulative net-flows to Binance exchange addresses.

## Features

- **Real-time Indexing**: Monitors new blocks on Polygon network in real-time
- **POL Token Tracking**: Specifically tracks POL token (0x455e53bd3c3Ac4FFb8f5E4E9F1B4D41e8c3a5267) transfers
- **Binance Flow Calculation**: Calculates cumulative net-flows to/from Binance exchange addresses
- **SQLite Storage**: Efficient local storage with WAL mode for concurrent access
- **HTTP API**: RESTful endpoints for querying data
- **CLI Interface**: Command-line tools for management and queries

## Architecture

The system consists of three main components:

1. **Indexer**: Polls Polygon network for new blocks and processes POL token transfers
2. **Database**: SQLite storage for raw transactions and aggregated net-flows
3. **API Server**: HTTP endpoints for data retrieval

## Technology Stack

- **Language**: Rust
- **Blockchain**: Polygon Network
- **Database**: SQLite
- **Web Framework**: Actix-web
- **Blockchain Client**: Web3.rs

## Prerequisites

- Rust toolchain (1.70+)
- Internet connection for Polygon RPC access

## Installation

1. Clone the repository:
```bash
git clone <your-repo-url>
cd polygon-pol-indexer
```

2. Build the project:
```bash
cargo build
```

## Usage

### Start the Indexer Service

```bash
# Using default settings
RUST_LOG=info ./target/debug/polygon-pol-indexer start

# Custom configuration
RUST_LOG=info ./target/debug/polygram-pol-indexer start \
  --rpc-url https://polygon-rpc.com \
  --db-path polygon_indexer.db \
  --port 8080
```

### Initialize Database Schema

```bash
./target/debug/polygon-pol-indexer init --db-path polygon_indexer.db
```

### Query Current Net-Flow

```bash
# Via CLI
./target/debug/polygon-pol-indexer query --db-path polygon_indexer.db

# Via HTTP API
curl http://localhost:8080/net-flow
```

## API Endpoints

- `GET /health` - Service health check
- `GET /net-flow` - Current cumulative net-flow to Binance
- `GET /transactions?limit=N` - Recent POL transactions (max 100)
- `GET /stats` - Combined statistics

## Configuration

### Binance Addresses

The system monitors the following Binance exchange addresses:

- 0xF977814e90dA44bFA03b6295A0616a897441aceC
- 0xe7804c37c13166fF0b37F5aE0bb07A3aEbb6e245
- 0x505e71695E9bc45943c58adEC1650577BcA68fD9
- 0x290275e3db66394C52272398959845170E4DCb88
- 0xD5C08681719445A5Fdce2Bda98b341A49050d821
- 0x082489A616aB4D46d1947eE3F912e080815b08DA

### POL Token Contract

- Address: 0x455e53bd3c3Ac4FFb8f5E4E9F1B4D41e8c3a5267
- Network: Polygon

## Database Schema

### Transactions Table
```sql
CREATE TABLE transactions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tx_hash TEXT NOT NULL UNIQUE,
    from_address TEXT NOT NULL,
    to_address TEXT NOT NULL,
    pol_amount TEXT NOT NULL,
    block_number INTEGER NOT NULL,
    timestamp TEXT NOT NULL,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP
);
```

### Net Flows Table
```sql
CREATE TABLE net_flows (
    id INTEGER PRIMARY KEY,
    cumulative_net_flow TEXT NOT NULL,
    last_updated TEXT NOT NULL
);
```

## How It Works

1. **Block Monitoring**: Continuously polls for new blocks on Polygon
2. **Transaction Processing**: Fetches block details and transaction receipts
3. **Event Filtering**: Identifies POL token Transfer events
4. **Address Matching**: Checks if transfers involve Binance addresses
5. **Flow Calculation**: Updates cumulative net-flow (+ for inflows, - for outflows)
6. **Data Storage**: Persists raw transactions and aggregated metrics

## Scalability Considerations

The current architecture can be extended to support:
- Multiple exchanges by adding exchange-specific tables
- Additional tokens by generalizing the token address configuration
- Multiple RPC endpoints for load balancing
- Database sharding for high-volume scenarios

## Development

### Project Structure
```
src/
├── main.rs          # CLI and main entry point
├── indexer.rs       # Blockchain indexing logic
├── database.rs      # Database operations
├── api.rs          # HTTP API server
├── types.rs        # Data structures
└── config.rs       # Configuration constants
```

### Building
```bash
cargo build          # Debug build
cargo build --release # Release build
```

### Testing
```bash
cargo test
```

## License

[Add your license here]

## Contributing

[Add contribution guidelines here]
