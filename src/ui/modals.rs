use super::*;

pub(super) fn draw_purchase_modal(frame: &mut Frame, app: &App) {
    let area = centered_rect(74, 70, frame.area());
    frame.render_widget(Clear, area);

    let Some(g) = &app.game else { return };
    let units = g.purchasable_units(Side::Player);
    let deploy_str = app
        .purchase_deploy_hex
        .map(|h| format!("({}, {})", h.col, h.row))
        .unwrap_or_else(|| "-".to_string());

    let items: Vec<ListItem> = units
        .iter()
        .enumerate()
        .map(|(i, ut)| {
            let selected = i == app.purchase_index;
            let can_afford = g.player_prestige >= ut.cost;
            let prefix = if selected { "◆ " } else { "  " };
            let style = if selected {
                Style::default()
                    .fg(if can_afford { Color::Yellow } else { Color::LightRed })
                    .add_modifier(Modifier::BOLD)
            } else if can_afford {
                Style::default().fg(Color::White)
            } else {
                Style::default().fg(Color::DarkGray)
            };
            ListItem::new(Line::from(Span::styled(
                format!(
                    "{}{} {:<23} {:>4}P │ Ruch:{} Zas:{} At:{}/{} Obr:{} Wzr:{}",
                    prefix,
                    ut.class.icon_for(g.active_theme()),
                    ut.name,
                    ut.cost,
                    ut.movement,
                    ut.range,
                    ut.soft_attack,
                    ut.hard_attack,
                    ut.defense,
                    ut.spotting
                ),
                style,
            )))
        })
        .collect();

    let core_u = g.player_core_count();
    let recruit_kind = if core_u < MAX_CORE_UNITS {
        "RDZEŃ"
    } else {
        "POMOCN."
    };
    let title = format!(
        " Werbunek — Prestiż: {} │ Rdzeń: {}/{} (nowy: {}) │ Punkt: {} ",
        g.player_prestige, core_u, MAX_CORE_UNITS, recruit_kind, deploy_str
    );
    let list = List::new(items).block(rounded_block(title, Color::Rgb(255, 215, 85)));
    frame.render_widget(list, area);
}

