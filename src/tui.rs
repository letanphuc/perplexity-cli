use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
    Frame,
};
use std::collections::VecDeque;
use tokio::sync::mpsc;

use crate::api::OpenRouterClient;

pub struct Message {
    pub role: String,
    pub content: String,
}

enum InputMode {
    Normal,
    ModelSelect,
}

pub struct App {
    messages: VecDeque<Message>,
    input: String,
    scroll_offset: u16,
    streaming_content: String,
    is_streaming: bool,
    model: String,
    api_key: String,
    temperature: f32,
    top_p: f32,
    max_tokens: u32,
    search_context: String,
    no_citations: bool,
    input_mode: InputMode,
    models: Vec<String>,
    model_select_index: usize,
    status_line: String,
    api_tx: Option<mpsc::UnboundedSender<String>>,
    response_rx: Option<mpsc::UnboundedReceiver<String>>,
    should_quit: bool,
}

impl App {
    pub fn new(
        model: String,
        api_key: String,
        temperature: f32,
        top_p: f32,
        max_tokens: u32,
        search_context: String,
        no_citations: bool,
    ) -> Self {
        let models = vec![
            "perplexity/sonar".to_string(),
            "perplexity/sonar-pro".to_string(),
            "perplexity/sonar-pro-search".to_string(),
            "perplexity/sonar-reasoning-pro".to_string(),
            "perplexity/sonar-deep-research".to_string(),
        ];

        let model_select_index = models.iter().position(|m| m == &model).unwrap_or(1);

        Self {
            messages: VecDeque::new(),
            input: String::new(),
            scroll_offset: 0,
            streaming_content: String::new(),
            is_streaming: false,
            model,
            api_key,
            temperature,
            top_p,
            max_tokens,
            search_context,
            no_citations,
            input_mode: InputMode::Normal,
            models,
            model_select_index,
            status_line: String::from("^C quit | Alt+Enter submit | ^M model"),
            api_tx: None,
            response_rx: None,
            should_quit: false,
        }
    }

    pub fn should_quit(&self) -> bool {
        self.should_quit
    }

    fn process_responses(&mut self) {
        if let Some(rx) = &mut self.response_rx {
            while let Ok(content) = rx.try_recv() {
                if content == "__DONE__" {
                    let mut final_content = std::mem::take(&mut self.streaming_content);
                    if self.no_citations {
                        final_content = Self::strip_citations(&final_content);
                    }
                    self.messages.push_back(Message {
                        role: "assistant".to_string(),
                        content: final_content,
                    });
                    self.is_streaming = false;
                } else {
                    self.streaming_content.push_str(&content);
                }
            }
        }
    }

