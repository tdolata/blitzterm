# BlitzTerm — Pamięć Projektu (`MEMORY.md`)

> Ten plik stanowi lokalną pamięć projektu. Wszelkie nowe decyzje projektowe, ustalenia, pomysły i postępy należy dopisywać tutaj.

---

## 1. Wizja projektu
- **Nazwa:** `BlitzTerm` (komenda/binarka: `blitzterm`)
- **Gatunek:** Turowa strategia operacyjna w trybie tekstowym w terminalu, wzorowana na klasycznym *Panzer General*.
- **Założenie wieloepokowe:** Gra składa się z wielu niezależnych, historycznie spójnych kampanii (osobne katalogi w `campaigns/<id>/`, każda z własnymi historycznymi jednostkami i sekwencją rzeczywistych bitew).
- **TWARDA ZASADA HISTORYCZNOŚCI SCENARIUSZY, TOPOGRAFII I POGODY:** Każdy scenariusz — w tym ukształtowanie terenu (realistyczny przebieg meandrujących rzek, linii brzegowych, wzgórz, lasów, bagien i sieci dróg zgodny z rzeczywistym przekazem historycznym — **bezwzględny zakaz prostokątnych kratownic dróg**), rozmiar i proporcje mapy, **pogoda startowa i dynamiczne zdarzenia pogodowe (`[[weather_events]]`) zgodne z rzeczywistym przebiegiem pogody w bitwie**, historyczny skład wojsk (OOB), ich wyjściowe rozstawienie oraz harmonogram posiłków/uzupełnień — musi być zawsze możliwie najwierniej zgodny z przekazami historycznymi.

---

## 2. Stack technologiczny i zasady budowania
- **Język:** Rust (edition 2021)
- **Biblioteki:** `ratatui` 0.29, `crossterm` 0.28 (z `EnableMouseCapture`), `ratatui-image` 8.1 (Sixel/Kitty/iTerm2/Halfblocks), `image` 0.25, `serde` 1.0, `toml` 0.8, `anyhow` 1.0
- **Kompilacja i testy:** `cargo test -j8 && cargo build -j8` (zawsze limit równoległości `-j8`).
- **Argumenty CLI:** `--dev` / `-d` (tryb deweloperski: wybór dowolnego scenariusza w menu), `--gfx` / `--pixel` / `--gfx=sixel|kitty|iterm2|halfblocks` (wymuszenie grafiki pikselowej), `--text` / `--ascii` (wymuszenie trybu tekstowego UTF-8), `--help` / `-h`. Klawisz `g` w bitwie przełącza tryb Grafika ↔ Tekst w locie.

---

## 3. Struktura projektu
- [Cargo.toml](Cargo.toml) — zależności i konfiguracja pakietu.
- [src/main.rs](src/main.rs) — inicjalizacja terminala (`EnterAlternateScreen`, `EnableMouseCapture`), pętla zdarzeń klawiatury i myszy.
- [src/hex.rs](src/hex.rs) — siatka heksagonalna *odd-q* (odległości, sąsiedzi, `line_to` dla LOS, pathfinding Dijkstry z ZoC i zatrzymywaniem ruchu na przeszkodach).
- [src/data.rs](src/data.rs) — ładowanie kampanii z TOML (`CampaignMeta`, `UnitType`, `UnitClass` z ikonami UTF-8, `TerrainType`, `ScenarioDef`).
- [src/game/](src/game/) — moduł silnika gry: `mod.rs` (struktury, inicjalizacja, warstwy Ziemia/Powietrze, FoW/LOS, zapis), `movement.rs` (pathfinding z transportem, ruch, cofanie, wsiadanie/wysiadanie `[m]`), `combat.rs` (walka M/T/L i O/B/L, wsparcie artylerii/plot., aura, odwrót/poddanie), `logistics.rs` (zaopatrzenie, paliwo, uzupełnienia, werbunek, ulepszenia, tury/pogoda/posiłki), `tests.rs` (testy i playtesty).
- [src/ai.rs](src/ai.rs) — taktyczne AI przeciwnika (werbunek, uzupełnienia, paliwo, transport, ocena ataków, marsz na cele).
- [src/save.rs](src/save.rs) — zapis/odczyt gry w formacie TOML (`saves/blitzterm_save.toml`), podsumowanie zapisu w Menu Głównym.
- [src/app/](src/app/) — maszyna stanów UI: `mod.rs` (`App`, animacja AI `tick`, zapis/odczyt), `hq.rs` (Sztab Kampanii), `input.rs` (klawiatura i mysz).
- [src/ui/](src/ui/) — renderowanie Ratatui: `mod.rs` (dispatcher i palety), `menu.rs` (Menu, HQ, Odprawa, Koniec bitwy), `map.rs` (mapa tekstowa 10×5 i minimapa), `inspector.rs` (HUD i Inspektor), `modals.rs` (Werbunek, Ulepszenia, Pomoc `?`).
- [src/gfx/](src/gfx/) — proceduralny renderer pikselowy (`GfxRenderer`, Sixel/Kitty/iTerm2/Halfblocks): `mod.rs` (cache, mapa pikselowa, baner/karty), `terrain.rs` (heksy, rzeki/drogi, lotniska, pustynia, kosmos), `sprites.rs` (64 sprajty `28×16`, żetony i czcionki bitmapowe).
- `campaigns/` — katalog kampanii (dane rozgrywki).
- `saves/blitzterm_save.toml` — lokalny plik zapisu stanu gry (tworzony podczas gry).

---

