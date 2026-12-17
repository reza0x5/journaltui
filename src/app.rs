use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::ListState;

use crate::journal::{self, Entry, Options};

pub const SIDEBAR_ROWS: usize = 8;
pub const LINES_CHOICES: [usize; 4] = [200, 500, 1000, 5000];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Logs,
    Sidebar,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Modal {
    None,
    Help,
    Detail,
    Units,
    Boots,
}

#[derive(Clone, Debug)]
pub struct BootChoice {
    pub arg: Option<String>,
    pub label: String,
}

pub struct App {
    pub opts: Options,
    pub entries: Vec<Entry>,
    pub filtered: Vec<usize>,
    pub search: String,
    pub search_input: String,
    pub search_editing: bool,
    pub focus: Focus,
    pub sidebar_row: usize,
    pub list_state: ListState,
    pub modal: Modal,
    pub detail_entry: Option<Entry>,
    pub detail_scroll: u16,
    pub detail_max_scroll: u16,
    pub help_scroll: u16,
    pub help_max_scroll: u16,
    pub units: Vec<String>,
    units_loaded: bool,
    pub units_state: ListState,
    pub boots: Vec<BootChoice>,
    boots_loaded: bool,
    pub boots_state: ListState,
    pub error: Option<String>,
    pub needs_reload: bool,
    pub reset_on_reload: bool,
    pub follow: bool,
    pub last_refresh: Instant,
    pub quit: bool,
}

impl App {
    pub fn new() -> Self {
        Self {
            opts: Options::default(),
            entries: Vec::new(),
            filtered: Vec::new(),
            search: String::new(),
            search_input: String::new(),
            search_editing: false,
            focus: Focus::Logs,
            sidebar_row: 0,
            list_state: ListState::default(),
            modal: Modal::None,
            detail_entry: None,
            detail_scroll: 0,
            detail_max_scroll: 0,
            help_scroll: 0,
            help_max_scroll: 0,
            units: Vec::new(),
            units_loaded: false,
            units_state: ListState::default(),
            boots: Vec::new(),
            boots_loaded: false,
            boots_state: ListState::default(),
            error: None,
            needs_reload: true,
            reset_on_reload: true,
            follow: false,
            last_refresh: Instant::now(),
            quit: false,
        }
    }

    pub fn reload(&mut self, reset_selection: bool) {
        let result = journal::fetch_entries(&self.opts);
        self.entries = result.entries;
        self.error = result.error;
        self.rebuild_filtered(reset_selection);
        self.last_refresh = Instant::now();
    }

    fn rebuild_filtered(&mut self, reset_selection: bool) {
        let old_len = self.filtered.len();
        let needle = self.search.to_lowercase();
        self.filtered = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(idx, entry)| {
                if needle.is_empty() || entry.search_text.contains(&needle) {
                    Some(idx)
                } else {
                    None
                }
            })
            .collect();

