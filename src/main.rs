mod app;
mod journal;
mod ui;

use std::{io, time::Duration};

use crossterm::event::{self, Event, KeyEventKind};

fn main() -> io::Result<()> {
    let mut terminal = ratatui::init();
    let mut app = app::App::new();
    let result = run(&mut terminal, &mut app);
    ratatui::restore();
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut app::App) -> io::Result<()> {
    loop {
        terminal.draw(|frame| ui::draw(frame, app))?;

        if app.needs_reload {
            app.needs_reload = false;
            let reset_selection = app.reset_on_reload;
            app.reload(reset_selection);
            continue;
        }

        if event::poll(Duration::from_millis(200))? {
            if let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
            {
                app.handle_key(key);
            }
            if app.quit {
                break;
            }
            continue;
        }

        if app.follow && app.last_refresh.elapsed() >= Duration::from_secs(2) {
            app.reload(false);
        }
        if app.quit {
            break;
        }
    }
    Ok(())
}
