# BlitzTerm

Turowa gra strategiczna w terminalu inspirowana klasycznym *Panzer General*, napisana w języku **Rust** z użyciem **Ratatui** oraz **ratatui-image** (tryb grafiki pikselowej Sixel/Kitty/iTerm2 z automatycznym fallbackiem do trybu tekstowego UTF-8).

## Cechy
- **Dwa tryby graficzne (przełączane w locie klawiszem `g`):**
  - **Tryb pikselowy (`--gfx=sixel|kitty|iterm2|halfblocks`):** 64 ręcznie projektowane sprajty podtypów jednostek (do `28×16`: od słoni bojowych, galer, trolli i magów przez pancerniki XIX w., lotnictwo, działa plot., lotniskowce i transporty aż po okręty kosmiczne, szturmowców, droidy B1/B2, machiny AT-AT/AT-ST/AT-TE, kanonierki LAAT, myśliwce X-Wing/TIE/Delta-7, Venatory, Lucrehulki i stacje bojowe) + dedykowane motywy mapy (`theme = "land" | "desert" | "space"`, także przełączane per scenariusz), płynne skalowanie (`+` / `-` / `0`, 85%–200%), pikselowy baner i ilustracje kampanii w Menu Głównym.
  - **Tryb tekstowy (`--text`):** bezszwowy krajobraz RGB 10×5 z ciągłymi rzekami/drogami, pełnokolorowymi żetonami sztabowymi i interaktywną minimapą.
- **Pełna obsługa myszy i klawiatury** (`LPM` wybierz/ruch/atak i skok na minimapie, `PPM` odznacz, kółko przewija mapę, najechanie aktualizuje Inspektor i Prognozę Walki).
- **Rozgałęzione kampanie z Armią Rdzeniową (`Core` / `Aux`) i Sztabem (HQ):**
  - Ocalałe oddziały rdzeniowe (limit 15) przechodzą między bitwami z gwiazdkami doświadczenia (`1★–5★`), ulepszeniami i **Przepełnieniem weteranów (`[o]` Overstrength, siła 11–15)**.
  - **Faza rozstawienia** przed 1. turą bitwy (przestawianie i zamiana jednostek na polach rozstawienia).
  - **Rozgałęzienia kampanii** zależne od Wielkiego vs Zwykłego Zwycięstwa (`next_on_major` / `next_on_minor`).
- **Pełna mechanika operacyjna:** teren, Strefa Kontroli (ZoC), okopywanie, **defensywne wsparcie artylerii i obrony plot.**, **odwrót i poddanie się w kotle**, **wieloetapowy ruch zwiadu (*Recon Move*)**, **ograniczenie zaopatrzenia w kontakcie z wrogiem/okrążeniu (100% / 50% / 0%)**, **dynamiczna i historyczna pogoda między turami (`[[weather_events]]`)**, **okręty wojenne i ostrzał z morza/rzek (`⚓`)**, **dwuwarstwowe lotnictwo (`[a]`), paliwo (`⛽`), lotniska (`A`), lotniskowce (`[LOTNISK.]`/`[POKŁAD.]`), transport organiczny (`[m]`) oraz statystyki M/T/L i O/B/L**, Mgła Wojny (FoW) z LOS i zasadzkami, cofnięcie ruchu (`z`), zapis/odczyt (`F5` / `F9`), animowana tura AI i 7-stronicowy Podręcznik Dowódcy (`?`).
- **Architektura wielokampanijna (data-driven):** każda kampania to niezależny katalog w `campaigns/<id>/`.

## Dostępne kampanie

1. **Wojny Napoleońskie (1805–1815)** — `campaigns/napoleonic/` (6–8 bitew, 2 rozgałęzienia):
   - *Austerlitz (1805)* → *Jena (1806)* → opcjonalna zimowa *Iława Pruska (1807)* → *Frydland (1807)* → *Wagram (1809)* → *Borodino (1812)* → opcjonalna *Bitwa Narodów pod Lipskiem (1813)* → *Waterloo (1815)*.
