use std::io::stdout;

use crate::{app::CalcApp, common::Args};
use clap::Parser;
use color_eyre::eyre::Result;
use crossterm::{
    cursor::MoveTo,
    event::{DisableMouseCapture, EnableMouseCapture},
    terminal::{Clear, ClearType},
};
use ratatui::{TerminalOptions, Viewport};
mod app;
mod calc;
mod common;
mod ui;

#[tokio::main]
async fn main() -> Result<()> {
    let (start_x, start_y) = crossterm::cursor::position()?;

    color_eyre::install()?;

    let args = Args::parse();

    let mut terminal = if args.altscreen {
        ratatui::init()
    } else {
        let height = if args.big { 67 } else { 27 };
        let options = TerminalOptions {
            viewport: Viewport::Inline(height),
        };
        ratatui::try_init_with_options(options)?
    };

    crossterm::execute!(stdout(), EnableMouseCapture)?;

    let mut app = CalcApp::new();
    if args.big {
        app.size = common::AppSize::Big;
    }
    if args.altscreen {
        app.altscreen = true;
    }

    let result = app.run(&mut terminal).await;

    crossterm::execute!(stdout(), DisableMouseCapture)?;
    ratatui::restore();

    crossterm::execute!(
        stdout(),
        Clear(ClearType::FromCursorDown),
        MoveTo(start_x, start_y)
    )?;

    result
}
