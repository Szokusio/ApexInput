# Historia zmian

ApexInput (dawniej Szokusio Wheel Control Center). Numer wersji programu pochodzi z `Cargo.toml`. Wpisy 0.2.1 i 0.2.2 opisują etapy rozwoju, które w pliku Cargo miały jeszcze numer 0.2.0.

## 1.2.0 · Linux

- Przebudowano nawigację, pulpit i układ na wąskich ekranach. Dodano stały dostęp do zatrzymania wyjścia, skróty kalibracji oraz osobne widoki urządzeń, filtrów i mapowania przycisków.
- Dodano osiem ustawień obrotu od 90° do 1080°, zakres własny oraz opcjonalny odczyt `range` z sysfs kierownicy HID. Wcześniejsze profile z zapisanymi kątami pozostają ręczne. Węższy zakres wirtualny zachowuje kalibrację i nie zatrzymuje rysunku kierownicy na programowym ograniczniku.
- Zastąpiono zdjęcia padów sześcioma rysunkami wektorowymi z automatycznym lub ręcznym wyborem modelu. Odświeżono kierownice i pedały. Czyszczenie pomiarów pada działa niezależnie od edycji profilu.
- W diagnostyce dodano informacje o sterowniku, czytelniejsze wykresy i eksport CSV w tle. Dla padów wyświetlane są surowe osie i dane połączenia.
- Dodano zaawansowane filtrowanie skrętu w profilach urządzeń. Nowe profile startują z Balanced. Można wybrać surowe wejście, mocniejszy wariant Precyzja lub dotychczasowy tryb klasyczny.
- Dodano skalowaną strefę środka, histerezę 32/64, wygładzanie zależne od szybkości skrętu i potwierdzanie nagłych skoków. Nowy tor omija klasyczne filtry i interpolację skrętu.
- Dodano czterosekundowy pomiar szumu z zatwierdzaniem środka i progów oraz wykres drgań przed i po filtracji. Wątek wejścia uwzględnia każde odebrane zdarzenie skrętu w trybie zaawansowanym.
- Dodano testy sekwencji GT900, histerezy, ruchu, różnych zakresów i odrzucania pomiaru po poruszeniu kołem.

## Windows 1.0.3 Preview 1

- Pierwszy podgląd kontrolerów Windows przez RawGameController. Kalibracja, martwe strefy i odwracanie osi działają lokalnie w podglądzie.
- Dodano wersję angielską README, testy kalibracji, workflow Windows oraz licencję GPL-3.0-only dla kodu.

## 1.0.3 · ApexInput

- Nowa nazwa aplikacji, pakietu i polecenia `apexinput`. Zachowano katalog profili oraz nazwę SWCC Virtual Wheel.
- Przywrócono integrację modułów w głównym oknie i dodano automatyczne testy na GitHubie.

## 1.0.2 · Controller Photo Overlay

- Wbudowane zdjęcia ośmiu modeli padów z maskami obrysu, podświetleniem przycisków, pozycjami analogów oraz wskaźnikami triggerów i dotyku.
- Wybór zdjęcia lub stylu wektorowego w Personalizacji. Nieznane modele korzystają z grafiki wektorowej. Dodano źródła i licencje zdjęć w zakładce O programie.
- Test dekodowania i położenia punktów sterujących na wszystkich zdjęciach.

## 1.0.1 · Personalization & Controller Support Update

Autor Szokusio1337.

