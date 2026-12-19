//! Commander's Handbook (`?`): a reference sheet laid on the map table like the briefing order —
//! the chapter list on the left, the chapter text (one readable column, scrolled) on the right.
//! The text is universal: no era, battle or campaign is named here.

use super::menu::{action_bar, begin_sheet, bold, centered_fixed, cols, fit, modal_block, pal, raise_sheet, st};
use super::*;
use crate::app::HELP_CHAPTERS;

/// One element of a chapter. Inline `*text*` is set in bold (used for keys inside sentences).
enum It {
    /// Section heading.
    H(&'static str),
    /// Paragraph.
    P(&'static str),
    /// A key (left column) and what it does.
    K(&'static str, &'static str),
    /// Bullet with a bold lead-in.
    B(&'static str, &'static str),
    /// Table: first row is the header.
    T(&'static [&'static [&'static str]]),
    /// Quiet note.
    N(&'static str),
}
use It::*;

const CHAPTERS: [(&str, &[It]); HELP_CHAPTERS] = [
    ("Sterowanie", CONTROLS),
    ("Walka", COMBAT),
    ("Ostrzał, lotnictwo i transport", FIRE),
    ("Teren i ruch", TERRAIN),
    ("Prestiż", PRESTIGE),
    ("Kampania", CAMPAIGN),
    ("Taktyka i pogoda", TACTICS),
];

const CONTROLS: &[It] = &[
    H("Mapa i oddziały"),
    K("Mysz", "lewy przycisk wybiera oddział, wydaje rozkaz ruchu lub ataku i przesuwa widok na minimapie; prawy przycisk odznacza."),
    K("Strzałki, hjkl", "przesuwanie kursora po mapie."),
    K("Enter, Spacja", "wybór oddziału, ruch na niebieskie pole, atak na czerwone."),
    K("n, Tab", "następny oddział, który może jeszcze działać."),
    K("z, Backspace", "cofnięcie ostatniego ruchu (niemożliwe po zasadzce, ataku lub wykryciu wroga)."),
    K("t", "rozpoczęcie bitwy po fazie rozstawienia, potem koniec tury."),
    K("Esc", "odznaczenie oddziału; w oknach powrót o krok. Nigdy nie zamyka gry ani bitwy."),
    H("Rozkazy za prestiż i zaopatrzenie"),
    K("r, e", "uzupełnienia regularne albo elitarne."),
    K("u", "ulepszenie oddziału albo zakup lub wymiana transportu przy bazie."),
    K("s", "uzupełnienie amunicji i paliwa (bez kosztu, zużywa turę)."),
    K("m", "wsiadanie do transportu organicznego i wysiadanie (w Sztabie: zakup transportu)."),
    K("p", "werbunek nowego oddziału na wolnym punkcie mobilizacji."),
    H("Widok i gra"),
    K("a", "warstwa mapy: ziemia albo powietrze (gdy w bitwie jest lotnictwo)."),
    K("f", "mgła wojny: włączona albo wyłączona."),
    K("g", "tryb graficzny albo tekstowy."),
    K("+, -, 0", "powiększenie mapy w trybie graficznym; 0 przywraca domyślne."),
    K("v", "zestaw żetonów i terenu w trybie graficznym: sztabowy, bajkowy, realistyczny. Wybór jest zapamiętywany; przy starcie można go podać jako --zestaw=sztabowy, bajkowy lub realistyczny."),
    K("F5, Shift+S", "zapis gry (w bitwie i w Sztabie)."),
    K("F9, Shift+L", "wczytanie zapisu; w bitwie i w Sztabie po potwierdzeniu, bo bieżąca rozgrywka przepada. W menu wczytuje klawisz w."),
    K("q, Ctrl+Q", "powrót do Menu Głównego po potwierdzeniu; Ctrl+Q w menu pyta o wyjście z gry."),
    K("?", "ten podręcznik: w menu, w Sztabie, na odprawie i w bitwie."),
    H("Okna i przyciski"),
    P("Klawisze narysowane na dole okien i podpowiedzi na dolnym pasku działają też po kliknięciu, więc całą bitwę można poprowadzić myszą (na przykład t koniec tury). Na listach kliknięcie wiersza go zaznacza, a ponowne kliknięcie zaznaczonego wiersza zatwierdza wybór; w Sztabie można klikać pozycje cennika działań. Kółko myszy przewija listy, prawy przycisk zamyka okno."),
    P("Pytania o potwierdzenie (wyjście z gry, powrót do menu, wczytanie zapisu, rozwiązanie oddziału) zatwierdza wyłącznie *Enter* albo kliknięcie jego klawisza; *Esc* i *n* rezygnują."),
    P("Skróty rozkazów w meldunku polowym (uzupełnienia, transport, ulepszenie) pojawiają się przy oddziale, którego dotyczą: zaznaczonym albo, gdy żaden nie jest zaznaczony, wskazanym kursorem."),
    K("↑↓, PgUp, PgDn", "przewijanie rozdziału podręcznika (także kółkiem myszy)."),
    K("←→, 1–7", "zmiana rozdziału (także kliknięciem w spisie)."),
    H("Ikony na mapie i w meldunku polowym"),
    B("Klasy:", "♟ piechota, ♛ elita, ⌖ zwiad, ♞ kawaleria, ✹ artyleria, ♜ fort, ▣ pancerne, ⚓ flota, ✛ obrona przeciwlotnicza, ▲ myśliwiec, ▼ bombowiec, ▤ transport."),
    B("Kropki ● ●", "(w grafice kwadraciki): lewa to ruch (jasna, mosiężna dla zwiadu), prawa to atak (czerwona)."),
    B("Gwiazda ★", "oznacza weterana; w grafice ★ z liczbą gwiazdek stoi w prawym górnym rogu żetonu."),
    B("Parametry:", "🧱 okopanie, 🥾 ruch, 🎯 zasięg, 👀 wzrok, ⛽ paliwo, 📦 zaopatrzenie, ⚔ atak (M/T/L), 🛡 obrona (O/B/L), ⚡ inicjatywa."),
    B("Nagłówek bitwy:", "tura, cele, gotowe oddziały, rdzeń, prestiż i pogoda z prognozą, a przy lotnictwie także aktywna warstwa."),
    H("Zestawy graficzne"),
    B("Sztabowy:", "kartonowy żeton z kodem typu u góry, symbolem klasy w ramce i siłą w lewym dolnym rogu (mosiężna siła to rdzeń). Symbole: ✕ piechota (z belką elita, z trójkątem tyralierzy), ╱ kawaleria, owal pancerne, kropka artyleria, łuk nad kropką obrona przeciwlotnicza, grzebień saperzy, kotwica flota, ∞ lotnictwo (z belką bombowiec), blanki fortyfikacja. Kółka pod ramką oznaczają oddział w transporcie."),
    B("Bajkowy:", "okrągły żeton z postacią (obręcz niebieska to Ty, czerwona wróg), siła w białym dymku, gwiazdki na obręczy, kropki po prawej: zielona może iść, czerwona może atakować. Oddział, który już działał, jest szary z literą Z. Nieodkryty teren skrywają chmurki. Kampanie mogą nadać oddziałom wygląd postaci i maszyn ze swojego świata."),
    B("Realistyczny:", "teren jak zdjęcie lotnicze z cieniowaniem rzeźby, oddział jako malowana figurka na okrągłej podstawce w barwach swojej strony (brzeg niebieski to Ty, czerwony wróg). Siła na ciemnej tabliczce, gwiazdki nad nią, kulki z prawej: zielona może iść, czerwona może atakować. Po akcji figurka szarzeje."),
];

const COMBAT: &[It] = &[
    H("Atak, obrona i inicjatywa"),
    B("⚔ Atak (M/T/L):", "miękki (M) działa na cele lekkie, twardy (T) na cele opancerzone, lotniczy (L) na samoloty. Rodzaj celu pokazuje meldunek polowy."),
    B("🛡 Obrona (O/B/L):", "otwarta (O) na równinie, wzgórzu, trakcie, moście, rzece, w górach i na lotnisku; bliska (B) w lesie, miasteczku, mieście, forcie i na bagnie; lotnicza (L) przed nalotem. Do obrony dolicza się premię terenu, okopanie 🧱 i gwiazdki ★."),
    B("⚡ Inicjatywa:", "strona z wyższą inicjatywą strzela pierwsza, a straty z pierwszej salwy od razu osłabiają odpowiedź. Okopany obrońca (🧱 co najmniej 1) ma +1 do inicjatywy."),
    H("Doświadczenie, siła i amunicja"),
    B("★ Doświadczenie:", "każde 100 punktów to gwiazdka, najwyżej pięć. Gwiazdka daje +1 do ataku, obrony i inicjatywy."),
    B("Siła:", "od 1 do 15; skaluje siłę ognia."),
    B("Amunicja:", "atak i kontratak zużywają po jednej; bez amunicji oddział nie odpowiada ogniem."),
    H("Przebieg starcia"),
    B("Ruch i atak:", "każdy oddział ma w turze jeden ruch i jeden atak, w dowolnej kolejności. Atak przed ruchem przydaje się przy ostrzale, lotnictwie lub gdy wróg utrzyma pole."),
    B("↩ Odwrót, 🏳 kapitulacja:", "obrońca, który w walce wręcz stracił co najmniej dwie trzecie siły, wycofuje się, chyba że jest okopany; bez drogi odwrotu kapituluje (szczegóły w rozdziale 7)."),
    B("Zajęcie pola:", "po szturmie z bliska, gdy wróg się wycofa lub zginie, oddział walczący wręcz może wejść na zwolnione pole, bez kolejnego ataku. Jeśli atakował przed ruchem, zachowuje ruch: może go użyć gdzie indziej, a zajęcie pola go zużywa. Rezygnujesz klawiszem *Esc* albo wybierając inny oddział."),
    B("⚡ Przełamanie:", "szybkie oddziały walczące wręcz (pancerne ▣, kawaleria ♞; nie łucznicy konni ani inne jednostki strzelające z dystansu), które w szturmie zniszczą wroga, mogą zająć jego pole i zaatakować jeszcze raz (raz na turę). Zajęcie pola zużywa zachowany ruch."),
    B("🛡 Twarda obrona:", "okopany obrońca (🧱 co najmniej 2) może zaskoczyć szturmującego pierwszym ogniem z umocnień; najbardziej ryzykują pancerne i jazda w terenie bliskim."),
    B("🏅 Odznaczenia:", "weterani (przy 1,5★, 3★ i 4,5★; najwyżej trzy) zdobywają w ciężkich walkach trwałe premie: +2 ⚔, +2 🛡, +2 ⚡, +1 🥾, +1 👀 albo +1 🎯."),
    B("✦ Aura:", "oddziały dowódcze i wsparcia (✦ na żetonie, w grafice mosiężny romb u góry) dają sąsiadom (odległość 1) premię +X do ataku i obrony."),
];

const FIRE: &[It] = &[
    H("Atak z dystansu"),
    B("🎯 Zasięg 2 i więcej:", "ogień pośredni z bezpiecznej odległości; obrońca nie odpowiada, chyba że sam ma taki zasięg."),
    B("Ostrzał:", "niszczy umocnienia (−1 🧱) i przygważdża cel: do końca tury jego ogień słabnie. Najlepiej przed szturmem."),
    H("Wsparcie ogniowe"),
    B("✹ ⚓ Ogień zaporowy:", "przy ataku z bliska najsilniejszy sąsiedni oddział dystansowy obrońcy (zasięg co najmniej 2, z amunicją) strzela jako pierwszy."),
    B("⚓ Okręty:", "pływają po wodzie (koszt 1) i rzekach (koszt 2), ostrzeliwują brzeg z dystansu (−1 🧱 i przygwożdżenie), nie wchodzą na ląd."),
    H("Lotnictwo i paliwo"),
    B("Warstwy:", "klawisz *a* przełącza ziemię i powietrze; samolot może stać nad oddziałem lądowym."),
    B("Kto atakuje samoloty:", "oddziały lądowe bronią się przed nalotem obroną lotniczą (L), ale aktywnie atakować samoloty mogą tylko lotnictwo, obrona przeciwlotnicza ✛ i wybrane okręty."),
    B("⛽ Paliwo:", "samoloty zużywają je w locie i bez paliwa się rozbijają. Tankują na lotnisku (A), a pokładowe także nad lotniskowcem lub obok niego."),
    B("Uzupełnienia samolotów:", "*r* i *e* działają tylko w tych samych miejscach co tankowanie."),
    B("Pojazdy:", "bez paliwa stają w miejscu (nie rozbijają się). Paliwo i amunicję uzupełnisz klawiszem *s*, w miarę zaopatrzenia."),
    H("Transport organiczny ▤"),
    B("Wsiadanie:", "kliknięcie mosiężnego pola zasięgu ładuje oddział do transportu; klawisz *m* wsiada i wysiada."),
    B("W transporcie:", "oddział nie atakuje, a w obronie ma słabszy pancerz pojazdu. Zasadzka w transporcie grozi rozbiciem, więc wysiadaj przed walką."),
    B("Działa holowane:", "artyleria i obrona przeciwlotnicza nie strzelają po przejeździe w transporcie i nie wsiadają po strzale; mogą wtedy tylko przetoczyć się pieszo."),
    B("Piechota:", "może zaatakować i wsiąść albo dojechać, wysiąść i uderzyć."),
    H("Desant ⚓"),
    P("Oddziały lądowe mogą przepłynąć wodę transportem morskim (łodzie, barki desantowe, promy), wspólnym dla wszystkich epok."),
    B("Zaokrętowanie:", "tylko w porcie: na polu nad wodą, które jest miasteczkiem, miastem, fortem, lotniskiem albo twoim celem. Oddział, który w tej turze się nie ruszał, widzi wtedy w zasięgu także pola wody i wypływa na jedno z nich."),
    B("Rejs:", "transport ma 5 punktów ruchu na wodzie, ten sam dla każdej jednostki. Wejście na wodę, rejs i lądowanie kończą ruch oddziału w danej turze i nie zużywają jego paliwa."),
    B("Lądowanie:", "tylko w porcie albo na plaży, czyli na wolnym polu równiny lub traktu nad wodą, obok trasy rejsu. Wzgórza, lasy, bagna i góry nad wodą są wybrzeżem bez lądowisk, więc obrońca wie, czego pilnować. Lądujący oddział od razu zajmuje cel na tym polu, ale atakować może dopiero w następnej turze."),
    B("Na morzu:", "oddział nie atakuje, nie odpowiada ogniem, nie okopuje się i nie przyjmuje uzupełnień ani zaopatrzenia, a broni się z połową siły. Nie wycofuje się pod naporem, tylko ponosi straty. Okręty wroga są dla niego największym zagrożeniem, więc przeprawiaj się pod osłoną floty."),
    H("Okopanie i saperzy"),
    B("🧱 Okopanie:", "tura bez ruchu daje +1 (do limitu terenu), ale tylko poza kontaktem z wrogiem: oddział, obok którego stoi wróg, nie rozbudowuje pozycji, może ją tylko utrzymać. Każdy szturm wręcz odbiera 1, także odparty, podobnie atak zadający straty i ostrzał. Przygotowana pozycja jest więc silna w pierwszym starciu, ale uporczywe natarcie ją kruszy."),
    B("⛏ Saperzy:", "ignorują okopanie i twardą obronę, odbierają 2 🧱, mają +3 ⚔ przeciw fortyfikacjom, nie ponoszą kary rzeki i stawiają most pontonowy."),
    H("Zasadzki"),
    B("⚠ Ukryty wróg:", "wejście na pole z niewidocznym wrogiem zatrzymuje ruch, a wróg wykonuje darmowy atak bez kontrataku."),
    B("Cofanie:", "ruchu zakończonego zasadzką albo odkrywającego wroga nie da się cofnąć klawiszem *z*. Wysyłaj zwiad przodem."),
];

const TERRAIN: &[It] = &[
    H("Koszt ruchu i obrona"),
    T(&[
        &["Teren", "Obrona", "Okop.", "Piechota", "Lekkie", "Mobilne", "Artyleria"],
        &["Równina, trakt", "+0", "1", "1", "1", "1", "1"],
        &["Most", "+0", "1", "1", "1", "1", "1"],
        &["Las (bliska)", "+2", "3", "2", "1", "3", "3"],
        &["Wzgórze, +1 wzroku", "+2", "3", "2", "2", "2", "2"],
        &["Miasteczko", "+3", "4", "1", "1", "1", "1"],
        &["Miasto (bliska)", "+4", "5", "1", "1", "1", "1"],
        &["Fort, umocnienia", "+5", "6", "1", "1", "1", "1"],
        &["Rzeka", "−2", "1", "2 stop", "2 stop", "2 stop", "×"],
        &["Bagno (bliska)", "+1", "2", "3", "2", "4", "4"],
        &["Lotnisko (A)", "+0", "1", "1", "1", "1", "1"],
    ]),
    N("Okop. to najwyższe okopanie w danym terenie, stop oznacza koniec ruchu po wejściu, × teren niedostępny. Lekkie to zwiad i tyralierzy, mobilne to kawaleria i pancerne."),
    H("Manewr i mgła wojny"),
    B("🌊 Rzeka:", "zatrzymuje ruch większości oddziałów, daje −2 do obrony w nurcie i blokuje ciężki sprzęt oraz artylerię. Walcz o mosty."),
    B("Strefa kontroli:", "wejście na pole sąsiadujące z wrogiem kończy ruch."),
    B("⌖ Zwiad:", "dzieli ruch na odcinki przed atakiem i po nim, aż wyczerpie punkty ruchu."),
    B("Pogoda:", "deszcz, błoto i śnieg ograniczają wzrok, ruch poza drogami i atak (szczegóły w rozdziale 7)."),
    B("📦 Zaopatrzenie:", "jeden sąsiedni wróg ogranicza uzupełnienia do 50%, dwóch lub więcej blokuje je całkowicie."),
    B("Mgła wojny:", "lasy, miasta i góry zasłaniają linię wzroku. Teren niezbadany jest zakreskowany, a teren poza zasięgiem wzroku przygaszony. Klawisz *f* włącza i wyłącza mgłę."),
];

const PRESTIGE: &[It] = &[
    H("Skąd go brać"),
    B("Dochód:", "pula startowa kampanii i stały przychód na początku każdej tury."),
    B("Cele:", "zdobywanie celów strategicznych ★ i punktów kluczowych ⚑."),
    B("Zwycięstwo:", "wielkie +150, zwykłe +80."),
    B("Rozwiązanie oddziału:", "w Sztabie klawiszem *x*, po potwierdzeniu; wraca 30% kosztu, a oddział znika na stałe z doświadczeniem."),
    H("Na co go wydawać"),
    K("r", "uzupełnienia regularne: siła do 10 i pełna amunicja. Tańsze, ale proporcjonalnie rozcieńczają doświadczenie."),
    K("e", "uzupełnienia elitarne: półtora raza drożej, doświadczenie zostaje w całości. Dla weteranów 2★–5★."),
    K("u", "ulepszenie: silniejszy lub wyspecjalizowany wariant z tej samej ścieżki, z zachowaniem gwiazdek. Kosztuje różnicę cen plus 40. W Sztabie zawsze, w bitwie tylko przy bazie ⛺."),
    K("o", "przepełnienie weteranów (tylko w Sztabie, od 1★): siła ponad 10, do 10 plus liczba gwiazdek, najwyżej 15. Mosiężne paski siły to większa siła ognia i zapas wytrzymałości w następnej bitwie."),
    K("p", "werbunek nowego oddziału na wolnym punkcie mobilizacji ⛺."),
    N("W bitwie r, e, u i s wymagają, by oddział jeszcze nie działał w tej turze. Ceny, na które nie stać, są czerwone, a przycisk akcji mówi, ilu punktów brakuje."),
];

const CAMPAIGN: &[It] = &[
    H("Armia rdzeniowa i oddziały pomocnicze"),
    B("Rdzeń:", "Twoja stała armia (mosiężny numer siły, limit 15, licznik w nagłówku bitwy). Ocalałe oddziały przechodzą do Sztabu i walczą dalej z gwiazdkami, ulepszeniami i przepełnieniem. Stracony oddział rdzeniowy znika na stałe, więc chroń weteranów."),
    B("Pomocnicze:", "(jasny numer siły) przydzielone tylko na bieżącą bitwę: wsparcie, posiłki albo werbunek ponad limit. Po bitwie znikają."),
    H("Przebieg kampanii"),
    B("Odprawa:", "przed każdą bitwą rozkaz pokazuje sytuację, zadanie, warunki i siły obu stron."),
    H("Start kampanii i poziom trudności"),
    P("Po wybraniu kampanii w Menu Głównym otwiera się okno startu: wprowadzenie skierowane do ciebie jako dowódcy, wybór poziomu trudności i przeciwnika. *Enter* rozpoczyna kampanię, *Esc* wraca do menu. Oba wybory obowiązują w całej kampanii i są zapisywane razem z nią."),
    B("Poziom trudności:", "decyduje o długości bitew. Łatwy wydłuża limit tur i termin wielkiego zwycięstwa 2,5 raza, średni zostawia je bez zmian, trudny skraca o 40%. Odprawa pokazuje limit już przeliczony dla wybranego poziomu."),
    B("Prestiż wroga:", "na każdym poziomie przeciwnik dostaje w bitwie łącznie tyle samo prestiżu. Na łatwym rozkłada się on na więcej tur, więc dłuższa bitwa nie daje wrogowi więcej oddziałów; na trudnym dostaje go więcej co turę."),
    B("Jak to działa:", "skład wojsk, mapa i posiłki są zawsze takie same; zmienia się tylko czas. Na łatwym jest miejsce na ostrożny manewr, okrążanie i uzupełnienia; na trudnym trzeba nacierać od pierwszej tury i nie marnować oddziałów."),
    B("Klawisze okna:", "*1*–*3* poziom, *p* / *t* / *l* przeciwnik, ↑↓ wybór w liście, ←→ lub *Tab* zmiana listy; wiersze można też klikać."),
    B("Faza rozstawienia:", "przed pierwszą turą mapa podświetla niebieską strefę. Kliknij własny oddział, potem inne pole strefy, by go przestawić lub zamienić miejscami. Klawisz *t* rozpoczyna bitwę."),
    B("Rozgałęzienia:", "wielkie zwycięstwo (+150) i zwykłe (+80) mogą prowadzić do różnych kolejnych bitew."),
    B("Posiłki:", "nowe oddziały mogą wchodzić w trakcie bitwy; zapowiada je dziennik."),
    B("Rozwój techniki:", "w długich kampaniach nowocześniejszy sprzęt odblokowuje się wraz z upływem lat."),
    B("Bitwy bez rdzenia:", "gdy bitwa toczy się innymi siłami, armia rdzeniowa odpoczywa i wraca w pełnym składzie, z całym prestiżem."),
    B("Zapis:", "*F5* lub *Shift+S* zapisuje bitwę albo Sztab; *F9* lub *Shift+L* wczytuje."),
    H("Przeciwnik"),
    P("Rodzaj przeciwnika wybierasz w oknie startu kampanii (wybór jest zapisywany w kampanii i zapamiętywany jako domyślny) albo przy uruchomieniu gry: --ai=prosty, taktyczny lub llm. Odprawa i baner tury przeciwnika pokazują, kto dowodzi."),
    B("Prosty:", "każdy oddział działa sam i zachłannie; dobry na początek."),
    B("Taktyczny (domyślny):", "planuje całą turę: artyleria strzela przed szturmem, ogień skupia się na osłabionych oddziałach, ruch uwzględnia zagrożenie, cele zwycięstwa mają obsadę, a wyczerpane oddziały wycofują się i uzupełniają. Obrońca trzyma cele, atakujący spieszy się, gdy kończą się tury."),
    B("Dowódca LLM:", "model Claude ocenia sytuację i wydaje rozkazy, a AI taktyczne je wykonuje, więc ruchy zawsze są zgodne z zasadami. Gdy przez turę nic ważnego się nie zmieni (nikt nowy w polu widzenia, bez strat, cele w tych samych rękach), jego rozkazy obowiązują dalej bez nowego zapytania, najdłużej przez 3 tury. Agent ACP prowadzi jedną rozmowę na bitwę: zasady i mapę dostaje raz na jej początku. Zaczyna z ogólną doktryną wyniesioną z wcześniejszych kampanii. Wymaga dostępu do API Claude (logowanie *ant auth login* albo zmienna ANTHROPIC_API_KEY) i nalicza opłaty za użycie API. Podczas namysłu baner pokazuje upływający czas; gdy model nie odpowie lub nie ma połączenia, turę rozgrywa AI taktyczne, a dziennik podaje przyczynę. Model wybierasz przełącznikiem --ai-model, głębokość namysłu --ai-effort."),
    N("Komputerowy przeciwnik zna położenie wszystkich oddziałów gracza (nie obowiązuje go mgła wojny)."),
    H(LLM_SETUP_HEADING),
    P("Ten opis pokazuje też w terminalu polecenie *blitzterm --help-ai*. Dowódca LLM może rozmawiać z modelem na dwa sposoby: przez agenta ACP (Agent Client Protocol), czyli program asystenta zainstalowany na tym komputerze, albo bezpośrednio przez API Claude."),
    H("Sposób A: agent ACP (bez klucza API)"),
    P("Gra uruchamia agenta na czas tury, wysyła mu opis sytuacji i odbiera rozkazy. Agent korzysta z własnego logowania, np. z planu Claude albo konta Google, więc nie są potrzebne środki w Claude Console; zużywa za to limity swojego planu. Agent pracuje w pustym katalogu tymczasowym, a wszystkie jego prośby o uprawnienia (pliki, polecenia) gra odrzuca."),
    B("1. Agent:", "zainstaluj i zaloguj jednego z agentów zgodnych z ACP, np. adapter Claude Code *claude-agent-acp* (logowanie jak w Claude Code), Gemini CLI (*gemini --acp*) albo Antigravity (*agy acp*)."),
    B("2. Połączenie:", "uruchom grę z *--ai-acp=claude-agent-acp* (polecenie z argumentami podaj w cudzysłowie, np. *--ai-acp=\"gemini --acp\"*). Wybór jest zapamiętywany; *--ai-acp=* (pusty) wraca do API Claude."),
    B("3. Przeciwnik:", "w oknie startu kampanii wybierz „Dowódca LLM” (klawisz *l*), albo dodaj *--ai=llm*."),
    N("Model i głębokość namysłu ustala sam agent; --ai-model i --ai-effort dotyczą tylko API."),
    H("Sposób B: API Claude"),
    P("Gra łączy się z API Claude firmy Anthropic przez oficjalne SDK. Potrzebne jest konto w Claude Console (platform.claude.com) — to inne konto niż czat claude.ai — z wykupionymi środkami; za każdą turę wroga naliczana jest opłata za użyte tokeny, zwykle kilka centów. Plany Max, Ultra i Team zawierają comiesięczne środki na API, które odbiera się na claude.ai (Settings → Billing), nie wcześniej niż 7 dni po wykupieniu planu."),
    B("1. Logowanie przez przeglądarkę (zalecane):", "zainstaluj narzędzie *ant* (z zainstalowanym Go: *go install github.com/anthropics/anthropic-cli/v2/cmd/ant@latest*; dla innych systemów instrukcja instalacji jest w dokumentacji CLI na platform.claude.com) i wykonaj w terminalu *ant auth login*. Otworzy się przeglądarka: zaloguj się do Claude Console i wybierz obszar roboczy. Nie trzeba tworzyć klucza, a gra sama odczyta zapisane logowanie."),
    B("2. Albo klucz API:", "utwórz klucz w Claude Console (API Keys) i przed uruchomieniem gry ustaw go w zmiennej środowiskowej, np. *export ANTHROPIC_API_KEY=…* w powłoce. Klucza nie zapisuj w plikach projektu."),
    B("3. Przeciwnik:", "w oknie startu kampanii wybierz „Dowódca LLM” (klawisz *l*), albo uruchom grę z *--ai=llm*. Wybór jest zapamiętywany. Odprawa pokaże „dowodzi AI dowódca LLM”."),
    B("4. Opcjonalnie:", "*--ai-model=ID* wybiera model Claude (domyślnie claude-opus-5-5), *--ai-effort=low*, *medium* lub *high* ustala głębokość namysłu: niższa to szybsza i tańsza tura, wyższa to staranniejsze rozkazy."),
    H("Sprawdzenie i problemy"),
    B("Sprawdzenie:", "rozpocznij bitwę i zakończ turę. Baner „Sztab przeciwnika (…) planuje turę…” podaje, kto dowodzi (Claude albo nazwa agenta), i odlicza sekundy, a po turze dziennik podaje, ile rozkazów wydał dowódca. Spację możesz nacisnąć w trakcie namysłu: reszta tury rozegra się bez animacji."),
    B("Gdy coś nie działa:", "dziennik pisze „Dowódca LLM niedostępny (…)” z przyczyną, a turę gra AI taktyczne. Przy agencie ACP: sprawdź, czy polecenie agenta działa w terminalu i czy agent jest zalogowany; „rozkazy w złym formacie” oznacza, że agent nie odpowiedział samym JSON-em. Przy API: „brak danych logowania” oznacza, że nie wykonano *ant auth login* ani nie ustawiono klucza; komunikat o zbyt niskim saldzie (credit balance) — że trzeba dokupić lub odebrać środki w Claude Console; błąd uwierzytelnienia po dłuższym czasie — że logowanie wygasło. Bez odpowiedzi tura po 150 s przechodzi na AI taktyczne."),
    N("Do modelu trafia tylko opis bitwy: mapa, cele, oddziały obu stron i typy jednostek. Plan wroga nie pojawia się w dzienniku."),
];

const TACTICS: &[It] = &[
    H("Odwrót i poddanie w kotle"),
    P("Dotyczy walki wręcz (atakujący z zasięgiem 1, sąsiednie pole); ostrzał z dystansu i naloty nikogo nie wypychają."),
    B("↩ Odwrót:", "obrońca, który w jednym ataku stracił co najmniej dwie trzecie swojej nieprzygwożdżonej siły, wycofuje się — chyba że po ataku nadal jest okopany (🧱 co najmniej 1), wtedy trzyma pozycję. Cofa się z dala od atakującego, w razie potrzeby o kilka pól, do najbliższego pola poza strefą kontroli wroga (gdy takiego nie ma, jak najdalej od atakującego). Traci okopanie, a punkty ruchu zużyte na odwrót odejmuje się od jego następnej tury."),
    B("🏳 Kapitulacja:", "oddział, który musi się wycofać, a nie może — jest otoczony, nie ma już ruchu na następną turę albo w ogóle się nie porusza — kapituluje. Atakujący dostaje prestiż równy wartości ocalałej części oddziału (koszt × siła / 10). Forty nie wycofują się i nie kapitulują."),
    N("Okopanie chroni więc przed wypchnięciem: najpierw je zdejmij ostrzałem, nalotem, saperami albo kolejnymi szturmami."),
    H("Ruch wieloetapowy zwiadu"),
    P("Oddziały zwiadowcze (strzelcy ⌖ i lekka kawaleria o wzroku co najmniej 4, z mosiężną kropką ruchu) poruszają się odcinkami i stopniowo odsłaniają mgłę wojny. Zatrzymuje je dopiero strefa kontroli wroga albo rzeka."),
    H("Zaopatrzenie i okrążenie"),
    T(&[
        &["Sąsiedni wrogowie", "Zaopatrzenie", "Skutek"],
        &["0", "100%", "pełne uzupełnienia"],
        &["1", "50%", "połowa siły i amunicji"],
        &["2 i więcej", "0%", "okrążenie: bez r, e i s"],
    ]),
    H("Pogoda"),
    P("Zmienia się między turami; prognozę (potem …) pokazuje nagłówek bitwy."),
    T(&[
        &["Pogoda", "Wzrok", "Atak", "Ruch poza drogami i miastami"],
        &["☀ Słonecznie", "0", "0", "bez kar"],
        &["☁ Pochmurno", "−1", "0", "bez kar"],
        &["🌧 Deszcz", "−1", "−1", "+1 dla artylerii i pancernych"],
        &["🟤 Błoto", "0", "−1", "+1 dla kawalerii, artylerii, pancernych i na bagnie"],
        &["❄ Śnieg", "−1", "−1", "+1 dla wszystkich"],
    ]),
];

/// Heading of the Handbook section printed by `--help-ai`.
const LLM_SETUP_HEADING: &str = "Jak podłączyć dowódcę LLM";

/// The Handbook's section on connecting the language-model commander, as plain text wrapped to
/// `width` columns (for `blitzterm --help-ai`). Generated from the Handbook itself, so the two
/// never disagree.
pub fn llm_setup_plain(width: usize) -> String {
    let start = CAMPAIGN
        .iter()
        .position(|i| matches!(i, H(t) if *t == LLM_SETUP_HEADING))
        .expect("the Handbook has the LLM setup section");
    // The section (with its sub-headings) runs to the end of the chapter.
    let end = CAMPAIGN.len();
    let plain = |l: &Line| l.spans.iter().map(|s| s.content.as_ref()).collect::<String>().trim_end().to_string();
    let mut out = format!("BlitzTerm — {}\n{}\n", LLM_SETUP_HEADING, "=".repeat(cols(LLM_SETUP_HEADING) + 12));
    for item in &CAMPAIGN[start + 1..end] {
        out.push('\n');
        for line in chapter_lines(std::slice::from_ref(item), width) {
            out.push_str(&plain(&line));
            out.push('\n');
        }
    }
    out
}

/// Handbook sections a commander who gives orders (and leaves the execution to the tactical
/// officer) does not need: how the game is started and how boarding and scouting hops are done.
const COMMANDER_SKIP: [&str; 3] = ["Start kampanii i poziom trudności", "Ruch wieloetapowy zwiadu", "Transport organiczny ▤"];

/// The game's rules from the Handbook as compact plain text for the language-model commander:
/// every chapter except the controls, up to the section on computer opponents, without key
/// bindings and the sections it does not need, one line per item (no wrapping).
pub fn rules_plain() -> String {
    let clean = |t: &str| t.replace('*', "");
    let mut out = String::new();
    for (name, items) in CHAPTERS.iter().skip(1) {
        out.push_str(&format!("## {}\n", name));
        let end = items.iter().position(|i| matches!(i, H(t) if *t == "Przeciwnik")).unwrap_or(items.len());
        let mut skipping = false;
        for item in &items[..end] {
            match item {
                H(t) => {
                    skipping = COMMANDER_SKIP.contains(t);
                    if !skipping {
                        out.push_str(&format!("# {}\n", t));
                    }
                }
                _ if skipping => {}
                P(t) | N(t) => out.push_str(&format!("{}\n", clean(t))),
                B(lead, t) => out.push_str(&format!("- {} {}\n", clean(lead), clean(t))),
                K(..) => {}
                T(rows) => {
                    for r in rows.iter() {
                        out.push_str(&format!("{}\n", r.join(" | ")));
                    }
                }
            }
        }
    }
    out
}

/// Splits `text` into words, each with its style and whether a space precedes it; `*…*` is bold.
fn words(text: &str, base: Style, strong: Style) -> Vec<(String, Style, bool)> {
    let mut out = Vec::new();
    let mut pending_space = false;
    for (i, seg) in text.split('*').enumerate() {
        let style = if i % 2 == 1 { strong } else { base };
        for (j, piece) in seg.split(' ').enumerate() {
            if j > 0 {
                pending_space = true;
            }
            if piece.is_empty() {
                continue;
            }
            out.push((piece.to_string(), style, pending_space && !out.is_empty()));
            pending_space = false;
        }
    }
    out
}

/// Flows words into lines of `width` columns: the first line starts with `prefix`, later lines are
/// indented by `indent` columns (a hanging indent under the prefix).
fn flow(prefix: Vec<Span<'static>>, ws: Vec<(String, Style, bool)>, width: usize, indent: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let mut cur_w: usize = prefix.iter().map(|s| s.width()).sum();
    let mut cur = prefix;
    let mut has_word = false;
    // A word longer than a whole line (a long command or address) is cut into line-sized pieces.
    let room = width.saturating_sub(indent).max(8);
    let ws: Vec<(String, Style, bool)> = ws
        .into_iter()
        .flat_map(|(word, style, space)| {
            if cols(&word) <= room {
                return vec![(word, style, space)];
            }
            let mut pieces = Vec::new();
            let mut cur = String::new();
            for c in word.chars() {
                if cols(&cur) + cols(&c.to_string()) > room {
                    pieces.push(std::mem::take(&mut cur));
                }
                cur.push(c);
            }
            pieces.push(cur);
            pieces
                .into_iter()
                .enumerate()
                .map(|(i, w)| (w, style, if i == 0 { space } else { true }))
                .collect()
        })
        .collect();
    for (word, style, space) in ws {
        let ww = cols(&word);
        let gap = usize::from(space && has_word);
        if has_word && cur_w + gap + ww > width {
            lines.push(Line::from(std::mem::take(&mut cur)));
            cur.push(Span::raw(" ".repeat(indent)));
            cur_w = indent;
            has_word = false;
        }
        if space && has_word {
            cur.push(Span::raw(" "));
            cur_w += 1;
        }
        cur.push(Span::styled(word, style));
        cur_w += ww;
        has_word = true;
    }
    lines.push(Line::from(cur));
    lines
}

/// Lays a chapter out as lines of at most `width` columns.
fn chapter_lines(items: &[It], width: usize) -> Vec<Line<'static>> {
    let text = st(pal::PAPER);
    let strong = bold(pal::PAPER);
    let key_w = 17;
    let mut out: Vec<Line<'static>> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        match item {
            H(t) => {
                if i > 0 {
                    out.push(Line::from(""));
                }
                out.push(Line::from(Span::styled(t.to_string(), bold(pal::PAPER))));
            }
            P(t) => out.extend(flow(vec![], words(t, text, strong), width, 0)),
            N(t) => out.extend(flow(vec![], words(t, st(pal::FADED), bold(pal::FADED)), width, 0)),
            K(k, t) => {
                let prefix = vec![Span::styled(fit(k, key_w), bold(pal::BLUE))];
                out.extend(flow(prefix, words(t, text, strong), width, key_w));
            }
            B(lead, t) => {
                let mut ws = words(lead, strong, strong);
                ws.extend(words(t, text, strong).into_iter().enumerate().map(|(j, (w, s, sp))| (w, s, sp || j == 0)));
                out.extend(flow(vec![Span::styled("• ", st(pal::FADED))], ws, width, 2));
            }
            T(rows) => {
                let n = rows.iter().map(|r| r.len()).max().unwrap_or(0);
                let widths: Vec<usize> = (0..n)
                    .map(|c| rows.iter().filter_map(|r| r.get(c)).map(|s| cols(s)).max().unwrap_or(0))
                    .collect();
                // Columns close up on narrow sheets before anything gets clipped.
                let span: usize = widths.iter().sum();
                let gap = (1..=3).rev().find(|g| span + g * n.saturating_sub(1) <= width).unwrap_or(1);
                for (ri, row) in rows.iter().enumerate() {
                    let mut spans = Vec::new();
                    for (c, cell) in row.iter().enumerate() {
                        let last = c + 1 == row.len();
                        let pad = if last { 0 } else { widths[c] - cols(cell) + gap };
                        let style = st(if ri == 0 { pal::FADED } else { pal::PAPER });
                        spans.push(Span::styled(format!("{}{}", cell, " ".repeat(pad)), style));
                    }
                    out.push(Line::from(spans));
                }
            }
        }
    }
    out
}

pub(super) fn draw_help_modal(frame: &mut Frame, app: &App) {
    begin_sheet(app);
    let screen = frame.area();
    let page = app.help_page.min(HELP_CHAPTERS - 1);
    let (title, items) = &CHAPTERS[page];

    // A full sheet like the briefing order, leaving the table visible around it.
    let sheet = centered_fixed(screen.width.saturating_sub(6).min(116), screen.height.saturating_sub(3), screen);
    frame.render_widget(Clear, sheet);
    frame.render_widget(modal_block(""), sheet);
    let inner = Rect {
        x: sheet.x + 3,
        y: sheet.y + 1,
        width: sheet.width.saturating_sub(6),
        height: sheet.height.saturating_sub(3),
    };
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(3), Constraint::Length(4)])
        .split(inner);