## 4. Ustalenia projektowe i mechanika
1. **Kampanie sekwencyjne i Armia Rdzeniowa:**
   - Scenariusze kampanii rozgrywane są po kolei.
   - Ocalałe oddziały gracza zachowują doświadczenie i przechodzą do **Sztabu Kampanii (`CampaignHQ`)** między bitwami.
   - Podział na jednostki **Rdzeniowe (`is_core = true`, `[RDZEŃ]`)** i **Pomocnicze (`is_core = false`, `[POMOCN.]`)** jak w *Panzer General*: tylko ocalałe oddziały rdzeniowe przechodzą do Sztabu Kampanii; pomocnicze (np. lokalne korpusy osłonowe, korpus saski, posiłki turowe) walczą tylko w bieżącej bitwie. Na heksie rdzeniowe mają **złoty kolor siły**, a pomocnicze **srebrno-szary** (oraz etykietę `[RDZEŃ]` / `[POMOCN.]` w Inspektorze).
   - W Sztabie (limit 15 jednostek rdzeniowych) można uzupełniać straty (`r`/`e`), ulepszać oddziały zgodnie z `upgrades_to` (`u`), kupować nowe (`p`) lub rozwiązywać stare (`x`, zwrot 30%).
   - Obsługa historycznych posiłków turowych (`[[reinforcements]]` w plikach scenariuszy TOML) — pojawiają się w określonej turze z historycznym meldunkiem w dzienniku (np. Davout w turze 3 pod Austerlitz, Ney/Rüchel pod Jeną, Victor pod Frydlandem, Klenau pod Wagram, rajd Płatowa pod Borodino, Prusacy Bülowa/Zietena pod Waterloo w turach 6 i 8).
   - W trakcie bitwy można też ulepszyć jednostkę (`u`), jeśli stoi przy własnym punkcie mobilizacji (`✚`).
2. **Zasady terenu i walki:**
   - **Rzeka (`≈≈`):** zatrzymuje ruch piechoty/kawalerii (kara `-2` do obrony w nurcie), nieprzejezdna dla artylerii i jednostek pancernych; **Most (`╞══╡`)** kosztuje 1 pkt ruchu.
   - **Jeden atak na turę, Atak → Ruch i Zajęcie pola po walce (*Panzer General*):** każda jednostka ma 1 ruch i 1 atak w dowolnej kolejności (*Ruch → Atak* lub *Atak → Ruch*, z podświetleniem zasięgu ruchu po ataku i zachowaniem `has_attacked = true` przy cofaniu ruchu `z`). Po szturmie z bliska, gdy obrońca się wycofa lub zginie, atakujący otrzymuje opcjonalne 1-heksowe wejście na zwolnione pole (`pending_advance`) nawet po wcześniejszym ruchu. Zwiad dzieli ruch na etapy przed i po ataku. Działa holowane (`Artillery`/`AntiAir`) nie mogą strzelać po ruchu w transporcie ani wsiadać do transportu po strzale (mogą się po strzale jedynie przetoczyć pieszo o bazowy ruch).
   - **Cofnięcie ostatniego ruchu (`z` / `Backspace`):** cofa ostatni ruch gracza (wraz z okopaniem, flagą i prestiżem); zablokowane po zasadzce, po ataku lub po zakończeniu tury.
   - **Defensywne wsparcie dystansowe (jak w *Panzer General*):** przy ataku bezpośrednim (zasięg 1) najsilniejsza przyjazna jednostka dystansowa (`range >= 2`, amunicja > 0 — artyleria, okręt wojenny lub piechota dystansowa taka jak łucznicy/procarze; maks. 1 oddział) sąsiadująca z obrońcą otwiera ogień zaporowy przed głównym starciem, zużywając 1 amunicję i osłabiając atakującego; widoczne w Prognozie Walki (`✹ Wsparcie ogniowe obrońcy!`). Redukcja okopania `-1 🧱` przy ostrzale pozostaje zarezerwowana wyłącznie dla artylerii i okrętów.
3. **Zapis i odczyt:**
   - Działa zarówno w trakcie trwającej bitwy, jak i w Sztabie Kampanii (`F5` / `Shift+S` zapis, `F9` / `Shift+L` odczyt).
   - Wyraźny, klikalny panel odczytu gry zawsze widoczny na ekranie startowym (`[w / F9]`).
   - Autozapis przy wejściu do Sztabu Kampanii po wygranej bitwie.
