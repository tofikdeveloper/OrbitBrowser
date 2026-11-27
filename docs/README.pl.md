# Orbit Browser 0.23.2 — dokumentacja (PL)

Próbna przeglądarka na Windows x64. Aplikację tworzą Rust, winit, wry i systemowy Microsoft Edge WebView2. Gotowy program nie używa Electrona ani Node.js. Interfejs jest wbudowany w EXE.

## Poprawki i nowości w 0.23.2

- **Instalator i nazwa Orbit Browser** — `Orbit-Browser-0.23.2-Setup.exe` instaluje przeglądarkę dla bieżącego użytkownika (bez uprawnień administratora), tworzy skrót w menu Start i opcjonalnie na pulpicie, dokłada biblioteki Visual C++ i w razie potrzeby środowisko WebView2, a istniejącą instalację Orbit aktualizuje w miejscu. Program to teraz `Orbit.exe`: w Menedżerze zadań, na pasku zadań i w „Aplikacjach” widnieje jako „Orbit Browser”, bez „Rust” czy „WebView2”. Odinstalowanie nie usuwa profilu (zakładek, historii).
- **Jedna skala interfejsu na każdym komputerze** — interfejs Orbit jest przypięty do skali okna, więc ustawienie Windows „Powiększ tekst”, inne DPI czy drugi monitor nie przesuwają już podpowiedzi adresu, menu ani paneli, a strona nie wchodzi na pasek zakładek. Orbit dodatkowo mierzy rzeczywistą skalę i koryguje pozycje okienek.
- **Szersze panele boczne** — Discord otwiera się szeroko (z listą DM i czatem), WhatsApp i Messenger też dostają własną szerokość. Gdy panel jest węższy niż potrzebuje strona, treść jest lekko pomniejszana. Szerokość zmienisz, przeciągając prawą krawędź panelu (dwuklik = domyślna); Orbit zapamiętuje ją osobno dla każdej usługi.
- **Przywracanie paska zakładek** — prawy klik w puste miejsce górnego paska, pozycja „Pokaż / ukryj pasek zakładek” w menu Orbit albo Ctrl+Shift+B.
- **Bez śmieciowego menu** — prawy klik na interfejsie Orbit i na stronach Orbit (nowa karta, ustawienia…) nie pokazuje już „Wstecz / Odśwież / Zapisz jako / Drukuj”; w polach tekstowych zostają tylko kopiuj, wklej itd.
- **Animacja startowa** — przezroczysty napis „Orbit” pojawia się litera po literze na pulpicie (bez okna przeglądarki), a potem płynnie znika. Wyłączysz ją w Ustawieniach → „Animacja przy uruchomieniu”.
- **Czytelne napisy przy każdym kolorze** — tekst na przyciskach w kolorze akcentu sam dobiera się do jasności koloru (biały lub ciemny), a zbyt ciemny akcent na ciemnym motywie (lub zbyt jasny na jasnym) jest rozjaśniany/przyciemniany, by był widoczny.

## Poprawki i nowości w 0.23.1

- **Pełny ekran w zmaksymalizowanym oknie** — film i F11 zajmują teraz cały monitor także wtedy, gdy okno było zmaksymalizowane lub przyciągnięte do krawędzi. Wcześniej strona zostawała przesunięta o pasek boczny i górny. Po wyjściu okno wraca do poprzedniego stanu.
- **Nowe okna** — Ctrl+N i „Nowe okno” w menu otwierają kolejne okno Orbit tego samego profilu. Zakładki, historia, pobrane i ustawienia są wspólne i synchronizują się między oknami. Z menu karty można ją „Przenieść do nowego okna”, a Ctrl+Shift+W zamyka okno.
- **Pliki z dysku** — Ctrl+O i „Otwórz plik…” otwierają pliki HTML, PDF, obrazy i tekst. Działa też wpisanie ścieżki `C:\…` lub adresu `file:///` w pasku adresu oraz uruchomienie Orbit z plikiem.
- **Pytania o uprawnienia** — kamera, mikrofon, lokalizacja, powiadomienia, schowek, wiele pobrań, pliki, czcionki, MIDI, okna i czujniki. Pod paskiem adresu pojawia się okienko: Zezwól / Blokuj / Zapytaj później. Decyzja zapisuje się dla witryny i można ją zmienić w informacjach o stronie. Wcześniej wszystko było po cichu blokowane.
- **Linki do aplikacji** — `mailto:`, `tel:`, Zoom, Teams, Steam, Spotify i podobne otwierają się w swoich programach, po potwierdzeniu w systemowym okienku.
- **Obraz w obrazie** — pozycja w menu prawego przycisku na filmie.
- **Skróty** — Ctrl+F4 zamyka kartę, Ctrl+Shift+W zamyka okno; w menu poprawiono skrót menedżera zakładek (Ctrl+Shift+O).

## Nowe w 0.23

- **Prawdziwy pełny ekran wideo** — gdy strona (np. YouTube) prosi o pełny ekran, okno Orbit przechodzi w tryb bez ramek, a film zajmuje cały monitor. Na chwilę pojawia się podpowiedź „Naciśnij Esc, aby zamknąć pełny ekran”. Esc, przycisk strony albo zmiana karty przywraca poprzednie okno.
- **F11 naprawione** — znika cały interfejs Orbit (karty, pasek adresu, zakładki, panele), a nie tylko pasek Windows. Ponowne F11 wszystko przywraca.
- **Inspektor Orbit** — „Zbadaj”, F12, Ctrl+Shift+I/J/C otwierają własne narzędzia Orbit w kolorach i języku przeglądarki zamiast Edge DevTools:
  - Elementy: drzewo DOM, podświetlanie na stronie, wybieranie elementu kursorem, style, właściwości obliczone, model pudełkowy, edycja HTML i stylu, usuwanie, kopiowanie selektora.
  - Konsola: logi, ostrzeżenia i błędy strony, rozwijane obiekty, filtry, wykonywanie JavaScriptu z historią.
  - Sieć: lista żądań z filtrami, nagłówki, podgląd odpowiedzi, wyłączanie pamięci podręcznej.
  - Aplikacja: Local/Session Storage, pliki cookie, czyszczenie danych witryny.
  - Wydajność: pamięć, węzły DOM, wykres pamięci, emulacja telefonu/tabletu, trybu ciemnego, ograniczonego ruchu i wydruku.
  - „Zbadaj” z menu strony od razu zaznacza kliknięty element. Edge DevTools nadal są pod przyciskiem w inspektorze.
- **Typowe funkcje przeglądarki**:
  - Esc i przycisk ✕ zatrzymują ładowanie.
  - Ctrl+Shift+R, Ctrl+F5 i Shift+F5 odświeżają bez pamięci podręcznej.
  - Prawy klik albo przytrzymanie Wstecz/Dalej pokazuje historię karty.
  - Ctrl+Shift+D zapisuje wszystkie karty w folderze na pasku zakładek.
  - Ctrl+Shift+B pokazuje lub ukrywa pasek zakładek; Ctrl+Shift+O otwiera menedżer zakładek.
  - Ctrl+Shift+PgUp/PgDn przesuwa kartę.
  - Alt+F i Alt+E otwierają menu; Shift+Esc otwiera Orbit Control (zasoby kart).
  - Eksport zakładek do pliku HTML, który zaimportuje każda przeglądarka.
  - Ustawienie „Po uruchomieniu”: pytaj, przywróć karty albo otwórz nową kartę.
  - Ustawienie „Pytaj, gdzie zapisać plik”: systemowe okno zapisu przed pobieraniem.

## Poprawki w 0.22.2 — kreator pierwszego uruchomienia

- **Język systemu** — przy pierwszym uruchomieniu Orbit startuje w języku Windows (polski, angielski, hiszpański, rosyjski, niemiecki), a domyślna nazwa profilu zmienia się razem z wybranym językiem.
- **Bez zbędnych przycisków** — podczas konfiguracji na górze nie widać już przycisku wyszukiwania kart ani innych elementów paska kart.
- **Nowy krok „Twoje dane”** — przeglądarki są wyszukiwane automatycznie i pokazane jako karty z prawdziwymi ikonami; po wybraniu widać, ile zakładek i wpisów historii zostanie przeniesionych, a po imporcie zielone potwierdzenie.
- **Animacje** — kroki wjeżdżają płynnie (w przód i w tył), pasek postępu wypełnia się, ukończone kroki dostają znacznik ✓, logo delikatnie unosi się, a na końcu rysuje się znacznik gotowości. Animacje wyłączają się przy systemowym ograniczeniu ruchu.

