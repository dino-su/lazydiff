mod git;
mod worker;

use anyhow::Result;
use git::{Branch, Change, DiffLine, Repos, Status};
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers,
    MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, HighlightSpacing, List, ListItem, ListState, Paragraph};
use ratatui::{DefaultTerminal, Frame};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use worker::{GitWorker, Update};

const UNSTAGED_MARK: &str = "▎ ";
const SELECTED_MARK: &str = "▌";
const SELECTED_BACKGROUND: Color = Color::Indexed(237);
const INDENT: &str = "  ";
const INPUT_POLL: Duration = Duration::from_millis(50);
const LINES_PER_WHEEL_NOTCH: i32 = 3;
const TAB_AS_SPACES: &str = "    ";

fn main() {
    if let Err(err) = run() {
        eprintln!("lazydiff: {err:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let repos = Repos::open(&std::env::current_dir()?)?;
    let root = repos.root().to_path_buf();
    let mut app = App::new(root, GitWorker::start(repos)?);
    let mut terminal = enter_tui();
    let result = app.run(&mut terminal);
    leave_tui();
    result
}

// Without mouse capture, terminals turn the wheel into arrow keys, which move the file list.
fn enter_tui() -> DefaultTerminal {
    let terminal = ratatui::init();
    let _ = execute!(std::io::stdout(), EnableMouseCapture);
    terminal
}

fn leave_tui() {
    let _ = execute!(std::io::stdout(), DisableMouseCapture);
    ratatui::restore();
}

enum Row {
    Header(String),
    Folder { name: String, depth: usize },
    File { change: Change, depth: usize },
}

// Groups one repository's changes by folder. Expects them sorted by path, so a folder's files are adjacent.
fn tree_rows(changes: &[Change]) -> Vec<Row> {
    let mut rows = Vec::new();
    push_tree_rows(changes, 0, 0, &mut rows);
    rows
}

fn push_tree_rows(mut changes: &[Change], parent_len: usize, depth: usize, rows: &mut Vec<Row>) {
    while let Some(first) = changes.first() {
        let Some(slash) = first.path[parent_len..].find('/') else {
            rows.push(Row::File { change: first.clone(), depth });
            changes = &changes[1..];
            continue;
        };
        let folder = &first.path[..parent_len + slash + 1];
        let count = changes.iter().take_while(|c| c.path.starts_with(folder)).count();
        let (inside, rest) = changes.split_at(count);
        // Folders that hold nothing but one folder share its row, so deep paths stay short.
        let shared = shared_folder(&first.path, &inside[count - 1].path);
        rows.push(Row::Folder { name: shared[parent_len..].trim_end_matches('/').to_string(), depth });
        push_tree_rows(inside, shared.len(), depth + 1, rows);
        changes = rest;
    }
}

fn shared_folder<'a>(a: &'a str, b: &str) -> &'a str {
    let folders = a.split_inclusive('/').zip(b.split_inclusive('/'));
    let len = folders.take_while(|(x, y)| x == y && x.ends_with('/')).map(|(x, _)| x.len()).sum();
    &a[..len]
}

struct App {
    root: PathBuf,
    git: GitWorker,
    loaded: bool,
    // Each repository's folder and branch, the outer repository first with an empty folder.
    branches: Vec<(String, Branch)>,
    rows: Vec<Row>,
    // Selects and scrolls rows, so a selected index always names a file row.
    list: ListState,
    diff: Vec<DiffLine>,
    diff_of: Option<Change>,
    diff_scroll: u16,
    diff_height: u16,
    file_rows: Rect,
    sidebar_hidden: bool,
    copy_menu: Option<ListState>,
    discard_prompt: Option<Change>,
    message: String,
    quit: bool,
}

impl App {
    fn new(root: PathBuf, git: GitWorker) -> App {
        App {
            root,
            git,
            loaded: false,
            branches: Vec::new(),
            rows: Vec::new(),
            list: ListState::default(),
            diff: Vec::new(),
            diff_of: None,
            diff_scroll: 0,
            diff_height: 0,
            file_rows: Rect::default(),
            sidebar_hidden: false,
            copy_menu: None,
            discard_prompt: None,
            message: String::new(),
            quit: false,
        }
    }

    // A single thread reads input, so nvim gets the terminal to itself while it runs.
    fn run(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        while !self.quit {
            terminal.draw(|f| self.draw(f))?;
            if event::poll(INPUT_POLL)? {
                match event::read()? {
                    Event::Key(key) if key.kind == KeyEventKind::Press => self.on_key(key, terminal)?,
                    Event::Mouse(mouse) => self.on_mouse(mouse),
                    _ => {}
                }
            }
            for update in self.git.updates() {
                self.apply(update);
            }
        }
        Ok(())
    }

