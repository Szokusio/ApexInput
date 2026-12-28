# ApexInput · Instrukcja obsługi

[Wróć do README](../README_PL.md) · [English](guide-en.md)

[Kalibracja](#pierwsza-kalibracja) · [Obrót](#obrót-kierownicy) · [Filtry](#filtrowanie-skrętu-w-linuksie-120) · [Wirtualna kierownica](#wirtualna-kierownica) · [Profile](#profile-i-ustawienia) · [Dostęp](#dostęp)

## Windows x64 · Preview 1 (eksperymentalna)

Pobierz [ApexInput-Windows-x64-Preview-1.exe](https://github.com/Szokusio/ApexInput/releases/download/windows-v1.0.3-preview.1/ApexInput-Windows-x64-Preview-1.exe) i uruchom bez instalacji. Plik nie ma podpisu cyfrowego. To wydanie testowe, jeszcze niesprawdzone na fizycznym komputerze z Windows i kierownicą.

1. Wybierz kontroler wykryty przez Windows. Porusz osią i obserwuj odczyt, żeby ją rozpoznać. Przyciski i krzyżaki POV widać pod osiami.
2. Przy najniższym odczycie kliknij **Min**, przy najwyższym **Max**. Dla kierownicy ustaw koło na wprost i kliknij **Środek**. Dla pedału zaznacz **Pedał** i w razie potrzeby **Odwróć**.
3. Dobierz martwą strefę. **Reset** przywraca ustawienia jednej osi. Aplikacja zapamiętuje kalibrację urządzeń, wybór kontrolera i język.

**Zmiany dotyczą tylko podglądu.** Gry nadal dostają oryginalny sygnał. Windows Preview nie obsługuje wirtualnego wyjścia, trybu wyłącznego ani profili gier. Do kompilacji ze źródeł na Windows użyj Rust MSVC i narzędzi kompilacji C++, a następnie wykonaj `cargo build --release --locked`.

## Linux · ApexInput 1.2.0

Aby uruchomić tę wersję z repozytorium, użyj `cargo build --release --locked`, a następnie `./target/release/apexinput --show`. Jeśli starsza wersja nadal działa w zasobniku, zamknij ją po grze.

W **Urządzeniach** wybierz kontroler. **Pulpit** pokazuje aktywny profil i bieżące odczyty. Dla kierownicy możesz stąd otworzyć kalibrację każdej osi lub włączyć wyjście. W nagłówku widać stan wyjścia i **STOP awaryjny**. W małym oknie najedź na ikonę w bocznym menu, aby wyświetlić nazwę widoku.

## Obrót kierownicy

1. W **Kalibracji** zapisz oba krańce i środek skrętu. W **Reakcja osi → Kierownica** sprawdź **Obrót fizyczny**, czyli pełny kąt od oporu do oporu.
2. Nowa, rozpoznana kierownica zaczyna w trybie **Auto**. Automatyczne wykrywanie jest eksperymentalne. ApexInput odczytuje bieżącą wartość `range` z sysfs urządzenia HID, jeśli sterownik ją udostępnia. Zmiana wykryta w trakcie pracy czeka na zwolnienie przycisków i neutralne osie. Brak danych pozostawia wartość z profilu. Początkowe 900° to założenie. Sam zakres liczb evdev nie określa kąta.
3. Ręcznie wybierz **90°, 180°, 270°, 360°, 540°, 720°, 900°, 1080°** lub **Własny** i wpisz 1–2520°. Edycja liczby wyłącza Auto. Starsze profile zachowują zapisane kąty w trybie ręcznym.
4. **Zakres wirtualny** można zawęzić do części fizycznego obrotu. Przy 900° fizycznie i 450° wirtualnie liniowe mapowanie bez filtrów osiąga pełny sygnał przy ±225°. Przycisk **1 : 1** zrównuje zakresy. Zmiana zakresu wirtualnego zachowuje kalibrację. Przy zmianie fizycznego zakresu program zachowuje proporcję 1 : 1 lub ogranicza węższy zakres do dostępnego obrotu.

Rysunek na pulpicie pokazuje szacowany kąt po filtracji. Poniżej sprawdzisz wynik mapowania w stopniach i procentach. Oba zakresy i wybór Auto zapisują się w profilu. Aplikacja nie przestawia ograniczników ani nie zapisuje ustawień do kierownicy. Kalibracja nie zwiększa rozdzielczości czujnika.

## Uruchomienie AppImage na x86_64

Poniższy przykład dotyczy obrazu 1.2.0. Dopasuj nazwę do pobranego lub lokalnie zbudowanego pliku i uruchom go jako zwykły użytkownik.

```sh
chmod +x apexinput-1.2.0-x86_64.AppImage
./apexinput-1.2.0-x86_64.AppImage --show
```

Jeśli korzystasz ze starszego Szokusio Wheel Control Center, po grze zamknij je także w zasobniku. ApexInput korzysta z tych samych profili i zachowuje nazwę **SWCC Virtual Wheel** w grach.

## Personalizacja i kontrolery

W **Personalizacja → Pad** program dobiera rysunek automatycznie. Możesz też wybrać DualShock 4, DualSense, Xbox 360, Xbox One, Xbox Series X/S lub wariant uniwersalny. Wybór zmienia tylko wygląd. Wektorowe rysunki działają offline i zastępują zdjęcia z wersji 1.0.3. [Archiwalne zdjęcia i licencje](../assets/pads/credits.txt) są też opisane w **O programie → Źródła zdjęć i licencje**. Archiwalne podglądy [DualSense](DualSense.png) i [Xbox](Xbox.png) wykorzystują zdjęcia [Chrisa Woodricha](https://commons.wikimedia.org/wiki/File:Playstation_5_DualSense_controller_in_Midnight_Black%2C_2026-02-07_%28front%29.jpg) i [uKER](https://commons.wikimedia.org/wiki/File:Xbox_Series_Controller_Carbon_Black.jpg) na licencji [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).

Domyślny motyw Original zachowuje ciemną paletę. Do wyboru są również Midnight, AMOLED, Cyberpunk, Racing Red, Emerald, Arctic oraz Custom.

- **Kolory i HEX** udostępnia próbnik i pola `#RRGGBB`. Edycja tworzy wariant Custom. Ustawienia obejmują tło, panele, karty, tekst, akcent, obramowania, przyciski, wskaźniki, paski pedałów, wykresy i kolory wizualizacji.
- **Kierownica** pozwala wybrać Classic, Sport, Formula, Drift, Truck lub Minimal. Logo podaj jako ścieżkę do lokalnego PNG o rozmiarze do 4 MiB i wymiarach do 2048 × 2048 px. Po podmianie pliku kliknij **Wczytaj ponownie**. Gdy plik jest niedostępny, działa standardowa wizualizacja. Przy zerze znacznik jest na godzinie 12. Obrót grafiki nie zmienia kalibracji, odczytów ani wyjścia.
- **Pad** udostępnia style Classic, Modern i Minimal. Po wybraniu pada podgląd pokazuje dane z urządzenia. Można ukryć etykiety i liczby.
- **Układ pulpitu** pozwala zmieniać kolejność paneli strzałkami, ukrywać je, włączyć widok kompaktowy i ograniczać wyświetlane dane. Skala wynosi 75–150%. Można niezależnie wyłączyć przejścia, animacje przycisków i podświetleń lub wszystkie animacje naraz.
- **Domyślny układ** resetuje rozmieszczenie i skalę. **Przywróć wygląd** resetuje całą personalizację. Eksport motywu JSON wymaga nowej ścieżki. Motyw zawiera ustawienia wizualizacji i ścieżkę logo, bez obrazu PNG, nazw urządzeń i kalibracji. Przenosząc motyw na inny komputer, skopiuj też plik logo.

### Wybór urządzenia

W widoku **Urządzenia** wyszukaj kontroler po nazwie, producencie, magistrali lub VID:PID. Filtr ogranicza listę do wybranego typu. Naciśnij **Konfiguruj**, wróć do **Urządzeń** i otwórz **Szczegóły i nazwa**, aby nadać własną nazwę i sprawdzić osie. Ustawienia wyglądu, nazwy oraz ostatni wybór są zapisywane osobno od parametrów osi w tym samym pliku konfiguracji. Powiadomienia o zmianach połączenia pojawiają się w oknie. Odłączenie nie przełącza użytkownika na inny kontroler.

Rozpoznawanie łączy kod producenta i produktu, nazwę, możliwości evdev oraz dane udev i sysfs. Obejmuje rodziny DualShock, DualSense i Xbox oraz ogólne pady, kierownice, pedały, skrzynie, hamulce ręczne i joysticki. Wspólny identyfikator 0079:1864 nie potwierdza samodzielnie modelu GT900. Przy braku wystarczających danych program pozostawia nazwę sterownika. Lista grupuje interfejsy według fizycznego rodzica i identyfikatorów. Czujniki ruchu, gniazda słuchawkowe i panele dotykowe nie mają własnych kart gamepadów. Dane baterii i ładowania są wyświetlane tylko wtedy, gdy udostępnia je system. Zmiana portu, trybu lub transportu USB/Bluetooth może oznaczać osobny profil.

### Kalibracja i test gamepada

**Korekty gamepada działają tylko w podglądzie ApexInput.** Rozpoznane pady są wykluczone z Virtual Wheel, także jako dodatkowe źródła. Program nie ustawia dla nich EVIOCGRAB ani nie zmienia konfiguracji Steam Input.

1. Wybierz pad i otwórz **Test pada**. Jeśli osie mają nietypowe kody, użyj **Przypisanie osi pada** i ustaw LX, LY, RX, RY, LT i RT. Trigger cyfrowy daje tylko stany zwolniony i wciśnięty.
2. Puść drążki i ustaw osobno środek każdego analoga. Włącz kompensację dryfu. Dobierz radialną i zewnętrzną strefę martwą, próg Anti-Jitter, czułość, wykładnik oraz odwrócenie osi. Dla triggerów zapisz osobno minimum i maksimum.
3. Wyczyść pomiary bez zmiany profilu, wykonaj pełne okręgi i wciśnij triggery. Obręcz pokazuje surową pozycję, punkt w kolorze akcentu oznacza pozycję po korektach. Historia obejmuje do 160 zmian na drążek. Maksima czterech kierunków są liczone z surowych próbek w wątku wejścia.
4. Ustawienia trafiają do bieżącego profilu pada. Starsze profile bez tej sekcji dostają domyślne parametry podglądu. Dostęp do panelu dotykowego Sony zależy od zgodnego węzła evdev, uprawnień i obsługi ABS_X/Y. Widok pokazuje pojedynczy kontakt i klik, jeśli są dostępne.

W **Diagnostyce** pada znajdziesz informacje o połączeniu, sterowniku i surowych wartościach osi.

## Filtrowanie skrętu w Linuksie 1.2.0

Otwórz **Filtry wejścia → Zaawansowane filtrowanie skrętu** i wybierz tryb dla profilu urządzenia.

- **Balanced** jest domyślny w nowych profilach. Przy skali int16 strefa środka wynosi 64 kroki. Po skręcie sygnał wraca do zera przy 32 krokach i pozostaje tam do przekroczenia 64. Progi skalują się względem obu stron skalibrowanego środka.
- **Precyzja** zwiększa progi do 48 i 96 oraz wzmacnia wygładzanie. **Surowe wejście** wyłącza filtry skrętu. Kalibracja i mapowanie pozostają aktywne.
- **Klasyczny** zachowuje wcześniejsze ustawienia, w tym progi w stopniach, korektę środka i interpolację po mapowaniu. Starsze profile otwierają się w tym trybie.

W trybie zaawansowanym szybkość skrętu zmniejsza siłę wygładzania. Odrzucanie skoków czeka na potwierdzenie dużego skoku przez kolejny ruch lub ponowny odczyt po co najmniej 5 ms. Może to opóźnić początek gwałtownego skrętu. Filtr nie zwiększa rozdzielczości czujnika.

Ustaw koło na środku i wybierz **Kalibruj szum**. Przez 4 s nie dotykaj kierownicy. Program odrzuca zbyt duży rozstęp lub przesunięcie. Sprawdź wynik i wybierz **Zastosuj pomiar**, żeby zapisać środek i progi. Podczas jazdy środek pozostaje stały.

W **Diagnostyce** wykres zachowuje skrajne wartości z każdej paczki zdarzeń evdev. Drgania to różnica maksimum i minimum z ostatnich 4 s, przeliczona na szacowane stopnie. Odczytuj ją na postoju. Błąd środka pokazuje bieżące odchylenie przed i po filtracji. Kreska przy uinput oznacza brak aktywnego raportu. Dla podanej sekwencji od −22 do +45 test Balanced przy 270° i 900° daje zero na każdym kroku ABS_X.

## Płynny skręt i łączenie urządzeń

W trybie **Klasyczny** zacznij od **Balanced 12 ms** w sekcji wygładzania. Osobny wybór Anti-Jitter steruje tłumieniem drgań. Wygładzanie jest domyślnie wyłączone, także po wczytaniu starszego profilu. Dla każdej osi wybierz OFF, Low (6 ms), Balanced (12 ms), Strong (25 ms) lub ustaw 0–50 ms. Na wykresie przeciągnij krzywą między środkiem a krańcem, aby dopasować wykładnik.

Po kalibracji, stabilizacji i mapowaniu wątek wejścia interpoluje zmiany wyjścia. Budzi się co około 2 ms tylko podczas przejścia. Szybki ruch skraca czas przejścia. Zero, zmiana znaku i szybka kontra przechodzą od razu. Wygładzanie dodaje opóźnienie i nie zwiększa rozdzielczości czujnika. Dokładne odstępy zależą od planisty systemu. Porównaj surowy szacowany kąt z podglądem po mapowaniu. Wykresy zapisują stan przy odczycie wejścia, a dziennik uinput uwzględnia również wysłane kroki pośrednie. Test spoczynku porównuje stabilizację bez interpolacji.

1. Wybierz pedały w widoku **Urządzenia** i skalibruj każdą używaną funkcję. W profilu skrzyni ustaw numery przycisków różne od przycisków kierownicy.
2. Przy zatrzymanym wyjściu wybierz kierownicę i otwórz **Wirtualna kierownica → Łączenie urządzeń USB**. Wybierz źródło dla każdego pedału i opcjonalnie jeden kontroler przycisków skrzyni. Skrzynia powinna zgłaszać przyciski kontrolera, a nie klawisze klawiatury.
3. Zwolnij pedały i przyciski, następnie włącz wyjście. Używane są aktywne profile poszczególnych urządzeń. Brak przypisanego źródła lub nieprawidłowa kalibracja blokują start. Po utracie urządzenia lub zmianie zestawu źródeł w profilu uruchom wyjście ponownie. W grze przypisz wyłącznie wirtualne osie i przyciski.

## Pakiety i kopie konfiguracji

- Wersję lokalną uruchom przez `./target/release/apexinput --show`. Przed pierwszym uruchomieniem nowej wersji zakończ poprzednią sesję ApexInput po grze. Opcja `--show` przy działającej instancji otwiera jej okno.
- `./uninstall.sh` usuwa lokalny plik wykonywalny, ikonę i powiązane wpisy XDG użytkownika. Profile zostają na dysku.
- Arch Linux i CachyOS x86_64 obsługuje lokalny `PKGBUILD`. Uruchom `PKGDEST="$PWD/target" makepkg` w katalogu projektu po utworzeniu `target`. Paczka zawiera wzór reguł udev w dokumentacji. Plik `packaging/70-szokusio-wheel.rules` dotyczy tylko dwóch identyfikatorów joysticków USB i nie jest aktywowany automatycznie.
- `./scripts/appimage.sh` wymaga appimagetool dla x86_64. Można wskazać lokalne pliki przez APPIMAGETOOL i APPIMAGE_RUNTIME. Obraz korzysta z bibliotek systemu, w tym glibc, sterowników graficznych i obsługi Waylanda. Zgodność ze starszymi dystrybucjami wymaga sprawdzenia.
- W **Profilach** można wyzerować kalibrację, filtry, przypisania i powiązania aktywnego profilu przy zatrzymanym wyjściu i neutralnych osiach. Jego nazwa oraz reguły gry pozostają bez zmian.

Przy zamkniętym ApexInput użyj poniższych poleceń osobno. Eksport wymaga nowej nazwy pliku. Import zastępuje konfigurację wszystkich urządzeń wraz z językiem i opcjami pracy w tle oraz zachowuje poprzednią kopię w `profiles.json.bak`. Importuj tylko własne zaufane kopie, ponieważ mogą zawierać automatyczny start wyjścia i tryb wyłączny. Zgodność osi jest sprawdzana po podłączeniu urządzenia. Plik autostartu XDG pozostaje osobny.

```sh
./target/release/apexinput --export-config swcc-backup.json
./target/release/apexinput --import-config swcc-backup.json
```

## Instalacja lokalna i uruchamianie 1.2.0

Uruchom `./install.sh` (wywołuje `./scripts/install-local.sh`) w katalogu projektu. Skrypt wymaga Cargo i narzędzi desktop-file-utils. Buduje wydanie z Cargo.lock, instaluje plik wykonywalny w `~/.local/bin/apexinput` i dodaje aplikację do menu użytkownika. Aktualizuje ścieżkę w istniejącym wpisie autostartu oznaczonym przez ApexInput. Nie wymaga roota. Podmiana pliku nie zatrzymuje uruchomionej sesji.

W menu wyszukaj **ApexInput** lub uruchom `~/.local/bin/apexinput --show`. Ta opcja otwiera okno nawet przy włączonym starcie w zasobniku. Gdy ApexInput 1.2.0 już działa, polecenie wysyła lokalne żądanie pokazania okna do istniejącej instancji. Zwykłe uruchomienie nadal respektuje ustawienie startu w tle.

Przed zapisem zmienionej konfiguracji aplikacja zachowuje poprzednią poprawnie odczytaną wersję w `profiles.json.bak` obok `profiles.json`. Aby przywrócić kopię, zakończ ApexInput w zasobniku i zachowaj bieżący plik pod inną nazwą przed skopiowaniem kopii.

### Sprawdzanie skrętu w spoczynku

W **Diagnostyce** wykonaj test stabilności przez 10 sekund. Przycisk **Porównaj z Balanced** przetwarza zapamiętane próbki ponownie z bieżącymi ustawieniami i ustawieniami Balanced dla skrętu. Opcja **Zastosuj Balanced tylko dla skrętu** zachowuje kalibrację, działanie pedałów, przyciski i monitor. W trybie klasycznym dla PXN V900 `11ff:0511` ustawia 4° przy powrocie i 5° przy wyjściu ze środka.

Ten sam podgląd jest dostępny bez okna. Numer zdarzenia ustal przez `--list`, bo po ponownym podłączeniu może się zmienić.

```sh
~/.local/bin/apexinput --list
~/.local/bin/apexinput --check-idle /dev/input/event16
```

Przez 10 sekund pozostaw koło nieruchomo. Podgląd odczytuje evdev bez przechwytywania urządzenia, tworzenia wyjścia i zapisu ustawień. Używa zapisanego profilu ręcznego i zaczyna z pustą historią filtrów. Podaje liczbę zmian docelowego ABS_X, liczbę próbek poza zerem i największą wartość bezwzględną. Stałe wychylenie może dać zero zmian przy niezerowej pozycji. Rzeczywiste wysyłane zdarzenia sprawdzaj w monitorze aktywności.

## Wirtualna kierownica

1. Wybierz urządzenie i profil. W **Kalibracji** przypisz skręt i pedały. Sprawdź każdy pedał osobno, zwłaszcza gdy sterownik pokazuje ogólne kody osi, np. `ABS_Z` i `ABS_RZ`.
2. Otwórz **Wirtualna kierownica**. Sprawdź podgląd procentowy. Skręt jest wymagany, a nieprzypisane pedały pozostają na 0%.
3. W widoku **Przyciski** naciśnij przycisk kontrolera, aby podświetlić jego wiersz. Wybierz numer 1–32 albo **Wyłączony**. Domyślnie pierwsze 32 przyciski otrzymują kolejne numery według kodów evdev. Profil zapamiętuje zmiany. Jeśli kilka przycisków ma ten sam numer, wystarczy przytrzymać jeden z nich.
4. Kliknij **Włącz wyjście** przed uruchomieniem gry. W grze wybierz **SWCC Virtual Wheel** i przypisz osie oraz przyciski. Usuń powielone przypisania fizycznego kontrolera. Pozostaw aplikację uruchomioną podczas gry.
5. **Wyłącz wyjście** na pulpicie usuwa urządzenie wirtualne. Wyjście łączy jedno źródło skrętu z opcjonalnymi dodatkowymi urządzeniami. Zmiana profilu wymaga neutralnego położenia osi. Sam wybór innego urządzenia w panelu zachowuje dotychczasowe źródło. Po odłączeniu kontrolera wyjście trzeba włączyć ponownie.

| Funkcja | Oś wirtualna | Zakres |
|---|---|---|
| Skręt | `ABS_X` | −32768 do 32767 |
| Gaz | `ABS_GAS` | 0 do 65535 |
| Hamulec | `ABS_BRAKE` | 0 do 65535 |
| Sprzęgło | `ABS_Z` | 0 do 65535 |
| Krzyżak | `ABS_HAT0X`, `ABS_HAT0Y` | −1, 0, 1 |

Krzyżak jest przekazywany automatycznie dla każdej osi, której nie użyto do innej funkcji. Gry mogą inaczej numerować przyciski i osie. Wyjście nie obsługuje Force Feedback.

### Ograniczanie podwójnego wejścia

Domyślnie dostęp jest współdzielony. Wybierz fizyczny interfejs i otwórz **Wirtualna kierownica**.

- **Tryb wyłączny (EVIOCGRAB)** przechwytuje ręcznie wybrany interfejs przy starcie z okna.
- **Automatyczny tryb wyłączny** zapamiętuje wybór dla tego źródła poza profilami gier. Ustawienie działa od następnego uruchomienia Virtual Wheel, także z zasobnika i po zalogowaniu. Jeżeli wyjście już działa, wyłącz je i włącz ponownie.
- Po utworzeniu urządzenia uinput ApexInput przechwytuje źródło. Dla USB sprawdza dodatkowo węzły evdev pod tym samym fizycznym urządzeniem w sysfs. Same identyfikatory VID i PID nie wystarczą. Program odrzuca m.in. interfejsy z klawiszami klawiatury, przyciskami myszy, osiami względnymi i właściwościami wskaźnika. Dodatkowe węzły muszą mieć zgodne identyfikatory i dedykowane osie kierownicy lub pedałów albo tę samą nazwę wskazującą na kierownicę. Dodatkowe interfejsy z przyciskami gamepada są pomijane. Dla źródła spoza USB przechwytywany jest tylko wybrany węzeł.
- Sprawdź listę przechwyconych ścieżek i sekcję **Pominięte interfejsy**. Niepotwierdzone lub niedostępne węzły mogą nadal dostarczać zdarzenia. Osobne urządzenia USB pozostają współdzielone, również gdy ich osie lub przyciski przekazujesz do Virtual Wheel.
- **STOP awaryjny** w nagłówku i **Emergency Stop** w zasobniku zatrzymują wyjście. Błąd EVIOCGRAB wycofuje całą próbę. Wyłączenie Virtual Wheel, utrata źródła, zmiana zestawu węzłów USB w automatycznym trybie wyłącznym, błąd wysyłki lub zakończenie programu zwalniają przechwycenie. Po ponownym podłączeniu sprawdź źródło i włącz wyjście ręcznie. Program nie odpina sterownika USB.

**Granice EVIOCGRAB.** [Przechwycenie w podsystemie wejścia Linux](https://docs.kernel.org/driver-api/input.html#c.input_grab_device) ogranicza przekazywanie zdarzeń. Obie kierownice mogą pozostać na liście urządzeń. [hidraw](https://docs.kernel.org/hid/hidraw.html) zapewnia niezależny dostęp do raportów HID. [SDL](https://wiki.libsdl.org/SDL3/SDL_HINT_JOYSTICK_HIDAPI) może używać sterowników HIDAPI, a [Proton](https://github.com/ValveSoftware/Proton/blob/proton_10.0/proton) ma własne ustawienia obsługi hidraw dla niektórych kontrolerów. [Steam Input](https://partner.steamgames.com/doc/features/steam_controller/steam_input_gamepad_emulation_bestpractices) może dostarczać grze emulowany kontroler. Jeśli wejście nadal się powiela, wybierz w grze wyłącznie SWCC Virtual Wheel, usuń podwójne przypisania i sprawdź działanie bez Steam Input dla tej gry.

## Stabilizacja wejścia i diagnostyka kursora

W trybie klasycznym od wersji 0.5.2 nowe profile zaczynają z ustawieniem **Zrównoważona (Balanced)**. Wczytanie starszego profilu bez ustawień stabilizacji pozostawia nowe filtry w trybie **OFF**. Aby je aktywować, otwórz **Filtry wejścia → Klasyczny → Stabilizacja wejścia**. Dostępne są również **Niska (Low)**, **Silna (Strong)** i **Własna (Custom)**. Zmiana progu przełącza na ustawienia własne. Wybór gotowego zestawu odtwarza parametry stabilizacji, zachowując kalibrację i przypisania. OFF pozostawia dotychczasowe filtry z zakładki **Reakcja osi**.

### Kierownica 11ff:0511 przy obrocie 900°

1. Wybierz właściwy interfejs i profil gry. Wybierz **Filtry wejścia → Klasyczny → Stabilizacja wejścia**, a następnie **Zrównoważona**. Dla `11ff:0511` oznacza to wejście w środek przy 4° i opuszczenie środka powyżej 5°. Dla innych urządzeń ten zestaw zaczyna od 0,6° i 0,9°. Oba progi można dostosować do 10°.
2. Fizycznie wyprostuj kierownicę, puść pedały i w **Reakcja osi → Kierownica** wybierz **Ustaw aktualną pozycję jako środek**. Program zapisze surową wartość w kalibracji skrętu aktywnego profilu, pozostawiając skrajne położenia. Każdy rozpoznany interfejs ma osobne profile. Dla trybów o identycznym identyfikatorze interfejsu użyj osobnych profili.
3. W **Diagnostyce → Etapy przetwarzania osi** sprawdź kalibrację, korektę środka, wynik filtra, stabilizację, mapowanie i docelową liczbę całkowitą. Przykładowo odczyt 133 przy zakresie −32768…32767 i środku 0 odpowiada około +1,83°. Nawet gdy Anti-Jitter zapamiętał 178, czyli około +2,44°, w tym zestawie wynik ma wynosić dokładnie 0, a cel `ABS_X` ma być równy 0.

Przed Anti-Jitter program sprawdza skalibrowaną próbkę z uwzględnieniem adaptacyjnej korekty środka. Po powrocie czyści historię histerezy skrętu i zeruje sygnał. Zachowuje pomiar szumu i wyuczoną korektę. Przy włączonej stabilizacji progi Center Snap i martwej strefy są łączone przez wybór największego progu po przeliczeniu jednostek. Wyjście rośnie od zera po przekroczeniu progu wyjścia. Krzywa powrotna biegnie od największego osiągniętego wychylenia do progu wejścia. Czas przytrzymania kierownicy nie wymusza centrowania.

### Pedały i przyciski

Gaz, hamulec i sprzęgło mają niezależną pamięć i ustawienia. W sekcji danego pedału wybierz Anti-Jitter, próg szumu, strefę spoczynku, strefę maksymalną, histerezę i odwrócenie. Odwrócenie modyfikuje tę samą kalibrację co w **Reakcji osi**. Przy wspólnej osi skalibruj osobno zakresy pedałów. ApexInput nie udostępnia osobnej osi analogowego hamulca ręcznego.

- Domyślnie sygnał wraca do zera przy 1% i wychodzi ze spoczynku powyżej 1,5%. Próg wyjścia to strefa spoczynku plus histereza, maksymalnie 10%. Poza strefą spoczynku próg szumu odnosi się do ostatniego przyjętego położenia, więc powolny ruch kumuluje się. Osiągnięcie strefy maksymalnej daje 100% przed krzywą i czułością.
- Czas eliminacji drgań przycisków domyślnie wynosi 0 ms. Opcjonalne okno do 20 ms ogranicza krótkie ponowne impulsy po zwolnieniu. Zwolnienia są przekazywane bez oczekiwania. Przy włączonej funkcji zaznacz łopatki na liście wyjątków, jeżeli kolejne szybkie naciśnięcia mają być zawsze rozróżniane.
- Przejścia przycisków i krzyżaka są odczytywane również z kolejki evdev pomiędzy próbkami stanu. Po mapowaniu ApexInput porównuje ostateczne liczby całkowite i bity przycisków. Bez zmian nie wysyła raportu ani pustego SYN_REPORT.

### Jak sprawdzić znikanie kursora w Forza Horizon 5

Uruchom Virtual Wheel i w **Diagnostyce** włącz monitor aktywności. Po zwolnieniu pedałów i wyprostowaniu kierownicy odczekaj pełny okres zliczania. Przy szumie w granicach progów i braku innych zmian oczekiwany wynik to **0 zd./s na wyjściu**. Sprawdź również, czy uinput jest aktywny dla oglądanego interfejsu.

- Rozwiń dzienniki wejścia i wyjścia. Każdy przechowuje do 100 zmian z czasem UTC, kodem i wartością. Porównaj ostatni czas z momentem zniknięcia kursora. Ostatnie aktywne wejście wskazuje zmianę przypisaną do wyjścia, a przy wyłączonym Virtual Wheel ostatnie przypisane wejście fizyczne.
- Licznik tłumienia obejmuje przypisane zdarzenia fizyczne bez odpowiadającej zmiany na aktywnym wyjściu w tym samym cyklu. Obejmuje również kilka próbek sprowadzonych do jednej wartości i zaokrąglenia. Puste odczyty nie zwiększają licznika. Zielony oznacza stabilny sygnał, niebieski aktywność, pomarańczowy możliwy szum, czerwony błąd. Pomarańczowy wskaźnik nie dowodzi uszkodzenia czujnika.
- Jeśli kursor znika bez zdarzeń w dzienniku wyjścia, porównaj działanie z wyłączonym Virtual Wheel oraz sprawdź przypisania fizycznego kontrolera i Steam Input. EVIOCGRAB nie blokuje hidraw. Monitor ApexInput nie rejestruje wejścia przetwarzanego bezpośrednio przez grę.

## Profile i ustawienia

1. Wybierz interfejs urządzenia. **Profile → Nowy profil** kopiuje przypisania i zakresy obrotu oraz włącza filtry Balanced. Wpisz nazwę i opcjonalnie nazwę gry, np. „Euro Truck Simulator 2”. Kliknij **Zapisz**.
2. Wybierz profil z listy przed grą. Nazwa aktywnego profilu jest widoczna pod nazwą kontrolera. Opcjonalne reguły automatyczne opisano poniżej.
3. **Edytuj** zmienia nazwę i grę. Ustawienia zmieniaj bezpośrednio w **Kalibracji** i **Reakcji osi**. Program zapisuje zatwierdzone pomiary, przypisania, inwersję, oba zakresy obrotu, reakcję, filtr, Center Snap i przełącznik adaptacyjnej korekty. Pozycja, bieżący offset i historia drgań nie trafiają do pliku.
4. **Usuń** wymaga potwierdzenia. Ostatniego profilu danego interfejsu nie można usunąć.
5. W **Ustawieniach** wybierz **Polski** lub **English**. Wybrany język oraz aktywny profil każdego urządzenia zostaną przywrócone przy następnym uruchomieniu.

Ustawienia znajdują się w `$XDG_CONFIG_HOME/szokusio-wheel-control-center/profiles.json` lub domyślnie w `~/.config/szokusio-wheel-control-center/profiles.json`. Starszy zapis Anti-Jitter zostanie użyty w profilu domyślnym. Program rozbuduje plik przy zapisie zmian. Jeśli odczyt się nie powiedzie, program ostrzeże o problemie i pozostawi uszkodzony plik bez zmian.

### Import i eksport JSON

W zakładce **Profile** wpisz ścieżkę do pliku w istniejącym katalogu, np. `/home/user/ets2.json`. **Eksportuj aktywny profil** zapisuje jeden profil w nowym pliku. Przed udostępnieniem sprawdź identyfikatory dodatkowych źródeł. **Importuj** wczytuje plik wyeksportowany z aplikacji, sprawdza osie i zakresy, a następnie aktywuje nową kopię. Powtarzające się nazwy otrzymują numer. Plik wymiany ma limit 1 MiB i zawiera pojedynczy profil. Do przeniesienia całej konfiguracji zachowaj osobną kopię `profiles.json`.

Numer programu sprawdzisz przez `cargo run -- --version` oraz w **O programie**. Historia wydań znajduje się w [CHANGELOG.md](../CHANGELOG.md).

## Gry Linux i Proton

W **Profilach** wybierz **Edytuj** albo **Nowy profil**. Pole **Gra** jest opisem. Wpisz nazwę programu, np. `eurotrucks2`, nazwę pliku Windows, np. `eurotrucks2.exe`, lub Steam AppID, np. `227300`. W **Ustawieniach** włącz automatyczne przełączanie. Domyślnie jest wyłączone.

- Co około 2 s osobny wątek sprawdza dostępne procesy bieżącego użytkownika w `/proc`. Porównuje końcową nazwę pliku wykonywalnego i poszczególnych argumentów, także ze ścieżkami Windows, bez rozróżniania wielkości liter ASCII. Rozpoznaje m.in. `SteamAppId`, `SteamGameId` i `STEAM_COMPAT_APP_ID`. Wystarczy zgodność jednego pola. Program nie zapisuje listy procesów ani środowiska do pliku.
- Wygrywa najnowszy pasujący proces, przy remisie pierwszy profil na liście. Po zakończeniu gry wraca profil następnej działającej gry, a po ostatniej poprzedni profil ręczny. Wybór ręczny ma pierwszeństwo do zmiany zwycięskiego profilu. Wyłączenie automatyki przywraca profil bazowy po zwolnieniu osi.
- Automatyka i zasobnik czekają co najmniej 300 ms na neutralne odczyty obu konfiguracji. Zwolnij przyciski i pedały, ustaw kierownicę na środku. Tolerancja to 1,5% znormalizowanego wejścia i 2% wyjścia. Sprawdzane są przypisane osie danego interfejsu. Błędna kalibracja może wstrzymać zmianę.
- Procesy pomocnicze mogą dziedziczyć AppID i opóźniać powrót. W takim przypadku użyj wyłącznie nazwy procesu gry. Ograniczony dostęp do `/proc` może uniemożliwić wykrycie gry.

## Zasobnik i start sesji

Aplikacja korzysta z StatusNotifierItem na sesyjnej magistrali D-Bus. Na Hyprlandzie włącz moduł `tray` w Waybarze. **Ukryj w zasobniku** zamyka okno, pozostawiając wątek wejścia, diagnostykę i wyjście. **Otwórz** przywraca okno. Menu pozwala wybrać profil zaznaczonego interfejsu, sterować Virtual Wheel i zakończyć aplikację. **Emergency Stop** wysyła do wątku wejścia polecenie zatrzymania wyjścia i zwolnienia przechwycenia. Zwykłe zamknięcie okna kończy program. Bez dostępnego zasobnika aplikacja wyświetla okno, również przy włączonym starcie w tle.

1. Po instalacji lokalnej otwórz ApexInput z menu aplikacji.
2. W **Ustawieniach** wybierz opcjonalnie start w zasobniku i autostart XDG. Wpis `$XDG_CONFIG_HOME/autostart/swcc.desktop` (domyślnie `~/.config/autostart/swcc.desktop`) używa ścieżki bieżącego programu. Po przeniesieniu pliku wyłącz i ponownie włącz autostart.
3. Jeżeli sesja Hyprlanda nie uruchamia wpisów XDG, możesz zamiast tego dopisać do `~/.config/hypr/hyprland.conf` poniższą linię, dostosowując ścieżkę. Uruchom panel z zasobnikiem przed ApexInput.

```ini
exec-once = /home/user/.local/bin/apexinput
```

Blokada pliku użytkownika zapobiega drugiej instancji GUI. Opcje `--list` i `--version` działają niezależnie. Automatyczny start Virtual Wheel jest osobną opcją dla jednego wybranego interfejsu. Po wykryciu urządzenia i neutralnego położenia program podejmuje jedną próbę z uwzględnieniem ustawienia automatycznego trybu wyłącznego. Po odłączeniu lub zatrzymaniu wyjście trzeba ponownie włączyć ręcznie.

## Diagnostyka i test czujnika

**Diagnostyka** pokazuje dla wybranego interfejsu liczbę zdarzeń evdev i wysłanych uinput na sekundę bez SYN. Czas przetwarzania obejmuje ostatni cykl od odczytu stanu interfejsów do obsługi wyjścia, bez oczekiwania na następny cykl. To nie jest pomiar częstotliwości USB ani opóźnienia do gry. Nominalna liczba poziomów osi wynika z zakresu sterownika. Obserwowane minimum, maksimum i zmiany na sekundę dotyczą skrętu. Szum adaptacyjny to rozstęp stabilnych próbek, a offset to wyliczona korekta środka.

Historia obejmuje do 16 384 próbek (4096 w trybie klasycznym) i maksymalnie 60 s na interfejs. Wybierz 5, 15, 30 lub 60 s. **Zatrzymaj** zamraża widok, a zbieranie danych trwa. **Eksportuj CSV** zapisuje widoczny zakres do nowego pliku w bieżącym katalogu. Kolumny obejmują czas od pierwszej próbki w sekundach, odczyt surowy, odczyt po filtrze i wysłaną pozycję ABS_X. Bez aktywnego wyjścia kolumna wirtualna pozostaje pusta.

Ustaw koło na środku i uruchom **Test stabilności**. Nie poruszaj nim przez 10 s. Wyniki w krokach osi obejmują medianę, odchylenie standardowe populacji, rozstęp i maksymalne odchylenie od mediany. Szum w stopniach to odchylenie standardowe oszacowanego kąta wyliczonego z kalibracji i podanego obrotu fizycznego. W trybie klasycznym **Zastosuj zalecenia** ustawia stałą siłę Anti-Jitter na podstawie rozstępu w granicach filtra i Center Snap na około trzy odchylenia standardowe, do 2°. Ruch podczas pomiaru może zawyżyć wyniki. Sam pomiar nie określa zużycia sprzętu.


## Pierwsza kalibracja

1. Wybierz urządzenie po lewej. Każdy interfejs ma własny wpis z VID, PID i ścieżką. Na liście mogą być też gamepady. Na pulpicie sprawdzisz surowe wartości osi i aktualnie wciśnięte przyciski.
2. Otwórz **Kalibracja → Kierownica**. Porusz kierownicą i kliknij kod reagującej osi, np. `ABS_X`. Wybierz **Rozpocznij pomiar**.
3. Skręć do końca w lewo, ustaw kierownicę na wprost, potem skręć do końca w prawo. W każdej pozycji przytrzymaj kierownicę i kliknij **Pobierz odczyt**. Kreator wykrywa odwróconą oś. Możesz też wpisać minimum, środek i maksimum ręcznie.
4. Sprawdź podgląd i kliknij **Zastosuj kalibrację**. Jeśli środek nie leży między skrajnymi odczytami, popraw wartości lub powtórz pomiar. Anulowanie albo zmiana ekranu odrzuca niezastosowane pomiary.
5. Powtórz procedurę dla **Gazu**, **Hamulca** i opcjonalnie **Sprzęgła**. Dla każdego pedału pobierz dwa odczyty, najpierw po zwolnieniu, następnie przy pełnym wciśnięciu. Podczas pomiaru zwolnij pozostałe pedały.

Program wstępnie wybiera oś skrętu spośród `ABS_WHEEL`, `ABS_X` i `ABS_RUDDER`. Gaz i hamulec rozpoznaje po `ABS_GAS` i `ABS_BRAKE`. Dla ogólnych kodów, takich jak `ABS_Z` i `ABS_RZ`, sprawdź każdy pedał osobno. Jeśli oba poruszają tę samą oś w przeciwnych kierunkach, przypisz ją do obu funkcji i wykonaj dwa osobne pomiary. Wspólna oś nie pozwala odtworzyć dwóch niezależnych wartości przy jednoczesnym wciskaniu pedałów.

**Przywróć zakres z evdev** wypełnia formularz zakresem sterownika i wyłącza inwersję. Ponowna kalibracja tej samej osi zachowuje ustawienia reakcji. Zmiana źródła danej funkcji resetuje jej krzywą, czułość i martwą strefę.

## Adaptive Center Calibration (Klasyczny)

W **Reakcja osi → Kierownica** ustaw rzeczywisty obrót od oporu do oporu. Wykonaj i zatwierdź kalibrację ręczną. Dopiero wtedy domyślnie zaznaczona opcja **Adaptive Center Calibration** może przesuwać punkt zerowy. Wartość środkowa zgłoszona przez sterownik sama nie wystarcza do uruchomienia korekty.

- Co 5 s aplikacja bada ruchome okno ostatnich 3 s surowych odczytów. Porównuje rozstęp i średnie z sześciu półsekundowych przedziałów, odrzuca ruch kierunkowy i przerywa pomiar po luce dłuższej niż 100 ms. Okno służy wyłącznie do analizy. Przesyłanie bieżących odczytów nie czeka na zakończenie pomiaru.
- Korekta wymaga stabilnych próbek w zakresie ±2,5° od ręcznego środka. Jeśli odczyty nie obejmują okolicy ±0,3°, potrzebne są zgodne pozycje spoczynkowe po powrocie z przeciwnych stron (różnica średnich do 0,2°). Samo przytrzymanie skrętu poza tą wąską okolicą nie potwierdza środka. Na podstawie jednej osi nie da się pewnie odróżnić bardzo małego stałego wychylenia od dryfu czujnika.
- **Offset** to przesunięcie względem ręcznie ustawionego środka. Zmienia się z szybkością do 0,1° na sekundę, maksymalnie do ±2°. Wykrycie skrętu wstrzymuje zmianę. Gdy pojedynczy krok osi przy środku przekracza 2° (np. 0…255 przy 900°), korekta jest wstrzymana. Anti-Jitter nadal działa.
- **Drgania** pokazują różnicę między najwyższym i najniższym surowym kątem w ostatnim stabilnym pomiarze. **Ostatnia korekta** pokazuje czas, który upłynął od ostatniej zmiany offsetu.
- **Resetuj adaptację** usuwa offset, historię próbek i oszacowanie progu, zachowując ręczną kalibrację i wybrane limity. Odznaczenie automatycznej kalibracji przywraca ręczny środek. Bieżące przesunięcie nie jest zapisywane do profilu.
- Opcjonalny **Center Snap** zeruje małe wychylenia już po uwzględnieniu offsetu. Domyślnie jest wyłączony. Po włączeniu promień wynosi początkowo 0,5°. Pomiar drgań nadal korzysta z surowego sygnału. Stabilizacja skrętu może rozszerzyć strefę środka niezależnie od tego przełącznika.

## Adaptive Anti-Jitter (Klasyczny)

Otwórz **Reakcja osi → Kierownica**. Na pulpicie i w ustawieniach zobaczysz obok siebie surowy oraz przefiltrowany odczyt evdev i odpowiadające im szacowane kąty. Obracająca się kierownica, wykres i wynik mapowania używają sygnału po filtrze. Kreator kalibracji, surowe osie i pedały korzystają z odczytów bez filtra.

Domyślnie **Automatyczny próg co 5 s** dostosowuje histerezę także poza środkiem. Podczas stabilnego pomiaru wyznacza rozstęp w krokach osi i dodaje 25% zapasu. Wynik wynosi co najmniej jeden krok dla obsługiwanej osi, a górny limit wynika z ustawionej siły. W czasie ruchu aplikacja zachowuje ostatni próg. Wyłączenie automatycznego progu przywraca stałą wartość z suwaka.

| Profil | Siła | Limit przy 0…255 | Limit przy −32768…32767 |
| --- | ---: | ---: | ---: |
| Low (domyślny) | 25% | 1 krok | 132 kroki |
| Balanced | 50% | 2 kroki | 263 kroki |
| Strong | 100% | 3 kroki | 525 kroków |

Zacznij od **Low**. Jeśli nadal widzisz drgania, zwiększ siłę suwakiem lub wybierz **Balanced**. Odznacz **Adaptive Anti-Jitter**, żeby całkowicie wyłączyć filtr. Ustawienie martwej strefy pozostaje niezależne.

- Limit zależy od liczby kroków między minimum a maksimum zgłoszonymi przez evdev. Low obejmuje 0,2% zakresu, Balanced 0,4%, Strong 0,8%. Limit jest zaokrąglany w górę do pełnego kroku. Kilka ustawień suwaka może zatem dać ten sam próg. Dla zakresu poniżej 8 kroków filtr przepuszcza sygnał bez zmian.
- Próg porusza się wraz z ostatnio zaakceptowanym odczytem. Ruch większy od progu przechodzi w tej samej próbce. Filtr nie uśrednia wartości ani nie kolejkuje sygnału. Nie koryguje też przesuniętego środka kierownicy.
- Wewnątrz progu filtr rozpoznaje ruch po trzech równych krokach w jednym kierunku lub pięciu postępach o różnej wielkości. Toleruje drobne cofnięcia. Przytrzymanie pojedynczego małego kroku przez pięć kolejnych odczytów również zmienia wynik (około 64 ms od pierwszego odczytu przy próbkowaniu co 16 ms). Takiego ruchu nie da się odróżnić od drgania na podstawie jednej próbki.

Wątek evdev sprawdza powrót do środka przed zastosowaniem histerezy Anti-Jitter. Poza środkiem sygnał po filtracji przechodzi przez kalibrację, korektę offsetu, przeskalowanie, krzywą i czułość. Częstotliwość odświeżania GUI nie wpływa na jego stan. Podgląd i wyjście uinput korzystają ze wspólnego wyniku `Settings::reading`.


## Reakcja osi

Zmiany w tej zakładce działają od razu. Wykres pokazuje na osi poziomej wartość po kalibracji, na pionowej wynik po korektach. Punkt odpowiada aktualnemu odczytowi.

- **Obrót fizyczny** to wykryty lub podany ręcznie pełny obrót od oporu do oporu. Wartość początkowa 900° to założenie. Kierownica na pulpicie pokazuje szacowany kąt po filtracji i kalibracji, przed korektami reakcji.
- **Zakres wirtualny** określa, jaka część obrotu odpowiada pełnemu sygnałowi przed korektą czułości. Szczegóły i przykład znajdziesz w sekcji [Obrót kierownicy](#obrót-kierownicy).
- **Martwa strefa** wycisza małe ruchy wokół środka lub zwolnionego pedału. Reszta zakresu jest przeskalowywana.
- **Wykładnik krzywej** powyżej 1 łagodzi reakcję na początku ruchu, poniżej 1 ją przyspiesza. Ustawienie 1 daje liniową krzywą.
- **Czułość** mnoży wynik krzywej. Wartość poniżej 1 ogranicza maksimum, a powyżej 1 pozwala wcześniej osiągnąć pełny sygnał. **Wyzeruj korekty** przywraca domyślną martwą strefę, czułość i krzywą.

Kalibracja nie zwiększa rozdzielczości czujnika. Jeśli sterownik już przed końcem obrotu zwraca stałe maksimum, program nie odtworzy brakującego ruchu.

Przy aktywnym zaawansowanym filtrowaniu skrętu wątek wejścia czeka około 4 ms między odczytami, w pozostałych przypadkach około 16 ms. Kolejka evdev pozwala odtworzyć krótkie naciśnięcia przycisków między próbkami, o ile sterownik dostarczył zdarzenia i nie doszło do przepełnienia kolejki. Lista odświeża się co około 2 sekundy. Każdy rozpoznany interfejs ma osobne profile. Zmiana trybu, portu albo numeru nierozróżnialnego interfejsu może wymagać ponownego przypisania osi.

## Dostęp

Wyjście wirtualne wymaga dostępu do `/dev/uinput`. Możesz go sprawdzić w bieżącej sesji przez `test -w /dev/uinput && echo OK`. Przy braku dostępu podgląd i kalibracja pozostają dostępne. Dostęp do uinput pozwala tworzyć urządzenia wejściowe w całej sesji. Nie nadawaj go wszystkim użytkownikom. Jeśli urządzenia brakuje, sprawdź z administratorem dostępność modułu `uinput` i uprawnienia aktywnej sesji.

Brak dostępu do innych urządzeń, np. klawiatur, jest normalny. Jeśli widać kierownicę i odczyty, niczego nie zmieniaj. Jeśli jej brakuje, sprawdź właściwy event w /dev/input/by-id i właściwości przez `udevadm info --query=property --name=/dev/input/event16` (dopasuj numer).

Przykład dla Cobry wyłącznie w trybie D-Input po potwierdzeniu identyfikatorów i ID_INPUT_JOYSTICK=1. Administrator może użyć pliku /etc/udev/rules.d/70-szokusio-wheel.rules, jeśli system nie przypisuje dostępu aktywnej sesji.

```udev
SUBSYSTEM=="input", KERNEL=="event*", ATTRS{idVendor}=="0079", ATTRS{idProduct}=="1864", ENV{ID_INPUT_JOYSTICK}=="1", TAG+="uaccess"
```

Po przeładowaniu reguł przez administratora podłącz urządzenie ponownie. Nie uruchamiaj aplikacji przez sudo.

## Testy

`cargo test` uruchamia testy bez sprzętu. Dodatkowy test przekazuje rzeczywiste odczyty do tymczasowej kierownicy w trybie współdzielonym. Zamknij wcześniej grę i wyłącz inne wyjścia ApexInput. Ustal ścieżkę kontrolera przez `cargo run -- --list` i zastąp przykładowy numer.

```sh
SWCC_TEST_SOURCE=/dev/input/event16 cargo test real_wheel_round_trip -- --ignored --nocapture
```

W ETS2 i Mon Bazou sprawdź osobno widoczność urządzenia, powrót skrętu do środka, oba skrajne położenia, niezależną reakcję pedałów i pojedynczą reakcję na przypisany przycisk. Test evdev nie weryfikuje obsługi kontrolera przez konkretną grę.
