[![Rust](https://github.com/luke-lorenzini/agenetic-trader/actions/workflows/rust.yml/badge.svg)](https://github.com/luke-lorenzini/agenetic-trader/actions/workflows/rust.yml)

# Agentic Trader

Welcome to the demo. This PoC will utilizes the Model Context Protocol in conjunction with an LLM to parse and process natural language queries with a Foundry (Anvil) backend.

## Quick use

Ensure that Anvil is running.

Start Anvil:

```bash
anvil --fork-url https://eth-mainnet.g.alchemy.com/v2/4UjEl1ULr2lQYsGR5n7gGKd3pzgAzxKs --fork-block-number 23067802
```

The list of valid user names is:

"alice", "bob", "charlie", "dave", "eve", "frank", "grace", "heidi", "ivan", "judy",

## Test Suite

Run the test suite:

```bash
cargo nextest run
```

A note on tests, please see the test `test_transfer` in `ether_server.rs` regarding an outstanding issue.

## Sample use cases

Consider typing the following commands, pasting directly from the README causes issues in some terminals.

Run the client:

```bash
cargo r
```

Make a transfer:

```bash
send 1 ETH from Alice to Bob
```

Query a balance:

```bash
How much ETH does Alice have?
```

```bash
How much USDC does Bob have?
```

Check if uniswap is deployed:

```bash
Is Uniswap V2 Router (0x7a250d5630B4cF539739dF2C5dAcb4c659F2488D) deployed?
```

## Notes

This is still largely a PoC. There are some unwraps scattered throughout which need to be removed. Also, more robust error handling needs to be added as this is mostly "happy path" PoC.