    fn apply(&mut self, update: Update) {
        match update {
            Update::Status(Ok(status)) => self.apply_status(status),
            Update::Status(Err(err)) => self.message = format!("{err:#}"),
            Update::Diff { change, lines } => self.apply_diff(change, lines),
            Update::Message(message) => self.message = message,
        }
    }

    fn on_key(&mut self, key: KeyEvent, terminal: &mut DefaultTerminal) -> Result<()> {
        if self.copy_menu.is_some() {
            self.on_copy_menu_key(key);
            return Ok(());
        }
        if let Some(change) = self.discard_prompt.take() {
            if key.code == KeyCode::Char('y') && key.modifiers.is_empty() {
                self.git.discard(&change);
            }
            return Ok(());
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let half = (self.diff_height / 2).max(1);
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Char('c') if ctrl => self.quit = true,
            KeyCode::Char('d') if ctrl => self.scroll_diff(half as i32),
            KeyCode::Char('u') if ctrl => self.scroll_diff(-(half as i32)),
            KeyCode::Char('j') | KeyCode::Down => self.select_by(1),
            KeyCode::Char('k') | KeyCode::Up => self.select_by(-1),
            KeyCode::Char('J') => self.scroll_diff(1),
            KeyCode::Char('K') => self.scroll_diff(-1),
            KeyCode::Char(' ') => self.toggle_stage(),
            KeyCode::Char('e') => self.edit_in_nvim(terminal)?,
            KeyCode::Char('o') => self.open_in_zed(),
            KeyCode::Char('s') => self.sidebar_hidden = !self.sidebar_hidden,
            KeyCode::Char('y') if self.selected().is_some() => {
                self.copy_menu = Some(ListState::default().with_selected(Some(0)))
            }
            KeyCode::Char('d') => self.discard_prompt = self.selected().cloned(),
            _ => {}
        }
        Ok(())
    }

    fn on_copy_menu_key(&mut self, key: KeyEvent) {
        let Some(menu) = self.copy_menu.as_mut() else {
            return;
        };
        let chosen = match key.code {
            KeyCode::Char(c @ '1'..='3') => Some(c as usize - '1' as usize),
            KeyCode::Enter => menu.selected(),
            KeyCode::Char('j') | KeyCode::Down => {
                menu.select(Some((menu.selected().unwrap_or(0) + 1).min(2)));
                return;
            }
            KeyCode::Char('k') | KeyCode::Up => {
                menu.select(Some(menu.selected().unwrap_or(0).saturating_sub(1)));
                return;
            }
            KeyCode::Esc | KeyCode::Char('q') => None,
            _ => return,
        };
        self.copy_menu = None;
        if let Some((_, text)) = chosen.and_then(|i| self.copy_choices().into_iter().nth(i)) {
            self.message = match copy_to_clipboard(&text) {
                Ok(()) => format!("copied {text}"),
                Err(err) => format!("cannot copy: {err:#}"),
            };
        }
    }

    fn copy_choices(&self) -> Vec<(&'static str, String)> {
        let Some(change) = self.selected() else {
            return Vec::new();
        };
        let name = Path::new(&change.path).file_name().unwrap_or_default().to_string_lossy();
        let path = change.path_from_root();
        let absolute = self.root.join(&path).display().to_string();
        vec![("file name", name.into_owned()), ("relative path", path), ("absolute path", absolute)]
    }

    fn on_mouse(&mut self, mouse: MouseEvent) {
        if self.copy_menu.is_some() || self.discard_prompt.is_some() {
            return;
        }
        match mouse.kind {
            MouseEventKind::ScrollDown => self.scroll_diff(LINES_PER_WHEEL_NOTCH),
            MouseEventKind::ScrollUp => self.scroll_diff(-LINES_PER_WHEEL_NOTCH),
            MouseEventKind::Down(MouseButton::Left) => self.click(mouse.column, mouse.row),
            _ => {}
        }
    }

    fn selected(&self) -> Option<&Change> {
        match self.rows.get(self.list.selected()?) {
            Some(Row::File { change, .. }) => Some(change),
            _ => None,
        }
    }

    fn rows_holding_files(&self) -> Vec<usize> {
        (0..self.rows.len()).filter(|&i| matches!(self.rows[i], Row::File { .. })).collect()
    }

