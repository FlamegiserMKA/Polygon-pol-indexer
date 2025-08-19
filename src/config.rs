use ethereum_types::Address;
use std::str::FromStr;

/// POL token contract address on Polygon
pub const POL_TOKEN_ADDRESS: &str = "0x455e53bd3c3Ac4FFb8f5E4E9F1B4D41e8c3a5267";

/// Binance addresses to monitor for POL token flows
pub const BINANCE_ADDRESSES: &[&str] = &[
    "0xF977814e90dA44bFA03b6295A0616a897441aceC",
    "0xe7804c37c13166fF0b37F5aE0bb07A3aEbb6e245", // Fixed typo from original
    "0x505e71695E9bc45943c58adEC1650577BcA68fD9",
    "0x290275e3db66394C52272398959845170E4DCb88",
    "0xD5C08681719445A5Fdce2Bda98b341A49050d821",
    "0x082489A616aB4D46d1947eE3F912e080815b08DA",
];

/// ERC-20 Transfer event signature
pub const TRANSFER_EVENT_SIGNATURE: &str = "0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef";

pub fn get_pol_token_address() -> Address {
    Address::from_str(POL_TOKEN_ADDRESS).expect("Invalid POL token address")
}

pub fn get_binance_addresses() -> Vec<Address> {
    BINANCE_ADDRESSES
        .iter()
        .map(|addr| Address::from_str(addr).expect("Invalid Binance address"))
        .collect()
}

pub fn get_transfer_event_signature() -> String {
    TRANSFER_EVENT_SIGNATURE.to_string()
}