use arboard::Clipboard;
use color_eyre::eyre::Result;
use crossterm::event::{Event, EventStream, KeyCode, KeyEventKind, MouseButton, MouseEventKind};
use futures::StreamExt;
use ratatui::{DefaultTerminal, layout::Rect};
use std::time::Duration;
use std::{collections::HashMap, result::Result::Ok};
use tokio::time::{Instant, interval};

use crate::{
    calc::Calc,
    common::{
        AppSize, AppState, AppView, Operation,
        UserInput::{self},
    },
    ui::render_ui,
};

/// Main app
#[derive(Default, Clone)]
pub struct CalcApp {
    pub state: AppState,
    pub view: AppView,
    pub size: AppSize,
    pub altscreen: bool,
    pub text_input: String,
    pub input_cursor_position: i32,
    pub operation: Operation,
    pub first_part: String,
    pub second_part: String,
    pub total_text: String,
    pub button_areas: Vec<(Rect, &'static str)>,
    pub btn_pressed_at: Option<Instant>,
    pub active_btn: HashMap<String, Instant>,
}

impl CalcApp {
    pub fn new() -> Self {
        Self {
            state: AppState::default(),
            view: AppView::default(),
            size: AppSize::default(),
            altscreen: false,
            text_input: String::from("0"),
            input_cursor_position: 1,
            operation: Operation::None,
            first_part: String::new(),
            second_part: String::new(),
            total_text: String::new(),
            button_areas: vec![],
            btn_pressed_at: None,
            active_btn: HashMap::new(),
        }
    }

    pub async fn run(mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        let mut reader = EventStream::new();
        let mut tick = interval(Duration::from_millis(50));

        while self.is_running() {
            terminal.draw(|frame| render_ui(&mut self, frame))?;

            tokio::select! {
                Some(Ok(event)) = reader.next() => {
                    self.handle_events(event);
                }
                _ = tick.tick() => {}
            }
        }
        drop(reader);
        Ok(())
    }

    fn is_running(&self) -> bool {
        self.state == AppState::Running
    }

    // Keybinds
    fn handle_events(&mut self, event: Event) {
        match event {
            Event::Key(key) => {
                if key.kind == KeyEventKind::Press && self.view == AppView::Main {
                    match key.code {
                        KeyCode::Char('Q') => self.quit(),
                        KeyCode::Char('C') | KeyCode::Esc => {
                            self.trigger_button_anim("C");
                            self.reset();
                        }
                        KeyCode::Char('c') => {
                            self.trigger_button_anim("CE");
                            self.clear_input();
                        }
                        KeyCode::Char('y') => self.yank_result(),
                        KeyCode::Char('p') => self.paste_result(),
                        KeyCode::Char('?') => self.set_view(AppView::Help),
                        KeyCode::Char('%') => {
                            self.trigger_button_anim("%");
                            self.calc_procent();
                        }
                        KeyCode::Backspace => {
                            self.trigger_button_anim("Del");
                            self.backspace_action();
                        }
                        KeyCode::Enter | KeyCode::Char('=') => {
                            self.trigger_button_anim("=");
                            self.do_calc();
                        }
                        KeyCode::Char(c) => self.typing_action(c),
                        _ => (),
                    }
                } else if key.kind == KeyEventKind::Press && self.view == AppView::Help {
                    match key.code {
                        KeyCode::Char('Q') => self.quit(),
                        KeyCode::Char('?') => self.set_view(AppView::Main),
                        KeyCode::Esc => self.set_view(AppView::Main),
                        _ => (),
                    }
                }
            }
            Event::Mouse(mouse) => {
                if let MouseEventKind::Up(MouseButton::Left) = mouse.kind
                    && self.view == AppView::Main
                {
                    self.handle_mouse(mouse.column, mouse.row)
                }
            }
            _ => (),
        };
    }

    fn typing_action(&mut self, c: char) {
        if self.text_input == "Cannot divide by zero!" {
            self.reset();
        }

        let char_type = match c {
            '0'..='9' | '.' => UserInput::Symbol,
            '+' | '-' | '*' | '/' => UserInput::Operation,
            _ => UserInput::None,
        };

        if char_type != UserInput::None {
            self.btn_pressed_at = Some(Instant::now());
            self.trigger_button_anim(c);
        }

        if self.text_input == "0" && c != '.' && char_type == UserInput::Symbol {
            self.text_input = c.to_string();
            return;
        }

        if self.text_input.contains(".") && c == '.' {
            return;
        }

        if char_type == UserInput::Symbol {
            if !self.first_part.is_empty() && self.text_input.is_empty() {
                self.text_input = String::new();
                self.input_cursor_position = 0;
            }

            self.text_input += &c.to_string();
            self.input_cursor_position += 1;
        }

        if char_type == UserInput::Operation {
            if !self.first_part.is_empty()
                && (!self.text_input.is_empty() && self.text_input != 0.to_string())
                && self.second_part.is_empty()
                && self.operation != Operation::None
            {
                self.first_part = Calc::calculate(
                    self.first_part.clone(),
                    self.text_input.clone(),
                    self.operation.clone(),
                );
                self.default_text();
            }

            self.operation = match c {
                '+' => Operation::Addition,
                '-' => Operation::Subtraction,
                '*' => Operation::Multiplication,
                '/' => Operation::Division,
                _ => Operation::None,
            };

            if self.first_part.is_empty() && !self.text_input.is_empty() {
                self.first_part = self.text_input.clone();
                self.total_text = format!("{} {}", self.first_part.clone(), self.operation);
                self.default_text();
            }

            if !self.first_part.is_empty()
                && !self.text_input.is_empty()
                && self.second_part.is_empty()
            {
                self.total_text = format!("{} {}", self.first_part.clone(), self.operation);
                self.default_text();
            }

            if !self.first_part.is_empty() & !self.second_part.is_empty()
                && !self.text_input.is_empty()
            {
                self.first_part = self.text_input.clone();
                self.second_part = String::new();
                self.total_text = format!("{} {}", self.first_part.clone(), self.operation);
                self.default_text();
            }
        }
    }

