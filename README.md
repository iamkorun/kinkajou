<p align="center">
  <h1 align="center">kinkajou</h1>
  <p align="center">Find missing and dead env vars before they find you</p>
</p>

<p align="center">
  <a href="https://github.com/iamkorun/kinkajou/actions/workflows/ci.yml"><img src="https://github.com/iamkorun/kinkajou/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://crates.io/crates/kinkajou"><img src="https://img.shields.io/crates/v/kinkajou.svg" alt="crates.io"></a>
  <a href="https://github.com/iamkorun/kinkajou/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT"></a>
  <a href="https://github.com/iamkorun/kinkajou/stargazers"><img src="https://img.shields.io/github/stars/iamkorun/kinkajou?style=social" alt="Stars"></a>
  <a href="https://buymeacoffee.com/iamkorun"><img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-ffdd00?logo=buy-me-a-coffee&logoColor=black" alt="Buy Me a Coffee"></a>
</p>

---

<!-- TODO: Add demo GIF -->

## The Problem

It's 2 AM. You just pushed a critical hotfix. The deploy pipeline goes green. The service starts. Then — three seconds later — a panic: `environment variable not found: STRIPE_WEBHOOK_SECRET`. The variable existed in your local `.env`. It was not in production. Your `.env.example` was two months out of date. Nobody noticed.

That's the missing-var nightmare. Every app that touches environment variables lives with this risk. You add a new feature, wire up a new `env::var("PAYMENTS_ENDPOINT")`, ship it — and forget to tell anyone that the server needs a new secret. CI won't catch it. Tests won't catch it (they use fixtures). The first thing that catches it is a crash in prod.

Then there's the other side: the dead-var nightmare. `.env` files accumulate. `OLD_REDIS_URL`. `LEGACY_STRIPE_KEY`. `DEBUG_VERBOSE`. Variables that were needed six months ago, rotated after a security review, or replaced by a new name — but never cleaned up. Dead vars in `.env` files are noise at best, a security audit flag at worst. The credential that nobody uses is the credential nobody rotates.

## The Solution

**kinkajou** cross-references your source code against every `.env` file in your project and tells you exactly what's broken.

