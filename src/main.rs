use std::io;
use std::process::Command;

use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem},
};

struct Context {
    name: String,
    cluster: String,
    namespace: String,
    is_current: bool,
}

struct App {
    contexts: Vec<Context>,
    selected: usize,
}

fn load_contexts() -> Result<Vec<Context>> {
    let output = Command::new("kubectl")
        .args(&["config", "get-contexts", "-o", "name"])
        .output()?;

    if !output.status.success() {
        anyhow::bail!(
            "kubectl config get-contexts failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let current_output = Command::new("kubectl")
        .args(&["config", "current-context"])
        .output()?;

    let current_context = if current_output.status.success() {
        String::from_utf8(current_output.stdout)?.trim().to_string()
    } else {
        String::new()
    };

    let stdout = String::from_utf8(output.stdout)?;
    let context_names: Vec<String> = stdout
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_string())
        .collect();

    let mut contexts = Vec::new();
    for name in context_names {
        let detail_output = Command::new("kubectl")
            .args(&["config", "get-contexts", &name])
            .output()?;

        let detail_stdout = String::from_utf8(detail_output.stdout)?;
        let lines: Vec<&str> = detail_stdout.lines().collect();

        let (cluster, namespace) = if lines.len() > 1 {
            let parts: Vec<&str> = lines[1].split_whitespace().collect();
            let cluster = if parts.len() > 2 { parts[2] } else { "" };
            let namespace = if parts.len() > 4 { parts[4] } else { "default" };
            (cluster.to_string(), namespace.to_string())
        } else {
            (String::new(), String::from("default"))
        };

        contexts.push(Context {
            is_current: name == current_context,
            name,
            cluster,
            namespace,
        });
    }

    Ok(contexts)
}

fn main() -> Result<()> {
    let contexts = load_contexts()?;
    if contexts.is_empty() {
        eprintln!("no kubectl contexts found");
        return Ok(());
    }

    let current_idx = contexts.iter().position(|c| c.is_current).unwrap_or(0);

    let mut app = App {
        contexts,
        selected: current_idx,
    };

    // setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = run_app(&mut terminal, &mut app);

    // teardown
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    // if app ended with a selection, do the switch
    if let Ok(Some(idx)) = res {
        let context = &app.contexts[idx];
        let status = Command::new("kubectl")
            .args(&["config", "use-context", &context.name])
            .status()?;

        // propagate failure if kubectl switch failed
        if !status.success() {
            std::process::exit(status.code().unwrap_or(1));
        }
    } else if let Err(err) = res {
        eprintln!("error: {err}");
        std::process::exit(1);
    }

    Ok(())
}

// returns Ok(Some(idx)) if user hit enter, Ok(None) if they quit
fn run_app<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
) -> Result<Option<usize>> {
    loop {
        terminal.draw(|f| {
            let size = f.area();

            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .margin(1)
                .constraints([Constraint::Min(1), Constraint::Length(1)].as_ref())
                .split(size);

            let items: Vec<ListItem> = app
                .contexts
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let marker = if c.is_current { "*" } else { " " };
                    let prefix = if i == app.selected { ">" } else { " " };
                    let content = Line::from(vec![
                        Span::raw(format!("{prefix}{marker} ")),
                        Span::styled(
                            &c.name,
                            Style::default().add_modifier(if i == app.selected {
                                Modifier::BOLD
                            } else {
                                Modifier::empty()
                            }),
                        ),
                        Span::raw(format!("  {}  [{}]", c.cluster, c.namespace)),
                    ]);
                    ListItem::new(content)
                })
                .collect();

            let list = List::new(items)
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title("kubectl contexts"),
                )
                .highlight_symbol("> ");

            f.render_widget(list, chunks[0]);

            let help = Line::from(vec![Span::raw(
                "j/k or ↑/↓ to move, enter to switch, q to quit",
            )]);
            let help_block = Block::default().title("help").borders(Borders::TOP);
            let paragraph = ratatui::widgets::Paragraph::new(help)
                .block(help_block)
                .alignment(Alignment::Left);
            f.render_widget(paragraph, chunks[1]);
        })?;

        if event::poll(std::time::Duration::from_millis(250))? {
            if let Event::Key(key) = event::read()? {
                // ignore key repeats on some platforms
                if key.kind == KeyEventKind::Release {
                    continue;
                }

                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => return Ok(None),
                    KeyCode::Down | KeyCode::Char('j') => {
                        if app.selected + 1 < app.contexts.len() {
                            app.selected += 1;
                        }
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        if app.selected > 0 {
                            app.selected -= 1;
                        }
                    }
                    KeyCode::Enter => return Ok(Some(app.selected)),
                    _ => {}
                }
            }
        }
    }
}