    fn backspace_action(&mut self) {
        if self.text_input == "0" {
            return;
        }

        if !self.text_input.is_empty() && self.input_cursor_position > 0 {
            self.input_cursor_position -= 1;
            self.text_input = self
                .text_input
                .chars()
                .take(self.input_cursor_position.try_into().unwrap())
                .collect();
        }

        if self.text_input == "-" {
            self.default_text();
        }

        if self.text_input.is_empty() && self.input_cursor_position == 0 {
            self.default_text();
        }
    }

    fn yank_result(&mut self) {
        let mut clipboard = Clipboard::new().unwrap();
        clipboard.set_text(self.text_input.clone()).unwrap();
    }

    fn paste_result(&mut self) {
        let mut clipboard = Clipboard::new().unwrap();
        let contents = clipboard.get_text().unwrap();

        if is_numeric(&contents) {
            self.text_input = contents;
            self.input_cursor_position = self.text_input.len().try_into().unwrap();
        }
    }

    fn do_calc(&mut self) {
        if !self.text_input.is_empty()
            && self.text_input != "Cannot divide by zero!"
            && !self.first_part.is_empty()
        {
            if self.second_part.is_empty() {
                self.second_part = self.text_input.clone();
            } else {
                self.first_part = self.text_input.clone();
            }

            self.total_text = format!(
                "{} {} {} =",
                self.first_part.clone(),
                self.operation,
                self.second_part.clone()
            );

            self.text_input = Calc::calculate(
                self.first_part.clone(),
                self.second_part.clone(),
                self.operation.clone(),
            );

            self.input_cursor_position = self.text_input.clone().len().try_into().unwrap();
        }
    }

    /// Calc 1% of x
    fn calc_procent(&mut self) {
        if self.text_input != "0" && !self.text_input.is_empty() {
            self.total_text = format!("1 % of {}", self.text_input);
            self.text_input = Calc::calc_procent(self.text_input.clone());
        }
    }

    /// Calc 1/x
    fn calc_one_divide_x(&mut self) {
        if self.text_input != "0" && !self.text_input.is_empty() {
            self.total_text = format!("1/({})", self.text_input);
            self.text_input = Calc::calc_one_divide_x(self.text_input.clone());
        }
    }

    /// Calc x²
    fn calc_x_sqr(&mut self) {
        if self.text_input != "0" && !self.text_input.is_empty() {
            self.total_text = format!("sqr({})", self.text_input);
            self.text_input = Calc::calc_sqr(self.text_input.clone());
        }
    }

    /// Calc ²√x
    fn calc_sqrt(&mut self) {
        if self.text_input != "0" && !self.text_input.is_empty() {
            self.total_text = format!("sqrt({})", self.text_input);
            self.text_input = Calc::calc_sqrt(self.text_input.clone());
        }
    }

    fn switch_plus_minus(&mut self) {
        if self.text_input.starts_with('-') {
            self.text_input = self.text_input.trim_start_matches('-').to_string();
        } else if self.text_input != "0" {
            self.text_input = format!("-{}", self.text_input);
        }
    }

    fn handle_mouse(&mut self, column: u16, row: u16) {
        for (rect, label) in &self.button_areas {
            if column >= rect.x
                && column < rect.x + rect.width
                && row >= rect.y
                && row < rect.y + rect.height
            {
                self.on_button_press(label);
                break;
            }
        }
    }

    fn on_button_press(&mut self, label: &str) {
        match label {
            "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "." => {
                for ch in label.chars() {
                    self.typing_action(ch);
                }
            }
            "+" | "-" | "*" | "/" => {
                let ch = label.chars().next().unwrap();
                self.typing_action(ch);
            }
            "=" => {
                self.trigger_button_anim("=");
                self.do_calc();
            }
            "C" => {
                self.trigger_button_anim("C");
                self.reset()
            }
            "CE" => {
                self.trigger_button_anim("CE");
                self.clear_input()
            }
            "Del" => {
                self.trigger_button_anim("Del");
                self.backspace_action()
            }
            "+/-" => {
                self.trigger_button_anim("+/-");
                self.switch_plus_minus();
            }
            "%" => {
                self.trigger_button_anim("%");
                self.calc_procent();
            }
            "1/x" => {
                self.trigger_button_anim("1/x");
                self.calc_one_divide_x()
            }
            "sqr" => {
                self.trigger_button_anim("sqr");
                self.calc_x_sqr();
            }
            "sqrt" => {
                self.trigger_button_anim("sqrt");
                self.calc_sqrt();
            }
            _ => {}
        }
    }

    fn set_view(&mut self, view: AppView) {
        self.view = view;
    }

    fn default_text(&mut self) {
        self.text_input = String::from("0");
        self.input_cursor_position = 1;
    }

    fn clear_input(&mut self) {
        self.default_text();
    }

    fn reset(&mut self) {
        self.default_text();
        self.first_part = String::new();
        self.operation = Operation::None;
        self.second_part = String::new();
        self.total_text = String::new();
    }

    fn quit(&mut self) {
        self.reset();
        self.state = AppState::Quit;
    }

    fn trigger_button_anim(&mut self, label: impl Into<String>) {
        self.active_btn.insert(label.into(), Instant::now());
    }
}

fn is_numeric(s: &str) -> bool {
    let trimmed = s.trim();
    !trimmed.contains(['e', 'E']) && trimmed.parse::<f64>().is_ok()
}
