//! Interactive terminal dashboard.
//!
//! The TUI reads through the typed `Service` API and runs mutating commands
//! through the `agentwt` binary so their output never corrupts the screen.

use std::{
    io::{self, IsTerminal},
    process::Command,
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use ratatui::{
    Frame,
    crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    layout::{Alignment, Constraint, Direction, Layout, Margin, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, Borders, Cell, Clear, HighlightSpacing, Paragraph, Row, Scrollbar,
        ScrollbarOrientation, ScrollbarState, Table, TableState, Tabs, Wrap,
    },
};

use crate::{
    Error, Result,
    api::{PrLookup, Snapshot, WorktreeInfo},
    worktree::Service,
};

const REFRESH_INTERVAL: Duration = Duration::from_secs(1);
const MIN_WIDTH: u16 = 40;
const MIN_HEIGHT: u16 = 14;
const SPINNER: [&str; 4] = ["|", "/", "-", "\\"];

pub fn run(service: Service) -> Result<()> {
    if !io::stdout().is_terminal() {
        return Err(Error::Message(
            "`agentwt ui` requires an interactive terminal".into(),
        ));
    }
    let mut terminal = ratatui::init();
    let result = (|| {
        let mut app = App::new(Arc::new(service))?;
        app.run(&mut terminal)
    })();
    ratatui::restore();
    result
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Worktrees,
    Agents,
    Doctor,
}

impl Tab {
    fn index(self) -> usize {
        match self {
            Self::Worktrees => 0,
            Self::Agents => 1,
            Self::Doctor => 2,
        }
    }

    fn next(self) -> Self {
        match self {
            Self::Worktrees => Self::Agents,
            Self::Agents => Self::Doctor,
            Self::Doctor => Self::Worktrees,
        }
    }

    fn previous(self) -> Self {
        match self {
            Self::Worktrees => Self::Doctor,
            Self::Agents => Self::Worktrees,
            Self::Doctor => Self::Agents,
        }
    }
}

/// Only one overlay is ever visible. Keeping the priority in one place stops
/// the help, confirm, input, and output panels from drawing on top of each
/// other when background work updates state while a panel is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Overlay {
    Message,
    Input,
    Confirm,
    Help,
}

#[derive(Debug, Clone)]
enum Confirm {
    Stop(String),
    Cleanup(String),
    /// Forget a record whose worktree is already gone.
    Forget(String),
    /// Remove the worktree AND the record when the worktree still exists.
    Discard(String),
    Reconcile,
    Gc,
    DoctorRepair,
}

impl Confirm {
    fn prompt(&self) -> String {
        match self {
            Self::Stop(name) => format!("Stop the agent running in `{name}`?"),
            Self::Cleanup(name) => {
                format!("Remove worktree and branch for `{name}`? Unmerged branches are refused.")
            }
            Self::Forget(name) => {
                format!("Forget `{name}`? The worktree is already gone; the branch is kept.")
            }
            Self::Discard(name) => format!(
                "Discard `{name}`? This stops any agent, then removes the worktree and branch, \
throwing away uncommitted and unmerged work."
            ),
            Self::Reconcile => {
                "Reconcile state, drop stale records, and prune Git metadata?".into()
            }
            Self::Gc => "Run gc: drop stale records and prune Git metadata?".into(),
            Self::DoctorRepair => "Prune stale Git worktree metadata?".into(),
        }
    }

    fn is_destructive(&self) -> bool {
        matches!(self, Self::Cleanup(_) | Self::Discard(_))
    }
}

#[derive(Debug, Clone)]
struct Input {
    prompt: String,
    value: String,
}

struct App {
    service: Arc<Service>,
    snapshot: Snapshot,
    tab: Tab,
    selected: usize,
    agent_selected: usize,
    status: String,
    should_quit: bool,
    help: bool,
    confirm: Option<Confirm>,
    input: Option<Input>,
    message: Option<String>,
    last_refresh: Instant,
    refresh_rx: Option<Receiver<Result<Snapshot>>>,
    pr_rx: Option<Receiver<Result<std::collections::HashMap<String, PrLookup>>>>,
    action_rx: Option<Receiver<Result<String>>>,
    pr_loading: bool,
    action_loading: bool,
    tick: usize,
    details_scroll: u16,
    doctor_scroll: u16,
    help_scroll: u16,
    message_scroll: u16,
}

impl App {
    fn new(service: Arc<Service>) -> Result<Self> {
        let snapshot = service.snapshot()?;
        Ok(Self {
            service,
            snapshot,
            tab: Tab::Worktrees,
            selected: 0,
            agent_selected: 0,
            status: "ready".into(),
            should_quit: false,
            help: false,
            confirm: None,
            input: None,
            message: None,
            last_refresh: Instant::now(),
            refresh_rx: None,
            pr_rx: None,
            action_rx: None,
            pr_loading: false,
            action_loading: false,
            tick: 0,
            details_scroll: 0,
            doctor_scroll: 0,
            help_scroll: 0,
            message_scroll: 0,
        })
    }

    fn run(&mut self, terminal: &mut ratatui::DefaultTerminal) -> Result<()> {
        loop {
            self.tick = self.tick.wrapping_add(1);
            self.poll_background();
            if self.last_refresh.elapsed() >= REFRESH_INTERVAL && self.refresh_rx.is_none() {
                self.start_refresh();
            }
            terminal.draw(|frame| self.draw(frame))?;
            if event::poll(Duration::from_millis(100))?
                && let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
            {
                self.handle_key(key);
            }
            if self.should_quit {
                break;
            }
        }
        Ok(())
    }

    fn active_overlay(&self) -> Option<Overlay> {
        if self.message.is_some() {
            Some(Overlay::Message)
        } else if self.input.is_some() {
            Some(Overlay::Input)
        } else if self.confirm.is_some() {
            Some(Overlay::Confirm)
        } else if self.help {
            Some(Overlay::Help)
        } else {
            None
        }
    }