2. **Wojna Secesyjna (1861–1865)** — `campaigns/civil_war/` (7–11 bitew, 3 rozgałęzienia, operacje rzeczne i pancerniki `⚓`):
   - *I Bull Run (1861)* → *Forty Henry i Donelson (1862)* → opcjonalne *Hampton Roads i Półwysep (1862)* → *Shiloh (1862)* → *Antietam (1862)* → opcjonalny *Fredericksburg (1862)* → *Oblężenie Vicksburga (1863)* → *Gettysburg (1863)* → opcjonalna *Chickamauga i Chattanooga (1863)* → *Atlanta (1864)* → *Petersburg i Five Forks (1865)*.
3. **II Wojna Punicka — Kampania Hannibala (218–202 p.n.e.)** — `campaigns/punic_wars/` (5–8 bitew, 2 rozgałęzienia, słonie bojowe, procarze z Balearów ze wsparciem obronnym, kwinkweremy `⚓`):
   - *Ticinus (218 p.n.e.)* → *Trebia (218 p.n.e.)* → *Jezioro Trazymeńskie (217 p.n.e.)* → *Kanny (216 p.n.e.)* → *Oblężenie Syrakuz (212 p.n.e.)* → *Metaurus (207 p.n.e.)* → *Zama (202 p.n.e.)* → opcjonalny finał *What-If: Marsz na Rzym (216 p.n.e.)*.
4. **Wojna Krymska (1854–1855)** — `campaigns/crimean/` (5–7 bitew, 2 rozgałęzienia, parowe fregaty i pierwsze pływające baterie pancerne świata `⚓`):
   - *Alma (1854)* → *Bałakława (1854)* → *Inkerman (1854)* → opcjonalna zimowa *Eupatoria (1855)* → *Czarna Rzeka (1855)* → opcjonalne *Bombardowanie Kinburnu (1855, baterie pancerne `⚓`)* → *Wielki Szturm na Sewastopol — Małachow i Redan (1855)*.
5. **Wojna o Pierścień — Śródziemie (3018–3019 TE)** — `campaigns/middle_earth/` (6–8 bitew fantasy, 2 rozgałęzienia, jednostki magiczne z Aurą Wsparcia `✦ +2`, Trolle, Mumakile, Korsarze `⚓`):
   - *Bród na Isenie* → *Helmowy Jar* → opcjonalny *Szturm na Isengard* → *Obrona Osgiliath* → *Desant na Pelargir (`⚓`)* lub *Obrona Dale i Ereboru* → *Bitwa na Polach Pelennoru* → *Bitwa pod Czarną Bramą (Morannon)*.
6. **Ekspansja — Wojna o Układ Słoneczny (2350–2354)** — `campaigns/solar_expanse/` (5–7 bitew kosmicznych hard sci-fi w stylu *The Expanse*, `theme = "space"`, 2 rozgałęzienia):
   - *Pas Asteroid (Ceres)* → *Stacja Thoth* → *Ganimedes* lub *Blokada Erosa* → *Stocznie Io* → opcjonalny *Rajd na Callisto* → *Bitwa o Bramę Pierścienia (Stacja Medina)*.
7. **I Wojna Światowa: Front Zachodni (1914–1918)** — `campaigns/ww1_west/` (**15 dużych bitew na mapach 32–38 × 18–21**, 2 rozgałęzienia, historyczne odblokowywanie technologii `1914→1918`, lotnictwo, czołgi Mark I–V / Renault FT / Whippet / A7V, transport organiczny, operacja morsko-lądowa *Gallipoli* oraz specjalna bitwa morska *Jutlandia*):
   - *Mons i Charleroi (1914)* → *Cud nad Marną* → *I Ypres* → *II Ypres (1915)* → *Szampania/Loos* lub *Gallipoli (`⚓`)* → *Verdun (1916)* → *Bitwa Jutlandzka (`⚓`)* → *Somma (debiut Mark I)* → *Grzbiet Vimy (1917)* → *Passchendaele* lub *Cambrai* → *Kaiserschlacht (1918)* → *Amiens* → *Linia Hindenburga i Moza-Argonny*.