## Poprawki w 0.22.1

- **Duże rozszerzenia** — pobieranie ze sklepu Chrome przyjmuje paczki do 512 MiB (wcześniej 48 MiB) i ma więcej czasu na wolnym łączu.
- **Menu zakładek** — zamyka się kliknięciem w dowolne inne miejsce (także na stronie nowej karty), klawiszem Esc albo ponownym kliknięciem folderu.
- **Tłumaczenia** — m.in. „Drukuj…”, „Otwórz Orbit Known”, tytuły paneli (np. *Czas na stronach* zamiast „Orbit”); wszystkie pozycje menu Orbit mają ikony.
- **Wyśrodkowanie** — strony w pełnym panelu (czas na stronach, pobrane, rozszerzenia, import, ustawienia i inne) są na środku.
- W trybie streamera nie pokazuje się podpowiedź pustego paska zakładek.

## Nowe w 0.22

- **Pasek zakładek jak w Chrome** — po imporcie widać zakładki i **foldery** (także zagnieżdżone) z Chrome, Edge, Firefoksa i pliku HTML. Kliknięcie folderu rozwija listę, nadmiar trafia pod **»**, obok są przyciski **+** (dodaj bieżącą stronę) i *Wszystkie zakładki*. Ctrl/środkowy klik otwiera w tle, Shift w nowej karcie. Starsze importy odzyskają foldery po ponownym imporcie.
- **Zarządzanie zakładkami prawym przyciskiem** — na zakładce: otwórz w nowej karcie, w tle, w oknie prywatnym, podgląd, edytuj, kopiuj adres, usuń; na folderze: otwórz wszystkie, zmień nazwę, usuń; na pasku: dodaj stronę, nowy folder, pokaż/ukryj pasek, menedżer zakładek.
- **Podpowiedzi adresu nad panelami** — lista pod paskiem adresu pokazuje się także przy otwartych ustawieniach i innych dużych panelach.
- **Podpowiedzi Google** — jak w Chrome: uzupełnienia z Google z miniaturkami i opisami. Wpisywany tekst jest wysyłany do Google; wyłączysz to w *Ustawienia → Podpowiedzi wyszukiwania Google*.
- **Lepsze menu prawego przycisku na stronach** — link: nowa karta, podgląd, podzielony widok, okno prywatne, do zakładek; zaznaczenie: szukaj; strona: dodaj do zakładek, przetłumacz, tryb czytania, zrzut ekranu, duplikuj kartę, pokaż źródło.
- **Chrome Web Store** — przycisk *Dodaj do Chrome* zmienia się w *Dodaj do Orbit* i otwiera ekran uprawnień rozszerzenia w Orbit.
- **Przenieś do Orbit** — ekran importu jest wyśrodkowany i używa prawdziwych ikon zainstalowanych przeglądarek.

## Nowe w 0.21

- **Zapisywanie haseł** — po zalogowaniu Orbit pyta, czy zapamiętać hasło, i wypełnia je przy następnej wizycie (wbudowany mechanizm WebView2, szyfrowany w profilu Windows). Wyłączysz to w *Ustawienia → Prywatność*; w oknie prywatnym hasła nigdy nie są zapisywane.
- **Powiększenie dla każdej strony** — Ctrl + kółko myszy zapamiętuje powiększenie osobno dla każdej witryny (`site-zoom.json`), a inne karty tej samej strony od razu się dostosowują. Przycisk *Wyczyść* w ustawieniach przywraca domyślne.
- **Więcej wyszukiwarek** — Brave Search, Ecosia, Startpage, Yandex i **własna wyszukiwarka** (adres z `%s`, tylko https).
- **Skróty wyszukiwania** — wpisz skrót i spację na pasku adresu: `yt` YouTube, `wiki` Wikipedia (w języku interfejsu), `gh` GitHub, `maps` Mapy, `tr` Tłumacz, `g` Google, `b` Bing, `d` DuckDuckGo, `br` Brave.
- **Wyczyść dane przeglądania** (Ctrl+Shift+Delete) — zakres: ostatnia godzina, 24 godziny, 7 dni, 4 tygodnie albo od początku; do wyboru historia, lista pobranych, ciasteczka, pamięć podręczna, zapisane hasła i czas na stronach.
- **Poprawki** — nowa karta nie wskakuje już z powrotem do podzielonego widoku, wykres czasu przed ekranem pokazuje krótkie wizyty („<1 min”), Orbit Control pokazuje szacowany RAM każdej karty, tłumaczenia nowych ekranów na angielski, hiszpański, rosyjski i niemiecki.

## Nowe w 0.20

- **Podgląd linku** — Shift+klik otwiera link w pływającym okienku bez tworzenia karty; można go otworzyć w nowej karcie albo w tle.
- **Adresy i autouzupełnianie** — zapisane profile adresowe (szyfrowane DPAPI). Formularz jest wypełniany dopiero po wybraniu profilu w okienku Orbit; pola haseł nie są ruszane.
- **Czas przed ekranem** — dzienne limity dla stron, licznik czasu przy pasku adresu i strona `orbit://screen-time` z wykresem.
- **Orbit Control od nowa** — pasek zużycia RAM, *Zwolnij pamięć*, automatyczne usypianie, miękki i twardy limit pamięci, szacowany RAM każdej karty i wymuszone zamrożenie, które naprawdę zwalnia widok.
- **Lepszy podzielony widok** — wybór karty i układu, układ pionowy lub poziomy, przeciąganie podziału, zamykanie jednej strony, zapamiętanie pary kart.
- **Własny wygląd** — kolor akcentu i tła, zaokrąglenie, kształt kart i paska adresu, czcionka i efekt szkła.
- **Import danych** — nowa strona w trzech krokach: wybór przeglądarki (z prawdziwymi nazwami profili Chrome, Edge, Brave i Firefox), wybór danych (zakładki, historia, sesje, ulubione strony jako skróty) i podsumowanie.
- **Przejrzystsze ustawienia** — kategorie pogrupowane w *Podstawowe*, *Prywatność*, *Wydajność* i *Dane i system*.

## Nowe w 0.19

- **Szukaj w kartach** (Ctrl+Shift+A albo przycisk obok „+”) — okienko z listą otwartych kart. Pisz, aby filtrować po tytule i adresie; strzałki wybierają, Enter przełącza, Shift+Del zamyka kartę.
- **Ukrywanie elementów** — menu ⋯ → *Ukryj element na stronie* albo *Narzędzia twórcy*. Najedź na baner, okienko lub reklamę i kliknij; „Większy obszar ↑” zaznacza element nadrzędny. Ukryte elementy zostają ukryte na tej witrynie (`hidden-elements.json`), a w kłódce witryny można je przywrócić.
- **Tłumaczenie zaznaczenia** — po zaznaczeniu tekstu pojawia się przycisk *Przetłumacz*. Tekst trafia do Google Tłumacza dopiero po kliknięciu; wynik pokazuje się w dymku z przyciskiem *Kopiuj*. Funkcję można wyłączyć w kłódce witryny. Nie działa w oknie prywatnym.
- **Narzędzia twórcy** — pipeta z historią kolorów (HEX/RGB/HSL do skopiowania), linijka (przeciągnij, aby zmierzyć) i podgląd czcionek (najedź na tekst; kliknięcie kopiuje CSS).
- **Notatnik od nowa** — lista z wyszukiwaniem i przypinaniem, edytor z tytułem, autozapisem, licznikiem znaków, dołączaniem bieżącej strony, kopiowaniem i usuwaniem po drugim kliknięciu. Edycja nie zmienia już kolejności notatek, a puste notatki znikają same.
- **Prawdziwy ciemny motyw stron** — zamiast negatywu Orbit przelicza kolory tła, tekstu i ramek. Zdjęcia i filmy zostają nietknięte.
- **Odtwarzacz** — działa ze Spotify i innymi odtwarzaczami opartymi na Media Session: pauza, poprzedni i następny utwór, tytuł i wykonawca w podpowiedzi.
- **Zamrażanie kart** — karty w tle zamrażają się od razu (wcześniej czekały na podgląd, którego niewidoczna karta nie mogła zrobić). Zamrożona karta ma nowy szron i szklaną kartę z przyciskiem *Odmroź*.
- **Orbit Known** — gotowe polecenia: *Podsumuj*, *Najważniejsze*, *Wyjaśnij prościej*, *Przetłumacz*. Prompt jest pisany w języku przeglądarki i sam wpisuje się do pola czatu wybranego dostawcy — wysyłasz go sam.
- **Zbadaj element** — nowy nagłówek panelu z nazwą strony, wyborem elementu, odświeżeniem i zamknięciem.
- **Więcej z przeglądarki** — źródło strony (Ctrl+U), Zapisz stronę jako (Ctrl+S), duplikowanie (Ctrl+Shift+K) i wyciszanie karty (Ctrl+M), menu prawego przycisku w pasku adresu (Wklej i przejdź), Alt+D/F6, Ctrl+PgUp/PgDn.