        let count = self.filtered.len();
        if count == 0 {
            self.list_state.select(None);
            return;
        }
        let selected = if reset_selection {
            0
        } else {
            self.list_state.selected().unwrap_or(0).min(count - 1)
        };
        if reset_selection || old_len != count {
            self.list_state = ListState::default();
        }
        self.list_state.select(Some(selected));
    }

    fn request_reload(&mut self, reset: bool) {
        self.needs_reload = true;
        self.reset_on_reload = reset;
    }

    fn selected_entry(&self) -> Option<&Entry> {
        self.list_state
            .selected()
            .and_then(|sel| self.filtered.get(sel))
            .and_then(|&idx| self.entries.get(idx))
    }

    fn toggle_follow(&mut self) {
        self.follow = !self.follow;
        self.last_refresh = Instant::now();
    }

    fn ensure_units(&mut self) {
        if !self.units_loaded {
            self.units_loaded = true;
            self.units = journal::fetch_units();
        }
    }

    fn ensure_boots(&mut self) {
        if self.boots_loaded {
            return;
        }
        self.boots_loaded = true;
        self.boots = vec![
            BootChoice {
                arg: None,
                label: "All boots (default)".to_string(),
            },
            BootChoice {
                arg: Some("0".to_string()),
                label: "Current boot (0)".to_string(),
            },
        ];
        for boot in journal::fetch_boots() {
            if boot.arg == "0" {
                continue;
            }
            self.boots.push(BootChoice {
                arg: Some(boot.arg),
                label: boot.label,
            });
        }
    }

    fn open_units(&mut self) {
        self.ensure_units();
        let selected = self
            .opts
            .unit
            .as_ref()
            .and_then(|unit| self.units.iter().position(|u| u == unit))
            .map(|idx| idx + 1)
            .unwrap_or(0)
            .min(self.units.len());
        self.units_state = ListState::default();
        self.units_state.select(Some(selected));
        self.modal = Modal::Units;
    }

    fn open_boots(&mut self) {
        self.ensure_boots();
        let selected = self
            .boots
            .iter()
            .position(|b| b.arg == self.opts.boot)
            .unwrap_or(0);
        self.boots_state = ListState::default();
        self.boots_state.select(Some(selected));
        self.modal = Modal::Boots;
    }

    fn open_detail(&mut self) {
        if let Some(entry) = self.selected_entry().cloned() {
            self.detail_entry = Some(entry);
            self.detail_scroll = 0;
            self.modal = Modal::Detail;
        }
    }

    fn move_selection(&mut self, delta: isize) {
        let count = self.filtered.len();
        if count == 0 {
            return;
        }
        let current = self.list_state.selected().unwrap_or(0) as isize;
        let next = (current + delta).clamp(0, count as isize - 1) as usize;
        self.list_state.select(Some(next));
    }

    fn cycle_unit(&mut self, dir: i32) {
        self.ensure_units();
        if self.units.is_empty() {
            return;
        }
        let mut choices: Vec<Option<String>> = Vec::with_capacity(self.units.len() + 1);
        choices.push(None);
        choices.extend(self.units.iter().cloned().map(Some));
        let current = choices
            .iter()
            .position(|choice| *choice == self.opts.unit)
            .unwrap_or(0) as i32;
        let next = (current + dir).rem_euclid(choices.len() as i32) as usize;
        self.opts.unit = choices[next].clone();
        self.request_reload(true);
    }

    fn cycle_boot(&mut self, dir: i32) {
        self.ensure_boots();
        if self.boots.is_empty() {
            return;
        }
        let current = self
            .boots
            .iter()
            .position(|boot| boot.arg == self.opts.boot)
            .unwrap_or(0) as i32;
        let next = (current + dir).rem_euclid(self.boots.len() as i32) as usize;
        self.opts.boot = self.boots[next].arg.clone();
        self.request_reload(true);
    }

    fn change_option(&mut self, row: usize, dir: i32) {
        match row {
            0 => {
                self.opts.time = self.opts.time.cycle(dir);
                self.request_reload(true);
            }
            1 => {
                self.opts.priority = self.opts.priority.cycle(dir);
                self.request_reload(true);
            }
            2 => {
                self.opts.source = self.opts.source.cycle(dir);
                self.request_reload(true);
            }
            3 => self.cycle_unit(dir),
            4 => self.cycle_boot(dir),
            5 => {
                let current = LINES_CHOICES
                    .iter()
                    .position(|&n| n == self.opts.lines)
                    .unwrap_or(1) as i32;
                let next = (current + dir).rem_euclid(LINES_CHOICES.len() as i32) as usize;
                self.opts.lines = LINES_CHOICES[next];
                self.request_reload(true);
            }
            6 => {
                self.opts.newest_first = !self.opts.newest_first;
                self.request_reload(true);
            }
            7 => self.toggle_follow(),
            _ => {}
        }
    }

    fn activate_option(&mut self, row: usize) {
        match row {
            3 => self.open_units(),
            4 => self.open_boots(),
            _ => self.change_option(row, 1),
        }
    }

    fn apply_search(&mut self) {
        self.search = self.search_input.trim().to_string();
        self.search_editing = false;
        self.rebuild_filtered(true);
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C'))
        {
            self.quit = true;
            return;
        }

        if self.search_editing {
            match key.code {
                KeyCode::Enter => self.apply_search(),
                KeyCode::Esc => {
                    self.search_editing = false;
                    self.search_input.clear();
                }
                KeyCode::Backspace => {
                    self.search_input.pop();
                }
                KeyCode::Char(c) => self.search_input.push(c),
                _ => {}
            }
            return;
        }

        match self.modal {
            Modal::None => self.handle_main_key(key),
            Modal::Help => self.handle_help_key(key),
            Modal::Detail => self.handle_detail_key(key),
            Modal::Units => self.handle_units_key(key),
            Modal::Boots => self.handle_boots_key(key),
        }
    }

    fn handle_main_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('?') => {
                self.help_scroll = 0;
                self.modal = Modal::Help;
            }
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Char('/') => {
                self.search_input = self.search.clone();
                self.search_editing = true;
            }
            KeyCode::Char('r') => self.request_reload(false),
            KeyCode::Char('f') => self.toggle_follow(),
            KeyCode::Tab | KeyCode::BackTab => {
                self.focus = match self.focus {
                    Focus::Logs => Focus::Sidebar,
                    Focus::Sidebar => Focus::Logs,
                };
            }
            _ => match self.focus {
                Focus::Sidebar => match key.code {
                    KeyCode::Up | KeyCode::Char('k') => {
                        self.sidebar_row = self.sidebar_row.saturating_sub(1);
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        self.sidebar_row = (self.sidebar_row + 1).min(SIDEBAR_ROWS - 1);
                    }
                    KeyCode::Left | KeyCode::Char('h') => {
                        self.change_option(self.sidebar_row, -1);
                    }
                    KeyCode::Right | KeyCode::Char('l') | KeyCode::Enter | KeyCode::Char(' ') => {
                        self.activate_option(self.sidebar_row);
                    }
                    KeyCode::Esc => self.focus = Focus::Logs,
                    _ => {}
                },
                Focus::Logs => match key.code {
                    KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
                    KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
                    KeyCode::PageUp => self.move_selection(-10),
                    KeyCode::PageDown => self.move_selection(10),
                    KeyCode::Home | KeyCode::Char('g') => {
                        if !self.filtered.is_empty() {
                            self.list_state.select(Some(0));
                        }
                    }
                    KeyCode::End | KeyCode::Char('G') => {
                        if !self.filtered.is_empty() {
                            self.list_state.select(Some(self.filtered.len() - 1));
                        }
                    }
                    KeyCode::Enter => self.open_detail(),
                    KeyCode::Esc if !self.search.is_empty() => {
                        self.search.clear();
                        self.rebuild_filtered(true);
                    }
                    _ => {}
                },
            },
        }
    }

    fn handle_help_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') | KeyCode::Char('?') => {
                self.modal = Modal::None;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.help_scroll = self.help_scroll.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.help_scroll = (self.help_scroll + 1).min(self.help_max_scroll);
            }
            KeyCode::PageUp => {
                self.help_scroll = self.help_scroll.saturating_sub(10);
            }
            KeyCode::PageDown => {
                self.help_scroll = (self.help_scroll + 10).min(self.help_max_scroll);
            }
            KeyCode::Home | KeyCode::Char('g') => self.help_scroll = 0,
            KeyCode::End | KeyCode::Char('G') => self.help_scroll = self.help_max_scroll,
            _ => {}
        }
    }

    fn handle_detail_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') | KeyCode::Char('?') => {
                self.modal = Modal::None;
                self.detail_entry = None;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.detail_scroll = self.detail_scroll.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.detail_scroll = (self.detail_scroll + 1).min(self.detail_max_scroll);
            }
            KeyCode::PageUp => {
                self.detail_scroll = self.detail_scroll.saturating_sub(10);
            }
            KeyCode::PageDown => {
                self.detail_scroll = (self.detail_scroll + 10).min(self.detail_max_scroll);
            }
            KeyCode::Home | KeyCode::Char('g') => self.detail_scroll = 0,
            KeyCode::End | KeyCode::Char('G') => self.detail_scroll = self.detail_max_scroll,
            _ => {}
        }
    }

    fn move_units(&mut self, delta: isize) {
        let count = self.units.len() + 1;
        let current = self.units_state.selected().unwrap_or(0) as isize;
        let next = (current + delta).clamp(0, count as isize - 1) as usize;
        self.units_state.select(Some(next));
    }

    fn handle_units_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.modal = Modal::None,
            KeyCode::Up | KeyCode::Char('k') => self.move_units(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_units(1),
            KeyCode::PageUp => self.move_units(-10),
            KeyCode::PageDown => self.move_units(10),
            KeyCode::Home => self.units_state.select(Some(0)),
            KeyCode::End => self.units_state.select(Some(self.units.len())),
            KeyCode::Enter => {
                let selected = self.units_state.selected().unwrap_or(0);
                self.opts.unit = if selected == 0 {
                    None
                } else {
                    self.units.get(selected - 1).cloned()
                };
                self.modal = Modal::None;
                self.request_reload(true);
            }
            _ => {}
        }
    }

    fn move_boots(&mut self, delta: isize) {
        let count = self.boots.len();
        if count == 0 {
            return;
        }
        let current = self.boots_state.selected().unwrap_or(0) as isize;
        let next = (current + delta).clamp(0, count as isize - 1) as usize;
        self.boots_state.select(Some(next));
    }

    fn handle_boots_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.modal = Modal::None,
            KeyCode::Up | KeyCode::Char('k') => self.move_boots(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_boots(1),
            KeyCode::PageUp => self.move_boots(-10),
            KeyCode::PageDown => self.move_boots(10),
            KeyCode::Home => self.boots_state.select(Some(0)),
            KeyCode::End => {
                if !self.boots.is_empty() {
                    self.boots_state.select(Some(self.boots.len() - 1));
                }
            }
            KeyCode::Enter => {
                let selected = self.boots_state.selected().unwrap_or(0);
                self.opts.boot = self.boots.get(selected).and_then(|b| b.arg.clone());
                self.modal = Modal::None;
                self.request_reload(true);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::parse_line;

    fn entry(message: &str) -> Entry {
        parse_line(&format!(
            r#"{{"PRIORITY":"6","SYSLOG_IDENTIFIER":"app","MESSAGE":"{message}"}}"#
        ))
        .unwrap()
    }

    #[test]
    fn search_filters_entries_and_clamps_selection() {
        let mut app = App::new();
        app.entries = vec![
            entry("alpha failure"),
            entry("beta ok"),
            entry("alpha again"),
        ];
        app.search = "alpha".to_string();
        app.rebuild_filtered(true);
        assert_eq!(app.filtered.len(), 2);
        assert_eq!(app.list_state.selected(), Some(0));

        app.list_state.select(Some(1));
        app.search.clear();
        app.rebuild_filtered(false);
        assert_eq!(app.filtered.len(), 3);
        assert_eq!(app.list_state.selected(), Some(1));
    }
}