    fn start_refresh(&mut self) {
        let service = Arc::clone(&self.service);
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(service.snapshot());
        });
        self.refresh_rx = Some(rx);
        self.last_refresh = Instant::now();
    }

    fn start_pr_refresh(&mut self) {
        if self.pr_rx.is_some() {
            self.status = "PR refresh is already running".into();
            return;
        }
        let service = Arc::clone(&self.service);
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(service.pr_statuses());
        });
        self.pr_rx = Some(rx);
        self.pr_loading = true;
        self.status = "refreshing PR status...".into();
    }

    fn run_action(&mut self, args: Vec<String>) {
        if self.action_rx.is_some() {
            self.status = "another action is still running".into();
            return;
        }
        let executable = match std::env::current_exe() {
            Ok(path) => path,
            Err(error) => {
                self.status = format!("cannot locate agentwt executable: {error}");
                return;
            }
        };
        let cwd = self.service.repo_root().to_owned();
        let mut full_args = vec![
            "--git".to_string(),
            self.service.git_executable().to_string_lossy().into_owned(),
            "--lock-timeout".to_string(),
            self.service.lock_timeout_secs().to_string(),
        ];
        full_args.extend(args);
        let status = format!("running agentwt {}...", full_args.join(" "));
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let output = Command::new(executable)
                .args(&full_args)
                .current_dir(&cwd)
                .output();
            let result = match output {
                Ok(output) if output.status.success() => {
                    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
                }
                Ok(output) => Err(Error::Message(format!(
                    "{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                ))),
                Err(error) => Err(Error::Io(error)),
            };
            let _ = tx.send(result);
        });
        self.action_rx = Some(rx);
        self.action_loading = true;
        self.status = status;
    }

    fn poll_background(&mut self) {
        if let Some(rx) = self.refresh_rx.take() {
            match rx.try_recv() {
                Ok(Ok(snapshot)) => {
                    self.snapshot = snapshot;
                    self.clamp_selection();
                    // Do not overwrite a message the user still needs to read.
                    if self.status == "ready" || self.status.starts_with("refreshed") {
                        self.status = "refreshed".into();
                    }
                }
                Ok(Err(error)) => self.status = format!("refresh failed: {error}"),
                Err(TryRecvError::Empty) => self.refresh_rx = Some(rx),
                Err(TryRecvError::Disconnected) => self.status = "refresh worker stopped".into(),
            }
        }
        if let Some(rx) = self.pr_rx.take() {
            match rx.try_recv() {
                Ok(Ok(_)) => {
                    self.pr_loading = false;
                    self.status = "PR status refreshed".into();
                    if self.refresh_rx.is_none() {
                        self.start_refresh();
                    }
                }
                Ok(Err(error)) => {
                    self.pr_loading = false;
                    self.status = format!("PR refresh failed: {error}");
                }
                Err(TryRecvError::Empty) => self.pr_rx = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    self.pr_loading = false;
                    self.status = "PR worker stopped".into();
                }
            }
        }
        if let Some(rx) = self.action_rx.take() {
            match rx.try_recv() {
                Ok(Ok(output)) => {
                    self.action_loading = false;
                    self.status = "done".into();
                    if !output.trim().is_empty() {
                        self.message = Some(output);
                        self.message_scroll = 0;
                    }
                    if self.refresh_rx.is_none() {
                        self.start_refresh();
                    }
                }
                Ok(Err(error)) => {
                    self.action_loading = false;
                    // The status line is one row wide; the error names the
                    // cause and the next step, so point at the output panel
                    // rather than truncating it here.
                    self.status = "action failed - see output".into();
                    self.message = Some(error.to_string());
                    self.message_scroll = 0;
                }
                Err(TryRecvError::Empty) => self.action_rx = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    self.action_loading = false;
                    self.status = "action worker stopped".into();
                }
            }
        }
    }

    fn clamp_selection(&mut self) {
        let previous = self.selected;
        if self.snapshot.worktrees.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.snapshot.worktrees.len() {
            self.selected = self.snapshot.worktrees.len() - 1;
        }
        if self.selected != previous {
            self.details_scroll = 0;
        }
        if self.snapshot.agents.is_empty() {
            self.agent_selected = 0;
        } else if self.agent_selected >= self.snapshot.agents.len() {
            self.agent_selected = self.snapshot.agents.len() - 1;
        }
    }

    fn selected_worktree(&self) -> Option<&WorktreeInfo> {
        self.snapshot.worktrees.get(self.selected)
    }

    fn selected_managed_name(&mut self) -> Option<String> {
        match self.selected_worktree() {
            Some(worktree) if worktree.managed => Some(worktree.name.clone()),
            Some(_) => {
                self.status = "external worktrees are read-only".into();
                None
            }
            None => None,
        }
    }

    fn handle_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }
        match self.active_overlay() {
            Some(Overlay::Message) => {
                self.handle_message_key(key);
                return;
            }
            Some(Overlay::Input) => {
                self.handle_input_key(key);
                return;
            }
            Some(Overlay::Confirm) => {
                self.handle_confirm_key(key);
                return;
            }
            Some(Overlay::Help) => {
                self.handle_help_key(key);
                return;
            }
            None => {}
        }
        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('?') => {
                self.help = true;
                self.help_scroll = 0;
            }
            KeyCode::Char('r') => self.start_refresh(),
            KeyCode::Char('p') => self.start_pr_refresh(),
            KeyCode::Tab => self.switch_tab(self.tab.next()),
            KeyCode::BackTab => self.switch_tab(self.tab.previous()),
            KeyCode::Char('1') => self.switch_tab(Tab::Worktrees),
            KeyCode::Char('2') => self.switch_tab(Tab::Agents),
            KeyCode::Char('3') => self.switch_tab(Tab::Doctor),
            KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
            KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
            KeyCode::PageDown => self.scroll_view(10),
            KeyCode::PageUp => self.scroll_view(-10),
            KeyCode::Home => self.reset_scroll(),
            KeyCode::End => self.scroll_to_end(),
            KeyCode::Char('n') if self.tab == Tab::Worktrees => {
                self.input = Some(Input {
                    prompt: "New session name".into(),
                    value: String::new(),
                });
            }
            KeyCode::Char('o') if self.tab == Tab::Worktrees => {
                if let Some(name) = self.selected_managed_name() {
                    self.run_action(vec!["open".into(), name]);
                }
            }
            KeyCode::Char('a') if self.tab == Tab::Worktrees => {
                if let Some(name) = self.selected_managed_name() {
                    self.run_action(vec!["open".into(), name, "--agent".into()]);
                }
            }
            KeyCode::Char('x') if self.tab == Tab::Worktrees => {
                if let Some(name) = self.selected_managed_name() {
                    self.confirm = Some(Confirm::Stop(name));
                }
            }
            KeyCode::Char('y') if self.tab == Tab::Worktrees => {
                if let Some(name) = self.selected_managed_name() {
                    self.run_action(vec!["sync".into(), name]);
                }
            }
            KeyCode::Char('d') if self.tab == Tab::Worktrees => {
                if let Some(name) = self.selected_managed_name() {
                    self.confirm = Some(Confirm::Cleanup(name));
                }
            }
            KeyCode::Char('f') if self.tab == Tab::Worktrees => {
                if let Some(name) = self.selected_managed_name() {
                    let present = self
                        .selected_worktree()
                        .map(|worktree| worktree.present)
                        .unwrap_or(false);
                    self.confirm = Some(forget_confirm(name, present));
                }
            }
            KeyCode::Char('R') => self.confirm = Some(Confirm::Reconcile),
            KeyCode::Char('G') => self.confirm = Some(Confirm::Gc),
            KeyCode::Char('D') => self.confirm = Some(Confirm::DoctorRepair),
            KeyCode::Esc => self.status = "ready".into(),
            _ => {}
        }
    }

    fn handle_confirm_key(&mut self, key: KeyEvent) {
        let Some(confirm) = self.confirm.take() else {
            return;
        };
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') => match confirm {
                Confirm::Stop(name) => self.run_action(vec!["stop".into(), name]),
                Confirm::Cleanup(name) => self.run_action(vec![
                    "cleanup".into(),
                    name,
                    "--yes".into(),
                    "--discard".into(),
                ]),
                Confirm::Discard(name) => self.run_action(vec![
                    "cleanup".into(),
                    name,
                    "--yes".into(),
                    "--discard".into(),
                ]),
                Confirm::Forget(name) => {
                    self.run_action(vec!["forget".into(), name, "--yes".into()])
                }
                Confirm::Reconcile => self.run_action(vec![
                    "reconcile".into(),
                    "--drop-stale".into(),
                    "--prune".into(),
                    "--yes".into(),
                ]),
                Confirm::Gc => self.run_action(vec!["gc".into(), "--yes".into()]),
                Confirm::DoctorRepair => {
                    self.run_action(vec!["doctor".into(), "--repair".into(), "--yes".into()])
                }
            },
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                self.status = "cancelled".into();
            }
            _ => self.confirm = Some(confirm),
        }
    }

    fn handle_input_key(&mut self, key: KeyEvent) {
        let Some(input) = self.input.as_mut() else {
            return;
        };
        match key.code {
            KeyCode::Esc => self.input = None,
            KeyCode::Enter => {
                let name = input.value.trim().to_owned();
                if name.is_empty() {
                    self.status = "session name cannot be empty".into();
                    return;
                }
                self.input = None;
                self.run_action(vec!["start".into(), name]);
            }
            KeyCode::Backspace => {
                input.value.pop();
            }
            KeyCode::Char(character) => input.value.push(character),
            _ => {}
        }
    }

    fn handle_help_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') => self.help = false,
            KeyCode::Up | KeyCode::Char('k') => {
                self.help_scroll = self.help_scroll.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.help_scroll = self.help_scroll.saturating_add(1);
            }
            KeyCode::PageUp => self.help_scroll = self.help_scroll.saturating_sub(10),
            KeyCode::PageDown => self.help_scroll = self.help_scroll.saturating_add(10),
            KeyCode::Home => self.help_scroll = 0,
            KeyCode::End => self.help_scroll = u16::MAX,
            _ => self.help = false,
        }
    }

    fn handle_message_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => {
                self.message = None;
                self.message_scroll = 0;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.message_scroll = self.message_scroll.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.message_scroll = self.message_scroll.saturating_add(1);
            }
            KeyCode::PageUp => self.message_scroll = self.message_scroll.saturating_sub(10),
            KeyCode::PageDown => self.message_scroll = self.message_scroll.saturating_add(10),
            KeyCode::Home => self.message_scroll = 0,
            KeyCode::End => self.message_scroll = u16::MAX,
            _ => {
                self.message = None;
                self.message_scroll = 0;
            }
        }
    }

    fn switch_tab(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            self.details_scroll = 0;
            self.doctor_scroll = 0;
        }
    }

    fn move_selection(&mut self, delta: isize) {
        match self.tab {
            Tab::Worktrees => {
                let len = self.snapshot.worktrees.len();
                if len > 0 {
                    let previous = self.selected;
                    self.selected =
                        (self.selected as isize + delta).clamp(0, len as isize - 1) as usize;
                    if self.selected != previous {
                        self.details_scroll = 0;
                    }
                }
            }
            Tab::Agents => {
                let len = self.snapshot.agents.len();
                if len > 0 {
                    self.agent_selected =
                        (self.agent_selected as isize + delta).clamp(0, len as isize - 1) as usize;
                }
            }
            Tab::Doctor => {}
        }
    }

    fn scroll_view(&mut self, delta: i16) {
        match self.tab {
            Tab::Worktrees => self.details_scroll = apply_scroll(self.details_scroll, delta),
            Tab::Doctor => self.doctor_scroll = apply_scroll(self.doctor_scroll, delta),
            Tab::Agents => {}
        }
    }

    fn reset_scroll(&mut self) {
        match self.tab {
            Tab::Worktrees => self.details_scroll = 0,
            Tab::Doctor => self.doctor_scroll = 0,
            Tab::Agents => {}
        }
    }

    fn scroll_to_end(&mut self) {
        match self.tab {
            Tab::Worktrees => self.details_scroll = u16::MAX,
            Tab::Doctor => self.doctor_scroll = u16::MAX,
            Tab::Agents => {}
        }
    }

    fn draw(&self, frame: &mut Frame) {
        let area = frame.area();
        if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
            self.draw_too_small(frame, area);
            return;
        }
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(3),
            ])
            .split(area);
        self.draw_header(frame, chunks[0]);
        match self.tab {
            Tab::Worktrees => self.draw_worktrees(frame, chunks[1]),
            Tab::Agents => self.draw_agents(frame, chunks[1]),
            Tab::Doctor => self.draw_doctor(frame, chunks[1]),
        }
        self.draw_footer(frame, chunks[2]);
        match self.active_overlay() {
            Some(Overlay::Message) => {
                if let Some(message) = self.message.as_deref() {
                    self.draw_message(frame, area, message);
                }
            }
            Some(Overlay::Input) => {
                if let Some(input) = self.input.as_ref() {
                    self.draw_input(frame, area, input);
                }
            }
            Some(Overlay::Confirm) => {
                if let Some(confirm) = self.confirm.as_ref() {
                    self.draw_confirm(frame, area, confirm);
                }
            }
            Some(Overlay::Help) => self.draw_help(frame, area),
            None => {}
        }
    }

    fn draw_too_small(&self, frame: &mut Frame, area: Rect) {
        let message = format!(
            "Terminal too small\n\n{}x{} (minimum {}x{})\n\nResize the window or press q to quit.",
            area.width, area.height, MIN_WIDTH, MIN_HEIGHT
        );
        let paragraph = Paragraph::new(message)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true })
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Yellow))
                    .title(" agentwt "),
            );
        frame.render_widget(paragraph, area);
    }

    fn draw_header(&self, frame: &mut Frame, area: Rect) {
        let repo = &self.snapshot.repo;
        let running = self
            .snapshot
            .worktrees
            .iter()
            .filter(|worktree| worktree.agent_status == "running")
            .count();
        let dirty = self
            .snapshot
            .worktrees
            .iter()
            .filter(|worktree| worktree.clean == Some(false))
            .count();
        let title = Line::from(vec![
            Span::styled(
                " agentwt ",
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(
                repo.name.clone(),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("  base:{}", repo.base_branch.as_deref().unwrap_or("-")),
                Style::default().fg(Color::DarkGray),
            ),
            Span::styled(
                format!("  sessions:{}", self.snapshot.worktrees.len()),
                Style::default().fg(Color::Gray),
            ),
            Span::styled(
                format!("  running:{running}"),
                if running > 0 {
                    Style::default().fg(Color::Green)
                } else {
                    Style::default().fg(Color::DarkGray)
                },
            ),
            Span::styled(
                format!("  dirty:{dirty}"),
                if dirty > 0 {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default().fg(Color::DarkGray)
                },
            ),
        ]);
        let tabs = Tabs::new(vec![" Worktrees ", " Agents ", " Doctor "])
            .select(self.tab.index())
            .divider(Span::styled("|", Style::default().fg(Color::DarkGray)))
            .style(Style::default().fg(Color::Gray))
            .highlight_style(
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            );
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(title)
            .title_bottom(
                Line::from(Span::styled(
                    " 1-3/Tab switch  ? help  q quit ",
                    Style::default().fg(Color::DarkGray),
                ))
                .right_aligned(),
            );
        let inner = block.inner(area);
        frame.render_widget(block, area);
        frame.render_widget(tabs, inner);
    }

    fn draw_worktrees(&self, frame: &mut Frame, area: Rect) {
        // Side-by-side only when both panes have room. On narrower terminals
        // stack them so the details panel is not squeezed into a few columns.
        let chunks = if area.width >= 96 {
            Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
                .split(area)
        } else {
            Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
                .split(area)
        };
        self.draw_sessions_table(frame, chunks[0]);
        self.draw_details(frame, chunks[1]);
    }

    fn draw_sessions_table(&self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(format!(" Sessions ({}) ", self.snapshot.worktrees.len()));
        if self.snapshot.worktrees.is_empty() {
            let paragraph = Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(
                    "No sessions yet",
                    Style::default()
                        .fg(Color::Gray)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "Press n to create one",
                    Style::default().fg(Color::DarkGray),
                )),
            ])
            .alignment(Alignment::Center)
            .block(block);
            frame.render_widget(paragraph, area);
            return;
        }

        let inner_width = area.width.saturating_sub(2);
        let show_branch = inner_width >= 40;
        let show_ab = inner_width >= 52;
        let show_pr = inner_width >= 72;

        let mut header_cells = vec!["NAME"];
        if show_branch {
            header_cells.push("BRANCH");
        }
        header_cells.push("STATUS");
        if show_pr {
            header_cells.push("PR");
        }
        if show_ab {
            header_cells.push("A/B");
        }
        let header = Row::new(header_cells).style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );

        let rows: Vec<Row> = self
            .snapshot
            .worktrees
            .iter()
            .map(|worktree| {
                let mut cells = vec![name_cell(worktree)];
                if show_branch {
                    cells.push(Cell::from(
                        worktree
                            .branch
                            .clone()
                            .unwrap_or_else(|| "(detached)".into()),
                    ));
                }
                cells.push(Cell::from(Span::styled(
                    status_label(&worktree.agent_status),
                    status_style(&worktree.agent_status),
                )));
                if show_pr {
                    cells.push(pr_cell(worktree));
                }
                if show_ab {
                    cells.push(ahead_behind_cell(worktree));
                }
                Row::new(cells)
            })
            .collect();

        let mut widths = vec![Constraint::Min(12)];
        if show_branch {
            widths.push(Constraint::Min(14));
        }
        widths.push(Constraint::Length(9));
        if show_pr {
            widths.push(Constraint::Length(14));
        }
        if show_ab {
            widths.push(Constraint::Length(9));
        }

        let table = Table::new(rows, widths)
            .header(header)
            .block(block)
            .column_spacing(1)
            .highlight_spacing(HighlightSpacing::Always)
            .row_highlight_style(
                Style::default()
                    .bg(Color::DarkGray)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("> ");
        let visible_rows = area.height.saturating_sub(3) as usize;
        let offset = self.selected.saturating_sub(visible_rows.saturating_sub(1));
        let mut state = TableState::default()
            .with_selected(Some(self.selected))
            .with_offset(offset);
        frame.render_stateful_widget(table, area, &mut state);
    }

    fn draw_details(&self, frame: &mut Frame, area: Rect) {
        let Some(worktree) = self.selected_worktree() else {
            let paragraph = Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(
                    "No session selected",
                    Style::default().fg(Color::Gray),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "Press n to create one",
                    Style::default().fg(Color::DarkGray),
                )),
            ])
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::DarkGray))
                    .title(" Details "),
            );
            frame.render_widget(paragraph, area);
            return;
        };

        let mut lines = Vec::new();
        lines.push(section("Session"));
        lines.push(label_value("name", worktree.name.clone()));
        lines.push(label_value("path", worktree.path.clone()));
        lines.push(label_value(
            "managed",
            if worktree.managed {
                "yes"
            } else {
                "no (external)"
            },
        ));
        lines.push(label_value("created", format_age(worktree.created_at)));
        lines.push(Line::from(""));
        lines.push(section("Git"));
        lines.push(label_value(
            "branch",
            worktree
                .branch
                .clone()
                .unwrap_or_else(|| "(detached)".into()),
        ));
        lines.push(label_value(
            "base",
            worktree.base.clone().unwrap_or_else(|| "-".into()),
        ));
        lines.push(label_value(
            "head",
            worktree
                .head
                .clone()
                .map(|hash| short_hash(&hash))
                .unwrap_or_else(|| "-".into()),
        ));
        lines.push(label_value(
            "clean",
            match worktree.clean {
                Some(true) => "yes",
                Some(false) => "no",
                None => "-",
            },
        ));
        lines.push(Line::from(vec![
            label_span("ahead"),
            Span::styled(
                format!(
                    "+{}",
                    worktree
                        .ahead
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "-".into())
                ),
                Style::default().fg(Color::Green),
            ),
            Span::raw("  "),
            label_span("behind"),
            Span::styled(
                format!(
                    "-{}",
                    worktree
                        .behind
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "-".into())
                ),
                Style::default().fg(Color::Red),
            ),
        ]));
        lines.push(label_value("synced", format_age(worktree.last_sync_at)));
        lines.push(label_value("commit", format_age(worktree.last_commit_at)));
        lines.push(Line::from(""));
        lines.push(section("Agent"));
        lines.push(label_value(
            "agent",
            worktree.agent.clone().unwrap_or_else(|| "-".into()),
        ));
        lines.push(Line::from(vec![
            label_span("status"),
            Span::styled(
                status_label(&worktree.agent_status),
                status_style(&worktree.agent_status),
            ),
        ]));
        lines.push(label_value(
            "last",
            worktree.last_result.clone().unwrap_or_else(|| "-".into()),
        ));
        lines.push(Line::from(""));
        lines.push(section("Pull request"));
        match &worktree.pr {
            Some(pr) => {
                lines.push(Line::from(vec![
                    label_span("PR"),
                    Span::styled(
                        format!("{} #{} {}", pr.provider, pr.number, pr.state),
                        pr_state_style(&pr.state),
                    ),
                ]));
                lines.push(label_value("title", pr.title.clone()));
                lines.push(label_value(
                    "checks",
                    pr.checks.clone().unwrap_or_else(|| "-".into()),
                ));
                lines.push(label_value(
                    "review",
                    pr.review.clone().unwrap_or_else(|| "-".into()),
                ));
                lines.push(label_value(
                    "merge",
                    pr.mergeable.clone().unwrap_or_else(|| "-".into()),
                ));
                lines.push(label_value("updated", format_age(pr.updated_at)));
                lines.push(label_value("url", pr.url.clone()));
            }
            None => {
                lines.push(label_value(
                    "PR",
                    worktree
                        .pr_reason
                        .clone()
                        .unwrap_or_else(|| "press p to refresh".into()),
                ));
            }
        }

        let inner_width = area.width.saturating_sub(2);
        let inner_height = area.height.saturating_sub(2);
        let content_len = lines_height(&lines, inner_width);
        let max_scroll = content_len.saturating_sub(inner_height);
        let scroll = self.details_scroll.min(max_scroll);
        let paragraph = Paragraph::new(lines)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::DarkGray))
                    .title(format!(" Details - {} ", worktree.name)),
            )
            .wrap(Wrap { trim: true })
            .scroll((scroll, 0));
        frame.render_widget(paragraph, area);
        render_scrollbar(frame, area, content_len, inner_height, scroll);
    }

    fn draw_agents(&self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(format!(" Agents ({}) ", self.snapshot.agents.len()));
        if self.snapshot.agents.is_empty() {
            let paragraph = Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(
                    "No agents configured",
                    Style::default().fg(Color::Gray),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "Add one to the agentwt config file.",
                    Style::default().fg(Color::DarkGray),
                )),
            ])
            .alignment(Alignment::Center)
            .block(block);
            frame.render_widget(paragraph, area);
            return;
        }

        let inner_width = area.width.saturating_sub(2);
        let show_aliases = inner_width >= 70;
        let show_executable = inner_width >= 50;

        let mut header_cells = vec!["NAME", "STATUS", "PRIORITY"];
        if show_aliases {
            header_cells.push("ALIASES");
        }
        if show_executable {
            header_cells.push("EXECUTABLE");
        }
        let header = Row::new(header_cells).style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );

        let rows: Vec<Row> = self
            .snapshot
            .agents
            .iter()
            .map(|agent| {
                let mut cells = vec![
                    Cell::from(Span::styled(
                        agent.name.clone(),
                        Style::default().add_modifier(Modifier::BOLD),
                    )),
                    Cell::from(Span::styled(
                        if agent.available { "found" } else { "missing" },
                        if agent.available {
                            Style::default().fg(Color::Green)
                        } else {
                            Style::default().fg(Color::Red)
                        },
                    )),
                    Cell::from(agent.priority.to_string()),
                ];
                if show_aliases {
                    cells.push(Cell::from(agent.aliases.join(", ")));
                }
                if show_executable {
                    cells.push(Cell::from(Span::styled(
                        agent
                            .resolved
                            .clone()
                            .unwrap_or_else(|| agent.executable.clone()),
                        Style::default().fg(Color::DarkGray),
                    )));
                }
                Row::new(cells)
            })
            .collect();

        let mut widths = vec![
            Constraint::Min(12),
            Constraint::Length(9),
            Constraint::Length(8),
        ];
        if show_aliases {
            widths.push(Constraint::Min(16));
        }
        if show_executable {
            widths.push(Constraint::Min(20));
        }

        let table = Table::new(rows, widths)
            .header(header)
            .block(block)
            .column_spacing(1)
            .highlight_spacing(HighlightSpacing::Always)
            .row_highlight_style(
                Style::default()
                    .bg(Color::DarkGray)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("> ");
        let visible_rows = area.height.saturating_sub(3) as usize;
        let offset = self
            .agent_selected
            .saturating_sub(visible_rows.saturating_sub(1));
        let mut state = TableState::default()
            .with_selected(Some(self.agent_selected))
            .with_offset(offset);
        frame.render_stateful_widget(table, area, &mut state);
    }

    fn draw_doctor(&self, frame: &mut Frame, area: Rect) {
        let report = &self.snapshot.doctor;
        let mut lines = vec![
            section("Environment"),
            label_value("repository", report.repository.clone()),
            label_value(
                "terminal",
                report.terminal.clone().unwrap_or_else(|| "missing".into()),
            ),
            label_value(
                "agent",
                report
                    .selected_agent
                    .clone()
                    .unwrap_or_else(|| "missing".into()),
            ),
            Line::from(""),
            section(&format!("Agents found ({})", report.agents_found.len())),
        ];
        if report.agents_found.is_empty() {
            lines.push(Line::from(Span::styled(
                "  none",
                Style::default().fg(Color::DarkGray),
            )));
        }
        for agent in &report.agents_found {
            lines.push(Line::from(vec![
                Span::styled("  ok  ", Style::default().fg(Color::Green)),
                Span::styled(
                    agent.name.clone(),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::raw("  "),
                Span::styled(
                    agent
                        .resolved
                        .clone()
                        .unwrap_or_else(|| agent.executable.clone()),
                    Style::default().fg(Color::DarkGray),
                ),
            ]));
        }
        if !report.agents_missing.is_empty() {
            lines.push(Line::from(""));
            lines.push(section(&format!(
                "Agents missing ({})",
                report.agents_missing.len()
            )));
            for name in &report.agents_missing {
                lines.push(Line::from(vec![
                    Span::styled("  --  ", Style::default().fg(Color::Red)),
                    Span::styled(name.clone(), Style::default().fg(Color::Red)),
                ]));
            }
        }
        if !report.warnings.is_empty() {
            lines.push(Line::from(""));
            lines.push(section(&format!("Warnings ({})", report.warnings.len())));
            for warning in &report.warnings {
                lines.push(Line::from(vec![
                    Span::styled("  !   ", Style::default().fg(Color::Yellow)),
                    Span::raw(warning.clone()),
                ]));
            }
        }
        if !report.issues.is_empty() {
            lines.push(Line::from(""));
            lines.push(section(&format!("Issues ({})", report.issues.len())));
            for issue in &report.issues {
                lines.push(Line::from(vec![
                    Span::styled("  x   ", Style::default().fg(Color::Red)),
                    Span::raw(issue.clone()),
                ]));
            }
        }
        if report.warnings.is_empty() && report.issues.is_empty() {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "No warnings or issues.",
                Style::default().fg(Color::Green),
            )));
        }

        let inner_width = area.width.saturating_sub(2);
        let inner_height = area.height.saturating_sub(2);
        let content_len = lines_height(&lines, inner_width);
        let max_scroll = content_len.saturating_sub(inner_height);
        let scroll = self.doctor_scroll.min(max_scroll);
        let paragraph = Paragraph::new(lines)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::DarkGray))
                    .title(" Doctor "),
            )
            .wrap(Wrap { trim: true })
            .scroll((scroll, 0));
        frame.render_widget(paragraph, area);
        render_scrollbar(frame, area, content_len, inner_height, scroll);
    }

    fn draw_footer(&self, frame: &mut Frame, area: Rect) {
        let keys: Vec<(&str, &str)> = match self.tab {
            Tab::Worktrees => {
                if area.width >= 100 {
                    vec![
                        ("n", "new"),
                        ("o", "open"),
                        ("a", "agent"),
                        ("y", "sync"),
                        ("x", "stop"),
                        ("d", "remove"),
                        ("f", "discard"),
                        ("p", "PR"),
                        ("r", "refresh"),
                        ("?", "help"),
                        ("q", "quit"),
                    ]
                } else if area.width >= 70 {
                    vec![
                        ("n", "new"),
                        ("o", "open"),
                        ("a", "agent"),
                        ("x", "stop"),
                        ("d", "remove"),
                        ("p", "PR"),
                        ("r", "refresh"),
                        ("?", "help"),
                        ("q", "quit"),
                    ]
                } else if area.width >= 50 {
                    vec![
                        ("n", "new"),
                        ("o", "open"),
                        ("x", "stop"),
                        ("d", "remove"),
                        ("?", "help"),
                        ("q", "quit"),
                    ]
                } else {
                    vec![("n", "new"), ("?", "help"), ("q", "quit")]
                }
            }
            Tab::Agents => {
                if area.width >= 50 {
                    vec![
                        ("j/k", "move"),
                        ("p", "PR"),
                        ("r", "refresh"),
                        ("?", "help"),
                        ("q", "quit"),
                    ]
                } else {
                    vec![("j/k", "move"), ("?", "help"), ("q", "quit")]
                }
            }
            Tab::Doctor => {
                if area.width >= 50 {
                    vec![
                        ("D", "repair"),
                        ("R", "reconcile"),
                        ("G", "gc"),
                        ("r", "refresh"),
                        ("?", "help"),
                        ("q", "quit"),
                    ]
                } else {
                    vec![
                        ("D", "repair"),
                        ("R", "reconcile"),
                        ("?", "help"),
                        ("q", "quit"),
                    ]
                }
            }
        };
        let mut spans = Vec::new();
        for (index, (key, description)) in keys.iter().enumerate() {
            if index > 0 {
                spans.push(Span::raw("  "));
            }
            spans.push(Span::styled(
                *key,
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::raw(" "));
            spans.push(Span::styled(*description, Style::default().fg(Color::Gray)));
        }

        let loading = self.action_loading || self.pr_loading || self.refresh_rx.is_some();
        let style = if loading {
            Style::default().fg(Color::Yellow)
        } else {
            status_style(&self.status)
        };
        let prefix = if loading {
            format!("{} ", SPINNER[self.tick % SPINNER.len()])
        } else {
            "* ".to_string()
        };
        let status = Line::from(vec![
            Span::styled(prefix, style),
            Span::styled(self.status.clone(), style),
        ]);
        let paragraph = Paragraph::new(vec![Line::from(spans), status]).block(
            Block::default()
                .borders(Borders::TOP)
                .border_style(Style::default().fg(Color::DarkGray)),
        );
        frame.render_widget(paragraph, area);
    }

    fn draw_help(&self, frame: &mut Frame, area: Rect) {
        let lines = help_lines();
        let width = area.width.saturating_sub(2).clamp(24, 64);
        let inner_width = width.saturating_sub(2);
        let content_len = lines_height(&lines, inner_width);
        let height = area
            .height
            .saturating_sub(2)
            .min(content_len.saturating_add(2))
            .max(6);
        let rect = modal_rect(area, width, height);
        frame.render_widget(Clear, rect);
        let inner_height = rect.height.saturating_sub(2);
        let max_scroll = content_len.saturating_sub(inner_height);
        let scroll = self.help_scroll.min(max_scroll);
        let paragraph = Paragraph::new(lines)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Cyan))
                    .title(" Help - PgUp/PgDn scroll - Esc close "),
            )
            .wrap(Wrap { trim: true })
            .scroll((scroll, 0));
        frame.render_widget(paragraph, rect);
        render_scrollbar(frame, rect, content_len, inner_height, scroll);
    }

    fn draw_confirm(&self, frame: &mut Frame, area: Rect, confirm: &Confirm) {
        let prompt = confirm.prompt();
        let width = area.width.saturating_sub(2).clamp(24, 64);
        let inner_width = width.saturating_sub(2);
        let prompt_lines = wrapped_line_count(&prompt, inner_width);
        let height = area
            .height
            .saturating_sub(2)
            .min(prompt_lines.saturating_add(4))
            .max(6);
        let rect = modal_rect(area, width, height);
        frame.render_widget(Clear, rect);
        let accent = if confirm.is_destructive() {
            Color::Red
        } else {
            Color::Yellow
        };
        let paragraph = Paragraph::new(vec![
            Line::from(prompt),
            Line::from(""),
            Line::from(Span::styled(
                "y confirm    n/Esc cancel",
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )),
        ])
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(accent))
                .title(" Confirm "),
        )
        .wrap(Wrap { trim: true });
        frame.render_widget(paragraph, rect);
    }

    fn draw_input(&self, frame: &mut Frame, area: Rect, input: &Input) {
        let width = area.width.saturating_sub(2).clamp(24, 64);
        let height = area.height.saturating_sub(2).clamp(5, 7);
        let rect = modal_rect(area, width, height);
        frame.render_widget(Clear, rect);
        let paragraph = Paragraph::new(vec![
            Line::from(input.prompt.clone()),
            Line::from(""),
            Line::from(vec![
                Span::styled(
                    "> ",
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(input.value.clone()),
            ]),
            Line::from(""),
            Line::from(Span::styled(
                "Enter create    Esc cancel",
                Style::default().fg(Color::Yellow),
            )),
        ])
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan))
                .title(" New session "),
        )
        .wrap(Wrap { trim: true });
        frame.render_widget(paragraph, rect);

        let cursor_x = rect.x + 1 + 2 + input.value.chars().count() as u16;
        let cursor_y = rect.y + 1 + 2;
        let max_x = rect.x + rect.width.saturating_sub(2);
        frame.set_cursor_position(Position::new(cursor_x.min(max_x), cursor_y));
    }

    fn draw_message(&self, frame: &mut Frame, area: Rect, message: &str) {
        let lines: Vec<Line> = message
            .lines()
            .map(|line| Line::from(line.to_owned()))
            .collect();
        let width = area.width.saturating_sub(2).clamp(30, 100);
        let inner_width = width.saturating_sub(2);
        let content_len = lines_height(&lines, inner_width);
        let height = area
            .height
            .saturating_sub(2)
            .min(content_len.saturating_add(2))
            .max(6);
        let rect = modal_rect(area, width, height);
        frame.render_widget(Clear, rect);
        let inner_height = rect.height.saturating_sub(2);
        let max_scroll = content_len.saturating_sub(inner_height);
        let scroll = self.message_scroll.min(max_scroll);
        let paragraph = Paragraph::new(lines)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Cyan))
                    .title(" Output - PgUp/PgDn scroll - Esc close "),
            )
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0));
        frame.render_widget(paragraph, rect);
        render_scrollbar(frame, rect, content_len, inner_height, scroll);
    }
}

