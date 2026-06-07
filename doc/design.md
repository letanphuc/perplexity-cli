# Design: Perplexity CLI

A Rust command-line tool for Perplexity search/chat via OpenRouter.

## Architecture

```
src/
  main.rs       — Entry point, dispatch to CLI or TUI
  cli.rs        — clap argument parsing
  api.rs        — OpenRouter HTTP client (streaming + non-streaming)
  tui.rs        — ratatui interactive chat UI
  config.rs     — Config loading (env, file, CLI args)
```

## OpenRouter API

- Base URL: `https://openrouter.ai/api/v1`
- Endpoint: `POST /chat/completions`
- Auth: `Authorization: Bearer <key>`
- Referrer: `perplexity-cli` (custom)

### Perplexity Models

| ID | Context | $/M in | $/M out | Purpose |
|---|---|---|---|---|
| `perplexity/sonar` | 127k | $1 | $1 | Fast lightweight search |
| `perplexity/sonar-pro` | 200k | $3 | $15 | General Q&A + search |
| `perplexity/sonar-pro-search` | 200k | $3 | $15 | Agentic pro search (newest) |
| `perplexity/sonar-reasoning-pro` | 128k | $2 | $8 | Complex reasoning |
| `perplexity/sonar-deep-research` | 128k | $2 | $8 | Multi-step deep research |

### API Parameters

```json
{
  "model": "perplexity/sonar-pro",
  "messages": [{"role": "user", "content": "..."}],
  "stream": true,
  "temperature": 0.7,
  "top_p": 1.0,
  "max_tokens": 4096,
  "web_search_options": {
    "search_context_size": "medium"
  }
}
```

OpenRouter-specific headers/params:
- `HTTP-Referer` header (set to app name)
- `transforms` (optional, e.g. middle-out compression)

## CLI Commands

| Command | Default Model | Description |
|---|---|---|
| `pc ask "query"` | `perplexity/sonar-pro` | One-shot Q&A |
| `pc search "query"` | `perplexity/sonar` | Quick web search |
| `pc reason "query"` | `perplexity/sonar-reasoning-pro` | Complex analysis |
| `pc research "query"` | `perplexity/sonar-deep-research` | Deep research report |
| `pc chat` | `perplexity/sonar-pro` | TUI interactive chat |

### Global Options

```
-m, --model <id>           Override model (any OpenRouter model)
-k, --api-key <key>        API key (env: OPENROUTER_API_KEY)
    --temperature <0..2>   Sampling temperature (default: 0.7)
    --top-p <0..1>         Nucleus sampling (default: 1.0)
    --max-tokens <int>     Max output tokens (default: 4096)
    --search-context <low|medium|high>   Web search depth (default: medium)
    --stream               Stream tokens as they arrive (default: on)
    --no-stream            Wait for full response
    --no-citations         Strip citation markers from output
    --json                 Output raw JSON response
-v, --verbose              Debug logging
```

## Config

File: `~/.config/perplexitycli/config.toml`

```toml
api_key = "sk-or-v1-..."
default_model = "perplexity/sonar-pro"
temperature = 0.7
max_tokens = 4096
search_context = "medium"
```

Priority: CLI flag > env var > config file

## TUI

Built with ratatui + crossterm.

### Layout
```
┌─ Perplexity CLI ─────────────────────────────┐
│                                               │
│  [Chat history area — scrollable]             │
│                                               │
│  ┌─ User ──────────────────────────────────┐ │
│  │ What is the capital of France?          │ │
│  └──────────────────────────────────────────┘ │
│  ┌─ Sonar Pro ─────────────────────────────┐ │
│  │ Paris is the capital of France...       │ │
│  │ (streaming token by token)              │ │
│  └──────────────────────────────────────────┘ │
│                                               │
├───────────────────────────────────────────────┤
│ [    input    ] ← typing/editing              │
│                                               │
│ ^S save │ ^Y copy │ ^M model │ ^C quit       │
└───────────────────────────────────────────────┘
```

### Features
- Chat history scrollback (PgUp/PgDn, mouse wheel)
- Streaming token display
- Multi-line input (Alt+Enter to submit)
- Model switcher popup (Ctrl+M)
- Save conversation to file (Ctrl+S)
- Copy last response (Ctrl+Y)
- ^C quits

## Dependencies

```toml
[dependencies]
clap = { version = "4", features = ["derive"] }
ratatui = "0.28"
crossterm = "0.28"
reqwest = { version = "0.12", features = ["json", "stream"] }
tokio = { version = "1", features = ["full"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
toml = "0.8"
dirs = "5"
futures = "0.3"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
```

## Build & Run

```bash
cargo build --release
./target/release/pc ask "what's new in Rust 2026?"
./target/release/pc chat
```

## Environment

- `OPENROUTER_API_KEY` — API key for OpenRouter
- `RUST_LOG` — Log level (error, warn, info, debug, trace)