- Dodano zakładkę Personalizacja, osiem motywów, edytor kolorów i HEX, skalowanie, przejścia oraz import i eksport wyglądu do JSON.
- Sześć wizualizacji kierownicy ze wspólnym obrotem ramion, znacznika i własnego logo PNG. Zmienna kolejność i widoczność paneli pulpitu.
- Karty kontrolerów, wyszukiwanie, filtrowanie, zapamiętywanie nazw i wyboru, grupowanie według rodzica oraz powiadomienia w oknie. Odczyt baterii i ładowania z dostępnych danych systemowych.
- Dodano pulpity PlayStation, Xbox i ogólnych padów. Wspólny wątek wejścia oblicza osobne korekty analogów i triggerów, historię ruchu i maksima. Podgląd nie przekazuje pada do uinput. Rozpoznane pady wyłączono z przechwytywania i wyboru dodatkowych źródeł.
- Testy rozpoznawania, grupowania i rozróżniania urządzeń, zgodności konfiguracji 1.0.0, blokady źródeł, kalibracji i renderowania egui bez sprzętu. Test skanera procesów ponawia odczyt przy starcie procesu.

## 1.0.0 Stable

- Wspólny podgląd i wyjście z adaptacyjną interpolacją po mapowaniu, regulacją 0–50 ms na oś, natychmiastowym zerem i obsługą kontry. Domyślnie OFF.
- Wybór źródeł USB dla gazu, hamulca, sprzęgła i przycisków skrzyni. Wykrywanie dedykowanych kontrolerów bez osi. Zatrzymanie wyjścia przy utracie powiązanego źródła.
- Edycja wykładnika przez przeciąganie wykresu, podgląd kąta po mapowaniu, ciaśniejszy układ małych okien, podpowiedzi i odświeżona zakładka O programie.
- Przywracanie ustawień osi i przycisków profilu, polecenia --export-config i --import-config. Walidacja nowych ustawień i zgodność ze starszymi profilami.
- Lokalny instalator i deinstalator, ikona SVG, wpis .desktop, opcjonalne reguły udev, PKGBUILD i skrypt AppImage. Autostart uwzględnia ścieżkę AppImage.
- Testy regresyjne interpolacji, centrowania przy 900°, łączenia wejść, odłączenia źródła i kopii konfiguracji.

## 0.6.0

- Porównanie skrętu na tych samych próbkach w teście stabilności i przez `--check-idle /dev/input/eventN`. Osobne liczniki zmian i próbek poza zerem.
- Ostrzeżenie o wyłączonej stabilizacji dla 11ff:0511 i możliwość zastosowania Balanced wyłącznie do skrętu. Poprawione progi po włączeniu monitora w starszym profilu.
- Sprawdzanie neutralności profilu docelowego na podstawie jego własnej kalibracji bez stanu filtrów poprzedniego profilu. Pomijanie pustych nazw w dopasowaniu procesów.
- Wybór źródła autostartu przy uruchomieniu, anulowanie oczekującego startu przy ręcznym uruchomieniu lub zakończeniu i otwieranie istniejącego okna opcją `--show`.
- Kopia poprzedniej konfiguracji w `profiles.json.bak`, pomijanie identycznych zapisów i instalator lokalny z wpisem w menu aplikacji.

## 0.5.2

- Wspólna stabilizacja wejścia w GUI i uinput. Powrót do środka sprawdzany na skalibrowanej próbce przed Anti-Jitter, z resetem zapamiętanej wartości i regulowaną histerezą. Balanced dla 11ff:0511 używa progów 4°/5°.
- Ustawianie środka z aktualnego odczytu w aktywnym profilu. Niezależne progi szumu, strefy spoczynku i maksimum oraz histereza gazu, hamulca i sprzęgła, również na osiach odwróconych i współdzielonych.
- Zestawy OFF, Low, Balanced, Strong i Custom. Nowe profile rozpoczynają z Balanced, pliki bez sekcji stabilizacji z OFF.
- Odtwarzanie krótkich naciśnięć i zwolnień z kolejki evdev, obsługa przejść krzyżaka, opcjonalny debounce z wyjątkami dla łopatek. Zachowano porównywanie końcowych raportów bez pustych synchronizacji.
- Monitor aktywności z dwoma dziennikami po 100 zdarzeń, licznikami tłumienia i etapami obróbki osi. Dodatkowe sprawdzenie stanu uchwytu po udanym EVIOCGRAB.
- Testy regresyjne centrowania, minuty symulowanego szumu, pedałów, kontry, równoczesnych osi, krótkich naciśnięć, utraty źródła i zgodności profili.

