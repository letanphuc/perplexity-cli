# Perplexity CLI (`pc`)

A Rust CLI tool for Perplexity search and chat via the [OpenRouter](https://openrouter.ai) API.

## Installation

```bash
cargo build --release
cp target/release/pc /usr/local/bin/
```

## Setup

Set your OpenRouter API key:

```bash
export OPENROUTER_API_KEY="sk-or-..."
```

Optionally, create a config file at `~/.config/perplexitycli/config.toml`:

```toml
default_model = "perplexity/sonar-pro"
temperature = 0.7
max_tokens = 4096
search_context = "medium"
```

## Usage

### One-shot commands

```bash
pc ask "What is Rust?"
pc search "latest AI research 2025"
pc reason "explain monads"
pc research "history of quantum computing"
```

### Interactive chat

```bash
pc chat
```

Keybindings:

| Key | Action |
|-----|--------|
| `Alt+Enter` | Submit message |
| `Ctrl+C` | Quit |
| `Ctrl+M` | Switch model |
| `Ctrl+S` | Save conversation |
| `Ctrl+Y` | Copy last response |
| `↑` / `↓` | Scroll chat history |

### Options

```
pc ask -m perplexity/sonar-reasoning-pro --temperature 0.3 "query"
pc search --no-citations "query"
pc ask --stream=false "query"
pc ask --json "query"
pc ask --search-context high "query"
```

| Flag | Description |
|------|-------------|
| `-m`, `--model` | Model to use |
| `-k`, `--api-key` | API key (overrides env) |
| `--temperature` | Sampling temperature (default: 0.7) |
| `--top-p` | Nucleus sampling (default: 1.0) |
| `--max-tokens` | Max output tokens (default: 4096) |
| `--search-context` | Search depth: `low`, `medium`, `high` |
| `--no-citations` | Strip citation markers from output |
| `--stream` / `--no-stream` | Toggle streaming (default: on) |
| `--json` | Output as JSON |
| `-v`, `--verbose` | Debug logging |

### Models

Available Perplexity models via OpenRouter:

- `perplexity/sonar` — Fast search
- `perplexity/sonar-pro` — General Q&A (default for `ask`)
- `perplexity/sonar-pro-search` — Pro with search
- `perplexity/sonar-reasoning-pro` — Complex reasoning
- `perplexity/sonar-deep-research` — Deep research

## Environment

| Variable | Description |
|----------|-------------|
| `OPENROUTER_API_KEY` | API key (required) |
| `RUST_LOG` | Log level (`error`, `info`, `debug`) |