    fn submit_message(&mut self) {
        if self.input.trim().is_empty() || self.is_streaming {
            return;
        }

        let query = std::mem::take(&mut self.input);
        self.messages.push_back(Message {
            role: "user".to_string(),
            content: query.clone(),
        });
        self.is_streaming = true;
        self.streaming_content.clear();
        self.status_line = String::from("Waiting for response...");

        let (tx, rx) = mpsc::unbounded_channel();
        self.response_rx = Some(rx);
        self.api_tx = Some(tx.clone());

        let api_key = self.api_key.clone();
        let model = self.model.clone();
        let temperature = self.temperature;
        let top_p = self.top_p;
        let max_tokens = self.max_tokens;
        let search_context = self.search_context.clone();

        tokio::spawn(async move {
            let client = match OpenRouterClient::new(api_key) {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(format!("Error: {}", e));
                    let _ = tx.send("__DONE__".to_string());
                    return;
                }
            };

            let request = crate::api::build_request(
                &model,
                &query,
                Some(temperature),
                Some(top_p),
                Some(max_tokens),
                &search_context,
                true,
            );

            match client.chat_stream(&request).await {
                Ok(mut stream) => {
                    use futures::StreamExt;
                    while let Some(chunk) = stream.next().await {
                        match chunk {
                            Ok(c) => {
                                for choice in c.choices {
                                    if let Some(content) = choice.delta.content {
                                        let _ = tx.send(content);
                                    }
                                }
                            }
                            Err(e) => {
                                let _ = tx.send(format!("\n[Error: {}]", e));
                            }
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(format!("Error: {}", e));
                }
            }
            let _ = tx.send("__DONE__".to_string());
        });
    }

    pub fn handle_event(&mut self, event: Event) {
        if let Event::Key(key) = event {
            if key.kind != KeyEventKind::Press {
                return;
            }

            match self.input_mode {
                InputMode::Normal => self.handle_normal_key(key),
                InputMode::ModelSelect => self.handle_model_select_key(key),
            }
        }
    }

    fn handle_normal_key(&mut self, key: event::KeyEvent) {
        match (key.modifiers, key.code) {
            (KeyModifiers::NONE, KeyCode::Char(c)) => {
                self.input.push(c);
            }
            (KeyModifiers::NONE, KeyCode::Backspace) => {
                self.input.pop();
            }
            (KeyModifiers::ALT, KeyCode::Enter) => {
                self.submit_message();
            }
            (KeyModifiers::CONTROL, KeyCode::Char('m')) => {
                self.input_mode = InputMode::ModelSelect;
            }
            (KeyModifiers::CONTROL, KeyCode::Char('c')) => {
                self.should_quit = true;
            }
            (KeyModifiers::CONTROL, KeyCode::Char('s')) => {
                self.save_conversation();
            }
            (KeyModifiers::CONTROL, KeyCode::Char('y')) => {
                self.copy_last_response();
            }
            (KeyModifiers::NONE, KeyCode::Up) | (KeyModifiers::NONE, KeyCode::PageUp) => {
                self.scroll_offset = self.scroll_offset.saturating_add(1);
            }
            (KeyModifiers::NONE, KeyCode::Down) | (KeyModifiers::NONE, KeyCode::PageDown) => {
                self.scroll_offset = self.scroll_offset.saturating_sub(1);
            }
            _ => {}
        }
    }

    fn handle_model_select_key(&mut self, key: event::KeyEvent) {
        match (key.modifiers, key.code) {
            (KeyModifiers::CONTROL, KeyCode::Char('c')) => {
                self.should_quit = true;
            }
            (KeyModifiers::NONE, KeyCode::Up) | (KeyModifiers::NONE, KeyCode::Char('k')) => {
                if self.model_select_index > 0 {
                    self.model_select_index -= 1;
                }
            }
            (KeyModifiers::NONE, KeyCode::Down) | (KeyModifiers::NONE, KeyCode::Char('j')) => {
                if self.model_select_index < self.models.len() - 1 {
                    self.model_select_index += 1;
                }
            }
            (KeyModifiers::NONE, KeyCode::Enter) => {
                self.model = self.models[self.model_select_index].clone();
                self.input_mode = InputMode::Normal;
                self.status_line = format!("Switched to {}", self.model);
            }
            (KeyModifiers::NONE, KeyCode::Esc) => {
                self.input_mode = InputMode::Normal;
            }
            _ => {}
        }
    }

    fn save_conversation(&mut self) {
        let ts = chrono::Local::now().format("%Y%m%d_%H%M%S");
        let path = std::path::PathBuf::from(format!("conversation_{}.txt", ts));
        let mut content = String::new();
        for msg in &self.messages {
            content.push_str(&format!("[{}]\n{}\n\n", msg.role, msg.content));
        }
        match std::fs::write(&path, &content) {
            Ok(_) => {
                self.status_line = format!("Saved to {}", path.display());
            }
            Err(e) => {
                self.status_line = format!("Failed to save: {}", e);
            }
        }
    }

    fn copy_last_response(&mut self) {
        let last = self.messages.iter().rev().find(|m| m.role == "assistant");
        if let Some(msg) = &last {
            self.status_line = format!("Last response: {} chars", msg.content.len());
        } else {
            self.status_line = String::from("No response to copy");
        }
    }

    pub fn draw(&mut self, f: &mut Frame) {
        self.process_responses();

        let main_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(1),
                Constraint::Length(3),
                Constraint::Length(1),
            ])
            .split(f.area());

