use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Debug, Clone, ValueEnum)]
pub enum SearchContext {
    Low,
    Medium,
    High,
}

impl SearchContext {
    pub fn as_str(&self) -> &'static str {
        match self {
            SearchContext::Low => "low",
            SearchContext::Medium => "medium",
            SearchContext::High => "high",
        }
    }
}

#[derive(Debug, Parser)]
#[command(name = "pc", about = "Perplexity CLI via OpenRouter")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,

    #[arg(short = 'm', long = "model", global = true)]
    pub model: Option<String>,

    #[arg(short = 'k', long = "api-key", global = true)]
    pub api_key: Option<String>,

    #[arg(long = "temperature", global = true)]
    pub temperature: Option<f32>,

    #[arg(long = "top-p", global = true)]
    pub top_p: Option<f32>,

    #[arg(long = "max-tokens", global = true)]
    pub max_tokens: Option<u32>,

    #[arg(long = "search-context", global = true)]
    pub search_context: Option<SearchContext>,

    #[arg(long = "stream", default_value = "true", global = true)]
    pub stream: bool,

    #[arg(long = "no-stream", global = true)]
    pub no_stream: bool,

    #[arg(long = "no-citations", global = true)]
    pub no_citations: bool,

    #[arg(long = "json", global = true)]
    pub json: bool,

    #[arg(short = 'v', long = "verbose", global = true)]
    pub verbose: bool,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Ask(AskArgs),
    Search(SearchArgs),
    Reason(ReasonArgs),
    Research(ResearchArgs),
    Chat,
}

#[derive(Debug, Args)]
pub struct AskArgs {
    pub query: Vec<String>,
}

#[derive(Debug, Args)]
pub struct SearchArgs {
    pub query: Vec<String>,
}

#[derive(Debug, Args)]
pub struct ReasonArgs {
    pub query: Vec<String>,
}

#[derive(Debug, Args)]
pub struct ResearchArgs {
    pub query: Vec<String>,
}

impl Cli {
    pub fn effective_stream(&self) -> bool {
        if self.no_stream {
            false
        } else {
            self.stream
        }
    }

    pub fn query(&self) -> String {
        match &self.command {
            Command::Ask(args) => args.query.join(" "),
            Command::Search(args) => args.query.join(" "),
            Command::Reason(args) => args.query.join(" "),
            Command::Research(args) => args.query.join(" "),
            Command::Chat => String::new(),
        }
    }

    pub fn default_model_for_command(&self) -> &'static str {
        match &self.command {
            Command::Ask(_) => "perplexity/sonar-pro",
            Command::Search(_) => "perplexity/sonar",
            Command::Reason(_) => "perplexity/sonar-reasoning-pro",
            Command::Research(_) => "perplexity/sonar-deep-research",
            Command::Chat => "perplexity/sonar-pro",
        }
    }
}