## Nowe w 0.18

- **Lista podpowiedzi pod paskiem adresu** — podczas pisania pojawia się lista: wyszukiwanie, otwarte karty (przełączenie zamiast duplikatu), zakładki i historia. Strzałki wybierają, Enter otwiera, Esc zamyka.
- **Przywracanie sesji** — Orbit zapisuje otwarte karty w `session.json`. Po uruchomieniu nowa karta pyta „Przywrócić karty z poprzedniej sesji?” → *Przywróć karty* / *Nowa sesja*. Przywrócone karty ładują się dopiero po wybraniu (przypięte zostają przypięte).
- **Kłódka przy adresie** — informacja o szyfrowaniu połączenia oraz uprawnienia witryny (kamera, mikrofon, lokalizacja, powiadomienia, schowek, automatyczne pobieranie, autoodtwarzanie): Pytaj / Zezwalaj / Blokuj. Ustawienia trafiają do profilu WebView2. Przycisk „Usuń ciasteczka i dane witryny”.
- **Kod QR strony** — przycisk w pasku adresu; kod jest generowany lokalnie.
- **Ciemny motyw strony** — przycisk na pasku narzędzi przyciemnia witrynę, która nie ma własnego ciemnego wyglądu. Wybór jest zapamiętywany dla domeny (`dark-sites.json`).
- **Notatki** — nowa ikona na lewym pasku. Notatki zapisują się automatycznie (`notes.json`), można zapisać bieżącą stronę jako notatkę z linkiem.
- **Mini-odtwarzacz** — gdy karta odtwarza dźwięk, na lewym pasku pojawia się jej ikona z przyciskami odtwórz/wstrzymaj i wycisz; kliknięcie ikony przechodzi do karty.
- **Statystyki ochrony** (`orbit://stats`, menu Orbit) — blokady dziś / 7 dni / 30 dni / łącznie, wykres 14 dni, najczęściej blokowane domeny i szacowane oszczędności. Dane w `protection-stats.json`.

## Nowe w 0.17

- **Znajdź na stronie** — Ctrl+F otwiera pasek wyszukiwania w prawym górnym rogu strony. Wszystkie trafienia są podświetlone, licznik pokazuje pozycję, Enter / Shift+Enter albo F3 / Shift+F3 przechodzą między nimi, Esc zamyka. Zaznaczony tekst trafia od razu do pola.
- **Tryb czytania** — F9 lub menu Orbit. Pokazuje sam artykuł bez menu i reklam, z regulacją rozmiaru tekstu i motywem jasnym, sepia lub ciemnym (zapamiętywanym per witryna).
- **Autouzupełnianie adresu** — pasek adresu dopisuje domenę z historii i zakładek (np. `gith` → `github.com/`) i pokazuje tytuł strony. Backspace/Esc cofa podpowiedź, → lub Tab ją przyjmuje. Wyłączone w Incognito i trybie streamera.
- **Skróty**: Ctrl+Shift+T przywraca zamkniętą kartę, Ctrl+1–8 wybiera kartę, Ctrl+9 ostatnią, F11 pełny ekran, Alt+Home strona startowa, Ctrl+E / Ctrl+K pasek adresu.
- Menu Orbit: „Przywróć zamkniętą kartę”, „Znajdź na stronie”, „Tryb czytania”, „Kopiuj adres strony”.
- Poprawka: AltGr (Ctrl+Alt) nie uruchamia już skrótów — wpisywanie „ł”, „ę”, „ć”, „ś” na stronach nie przenosi do paska adresu ani nie otwiera inspektora.
- Usunięto ozdobne hasła i nadmiarowe podpisy (nowa karta, historia, pobrane, zakładki, O przeglądarce, aktualizacje), poprawiono kilkadziesiąt uszkodzonych tłumaczeń.

## Nowe w 0.16

Pierwszy start nowego profilu otwiera pięcioetapowy kreator: język, nazwa profilu, wyszukiwarka, motyw i opcjonalny import. Można wrócić do poprzedniego kroku lub pominąć konfigurację. Dotychczasowe profile zachowują ustawienia i nie dostają intro. Kreator można ponownie otworzyć w Settings → General. Animacje respektują ograniczenie ruchu.

Domyślny język to angielski. Settings → Languages pozwala od razu zmienić interfejs na polski, hiszpański, rosyjski lub niemiecki. Katalogi tłumaczeń są lokalne i nie wysyłają treści stron do usług tłumaczenia. Tytuły stron, nazwy profili, zakładek i wpisywane dane pozostają bez zmian. Zmiana języka natywnych menu witryn wymaga ponownego uruchomienia; systemowe okna zachowują język Windows.

Appearance oddziela schemat kolorów witryn od motywu przeglądarki. Dostępne są systemowy, jasny i ciemny wygląd stron, galeria motywów, logo dopasowane do jasnego/ciemnego interfejsu, niebieskie logo oraz cztery gęstości: automatyczna (standardowa), standardowa, kompaktowa i dotykowa. Incognito zachowuje czarny motyw. Dostarczone przez użytkownika SVG są zachowane w ui/branding, a niebieska ikona aplikacji jest osadzona w EXE.

Ciche, lokalne dźwięki towarzyszą otwieraniu i zamykaniu kart. Można ich posłuchać i wyłączyć je w Appearance. Sam start aplikacji nie odtwarza dźwięku. Na nowej karcie pojawiają się zamykane wskazówki dotyczące domyślnej przeglądarki i przypinania do paska. Przycisk domyślnej przeglądarki rejestruje Orbit dla http/https dla bieżącego użytkownika i otwiera ustawienia Windows; wyboru dokonuje użytkownik. Przypięcie do paska wymaga standardowego menu Windows. Linki przekazane do działającego profilu otwierają się w istniejącym oknie.

orbit://updates pokazuje zainstalowaną wersję, lokalną historię zmian i ręczne sprawdzanie publicznych wydań z https://github.com/tofikdeveloper/OrbitBrowser/releases. Brak opublikowanych wydań jest pokazany wprost. Dostępne wydanie otwiera zatwierdzony adres GitHub; pobranie i instalacja są ręczne. Aktualizator nie wysyła danych przeglądania, nie instaluje plików i nie publikuje repozytorium. Wydania wstępne nie są oferowane.

## Nowe w 0.15

Motywy → Nowe otwiera wbudowaną kolekcję 10 motywów. Kategorie, wyszukiwanie i miniatury pomagają wybrać wygląd; zastosowanie zmienia pasek przeglądarki, paletę i tapetę nowej karty. Dwa motywy mają subtelne animacje, wyłączane przez ustawienie animacji Orbit lub systemowe ograniczenie ruchu. Można przywrócić poprzedni wygląd w bieżącej sesji. Wybrany motyw zapisuje się oddzielnie dla każdego profilu. Galeria nie jest zewnętrznym sklepem, a wszystkie obrazy są lokalne. Incognito zachowuje czarny motyw.