4. **Grafika UTF-8 i UX:**
   - Wyłącznie jednokolumnowe znaki UTF-8 na siatce heksów, aby zachować idealne wyrównanie kolumn:
     - Ramki heksów: `╱`, `╲`, `─`, `━` (grube dla kursora/zaznaczenia/celu ataku).
     - Ikony klas jednostek: `♟` Piechota, `♛` Elita/Gwardia, `⌖` Tyralierzy/Strzelcy, `♞` Kawaleria, `✹` Artyleria, `♜` Fortyfikacja, `▣` Pancerne.
     - **TWARDA ZASADA FORMATOWANIA:** ZAWSZE wstawiać spację bezpośrednio po KAŻDYM symbolu/ikonie UTF-8 (`♟`, `♛`, `⌖`, `♞`, `✹`, `♜`, `▣`, `✚`, `★`, `⚑`, `⚔`, `⛨`, `╬`, `»`, `◉`, `▲`, `⬡`, `◈`, `●` itd. — np. `✚ Mobiliz.`, `★ Cel`, `♟ 2`, `♞ KIR`, nigdy `✚Mobiliz.` ani `♟2`), ponieważ te znaki UTF-8 renderują się szerzej w terminalu i bez spacji nachodzą na kolejny znak!
     - Ikony statystyk i UI poza siatką heksów (opisane w Pomocy `?`): `🧱` Okopanie, `🥾` Ruch, `🎯` Zasięg, `👀` Wzrok, `⚔` Atak (M/T), `🛡` Obrona (O/B), `⚡` Inicjatywa + etykieta `[CIĘŻKA]` / `[LEKKA]` (`is_hard_target`); HUD: `🚩`, `⏳`, `⭐`, `🟢`/`⚫`, `👑`, `💰`, `🌫`/`☀`; panele: `🗺 Teren` (z emoji terenu), `🎖 Jednostka`, `⚔ Prognoza Walki`, `📜 Dziennik`, `💾 Odczyt`, `🏛 Sztab`, `🏆`/`💀`. Sama siatka heksów zachowuje jednokolumnowe znaki `♟ ♛ ⌖ ♞ ✹ ♜ ▣`.
   - Estetyczne zaznaczenie kursora: delikatne rozjaśnienie koloru terenu + czysta, gruba złota ramka (bez nachodzących znaków na tekst jednostki).
   - **Tryb grafiki pikselowej (`src/gfx.rs`):** automatyczne wykrywanie protokołu terminala lub wymuszenie przez `--gfx` / `--gfx=sixel|kitty|iterm2|halfblocks` / `--text`, przełączanie w locie klawiszem `g`. Obsługuje 5 poziomów powiększenia (`+`/`=` przybliż, `-` oddal, `0` reset do domyślnych 130%; zakres 85%–200%) z przeliczeniem kliknięć myszy. Jednostki korzystają z 16 ręcznie projektowanych, rozróżnialnych sprajtów podtypów pixel-art 20×12 (`SpriteKind` w `src/data.rs`) z 1px obrysem i cieniowaniem: ochotnicy vs piechota liniowa, korona gwardii, celownik strzelców, lekka jazda vs lansjerzy z proporcem vs opancerzeni kirasjerzy, artyleria polowa mosiężna vs ciężkie gwintowane działa dalekosiężne vs artyleria konna ze skrzydłami szybkości, drewniana kanonierka vs pancernik kazamatowy vs wieżowy monitor, reduta vs bateria nadbrzeżna z działem oraz czołg. Hybrydowe Menu Główne ładuje w trybie GFX dedykowane ilustracje pixel-art (`assets/title_banner.jpg` oraz `campaigns/<id>/preview.jpg`, wbudowane też jako fallback w binarkę; w trybie tekstowym fallback ASCII). Pętla `run_loop` przerysowuje terminal wyłącznie na żądanie (`needs_redraw` + łączenie kolejki zdarzeń myszy), a w trybie graficznym kursor mapy (`app.gfx_cursor`) aktualizuje się tylko po kliknięciu/klawiaturze — zwykłe najechanie myszką odświeża wyłącznie tekstowy Inspektor po lewej stronie bez ponownego kodowania Sixel, co eliminuje opóźnienia w Windows Terminal.
   - Pełna obsługa myszy (LPM akcja, PPM odznacz, najechanie = podgląd terenu i prognozy walki, kółko = przewijanie mapy i list).
   - Bezpieczne wychodzenie: `Esc` nigdy nie zamyka programu ani scenariusza (służy tylko do odznaczania / zamykania okien modalnych); `Ctrl+Q` z Menu Głównego pyta o wyjście z programu, natomiast `Ctrl+Q` lub `q` z ekranu bitwy/Sztabu/odprawy pyta o powrót do Menu Głównego.
   - Układ ekranu bitwy: panel boczny (Inspektor: interaktywna **🧭 Minimapa** z półblokami `▀`, skalowaniem dla dowolnie dużych map, ramką kamery i kliknięciem/przeciągnięciem myszy; Teren z kosztami ruchu per klasa jednostki `♟ ⌖ ♞ ✹`, Jednostka, Prognoza Walki, Dziennik) po **lewej stronie**, Mapa Operacyjna po **prawej stronie**.
   - Wskaźniki akcji jednostek gracza: ikona ze spacją przed skrótem (`♟ LIN`), kolorowa kropka `●` (zielona = ruch, purpurowa = zwiad, czerwona = możliwy atak po ruchu, brak kropki = brak wolnych akcji), kolorowa gwiazdka doświadczenia `★` na heksie (1★ brąz, 2★ srebro, 3★ złoto, 4★ cyjan, 5★ purpura), licznik `● Akcje: X/Y` oraz `♛ Rdzeń: X/15` na górnym HUD (i w oknie Werbunku `p`), a także rotacja klawisza `n`/`Tab` wyłącznie po jednostkach z wolną akcją (`unit_can_act`).
   - Animowana tura przeciwnika (`AiTurnRunner` w `src/ai.rs` + `App::tick()`): widoczne ruchy (1440 ms) i ataki (2320 ms) wroga są odtwarzane krok po kroku ze śledzeniem kamery, podświetleniem śladu ruchu / błyskiem starcia i banerem na HUD; ukryte akcje w FoW są pomijane bez opóźnień; `Spacja`/`Enter`/`Klik` pomija animację.
   - Wielostronicowy Podręcznik Dowódcy (`?` — 7 zakładek: Sterowanie, Walka, Dystans/Zasadzki/Wsparcie, Teren/FoW, Prestiż/Overstrength, Kampania/Rozstawienie/Rozgałęzienia, Taktyka/Pogoda; nawigacja `←/→`, `1–7`, LPM/kółko). **Zasada:** treści pomocy i całego silnika są w 100% uniwersalne (ponadepokowe — bez odwołań do konkretnych historycznych jednostek czy bitew).

---