/// A status a person can read at a glance.
///
/// The stored strings are for machines: `exited:0`, `stale-runner-cleared`.
/// A finished agent means nothing is attached to the session any more, and the
/// distinction between the ways it ended does not change that.
fn status_label(status: &str) -> String {
    match status {
        "running" => "running".into(),
        "stale-runner"
        | "stale-runner-cleared"
        | "stopped"
        | "stop-requested"
        | "force-stop-requested" => "closed".into(),
        other if other.starts_with("exited") => "closed".into(),
        other => other.into(),
    }
}

fn status_style(status: &str) -> Style {
    match status_label(status).as_str() {
        "running" => Style::default()
            .fg(Color::Green)
            .add_modifier(Modifier::BOLD),
        "closed" => Style::default().fg(Color::DarkGray),
        _ => Style::default().fg(Color::Yellow),
    }
}

fn pr_state_style(state: &str) -> Style {
    match state.to_lowercase().as_str() {
        "open" => Style::default().fg(Color::Green),
        "merged" => Style::default().fg(Color::Magenta),
        "closed" => Style::default().fg(Color::Red),
        _ => Style::default().fg(Color::Gray),
    }
}

fn name_cell(worktree: &WorktreeInfo) -> Cell<'static> {
    let (marker, marker_style) = if worktree.managed {
        ("*", Style::default().fg(Color::Cyan))
    } else {
        ("o", Style::default().fg(Color::DarkGray))
    };
    let mut spans = vec![
        Span::styled(format!("{marker} "), marker_style),
        Span::styled(
            worktree.name.clone(),
            Style::default().add_modifier(Modifier::BOLD),
        ),
    ];
    if worktree.clean == Some(false) {
        spans.push(Span::styled(" *", Style::default().fg(Color::Yellow)));
    }
    Cell::from(Line::from(spans))
}

