use crate::git::{Change, Status};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, HighlightSpacing, List, ListItem, ListState};
use std::ops::Range;

const SELECTED_MARK: &str = "▌";
const SELECTED_BACKGROUND: Color = Color::Indexed(237);
const INDENT: &str = "  ";

#[derive(Default)]
pub struct FileList {
    loaded: bool,
    files: Vec<Change>,
    selected_file: usize,
    rows: Vec<Row>,
    rows_area: Rect,
    scroll: ListState,
}

enum Row {
    Header(String),
    Folder { name: String, depth: usize },
    File { index: usize, depth: usize },
}

impl FileList {
    pub fn replace(&mut self, statuses: &[Status]) {
        let previous = self.selected().cloned();
        self.loaded = true;
        self.files.clear();
        self.rows.clear();
        for status in statuses {
            if !status.dir.is_empty() && !status.changes.is_empty() {
                self.rows.push(Row::Header(status.dir.clone()));
            }
            let start = self.files.len();
            self.files.extend_from_slice(&status.changes);
            push_tree_rows(&self.files, start..self.files.len(), 0, 0, &mut self.rows);
        }
        let same_file = previous.and_then(|p| self.files.iter().position(|file| file.is_same_file(&p)));
        let nearest = self.selected_file.min(self.files.len().saturating_sub(1));
        self.selected_file = same_file.unwrap_or(nearest);
    }

    pub fn selected(&self) -> Option<&Change> {
        self.files.get(self.selected_file)
    }

    pub fn move_by(&mut self, delta: isize) {
        let last = self.files.len().saturating_sub(1);
        self.selected_file = self.selected_file.saturating_add_signed(delta).min(last);
    }

    pub fn click(&mut self, column: u16, row: u16) {
        if !self.rows_area.contains((column, row).into()) {
            return;
        }
        let clicked = self.scroll.offset() + (row - self.rows_area.y) as usize;
        if let Some(Row::File { index, .. }) = self.rows.get(clicked) {
            self.selected_file = *index;
        }
    }

    pub fn draw(&mut self, frame: &mut Frame, area: Rect) {
        let title = if self.loaded { format!(" Changes ({}) ", self.files.len()) } else { " Changes ".to_string() };
        let block = Block::bordered().title(title);
        self.rows_area = block.inner(area);
        self.scroll_to_selected_and_its_folders();
        let items: Vec<ListItem> = self.rows.iter().map(|row| self.row_line(row).into()).collect();
        let list = List::new(items)
            .block(block)
            .highlight_symbol(SELECTED_MARK.cyan())
            .highlight_spacing(HighlightSpacing::Always)
            .highlight_style(Style::new().bg(SELECTED_BACKGROUND));
        frame.render_stateful_widget(list, area, &mut self.scroll);
    }

    fn row_line(&self, row: &Row) -> Line<'static> {
        match row {
            Row::Header(dir) => Line::from(dir.clone().bold()),
            Row::Folder { name, depth } => Line::from(format!("{}▼ {name}", INDENT.repeat(*depth))).dark_gray(),
            Row::File { index, depth } => {
                let file = &self.files[*index];
                let [staged, unstaged] = status_spans(&file.status);
                Line::from(vec![INDENT.repeat(*depth).into(), staged, unstaged, " ".into(), file_name_span(file)])
            }
        }
    }

    fn scroll_to_selected_and_its_folders(&mut self) {
        let is_selected = |row: &Row| matches!(row, Row::File { index, .. } if *index == self.selected_file);
        let selected = self.rows.iter().position(is_selected);
        self.scroll.select(selected);
        let above = &self.rows[..selected.unwrap_or(0)];
        let first_folder = above.iter().rposition(|row| matches!(row, Row::File { .. })).map_or(0, |file| file + 1);
        *self.scroll.offset_mut() = self.scroll.offset().min(first_folder);
    }
}

fn push_tree_rows(sorted: &[Change], range: Range<usize>, parent_len: usize, depth: usize, rows: &mut Vec<Row>) {
    let mut index = range.start;
    while index < range.end {
        let path = &sorted[index].path;
        let Some(slash) = split_folder(path).0[parent_len..].find('/') else {
            rows.push(Row::File { index, depth });
            index += 1;
            continue;
        };
        let folder = &path[..=parent_len + slash];
        let inside = sorted[index..range.end].iter().take_while(|file| file.path.starts_with(folder)).count();
        let end = index + inside;
        let shared = shared_folder(path, &sorted[end - 1].path);
        rows.push(Row::Folder { name: shared[parent_len..].trim_end_matches('/').to_string(), depth });
        push_tree_rows(sorted, index..end, shared.len(), depth + 1, rows);
        index = end;
    }
}

fn shared_folder<'a>(a: &'a str, b: &str) -> &'a str {
    let folders = split_folder(a).0.split_inclusive('/').zip(split_folder(b).0.split_inclusive('/'));
    let len = folders.take_while(|(x, y)| x == y).map(|(x, _)| x.len()).sum();
    &a[..len]
}

fn status_spans(status: &str) -> [Span<'static>; 2] {
    if status == "??" {
        return ["?".magenta(), "?".magenta()];
    }
    let column = |c: char, style: Style| match c {
        ' ' => "·".dark_gray(),
        c => Span::styled(c.to_string(), style),
    };
    let mut chars = status.chars();
    let staged = chars.next().unwrap_or(' ');
    let unstaged = chars.next().unwrap_or(' ');
    [column(staged, Style::new().green()), column(unstaged, Style::new().red())]
}

fn file_name_span(change: &Change) -> Span<'static> {
    let (folder, name) = split_folder(&change.path);
    let label = match change.renamed_from.as_deref().map(|old| (old, split_folder(old))) {
        Some((_, (old_folder, old_name))) if old_folder == folder => format!("{name} ← {old_name}"),
        Some((old, _)) => format!("{name} ← {old}"),
        None => name.to_string(),
    };
    if change.is_partly_staged() {
        label.yellow()
    } else if !change.has_unstaged() {
        label.green()
    } else {
        Span::raw(label)
    }
}

fn split_folder(path: &str) -> (&str, &str) {
    let is_nested_repository = path.ends_with('/');
    let name_end = path.len() - usize::from(is_nested_repository);
    path.split_at(path[..name_end].rfind('/').map_or(0, |slash| slash + 1))
}