## 5. Stan kampanii historycznych (Roadmap)
- [x] **Wojny Napoleońskie (1805–1815)** (`campaigns/napoleonic/`) — **8 historycznie odwzorowanych bitew** (rozgałęziona kampania 6–8 bitew + historyczna pogoda startowa + posiłki turowe):
  1. Bitwa pod Austerlitz (1805) — **22×17**, pogoda: `overcast` (poranna mgła nad Wzgórzami Prackimi, posiłki Davouta w t. 3)
  2. Bitwa pod Jeną (1806) — **24×14**, pogoda: `overcast` (posiłki Neya t. 3, Rüchela t. 5; **rozgałęzienie:** Wielkie Zwycięstwo → Frydland, Zwykłe → Iława Pruska!)
  2b. Bitwa pod Iławą Pruską (1807) — **22×14**, pogoda: `snow` (zimowa zamieć, szarża Murata, posiłki Davouta t. 3 i L'Estocqa t. 5 → Frydland)
  3. Bitwa pod Frydlandem (1807) — **20×12**, pogoda: `clear` (zakole Łyny, posiłki Victora w t. 4)
  4. Bitwa pod Wagram (1809) — **28×15**, pogoda: `clear` (równina Marchfeld, posiłki Klenaua w t. 4)
  5. Bitwa pod Borodino (1812) — **23×15**, pogoda: `clear` (rajd Płatowa w t. 5; **rozgałęzienie:** Wielkie Zwycięstwo → Waterloo, Zwykłe → Lipsk!)
  5b. Bitwa Narodów pod Lipskiem (1813) — **25×14**, pogoda: `rain` (jesienne deszcze, Lipsk/Probstheida/Wachau/Möckern, posiłki Poniatowskiego t. 4 i Bernadotte'a t. 5 → Waterloo)
  6. Bitwa pod Waterloo (1815) — **21×13**, pogoda: `mud` (rozmokłe pola po nocnej ulewie, Prusacy Bülowa/Zietena w t. 6 i 8)
- [x] **Wojna Secesyjna (1861–1865)** (`campaigns/civil_war/`) — **11 historycznie odwzorowanych bitew** (rozgałęziona kampania 7–11 bitew z 3 rozgałęzieniami, 24 historyczne typy jednostek USA/CSA z drzewkiem ulepszeń, operacje rzeczne/morskie `⚓`, historyczna pogoda `[[weather_events]]` oraz ilustracja `preview.jpg`):
  1. I Bitwa nad Bull Run (1861) — **22×14**
  2. Forty Henry i Donelson (1862) — **22×15**, `snow` → `mud`, pancerniki rzeczne Foote'a (`⚓`); **rozgałęzienie:** Wielkie → Shiloh, Zwykłe → Hampton Roads
  2b. Hampton Roads i Półwysep (1862) — **24×14**, `overcast` → `rain`, pojedynek *USS Monitor* vs *CSS Virginia* (`⚓`) + desant gen. Woola
  3. Bitwa pod Shiloh (1862) — **22×15**, `clear` → `rain` → `mud` → `clear`, kanonierki na Tennessee (`⚓`), posiłki Buella
  4. Bitwa nad Antietam (1862) — **22×16**, `overcast` → `clear`, posiłki A.P. Hilla; **rozgałęzienie:** Wielkie → Vicksburg, Zwykłe → Fredericksburg
  4b. Bitwa pod Fredericksburgiem (1862) — **22×14**, `overcast` → `clear`, Rappahannock i Marye's Heights
  5. Oblężenie Vicksburga (1863) — **24×15**, zakole Missisipi + eskadra pancerników Portera (`⚓`) vs *CSS Arkansas*
  6. Bitwa pod Gettysburgiem (1863) — **24×16**, Cemetery Ridge, Little Round Top, szarża Picketta; **rozgałęzienie:** Wielkie → Atlanta, Zwykłe → Chickamauga
  6b. Chickamauga i Chattanooga (1863) — **23×15**, `overcast` → `clear`, Snodgrass Hill, Lookout Mountain, Missionary Ridge
  7. Bitwa o Atlantę (1864) — **23×14**, `clear` → `rain` → `clear`, Peachtree Creek, Bald Hill, korpus Hardeego
  8. Petersburg i Five Forks (1865) — **25×15**, `mud` → `clear`, okopy Petersburga, monitory na rzece James (`⚓`), kawaleria Sheridana
- [x] **Wojna o Pierścień — Śródziemie (3018–3019 TE)** (`campaigns/middle_earth/`) — **8 epickich bitew fantasy** (2 rozgałęzienia, 21 jednostek Wolnych Ludów i Zastępów Ciemności, 4 nowe sprajty `28×16`: `HeavyMonster` Troll, `DwarfAxe` Krasnoludzki Topór, `ArcaneStaff` Mag Światła/Istari, `DarkWraith` Upiór Pierścienia/Nazgûl, uniwersalna mechanika **Aury Wsparcia `aura_bonus` (`✦ +2`)**, operacje rzeczne/morskie `⚓`, ilustracja `preview.jpg`):
  1. Bród na Isenie (20×13, `overcast`)
  2. Bitwa o Helmowy Jar (22×14, `rain` → `clear` świt z Gandalfem i Éomerem w t. 5; **rozgałęzienie:** Wielkie → Szturm na Isengard, Zwykłe → Osgiliath)
  3. Szturm na Isengard (22×14, opcjonalna, krąg Isengardu i wieża Orthank + odsiecz z Fangornu)
  4. Obrona Osgiliath (22×14, rzeka Anduina + barki `⚓`, Nazgûl vs Faramir; **rozgałęzienie:** Wielkie → Pelargir, Zwykłe → Erebor)
  5. Desant na Pelargir (22×14, operacja lądowo-morska `⚓` przeciw Korsarzom z Umbaru)
  6. Obrona Dale i Ereboru (22×14, `snow`, Krasnoludy króla Dáina pod Samotną Górą)
  7. Bitwa na Polach Pelennoru (24×15, `overcast` → `clear`, Minas Tirith, Mumakile, Czarnoksiężnik, szarża Rohirrimów t. 4, flota Aragorna w Harlondzie t. 6)
  8. Bitwa pod Czarną Bramą — Morannon (23×14, finał pod Wieżami Zębów Carchost i Narchost)
- [x] **Wojna Krymska (1854–1855)** (`campaigns/crimean/`) — **7 historycznie odwzorowanych bitew** (2 rozgałęzienia, 19 historycznych jednostek Koalicji Sprzymierzonych i Imperium Rosyjskiego, parowe fregaty i pierwsze pływające baterie pancerne świata `⚓`, ilustracja `preview.jpg`):
  1. Bitwa nad rzeką Almą (20 IX 1854) — **24×15**, `clear`, Morze Czarne (`HMS Agamemnon`), Wzgórze Telegraficzne (Bosquet) i Wielka Reduta na Wzgórzu Kurgan
  2. Bitwa pod Bałakławą (25 X 1854) — **24×15**, `clear`, Kadikoi («Cienka Czerwona Linia» 93. Górali), Grzbiet Woroncowa, Dolina Północna i Południowa, Ciężka i Lekka Brygada + Szaserzy Afrykańscy w t. 4
  3. Bitwa pod Inkermanem (5 XI 1854) — **22×14**, `rain` → `overcast`, Bateria Worków z Piaskiem, Home Ridge, odsiecz Żuawów Bosqueta w t. 5; **rozgałęzienie:** Wielkie → Czarna Rzeka, Zwykłe → Eupatoria
  4. Obrona Eupatorii (17 II 1855) — **22×14**, `snow` → `overcast`, Omer Pasza i Nizam + fregaty parowe `⚓` przeciw korpusowi Chrulewa
  5. Bitwa nad Czarną Rzeką (16 VIII 1855) — **23×14**, `overcast` → `clear`, Most Traktir, Francuzi i Bersalierzy Sardyńscy La Marmory vs Gorczakow; **rozgałęzienie:** Wielkie → Sewastopol, Zwykłe → Kinburn
  6. Bombardowanie Twierdzy Kinburn (17 X 1855) — **23×14**, `overcast`, historyczny debiut pływających baterii pancernych *Dévastation*, *Lave*, *Tonnante* (`⚓`) + desant gen. Bazaine'a
  7. Wielki Szturm na Sewastopol (8 IX 1855) — **25×15**, `overcast` → `clear`, finał: Bastion Flagowy, Wielki Redan, Kurhan Małachowa (Mac-Mahon), Zatoka Sewastopolska (`HMS Britannia`, `Władimir`)
- [x] **Ekspansja — Wojna o Układ Słoneczny (2350–2354)** (`campaigns/solar_expanse/`, `theme = "space"`) — **7 taktycznych bitew kosmicznych w stylu *The Expanse*** (2 rozgałęzienia, 16 okrętów i platform bojowych UNN/OPA vs MCRN/Stealth, **7 nowych sprajtów `28×16`** z płomieniami silników Epsteina, dedykowany tryb wizualny `CampaignTheme::Space` z gwiazdami, pasami asteroid, mgławicami, stacjami orbitalnymi, polami minowymi i kosmiczną pogodą, ilustracja `preview.jpg`):
  1. Incydent w Pasie Asteroid — Ceres (21×13)
  2. Szturm na Stację Thoth (22×14, zakłócenia sensorów; **rozgałęzienie:** Wielkie → Ganimedes, Zwykłe → Eros)
  3. Bitwa nad Ganimedesem (23×14, burza słoneczna Jowisza, pancerniki klasy *Donnager*)
  4. Blokada Stacji Eros (22×14, deszcz mikrometeorów)
  5. Szturm na Stocznie Io (23×14; **rozgałęzienie:** Wielkie → Brama Pierścienia, Zwykłe → Callisto)
  6. Rajd na Stocznie Callisto (22×14, fala grawitacyjna)
  7. Bitwa o Bramę Pierścienia (24×15, finał przy Stacji Medina w Strefie Wolnej)
- [x] **I Wojna Światowa: Front Zachodni (1914–1918)** (`campaigns/ww1_west/`) — **15 dużych historycznych bitew** (rozległe mapy operacyjne **32–38 × 18–21**, 2 rozgałęzienia, 52 historyczne typy jednostek Ententy i Cesarstwa Niemieckiego, długie drzewo technologii z historycznym odblokowywaniem rok po roku `available_from_year`, transport organiczny, lotnictwo, paliwo, obrona plot., operacja morsko-lądowa Gallipoli oraz **specjalna bitwa morska Jutlandia** z `deploy_core_army = false` chroniącym lądową Armię Rdzeniową, ilustracja `preview.jpg`):
  1. Mons i Charleroi (1914, 32×18) → 2. Cud nad Marną (1914, 34×19, taksówki Marny) → 3. I Ypres (1914, 34×19) → 4. II Ypres (1915, 34×19, debiut myśliwców/plot.; **rozgałęzienie:** Wielkie → *Gallipoli*, Zwykłe → *Szampania/Loos*) → 5a. Szampania i Loos (1915, 34×19) / 5b. Desant na Gallipoli (1915, 34×20, morsko-lądowa `⚓`) → 6. Piekło Verdun (1916, 36×20, Droga Święta) → 7. **Bitwa Jutlandzka** (1916, 36×20, `deploy_core_army = false`, drednoty + *HMS Engadine* `⚓`) → 8. Bitwa nad Sommą — Flers-Courcelette (1916, 36×20, **debiut czołgów Mark I**) → 9. Grzbiet Vimy i Arras (1917, 34×19; **rozgałęzienie:** Wielkie → *Cambrai*, Zwykłe → *Passchendaele*) → 10a. Passchendaele (1917, 34×20, błoto) / 10b. Cambrai (1917, 36×20, masowy atak Mark IV) → 11. Kaiserschlacht (1918, 36×20, *Stoßtruppen* i A7V) → 12. Bitwa pod Amiens (1918, 38×20) → 13. Linia Hindenburga i Moza-Argonny (1918, 38×21, finał)
- [x] **I Wojna Światowa: Front Wschodni i Południowy (1914–1918)** (`campaigns/ww1_east/`) — **12 dużych historycznych bitew manewrowych** (mapy **34–38 × 19–21**, 42 historyczne typy jednostek Państw Centralnych i Koalicji Wschodniej/Południowej, historyczne odblokowywanie technologii `1914→1918`, rozgałęzienie po Gorlicach, monitory dunajskie pod Belgradem, morsko-lądowa **Operacja Albion `⚓`**, Alpy pod Caporetto, ilustracja `preview.jpg`):
  1. Tannenberg (1914, 34×19) → 2. Jeziora Mazurskie (1914, 34×19) → 3. Bitwa pod Łodzią (1914, 34×19) → 4. Gorlice–Tarnów (1915, 36×19; **rozgałęzienie:** Wielkie → *Serbia/Belgrad*, Zwykłe → *Brześć*) → 5a. Twierdza Brześć (1915, 34×19) / 5b. Belgrad i Morawa (1915, 34×19, monitory `⚓`) → 6. Ofensywa Brusiłowa (1916, 36×20) → 7. Kampania Rumuńska — Karpaty i Bukareszt (1916, 36×20) → 8. Operacja Albion — Wyspy Moonsundzkie (1917, 36×20, morsko-lądowa `⚓`) → 9. Caporetto — Alpy Julijskie (1917, 36×20) → 10. Bitwa nad Piawą (1918, 38×20) → 11. Marsz na Wenecję — Finał Południa *What-If* (1918, 38×21)
- [x] **I Wojna Światowa: Bliski Wschód i Kolonie (1914–1918)** (`campaigns/ww1_desert/`, `theme = "desert"`) — **10 dużych historycznych bitew pustynnych i kolonialnych** (mapy **32–38 × 18–20**, uniwersalny pustynny motyw wizualny `CampaignTheme::Desert` z piaskowymi równinami, wydmami/wadi, palmowymi oazami `🌴` i skalistymi skarpami w trybie GFX i tekstowym, 31 historycznych typów jednostek Imperium Brytyjskiego/ANZAC/Powstańców Arabskich vs Imperium Osmańskiego/Asien-Korps/Schutztruppe, historyczne odblokowywanie technologii `1914→1918`, rozgałęzienie po Romani, ilustracja `preview.jpg`):
  1. Bitwa pod Tangą — Afryka Wschodnia (1914, 32×18, *HMS Fox* `⚓` vs von Lettow-Vorbeck) → 2. Obrona Kanału Sueskiego — Ismailia (1915, 34×18, okręty na Kanale `⚓`) → 3. Bitwa pod Ktezyfonem i Kut — Tygrys (1915, 34×19, kanonierki rzeczne `⚓`) → 4. Bitwa pod Romani — Synaj (1916, 34×19, ANZAC Light Horse i Rolls-Royce; **rozgałęzienie:** Wielkie → *Akaba*, Zwykłe → *Bagdad*) → 5a. Zdobycie Bagdadu — Mezopotamia (1917, 36×19) / 5b. Zdobycie Akaby — Rajd Lawrence'a z Arabii (1917, 34×19, wielbłądnicy i obejście od strony pustyni) → 6. Bitwa pod Mahiwą — Afryka Wschodnia (1917, 34×19, dżungla i *Schutztruppe*) → 7. III Bitwa o Gazę i Szarża na Beerszebę (1917, 36×19, czołgi Mark IV + szarża 4. Brygady Light Horse) → 8. Bitwa o Jerozolimę — Wzgórza Judzkie (1917, 36×19, zimowy deszcz) → 9. Bitwa pod Megiddo i Marsz na Damaszek (1918, 38×20, finał połączonych broni Allenby'ego)
- [x] **II Wojna Punicka — Kampania Hannibala (218–202 p.n.e.)** (`campaigns/punic_wars/`) — **8 historycznie odwzorowanych bitew** (rozgałęziona kampania z 2 rozgałęzieniami, 16 historycznych jednostek Kartaginy i Rzymu, 5 nowych sprajtów antycznych 20×12: tarcza/falanga, łucznicy/procarze, słoń bojowy, galera/kwinkwerema, katapulta/balista, wsparcie obronne piechoty dystansowej z zasięgiem 2, ilustracja `preview.jpg`):
  1. Bitwa nad rzeką Ticinus (218 p.n.e.) — **20×13**, `overcast`, starcie kawalerii i procarzy
  2. Bitwa nad Trebią (218 p.n.e.) — **22×14**, `snow`, zasadzka Magona w turze 4
  3. Bitwa nad Jeziorem Trazymeńskim (217 p.n.e.) — **23×13**, `overcast` → `clear` w turze 5, zasadzka na przesmyku
  4. Bitwa pod Kannami (216 p.n.e.) — **22×14**, podwójne okrążenie; **rozgałęzienie:** Wielkie Zwycięstwo → *Marsz na Rzym (What-If)*, Zwykłe → *Oblężenie Syrakuz*
  5. Oblężenie Syrakuz (212 p.n.e.) — **22×14**, operacja lądowo-morska (`⚓` kwinkweremy Bomilkara vs triery Appiusza + machiny Archimedesa)
  6. Bitwa nad Metaurusem (207 p.n.e.) — **22×13**, `clear` → `rain` → `clear`, odsiecz Hazdrubala Barkasa ze słoniami vs konsulowie Liwiusz i Nero
  7. Bitwa pod Zamą (202 p.n.e.) — **22×13**, Hannibal + słonie vs Scypion Afrykański i jazda Masynissy; **rozgałęzienie:** Wielkie Zwycięstwo → *Marsz na Rzym (What-If)*
  8. Marsz na Rzym — Finał *What-If* (216 p.n.e.) — **23×14**, szturm Via Appia + blokada Ostii i Tybru kwinkweremami (`⚓`) na Kapitol i Forum Romanum
- [x] **Galaktyczna Wojna Domowa (0–5 ABY)** (`campaigns/galactic_civil_war/`) — **12 dużych bitew łączących kosmos i ląd** (mapy **34–38 × 19–21**, 2 rozgałęzienia, uniwersalne nadpisywanie motywu mapy per scenariusz `ScenarioDef.theme` (`land` / `desert` / `space`) + `deploy_core_army = false` w bitwach kosmicznych chroniące lądową Armię Rdzeniową, **17 nowych, ikonicznych sprajtów sci-fi `28×16`** dla wszystkich typów jednostek — łącznie 55 sprajtów w grze, 36 jednostek Sojuszu Rebeliantów i Imperium Galaktycznego, ilustracja `preview.jpg`):
  1. Szturm na Cytadelę Scarif (ląd, 34×19) → 2. Brama Tarczy nad Scarif (kosmos, 34×19) → 3. Bitwa o Yavin — I Gwiazda Śmierci (kosmos, 36×20) → 4. Rajd na Garnizon Tatooine (pustynia, 34×19) → 5. Bitwa o Hoth — Obrona Bazy Echo (śnieg, 36×20; **rozgałęzienie:** Wielkie → *Stocznie Kuat*, Zwykłe → *Bespin*) → 6a. Wyzwolenie Bespinu (ląd, 34×19) / 6b. Rajd na Stocznie Kuat (kosmos, 36×20) → 7. Bitwa o Sullust (pustynia/wulkany, 36×20) → 8. Księżyc Endoru — Generator Tarczy (las, 36×20) → 9. Bitwa o Endor — II Gwiazda Śmierci (kosmos, 38×20; **rozgałęzienie:** Wielkie → *Coruscant*, Zwykłe → *Jakku*) → 10a. Bitwa o Jakku (pustynia, 38×20) → 10b. Wyzwolenie Coruscant — Finał Galaktyki (ląd, 38×21)
- [x] **Wojny Klonów (22–19 BBY)** (`campaigns/clone_wars/`) — **13 dużych bitew łączących ląd i kosmos** (mapy **34–38 × 19–21**, 2 rozgałęzienia, motywy per scenariusz `land`/`desert`/`space` + `deploy_core_army = false` w 3 bitwach kosmicznych, **9 nowych dedykowanych sprajtów `28×16`** — łącznie **64 sprajty** w grze: B1, B2, AAT, Vulture Droid, pierścieniowy Lucrehulk, sześcionożny AT-TE, kanonierka LAAT/i, myśliwiec Jedi Delta-7, dwumostkowy Venator; 37 jednostek Republiki Galaktycznej i Separatystów, ilustracja `preview.jpg`):
  1. Bitwa o Geonosis (`desert`, 34×19) → 2. Christophsis (`land`, 34×19) → 3. Polowanie na *Malevolence* (`space`, 36×20) → 4. Wyzwolenie Ryloth (`desert`, 36×20) → 5. Powrót na Geonosis — Fabryka Droidów (`desert`, 36×20; **rozgałęzienie:** Wielkie → *Obrona Kamino*, Zwykłe → *Felucja*) → 6a. Dżungla Felucji (`land`, 36×20) / 6b. Obrona Kamino (`rain`, 36×20) → 7. Bitwa o Umbarę (`land`, 36×20) → 8. Bitwa o Ringo Vindę (`space`, 36×20) → 9. Bitwa o Kashyyyk (`land`, 36×20) → 10. Bitwa nad Coruscant (`space`, 38×20; **rozgałęzienie:** Wielkie → *Utapau*, Zwykłe → *Mygeeto*) → 11a. Mosty Mygeeto (`snow`, 38×20) → 11b. Bitwa o Utapau — Finał Wojen Klonów (`desert`, 38×21)
- [x] **Wojny Galijskie Juliusza Cezara (58–51 p.n.e.)** (`campaigns/gallic_wars/`) — **10 dużych historycznych bitew o wiernej kartografii z *Commentarii de bello Gallico*** (zróżnicowane proporcje map **32–40 × 20–24**, 2 rozgałęzienia, historyczna pogoda i `[[weather_events]]`, 20 historycznych typów jednostek Rzymu i Galii/Germanii/Brytów z unikalnym **X Legionem Equestris** i **Sztabem Cezara**, operacje morskie w Zatoce Morbihan i Desancie na Brytanię `⚓`, ilustracja `preview.jpg`):
  1. Bitwa pod Bibrakte (34×20) → 2. Bitwa w Wogezach (36×20) → 3. Zasadzka nad rzeką Sabis (36×20, odsiecz X Legionu Labienusa w t. 4) → 4. Zatoka Morbihan — Flota Wenetów (34×22, `⚓`; **rozgałęzienie:** Wielkie → *Desant na Brytanię*, Zwykłe → *Most na Renie*) → 5a. Most Cezara na Renie (34×22) / 5b. Desant na Brytanię — Klify Dover (32×24, `⚓`, rydwany Brytów) → 6. Oblężenie Avaricum (36×20, bagna i ulewa) → 7. Bitwa pod Gergowią (34×22, płaskowyż; **rozgałęzienie:** Wielkie → *Alezja*, Zwykłe → *Lutecja*) → 8a. Bitwa pod Lutecją — Labienus (36×20, Sekwana i Île de la Cité) → 9. Podwójne Oblężenie Alezji — Finał (40×22, Mont Auxois między Ose i Oserain, fale odsieczy Galów w t. 5 i 7)
- [ ] **Podboje Aleksandra Wielkiego (334–326 p.n.e.)** (`campaigns/alexander/`) — planowana (Arrian/Plutarch: Granik, Issos, morsko-lądowe oblężenie Tyru `⚓`, Gaugamela, Brama Perska, Hydaspes w deszczu monsunowym przeciw słoniom Porosa; falanga macedońska, Hetajrowie, Agrianowie)
  - *Notatka GFX dla starożytności:* dodać opcjonalne sprajty `SpriteKind` 20×12 (falanga/legion z tarczą, słoń bojowy, antyczna galera z wiosłami, katapulta/balista).

---

## 6. Backlog mechanik z *Panzer General* (do przyszłego wdrożenia)

### Uniwersalne (dla wszystkich epok)
- [x] **Odwrót i poddanie się w kotle (*Retreat & Surrender*):** mocno rozbita jednostka cofa się o 1 heks (`find_retreat_hex`, traci okopanie); jeśli jest okrążona bez drogi odwrotu — poddaje się (+ premia prestiżu); widoczne ostrzeżenie `🏳` w Prognozie Walki.
- [x] **Ruch wieloetapowy zwiadu (*Recon Move*):** jednostki zwiadowcze (`UnitType::has_recon_move()`: `Skirmisher` oraz lekka kawaleria `Cavalry` ze wzrokiem `👀 ≥ 4`) zużywają `movement_left` krok po kroku; wyróżnione **purpurową kropką `●`** (`#F55FFF`) na mapie (GFX i tekst) oraz etykietą **`[ZWIAD]`** w Inspektorze.
- [x] **Faza rozstawienia (*Deployment Phase*):** przed 1. turą bitwy gracz może przestawiać i zamieniać miejscami jednostki w fioletowej strefie rozstawienia (`redeploy_unit`), a `[t]` rozpoczyna bitwę.
- [x] **Przepełnienie weteranów (*Overstrength*, siła 11–15):** w Sztabie HQ klawisz `[o]` pozwala zwiększyć siłę jednostek rdzeniowych powyżej 10 (do `10 + ★`, maks. 15) za prestiż; siła przenosi się do kolejnych bitew.
- [x] **Ograniczenie uzupełnień przy wrogu (*Supply / Encirclement*):** `supply_level` — 1 sąsiedni wróg ogranicza uzupełnienia i amunicję do 50%, ≥2 sąsiednich wrogów (okrążenie) całkowicie blokuje uzupełnienia (0%); wskaźnik `📦` w Inspektorze.
- [x] **Pogoda (*Weather*):** Słonecznie / Pochmurno / Deszcz / Błoto / Śnieg z prognozą (`→` na pasku HUD), dynamicznymi zmianami i historycznym harmonogramem między turami (`[[weather_events]]` w scenariuszach TOML — np. Słońce Austerlitz w t. 4, zamieć pod Iławą w t. 3, ulewa i błoto pod Lipskiem, przesychanie pól pod Waterloo w t. 6).
- [x] **Rozgałęziona kampania (*Branching*):** opcjonalne pola `next_on_major` i `next_on_minor` w `ScenarioDef` pozwalające kierować kampanię na różne kolejne bitwy zależnie od Wielkiego vs Zwykłego Zwycięstwa.
- [x] **Aura Dowodzenia / Wsparcia (`aura_bonus` w `UnitType`, ikona `✦ +X`):** ponadepokowa mechanika — specjalne jednostki (np. Magowie/Upiorni Dowódcy w kampanii fantasy lub Sztaby/Generałowie w kampaniach historycznych) wzmacniają sąsiadujących sojuszników (odl. 1) premią `+X` do ataku i obrony w walce; widoczna w Inspektorze, Prognozie Walki i Pomocy (`?`).

### Epokowe (Wojna Krymska / Wojna Secesyjna / I WŚ / II WŚ)
- [x] **Okręty wojenne i ostrzał z morza (`UnitClass::Naval`, ikona `⚓`):** pływają po wodzie (`Water`, koszt 1) i rzekach/mostach (`River`/`Bridge`, koszt 2, nie zatrzymują się na rzece), nie mogą wchodzić na ląd; ostrzeliwują brzeg z dystansu 2–3 heksów (redukcja okopania `-1 🧱` i przygwożdżenie `+2`), wspierają obronę brzegu ogniem zaporowym, wodują się w portach (na polu wodnym lub sąsiadującym z przyjaznym punktem mobilizacji). Posiadają dedykowany sprajt pixel-art 20×12 oraz opis w Pomocy (`?`).
- [x] **Lotnictwo, Obrona Plot., Lotniskowce i Paliwo (wariant B — pełny *Panzer General*):**
  - **Dwuwarstwowa mapa (`Ground` + `Air`):** na jednym heksie mogą jednocześnie stać 1 jednostka naziemna/morska oraz 1 powietrzna; przełączanie aktywnej warstwy klawiszem `[a]` (`app.air_layer`) z widocznym znacznikiem dwuwarstwowości (złoty wskaźnik w rogu żetonu GFX i `▴`/`▾` w trybie tekstowym).
  - **Nowe klasy i teren:** `UnitClass::AirFighter` (`▲`), `UnitClass::AirBomber` (`▼`), `UnitClass::AntiAir` (`✛`), teren `TerrainType::Airfield` (`'A'`, pas startowy + hangar).
  - **Trzecia para statystyk (M/T/L oraz O/B/L):** `air_attack` i `air_defense` (`Option<i32>`, domyślnie `defense` dla 100% wstecznej kompatybilności). Jednostki naziemne z `air_attack = 0` mogą bronić się przed nalotami przez `air_defense`, ale nie mogą aktywnie atakować lotnictwa ani kontratakować.
  - **Paliwo (`fuel`), Lotniska (`A`) i mobilne Lotniskowce (`is_carrier` / `carrier_capable`):** podział samolotów na **pokładowe** (`carrier_capable = true`, tankują/uzupełniają się/startują na lotnisku lub na/obok przyjaznego lotniskowca) i **naziemne** (`carrier_capable = false`, wyłącznie lotnisko `A`). Wyczerpanie paliwa poza bazą powoduje rozbicie maszyny na koniec tury.
  - **Wsparcie obronne Plot./Myśliwców:** jednostki `AntiAir` (w zasięgu) oraz myśliwce eskortujące (odl. 1) otwierają ogień zaporowy przed nalotem. Bombowce redukują okopanie (`-1 🧱`) i przygważdżają (`+2`).
  - **4 nowe sprajty `28×16` (łącznie 36):** `FighterPlane`, `BomberPlane`, `AntiAirGun`, `AircraftCarrier`.
- [x] **Transport organiczny (`[m]`) i Paliwo pojazdów lądowych (`⛽`):**
  - **Transport jako „doczepka” (`UnitClass::Transport`, `▤`):** przypisywany do jednostek pieszych/holowanych (`transport_id: Option<String>`, przechodzi w `CoreUnit` między bitwami, nie zajmuje osobnego slotu). Zakup/ulepszanie transportu w Sztabie HQ (`[m]`) oraz w trakcie bitwy (`[u]`).
  - **Wariant A (jak w *Panzer General*):** dwa wyraźne zasięgi ruchu — pieszy (cyjan) i transportowy (złoto-bursztynowy); kliknięcie dalszego pola automatycznie ładuje jednostkę do transportu, a `[m]` pozwala ręcznie wysiąść/wsiąść.
  - **Zasady walki i holowania:** załadowana jednostka (`embarked = true`) nie atakuje, ma `0` okopania i broni się słabszym pancerzem/statystykami transportu (śmiertelne zasadzki w ciężarówkach!). Piechota po wyładowaniu może jeszcze zaatakować, natomiast holowana artyleria/plot. po ruchu w transporcie nie strzela w tej samej turze.
  - **Paliwo pojazdów lądowych (`fuel > 0`):** czołgi i transporty zużywają paliwo w ruchu; przy `0` stają w miejscu (nie rozbijają się jak samoloty) i tankują klawiszem `[s]` (zależnie od zaopatrzenia 100%/50%/0%).
  - **2 nowe sprajty `28×16` (łącznie 38):** `TruckTransport` (ciężarówka z plandeką) oraz `HalftrackTransport` (transporter opancerzony / półgąsienicowy).