8. **I Wojna Światowa: Front Wschodni i Południowy (1914–1918)** — `campaigns/ww1_east/` (**12 dużych bitew manewrowych na mapach 34–38 × 19–21**, Państwa Centralne vs Rosja/Serbia/Rumunia/Włochy, rozgałęzienie po Gorlicach, monitory dunajskie, morsko-lądowa *Operacja Albion* i Alpy pod *Caporetto*):
   - *Tannenberg (1914)* → *Jeziora Mazurskie* → *Łódź* → *Gorlice–Tarnów (1915)* → *Brześć* lub *Belgrad (`⚓`)* → *Ofensywa Brusiłowa (1916)* → *Rumunia / Bukareszt* → *Operacja Albion (`⚓`, 1917)* → *Caporetto (Alpy)* → *Piawa (1918)* → *Finał What-If: Marsz na Wenecję*.
9. **I Wojna Światowa: Bliski Wschód i Kolonie (1914–1918)** — `campaigns/ww1_desert/` (**10 dużych bitew pustynnych i kolonialnych na mapach 32–38 × 18–20**, `theme = "desert"`, Imperium Brytyjskie/ANZAC/Powstańcy Arabscy vs Imperium Osmańskie/Asien-Korps/Schutztruppe, rozgałęzienie po Romani):
   - *Tanga (1914, `⚓`)* → *Kanał Sueski (1915, `⚓`)* → *Ktezyfon i Kut (`⚓`)* → *Romani (1916)* → *Bagdad (1917)* lub *Akaba — Lawrence z Arabii* → *Mahiwa (Afryka Wschodnia)* → *Gaza i Beerszeba* → *Jerozolima* → *Megiddo i Marsz na Damaszek (1918)*.
10. **Galaktyczna Wojna Domowa (0–5 ABY)** — `campaigns/galactic_civil_war/` (**12 dużych bitew łączących kosmos i ląd na mapach 34–38 × 19–21**, 2 rozgałęzienia, 17 dedykowanych ikonicznych sprajtów sci-fi, nadpisywanie motywu per scenariusz `land`/`desert`/`space`):
    - *Cytadela Scarif (ląd)* → *Brama Tarczy nad Scarif (kosmos)* → *Yavin — I Gwiazda Śmierci (kosmos)* → *Tatooine (pustynia)* → *Hoth — Baza Echo (śnieg)* → *Bespin* lub *Stocznie Kuat (kosmos)* → *Sullust* → *Księżyc Endoru (las)* → *Bitwa o Endor — II Gwiazda Śmierci (kosmos)* → *Jakku (pustynia)* → *Wyzwolenie Coruscant (finał)*.
11. **Wojny Klonów (22–19 BBY)** — `campaigns/clone_wars/` (**13 dużych bitew łączących ląd i kosmos na mapach 34–38 × 19–21**, 2 rozgałęzienia, 9 dodatkowych dedykowanych sprajtów: B1/B2, AAT, Vulture, Lucrehulk, AT-TE, LAAT/i, Delta-7 i Venator):
    - *Geonosis (pustynia)* → *Christophsis* → *Malevolence (kosmos)* → *Ryloth* → *Fabryka Geonosis* → *Felucja* lub *Obrona Kamino (deszcz)* → *Umbara* → *Ringo Vinda (kosmos)* → *Kashyyyk* → *Bitwa nad Coruscant (kosmos)* → *Mosty Mygeeto (śnieg)* → *Bitwa o Utapau (finał)*.
12. **Wojny Galijskie Juliusza Cezara (58–51 p.n.e.)** — `campaigns/gallic_wars/` (**10 dużych historycznych bitew na mapach 32–40 × 20–24**, 2 rozgałęzienia, wierna kartografia i pogoda z *Commentarii de bello Gallico*, X Legion Equestris, skorpiony/onagry, triremy `⚓`):
    - *Bibrakte (58 p.n.e.)* → *Wogezy* → *Zasadzka nad Sabis (57 p.n.e.)* → *Zatoka Morbihan (`⚓`, 56 p.n.e.)* → *Most na Renie* lub *Desant na Brytanię (`⚓`, 55 p.n.e.)* → *Avaricum (52 p.n.e.)* → *Gergowia* → opcjonalna *Lutecja* → *Podwójne Oblężenie Alezji (finał)*.

