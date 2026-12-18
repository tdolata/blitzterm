use super::*;
use super::menu::{bold, centered_fixed, fit, key_hints, keycaps, modal_block, pal, raise_sheet, st};

/// One row of a picker list: blue selection bar, icon, name, right-aligned cost (red if unaffordable).
fn pick_row(sel: bool, icon: char, name: &str, extra: Vec<Span<'static>>, cost: i32, prestige: i32, width: usize) -> Line<'static> {
    let extra_w: usize = extra.iter().map(|s| s.content.chars().count()).sum();
    let afford = prestige >= cost;
    // Fixed 6-column cost cell keeps every row's columns aligned regardless of the price's digits.
    let name_w = width.saturating_sub(4 + extra_w + 6);
    let mut spans = vec![
        Span::styled(if sel { "▌" } else { " " }, st(pal::BLUE)),
        Span::styled(format!(" {} ", icon), st(if sel { pal::BLUE } else { pal::FADED })),
        Span::styled(
            fit(name, name_w),
            if !afford { st(pal::FADED) } else if sel { bold(pal::PAPER) } else { st(pal::PAPER) },
        ),
    ];
    spans.extend(extra);
    spans.push(Span::styled(format!(" {:>5}", cost), if afford { st(pal::BRASS) } else { bold(pal::RED) }));
    Line::from(spans).style(Style::default().bg(if sel { pal::ROW_SEL } else { pal::TABLE }))
}

pub(super) fn draw_purchase_modal(frame: &mut Frame, app: &App) {
    let Some(g) = &app.game else { return };
    let units = g.purchasable_units(Side::Player);
    // Frame + padding (2) + header (3) + column titles (1) + rows + footer (2).
    let want_h = (units.len() as u16 + 8).max(12);
    let area = centered_fixed(96, want_h.min(frame.area().height.saturating_sub(2)), frame.area());
    frame.render_widget(Clear, area);
    let block = modal_block("Werbunek");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let theme = g.active_theme();
    let core_u = g.player_core_count();
    let joins = if core_u < MAX_CORE_UNITS { "armii rdzeniowej" } else { "sił pomocniczych (rdzeń pełny)" };
    let point = app
        .purchase_deploy_hex
        .and_then(|h| g.objectives.get(&h).map(|o| format!("{} ({}, {})", o.name, h.col, h.row)))
        .unwrap_or_else(|| "brak wolnego punktu".to_string());

    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(3), Constraint::Length(2)])
        .split(inner);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                Span::styled("Prestiż ", st(pal::FADED)),
                Span::styled(g.player_prestige.to_string(), bold(pal::BRASS)),
                Span::styled("     Rdzeń ", st(pal::FADED)),
                Span::styled(format!("{}/{}", core_u, MAX_CORE_UNITS), bold(pal::PAPER)),
                Span::styled(format!("     Nowy oddział dołączy do {}", joins), st(pal::FADED)),
            ]),
            Line::from(vec![
                Span::styled("Punkt mobilizacji ", st(pal::FADED)),
                Span::styled(point, st(pal::PAPER)),
            ]),
        ]),
        parts[0],
    );

    let w = parts[1].width as usize;
    let cols = |a: &str, b: &str, c: &str, d: &str, e: &str| format!(" {:>4} {:>4} {:>8} {:>4} {:>5}", a, b, c, d, e);
    let header_stats = cols("Ruch", "Zas.", "Atak M/T", "Obr.", "Wzrok");
    let stats_w = header_stats.chars().count();
    let mut lines = vec![Line::from(Span::styled(
        format!("    {}{} {:>5}", fit("Oddział", w.saturating_sub(4 + stats_w + 6)), header_stats, "Koszt"),
        st(pal::FADED),
    ))];
    let visible = (parts[1].height as usize).saturating_sub(1).max(1);
    let start = if app.purchase_index >= visible { app.purchase_index + 1 - visible } else { 0 };
    for (i, ut) in units.iter().enumerate().skip(start).take(visible) {
        let extra = vec![Span::styled(
            cols(
                &ut.movement.to_string(),
                &ut.range.to_string(),
                &format!("{}/{}", ut.soft_attack, ut.hard_attack),
                &ut.defense.to_string(),
                &ut.spotting.to_string(),
            ),
            st(pal::FADED),
        )];
        lines.push(pick_row(i == app.purchase_index, ut.class.icon_for(theme), &ut.name, extra, ut.cost, g.player_prestige, w));
    }
    frame.render_widget(Paragraph::new(lines), parts[1]);
    frame.render_widget(
        Paragraph::new(key_hints(&[("↑↓", "wybór"), ("Enter", "zwerbuj"), ("Esc", "zamknij")]))
            .block(Block::default().borders(Borders::TOP).border_style(st(pal::RULE))),
        parts[2],
    );
    raise_sheet(frame.buffer_mut(), area, pal::BLUE);
}

