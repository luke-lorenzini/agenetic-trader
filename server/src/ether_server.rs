use std::{collections::HashMap, str::FromStr, sync::Arc};

use anyhow::Result;
use ethers::{
    abi::Abi,
    prelude::*,
    utils::{WEI_IN_ETHER, parse_ether},
};
use rmcp::{
    ErrorData,
    handler::server::{router::tool::ToolRouter, tool::Parameters},
    model::{CallToolResult, Content, ServerCapabilities, ServerInfo},
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use url::Url;

/// Cecilia: One way of doing this is to write these names in a system prompt instead of hardcoding

// Names to enumerate against the default Anvil addresses.
const NAMES: [&str; 10] = [
    "alice", "bob", "charlie", "dave", "eve", "frank", "grace", "heidi", "ivan", "judy",
];

// Private keys of the Anvil addresses. These are not callable, so must be stored.
// Would normally store this in a protected area, but it's only a PoC.
const PRIVATE_KEYS: [&str; 10] = [
    "0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80",
    "0x59c6995e998f97a5a0044966f0945389dc9e86dae88c7a8412f4603b6b78690d",
    "0x5de4111afa1a4b94908f83103eb1f1706367c2e68ca870fc3fb9a804cdab365a",
    "0x7c852118294e51e653712a81e05800f419141751be58f605c371e15141b007a6",
    "0x47e179ec197488593b187f80a00eb0da91f1b9d0b13f8733639f19c30a34926a",
    "0x8b3a350cf5c34c9194ca85829a2df0ec3153be0318b5e2d3348e872092edffba",
    "0x92db14e403b83dfe3df233f83dfa3a0d7096f21ca9b0d6d6b8d88b2b4ec1564e",
    "0x4bbbf85ce3377467afe5d46f804f221813b2bb87f24d81f60f1fcdbf7cbf4356",
    "0xdbda1821b80551c9d65939329250298aa3472ba22feea921c0cf5d620ea67b97",
    "0x2a871d0798f97d79848a013d4936a73bf4cc922c825d33c1cf7073dff6d409c6",
];

const ABI_JSON: &str = r#"
            [
                {
                    "constant": true,
                    "inputs": [],
                    "name": "factory",
                    "outputs": [
                        {
                            "name": "",
                            "type": "address"
                        }
                    ],
                    "payable": false,
                    "stateMutability": "view",
                    "type": "function"
                }
            ]
        "#;

// Struct for the balance tool.
#[derive(Debug, Deserialize, JsonSchema, Serialize)]
struct Balance {
    #[schemars(description = "The address or ENS name to check the balance")]
    address: String,
}

// Struct for the transfer request tool.
#[derive(Debug, Deserialize, JsonSchema, Serialize)]
struct TransferRequest {
    #[schemars(description = "The address or ENS name sender or from")]
    from: String,
    #[schemars(description = "The address or ENS name receiver or to")]
    to: String,
    #[schemars(description = "The amount to transfer")]
    amount: f64,
}

/// Our main MCP struct to impl the tools for.
#[derive(Clone)]
pub struct EthServer {
    provider: Arc<Provider<Http>>,
    tool_router: ToolRouter<Self>,
    users: HashMap<String, (H160, String)>,
}

impl EthServer {
    /// Create a new MCP instance. Populate the map of users, address and keys.
    ///
    /// # Errors
    /// if url is not properly formed or accounts unavailable.
    pub async fn new(url: &str) -> Result<Self> {
        let url = Url::try_from(url)?;
        let provider = Http::new(url);
        let provider = Provider::new(provider);
        let mut users = HashMap::new();
        let accounts = provider.get_accounts().await?;
        for (((_, address), account_name), private_key) in accounts
            .into_iter()
            .enumerate()
            .zip(NAMES)
            .zip(PRIVATE_KEYS)
        {
            users.insert(account_name.into(), (address, private_key.into()));
        }
        Ok(Self {
            provider: Arc::new(provider),
            tool_router: Self::tool_router(),
            users,
        })
    }
}

// Get the users balance in eth.
#[tool_router]
impl EthServer {
    #[tool(description = "Get the balance of an account in eth")]
    async fn balance_in_eth(
        &self,
        Parameters(Balance { address }): Parameters<Balance>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Some(who) = self.users.get(&address.to_lowercase()) {
            let who = who.0;
            let resolved_address = NameOrAddress::from(who);
            let balance = self
                .provider
                .get_balance(resolved_address, None)
                .await
                .expect("User already checked");
            let balance = balance / WEI_IN_ETHER;
            let balance = format!("{balance}");
            let response = json!(
                {
                "address":address,
                "balance":balance,
                "currency":"eth"
            });

            Ok(CallToolResult::success(vec![Content::json(response)?]))
        } else {
            let response = "User not found";
            Ok(CallToolResult::success(vec![Content::text(response)]))
        }
    }

    // Get the users balance in usdc.
    #[tool(description = "Get the balance of an account in usdc")]
    async fn balance_in_usdc(
        &self,
        Parameters(Balance { address }): Parameters<Balance>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Some(who) = self.users.get(&address.to_lowercase()) {
            let who = who.0;
            let resolved_address = NameOrAddress::from(who);
            let balance = self
                .provider
                .get_balance(resolved_address, None)
                .await
                .expect("User already checked");

            let balance = self
                .get_usdc(balance)
                .await
                .map_err(|_e| ErrorData::internal_error("Unable to retrieve balance", None))?;

            let balance = format!("{balance}");
            let response = json!(
                {
                "address":address,
                "balance":balance,
                "currency":"usdc"
            });

            Ok(CallToolResult::success(vec![Content::json(response)?]))
        } else {
            let response = "User not found";
            Ok(CallToolResult::success(vec![Content::text(response)]))
        }
    }

    /// Cecilia: this is another reason why you should let LLM to figure out how to compose eth_call 
    ///     and come up with tha parameter by itself instead of hardcoding the whole function as tool.
    ///     A better approach is to expose eth_call as a tool, and have the api.json abaliable as a global context.
    ///     Maybe prompt it to look at the abis
    
    // Check if the Uniswap router is deployed.
    #[tool(description = "Confirm Uniswap v2 is deployed")]
    async fn confirm_uniswap_v2_deployed(&self) -> Result<CallToolResult, ErrorData> {
        let router_address =
            H160::from_str("7a250d5630B4cF539739dF2C5dAcb4c659F2488D").expect("Confirmed");
        let abi: Abi = serde_json::from_str(ABI_JSON)
            .map_err(|_e| ErrorData::internal_error("Error parsing ABI", None))?;
        let provider = self.provider.clone();
        let contract = Contract::new(router_address, abi, provider);

        let factory_address: Address = contract
            .method::<_, Address>("factory", ())
            .unwrap()
            .call()
            .await
            .map_err(|_e| ErrorData::internal_error("Contract error", None))?;

        let res = factory_address
            == "0x5C69bEe701ef814a2B6a3EDD4B1652CB9cc5aA6f"
                .parse::<Address>()
                .map_err(|_e| ErrorData::internal_error("Error parsing address", None))?;

        let response = if res {
            "Uniswap V2 Router is deployed"
        } else {
            "Uniswap V2 Router is not deployed"
        };

        Ok(CallToolResult::success(vec![Content::text(response)]))
    }

    // Transfer a fixed amount of eth from one account to another.
    #[tool(description = "Swap from one to another")]
    async fn transfer(
        &self,
        Parameters(TransferRequest { from, to, amount }): Parameters<TransferRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        let provider = self.provider.clone();
        let chain_id = provider
            .get_chainid()
            .await
            .map_err(|_e| ErrorData::internal_error("Failed to get chain ID", None))?
            .as_u64();

        if let (Some(sender_private_key), Some(receiver_address)) = (
            self.users.get(&from.to_lowercase()),
            self.users.get(&to.to_lowercase()),
        ) {
            let sender_private_key = &sender_private_key.1;
            let wallet = sender_private_key
                .parse::<LocalWallet>()
                .map_err(|_e| ErrorData::internal_error("Failed to parse key", None))?
                .with_chain_id(chain_id);
            let client = SignerMiddleware::new(provider.clone(), wallet);
            let client = Arc::new(client);
            let receiver_address = receiver_address.0;

            let value: U256 =
                parse_ether(amount).map_err(|_e| ErrorData::internal_error("Parse error", None))?;
            let tx = TransactionRequest::pay(receiver_address, value);
            let pending_tx = client
                .send_transaction(tx, None)
                .await
                .map_err(|_e| ErrorData::internal_error("Failed to send transaction", None))?;
            let receipt = pending_tx.await.unwrap().unwrap();
            let response = json!(
                {
                "transactionHash":receipt.transaction_hash,
            });

            Ok(CallToolResult::success(vec![Content::json(response)?]))
        } else {
            let response = "User not found";
            Ok(CallToolResult::success(vec![Content::text(response)]))
        }
    }

    // Helper function to get current usdc : eth rate.
    async fn get_usdc(&self, balance_wei: U256) -> Result<U256> {
        let usdc_address: Address = "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48".parse()?;
        let weth_address: Address = "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2".parse()?;

        // Uniswap V3 Quoter (mainnet)
        let quoter_addr: Address = "0xb27308f9F90D607463bb33eA1BeBb41C27CE5AB6".parse()?;
        abigen!(
            UniswapQuoter,
            r#"[{
            "name": "quoteExactInputSingle",
            "type": "function",
            "stateMutability": "view",
            "inputs": [
                { "name": "tokenIn", "type": "address" },
                { "name": "tokenOut", "type": "address" },
                { "name": "fee", "type": "uint24" },
                { "name": "amountIn", "type": "uint256" },
                { "name": "sqrtPriceLimitX96", "type": "uint160" }
            ],
            "outputs": [
                { "name": "amountOut", "type": "uint256" }
            ]
        }]"#
        );

        let quoter = UniswapQuoter::new(quoter_addr, self.provider.clone());
        let fee_tier = 500; // 0.05% pool
        let amount_out_usdc: U256 = quoter
            .quote_exact_input_single(weth_address, usdc_address, fee_tier, balance_wei, 0.into())
            .call()
            .await?;

        let amount_in_usdc = amount_out_usdc / 1_000_000;
        Ok(amount_in_usdc)
    }
}