    let w = rows[0].width as usize;
    let right = format!("Rozdział {} z {}", page + 1, HELP_CHAPTERS);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                Span::styled(fit("Podręcznik dowódcy", w.saturating_sub(cols(&right))), st(pal::FADED)),
                Span::styled(right, st(pal::FADED)),
            ]),
            Line::from(Span::styled(title.to_string(), bold(pal::PAPER))),
        ])
        .block(Block::default().borders(Borders::BOTTOM).border_style(st(pal::RULE))),
        rows[0],
    );

    // Body: chapter list (when there is room) and the chapter text in one readable column.
    let body = Rect { y: rows[1].y + 1, height: rows[1].height.saturating_sub(1), ..rows[1] };
    let nav_w: u16 = if body.width >= 96 { 30 } else { 0 };
    if nav_w > 0 {
        let nav = Rect { width: nav_w, height: body.height.min(HELP_CHAPTERS as u16), ..body };
        app.pick_list.set(Some(ListHit { rows: nav, first: 0, per: 1 }));
        let lines: Vec<Line> = CHAPTERS
            .iter()
            .enumerate()
            .map(|(i, (name, _))| {
                let sel = i == page;
                Line::from(vec![
                    Span::styled(if sel { "▌" } else { " " }, st(pal::BLUE)),
                    Span::styled(format!(" {}  ", i + 1), st(if sel { pal::BLUE } else { pal::FADED })),
                    Span::styled(
                        fit(name, nav_w as usize - 5),
                        if sel { bold(pal::PAPER) } else { st(pal::PAPER) },
                    ),
                ])
                .style(Style::default().bg(if sel { pal::ROW_SEL } else { pal::TABLE }))
            })
            .collect();
        frame.render_widget(Paragraph::new(lines), nav);
    }
    let text_x = body.x + if nav_w > 0 { nav_w + 4 } else { 0 };
    let avail = (body.x + body.width).saturating_sub(text_x);
    let text = Rect { x: text_x, width: avail.saturating_sub(2).min(78), ..body };

    let lines = chapter_lines(items, text.width as usize);
    let total = lines.len();
    let height = text.height as usize;
    // When the chapter is longer than the sheet, the last row tells where the rest is.
    let view = if total > height { height.saturating_sub(1).max(1) } else { height };
    let max = total.saturating_sub(view);
    app.help_scroll_max.set(max);
    let scroll = app.help_scroll.min(max);
    let shown: Vec<Line> = lines.into_iter().skip(scroll).take(view).collect();
    frame.render_widget(Paragraph::new(shown), Rect { height: view as u16, ..text });

    if total > height && text.height > 1 {
        let status = if scroll < max {
            format!("↓ dalej: wiersze {}–{} z {}  (↑↓, PgDn, kółko myszy)", scroll + 1, scroll + view, total)
        } else {
            "Koniec rozdziału.  → następny".to_string()
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(status, st(pal::FADED)))),
            Rect { y: text.y + text.height - 1, height: 1, ..text },
        );
        // Scrollbar beside the text column.
        let bar_x = text.x + text.width + 1;
        if bar_x < body.x + body.width {
            let track = view as u16;
            let thumb = ((view * view) / total).max(1) as u16;
            let pos = ((track - thumb) as usize * scroll).checked_div(max).unwrap_or(0) as u16;
            let buf = frame.buffer_mut();
            for i in 0..track {
                let cell = &mut buf[(bar_x, text.y + i)];
                if i >= pos && i < pos + thumb {
                    cell.set_symbol("┃").set_fg(pal::FADED);
                } else {
                    cell.set_symbol("│").set_fg(pal::RULE);
                }
            }
        }
    }

    action_bar(
        frame,
        app,
        rows[2],
        &[("→", "Następny rozdział", pal::BLUE), ("Esc", "Zamknij", pal::FADED), ("←", "Poprzedni rozdział", pal::FADED)],
    );
    raise_sheet(frame.buffer_mut(), sheet, pal::BLUE);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `--help-ai` prints the Handbook's LLM setup section, every line within the terminal width.
    #[test]
    fn help_ai_text() {
        let text = llm_setup_plain(78);
        assert!(text.contains("ant auth login") && text.contains("ANTHROPIC_API_KEY") && text.contains("--ai=llm"));
        assert!(!text.contains('*'), "no markup left");
        assert!(text.lines().all(|l| cols(l) <= 78), "{}", text);
        assert!(!text.contains("Przeciwnik zna"), "only the setup section");
    }

    /// No chapter line may run past the text column, whatever its width.
    #[test]
    fn chapters_fit_their_column() {
        for width in [40usize, 60, 78] {
            for (name, items) in CHAPTERS.iter() {
                for line in chapter_lines(items, width) {
                    // Tables are clipped by the paragraph, not wrapped.
                    if items.iter().any(|i| matches!(i, T(_))) && line.width() > width {
                        continue;
                    }
                    assert!(line.width() <= width, "{}: {:?} is {} > {}", name, line, line.width(), width);
                }
            }
        }
    }
}