Zwinięta grupa pokazuje kolorowy znacznik, aktywną kartę i licznik pozostałych kart. Najedź na znacznik lub kliknij licznik, aby zobaczyć listę z ikonami stron i przełączyć kartę bez rozwijania całej grupy. Lista pozwala też rozwinąć grupę i ją edytować. Menu ochrony oraz profili ma poprawione marginesy; długa lista profili przewija się między stałym nagłówkiem i przyciskami na dole.

Pełne DevTools aktywnej strony są osadzane po prawej stronie okna Orbit. Działają natywne narzędzia WebView2: Elements, Console, Network i debugger. Separator zmienia szerokość, a zamknięcie przywraca miejsce stronie. F12 / Ctrl+Shift+I przełącza panel; Ctrl+Shift+C wybiera element. Polecenie „Zbadaj” w menu strony także może otworzyć panel. To integracja natywnego okna DevTools, ponieważ WebView2 nie udostępnia publicznego API dokowania. Orbit sprawdza własność procesu i zgodność kontekstu DPI; przy niezgodności pozostawia narzędzia w osobnym oknie i pokazuje komunikat. Nie zmienia konfiguracji DPI innych procesów. Jednocześnie utrzymywany jest najwyżej jeden osadzony inspektor.

Ukryty bufor paneli jest usypiany po 3 sekundach i wznawiany przed otwarciem, bez ponownego ładowania całego interfejsu. Powłoka i panele używają wspólnej witryny zaufanego UI z rozdzielonymi ścieżkami oraz kontrolą IPC. Witryny WWW nadal korzystają z oddzielnego profilu bez uprzywilejowanych poleceń. Ukryte panele społecznościowe dostają polecenie usypiania, jeśli nie odtwarzają dźwięku.

Przy włączonym oszczędzaniu pamięci bezpieczna karta nieużywana przez 5 minut może zwolnić widok WWW. Wybranie jej przywraca stronę z adresu, przez ponowne załadowanie. Pomijane są karty widoczne w podziale, przypięte, chronione, z dźwiękiem, PiP, inspektorem i niewysłanymi formularzami. Nie jest to ograniczenie RAM aktywnej witryny. Testowa zmienna skracająca czas do 2 sekund działa wyłącznie w izolowanym profilu QA.

Pomiary: w dwóch świeżych sesjach na wersję mediana prywatnej pamięci pustego okna wyniosła około 353 MiB w 0.14 i 350 MiB w 0.15. Suma working set wyniosła odpowiednio 478 i 481 MiB. To zbliżone wyniki i mała próba; nie potwierdzają istotnego odchudzenia pustego okna. W osobnym teście zwolnienie karty z dodatkową alokacją 96 MiB zmniejszyło prywatną pamięć całego procesu i jego potomków o około 64 MiB. Uśpiony panel ustawień wznowił się w około 98 ms. Zależności, scenariusze i surowe próbki zawiera raport testów wydania.