pub(super) fn draw_upgrade_modal(frame: &mut Frame, app: &App) {
    let (Some(g), Some(uid)) = (&app.game, app.upgrade_unit_id) else {
        return;
    };
    let Some(unit) = g.unit_by_id(uid) else {
        return;
    };
    let cur_ut = g.unit_type(&unit.type_id);
    let opts = g.upgrade_options(uid);
    let theme = g.active_theme();

    let area = centered_fixed(84, frame.area().height.saturating_sub(4).min(32), frame.area());
    frame.render_widget(Clear, area);
    let block = modal_block(&format!("Ulepszenie: {}", unit.name));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let list_h = (opts.len() as u16).clamp(1, 8);
    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(2), Constraint::Length(list_h), Constraint::Length(1), Constraint::Min(6), Constraint::Length(2)])
        .split(inner);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("Prestiż ", st(pal::FADED)),
            Span::styled(g.player_prestige.to_string(), bold(pal::BRASS)),
            Span::styled(format!("     Obecnie: {} {}", cur_ut.class.icon_for(theme), cur_ut.name), st(pal::FADED)),
        ])),
        parts[0],
    );
    let w = parts[1].width as usize;
    let visible = parts[1].height as usize;
    let start = if app.upgrade_index >= visible { app.upgrade_index + 1 - visible } else { 0 };
    let lines: Vec<Line> = opts
        .iter()
        .enumerate()
        .skip(start)
        .take(visible)
        .map(|(i, (tid, cost))| {
            let ut = g.unit_type(tid);
            pick_row(i == app.upgrade_index, ut.class.icon_for(theme), &ut.name, vec![], *cost, g.player_prestige, w)
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), parts[1]);

    let comp_lines = if let Some((tid, _)) = opts.get(app.upgrade_index) {
        build_upgrade_comparison_lines(cur_ut, g.unit_type(tid), theme)
    } else {
        vec![Line::from(Span::styled("Brak dostępnych ulepszeń.", st(pal::FADED)))]
    };
    frame.render_widget(
        Paragraph::new(comp_lines)
            .wrap(Wrap { trim: true })
            .block(Block::default().borders(Borders::TOP).border_style(st(pal::RULE))),
        parts[3],
    );
    frame.render_widget(
        Paragraph::new(key_hints(&[("↑↓", "porównaj"), ("Enter", "ulepsz"), ("Esc", "zamknij")]))
            .block(Block::default().borders(Borders::TOP).border_style(st(pal::RULE))),
        parts[4],
    );
    raise_sheet(frame.buffer_mut(), area, pal::BLUE);
}