    fn files_before_selected(&self, files: &[usize]) -> Option<usize> {
        let row = self.list.selected()?;
        files.iter().position(|&r| r == row)
    }

    fn apply_status(&mut self, statuses: Vec<Status>) {
        let previous = self.selected().cloned();
        let files_before = self.files_before_selected(&self.rows_holding_files()).unwrap_or(0);
        self.loaded = true;
        self.branches.clear();
        self.rows.clear();
        for status in statuses {
            if !status.dir.is_empty() && !status.changes.is_empty() {
                self.rows.push(Row::Header(status.dir.clone()));
            }
            self.rows.extend(tree_rows(&status.changes));
            self.branches.push((status.dir, status.branch));
        }
        let files = self.rows_holding_files();
        let same_file = previous.and_then(|p| {
            files.iter().copied().find(|&r| matches!(&self.rows[r], Row::File { change, .. } if change.is_same_file(&p)))
        });
        let nearest = || files.get(files_before.min(files.len().saturating_sub(1))).copied();
        self.list.select(same_file.or_else(nearest));
        self.show_selected_diff();
    }

    fn select_by(&mut self, delta: i32) {
        let files = self.rows_holding_files();
        if files.is_empty() {
            return;
        }
        let current = self.files_before_selected(&files).unwrap_or(0) as i32;
        let next = (current + delta).clamp(0, files.len() as i32 - 1) as usize;
        self.select(files[next]);
    }

    fn select(&mut self, row: usize) {
        if Some(row) != self.list.selected() {
            self.list.select(Some(row));
            self.show_selected_diff();
        }
    }

    fn click(&mut self, column: u16, row: u16) {
        let area = self.file_rows;
        if !area.contains((column, row).into()) {
            return;
        }
        let index = self.list.offset() + (row - area.y) as usize;
        if matches!(self.rows.get(index), Some(Row::File { .. })) {
            self.select(index);
        }
    }

    // Asks for the selected file's diff; an older diff stays only while it is of the same file.
    fn show_selected_diff(&mut self) {
        let selected = self.selected().cloned();
        let same_file = matches!((&selected, &self.diff_of), (Some(s), Some(d)) if s.is_same_file(d));
        if !same_file {
            self.diff_of = None;
            self.diff_scroll = 0;
            self.diff = if selected.is_some() { Vec::new() } else { DiffLine::unmarked("No changes against HEAD.") };
        }
        if let Some(change) = selected {
            self.git.diff(&change);
        }
    }

    fn apply_diff(&mut self, change: Change, lines: Vec<DiffLine>) {
        if !self.selected().is_some_and(|c| c.is_same_file(&change)) {
            return;
        }
        let same_file = self.diff_of.as_ref().is_some_and(|d| d.is_same_file(&change));
        self.diff = lines;
        self.diff_of = Some(change);
        if same_file {
            self.scroll_diff(0);
        } else {
            self.diff_scroll = 0;
        }
    }

    fn scroll_diff(&mut self, delta: i32) {
        let max = self.diff.len().saturating_sub(1) as i32;
        self.diff_scroll = (self.diff_scroll as i32 + delta).clamp(0, max.max(0)) as u16;
    }

    fn toggle_stage(&mut self) {
        if let Some(change) = self.selected() {
            self.git.toggle_stage(change);
        }
    }

    fn edit_in_nvim(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        let Some(path) = self.selected().map(|c| self.root.join(c.path_from_root())) else {
            return Ok(());
        };
        leave_tui();
        let status = Command::new("nvim").arg(&path).current_dir(&self.root).status();
        *terminal = enter_tui();
        terminal.clear()?;
        self.message = match status {
            Ok(s) if s.success() => String::new(),
            Ok(s) => format!("nvim exited with {s}"),
            Err(err) => format!("cannot run nvim: {err}"),
        };
        self.git.refresh();
        Ok(())
    }