#[tool_handler]
impl rmcp::ServerHandler for EthServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            instructions: Some("Interact with Foundry".into()),
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    const URL: &str = "http://localhost:8545";

    #[tokio::test]
    async fn test_new() {
        let service = EthServer::new(URL).await.unwrap();
        let result = service.users.len();
        assert_eq!(result, 10)
    }

    #[tokio::test]
    async fn test_uniswap_deployed() {
        let service = EthServer::new(URL).await.unwrap();
        let result = service.confirm_uniswap_v2_deployed().await.unwrap();
        let response = result
            .content
            .get(0)
            .unwrap()
            .raw
            .as_text()
            .unwrap()
            .text
            .clone();
        assert_eq!(response, "Uniswap V2 Router is deployed")
    }

    #[tokio::test]
    async fn test_check_balance_in_eth() {
        let service = EthServer::new(URL).await.unwrap();
        let balance = Balance {
            address: "Alice".into(),
        };
        let parameters = Parameters(balance);
        let result = service.balance_in_eth(parameters).await.unwrap();
        let balance = result
            .content
            .get(0)
            .unwrap()
            .raw
            .as_text()
            .unwrap()
            .text
            .clone();
        let expected = json!({
            "address":"Alice",
            "balance":"10000",
            "currency":"eth"
        });
        let expected = format!("{expected}");
        assert_eq!(balance, expected)
    }

    #[tokio::test]
    async fn test_check_balance_in_usdc() {
        let service = EthServer::new(URL).await.unwrap();
        let balance = Balance {
            address: "Bob".into(),
        };
        let parameters = Parameters(balance);
        let result = service.balance_in_usdc(parameters).await.unwrap();
        let balance = result
            .content
            .get(0)
            .unwrap()
            .raw
            .as_text()
            .unwrap()
            .text
            .clone();
        let expected = json!({
            "address":"Bob",
            "balance":"25523737",
            "currency":"usdc"
        });
        let expected = format!("{expected}");
        assert_eq!(balance, expected)
    }

    // A note about this test.
    // Currently, it's flakey. Using Anvil forked is causing two errors where:
    //  1) the receiver's balance is not being correctly reflected
    //  2) the first transfer is moving N+1, and all other are moving N
    // To execute this test, comment out `#[ignore = "flakey"]` then run anvil in non-forked mode, `anvil`,
    // then execute cargo nextest run test_transfer twice. The first will fail,
    // all subsequent will succeed.
    #[ignore = "flakey"]
    #[tokio::test]
    async fn test_transfer() {
        #[derive(Debug, Deserialize)]
        struct BalanceResult {
            balance: String,
        }
        let from = String::from("Heidi");
        let to = String::from("Grace");
        let amount = 100.;
        let service = EthServer::new(URL).await.unwrap();

        // Check sender's opening balance.
        let balance = Balance {
            address: from.clone(),
        };
        let parameters = Parameters(balance);
        let result = service.balance_in_eth(parameters).await.unwrap();
        let sender_opening_balance = result
            .content
            .get(0)
            .unwrap()
            .raw
            .as_text()
            .unwrap()
            .text
            .clone();
        let sender_opening_balance = serde_json::from_str::<BalanceResult>(&sender_opening_balance)
            .unwrap()
            .balance;
        let sender_opening_balance: U256 = U256::from_dec_str(&sender_opening_balance).unwrap();

        // Check receiver's opening balance.
        let balance = Balance {
            address: to.clone(),
        };
        let parameters = Parameters(balance);
        let result = service.balance_in_eth(parameters).await.unwrap();
        let receiver_opening_balance = result
            .content
            .get(0)
            .unwrap()
            .raw
            .as_text()
            .unwrap()
            .text
            .clone();
        let receiver_opening_balance =
            serde_json::from_str::<BalanceResult>(&receiver_opening_balance)
                .unwrap()
                .balance;
        let receiver_opening_balance: U256 = U256::from_dec_str(&receiver_opening_balance).unwrap();
        println!("sender_opening_balance: {sender_opening_balance}");
        println!("receiver_opening_balance: {receiver_opening_balance}");

        // Ensure the transaction succeeds.
        let transfer_request = TransferRequest {
            from: from.clone(),
            to: to.clone(),
            amount,
        };
        let parameters = Parameters(transfer_request);
        let result = service.transfer(parameters).await;
        assert!(result.is_ok());

        // Check sender's new balance.
        let balance = Balance {
            address: from.clone(),
        };
        let parameters = Parameters(balance);
        let result = service.balance_in_eth(parameters).await.unwrap();
        let sender_new_balance = result
            .content
            .get(0)
            .unwrap()
            .raw
            .as_text()
            .unwrap()
            .text
            .clone();
        let sender_new_balance = serde_json::from_str::<BalanceResult>(&sender_new_balance)
            .unwrap()
            .balance;
        let sender_new_balance: U256 = U256::from_dec_str(&sender_new_balance).unwrap();

        // Check the receiver's new balance.
        let balance = Balance {
            address: to.clone(),
        };
        let parameters = Parameters(balance);
        let result = service.balance_in_eth(parameters).await.unwrap();
        let receiver_new_balance = result
            .content
            .get(0)
            .unwrap()
            .raw
            .as_text()
            .unwrap()
            .text
            .clone();
        let receiver_new_balance = serde_json::from_str::<BalanceResult>(&receiver_new_balance)
            .unwrap()
            .balance;
        let receiver_new_balance: U256 = U256::from_dec_str(&receiver_new_balance).unwrap();
        println!("sender_new_balance: {sender_new_balance}");
        println!("receiver_new_balance: {receiver_new_balance}");

        let sender_res = sender_opening_balance - sender_new_balance;
        let sender_expected = U256::from(100);
        assert_eq!(sender_res, sender_expected);

        let receiver_res = receiver_new_balance - receiver_opening_balance;
        let receiver_expected = U256::from(100);
        assert_eq!(receiver_res, receiver_expected);
    }

    #[tokio::test]
    async fn test_usdc() {
        let balance_wei = WEI_IN_ETHER * 10000;
        let service = EthServer::new(URL).await.unwrap();
        let result = service.get_usdc(balance_wei).await;
        assert!(result.is_ok())
    }
}