Named after the [kinkajou](https://en.wikipedia.org/wiki/Kinkajou) — a small nocturnal rainforest mammal that hunts in the dark by touch and smell. It finds things that hide. So does this tool.

```
$ kinkajou

  MISSING  referenced in code, not in any .env
  ──────────────────────────────────────────────────────────────────
  DATABASE_URL        src/db.rs:14          env::var("DATABASE_URL")
  STRIPE_SECRET       src/payments.rs:8     env::var("STRIPE_SECRET")
  REDIS_URL           src/cache.rs:23       env::var("REDIS_URL")

  DEAD  defined in .env, never read by code
  ──────────────────────────────────────────────────────────────────
  OLD_API_KEY         .env
  DEBUG_VERBOSE       .env.local

  ✗ 3 missing (will crash at runtime), 2 dead (safe to remove)
```

## Quick Start

```sh
cargo install kinkajou
cd your-project/
kinkajou
```

## Installation

### From crates.io

```sh
cargo install kinkajou
```

### From source

```sh
git clone https://github.com/iamkorun/kinkajou.git
cd kinkajou
cargo install --path .
```

### Future

Pre-built binaries, Homebrew, and Scoop packages are planned. Follow the repo to be notified.

## Usage

### Basic scan (current directory)

```sh
kinkajou
```

### Scan a specific path

```sh
kinkajou /path/to/project
```

### CI mode — exit 1 if any issues found

```sh
kinkajou --check
# Exit 0: nothing missing, nothing dead
# Exit 1: missing or dead vars found
# Exit 2: bad path or unreadable files
```

### Report only missing vars

```sh
kinkajou --only missing

  MISSING  referenced in code, not in any .env
  ──────────────────────────────────────────────────────────────────
  DATABASE_URL        src/db.rs:14          env::var("DATABASE_URL")
  STRIPE_SECRET       src/payments.rs:8     env::var("STRIPE_SECRET")
```

### Report only dead vars

```sh
kinkajou --only dead

  DEAD  defined in .env, never read by code
  ──────────────────────────────────────────────────────────────────
  OLD_API_KEY         .env
```

### Ignore generated directories

```sh
kinkajou --ignore "vendor/**"
```

### Verbose — show every file scanned

```sh
kinkajou --verbose
  scanning src/main.rs
  scanning src/db.rs
  scanning src/payments.rs
  scanning .env
  scanning .env.local
  ...
```

## Flags

| Flag | Short | Description |
|------|-------|-------------|
| `[PATH]` | | Directory to scan (defaults to `.`) |
| `--check` | | Exit 1 if any missing or dead vars found (CI mode) |
| `--only missing\|dead` | | Report only one category |
| `--ignore <GLOB>` | | Skip paths matching this glob |
| `--verbose` | `-v` | Show files as they are scanned |
| `--help` | `-h` | Print help |
| `--version` | `-V` | Print version |

Set `NO_COLOR=1` to disable colored output.

## Scanned Languages

| Language | Patterns detected |
|----------|-------------------|
| Rust | `env::var("KEY")`, `env!("KEY")`, `std::env::var("KEY")` |
| Python | `os.environ["KEY"]`, `os.environ.get("KEY")`, `os.getenv("KEY")` |
| JavaScript / TypeScript | `process.env.KEY`, `process.env["KEY"]`, `import.meta.env.KEY` |
| Go | `os.Getenv("KEY")`, `os.LookupEnv("KEY")` |
| Shell | `$KEY`, `${KEY}`, `"$KEY"` |

## Scanned .env Files

`.env`, `.env.local`, `.env.example`, `.env.sample`, `.env.development`, `.env.production`, `.env.test`

## Default-Ignored Directories

`target/`, `node_modules/`, `.git/`, `dist/`, `build/`, `__pycache__/`, `.venv/`, `venv/`, `.next/`, `.nuxt/`

## Exit Codes

| Code | Meaning |
|------|---------|
| `0` | No missing, no dead |
| `1` | Missing or dead vars found (only in `--check` mode) |
| `2` | Runtime error (bad path, permission denied) |

## CI Integration

Add kinkajou to your GitHub Actions workflow to catch missing vars before they reach production:

```yaml
name: Env Var Check
on: [push, pull_request]

jobs:
  env-check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Install kinkajou
        run: cargo install kinkajou

      - name: Check env vars
        run: kinkajou --check --only missing
```

## Features

- **Cross-language** — scans Rust, Python, JavaScript, TypeScript, Go, and Shell in one pass
- **Multi-env aware** — checks `.env`, `.env.local`, `.env.example`, `.env.sample`, and environment-specific variants
- **Two-way analysis** — catches both missing vars (runtime crashes) and dead vars (stale config)
- **CI-ready** — `--check` mode exits 1 on any issues; works with any CI pipeline
- **Zero config** — runs against your project directory with no setup required
- **Colored output** — respects `NO_COLOR`; no panics on malformed files

## Why kinkajou?

Most env-checking tools do one thing: diff `.env` against `.env.example`. That's useful, but it doesn't tell you what your *code* actually reads. kinkajou does both sides of the analysis: it reads your source files to find every `os.getenv` and `process.env`, and it reads your `.env` files to find everything declared. The mismatch is what matters.

It pairs naturally with [potto](https://github.com/iamkorun/potto) — potto keeps `.env` and `.env.example` in sync; kinkajou keeps your code and your env files in sync.

## Contributing

Contributions are welcome. Open an issue first to discuss what you'd like to change.

```sh
git clone https://github.com/iamkorun/kinkajou.git
cd kinkajou
cargo test
```

## License

[MIT](LICENSE)

---

## Star History

<a href="https://star-history.com/#iamkorun/kinkajou&Date">
  <img src="https://api.star-history.com/svg?repos=iamkorun/kinkajou&type=Date" alt="Star History Chart" width="600">
</a>

---

<p align="center">
  <a href="https://buymeacoffee.com/iamkorun"><img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" alt="Buy Me a Coffee" width="200"></a>
</p>
