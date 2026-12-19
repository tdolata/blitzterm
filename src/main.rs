mod ai;
mod app;
mod data;
mod game;
mod gfx;
mod hex;
mod save;
mod settings;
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
    let mut tileset_arg: Option<gfx::TileSet> = None;
    let mut debug = false;
    let mut window_arg: Option<String> = None;
    let mut campaign_arg: Option<String> = None;
    let mut battle_arg: Option<usize> = None;
    let mut ai_arg: Option<ai::AiKind> = None;
    let mut ai_model: Option<String> = None;
    let mut ai_effort: Option<String> = None;
    let mut ai_acp: Option<Option<String>> = None;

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
            "--debug" => debug = true,
            a if a.starts_with("--ai=") || a.starts_with("--przeciwnik=") => {
                let v = a.split_once('=').map(|(_, v)| v).unwrap_or("");
                match ai::AiKind::from_id(v) {
                    Some(k) => ai_arg = Some(k),
                    None => {
                        eprintln!("Nieznany przeciwnik „{}”. Dostępne: prosty, taktyczny, llm.", v);
                        std::process::exit(1);
                    }
                }
            }
            a if a.starts_with("--ai-model=") => ai_model = a.split_once('=').map(|(_, v)| v.to_string()),
            // ACP agent for the LLM commander; an empty value goes back to the Claude API.
            a if a.starts_with("--ai-acp=") => {
                let v = a.split_once('=').map(|(_, v)| v.trim().to_string()).unwrap_or_default();
                ai_acp = Some(if v.is_empty() { None } else { Some(v) });
            }
            a if a.starts_with("--ai-effort=") => {
                let v = a.split_once('=').map(|(_, v)| v).unwrap_or("");
                if !["low", "medium", "high"].contains(&v) {
                    eprintln!("--ai-effort przyjmuje low, medium albo high.");
                    std::process::exit(1);
                }
                ai_effort = Some(v.to_string());
            }
            // Without a name (`--okno` or `--okno=`) the preview opens the Main Menu.
            "--okno" | "--window" => window_arg = Some("menu".to_string()),
            a if a.starts_with("--okno=") || a.starts_with("--window=") => {
                let name = a.split_once('=').map(|(_, v)| v).unwrap_or("");
                window_arg = Some(if name.is_empty() { "menu" } else { name }.to_string());
            }
            a if a.starts_with("--kampania=") || a.starts_with("--campaign=") => {
                campaign_arg = a.split_once('=').map(|(_, v)| v.to_string());
            }
            a if a.starts_with("--bitwa=") || a.starts_with("--battle=") => {
                let v = a.split_once('=').map(|(_, v)| v).unwrap_or("");
                match v.parse::<usize>() {
                    Ok(n) if n >= 1 => battle_arg = Some(n - 1),
                    _ => {
                        eprintln!("--bitwa oczekuje numeru bitwy w kampanii (od 1), a nie „{}”.", v);
                        std::process::exit(1);
                    }
                }
            }
            a if a.starts_with("--zestaw=") || a.starts_with("--tiles=") => {
                let name = a.split_once('=').map(|(_, v)| v).unwrap_or("");
                match gfx::TileSet::from_id(name) {
                    Some(t) => tileset_arg = Some(t),
                    None => {
                        let all: Vec<&str> = gfx::TileSet::ALL.iter().map(|t| t.id()).collect();
                        eprintln!("Nieznany zestaw „{}”. Dostępne: {}", name, all.join(", "));
                        std::process::exit(1);
                    }
                }
            }
            "--help-ai" => {
                print!("{}", ui::llm_setup_plain(78));
                return Ok(());
            }
            "--help" | "-h" => {
                println!("BlitzTerm — turowa strategia operacyjna na mapie heksagonalnej\n");
                println!("Użycie: blitzterm [OPCJE]\n");
                println!("Opcje:");
                println!("  -d, --dev              Tryb deweloperski (wybór dowolnego scenariusza w menu)");
                println!("      --gfx, --pixel     Wymuś grafikę pikselową (auto-wykryty protokół)");
                println!("      --gfx=sixel        Wymuś protokół Sixel (np. Windows Terminal, WezTerm, Konsole, foot)");
                println!("      --gfx=kitty        Wymuś protokół Kitty (Kitty, Ghostty)");
                println!("      --gfx=iterm2       Wymuś protokół iTerm2 (iTerm2, WezTerm)");
                println!("      --gfx=halfblocks   Wymuś grafikę pikselową na półblokach UTF-8");
                println!("      --text, --ascii    Wymuś tryb tekstowy UTF-8");
                println!("      --zestaw=NAZWA     Zestaw żetonów i terenu w trybie graficznym: sztabowy, bajkowy, realistyczny");
                println!("                         (zapamiętywany; w grze przełącza go klawisz v)");
                println!("      --ai=RODZAJ        Przeciwnik: prosty, taktyczny (domyślny) albo llm (Claude wydaje rozkazy);");
                println!("                         zapamiętywany, w menu zmienia go klawisz a");
                println!("      --ai-model=ID      Model Claude dla przeciwnika llm (domyślnie {})", ai::llm::DEFAULT_MODEL);
                println!("      --ai-effort=POZIOM Namysł modelu: low, medium (domyślnie), high");
                println!("      --ai-acp=POLECENIE Dowódca LLM przez agenta ACP zamiast API Claude, np. claude-agent-acp,");
                println!("                         \"gemini --acp\", \"agy acp\" (zapamiętywane; --ai-acp= wraca do API)");
                println!("      --debug            Tryb debugowania; razem z --okno otwiera od razu wskazane okno");
                println!("      --okno[=NAZWA]     (z --debug lub -d) okno do podglądu z przykładowymi danymi (bez nazwy: menu);");
                println!("                         F12 przechodzi do następnego okna. --okno=lista wypisuje wszystkie okna");
                println!("      --kampania=ID      (z --okno) kampania podglądu, np. napoleonic (domyślnie pierwsza)");
                println!("      --bitwa=N          (z --okno) numer bitwy w kampanii, od 1 (domyślnie 2)");
                println!("      --help-ai          Jak podłączyć dowódcę LLM (Claude): logowanie, klucz, koszty, problemy");
                println!("  -h, --help             Wyświetla tę pomoc");
                return Ok(());
            }
            other => {
                eprintln!("Nieznany argument: {} (użyj --help)", other);
                std::process::exit(1);
            }
        }
    }

    // Window preview options are development tools: they only work together with --debug.
    // -d / --dev is the other developer switch, so it unlocks the preview as well.
    let debug_window = match (&window_arg, debug || dev_mode) {
        (None, _) => {
            if campaign_arg.is_some() || battle_arg.is_some() {
                eprintln!("--kampania i --bitwa działają tylko z --okno=NAZWA (razem z --debug lub -d).");
                std::process::exit(1);
            }
            None
        }
        (Some(_), false) => {
            eprintln!("--okno działa tylko razem z --debug lub -d/--dev (np. blitzterm -d --okno=sztab).");
            std::process::exit(1);
        }
        (Some(name), true) if name == "lista" || name == "list" => {
            println!("Okna do podglądu (blitzterm --debug --okno=NAZWA [--kampania=ID] [--bitwa=N]):\n");
            println!("{}", app::DebugWindow::catalogue());
            return Ok(());
        }
        (Some(name), true) => match app::DebugWindow::parse(name) {
            Some(w) => Some(w),
            None => {
                eprintln!("Nieznane okno „{}”. Dostępne:\n{}", name, app::DebugWindow::catalogue());
                std::process::exit(1);
            }
        },
    };

    let campaigns_dir = find_campaigns_dir();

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

    let res = run_splash(&mut terminal, campaigns_dir).and_then(|campaigns| {
        let mut app = App::new(campaigns, dev_mode, gfx.pixel_mode, gfx.font_size(), gfx.protocol_label);
        if let Some(t) = tileset_arg {
            app.set_tileset(t);
        }
        if let Some(k) = ai_arg {
            app.set_ai_kind(k);
        }
        if let Some(m) = ai_model {
            app.llm_cfg.model = m;
        }
        if let Some(e) = ai_effort {
            app.llm_cfg.effort = e;
        }
        if let Some(acp) = ai_acp {
            app.set_llm_transport(acp);
        }
        if let Some(window) = debug_window {
            let idx = match &campaign_arg {
                None => 0,
                Some(id) => app.campaigns.iter().position(|c| &c.meta.id == id).ok_or_else(|| {
                    let all: Vec<&str> = app.campaigns.iter().map(|c| c.meta.id.as_str()).collect();
                    anyhow::anyhow!("Nieznana kampania „{}”. Dostępne: {}", id, all.join(", "))
                })?,
            };
            let note = app.open_debug_window(window, idx, battle_arg).map_err(|e| anyhow::anyhow!(e))?;
            app.status_message = Some(note);
        }
        run_loop(&mut terminal, &mut app, &mut gfx)
    });

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    res
}