[Geckium](https://github.com/angelbruni/Geckium) jest modyfikacją wyglądu Firefoksa, a nie silnikiem stron. [Gecko](https://firefox-source-docs.mozilla.org/overview/gecko.html) to silnik Firefoksa; przejście na niego w Windows wymaga przebudowy przeglądarki i nie gwarantuje mniejszego RAM. Wersja 0.15 nadal korzysta z WebView2/Chromium.

## Poprawki w 0.14

Zrzut obejmuje tylko widoczny obszar strony w Orbit (w podziale — obie strony). Nie odczytuje monitora, pulpitu ani innych aplikacji. Shift+S przyciemnia nieruchomy obraz strony. Przeciągnij zaznaczenie i puść przycisk albo wybierz „Cały widok”. Strona wznawia działanie, krótki biały błysk znika, a miniatura leci do prawego dolnego rogu nad widoczną stroną. Edytor otwiera się dopiero po kliknięciu miniatury. Esc anuluje zaznaczanie. Zatrzymanie i wznowienie skryptów korzysta z protokołu debugowania WebView2, bez przeładowania dokumentu. Zmiana strony lub otwarcie innego panelu anuluje wybór. Treści DRM mogą być niewidoczne na obrazie. Zrzut nie obejmuje części dokumentu poza aktualnym widokiem.

Logo dostarczone przez użytkownika jest w interfejsie oraz ikonie EXE. Usunięto drugi przycisk z ikoną ustawień; „Narzędzia i gesty” pozostają w menu. Menu ma jedną przewijaną listę wewnątrz zaokrąglonej ramki i pasek przewijania dopasowany do motywu. Menu zawiera drukowanie, narzędzia deweloperskie i wybór elementu do zbadania.

F12 lub Ctrl+Shift+I otwiera DevTools aktywnej strony WWW, a Ctrl+Shift+C włącza wybieranie elementu. Zwykły prawy klik na stronie udostępnia standardowe menu WebView2, łącznie z badaniem elementu. Ctrl+P drukuje stronę. Zaufany interfejs Orbit i panele prywatnych danych nie udostępniają DevTools.

Pusty profil nie uruchamia zapasowego widoku rozszerzeń. Widok powstaje dopiero, gdy jest potrzebny; profile z zainstalowanymi dodatkami nadal przygotowują go wcześniej. Zamknięcie edytora zwalnia jego płótno i obrazy, a schowany panel dostaje wskazówkę ograniczenia pamięci. Rzeczywisty RAM nadal zależy od stron, dodatków i WebView2. Skrypt `qa/memory14.cjs` porównuje dwie wersje w nowych, odizolowanych profilach.

Silnik pozostaje WebView2/Chromium. Zastąpienie go Servo lub Gecko wymaga oddzielnego projektu przebudowy integracji stron, profili i rozszerzeń; samo użycie Rusta nie gwarantuje mniejszego RAM. [Servo opisuje servoshell jako przeglądarkę testową](https://book.servo.org/trying/getting-servoshell.html). [Gecko jest silnikiem Firefoksa](https://firefox-source-docs.mozilla.org/overview/gecko.html).

## Nowe w 0.13

Podzielony widok pokazuje dwie rzeczywiste karty WWW równocześnie. Przeciągnij kartę nad lewą lub prawą połowę strony albo użyj przycisku podziału obok adresu. Pasek nad stronami pozwala wybrać aktywną połowę, zamienić strony i zakończyć podział. Separator przeciąga się myszą; po ustawieniu na nim fokusu działają strzałki i Home. Podział ma zakres 25–75%. Karty startowe i zamrożone wymagają najpierw otwarcia/odmrożenia strony. Obie widoczne karty są chronione przed automatycznym usypianiem i usuwaniem widoku pod presją pamięci. Zamknięcie jednej kończy podział.

Zrzuty uruchamia domyślnie Shift+S. W Narzędziach Orbit można wybrać Ctrl+Shift+S albo Alt+Shift+S. Skrót nie działa podczas wpisywania tekstu w polach edytowalnych. W wersji 0.14 przechwytywany jest wyłącznie widok strony w przeglądarce. Wybierz cały widok lub zaznacz fragment. Błysk i animacja prowadzą do miniatury w prawym dolnym rogu. Kliknięcie otwiera edytor z piórem, ramką, strzałką, tekstem, pikselowym zamazaniem i cofaniem. Miniaturę można przesunąć, zamknąć lub poczekać około 7 sekund. Zapis PNG wymaga wybrania pliku w systemowym oknie. Obraz jest lokalny, trzymany w pamięci; nie jest automatycznie wysyłany ani zapisywany. Limit obrazu: 40 mln pikseli i 24 MB PNG. Treści chronione mogą dawać czarne obszary. Animacje respektują ustawienie Orbit i systemowe ograniczenie ruchu.

Gesty rozpoznają fizyczny prawy przycisk myszy w widocznej karcie, tylko gdy Orbit jest na pierwszym planie. Przytrzymaj przycisk i wykonaj wyraźny ruch: L — wstecz, R — dalej, D — nowa karta, UD — odśwież, DR — zamknij, UR — przywróć zamkniętą kartę. Kierunki odpowiadają strzałkom w Narzędziach Orbit. Zwykły prawy klik zachowuje menu strony. Gesty można wyłączyć. Nie dodano kanału uprzywilejowanych poleceń dostępnego witrynom WWW.

Tryb streamera włącza się w menu lub Narzędziach Orbit, a wyłącza także przyciskiem na górnym pasku. Ukrywa adresy, nazwy kart, favicony, skróty, zakładki, nazwy grup i dane profili w interfejsie, zamyka panele osobiste i blokuje ich ponowne pokazanie. Nie usuwa danych profilu. Nie zasłania treści witryn, powiadomień systemowych, dialogów systemowych ani innych aplikacji. Tryb jest przełącznikiem bieżącej sesji; po ponownym uruchomieniu jest wyłączony.

Tłumacz stronę otwiera tłumaczenie publicznego adresu przez Google Translate w tej samej karcie, z przejściem fade i wyborem języka. Kliknięcie „Przetłumacz” przekazuje adres Google. Strony po zalogowaniu, lokalne, Intranet oraz niektóre dynamiczne witryny mogą być niedostępne. Orbit nie przekazuje Google cookies strony źródłowej ani treści jej formularzy. Przycisk „Wróć do oryginału” przywraca pierwotny adres. To integracja strony Google Translate, bez API i bez lokalnego modelu. Dostępność usługi zależy od Google. [Pomoc dostawcy](https://support.google.com/translate/answer/2534559?hl=pl&co=GENIE.Platform%3DDesktop).

Grupy kart: prawy klik na karcie → „Dodaj do grupy kart”. Grupa ma własną nazwę, jeden z sześciu kolorów i licznik. Kliknięcie nagłówka zwija/rozwija grupę; prawy klik pozwala ją edytować, rozgrupować lub zamknąć. Kartę można przeciągnąć na nagłówek istniejącej grupy; przeciąganie na inną kartę zmienia kolejność. Grupy są oddzielne dla profili i zapisywane w `tab-groups.json`. Po restarcie zapisane karty nie uruchamiają widoków WWW do chwili wybrania. Limit: 32 grupy i 256 zapisanych kart. Incognito przechowuje grupy wyłącznie w pamięci swojej sesji.

## Nowe w 0.12

Ikona profilu obok menu otwiera lokalne profile Orbit. Można utworzyć do 20 profili, zmienić nazwę i ikonę bieżącego profilu oraz jego motyw i kolor. Nowy profil otwiera się w osobnym oknie; ponowne otwarcie działającego profilu przywołuje to okno. Profile mają oddzielne cookies, logowania, localStorage, historię, zakładki, ustawienia, rozszerzenia i cache ikon. To profile lokalne, bez konta chmurowego i synchronizacji.

Dotychczasowy profil „Osobisty” zachowuje katalog `%LOCALAPPDATA%\OrbitRust` i swoje dane. Nowe profile są w `Profiles/<UUID>` wewnątrz tego katalogu. `profiles.json` zawiera tylko listę nazw i ikon. Zapis listy jest blokowany na czas aktualizacji, a osobna blokada procesu zapobiega jednoczesnemu zapisywaniu tego samego profilu przez dwa okna. Starsze wersje Orbit nie znają tej blokady — zamknij je przed uruchomieniem nowej. Nie ma funkcji kopiowania ani usuwania profili. Incognito nie udostępnia listy profili.

Karty używają favicon pobieranych przez WebView2, również gdy witryna zmieni ikonę dynamicznie. Skróty, pasek zakładek oraz listy historii i zakładek używają lokalnego cache ikon. Ikony nie są pobierane przez zewnętrzny serwis proxy. Przy nieodwiedzonych skrótach Orbit próbuje bezpośrednio pobrać `/favicon.ico` witryny. Obrazy są sprawdzane, zmniejszane do 64 px i przechowywane oddzielnie w każdym profilu. Nieprawidłowa lub niedostępna ikona daje neutralny symbol strony. W Incognito ikony istnieją wyłącznie w pamięci sesji.

Ochrona YouTube, rewizja 2026-11-25, uzupełnia filtrowanie sieci o usuwanie pól reklamowych ze znanych struktur danych odtwarzacza, odpowiedzi JSON/fetch/XHR i reklamowych wpisów Shorts. Zachowuje pozostałe dane aplikacji, dane filmu, adresy transmisji i stan uprawnień odtwarzania. Ukrywa oznaczone elementy reklamowe i pomija przerwy rozpoznane przez odtwarzacz, w tym oznaczenie SSAP AD. Działa od początku dokumentu oraz po nawigacji wewnątrz YouTube. Wyłączenie reklam albo wyjątek dla witryny wyłącza te poprawki, także po odświeżeniu. Liczniki zmian odtwarzacza są oddzielone od faktycznie zablokowanych żądań sieciowych.

YouTube regularnie zmienia odtwarzacz i dostarczanie reklam. Ta wersja nie gwarantuje zablokowania każdej reklamy we wszystkich wariantach kont i regionów. Reguły odtwarzacza są wbudowane i aktualizowane razem z Orbit. Testy lokalne sprawdzają oczyszczanie danych, zachowanie treści, XHR używany wielokrotnie, dynamiczne reklamy oraz wyłączanie ochrony i wyjątki. Punkty odniesienia dla aktualnych mechanizmów: [reguły YouTube uAssets](https://github.com/uBlockOrigin/uAssets/blob/master/filters/filters.txt), [bieżące poprawki](https://github.com/uBlockOrigin/uAssetsCDN/blob/main/filters/quick-fixes.txt). Kod integracji Orbit jest własną implementacją; nie wbudowano list ani skryptletów uAssets.

## Nowe w 0.11

Gwiazdka oraz Ctrl+D otwierają edytor zakładki z nazwą i folderem. Zapis następuje po zatwierdzeniu; można anulować, zmienić istniejącą zakładkę lub ją usunąć. Opcję pokazywania edytora można wyłączyć. Pasek zakładek pokazuje wpisy z folderu „Pasek zakładek”; pozostałe foldery są w panelu zakładek.

W Ustawienia → Karty i przeglądanie można przełączyć karty poziome na pionowe. Zmienia się położenie listy kart i rzeczywisty rozmiar widoku strony. W tej samej kategorii są Obraz w obrazie i sprawdzanie pisowni. Wskaż odtwarzane wideo i kliknij przycisk „Obraz w obrazie”; polecenie jest też w menu Orbit. PiP wymaga obsługi i zgody witryny. Otwarte PiP chroni cichy film przed zamrożeniem, zwolnieniem i uśpieniem. Można pozostawić je otwarte po zmianie karty lub automatycznie zamykać. Sprawdzanie pisowni używa silnika WebView2 i dostępnych słowników; wyłączenie obejmuje także nowe pola tekstowe, a ponowne włączenie zachowuje jawne wyłączenia witryny. Menu edycji tekstu pod prawym przyciskiem udostępnia korekty silnika.

Orbit Known na lewym pasku otwiera panel z własnym nagłówkiem i wyborem ChatGPT, Claude lub Gemini. Jest to strona wybranego dostawcy, z logowaniem do istniejącego konta i jego funkcjami czatu. To wariant panelu internetowego, bez osobnego API, modelu lokalnego ani własnego serwera czatu. Logowanie wykonuje użytkownik; dostępność i ograniczenia konta zależą od dostawcy. Nie przetestowano logowania do prywatnych kont; testy korzystają z lokalnych atrap stron dostawców.

„Dodaj treść strony” odczytuje do 12 000 znaków widocznego tekstu głównego dokumentu. Pomija pola formularzy, elementy edytowalne i ukryte oraz usuwa parametry i fragment z dołączanego adresu. Pokazuje tekst do przejrzenia i zmiany. „Skopiuj do czatu” umieszcza go w schowku; użytkownik wkleja i wysyła wiadomość samodzielnie. Orbit nie wysyła kontekstu automatycznie, nie czyta ciasteczek ani historii na potrzeby czatu i nie steruje dostawcą przez nieoficjalne API. Strony dostawców nie mają dostępu do IPC Orbit.

Ustawienia → Sterowanie SI pozwalają wybrać dostawcę, zablokować dołączanie treści lub całkowicie ukryć Orbit Known i zamknąć jego widoki. Wyłączenie usuwa przygotowany kontekst z pamięci Orbit. Czat korzysta ze zwykłego profilu stron WWW; zamknięcie panelu nie wylogowuje konta u dostawcy. Funkcja jest niedostępna w Incognito.

## Uruchomienie

Zamknij poprzednie okna Orbit i otwórz `Orbit-Rust.exe`. Wymagany jest WebView2 Runtime. Na komputerze testowym jest już zainstalowany. Jednocześnie korzystaj z jednej wersji na danym profilu.

Wersja 0.13 uruchamia się bez animacji startowej. Interfejs ma prostsze karty, neutralny jasny i ciemny motyw, większe napisy i dyskretne przejścia. Ruch respektuje ustawienie animacji oraz systemowe ograniczenie ruchu.

## Incognito

Menu Orbit → Nowa karta Incognito, Ctrl+Shift+N lub menu karty → Otwórz w Incognito uruchamia osobne prywatne okno. Jest ono osobnym procesem, z nowym katalogiem tymczasowym i profilami WebView2 InPrivate dla interfejsu i stron. Aplikacja sprawdza natywny status InPrivate; przy niepowodzeniu nie otwiera prywatnego widoku. Zwykły profil, historia, zakładki, rozszerzenia, zapisane sesje i wygląd nie są wczytywane do prywatnego okna. Prywatne karty współdzielą wyłącznie dane swojej bieżącej prywatnej sesji. Zapis historii i preferencji jest wyłączony. Import i rozszerzenia nie są dostępne w tym trybie.

Strona początkowa ma oko, napis Orbit Incognito i wyszukiwarkę. Czarny motyw jest niezależny od ustawień zwykłego Orbit. Drobne gwiazdy migoczą w górnym pasku; ograniczenie ruchu wyłącza animację. Zamknięcie prywatnego okna lub jego ostatniej karty kończy prywatną sesję. Zwykłe okno pozostaje otwarte; relacja właściciela okien Windows pozwala do niego wrócić. Katalog tymczasowy jest usuwany po zamknięciu kontrolerów; usuwanie jest ograniczone do konkretnego katalogu OrbitPrivate-UUID w folderze tymczasowym.

Incognito nie zapewnia anonimowości wobec witryn ani dostawcy internetu. Pliki pobrane do folderu Pobrane pozostają na dysku.

## Karty, zamrażanie i szybkie panele

Najechanie na kartę po 400 ms pokazuje tytuł, adres i zapisany podgląd strony. Podglądy są tylko w pamięci (do 32 miniatur po 360 px), bez zapisywania historii obrazów na dysku. Prawy przycisk karty lub Shift+F10 otwiera menu: nowa karta po prawej, odświeżenie, duplikowanie, przypięcie, wyciszenie, zamrażanie, zakładka, przesuwanie, zamykanie i przywracanie zamkniętej karty (do 20 adresów w bieżącej sesji).

„Zamroź stronę” zapisuje ograniczony do 1440 px obraz, sprawdza niewysłane formularze i usuwa kontroler WWW. Skrypty i żądania tej strony ustają. Obraz pokrywa animowany szron: drobne kryształki wyrastają od krawędzi, a strona stopniowo się rozmywa. Na środku jest sam napis i niewielki przycisk odmrożenia, bez osobnego boksu. Rysowanie kończy się po około 1,4 s i nie ma ciągłej pętli animacji. Obraz ze szronem i przycisk „Odmroź stronę” zostają w interfejsie. Odmrożenie wczytuje adres ponownie, z krótkim przejściem. Stan JavaScript, formularze i pozycja przewijania nie są przywracane ze zrzutu. Orbit zachowuje karty z niewysłanym formularzem, odtwarzaniem dźwięku, ochroną lub aktywnym pobieraniem. Nowa karta nie ma osobnego kontrolera, więc nie wymaga zamrażania. Obraz, interfejs i wspólne procesy silnika nadal używają pamięci; zamrożenie nie oznacza zerowego RAM całej przeglądarki.

Jeden ukryty widok interfejsu pozostaje gotowy do otwarcia. Ustawienia, rozszerzenia i inne panele przełączają sekcje bez przeładowania dokumentu ani tworzenia kontrolera. Pierwsze przygotowanie następuje podczas startu. Otwarcie nie czeka na setTimeout ani requestAnimationFrame w ukrytym widoku: tło WebView2 może ograniczać takie liczniki do sekund. Gotowość jest potwierdzana bezpośrednio po aktualizacji DOM i układu. Interfejs otrzymuje tylko dane potrzebne w danym panelu, zamiast całej historii i zakładek przy każdym kliknięciu. Pomiar qa/perf-native.cjs działa bez podłączonego debuggera i obejmuje również profil z 10 000 wpisów historii i 5 000 zakładek. Panel dodatku ma osobny izolowany widok treści rozszerzenia. Jego kontroler jest przygotowany z wyprzedzeniem i używany ponownie; po otwarciu jest od razu widoczny, więc inicjalizacja skryptów dodatku nie zależy od ograniczeń ukrytego widoku. Sam dodatek jest wczytywany ponownie przy otwarciu, aby nie pokazywać nieaktualnego stanu.

Okno można rozciągać za wszystkie cztery krawędzie i rogi. Ctrl+scroll powiększa stronę; nad interfejsem Orbit również steruje zoomem aktywnej strony. Same paski przeglądarki zachowują rozmiar.

## Skróty i wygląd

Nowa karta ma przycisk „Dodaj skrót”. Skróty można edytować, usuwać, otwierać w nowej karcie i przestawiać przez przeciąganie albo menu przesuwania. Maksymalnie 32 wpisy; wybór 1–4 wierszy steruje liczbą widocznych skrótów. Dane i kolejność pozostają w profilu.

„Dostosuj” na nowej karcie lub przycisk wyglądu na lewym pasku otwiera panel po prawej. Panel ma własny układ z miniaturą okna i prostokątnymi próbkami kolorów. „Wybierz własny obraz” otwiera systemowy wybór pliku. PNG, JPEG i WebP są dekodowane z limitami 24 MB, 12 000 px i 128 MB pamięci dekodera, pomniejszane do 2560 px i kopiowane jako JPEG do profilu; oryginał pozostaje bez zmian. SVG i inne dokumenty są odrzucane. Tapeta działa po restarcie i nie jest wysyłana do sieci. Sześć palet zmienia paski, panele, ustawienia i pozostały interfejs w jasnym lub ciemnym motywie. Tapeta jest niezależna: bez tapety, trzy jednolite kolory albo cztery fotografie astronomiczne. Zdjęcia są wbudowane lokalnie; ustawienie tapety nie wysyła żądań do NASA. Kliknięcie podpisu zdjęcia otwiera jego stronę źródłową.

Źródła i kredyty fotografii: ui/wallpapers/CREDITS.md oraz THIRD-PARTY-NOTICES.txt. Ustawienia i Control mają prostszy, płaski układ. Panele zaczynają ukryte, dostają kolor tła i początkowy motyw przed renderowaniem i są pokazywane po zastosowaniu stanu i stylów. Ukryte widoki nie czekają wyłącznie na requestAnimationFrame, który może być zatrzymany przez WebView2.

## Ochrona reklam i trackerów

Ikona tarczy na górnym pasku otwiera panel ochrony. Pokazuje faktycznie zablokowane żądania, ich domeny oraz osobne przełączniki reklam i trackerów. Można wstrzymać ochronę dla aktualnej domeny i odświeżyć stronę. Ustawienia i wyjątki zachowują się po restarcie.

Żądania są filtrowane lokalnie przez silnik adblock-rust z regułami sieciowymi EasyList i EasyPrivacy. Filtry działają przed pierwszym wczytaniem strony, także dla kart i paneli sociali. Lokalny interfejs Orbit jest pomijany. Liczniki dotyczą bieżącej karty i są zerowane przy nawigacji. Listy są wbudowane w tę wersję; nie ma jeszcze automatycznego aktualizowania list ani ogólnego silnika filtrów kosmetycznych i skryptletów. YouTube ma opisaną wyżej dedykowaną ochronę odtwarzacza.

EasyList i EasyPrivacy: The EasyList authors, https://easylist.to/ — wykorzystano na licencji CC BY-SA 3.0 Unported. Oryginalne migawki i licencję zawiera katalog filters/ w kodzie źródłowym.

## Pobieranie

Pobieranie otwiera dolny pasek z nazwą, rozmiarem, rzeczywistym postępem i anulowaniem. Podczas aktywnego transferu strona otrzymuje miękką, zanikającą do środka poświatę gradientową. Nie zwęża ona widoku ani nie tworzy ostrej ramki. Efekt gaśnie po zakończeniu. Pasek można schować lub przejść do pełnej listy pobranych. Zapis nie zastępuje strony ekranem błędu. Istniejący plik o tej samej nazwie otrzymuje kolejny numer.

## Panele przeglądarki

**Control, historia i zakładki** wysuwają się z lewego paska obok bieżącej strony. Nie otwiera nowej karty i nie zmienia jej adresu. Ponowne kliknięcie ikony lub przycisku zamknięcia chowa panel. Historia ma wyszukiwanie i podział na dni, zakładki — wyszukiwanie i zwijane foldery.

Ustawienia mają nawigację po kategoriach i wyszukiwanie; pobrane, menedżer rozszerzeń, import i informacje o aplikacji są osobnymi widokami interfejsu. Menu trzech kresek otwiera własny panel Orbit z poleceniami, powiększeniem i pełnym ekranem. Nie zajmują miejsca na pasku kart. Zamknięcie widoku przywraca bieżącą stronę. Interfejs tych widoków korzysta z lokalnego WebView2, podobnie jak inne elementy aplikacji; nie jest natywnym formularzem WinUI.

Adresy `orbit://control`, `orbit://settings`, `orbit://history`, `orbit://downloads`, `orbit://bookmarks`, `orbit://extensions`, `orbit://about` i `orbit://urls` pozostają skrótami otwierającymi odpowiedni panel. Obsługiwane są też aliasy `chrome://settings`, `chrome://history`, `chrome://downloads` i `chrome://extensions`.

## Twardy limit RAM i limit CPU

Limit RAM jest egzekwowany przez Windows Job Object dla grupy procesów Orbit i WebView2. Ogranicza sumę **przydzielonej pamięci (commit)**. Windows odrzuca nowe przydziały przekraczające limit. To mechanizm systemowy, niezależny od automatycznego zwalniania kart. Panel potwierdza konfigurację odczytem z Windows.

Limit nie oznacza identycznej liczby pamięci rezydentnej w Menedżerze zadań: mapowane pliki, współdzielone biblioteki i pamięć prywatna są rozliczane inaczej. Główny licznik oraz pasek boczny pokazują sumę pamięci fizycznej (Working Set) procesów Orbit i WebView2. Dopisek panelu pokazuje przydzieloną pamięć prywatną. Procesy są zbierane zarówno z API WebView2, jak i nadrzędnej grupy Windows Job Object, obejmującej zagnieżdżone piaskownice. Niepełny pomiar jest oznaczony i nie udaje zużycia samego procesu głównego. Współdzielone strony w sumie rezydentnej mogą być liczone wielokrotnie.

Zakres suwaka RAM: 512 MiB–8 GiB. Zmniejszenie limitu poniżej aktualnego przydziału z rezerwą 32 MiB jest odrzucane, a panel podaje powód. Zbyt niski limit może zatrzymać kartę lub aplikację. Po przekroczeniu 85% wybranej wartości dodatkowo zwalniamy bezpieczne karty w tle. Bieżąca karta, ochrona, dźwięk, rozpoznane niewysłane formularze i aktywne pobieranie blokują automatyczne zwalnianie odpowiedniej karty. Złożone edytory mogą wymagać ręcznej ochrony.

Limit CPU jest systemowym limitem grupy procesów. Procent odnosi się do mocy całego procesora. Niska wartość spowalnia także interfejs i komunikatory. „Wyłącz limity” usuwa obydwa ograniczenia. Błąd Windows jest pokazywany zamiast pozornego potwierdzenia.

Dokumentacja mechanizmu: https://learn.microsoft.com/windows/win32/api/winnt/ns-winnt-jobobject_basic_limit_information

## Mniejsze zużycie pamięci

- Nowa karta korzysta z istniejącego widoku interfejsu. Kolejne puste karty nie tworzą kolejnych WebView2.
- Widok ustawień lub Control istnieje tylko podczas otwarcia; zamknięcie zwalnia jego WebView2.
- Ukryte karty i komunikatory korzystają z trybu niskiego zużycia pamięci WebView2.
- Karty w tle są automatycznie usypiane po około dwóch minutach. Ręczne uśpienie działa także przy wyłączonej automatyce.
- Menedżer kart pozwala chronić, uśpić, zwolnić i zamknąć kartę. Uśpienie zachowuje dokument; zwolnienie zachowuje adres i wczytuje stronę ponownie po powrocie.

## Rozszerzenia

Otwórz ikonę puzzla na górnym pasku, następnie „Zarządzaj rozszerzeniami”. Wklej link z Chrome Web Store lub identyfikator dodatku, kliknij „Pobierz ze sklepu”, sprawdź uprawnienia i wybierz „Dodaj rozszerzenie”. Na stronie konkretnego dodatku w sklepie górny pasek pokazuje także przycisk „Dodaj do Orbit”.

Orbit pobiera paczkę z oficjalnego serwera aktualizacji Google przez HTTPS, sprawdza podpis CRX3 i zgodność identyfikatora, następnie rozpakowuje ją do swojego profilu. Paczka jest sprawdzana pod kątem wyjścia ścieżek poza katalog i limitów rozmiaru. Podpisana tożsamość jest zachowana w manifeście, dzięki czemu dodatek otrzymuje oryginalny identyfikator sklepu.

Możesz także użyć „Wczytaj rozpakowane” i wskazać własny folder z manifest.json. Tego folderu nie przenoś ani nie zmieniaj po instalacji. Pobranymi ze sklepu plikami w profilu zarządza Orbit. Dodatki można włączać, wyłączać i usuwać; stan zachowuje się po restarcie. Nie ma jeszcze automatycznego aktualizowania rozszerzeń — ponowny import tego samego dodatku instaluje jego nową paczkę.

Rozszerzenia korzystają z API WebView2. Niektóre API interfejsu Chrome mogą być niedostępne, więc nie każdy dodatek będzie w pełni zgodny. Testy obejmują rzeczywistą instalację Dark Reader ze sklepu i działanie jego stylów na stronie WWW. Rozszerzenia i strony WWW działają na oddzielnym profilu od ustawień Orbit.

API: https://learn.microsoft.com/microsoft-edge/webview2/reference/win32/icorewebview2profile7
Format CRX3: https://chromium.googlesource.com/chromium/src/+/main/components/crx_file/crx3.proto

Panel dodatku zamyka się ponownym kliknięciem tej samej ikony, przyciskiem X w jego własnym nagłówku, Escape albo kliknięciem strony poza panelem. Nagłówek jest osobnym widokiem interfejsu nad stroną WWW, więc zawartość strony go nie przykrywa. Włączanie i wyłączanie pobiera aktualny uchwyt rozszerzenia z profilu; nie opiera się na uchwycie zwolnionym podczas zamykania panelu.

Ikona puzzla pokazuje listę zainstalowanych dodatków. Pinezka przypina lub odpina ikonę na pasku. Przypięcia i lista wracają po ponownym uruchomieniu. Kliknięcie ikony otwiera prawdziwy panel zadeklarowany w default_popup (lub opcje dodatku), na tym samym profilu WWW, bez mostka IPC Orbit. Dodatki bez własnego panelu pozostają widoczne w menedżerze. Nie są emulowane brakujące API Chrome, dynamiczne badge ani akcje onClicked bez default_popup. Importowane ze sklepu dodatki 0.6 odzyskują metadane z istniejących manifestów.

## Import danych

Menu trzech kresek → „Importuj dane” lub Ustawienia → Import danych. Przycisk „Przenieś dostępne dane” wykonuje import wybranego profilu jednym kliknięciem. „Wybierz dane…” zachowuje wybór zakładek/historii i podgląd. Orbit wykrywa standardowe lokalne profile Chrome, Edge, Brave, Opery, Opery GX i Firefoksa. Wybierz profil oraz zakładki/historię, sprawdź podgląd i kliknij „Importuj dane”. Można też wskazać wyeksportowany plik zakładek HTML. Import zachowuje istniejące wpisy i pomija duplikaty; źródłowe profile są odczytywane, bez modyfikacji. Jeśli baza jest zablokowana, zamknij źródłową przeglądarkę i ponów próbę.

Import obejmuje do 5000 zakładek oraz 5000 ostatnich adresów z historią na profil; Orbit zachowuje do 10000 wpisów historii. Rozpoznawane foldery zakładek są zachowane jako grupy. Import jednym kliknięciem obejmuje także dostępne, niezaszyfrowane dane sesji witryn. Odczytuje zwykły profil Firefox z cookies.sqlite (bez prywatnych/kontenerowych partycji) oraz niezaszyfrowane wpisy Chromium. Zachowuje domenę, ścieżkę, termin ważności, Secure, HttpOnly i SameSite przez CookieManager profilu OrbitWeb. Wartości cookies nie trafiają do stanu interfejsu ani raportów.

Chronione sesje Chromium, m.in. App-Bound Encryption, są pomijane i wymieniane w wyniku importu. Import nie omija zabezpieczeń źródłowej przeglądarki. Nie przenosi zapisanych haseł, kont synchronizacji, danych lokalnego storage, rozszerzeń ani urządzeniowych kluczy sesji. Nie można zagwarantować zachowania zalogowania: witryna może wymagać ponownej autoryzacji. Dokumentacja Chrome: https://security.googleblog.com/2024/07/improving-security-of-chrome-cookies-on.html

## Sociale

Messenger, Discord, WhatsApp i Telegram otwierają się na żądanie w panelu po lewej. Ukrycie zachowuje treść, a „Zwolnij panel” usuwa widok. Ciasteczka pozostają w profilu. Możesz dodać do ośmiu własnych skrótów HTTPS. Logowanie wykonujesz samodzielnie; program nie automatyzuje kont ani wysyłania wiadomości.

## Profil i ograniczenia

Ustawienia, zakładki, historia i lista pobranych pozostają w `%LOCALAPPDATA%\OrbitRust`. Wersje 0.5–0.15 współdzielą podkatalog silnika `WebView2-Orbit` oraz oddzielnych profili WWW i interfejsu. Sesje witryn z wersji 0.4 i starszych nie są importowane, więc może być potrzebne ponowne logowanie. Poprzedni profil pozostaje na dysku.

To prototyp bez synchronizacji, menedżera haseł, automatycznej instalacji aktualizacji aplikacji i przywracania kart po restarcie. Aktualizacje silnika obsługuje WebView2. Kamera, mikrofon i lokalizacja pozostają wyłączone. EXE nie jest podpisany cyfrowo.

## Budowanie i testy

Windows x64, Rust stable MSVC, Visual Studio C++ Build Tools i Windows SDK:

```powershell
cargo build --release --locked
cargo test --locked
npm.cmd ci
npm.cmd run test:ui
```

Testy interfejsu wymagają Node.js i `rustc` w PATH. Gotowy program ich nie potrzebuje. Testy tworzą osobne profile, lokalny serwer i prosty lokalny dodatek. Nie logują się do sociali. Kompilują `qa/ram-probe.rs`, który próbuje przydzielić 512 MiB w testowej grupie procesów, bez dotykania fizycznych stron pamięci. Sprawdzają odrzucenie przy aktywnym limicie i sukces po jego wyłączeniu. Raporty zapisują w `work/panels-tests.json`, `work/features-tests.json` i `work/workspace-tests.json`. Nowe scenariusze sprawdzają menu, kategorie ustawień, import Chromium/Firefox/HTML, działające panele rozszerzeń, przypinanie i pamięć po przydziale 96 MiB. Test importu używa lokalnych fixture i wymaga Python 3. Dodatkowy raport work/personal-tests.json obejmuje skróty (w tym drag and drop), palety i rzeczywiste ładowanie tapet w powłoce, gotowość paneli, wielokrotne przełączanie i zamykanie dodatku oraz lokalną sesję testową z zachowaniem HttpOnly. Nie kopiuje rzeczywistych kont użytkownika. Testy nowych funkcji sprawdzają blokadę na lokalnym serwerze, wyjątek i przełączniki ochrony, prawdziwy transfer pliku oraz import i działanie Dark Reader. Test sklepu wymaga połączenia z internetem.

Raport `work/known-layout-tests.json` obejmuje edytor zakładek, układ pionowy, natywne PiP, pisownię, izolację stron dostawców i świadome dołączanie kontekstu. Test `qa/incognito.cjs` sprawdza odrębne sesje i blokadę Known w oknie prywatnym. `qa/perf-native.cjs` mierzy panele bez debuggera, a `qa/popup-speed.cjs` sprawdza kontroler i timery rozszerzenia.

Dodatkowe testy `qa/profiles-favicons.cjs` sprawdzają izolację dwóch rzeczywistych profili, oddzielne rozszerzenia, odtwarzanie sesji po restarcie, blokadę drugiego procesu, edycję i ikony. `qa/youtube.cjs` używa lokalnych atrap odpowiedzi YouTube do sprawdzenia mechanizmów odtwarzacza.

`qa/revisions14.cjs` sprawdza zrzut samej strony, zatrzymanie żądań podczas wyboru, zachowanie szkicu po wznowieniu, obie strony podzielonego widoku, nowe karty, błysk, edytor, anulowanie podczas nawigacji, prywatność obrazu, pojedyncze ustawienia oraz przewijanie menu w małym oknie. Wydanie 0.15 sprawdzono w 27 testach Rust i 130 scenariuszach interfejsu/integracji. Kontrola wizualna obejmuje rzeczywiste okno Windows, motywy, grupy i pełne DevTools. Nowe testy są w `qa/features15.cjs`, `qa/devtools15.cjs` oraz `qa/memory-saver15.cjs`.

`npm.cmd run benchmark:memory` porównuje 0.14 i 0.15 bez debuggera w nowych profilach, po dwie sesje na wersję. Wymaga PowerShell 7 (`pwsh.exe`) oraz EXE 0.14 w ścieżce wskazanej w `qa/memory15.cjs`. Wyniki z początku tego dokumentu dotyczą tego komputera i opisanej pustej karty, a nie użycia z dowolnymi witrynami.

Testy 0.16 obejmują nowy profil i migrację starego, pięć języków bez zmiany danych użytkownika, rzeczywiste wymiary gęstości interfejsu, natywny schemat witryn, wyłączanie dźwięków, przekazywanie adresów między procesami oraz odpowiedzi lokalnego serwera aktualizacji. Używają wyłącznie izolowanych profili. HTTPS GitHub sprawdzono osobno na rzeczywistym kanale wydań.

Polecenie `npm.cmd run build:locales` jest opcjonalnym narzędziem deweloperskim: odtwarza katalogi z tekstów interfejsu przez publiczną usługę tłumaczenia Google i wymaga sieci oraz Python 3. Nie jest uruchamiane przez aplikację ani standardowy build. Gotowe katalogi są w ui/locales16.js.

`ORBIT_RUST_EXE` pozwala wskazać skopiowane EXE. `ORBIT_TEST_DATA`, `ORBIT_TEST_DOWNLOAD_DIR`, `ORBIT_TEST_JOB_NAME`, `ORBIT_TEST_IMPORT_ROOT` i `ORBIT_TEST_SLEEP_SECONDS` służą tylko do izolowanych testów. `ORBIT_TEST_IDLE_DISCARD_SECONDS` zmienia czas zwalniania karty wyłącznie razem z `ORBIT_TEST_DATA`. `ORBIT_TEST_CAPTURE_EFFECT_MS` wydłuża wyłącznie fazę podglądu animacji w izolowanym profilu testowym (650–4000 ms); normalna animacja ma 650 ms. Podczas zwykłego uruchamiania nie ustawiaj zmiennych testowych.