        self.draw_chat_history(f, main_chunks[0]);
        self.draw_input_box(f, main_chunks[1]);
        self.draw_status_bar(f, main_chunks[2]);

        if let InputMode::ModelSelect = self.input_mode {
            self.draw_model_selector(f);
        }
    }

    fn draw_chat_history(&self, f: &mut Frame, area: Rect) {
        let mut lines: Vec<Line> = Vec::new();

        for msg in &self.messages {
            match msg.role.as_str() {
                "user" => {
                    lines.push(Line::from(vec![
                        Span::styled(
                            " You ",
                            Style::default()
                                .fg(Color::Cyan)
                                .add_modifier(Modifier::BOLD),
                        ),
                        Span::raw(" "),
                    ]));
                    for line in msg.content.lines() {
                        lines.push(Line::from(Span::raw(format!(" {}", line))));
                    }
                    lines.push(Line::from(""));
                }
                "assistant" => {
                    lines.push(Line::from(vec![
                        Span::styled(
                            " Assistant ",
                            Style::default()
                                .fg(Color::Green)
                                .add_modifier(Modifier::BOLD),
                        ),
                        Span::raw(" "),
                    ]));
                    for line in msg.content.lines() {
                        lines.push(Line::from(Span::raw(format!(" {}", line))));
                    }
                    lines.push(Line::from(""));
                }
                _ => {}
            }
        }

        if self.is_streaming && !self.streaming_content.is_empty() {
            lines.push(Line::from(vec![
                Span::styled(
                    " Assistant ",
                    Style::default()
                        .fg(Color::Green)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(" "),
            ]));
            for line in self.streaming_content.lines() {
                lines.push(Line::from(vec![
                    Span::raw(" "),
                    Span::styled(line, Style::default().fg(Color::Yellow)),
                ]));
            }
        }

        let text = Text::from(lines);
        let paragraph = Paragraph::new(text)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(" Perplexity CLI "),
            )
            .scroll((self.scroll_offset, 0))
            .wrap(Wrap { trim: true });

        f.render_widget(paragraph, area);
    }

    fn draw_input_box(&self, f: &mut Frame, area: Rect) {
        let title = format!(" Message ({}): ", self.model);
        let input_widget = Paragraph::new(self.input.as_str())
            .block(Block::default().borders(Borders::ALL).title(title))
            .wrap(Wrap { trim: true });

        f.render_widget(input_widget, area);

        if self.is_streaming {
            let spinner_area = Rect {
                x: area.x + area.width.saturating_sub(4),
                y: area.y,
                width: 3,
                height: 1,
            };
            let spinner = Paragraph::new("...").style(Style::default().fg(Color::Yellow));
            f.render_widget(spinner, spinner_area);
        }
    }

    fn draw_status_bar(&self, f: &mut Frame, area: Rect) {
        let status = Paragraph::new(self.status_line.as_str())
            .style(Style::default().fg(Color::DarkGray).bg(Color::Black));
        f.render_widget(status, area);
    }

    fn draw_model_selector(&self, f: &mut Frame) {
        let items: Vec<ListItem> = self
            .models
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let label = if i == self.model_select_index {
                    format!("> {}", m)
                } else {
                    format!("  {}", m)
                };
                ListItem::new(label)
            })
            .collect();

        let list = List::new(items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(" Select Model "),
            )
            .highlight_style(
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            );

        let popup_area = centered_rect(60, 40, f.area());
        f.render_widget(list, popup_area);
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
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_width = r.width * percent_x / 100;
    let popup_height = r.height * percent_y / 100;
    let x = r.x + (r.width.saturating_sub(popup_width)) / 2;
    let y = r.y + (r.height.saturating_sub(popup_height)) / 2;
    Rect::new(x, y, popup_width, popup_height)
}