pub(super) fn draw_help_modal(frame: &mut Frame, page: usize) {
    let area = centered_rect(82, 86, frame.area());
    frame.render_widget(Clear, area);

    let tabs = [
        "1:Sterow.",
        "2:Walka",
        "3:Dyst./Lotn.",
        "4:Teren",
        "5:Prestiż",
        "6:Kampania",
        "7:Taktyka",
    ];

    let mut tab_spans = Vec::new();
    for (i, label) in tabs.iter().enumerate() {
        if i == page {
            tab_spans.push(Span::styled(format!(" {} ", label), bold(pal::TABLE).bg(pal::BLUE)));
        } else {
            tab_spans.push(Span::styled(format!(" {} ", label), st(pal::FADED)));
        }
        tab_spans.push(Span::raw(" "));
    }

    let mut lines = vec![
        Line::from(tab_spans),
        Line::from(Span::styled("─".repeat(76), st(pal::RULE))),
    ];

    let sec = bold(pal::PAPER);
    let hi = bold(pal::BRASS);

    match page {
        0 => {
            lines.extend([
                Line::from(Span::styled("STEROWANIE (KLAWIATURA I MYSZ):", sec)),
                Line::from("  Mysz (LPM / PPM) — LPM wybierz / ruch / atak (i skok na minimapie); PPM odznacz"),
                Line::from("  Strzałki / hjkl  — przesuwanie kursora po mapie"),
                Line::from("  Enter / Spacja   — wybór jednostki / ruch (niebieskie pole) / atak (czerwone pole)"),
                Line::from("  n / Tab          — przejście do kolejnej jednostki z wolną akcją"),
                Line::from("  z / Backspace    — cofnij ostatni ruch (niemożliwe po zasadzce, ataku lub wykryciu wroga)"),
                Line::from("  r / e            — uzupełnienia regularne / elitarne (za prestiż)"),
                Line::from("  u                — ulepszenie jednostki lub zakup/ulepszenie transportu przy bazie"),
                Line::from("  s                — uzupełnienie amunicji i paliwa (darmowe, zużywa turę)"),
                Line::from("  m                — wsiądź/wysiądź z transportu organicznego (Sztab: zakup transportu)"),
                Line::from("  a                — przełącz warstwę mapy: Ziemia ↔ Powietrze (gdy jest lotnictwo)"),
                Line::from("  p                — werbunek nowej jednostki na wolnym punkcie mobilizacji"),
                Line::from("  t                — start bitwy (z Fazy Rozstawienia) lub zakończenie tury"),
                Line::from("  F5 / Shift+S     — zapisz grę (w bitwie i w Sztabie)   F9 / Shift+L — wczytaj"),
                Line::from("  f                — przełącz Mgłę Wojny   g — Grafika/Tekst   +/- / 0 — Zoom GFX"),
                Line::from("  v                — zestaw żetonów i terenu w trybie graficznym: Sztabowy → Bajkowy → Realistyczny (zapamiętywany)"),
                Line::from("                     Zestaw można też wybrać przy starcie: --zestaw=sztabowy, bajkowy lub realistyczny"),
                Line::from("  Esc              — odznacz   q / Ctrl+Q — powrót do menu (Ctrl+Q w menu = wyjście)"),
                Line::from(""),
                Line::from(Span::styled("IKONY NA MAPIE I W INSPEKTORZE:", sec)),
                Line::from("  Klasy:      ♟ Piechota  ♛ Elita  ⌖ Zwiad  ♞ Kawaleria  ✹ Artyleria  ♜ Fort"),
                Line::from("              ▣ Pancerne  ⚓ Flota  ✛ Plot.  ▲ Myśliwiec  ▼ Bombowiec  ▤ Transport"),
                Line::from("  Kropki ● ● (w grafice kwadraciki): lewa = ruch (jasna, mosiężna dla zwiadu) │ prawa = atak (czerwona)"),
                Line::from("  Gwiazda ★ : weteran (w grafice ★ z liczbą gwiazdek w prawym górnym rogu żetonu)"),
                Line::from("  Zestaw Sztabowy: kartonowy żeton — kod typu u góry, symbol klasy w ramce, siła w lewym dolnym rogu (mosiądz = rdzeń)."),
                Line::from("    Symbole: ✕ piechota (z belką = elita, z trójkątem = tyralierzy), ╱ kawaleria, owal = pancerne,"),
                Line::from("    kropka = artyleria, łuk nad kropką = plot., grzebień = saperzy, kotwica = flota, ∞ = lotnictwo"),
                Line::from("    (z belką = bombowiec), blanki = fortyfikacja; kółka pod ramką = oddział w transporcie."),
                Line::from("  Zestaw Bajkowy: okrągły żeton z postacią (obręcz niebieska = Ty, czerwona = wróg), siła w białym"),
                Line::from("    dymku, gwiazdki na obręczy, kropki po prawej: zielona = może iść, czerwona = może atakować."),
                Line::from("    Oddział, który już działał, jest szary z „Z”. Nieodkryty teren skrywają chmurki."),
                Line::from("    Kampanie mogą nadać oddziałom wygląd postaci i maszyn znanych ze swojego świata."),
                Line::from("  Zestaw Realistyczny: teren jak zdjęcie lotnicze z cieniowaniem rzeźby, oddział jako malowana"),
                Line::from("    figurka na okrągłej podstawce w mundurze swojej strony (brzeg podstawki niebieski = Ty,"),
                Line::from("    czerwony = wróg), siła na ciemnej tabliczce,"),
                Line::from("    gwiazdki nad nią, kulki z prawej: zielona = może iść, czerwona = może atakować; po akcji figurka szarzeje."),
                Line::from("  Statystyki: 🧱 Okopanie  🥾 Ruch  🎯 Zasięg  👀 Wzrok  ⛽ Paliwo  📦 Zaopatrz."),
                Line::from("              ⚔  Atak (M/T/L)  🛡  Obrona (O/B/L)  ⚡ Inicjatywa"),
                Line::from("  Nagłówek bitwy: tura, cele, gotowe oddziały, rdzeń, prestiż, pogoda (i warstwa przy lotnictwie)"),
            ]);
        }
        1 => {
            lines.extend([
                Line::from(Span::styled("ZASADY WALKI — ATAK, OBRONA I INICJATYWA:", sec)),
                Line::from(""),
                Line::from(vec![
                    Span::styled("⚔  Atak miękki / twardy / lotniczy (M/T/L): ", hi),
                    Span::raw("zależy od klasy celu w Inspektorze."),
                ]),
                Line::from("  • Miękki (M): przeciw oddziałom LEKKIM; Twardy (T): przeciw opancerzonym (CIĘŻKA)."),
                Line::from("  • Lotniczy (L): przeciw samolotom (aktywnie atakują: lotnictwo, Plot. ✛ i okręty)."),
                Line::from(""),
                Line::from(vec![
                    Span::styled("🛡  Obrona otwarta / bliska / lotnicza (O/B/L): ", hi),
                    Span::raw("zależy od TERENU i rodzaju ataku."),
                ]),
                Line::from("  • Otwarta (O): Równina, Wzgórze, Trakt, Most, Rzeka, Góry, Lotnisko."),
                Line::from("  • Bliska (B): Las, Miasteczko, Miasto, Fort, Bagno; Lotnicza (L): przed nalotem."),
                Line::from("  • Do obrony bazowej dodaje się: bonus terenu + okopanie (🧱) + gwiazdki (★)."),
                Line::from(""),
                Line::from(vec![
                    Span::styled("⚡ Inicjatywa (kolejność ognia): ", hi),
                    Span::raw("strona z WYŻSZĄ inicjatywą strzela PIERWSZA!"),
                ]),
                Line::from("  • Straty zadane w pierwszej salwie natychmiast osłabiają kontratak przeciwnika."),
                Line::from("  • Okopany obrońca (🧱 ≥ 1) otrzymuje premię +1 do inicjatywy."),
                Line::from(""),
                Line::from(vec![
                    Span::styled("★  Doświadczenie, Siła i Amunicja: ", hi),
                    Span::raw("każde 100 pkt = 1★ (maks. 5★)."),
                ]),
                Line::from("  • Każda gwiazdka daje +1 do ataku, obrony i inicjatywy. Siła (1–15) skaluje ogień."),
                Line::from("  • Atak i kontratak zużywają po 1 szt. amunicji; brak amunicji = brak kontrataku!"),
                Line::from("  • Odwrót i poddanie (↩ / 🏳): rozbity obrońca cofa się o 1 heks; okrążony bez drogi"),
                Line::from("    odwrotu PODDAJE SIĘ, dając atakującemu premię prestiżu!"),
                Line::from("  • Każda jednostka ma 1 RUCH i 1 ATAK w turze — w dowolnej kolejności (Ruch → Atak"),
                Line::from("    lub Atak → Ruch dla ostrzału/lotnictwa albo gdy wróg utrzyma pole)."),
                Line::from("  • Zajęcie pola po walce: po szturmie z bliska, gdy wróg się wycofa lub zginie, możesz"),
                Line::from("    opcjonalnie wejść na jego stare pole i TYLKO to (albo zrezygnować: [Esc] / inny oddział)."),
                Line::from("  • Przełamanie / Szarża (⚡ Overrun): pancerne (▣) i kawaleria (♞), gdy w szturmie"),
                Line::from("    całkowicie zniszczą wroga (przy sile ≥4), same zajmują pole i dostają 2. atak (1/turę)!"),
                Line::from("  • Twarda Obrona (🛡): okopany obrońca (🧱 ≥ 2) ma szansę zaskoczyć szturmującego"),
                Line::from("    pierwszym ogniem z umocnień (najwyższe ryzyko dla pancerza/jazdy w terenie bliskim)."),
                Line::from("  • Odznaczenia / Bohaterowie (🏅): weterani (od 1.5★, 3★, 4.5★; maks. 3) zdobywają"),
                Line::from("    w ciężkich walkach trwałe premie (+2 ⚔, +2 🛡, +2 ⚡, +1 🥾, +1 👀 lub +1 🎯)!"),
                Line::from("  • Aura dowodzenia/wsparcia (✦ AURA +X): specjalne oddziały dowódcze lub wsparcia"),
                Line::from("    (✦ na żetonie, w grafice mosiężny romb u góry żetonu) dają sąsiadom (odl. 1) +X do ataku i obrony."),
            ]);
        }
        2 => {
            lines.extend([
                Line::from(Span::styled("DYSTANS, WSPARCIE ARTYLERII, OKOPANIE I ZASADZKI:", sec)),
                Line::from(""),
                Line::from(vec![
                    Span::styled("🎯 Atak z dystansu (zasięg ≥ 2): ", hi),
                    Span::raw("ogień pośredni z bezpiecznej odległości."),
                ]),
                Line::from("  • Obrońca NIE odpowiada ogniem (brak kontrataku, chyba że sam ma taki zasięg)."),
                Line::from("  • Ostrzał artyleryjski niszczy umocnienia (-1 🧱 okopania) i PRZYGWOŻDŻA cel"),
                Line::from("    (osłabia siłę ognia trafionego oddziału do końca tej tury — idealne przed szturmem!)."),
                Line::from(""),
                Line::from(vec![
                    Span::styled("✹ / ⚓ Defensywne wsparcie i ostrzał z morza: ", hi),
                    Span::raw("ogień zaporowy z lądu i wody!"),
                ]),
                Line::from("  • Przy ataku Z BLISKA (zasięg 1) najsilniejsza sąsiednia jednostka dystansowa (zasięg ≥2:"),
                Line::from("    artyleria, okręt lub łucznicy/procarze) z amunicją > 0 strzela JAKO PIERWSZA!"),
                Line::from("  • Okręty wojenne (⚓) pływają po wodzie (koszt 1) i rzekach (koszt 2), ostrzeliwują"),
                Line::from("    brzeg z dystansu (niszcząc okopanie -1 🧱 i przygwożdżając cel), nie zajmują lądu."),
                Line::from(""),
                Line::from(vec![
                    Span::styled("✈  Lotnictwo, Paliwo (⛽), Lotniska (A) i Lotniskowce: ", hi),
                    Span::raw("druga warstwa mapy ([a])!"),
                ]),
                Line::from("  • Klawisz [a] przełącza warstwę Ziemia ↔ Powietrze (samolot może stać nad jednostką lądową)."),
                Line::from("  • Statystyki ⚔ M/T/L i 🛡 O/B/L: jednostki lądowe bronią się przed nalotem (L), ale tylko"),
                Line::from("    lotnictwo, Obrona Plot. (✛) i wybrane okręty mogą aktywnie atakować samoloty!"),
                Line::from("  • Paliwo (⛽): samoloty zużywają paliwo w locie (brak = rozbicie!). Samoloty naziemne"),
                Line::from("    tankują na Lotnisku (A), a pokładowe [POKŁAD.] także nad/obok Lotniskowca [LOTNISK.]!"),
                Line::from("  • Uzupełnienia siły samolotów [r]/[e] są możliwe wyłącznie w tych samych miejscach"),
                Line::from("    (nad własnym Lotniskiem, a dla pokładowych także przy Lotniskowcu)."),
                Line::from("  • Pojazdy lądowe i transporty z paliwem (⛽) stają w miejscu przy 0 (nie rozbijają się)"),
                Line::from("    — uzupełnisz ich paliwo i amunicję klawiszem [s] (zależnie od zaopatrzenia)."),
                Line::from(""),
                Line::from(vec![
                    Span::styled("▤ Transport organiczny ([m] Załaduj/Wyładuj): ", hi),
                    Span::raw("szybki przerzut piechoty i dział!"),
                ]),
                Line::from("  • Kliknięcie mosiężnego pola zasięgu automatycznie ładuje jednostkę do transportu."),
                Line::from("  • Załadowana jednostka NIE może atakować i w obronie używa słabszego pancerza transportu"),
                Line::from("    (wpadnięcie ciężarówką w zasadzkę grozi rozbiciem!) — wysiadaj klawiszem [m]!"),
                Line::from("  • Artyleria i Plot. holowane w transporcie NIE mogą strzelać po ruchu w transporcie,"),
                Line::from("    ani wsiąść do transportu po strzale (po strzale mogą tylko przetoczyć się pieszo)."),
                Line::from("  • Piechota może zaatakować i wsiąść do transportu, lub dojechać, wysiąść [m] i uderzyć."),
                Line::from(""),
                Line::from(vec![
                    Span::styled("🧱 Okopywanie i Saperzy (⛏): ", hi),
                    Span::raw("brak ruchu w turze daje +1 🧱 (do limitu terenu)."),
                ]),
                Line::from("  • Każdy udany atak zadający straty (lub ostrzał artylerii) zmniejsza okopanie o 1."),
                Line::from("  • Saperzy / Inżynierowie (⛏): ignorują okopanie i Twardą Obronę, niszczą -2 🧱 okopania,"),
                Line::from("    mają +3 ⚔ przeciw fortyfikacjom, ignorują karę rzeki i tworzą MOST PONTONOWY na rzece!"),
                Line::from(""),
                Line::from(vec![
                    Span::styled("⚠  Zasadzki (Mgła Wojny): ", hi),
                    Span::raw("wejście na pole z ukrytym wrogiem zatrzymuje ruch!"),
                ]),
                Line::from("  • Ukryty wróg wykonuje darmowy atak z zaskoczenia BEZ kontrataku z Twojej strony."),
                Line::from("  • Ruchu zakończonego zasadzką NIE MOŻNA cofnąć klawiszem [z]. Wysyłaj zwiad przodem!"),
                Line::from("  • Ruchu, który odkrył wcześniej niewidocznego wroga, również NIE MOŻNA cofnąć [z]."),
            ]);
        }
        3 => {
            lines.extend([
                Line::from(Span::styled("TEREN, KOSZTY RUCHU I OBRONA:", sec)),
                Line::from("  Teren             Obrona  Okop.  ♟ Piech.  ⌖ Lekkie  ♞ Mobil.  ✹ Art."),
                Line::from("  🌿 Równina/Trakt    +0      1        1         1         1        1"),
                Line::from("  🌉 Most             +0      1        1         1         1        1"),
                Line::from("  🌲 Las (bliska)     +2      3        2         1         3        3"),
                Line::from("  ⛰  Wzgórze (+1 👀)  +2      3        2         2         2        2"),
                Line::from("  🏘  Miasteczko       +3      4        1         1         1        1"),
                Line::from("  🏙  Miasto (bliska)  +4      5        1         1         1        1"),
                Line::from("  🏰 Fort / Umocn.    +5      6        1         1         1        1"),
                Line::from("  🌊 Rzeka            -2      1     2(STOP)   2(STOP)   2(STOP)    ×"),
                Line::from("  🪴 Bagno (bliska)   +1      2        3         2         4        4"),
                Line::from("  ✈  Lotnisko (A)     +0      1        1         1         1        1  (baza lotnicza)"),
                Line::from(""),
                Line::from(Span::styled("KLUCZOWE ZASADY MANEWRU I MGŁY WOJNY:", sec)),
                Line::from("  • Rzeka (🌊): zatrzymuje ruch większości oddziałów (kara -2 obrony w nurcie) i blokuje"),
                Line::from("    ciężki sprzęt/artylerię — walcz o kontrolę nad mostami (🌉)!"),
                Line::from("  • Strefa Kontroli (ZoC): wejście na pole sąsiadujące z wrogiem kończy ruch."),
                Line::from("  • Zwiad (⌖): może dzielić ruch na etapy przed i po ataku, aż wyczerpie punkty ruchu!"),
                Line::from("  • Pogoda (☀/☁/🌧/🟤/❄): deszcz, błoto i śnieg ograniczają wzrok, ruch poza drogami i atak."),
                Line::from("  • Zaopatrzenie (📦): 1 sąsiedni wróg ogranicza uzupełnienia do 50%; ≥2 wrogów = blokada (0%)."),
                Line::from("  • Mgła Wojny (🌫): lasy, miasta i góry zasłaniają linię wzroku (LOS). [f] przełącza FoW."),
                Line::from("    Teren niezbadany jest zakreskowany ukośnie, a teren poza zasięgiem wzroku przygaszony."),
            ]);
        }
        4 => {
            lines.extend([
                Line::from(Span::styled("💰 PRESTIŻ — SKĄD GO BRAĆ:", sec)),
                Line::from("  • Pula startowa kampanii + stały dochód na początku każdej tury."),
                Line::from("  • Zdobywanie celów strategicznych (⭐) i punktów kluczowych (⚑) na mapie."),
                Line::from("  • Zwycięstwo w bitwie: Wielkie Zwycięstwo +150, Zwykłe Zwycięstwo +80."),
                Line::from("  • Rozwiązanie oddziału w Sztabie Kampanii [x]: zwrot 30% kosztu jednostki."),
                Line::from(""),
                Line::from(Span::styled("NA CO WYDAWAĆ PRESTIŻ (W BITWIE I W SZTABIE HQ):", sec)),
                Line::from(vec![
                    Span::styled("  [r] Uzupełnienia regularne: ", hi),
                    Span::raw("przywraca siłę do 10/10 i amunicję; tańsze, ale"),
                ]),
                Line::from("      proporcjonalnie rozcieńcza zdobyte doświadczenie (gwiazdki)."),
                Line::from(vec![
                    Span::styled("  [e] Uzupełnienia elitarne: ", hi),
                    Span::raw("kosztuje 1,5× więcej, ale ZACHOWUJE 100% doświadczenia!"),
                ]),
                Line::from("      Idealne dla doświadczonych weteranów (2★–5★)."),
                Line::from(vec![
                    Span::styled("  [u] Ulepszenie / Przezbrojenie: ", hi),
                    Span::raw("zmienia oddział na silniejszy lub specjalistyczny"),
                ]),
                Line::from("      wariant w jego ścieżce rozwoju Z ZACHOWANIEM GWIAZDEK! Koszt: różnica + 40."),
                Line::from("      W Sztabie dostępne zawsze; w trakcie bitwy wymaga stania przy bazie (⛺)."),
                Line::from(vec![
                    Span::styled("  [o] Przepełnienie weteranów (Sztab HQ): ", hi),
                    Span::raw("zwiększa siłę powyżej 10 (do 10 + ★, max 15)!"),
                ]),
                Line::from("      Każdy pkt powyżej 10 (mosiężne paski siły) daje proporcjonalnie większą siłę ognia i zapas"),
                Line::from("      wytrzymałości w kolejnej bitwie. Dostępne tylko dla weteranów z min. 1★ w Sztabie."),
                Line::from(vec![
                    Span::styled("  [p] Werbunek nowej jednostki: ", hi),
                    Span::raw("kupuje nowy oddział na wolnym punkcie mobilizacji (⛺)."),
                ]),
                Line::from("      Uwaga: w trakcie bitwy [r], [e], [u], [s] wymagają, by oddział jeszcze nie działał."),
            ]);
        }
        5 => {
            lines.extend([
                Line::from(Span::styled("👑 ARMIA RDZENIOWA vs 🛡  JEDNOSTKI POMOCNICZE:", sec)),
                Line::from("  • 👑 RDZEŃ (mosiężny numer siły na heksie, limit 15 — licznik „Rdzeń X/15” w nagłówku bitwy):"),
                Line::from("    To Twoja stała armia. Ocalałe oddziały przechodzą do Sztabu Kampanii (HQ)"),
                Line::from("    i walczą w kolejnych bitwach ze wszystkimi gwiazdkami, ulepszeniami i przepełnieniem!"),
                Line::from("    Stracony oddział rdzeniowy znika na stałe — chroń swoich weteranów."),
                Line::from("  • 🛡  POMOCN. (jasny numer siły na heksie):"),
                Line::from("    Oddziały przydzielone tylko na bieżący scenariusz (wsparcie, posiłki turowe lub"),
                Line::from("    werbunek ponad limit 15). Po bitwie znikają — idealne do przełamywania frontu."),
                Line::from(""),
                Line::from(Span::styled("FAZA ROZSTAWIENIA, ROZGAŁĘZIENIA I ZAPIS GRY:", sec)),
                Line::from(vec![
                    Span::styled("  • 🎯 Faza rozstawienia: ", hi),
                    Span::raw("przed Turą 1 mapa podświetla niebieską strefę rozstawienia."),
                ]),
                Line::from("    Kliknij własną jednostkę, a potem inne pole strefy, aby ją przestawić lub zamienić"),
                Line::from("    miejscami z innym oddziałem. Naciśnij [t], aby rozpocząć właściwą bitwę!"),
                Line::from(vec![
                    Span::styled("  • 🔀 Rozgałęziona kampania: ", hi),
                    Span::raw("zdobycie celów (⭐) przed limitem daje Wielkie (+150 💰)"),
                ]),
                Line::from("    lub Zwykłe Zwycięstwo (+80 💰), które może kierować kampanię na różne kolejne bitwy."),
                Line::from("  • Posiłki turowe: nowe oddziały mogą wchodzić w trakcie bitwy (patrz 📜 Dziennik)."),
                Line::from("  • Rozwój technologii: w długich kampaniach nowoczesny sprzęt (np. czołgi, lotnictwo)"),
                Line::from("    odblokowuje się historycznie wraz z kolejnymi latami wojny."),
                Line::from("  • Misje specjalne (np. wielkie bitwy morskie): Twoja lądowa Armia Rdzeniowa odpoczywa"),
                Line::from("    bezpiecznie i wraca w pełnym składzie w kolejnej bitwie (z całym zdobytym prestiżem!)."),
                Line::from("  • Zapis/Odczyt: [F5]/[Shift+S] zapisuje bitwę lub Sztab; [F9]/[Shift+L] wczytuje."),
            ]);
        }
        _ => {
            lines.extend([
                Line::from(Span::styled("ZAAWANSOWANE MECHANIKI TAKTYCZNE:", sec)),
                Line::from(vec![
                    Span::styled("  ↩ / 🏳 Odwrót i poddanie się w kotle: ", hi),
                    Span::raw("dotyczy bezpośrednich szturmów (zasięg 1)."),
                ]),
                Line::from("    • Mocno rozbity mobilny obrońca cofa się o 1 pole (traci okopanie 🧱, dostaje +1"),
                Line::from("      przygwożdżenia i oddaje ważną pozycję!)."),
                Line::from("    • Jeśli wszystkie drogi odwrotu są zablokowane (zajęte lub w ZoC wroga), obrońca"),
                Line::from("      PODDAJE SIĘ natychmiast, dając atakującemu premię prestiżu (+25% kosztu, min. 25)!"),
                Line::from(vec![
                    Span::styled("  ⌖ / ♞ Ruch wieloetapowy zwiadu (Recon Move): ", hi),
                    Span::raw("jednostki [ZWIAD] (strzelcy ⌖ oraz lekka"),
                ]),
                Line::from("    kawaleria o wzroku 👀 ≥ 4; mosiężna kropka ruchu na żetonie) poruszają się odcinkami,"),
                Line::from("    stopniowo odsłaniając Mgłę Wojny (zatrzymuje je dopiero ZoC wroga lub rzeka)."),
                Line::from(vec![
                    Span::styled("  📦 Zaopatrzenie i okrążenie: ", hi),
                    Span::raw("zależy od liczby wrogich jednostek sąsiadujących z Tobą:"),
                ]),
                Line::from("    • 0 wrogów = 100% (pełne uzupełnienia)  │  1 wróg = 50% (połowa siły/amunicji)"),
                Line::from("    • ≥2 wrogów = 0% (OKRĄŻENIE — całkowita blokada uzupełnień [r]/[e] i amunicji [s]!)."),
                Line::from(""),
                Line::from(Span::styled("POGODA I JEJ WPŁYW NA BITWĘ (ZMIENIA SIĘ MIĘDZY TURAMI, PROGNOZA „potem …” W NAGŁÓWKU BITWY):", sec)),
                Line::from("  Pogoda         Wzrok (👀)   Atak (⚔)   Ruch poza drogami i miastami (🥾)"),
                Line::from("  ☀  Słonecznie     0            0       brak kar"),
                Line::from("  ☁  Pochmurno     -1            0       brak kar"),
                Line::from("  🌧  Deszcz       -1           -1       +1 koszt dla artylerii i pancernych"),
                Line::from("  🟤 Błoto          0           -1       +1 dla kawalerii/artylerii/pancernych i na bagnie"),
                Line::from("  ❄  Śnieg         -1           -1       +1 koszt ruchu dla wszystkich jednostek"),
            ]);
        }
    }

    lines.push(Line::from(""));
    let block = modal_block("Podręcznik dowódcy");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(2)])
        .split(inner);
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), parts[0]);
    let mut footer = vec![Span::styled(format!("Strona {} z 7    ", page + 1), st(pal::FADED))];
    footer.extend(key_hints(&[("←→ / 1–7", "zmień stronę"), ("Esc / ?", "zamknij")]).spans);
    frame.render_widget(
        Paragraph::new(Line::from(footer))
            .block(Block::default().borders(Borders::TOP).border_style(st(pal::RULE))),
        parts[1],
    );
    raise_sheet(frame.buffer_mut(), area, pal::BLUE);
}