fn pr_cell(worktree: &WorktreeInfo) -> Cell<'static> {
    match &worktree.pr {
        Some(pr) => Cell::from(Span::styled(
            format!("#{} {}", pr.number, pr.state),
            pr_state_style(&pr.state),
        )),
        None => Cell::from(Span::styled("-", Style::default().fg(Color::DarkGray))),
    }
}

fn ahead_behind_cell(worktree: &WorktreeInfo) -> Cell<'static> {
    match (worktree.ahead, worktree.behind) {
        (Some(ahead), Some(behind)) => Cell::from(Line::from(vec![
            Span::styled(format!("+{ahead}"), Style::default().fg(Color::Green)),
            Span::styled("/", Style::default().fg(Color::DarkGray)),
            Span::styled(format!("-{behind}"), Style::default().fg(Color::Red)),
        ])),
        _ => Cell::from(Span::styled("-", Style::default().fg(Color::DarkGray))),
    }
}

fn section(title: &str) -> Line<'static> {
    Line::from(Span::styled(
        title.to_string(),
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    ))
}

fn label_span(label: &str) -> Span<'static> {
    Span::styled(format!("{label:<10}"), Style::default().fg(Color::DarkGray))
}

fn label_value(label: &str, value: impl Into<String>) -> Line<'static> {
    Line::from(vec![label_span(label), Span::raw(value.into())])
}

