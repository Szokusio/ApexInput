# ApexInput

- Autor Szokusio1337. Rozwijaj etapami, obecnie 1.0.3 dla Linuksa i Waylanda (CachyOS, Hyprland).
- Rozmawiaj po polsku. Nazwy funkcji, zmiennych i modułów zapisuj po angielsku. Pisz modularny Rust, zachowuj działające funkcje.
- Używaj eframe/egui do GUI z domyślnym ciemnym motywem Original i evdev do rzeczywistych odczytów poza wątkiem GUI. Nie podstawiaj fikcyjnych danych.
- Wykrywaj urządzenia według możliwości, uwzględniaj różne osie, wiele interfejsów, odłączenia i ponowne podłączenia. Cobra GT900 (0079:1864 w D-Input) to jeden z przykładów.
- Nie wymagaj roota. Informuj o błędach dostępu i proponuj tylko wąsko ograniczone reguły udev. Nie zmieniaj systemu bez potrzeby.
- Rozróżniaj fizyczny obrót, szacunek kąta i mapowanie programowe. Kalibracja nie zwiększa rozdzielczości. Nie zakładaj obsługi funkcji sprzętowych ani zapisu do urządzenia.
- Od etapu 0.5 program obsługuje pracę w tle, reguły gier Linux i Proton, StatusNotifierItem, autostart XDG i diagnostykę. Zachowuj profile 0.3 i 0.4 oraz interfejs polski i angielski.
- Zachowuj opcjonalność automatyki, blokadę jednej instancji i dostęp do GUI bez zasobnika. Zmiany profili wymagają neutralnych osi. Zatrzymanie wyjścia musi zwolnić EVIOCGRAB.
- Auto Exclusive Mode zapisuj dla źródła. Sprawdzaj fizycznego rodzica USB i możliwości każdego interfejsu. Nie przechwytuj klawiatur, myszy ani obcych kontrolerów. EVIOCGRAB nie ukrywa urządzenia przed hidraw. Nie odpinaj sterownika USB.
- Oddzielaj przetwarzanie evdev i uinput od renderowania. Ograniczaj pamięć historii. Nie utożsamiaj zdarzeń evdev z częstotliwością USB ani szumu ze zużyciem czujnika.
- Od 0.5.2 nowe profile używają stabilizacji Balanced, starsze bez tej sekcji zachowują OFF. Sprawdzaj środek przed Anti-Jitter, zachowuj niezależny stan pedałów i wspólny wynik dla GUI i uinput. Testuj 11ff:0511 przy 900° i progach 4°/5°.
- Wysyłaj wyłącznie zmiany po kwantyzacji. Zachowuj zwolnienia, powrót do zera i krótkie naciśnięcia. Nie emituj pustych SYN_REPORT. Rejestry wejścia i wyjścia ograniczaj do 100 zdarzeń każdy.
- Od 0.6.0 zachowuj zgodność z lokalną instalacją i opcją --show. Test --check-idle działa bez zapisu, uinput i przechwytywania. Odróżniaj podgląd ABS_X od rzeczywistych zdarzeń wirtualnego urządzenia.
- Repozytorium jest publiczne. Publikuj tylko na polecenie użytkownika. Nie wysyłaj profili ani danych lokalnych. Przy każdej wersji aktualizuj Cargo.toml, Cargo.lock i CHANGELOG.md. Wpisuj do historii faktycznie wdrożone zmiany.
- Po każdej większej zmianie uruchom cargo fmt, cargo check i cargo clippy. Napraw błędy i ostrzeżenia. Sprawdź testy i podaj instrukcję uruchomienia.

- Od 1.0.0 zapisuj źródła pedałów i przycisków skrzyni w profilu kierownicy. Nie rozszerzaj EVIOCGRAB na obce urządzenia USB. Utrata źródła zatrzymuje wyjście.
- Wygładzanie 0–50 ms działa niezależnie dla czterech osi po mapowaniu. Zachowuj natychmiastowe zero oraz osobny rytm odczytu i interpolacji. Domyślna wartość to OFF.
- Sprawdzaj wydanie przez cargo fmt --check, cargo check, cargo clippy --all-targets, cargo test i cargo build --release. Nie uruchamiaj testów sprzętowych podczas grania. Skrypty instalacyjne sprawdzaj w odizolowanym katalogu.

- Od 1.0.1 zachowuj zgodność z profilami 1.0.0. Preferencje wyglądu, ostatni wybór i nazwy urządzeń przechowuj niezależnie od ustawień kalibracji. Eksport motywu nie powinien przenosić kalibracji.
- Korekty gamepadów działają w podglądzie. Nie kieruj padów do SWCC Virtual Wheel, również jako dodatkowych źródeł. Nie przechwytuj ich przez EVIOCGRAB ani nie zmieniaj Steam Input.
- Nie grupuj według samego VID:PID. Uwzględniaj rodzica sprzętowego, tożsamość interfejsów, informacje udev i ich możliwości. Nie pokazuj pomocniczych interfejsów pada jako dodatkowych urządzeń. Brak danych baterii nie oznacza zera.
- Obliczaj korekty i maksima zakresu w wątku wejścia. Historia każdego analoga obejmuje najwyżej 160 zmian. Wspólny obrót logo, ramion i znacznika nie zmienia wartości osi.

- Widok zdjęciowy padów działa offline. Przy zmianach zachowuj źródła i licencje, sprawdzaj obrys i punkty na zdjęciu oraz zapewnij widok wektorowy dla pozostałych modeli.

- Windows Preview korzysta z RawGameController. Zachowuj rozdział platform i nie opisuj podglądu jako wyjścia dla gier. Aktualizuj README.md i README.en.md razem. Kod GPL-3.0-only, zdjęcia według assets/pads/credits.txt.