/// Shows the emblem splash while campaigns are read and their illustrations decoded on a worker thread.
fn run_splash(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    campaigns_dir: PathBuf,
) -> Result<Vec<data::LoadedCampaign>> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    let loaded = Arc::new(AtomicUsize::new(0));
    let total = Arc::new(AtomicUsize::new(0));
    let (l, t) = (Arc::clone(&loaded), Arc::clone(&total));
    let worker = std::thread::spawn(move || -> Result<Vec<data::LoadedCampaign>> {
        let campaigns = data::load_all_campaigns(&campaigns_dir)?;
        t.store(campaigns.len(), Ordering::Relaxed);
        for c in &campaigns {
            gfx::warm_illustration(&c.meta.id);
            l.fetch_add(1, Ordering::Relaxed);
        }
        Ok(campaigns)
    });

    // Keep the emblem up for at least a moment so a fast start doesn't just flicker.
    let shown_at = std::time::Instant::now();
    let min_show = Duration::from_millis(450);
    loop {
        let finished = worker.is_finished();
        let (done, all) = (loaded.load(Ordering::Relaxed), total.load(Ordering::Relaxed));
        terminal.draw(|f| ui::draw_splash(f, done, all))?;
        if finished && shown_at.elapsed() >= min_show {
            break;
        }
        // Swallow input during loading (keys pressed now must not leak into the Main Menu).
        if event::poll(Duration::from_millis(40))? {
            let _ = event::read()?;
        }
    }
    match worker.join() {
        Ok(res) => res,
        Err(_) => anyhow::bail!("Wątek wczytywania kampanii zakończył się błędem."),
    }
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
