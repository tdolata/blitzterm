mod ai;
mod app;
mod data;
mod game;
mod hex;
mod save;
mod ui;

use anyhow::Result;
use app::App;
use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

fn find_campaigns_dir() -> PathBuf {
    let local = PathBuf::from("campaigns");
    if local.exists() {
        return local;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let beside_exe = parent.join("campaigns");
            if beside_exe.exists() {
                return beside_exe;
            }
        }
    }
    local
}

fn main() -> Result<()> {
    let mut dev_mode = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--dev" | "-d" => dev_mode = true,
            "--help" | "-h" => {
                println!("BlitzTerm — turowa strategia operacyjna na mapie heksagonalnej\n");
                println!("Użycie: blitzterm [OPCJE]\n");
                println!("Opcje:");
                println!("  -d, --dev    Tryb deweloperski (wybór dowolnego scenariusza w menu)");
                println!("  -h, --help   Wyświetla tę pomoc");
                return Ok(());
            }
            other => {
                eprintln!("Nieznany argument: {} (użyj --help)", other);
                std::process::exit(1);
            }
        }
    }

    let campaigns_dir = find_campaigns_dir();
    let campaigns = data::load_all_campaigns(&campaigns_dir)?;

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(campaigns, dev_mode);
    let res = run_loop(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    res
}

fn run_loop(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, app: &mut App) -> Result<()> {
    while !app.should_quit {
        app.tick();
        terminal.draw(|f| ui::draw(f, app))?;

        if event::poll(Duration::from_millis(40))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    app.handle_key(key);
                }
                Event::Mouse(mouse) => {
                    app.handle_mouse(mouse);
                }
                _ => {}
            }
        }
    }
    Ok(())
}
