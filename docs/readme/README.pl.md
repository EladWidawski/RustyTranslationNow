<p align="center"><img src="../../docs/banner.svg" alt="RustyTranslationNow" width="100%"></p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-3b4a9c?style=for-the-badge" alt="Windows 10 | 11">
  <img src="https://img.shields.io/badge/macOS-14.2%2B-4c5fd0?style=for-the-badge" alt="macOS 14.2+">
  <img src="https://img.shields.io/badge/Linux-x86__64-2f8f6b?style=for-the-badge" alt="Linux x86_64">
  <img src="https://img.shields.io/badge/Rust-b7410e?style=for-the-badge&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/languages-78-2f8f6b?style=for-the-badge" alt="78 languages">
  <img src="https://img.shields.io/badge/license-all%20rights%20reserved-9c2f5c?style=for-the-badge" alt="All rights reserved">
</p>

<p align="center">
<img src="../../ui/flags/gb.svg" width="18" alt=""> <a href="../../README.md">English</a> &nbsp;
<img src="../../ui/flags/il.svg" width="18" alt=""> <a href="README.he.md">עברית</a> &nbsp;
<img src="../../ui/flags/cn.svg" width="18" alt=""> <a href="README.zh.md">中文</a> &nbsp;
<img src="../../ui/flags/jp.svg" width="18" alt=""> <a href="README.ja.md">日本語</a> &nbsp;
<img src="../../ui/flags/ru.svg" width="18" alt=""> <a href="README.ru.md">Русский</a> &nbsp;
<img src="../../ui/flags/ua.svg" width="18" alt=""> <a href="README.uk.md">Українська</a> &nbsp;
<img src="../../ui/flags/es.svg" width="18" alt=""> <a href="README.es.md">Español</a> &nbsp;
<img src="../../ui/flags/de.svg" width="18" alt=""> <a href="README.de.md">Deutsch</a> &nbsp;
<img src="../../ui/flags/pl.svg" width="18" alt=""> <b>Polski</b> &nbsp;
<img src="../../ui/flags/fr.svg" width="18" alt=""> <a href="README.fr.md">Français</a>
</p>

<h3 align="center">Mów w swoim języku, a na Discordzie, Zoomie lub w grze usłyszą Cię w swoim.</h3>
<p align="center">Bezpłatnie do użytku osobistego, dla Windows, Mac i Linux. Aplikacja działa na Twoim komputerze, bez naszego serwera pośrodku.</p>

<p align="center"><img src="../../docs/screenshot.png" alt="RustyTranslationNow" width="820"></p>

## ⚡ Jak to działa

```mermaid
flowchart LR
    A["Twój mikrofon"] --> B["Redukcja szumów"] --> C["Tłumaczenie na żywo"] --> D["Wirtualny mikrofon"] --> E["Discord, Zoom, gry"]
    style A fill:#3b4a9c,stroke:#3b4a9c,color:#ffffff
    style B fill:#4c5fd0,stroke:#4c5fd0,color:#ffffff
    style C fill:#b7410e,stroke:#b7410e,color:#ffffff
    style D fill:#9c2f5c,stroke:#9c2f5c,color:#ffffff
    style E fill:#2f8f6b,stroke:#2f8f6b,color:#ffffff
```

## ✨ Funkcje

- 🎙️ **Trzy tryby:** tłumaczenie, własny głos lub wyciszenie, z globalnymi skrótami i trybem „naciśnij i mów”
- 💬 **Napisy na żywo**, także nad innymi oknami (gry w trybie bez ramki)
- 👂 **Zrozum innych:** napisy do ich wypowiedzi w Twoim języku (silniki w chmurze) · Windows, Linux
- 🔊 **Czysty dźwięk:** wbudowana redukcja szumów i możliwość słyszenia siebie
- 📇 **Hebrajskie imiona:** ponad 12 000 imion i nazwisk zachowuje angielską pisownię w silniku lokalnym: מעיין to Maayan, a nie „źródło”
- 🗣️ **Twój głos:** klonowanie głosu w silniku lokalnym i Palabra; albo wbudowany głos męski lub kobiecy
- 🎓 **Trening twojego głosu:** przez kilka minut czytasz zdania w jednym z siedmiu języków, a lokalny głos trenuje się na twoim komputerze. Z kopią i usuwaniem
- 🔀 **Połączenie:** silnik w chmurze tłumaczy, a mówi twój komputer, bardziej osobistym głosem
- 🎛️ **Kontrola:** dzienny limit dla płatnych silników, profile i eksport transkrypcji
- 🪶 **Lekkość:** zamknięcie okna podczas tłumaczenia zwalnia pamięć, a aplikacja zostaje w zasobniku
- 🛟 **Pomoc w razie problemu:** sprawdzanie aktualizacji i raport o błędzie bez kluczy, nagrań i transkrypcji

