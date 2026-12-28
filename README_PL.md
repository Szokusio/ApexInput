<p align="center">
  <a href="README.md">🇬🇧 English</a> | <strong>🇵🇱 Polski</strong>
</p>

<h1 align="center">
  <img src="packaging/swcc.png" width="84" alt=""><br>
  ApexInput
</h1>

<p align="center">
  Skalibruj kierownicę, dostosuj reakcję pedałów i przetestuj pada w Linuksie.<br>
  Połącz kierownicę, pedały USB i skrzynię biegów w jeden wirtualny kontroler do gier.
</p>

<p align="center">
  <a href="https://github.com/Szokusio/ApexInput/releases/tag/v1.2.0"><img alt="Wersja 1.2.0" src="https://img.shields.io/badge/version-1.2.0-49e2be?style=flat-square"></a>
  <a href="LICENSE"><img alt="GPL-3.0-only" src="https://img.shields.io/badge/license-GPL--3.0--only-86cfff?style=flat-square"></a>
  <img alt="Linux x86_64" src="https://img.shields.io/badge/Linux-x86__64-ffbf70?style=flat-square&amp;logo=linux">
  <img alt="Windows Preview" src="https://img.shields.io/badge/Windows-Preview-829dff?style=flat-square">
  <a href="Cargo.toml"><img alt="Rust, edycja 2024" src="https://img.shields.io/badge/Rust-2024-e4ecf8?style=flat-square&amp;logo=rust"></a>
</p>

<p align="center">
  <strong><a href="https://github.com/Szokusio/ApexInput/releases/download/v1.2.0/apexinput-1.2.0-x86_64.AppImage">Pobierz wersję dla Linuksa</a></strong> ·
  <a href="https://github.com/Szokusio/ApexInput/releases">Wszystkie wydania</a> ·
  <a href="docs/guide-pl.md">Instrukcja obsługi</a> ·
  <a href="CHANGELOG.md">Historia zmian</a>
</p>

<p align="center">
  <img src="docs/dashboard-pl.png" width="900" alt="Pulpit ApexInput z kątem skrętu i położeniem gazu, hamulca oraz sprzęgła"><br>
  <sub>Pulpit w Linuksie · Zrzut z testu interfejsu z przykładowymi odczytami</sub>
</p>

## Funkcje w Linuksie

- Kalibruj osobno skręt, gaz, hamulec i sprzęgło.
- Zmieniaj wirtualny zakres skrętu bez ponownej kalibracji kierownicy.
- Dostosuj martwe strefy, krzywe reakcji i filtry drgań.
- Przypisz przyciski i połącz urządzenia USB w **SWCC Virtual Wheel**.
- Automatycznie przełączaj profile dla gier działających w Linuksie i przez Proton.
- Obserwuj odczyty na żywo, testuj drążki pada i eksportuj historię skrętu do CSV.

## Platformy i urządzenia

| Platforma | Obsługa |
| --- | --- |
| **Linux x86_64** · Wayland | Kierownice, pedały i skrzynie biegów przez evdev. Korekty padów działają tylko w podglądzie. Brak obsługi Force Feedback. |
| **[Windows x64 Preview](https://github.com/Szokusio/ApexInput/releases/tag/windows-v1.0.3-preview.1)** · Wersja eksperymentalna | Tylko odczyty kontrolera i lokalna kalibracja. Brak wyjścia wirtualnego. |

Obsługa urządzenia zależy od sterownika. **Eksperymentalne** wykrywanie zakresu obrotu wymaga sterownika HID, który podaje kąt. Możesz też wpisać go ręcznie.

## Uruchomienie w Linuksie

Pobierz AppImage, zamknij starszą instancję i uruchom program jako zwykły użytkownik.

```sh
chmod +x apexinput-1.2.0-x86_64.AppImage
./apexinput-1.2.0-x86_64.AppImage --show
```

Wybierz **Urządzenia → Konfiguruj**. Język zmienisz w **Ustawieniach**.
Wyjście wirtualne wymaga prawa zapisu do `/dev/uinput`. Zobacz [uprawnienia i reguły udev](docs/guide-pl.md#dostęp).

## Kompilacja ze źródeł

Zainstaluj stabilną wersję Rust z Cargo i uruchom w Linuksie poniższe polecenia.

```sh
git clone https://github.com/Szokusio/ApexInput.git
cd ApexInput
cargo build --release --locked
./target/release/apexinput --show
```

## Licencja

© Szokusio1337 · [GPL-3.0-only](LICENSE) · [Autorzy i licencje archiwalnych zdjęć](assets/pads/credits.txt)
