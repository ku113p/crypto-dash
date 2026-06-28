# crypto-dash

A personal crypto portfolio dashboard in Rust: fetches live balances across Bitcoin, Solana and
Ethereum (mainnet + Arbitrum), prices them in USD, persists snapshots over time, and serves an
always-on web dashboard with allocation and a value-over-time chart.

## Features

- **Live multi-chain balances** — BTC (mempool.space), SOL (Solana JSON-RPC `getBalance`),
  ETH on Ethereum mainnet **and** Arbitrum (`eth_getBalance` over multiple addresses).
- **USD pricing** via CoinGecko, total portfolio value and per-asset allocation.
- **History** — a background task snapshots the total into SQLite every 15s; `/history` powers a
  line chart of value over time.
- **Web dashboard** at `/` — total, allocation bars, a "fiat to deploy" net-worth field, and a
  self-contained SVG chart (no external JS/CDN). Auto-refreshes.
- **JSON API** — `/portfolio` (with `?min_usd=` filter), `/portfolio/{symbol}`, `/history`.

## Architecture

```
src/
├── main.rs      app wiring: config + db + http client, background snapshotter, axum server
├── config.rs    Config::from_env() — all settings/secrets loaded once at startup
├── models.rs    domain types (Token, Chain, RPC response structs) + aggregation + unit tests
├── fetch.rs     BalanceSource trait + one impl per chain; build_portfolio() aggregates them
├── routes.rs    axum handlers + shared AppState
└── error.rs     AppError (thiserror) — also implements IntoResponse for HTTP errors
```

Notable design points:

- **`BalanceSource` trait** abstracts "a thing that fetches a balance → `Token`", with one impl
  per chain. Adding a new source (a DeFi protocol, a CEX, another L2) is a new struct + impl with
  no change to the aggregation loop — the open-set case where a trait beats an enum.
- **Shared state via `Arc<Mutex<Vec<Token>>>`** — the background task is the sole writer (hits the
  network once per interval); HTTP handlers read a clone of the cache, so requests never touch the
  network and CoinGecko rate limits are avoided.
- **Real error handling** — `?` + a `thiserror` `AppError` instead of panics on the hot path;
  the snapshotter logs and continues on a failed tick rather than dying.
- **Async throughout** — Tokio + axum 0.8; `reqwest` for HTTP; `sqlx` for embedded SQLite.
- **Structured logging** via `tracing`.

## Running

Requires the Rust toolchain (https://rustup.rs).

```bash
cp .env.example .env     # then fill in your own values
cargo run
```

Open http://127.0.0.1:3000 in a browser.

`.env` (gitignored) holds your config:

```
INFURA_KEY=...           # Infura project key for Ethereum + Arbitrum RPC
BTC_ADDRESS=bc1...
SOL_ADDRESS=...
ETH_ADDRESSES=0x...,0x...  # comma-separated
```

## Endpoints

| Route                  | Description                                  |
|------------------------|----------------------------------------------|
| `/`                    | HTML dashboard                               |
| `/portfolio`           | full portfolio as JSON (`?min_usd=N` filter) |
| `/portfolio/{symbol}`  | a single asset by symbol                     |
| `/history`             | snapshot history for the chart               |

## Tests

```bash
cargo test
```

## Stack

Rust · Tokio · axum 0.8 · reqwest · serde · sqlx (SQLite) · tracing · thiserror · dotenvy