<p align="center"><img src="../../docs/voice.png" alt="RustyTranslationNow" width="640"></p>

## 🚀 Instalacja

1. Pobierz plik dla swojego systemu z [**Releases**](../../../../releases):

   | System | Plik | Jak zainstalować |
   |---|---|---|
   | 🪟 **Windows** 10, 11 | `x64-setup.exe` | Uruchom go. Bez instalacji? **Przenośny** ZIP trzyma dane we własnym folderze |
   | 🍎 **Mac**, macOS 14.2 lub nowszy | `universal.dmg` | Otwórz i przeciągnij aplikację do **Applications** |
   | 🐧 **Linux**, 64-bit | `amd64.deb` lub `amd64.AppImage` | Otwórz `.deb` w centrum oprogramowania albo nadaj `.AppImage` prawo wykonywania i uruchom |

2. Wirtualny mikrofon. **Windows i Mac:** zainstaluj jako administrator bezpłatny [**VB-CABLE**](https://vb-audio.com/Cable/) i uruchom komputer ponownie. **Linux:** nic nie trzeba instalować, aplikacja tworzy go sama.
3. Otwórz **Settings > Engine**, wybierz silnik i wklej jego klucz.
4. Otwórz **Computer check**. Test sprawdzi wszystko, czego potrzebuje aplikacja, i powie, co naprawić.
5. W Discordzie otwórz **Ustawienia > Głos i wideo > Urządzenie wejściowe** i wybierz wirtualny mikrofon: **CABLE Output** lub **Rusty Mic** w Windows, **VB-Cable** na Macu, **Rusty-Mic** w Linuksie. Wyłącz tam tłumienie szumów.

> [!WARNING]
> Instalator nie ma podpisu cyfrowego, więc Windows może wyświetlić ostrzeżenie. Wybierz **Więcej informacji**, a potem **Uruchom mimo to**. Plik można sprawdzić za pomocą `SHA256SUMS.txt`.
>
> **Mac:** jeśli macOS blokuje aplikację, otwórz **Ustawienia systemowe > Prywatność i ochrona** i wybierz **Otwórz mimo to**. Zezwól na mikrofon, a dla skrótów na **Monitorowanie wejścia**.
>
> **Linux:** w sesji X11 skróty działają też w grach. W Wayland działają tylko nad niektórymi programami.

## 🧠 Silniki

| Silnik | Koszt | Języki, które usłyszą inni | Wymagania |
|---|---|:---:|---|
| 🔵 **Google Gemini** | Bezpłatnie, z limitem | **78** | Bezpłatny klucz |
| 🟢 **OpenAI** | Około $2 za godzinę | **13** | Klucz API |
| 🟣 **Palabra AI** | Około $2.40 za godzinę | **Około 35** | Klucz API |
| 🟠 **Na moim komputerze** | Bezpłatnie, bez limitu | **26** | Karta NVIDIA z 8 GB, 16 GB pamięci, 25 GB na dysku |

> [!NOTE]
> Klucz API to coś innego niż subskrypcja ChatGPT lub Gemini. W bezpłatnym planie Gemini firma Google może używać Twojego dźwięku do ulepszania swoich produktów. Jeśli w projekcie klucza rozliczenia są wyłączone, nie poniesiesz opłat. W silniku lokalnym nic, co mówisz, nie opuszcza komputera.
>
> **Na moim komputerze** wymaga Windows lub Linuksa. Mac nie ma karty NVIDIA, więc użyj tam silnika w chmurze. W Linuksie ten silnik jest nowy i nie był jeszcze sprawdzony na prawdziwej karcie NVIDIA.

## ⏱️ O opóźnieniu

Sama aplikacja dodaje tylko ułamek sekundy. Reszta to usługa tłumaczenia, która musi najpierw usłyszeć część zdania, więc spodziewaj się mniej więcej **od jednej do trzech sekund**. Okno pokazuje rzeczywiste opóźnienie.

> [!TIP]
> Uprzedź innych, że słyszą tłumaczenie, i nagrywaj próbkę tylko własnego głosu.

## 📜 Licencja

**Copyright © 2026 EladWidawski. Wszelkie prawa zastrzeżone.** Kod źródłowy jest publiczny, aby można go było przeczytać i sprawdzić. Z aplikacji można korzystać bezpłatnie, ale nie wolno używać kodu do tworzenia konkurencyjnego produktu, rozpowszechniać go ani sprzedawać. Pełne warunki: [LICENSE](../../LICENSE). Komponenty innych autorów mają własne licencje: [THIRD_PARTY.md](../../THIRD_PARTY.md).
