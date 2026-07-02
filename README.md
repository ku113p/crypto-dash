# crypto-dash

A personal crypto net-worth dashboard in Rust: aggregates on-chain balances, DeFi/staking
positions, and manually-tracked off-chain holdings into a single true net worth, breaks it down by
chain/category/deployment status, and projects a yield-only growth forecast — all served from a
self-contained axum app with no external JS/CSS.

![dashboard screenshot](docs/screenshot.png)

*(screenshot uses anonymized placeholder data, not real holdings)*

## Features

- **True net worth across sources** — native BTC/ETH/SOL, Aave-supplied USDC/USDT0 (Arbitrum), Sky
  savings (sUSDS, ERC-4626), free stablecoins, Solana SPL tokens (jitoSOL), and manually-tracked
  off-chain/CEX holdings (`holdings.toml`) — anything CoinGecko doesn't price gets a manual rate.
- **Allocation analytics** — `/allocation` breaks the portfolio down by chain, by category
  (crypto/stablecoin/fiat), and by deployed-vs-idle capital; the dashboard renders it as three donut
  charts with a **Now / Future** toggle projecting the same breakdown N years out.
- **Growth projection** — a pure, unit-tested `project()` function simulates monthly compound
  growth per position (APY + monthly contribution from `projection.toml`); everything not
  configured for growth is held flat at today's price — no price speculation on BTC/ETH/SOL, yield
  only. Rendered as a milestone table (1/2/3/4/5/10y).
- **History** — a background task snapshots the total into SQLite every 5 minutes, pruned to the
  last 500 rows; `/history` powers a small sparkline.
- **Web dashboard** at `/` — dark/light theme (persisted), hover tooltips on every chart, fully
  self-contained SVG (no external JS/CDN). Auto-refreshes every 15s.
- **Resilient pricing** — a background price cache falls back to the last known-good CoinGecko
  prices on a failed fetch instead of zeroing out the dashboard.

## Architecture

```
src/
├── main.rs        app wiring: config + db + http client, background snapshotter, axum server
├── config.rs      Config::from_env() — all settings/secrets loaded once at startup
├── models.rs      domain types (Token, Chain, Category, RPC structs) + aggregation + unit tests
├── fetch.rs       BalanceSource trait + one impl per source; build_portfolio() aggregates them
├── projection.rs  pure growth-projection functions (project, project_tokens) + unit tests
├── routes.rs      axum handlers + shared AppState
└── error.rs       AppError (thiserror) — also implements IntoResponse for HTTP errors
```

Notable design points:

- **`BalanceSource` trait** abstracts "a thing that fetches a balance → `Vec<Token>`", with one impl
  per source (chain, DeFi protocol, or manual list). Adding a new source is a new struct + impl with
  no change to the aggregation loop — the open-set case where a trait beats an enum. Each source
  declares its own CoinGecko price ids via a default trait method, collected once before every fetch.
- **Shared state via `Arc<Mutex<Vec<Token>>>`** — the background task is the sole writer; HTTP
  handlers read a clone of the cache, so requests never touch the network.
- **Price cache with fallback** — prices are fetched once per tick; on failure, the last known-good
  prices are reused instead of the snapshot going to zero.
- **`project()` / `project_tokens()`** — pure functions with no I/O, deterministic, unit-tested.
  `project()` returns a month-by-month total; `project_tokens()` returns per-token future values so
  the same allocation-grouping logic can run on a projected future state.
- **Real error handling** — `?` + a `thiserror` `AppError` instead of panics on the hot path.
- **Async throughout** — Tokio + axum 0.8; `reqwest` for HTTP; `sqlx` for embedded SQLite.

## Running

Requires the Rust toolchain (https://rustup.rs).

```bash
cp .env.example .env                        # fill in your own RPC key + addresses
cp holdings.example.toml holdings.toml      # your off-chain/CEX holdings (optional)
cp projection.example.toml projection.toml  # your growth-projection assumptions (optional)
cargo run
```

Open http://127.0.0.1:3000 in a browser. `.env`, `holdings.toml`, and `projection.toml` are all
gitignored — never commit real addresses, API keys, or financial figures.

## Endpoints

| Route                    | Description                                          |
|---------------------------|-------------------------------------------------------|
| `/`                       | HTML dashboard                                         |
| `/portfolio`              | full portfolio as JSON (`?min_usd=N` filter)           |
| `/portfolio/{symbol}`     | a single asset by symbol                               |
| `/history`                | snapshot history for the sparkline                     |
| `/allocation`             | current breakdown by chain / category / deployment     |
| `/allocation/future?years=N` | same breakdown, projected N years forward           |
| `/projection?years=N`     | month-by-month growth projection                       |

## Tests

```bash
cargo test
```

## Stack

Rust · Tokio · axum 0.8 · reqwest · serde · sqlx (SQLite) · tracing · thiserror · dotenvy · toml