    fn open_in_zed(&mut self) {
        let spawned = Command::new("zed")
            .arg(&self.root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        self.message = match spawned {
            Ok(mut child) => {
                std::thread::spawn(move || child.wait());
                format!("opened {} in Zed", self.root.display())
            }
            Err(err) => format!("cannot run zed: {err}"),
        };
    }

    fn draw(&mut self, frame: &mut Frame) {
        let [main, status] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(frame.area());
        let sidebar_width = if self.sidebar_hidden { Constraint::Length(0) } else { Constraint::Percentage(30) };
        let [sidebar, diff] = Layout::horizontal([sidebar_width, Constraint::Fill(1)]).areas(main);
        self.draw_sidebar(frame, sidebar);
        self.draw_diff(frame, diff);

        let help = "j/k select  space stage/unstage  d discard  y copy  J/K Ctrl-d/u scroll  e nvim  o zed  s sidebar  q quit";
        let text = if self.message.is_empty() { help.to_string() } else { format!("{}  |  {help}", self.message) };
        frame.render_widget(Paragraph::new(text).dark_gray(), status);
        self.draw_copy_menu(frame);
        self.draw_discard_prompt(frame);
    }

    fn draw_discard_prompt(&self, frame: &mut Frame) {
        let Some(path) = self.discard_prompt.as_ref().map(Change::path_from_root) else {
            return;
        };
        // Red frame warns; the question stays plain so the path and the keys are easy to read.
        let question = Line::from(vec![
            Span::raw("Discard all changes to "),
            Span::raw(path).bold(),
            Span::raw("? "),
            Span::raw("y/n").yellow().bold(),
        ]);
        let width = question.width() as u16 + 4;
        let area = frame.area().centered(Constraint::Length(width.min(frame.area().width)), Constraint::Length(3));
        let prompt = Paragraph::new(question).block(Block::bordered().title(" Discard ").border_style(Style::new().red()).title_style(Style::new().red().bold()));
        frame.render_widget(Clear, area);
        frame.render_widget(prompt, area);
    }

    fn draw_copy_menu(&mut self, frame: &mut Frame) {
        let choices = self.copy_choices();
        let Some(menu) = self.copy_menu.as_mut() else {
            return;
        };
        let items: Vec<ListItem> = choices
            .iter()
            .enumerate()
            .map(|(i, (label, text))| {
                Line::from(vec![
                    Span::raw(format!("{} {label:<14}", i + 1)).bold(),
                    Span::raw(text.clone()),
                ])
                .into()
            })
            .collect();
        let width = choices.iter().map(|(_, t)| t.chars().count()).max().unwrap_or(0) as u16 + 22;
        let area = frame.area().centered(Constraint::Length(width.min(frame.area().width)), Constraint::Length(5));
        let list = List::new(items)
            .block(Block::bordered().title(" Copy (1-3, enter, esc) "))
            .highlight_style(Style::new().add_modifier(Modifier::REVERSED));
        frame.render_widget(Clear, area);
        frame.render_stateful_widget(list, area, menu);
    }

    fn draw_sidebar(&mut self, frame: &mut Frame, area: Rect) {
        let branch_lines = 2 * self.branches.len().max(1) as u16;
        let [files, branch] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(branch_lines + 2)]).areas(area);
        self.draw_files(frame, files);
        self.draw_branch(frame, branch);
    }

    fn draw_files(&mut self, frame: &mut Frame, area: Rect) {
        let items: Vec<ListItem> = self
            .rows
            .iter()
            .map(|row| match row {
                Row::Header(dir) => Line::from(Span::raw(dir.clone()).bold()).into(),
                Row::Folder { name, depth } => {
                    Line::from(format!("{}▼ {name}", INDENT.repeat(*depth))).dark_gray().into()
                }
                Row::File { change, depth } => {
                    let [staged, unstaged] = status_spans(&change.status);
                    let indent = Span::raw(INDENT.repeat(*depth));
                    Line::from(vec![indent, staged, unstaged, Span::raw(" "), file_name_span(change)]).into()
                }
            })
            .collect();
        let count = self.rows_holding_files().len();
        let title = if self.loaded { format!(" Changes ({count}) ") } else { " Changes ".to_string() };
        let block = Block::bordered().title(title);
        self.file_rows = block.inner(area);
        // A background instead of reversed colors, so the selected file's status stays readable.
        let list = List::new(items)
            .block(block)
            .highlight_symbol(SELECTED_MARK.cyan())
            .highlight_spacing(HighlightSpacing::Always)
            .highlight_style(Style::new().bg(SELECTED_BACKGROUND));
        self.scroll_to_folders_of_selected();
        frame.render_stateful_widget(list, area, &mut self.list);
    }

    // The list scrolls only as far as the selected file, which would hide the folders right above it.
    fn scroll_to_folders_of_selected(&mut self) {
        let Some(selected) = self.list.selected() else {
            return;
        };
        let above = self.rows[..selected].iter().rev().take_while(|row| !matches!(row, Row::File { .. })).count();
        let offset = self.list.offset_mut();
        *offset = (*offset).min(selected - above);
    }

    fn draw_branch(&self, frame: &mut Frame, area: Rect) {
        let lines: Vec<Line> = self.branches.iter().flat_map(|(dir, b)| branch_lines(dir, b)).collect();
        frame.render_widget(Paragraph::new(lines).block(Block::bordered().title(" Branch ")), area);
    }

    fn draw_diff(&mut self, frame: &mut Frame, area: Rect) {
        let title = self.selected().map(|c| format!(" {} ", c.path_from_root())).unwrap_or_default();
        let mut block = Block::bordered().title(title);
        self.diff_height = block.inner(area).height;
        let has_marks = self.diff.iter().any(|line| line.is_marked_unstaged);
        if has_marks {
            block = block.title(Line::from(format!(" {UNSTAGED_MARK}not staged ")).yellow().right_aligned());
        }
        let lines: Vec<Line> = self
            .diff
            .iter()
            .map(|line| {
                let text = diff_line(&line.text);
                match (has_marks, line.is_marked_unstaged) {
                    (false, _) => Line::from(text),
                    (true, true) => Line::from(vec![UNSTAGED_MARK.yellow().bold(), text]),
                    (true, false) => Line::from(vec![Span::raw(" ".repeat(UNSTAGED_MARK.chars().count())), text]),
                }
            })
            .collect();
        frame.render_widget(Paragraph::new(lines).block(block).scroll((self.diff_scroll, 0)), area);
    }
}

