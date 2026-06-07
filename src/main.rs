mod api;
mod cli;
mod config;
mod tui;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Command};
use config::Config;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let filter = if cli.verbose {
        EnvFilter::new("debug")
    } else if let Ok(val) = std::env::var("RUST_LOG") {
        EnvFilter::new(val)
    } else {
        EnvFilter::new("info")
    };

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .init();

    let config = Config::load()?;

    let api_key = cli
        .api_key
        .clone()
        .or(config.api_key.clone())
        .or_else(|| std::env::var("OPENROUTER_API_KEY").ok());

    let api_key = api_key
        .ok_or_else(|| anyhow::anyhow!("No API key. Set OPENROUTER_API_KEY or use -k <key>"))?;

    let model = cli
        .model
        .clone()
        .unwrap_or_else(|| config.default_model.clone());
    let temperature = cli.temperature.unwrap_or(config.temperature);
    let top_p = cli.top_p.unwrap_or(config.top_p);
    let max_tokens = cli.max_tokens.unwrap_or(config.max_tokens);
    let search_context = cli
        .search_context
        .as_ref()
        .map(|s| s.as_str().to_string())
        .unwrap_or(config.search_context.clone());
    let stream = cli.effective_stream();

    match &cli.command {
        Command::Ask(_) | Command::Search(_) | Command::Reason(_) | Command::Research(_) => {
            let query = cli.query();
            if query.is_empty() {
                anyhow::bail!("No query provided");
            }

            let target_model = model;
            if target_model.is_empty() {
                anyhow::bail!("No model specified");
            }

            if stream {
                run_streaming(
                    &api_key,
                    &target_model,
                    &query,
                    temperature,
                    top_p,
                    max_tokens,
                    &search_context,
                    cli.no_citations,
                    cli.json,
                )
                .await?;
            } else {
                run_non_streaming(
                    &api_key,
                    &target_model,
                    &query,
                    temperature,
                    top_p,
                    max_tokens,
                    &search_context,
                    cli.no_citations,
                    cli.json,
                )
                .await?;
            }
        }
        Command::Chat => {
            let default_model = cli.default_model_for_command();
            let chat_model = if model == config.default_model {
                default_model.to_string()
            } else {
                model.clone()
            };

            run_tui(
                &chat_model,
                &api_key,
                temperature,
                top_p,
                max_tokens,
                &search_context,
                cli.no_citations,
            )?;
        }
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn run_streaming(
    api_key: &str,
    model: &str,
    query: &str,
    temperature: f32,
    top_p: f32,
    max_tokens: u32,
    search_context: &str,
    no_citations: bool,
    json: bool,
) -> Result<()> {
    let client = api::OpenRouterClient::new(api_key.to_string())?;
    let request = api::build_request(
        model,
        query,
        Some(temperature),
        Some(top_p),
        Some(max_tokens),
        search_context,
        true,
    );

    let mut stream = client.chat_stream(&request).await?;

    use futures::StreamExt;
    let mut full_content = String::new();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        for choice in chunk.choices {
            if let Some(content) = choice.delta.content {
                if !no_citations {
                    print!("{}", content);
                } else {
                    let cleaned = strip_citations(&content);
                    print!("{}", cleaned);
                }
                full_content.push_str(&content);
            }
        }
    }

    if json {
        println!();
        let output = serde_json::json!({
            "model": model,
            "content": full_content,
        });
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!();
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn run_non_streaming(
    api_key: &str,
    model: &str,
    query: &str,
    temperature: f32,
    top_p: f32,
    max_tokens: u32,
    search_context: &str,
    no_citations: bool,
    json: bool,
) -> Result<()> {
    let client = api::OpenRouterClient::new(api_key.to_string())?;
    let request = api::build_request(
        model,
        query,
        Some(temperature),
        Some(top_p),
        Some(max_tokens),
        search_context,
        false,
    );

    let response = client.chat(&request).await?;

    if json {
        println!("{}", serde_json::to_string_pretty(&response)?);
    } else if let Some(choice) = response.choices.first() {
        let content = &choice.message.content;
        if no_citations {
            println!("{}", strip_citations(content));
        } else {
            println!("{}", content);
        }
    }

    Ok(())
}

fn run_tui(
    model: &str,
    api_key: &str,
    temperature: f32,
    top_p: f32,
    max_tokens: u32,
    search_context: &str,
    no_citations: bool,
) -> Result<()> {
    use crossterm::{
        execute,
        terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    };
    use ratatui::backend::CrosstermBackend;
    use ratatui::Terminal;
    use std::io;

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = tui::App::new(
        model.to_string(),
        api_key.to_string(),
        temperature,
        top_p,
        max_tokens,
        search_context.to_string(),
        no_citations,
    );

    let res = run_tui_app(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    res?;
    Ok(())
}

fn run_tui_app(
    terminal: &mut ratatui::Terminal<ratatui::backend::CrosstermBackend<std::io::Stdout>>,
    app: &mut tui::App,
) -> Result<()> {
    loop {
        terminal.draw(|f| app.draw(f))?;

        if app.should_quit() {
            return Ok(());
        }

        let event = crossterm::event::read()?;
        app.handle_event(event);
    }
}

fn strip_citations(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut result = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '[' {
            let mut j = i + 1;
            let mut has_digit = false;
            while j < chars.len() {
                let c = chars[j];
                if c.is_ascii_digit() {
                    has_digit = true;
                } else if c == ',' || c == ' ' {
                } else if c == ']' && has_digit {
                    j += 1;
                    break;
                } else {
                    break;
                }
                j += 1;
            }
            if j < chars.len() && has_digit && j > i + 1 {
                i = j;
                continue;
            }
            result.push('[');
            i += 1;
        } else {
            result.push(chars[i]);
            i += 1;
        }
    }
    result
}
