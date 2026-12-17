mod ai;
mod app;
mod data;
mod game;
mod gfx;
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
use gfx::{GfxRenderer, GraphicsArg};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use ratatui_image::picker::ProtocolType;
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
    let mut gfx_arg = GraphicsArg::Auto;

    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--dev" | "-d" => dev_mode = true,
            "--gfx" | "--pixel" => gfx_arg = GraphicsArg::ForcePixel(None),
            "--gfx=sixel" | "--sixel" => gfx_arg = GraphicsArg::ForcePixel(Some(ProtocolType::Sixel)),
            "--gfx=kitty" | "--kitty" => gfx_arg = GraphicsArg::ForcePixel(Some(ProtocolType::Kitty)),
            "--gfx=iterm2" | "--iterm2" => {
                gfx_arg = GraphicsArg::ForcePixel(Some(ProtocolType::Iterm2))
            }
            "--gfx=halfblocks" | "--halfblocks" => {
                gfx_arg = GraphicsArg::ForcePixel(Some(ProtocolType::Halfblocks))
            }
            "--text" | "--ascii" => gfx_arg = GraphicsArg::ForceText,
            "--help" | "-h" => {
                println!("BlitzTerm — turowa strategia operacyjna na mapie heksagonalnej\n");
                println!("Użycie: blitzterm [OPCJE]\n");
                println!("Opcje:");
                println!("  -d, --dev              Tryb deweloperski (wybór dowolnego scenariusza w menu)");
                println!("      --gfx, --pixel     Wymuś grafikę pikselową (auto-wykryty protokół)");
                println!("      --gfx=sixel        Wymuś protokół Sixel (np. Windows Terminal, Konsole)");
                println!("      --gfx=kitty        Wymuś protokół Kitty (Kitty, Ghostty, WezTerm)");
                println!("      --gfx=iterm2       Wymuś protokół iTerm2");
                println!("      --gfx=halfblocks   Wymuś grafikę pikselową na półblokach UTF-8");
                println!("      --text, --ascii    Wymuś tryb tekstowy UTF-8");
                println!("  -h, --help             Wyświetla tę pomoc");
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

    // Query terminal graphics capabilities BEFORE entering alternate screen
    let mut gfx = GfxRenderer::init(gfx_arg);

    // Restore the terminal before printing a panic message, otherwise a panic leaves the
    // user's shell stuck in raw mode / alternate screen with mouse capture enabled.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture);
        default_hook(info);
    }));

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(campaigns, dev_mode, gfx.pixel_mode, gfx.font_size(), gfx.protocol_label);
    let res = run_loop(&mut terminal, &mut app, &mut gfx);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    res
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    gfx: &mut GfxRenderer,
) -> Result<()> {
    let mut needs_redraw = true;
    let mut last_screen = std::mem::discriminant(&app.screen);
    let mut last_confirm = app.confirm_dialog.is_some();

    while !app.should_quit {
        if app.tick() {
            needs_redraw = true;
        }
        if gfx.pixel_mode != app.pixel_mode {
            gfx.pixel_mode = app.pixel_mode;
            gfx.invalidate();
            terminal.clear()?;
            needs_redraw = true;
        }
        let cur_screen = std::mem::discriminant(&app.screen);
        let cur_confirm = app.confirm_dialog.is_some();
        if cur_screen != last_screen || cur_confirm != last_confirm {
            last_screen = cur_screen;
            last_confirm = cur_confirm;
            if gfx.pixel_mode {
                terminal.clear()?;
            }
            needs_redraw = true;
        }
        if needs_redraw {
            terminal.draw(|f| ui::draw(f, app, gfx))?;
            needs_redraw = false;
        }

        if event::poll(Duration::from_millis(40))? {
            // Drain all queued input events before redrawing so fast mouse sweeps coalesce cleanly
            loop {
                match event::read()? {
                    Event::Key(key) if key.kind == KeyEventKind::Press => {
                        app.handle_key(key);
                        needs_redraw = true;
                    }
                    Event::Mouse(mouse) => {
                        if app.handle_mouse(mouse) {
                            needs_redraw = true;
                        }
                    }
                    Event::Resize(_, _) => {
                        gfx.invalidate();
                        needs_redraw = true;
                    }
                    _ => {}
                }
                if app.should_quit || !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
    }
    Ok(())
}