// A nested repository's first line starts with its folder, so its branch is not taken for the outer one.
fn branch_lines(dir: &str, b: &Branch) -> [Line<'static>; 2] {
    let mut name = Vec::new();
    if !dir.is_empty() {
        name.push(Span::raw(format!("{dir} ")).bold());
    }
    name.push(Span::styled(b.name.clone(), Style::new().fg(Color::Green).bold()));
    match &b.upstream {
        Some(upstream) => {
            name.push(Span::raw(format!(" → {upstream}")).dark_gray());
            if b.ahead > 0 {
                name.push(Span::raw(format!(" ↑{}", b.ahead)).yellow());
            }
            if b.behind > 0 {
                name.push(Span::raw(format!(" ↓{}", b.behind)).yellow());
            }
        }
        None => name.push(Span::raw(" (no upstream)").dark_gray()),
    }
    let head = Line::raw(b.last_commit.clone().unwrap_or_else(|| "no commits yet".to_string()));
    [Line::from(name), head]
}

fn copy_to_clipboard(text: &str) -> Result<()> {
    let mut pbcopy = Command::new("pbcopy").stdin(Stdio::piped()).spawn()?;
    pbcopy.stdin.take().expect("stdin is piped").write_all(text.as_bytes())?;
    pbcopy.wait()?;
    Ok(())
}

// Colors the staged and unstaged columns apart, as `git status` does, so "MM" shows which half is staged.
fn status_spans(status: &str) -> [Span<'static>; 2] {
    if status == "??" {
        return ["?".magenta(), "?".magenta()];
    }
    let column = |c: char, style: Style| match c {
        ' ' => Span::raw("·").dark_gray(),
        c => Span::styled(c.to_string(), style),
    };
    let mut chars = status.chars();
    let staged = chars.next().unwrap_or(' ');
    let unstaged = chars.next().unwrap_or(' ');
    [column(staged, Style::new().green()), column(unstaged, Style::new().red())]
}

// Colors the name by how much of the file is staged, so what is left to review stands out.
fn file_name_span(change: &Change) -> Span<'static> {
    let split = |path: &str| {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        (folder.to_string(), name.to_string())
    };
    let (folder, name) = split(&change.path);
    let label = match &change.renamed_from {
        Some(old) => match split(old) {
            (old_folder, old_name) if old_folder == folder => format!("{old_name} → {name}"),
            _ => format!("{old} → {name}"),
        },
        None => name,
    };
    if change.is_partly_staged() {
        label.yellow()
    } else if !change.has_unstaged() {
        label.green()
    } else {
        Span::raw(label)
    }
}

fn diff_line(line: &str) -> Span<'static> {
    let is_header = ["+++", "---", "diff ", "index "].iter().any(|p| line.starts_with(p));
    // Headers recede so the hunks carry the eye.
    let style = if is_header {
        Style::new().fg(Color::DarkGray)
    } else if line.starts_with('+') {
        Style::new().fg(Color::Green)
    } else if line.starts_with('-') {
        Style::new().fg(Color::Red)
    } else if line.starts_with("@@") {
        Style::new().fg(Color::Cyan)
    } else {
        Style::new()
    };
    Span::styled(line.replace('\t', TAB_AS_SPACES), style)
}
