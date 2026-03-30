# Redis Dash

Redis Dash is a small Tauri desktop app for taking a read-only snapshot of a standalone Redis instance.

It lets you connect with:
- `host`
- `port`
- `password`

After connecting, it shows:
- Redis version
- Redis mode
- connected clients
- used memory
- database summary
- a small sampled key list with key type and TTL

## Scope

This app intentionally stays small:
- standalone Redis only
- optional password only
- no TLS
- no Sentinel
- no Cluster support
- no key editing

## Stack

- Tauri 2
- React 19
- TypeScript
- Rust
- `redis-rs`

## Development

Install dependencies:

```bash
pnpm install
```

Run the desktop app in development:

```bash
pnpm tauri dev
```

## Tests And Build

Frontend tests:

```bash
pnpm test --run src/App.test.tsx
```

Rust tests:

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

Production frontend build:

```bash
pnpm build
```

## Quick Local Redis

Start a password-protected local Redis container:

```bash
docker run --rm -p 6380:6379 redis:8-alpine redis-server --requirepass secret123
```

Optional sample data:

```bash
redis-cli -p 6380 AUTH secret123
redis-cli -p 6380 -a secret123 SET session:123 active
redis-cli -p 6380 -a secret123 EXPIRE session:123 300
redis-cli -p 6380 -a secret123 LPUSH jobs queued
```

Then connect in the app with:
- host: `127.0.0.1`
- port: `6380`
- password: `secret123`