## 0.5.1

- Automatyczny tryb wyłączny zapamiętywany dla źródła, dostępny przy uruchomieniu Virtual Wheel z okna, zasobnika i po zalogowaniu. Zachowany ręczny tryb pojedynczego interfejsu.
- Sprawdzanie fizycznego rodzica USB w sysfs, tożsamości otwartych węzłów i możliwości evdev. Wycofanie częściowego przechwycenia po błędzie EVIOCGRAB i zatrzymanie wyjścia przy zmianie zestawu interfejsów USB w trybie automatycznym.
- Statusy wyjścia i przechwycenia, lista zajętych oraz pominiętych węzłów i przycisk zatrzymania awaryjnego w pasku bocznym.

## 0.5.0

- Opcjonalne dopasowanie profili do procesu, argumentu lub Steam AppID. Priorytet najnowszego procesu, powrót do poprzedniego profilu i kontrola neutralnego położenia osi.
- Zasobnik StatusNotifierItem z przywracaniem okna, zmianą profilu, obsługą Virtual Wheel i Emergency Stop. Ograniczone odświeżanie GUI oraz praca bez okna.
- Autostart XDG, opcjonalny start w zasobniku i automatyczne włączenie jednego wyjścia współdzielonego. Blokada drugiej instancji GUI.
- Diagnostyka zdarzeń evdev i uinput, czasu przetwarzania i osi skrętu. Wykresy z buforem cyklicznym, pauzą i eksportem CSV.
- Dziesięciosekundowy test stabilności oraz zalecenia Anti-Jitter i Center Snap do zastosowania w profilu.
- Zachowanie kolejki evdev przy ponownym skanowaniu, jawne zwalnianie przechwycenia i oczekiwanie na zakończenie wątku wejścia. Zachowana obsługa starszych profili.

## 0.4.0

- Opcjonalna kierownica `SWCC Virtual Wheel` przez uinput. Gry mogą odbierać skręt i pedały po kalibracji, filtracji i mapowaniu.
- Mapowanie 32 przycisków w profilach, obsługa krzyżaka i zgodność z profilami 0.3.0.
- Podgląd osi wyjściowych, włączanie i wyłączanie wyjścia oraz opcjonalny tryb wyłączny dla fizycznego interfejsu.
- Pomijanie własnego urządzenia przy wyszukiwaniu kontrolerów i wyłączenie wyjścia po utracie źródła.
- Testy mapowania, importu starszych profili i przesyłania rzeczywistych odczytów przez uinput do evdev.

## 0.3.0

- Pełne profile kalibracji dla poszczególnych interfejsów, automatyczny zapis i przywracanie ostatniego profilu.
- Tworzenie, edycja, usuwanie i ręczny wybór profili przypisanych do gier. Import i eksport JSON.
- Polski i angielski interfejs oraz widoki profili, ustawień i informacji o programie.
- Zgodność z wcześniejszym zapisem ustawień Anti-Jitter.

## 0.2.2

- Adaptive Center Calibration z ograniczeniem korekty do ±2° i resetowaniem adaptacji.
- Automatyczny próg Anti-Jitter i opcjonalny Center Snap.

## 0.2.1

- Adaptive Anti-Jitter z profilami Low, Balanced i Strong, regulacją siły i zapisem ustawień filtra.
- Równoczesny podgląd odczytów przed i po filtracji.

## 0.2.0

- Kreator kalibracji skrętu i pedałów, przypisywanie i odwracanie osi.
- Martwa strefa, czułość, krzywe reakcji oraz programowy zakres skrętu.

## 0.1.0

- Interfejs na Linuksie i Waylandzie, wykrywanie kontrolerów evdev oraz obsługa ponownego podłączania.
- Podgląd położenia kierownicy, osi i przycisków oraz diagnostyka `--list`.
