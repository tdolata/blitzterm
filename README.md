# BlitzTerm

Turowa gra strategiczna w terminalu inspirowana klasycznym *Panzer General*, napisana w języku **Rust** z użyciem **Ratatui**.

## Cechy
- **Mapa heksagonalna** (siatka *odd-q* z wyraźnym podświetleniem tła kursora, zaznaczonej jednostki, zasięgu ruchu i celów ataku).
- **Pełna obsługa myszki i klawiatury** (LPM wybierz/ruch/atak, PPM odznacz, najechanie myszką pokazuje inspekcję i prognozę walki, kółko przewija mapę).
- **Sekwencyjna kampania z Armią Rdzeniową i Sztabem Kampanii (HQ):**
  - Scenariusze kampanii rozgrywane są po kolei.
  - Ocalałe oddziały zachowują doświadczenie i przechodzą do kolejnej bitwy.
  - Między bitwami (w Sztabie Kampanii) oraz w trakcie bitwy (przy punkcie mobilizacji `+`) możesz **uzupełniać**, **ulepszać (przezbrajać)** i **werbować** nowe oddziały za zdobyty prestiż.
- **Architektura wielokampanijna (data-driven)** — każda kampania to niezależny katalog w `campaigns/<id>/`.
- **Mechanika operacyjna:** teren, Strefa Kontroli (ZoC), okopywanie, artyleria bez kontrataku, prognoza walki, **Mgła Wojny (FoW)** z linią wzroku i zasadzkami, taktyczne AI.

## Dostępne kampanie
1. **Wojny Napoleońskie (1805–1815)** — `campaigns/napoleonic/` (6 bitew po kolei):
   1. *Bitwa pod Austerlitz (1805)*
   2. *Bitwa pod Jeną (1806)*
   3. *Bitwa pod Frydlandem (1807)*
   4. *Bitwa pod Wagram (1809)*
   5. *Bitwa pod Borodino (1812)*
   6. *Bitwa pod Waterloo (1815)*

## Uruchomienie

```bash
cargo run --release
```

## Sterowanie
- **Mysz:** `LPM` — wybór/ruch/atak, `PPM` — odznaczenie, ruch kursorem — podgląd terenu i prognozy walki, `Kółko` — przewijanie mapy
- `Strzałki` / `hjkl` — ruch kursora
- `Enter` / `Spacja` — wybór jednostki, ruch (cyjanowe pole) lub atak (czerwone pole)
- `n` / `Tab` — przejście do następnej gotowej jednostki
- `r` / `e` — uzupełnienia regularne / elitarne (za prestiż)
- `u` — ulepszenie (przezbrojenie) jednostki
- `s` — uzupełnienie amunicji
- `p` — werbunek nowej jednostki
- `t` — zakończenie tury
- `f` — przełączenie Mgły Wojny
- `?` — pomoc i legenda
- `Esc` / `q` — odznaczenie / powrót do menu