pub(super) fn draw_confirm_modal(frame: &mut Frame, action_kind: ConfirmAction) {
    let (title, question, consequence, yes) = match action_kind {
        ConfirmAction::QuitApp => (
            "Wyjście z gry",
            "Zamknąć BlitzTerm?",
            "Niezapisane postępy przepadną (F5 zapisuje grę w bitwie i w Sztabie).",
            "Wyjdź z gry",
        ),
        ConfirmAction::LeaveScenario => (
            "Powrót do menu",
            "Wrócić do Menu Głównego?",
            "Niezapisane postępy przepadną (F5 zapisuje grę).",
            "Wróć do menu",
        ),
    };
    let area = centered_fixed(64, 12, frame.area());
    frame.render_widget(Clear, area);
    let block = modal_block(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(4)])
        .split(inner);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(question, bold(pal::PAPER))),
            Line::from(Span::styled(consequence, st(pal::FADED))),
        ])
        .wrap(Wrap { trim: true }),
        parts[0],
    );
    let mut buttons = vec![Line::from("")];
    buttons.extend(keycaps(&[("Enter", yes, pal::RED), ("Esc", "Zostań", pal::BLUE)]));
    frame.render_widget(
        Paragraph::new(buttons)
            .block(Block::default().borders(Borders::TOP).border_style(st(pal::RULE))),
        parts[1],
    );
    raise_sheet(frame.buffer_mut(), area, pal::RED);
}