fn help_line(key: &str, description: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!("  {key:<14}"),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(description.to_string(), Style::default().fg(Color::Gray)),
    ])
}

fn help_lines() -> Vec<Line<'static>> {
    vec![
        Line::from(Span::styled(
            "agentwt ui",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        section("Navigation"),
        help_line("1-3 / Tab", "switch view"),
        help_line("j/k, arrows", "move selection"),
        help_line("PgUp/PgDn", "scroll details"),
        help_line("Home/End", "jump to top/bottom"),
        Line::from(""),
        section("Actions"),
        help_line("n", "new session"),
        help_line("o", "open worktree"),
        help_line("a", "open with agent"),
        help_line("y", "sync selected"),
        help_line("x", "stop agent"),
        help_line("d", "remove worktree and branch"),
        help_line("f", "discard session / forget record"),
        Line::from(""),
        section("Repository"),
        help_line("r", "refresh snapshot"),
        help_line("p", "refresh PR/MR status"),
        help_line("R", "reconcile"),
        help_line("G", "gc"),
        help_line("D", "doctor --repair"),
        Line::from(""),
        section("Other"),
        help_line("?", "toggle help"),
        help_line("q", "quit"),
    ]
}

/// `forget` only drops a record whose worktree is already gone. Pressing `f`
/// on a live worktree means "get rid of this", so choose the discard flow
/// instead of showing an error the user has to work around.
fn forget_confirm(name: String, worktree_present: bool) -> Confirm {
    if worktree_present {
        Confirm::Discard(name)
    } else {
        Confirm::Forget(name)
    }
}

fn apply_scroll(current: u16, delta: i16) -> u16 {
    if delta >= 0 {
        current.saturating_add(delta as u16)
    } else {
        current.saturating_sub(delta.unsigned_abs())
    }
}

fn short_hash(hash: &str) -> String {
    hash.chars().take(8).collect()
}

fn format_age(timestamp: Option<u64>) -> String {
    let Some(timestamp) = timestamp else {
        return "-".into();
    };
    if timestamp == 0 {
        return "-".into();
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    if timestamp > now {
        return "-".into();
    }
    let seconds = now - timestamp;
    if seconds < 60 {
        format!("{seconds}s ago")
    } else if seconds < 3_600 {
        format!("{}m ago", seconds / 60)
    } else if seconds < 86_400 {
        format!("{}h ago", seconds / 3_600)
    } else {
        format!("{}d ago", seconds / 86_400)
    }
}

/// Number of visual rows a paragraph will occupy after word wrapping.
///
/// `Paragraph::scroll` counts wrapped rows, so scroll bounds must use this
/// rather than the number of source lines.
fn lines_height(lines: &[Line], width: u16) -> u16 {
    lines
        .iter()
        .map(|line| {
            let text: String = line
                .spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect();
            wrapped_line_count(&text, width)
        })
        .sum::<u16>()
        .max(1)
}

fn wrapped_line_count(text: &str, width: u16) -> u16 {
    let width = width.max(1) as usize;
    let mut lines = 0u16;
    for raw in text.lines() {
        if raw.is_empty() {
            lines = lines.saturating_add(1);
            continue;
        }
        let mut current = 0usize;
        for word in raw.split_whitespace() {
            let word_len = word.chars().count();
            if current == 0 {
                current = word_len;
            } else if current + 1 + word_len <= width {
                current += 1 + word_len;
            } else {
                lines = lines.saturating_add(1);
                current = word_len;
            }
            while current > width {
                lines = lines.saturating_add(1);
                current -= width;
            }
        }
        lines = lines.saturating_add(1);
    }
    lines.max(1)
}

fn render_scrollbar(
    frame: &mut Frame,
    area: Rect,
    content_len: u16,
    inner_height: u16,
    scroll: u16,
) {
    if content_len <= inner_height {
        return;
    }
    let mut state = ScrollbarState::new(content_len as usize)
        .position(scroll as usize)
        .viewport_content_length(inner_height as usize);
    let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .style(Style::default().fg(Color::DarkGray))
        .thumb_style(Style::default().fg(Color::Cyan));
    // Keep the scrollbar on the right border without overwriting the corners.
    let track = area.inner(Margin {
        vertical: 1,
        horizontal: 0,
    });
    frame.render_stateful_widget(scrollbar, track, &mut state);
}

fn modal_rect(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width.saturating_sub(2)).max(1);
    let height = height.min(area.height.saturating_sub(2)).max(1);
    Rect {
        x: area.x + area.width.saturating_sub(width) / 2,
        y: area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_cycle_in_both_directions() {
        assert_eq!(Tab::Worktrees.next(), Tab::Agents);
        assert_eq!(Tab::Agents.next(), Tab::Doctor);
        assert_eq!(Tab::Doctor.next(), Tab::Worktrees);
        assert_eq!(Tab::Worktrees.previous(), Tab::Doctor);
    }

    #[test]
    fn forget_on_a_live_worktree_offers_the_discard_flow() {
        assert!(matches!(
            forget_confirm("hero".into(), true),
            Confirm::Discard(_)
        ));
        assert!(matches!(
            forget_confirm("hero".into(), false),
            Confirm::Forget(_)
        ));
    }

    #[test]
    fn discard_prompt_mentions_that_work_is_lost() {
        let prompt = Confirm::Discard("hero".into()).prompt().to_lowercase();
        assert!(prompt.contains("uncommitted") || prompt.contains("throwing away"));
    }

    #[test]
    fn a_finished_agent_never_reads_as_running() {
        // Closing the terminal must not leave the row looking occupied.
        for status in [
            "stale-runner",
            "stale-runner-cleared",
            "exited",
            "exited:0",
            "exited:130",
            "stopped",
        ] {
            assert_eq!(status_label(status), "closed", "{status}");
        }
        assert_eq!(status_label("running"), "running");
        // Something unknown is shown as-is rather than mislabelled.
        assert_eq!(status_label("weird"), "weird");
    }

    #[test]
    fn modal_rect_stays_inside_the_area() {
        let area = Rect::new(0, 0, 100, 40);
        let rect = modal_rect(area, 60, 20);
        assert!(rect.x >= area.x);
        assert!(rect.y >= area.y);
        assert!(rect.right() <= area.right());
        assert!(rect.bottom() <= area.bottom());
    }

    #[test]
    fn modal_rect_clamps_to_tiny_areas() {
        let area = Rect::new(0, 0, 10, 5);
        let rect = modal_rect(area, 100, 100);
        assert!(rect.width <= area.width);
        assert!(rect.height <= area.height);
        assert!(rect.right() <= area.right());
        assert!(rect.bottom() <= area.bottom());
    }

    #[test]
    fn wrapped_line_count_handles_long_words_and_empty_text() {
        assert_eq!(wrapped_line_count("", 10), 1);
        assert_eq!(wrapped_line_count("hello world", 5), 2);
        assert_eq!(wrapped_line_count("abcdefgh", 5), 2);
        assert_eq!(wrapped_line_count("one two three", 20), 1);
    }

    #[test]
    fn lines_height_counts_wrapped_rows_for_scroll_bounds() {
        let lines = vec![Line::from("one two three"), Line::from("")];
        assert_eq!(lines_height(&lines, 5), 4);
        assert_eq!(lines_height(&[], 5), 1);
    }

    #[test]
    fn format_age_handles_missing_and_future_timestamps() {
        assert_eq!(format_age(None), "-");
        assert_eq!(format_age(Some(0)), "-");
        assert_eq!(format_age(Some(u64::MAX)), "-");
    }
}
