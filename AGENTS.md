# BlitzTerm — Zasady Projektowe

## Historyczność scenariuszy i kampanii
- Każdy scenariusz — ukształtowanie terenu, rozmiar i proporcje mapy, pogoda startowa, historyczny skład wojsk (OOB), wyjściowe rozstawienie oraz harmonogram posiłków i uzupełnień — musi być zawsze możliwie najwierniej zgodny z przekazami historycznymi.
- **Wierna topografia i zakaz kratownic:** w bitwach historycznych teren (przebieg rzek i ich zakola, linia brzegowa, pasma wzgórz i gór, kompleksy leśne, bagna oraz sieć dróg) musi zawsze możliwie wiernie odzwierciedlać rzeczywiste pole bitwy z przekazów historycznych. Nigdy nie twórz sztucznych prostokątnych kratownic dróg ani prostych pionowych kresek rzek (również w kampaniach sci-fi/fantasy — zwłaszcza w kosmosie, gdzie zamiast siatki dróg stosuj naturalne pasy asteroid i mgławice).
- **Historyczna pogoda:** w każdym scenariuszu historycznym pogoda startowa (`weather`), zmienność (`weather_changes`) oraz kluczowe zmiany między turami (`[[weather_events]]`) muszą możliwie najwierniej odpowiadać rzeczywistym warunkom atmosferycznym danej bitwy (np. mgła poranna, ulewy, błoto, śnieżyce, przejaśnienia).
- Cała zawartość historyczna (jednostki, mapy, daty, nazwy bitew, ilustracje kampanii) mieszka wyłącznie w `campaigns/<id>/`.

## Ponadepokowość silnika i Pomoc (`?`)
- Silnik gry, interfejs oraz Podręcznik Dowódcy (`?`) muszą pozostać w 100% uniwersalne (ponadepokowe — bez odwołań do konkretnych epok czy bitew).
- Po dodaniu lub zmianie jakiejkolwiek mechaniki gry zawsze zaktualizuj jej opis oraz konkretny wpływ na rozgrywkę w oknach Pomocy (`?`).

## UX, grafika i wydajność w terminalu (Windows Terminal / Sixel)
- Zawsze wstawiaj spację bezpośrednio po każdym symbolu/ikonie UTF-8 (np. `♟ 2`, `★ Cel`, `⚔  Atak`), aby znaki nie nachodziły na sąsiedni tekst.
- W trybie graficznym (Sixel/Kitty/iTerm2) nie przerysowuj ani nie koduj ponownie mapy pikselowej przy zwykłym ruchu myszy (`MouseEventKind::Moved`) — hover aktualizuje wyłącznie tekstowy panel Inspektora.
- `Esc` nigdy nie zamyka programu ani scenariusza; `Ctrl+Q` w trakcie scenariusza/Sztabu pyta o powrót do Menu Głównego, a dopiero z Menu Głównego pyta o wyjście z programu.

## Dokumentacja projektu
- Wszelkie nowe decyzje projektowe, mechaniki i postępy zapisuj na bieżąco w `MEMORY.md` w katalogu głównym projektu.