pub(super) fn draw_upgrade_modal(frame: &mut Frame, app: &App) {
    let area = centered_rect(76, 74, frame.area());
    frame.render_widget(Clear, area);

    let (Some(g), Some(uid)) = (&app.game, app.upgrade_unit_id) else {
        return;
    };
    let Some(unit) = g.unit_by_id(uid) else {
        return;
    };
    let cur_ut = g.unit_type(&unit.type_id);
    let opts = g.upgrade_options(uid);

    let list_h = (opts.len() as u16 + 2).clamp(5, 10);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(list_h), Constraint::Min(10)])
        .split(area);

    let items: Vec<ListItem> = opts
        .iter()
        .enumerate()
        .map(|(i, (tid, cost))| {
            let ut = g.unit_type(tid);
            let selected = i == app.upgrade_index;
            let afford = g.player_prestige >= *cost;
            let style = if selected {
                Style::default()
                    .fg(if afford { Color::Yellow } else { Color::LightRed })
                    .add_modifier(Modifier::BOLD)
            } else if afford {
                Style::default().fg(Color::White)
            } else {
                Style::default().fg(Color::DarkGray)
            };
            ListItem::new(Line::from(Span::styled(
                format!(
                    "{}▸ {} {:<26} {:>4}P",
                    if selected { "◆ " } else { "  " },
                    ut.class.icon_for(g.active_theme()),
                    ut.name,
                    cost
                ),
                style,
            )))
        })
        .collect();

    let title = format!(
        " Ulepszenie: {} — Prestiż: {} (↑/↓: Porównaj, Enter: Ulepsz, Esc: Zamknij) ",
        unit.name, g.player_prestige
    );
    frame.render_widget(
        List::new(items).block(rounded_block(title, Color::LightGreen)),
        chunks[0],
    );

    let comp_lines = if let Some((tid, _)) = opts.get(app.upgrade_index) {
        let target_ut = g.unit_type(tid);
        build_upgrade_comparison_lines(cur_ut, target_ut, g.active_theme())
    } else {
        vec![Line::from(Span::styled(
            "Brak dostępnych ulepszeń.",
            Style::default().fg(Color::DarkGray),
        ))]
    };
    frame.render_widget(
        Paragraph::new(comp_lines)
            .wrap(Wrap { trim: true })
            .block(rounded_block(" Porównanie parametrów ", Color::Cyan)),
        chunks[1],
    );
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
            tab_spans.push(Span::styled(
                format!(" {} ", label),
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Rgb(255, 215, 85))
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            tab_spans.push(Span::styled(
                format!(" {} ", label),
                Style::default().fg(Color::Gray),
            ));
        }
        tab_spans.push(Span::raw(" "));
    }

    let mut lines = vec![
        Line::from(tab_spans),
        Line::from(Span::styled(
            "────────────────────────────────────────────────────────────────────────────",
            Style::default().fg(Color::DarkGray),
        )),
    ];

    let sec = Style::default()
        .fg(Color::Cyan)
        .add_modifier(Modifier::BOLD);
    let hi = Style::default()
        .fg(Color::Rgb(255, 220, 95))
        .add_modifier(Modifier::BOLD);

    match page {
        0 => {
            lines.extend([
                Line::from(Span::styled("STEROWANIE (KLAWIATURA I MYSZ):", sec)),
                Line::from("  Mysz (LPM / PPM) — LPM wybierz / ruch / atak (i skok na minimapie); PPM odznacz"),
                Line::from("  Strzałki / hjkl  — przesuwanie kursora po mapie"),
                Line::from("  Enter / Spacja   — wybór jednostki / ruch (cyjan) / atak (czerwony)"),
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
                Line::from("  Esc              — odznacz   q / Ctrl+Q — powrót do menu (Ctrl+Q w menu = wyjście)"),
                Line::from(""),
                Line::from(Span::styled("IKONY NA MAPIE I W INSPEKTORZE:", sec)),
                Line::from("  Klasy:      ♟ Piechota  ♛ Elita  ⌖ Zwiad  ♞ Kawaleria  ✹ Artyleria  ♜ Fort"),
                Line::from("              ▣ Pancerne  ⚓ Flota  ✛ Plot.  ▲ Myśliwiec  ▼ Bombowiec  ▤ Transport"),
                Line::from("  Diody ● ● : lewa = Ruch (zielona / purpurowa zwiad) │ prawa = Atak (czerwona)"),
                Line::from("  Gwiazda ★ : 1★ brąz  │  2★ srebro  │  3★ złoto  │  4★ cyjan  │  5★ purpura"),
                Line::from("  Statystyki: 🧱 Okopanie  🥾 Ruch  🎯 Zasięg  👀 Wzrok  ⛽ Paliwo  📦 Zaopatrz."),
                Line::from("              ⚔  Atak (M/T/L)  🛡  Obrona (O/B/L)  ⚡ Inicjatywa"),
                Line::from("  HUD i mapa: ⏳ Tura  ⭐ Cel  🟢 Akcje  👑 Rdzeń  💰 Prestiż  ☀/🌧 Pogoda"),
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
                Line::from("    (cyjanowa ramka / ✦ na żetonie) dają sąsiadom (odl. 1) +X do ataku i obrony."),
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
                Line::from("  • Kliknięcie złotego pola zasięgu automatycznie ładuje jednostkę do transportu."),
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
                Line::from("      Każdy pkt powyżej 10 (kolor cyjan) daje proporcjonalnie większą siłę ognia i zapas"),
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
                Line::from("  • 👑 RDZEŃ (złoty numer siły na heksie, limit 15 — licznik 👑 X/15 na HUD):"),
                Line::from("    To Twoja stała armia. Ocalałe oddziały przechodzą do Sztabu Kampanii (HQ)"),
                Line::from("    i walczą w kolejnych bitwach ze wszystkimi gwiazdkami, ulepszeniami i przepełnieniem!"),
                Line::from("    Stracony oddział rdzeniowy znika na stałe — chroń swoich weteranów."),
                Line::from("  • 🛡  POMOCN. (srebrno-szary numer siły na heksie):"),
                Line::from("    Oddziały przydzielone tylko na bieżący scenariusz (wsparcie, posiłki turowe lub"),
                Line::from("    werbunek ponad limit 15). Po bitwie znikają — idealne do przełamywania frontu."),
                Line::from(""),
                Line::from(Span::styled("FAZA ROZSTAWIENIA, ROZGAŁĘZIENIA I ZAPIS GRY:", sec)),
                Line::from(vec![
                    Span::styled("  • 🎯 Faza rozstawienia: ", hi),
                    Span::raw("przed Turą 1 mapa podświetla fioletową strefę rozstawienia."),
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
                Line::from("    kawaleria o wzroku 👀 ≥ 4; purpurowa kropka ● na mapie) poruszają się odcinkami,"),
                Line::from("    stopniowo odsłaniając Mgłę Wojny (zatrzymuje je dopiero ZoC wroga lub rzeka)."),
                Line::from(vec![
                    Span::styled("  📦 Zaopatrzenie i okrążenie: ", hi),
                    Span::raw("zależy od liczby wrogich jednostek sąsiadujących z Tobą:"),
                ]),
                Line::from("    • 0 wrogów = 100% (pełne uzupełnienia)  │  1 wróg = 50% (połowa siły/amunicji)"),
                Line::from("    • ≥2 wrogów = 0% (OKRĄŻENIE — całkowita blokada uzupełnień [r]/[e] i amunicji [s]!)."),
                Line::from(""),
                Line::from(Span::styled("POGODA I JEJ WPŁYW NA BITWĘ (ZMIENIA SIĘ MIĘDZY TURAMI, PROGNOZA '→' NA HUD):", sec)),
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
    lines.push(Line::from(Span::styled(
        format!(
            " Strona {}/7  │  [←/→ / 1–7 / LPM] Zmień stronę  │  [Esc / ? / PPM] Zamknij ",
            page + 1
        ),
        Style::default()
            .fg(Color::Black)
            .bg(Color::Gray)
            .add_modifier(Modifier::BOLD),
    )));

    let p = Paragraph::new(lines)
        .wrap(Wrap { trim: true })
        .block(rounded_block(" 📖 Podręcznik Dowódcy — Pomoc ", Color::Cyan));
    frame.render_widget(p, area);
}


pub(super) fn draw_confirm_modal(frame: &mut Frame, action: ConfirmAction) {
    let area = centered_rect(54, 28, frame.area());
    frame.render_widget(Clear, area);

    let (title, question, hint) = match action {
        ConfirmAction::QuitApp => (
            " ⚠  Wyjście z programu ",
            "Czy na pewno chcesz zamknąć BlitzTerm?",
            "Niezapisany postęp zostanie utracony (F5 zapisuje grę).",
        ),
        ConfirmAction::LeaveScenario => (
            " ⚠  Opuszczenie scenariusza ",
            "Czy na pewno chcesz wrócić do Menu Głównego?",
            "Niezapisany postęp bitwy zostanie utracony (F5 zapisuje grę).",
        ),
    };

    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            question,
            Style::default()
                .fg(Color::Rgb(255, 220, 95))
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(hint, Style::default().fg(Color::Gray))),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                " [t / Enter] Tak ",
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::LightRed)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("     "),
            Span::styled(
                " [n / Esc] Nie, zostań ",
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::LightGreen)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
    ];

    let p = Paragraph::new(lines)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true })
        .block(rounded_block(title, Color::LightRed));
    frame.render_widget(p, area);
}