## Uruchomienie

```bash
# Automatyczne wykrywanie trybu graficznego terminala
cargo run --release

# Wymuszenie trybu Sixel (np. Windows Terminal) + tryb deweloperski (wybór dowolnej bitwy)
cargo run --release -- --gfx=sixel --dev

# Wymuszenie klasycznego trybu tekstowego UTF-8
cargo run --release -- --text
```

Dostępne flagi CLI: `--gfx` / `--pixel`, `--gfx=sixel|kitty|iterm2|halfblocks`, `--text` / `--ascii`, `--dev` / `-d`, `--help` / `-h`.

Jak podłączyć przeciwnika dowodzonego przez Claude (logowanie, klucz API, koszty, rozwiązywanie problemów): `blitzterm --help-ai` (ten sam opis jest w Podręczniku, rozdział 6).

Podgląd okien dla twórców: `--debug --okno=NAZWA` (albo `-d --okno=NAZWA`) otwiera od razu wskazane okno z przykładowymi danymi (w pełni działające; F12 przechodzi do następnego okna). Samo `--okno` (bez nazwy) otwiera menu. `--okno=lista` wypisuje wszystkie okna, `--kampania=ID` i `--bitwa=N` wybierają kampanię i bitwę, np.:

```bash
cargo run -- --debug --okno=sztab-werbunek --kampania=napoleonic
cargo run -- --debug --okno=pomoc:4
```

## Sterowanie
- **Mysz:** `LPM` — wybór/ruch/atak (i skok na minimapie), `PPM` — odznaczenie, ruch kursorem — podgląd Inspektora i Prognozy Walki, `Kółko` — przewijanie mapy
- `Strzałki` / `hjkl` — ruch kursora
- `Enter` / `Spacja` — wybór jednostki, ruch (cyjanowe pole) lub atak (czerwone pole)
- `n` / `Tab` — przejście do kolejnej jednostki z wolną akcją
- `z` / `Backspace` — cofnięcie ostatniego ruchu
- `r` / `e` — uzupełnienia regularne / elitarne (w Sztabie HQ dodatkowo `o` — przepełnienie weterana 11–15)
- `u` — ulepszenie (przezbrojenie) jednostki lub zakup/ulepszenie transportu
- `m` — wsiądź/wysiądź z transportu organicznego (w Sztabie HQ: zakup/ulepszenie transportu)
- `s` — uzupełnienie amunicji i paliwa
- `p` — werbunek nowej jednostki
- `t` — start bitwy (z Fazy Rozstawienia) lub zakończenie tury
- `f` — przełączenie Mgły Wojny
- `a` — przełączenie warstwy mapy Ziemia ↔ Powietrze (gdy na mapie jest lotnictwo)
- `g` — przełączenie trybu Grafika ↔ Tekst; `+` / `-` / `0` — zoom mapy graficznej
- `F5` / `Shift+S` — zapis gry; `F9` / `Shift+L` — wczytanie zapisu
- `?` — 7-stronicowy Podręcznik Dowódcy
- `Esc` — odznaczenie / zamknięcie okna; `q` / `Ctrl+Q` — powrót do Menu Głównego (`Ctrl+Q` w Menu Głównym zamyka program)

## Testy i automatyczny raport balansu

```bash
# Standardowe testy jednostkowe i walidacja wszystkich kampanii i scenariuszy
cargo test -j8

# Automatyczny playtest i raport balansu wszystkich 121 scenariuszy osobno
cargo test -j8 playtest_balance_report -- --ignored --nocapture

# Symulacja całych kampanii z rozwojem Armii Rdzeniowej (HQ: uzupełnienia, ulepszenia, Overstrength, rozgałęzienia)
cargo test -j8 playtest_full_campaigns -- --ignored --nocapture
```
