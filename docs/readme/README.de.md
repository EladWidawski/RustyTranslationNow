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
<img src="../../ui/flags/de.svg" width="18" alt=""> <b>Deutsch</b> &nbsp;
<img src="../../ui/flags/pl.svg" width="18" alt=""> <a href="README.pl.md">Polski</a> &nbsp;
<img src="../../ui/flags/fr.svg" width="18" alt=""> <a href="README.fr.md">Français</a>
</p>

<h3 align="center">Sprich deine Sprache, und auf Discord, Zoom oder im Spiel hört man dich in der eigenen.</h3>
<p align="center">Kostenlos für den privaten Gebrauch, für Windows, Mac und Linux. Die App läuft auf deinem Computer, ohne einen Server von uns dazwischen.</p>

<p align="center"><img src="../../docs/screenshot.png" alt="RustyTranslationNow" width="820"></p>

## ⚡ So funktioniert es

```mermaid
flowchart LR
    A["Dein Mikrofon"] --> B["Rauschunterdrückung"] --> C["Live-Übersetzung"] --> D["Virtuelles Mikrofon"] --> E["Discord, Zoom, Spiele"]
    style A fill:#3b4a9c,stroke:#3b4a9c,color:#ffffff
    style B fill:#4c5fd0,stroke:#4c5fd0,color:#ffffff
    style C fill:#b7410e,stroke:#b7410e,color:#ffffff
    style D fill:#9c2f5c,stroke:#9c2f5c,color:#ffffff
    style E fill:#2f8f6b,stroke:#2f8f6b,color:#ffffff
```

## ✨ Funktionen

- 🎙️ **Drei Modi:** Übersetzung, eigene Stimme oder stumm, mit globalen Tastenkürzeln und Push-to-Talk
- 💬 **Live-Untertitel**, auch schwebend über anderen Fenstern (Spiele im randlosen Modus)
- 👂 **Andere verstehen:** Untertitel zu dem, was sie sagen, in deiner Sprache (Cloud-Engines) · Windows, Linux
- 🔊 **Klarer Klang:** integrierte Rauschunterdrückung und die Option, dich selbst zu hören
- 📇 **Hebräische Namen:** Über 12.000 Vor- und Nachnamen behalten mit der lokalen Engine ihre englische Schreibweise: מעיין wird zu Maayan, nicht zu „Quelle“
- 🗣️ **Deine Stimme:** Stimmklonen mit der lokalen Engine und Palabra; oder eine eingebaute Männer- oder Frauenstimme
- 🎓 **Eigene Stimme trainieren:** Lies ein paar Minuten Sätze in einer von sieben Sprachen vor, und die lokale Stimme wird auf deinem PC trainiert. Mit Sicherung und Löschen
- 🔀 **Gemischt:** Eine Cloud-Engine übersetzt und dein PC spricht, mit persönlicherer Stimme
- 🎛️ **Alles im Griff:** Tageslimit für kostenpflichtige Engines, Profile und Export von Transkripten
- 🪶 **Schlank:** Wird das Fenster beim Übersetzen geschlossen, wird Speicher frei, und die App bleibt im Infobereich
- 🛟 **Hilfe bei Problemen:** Updateprüfung und ein Fehlerbericht ohne Schlüssel, Aufnahmen oder Transkripte

<p align="center"><img src="../../docs/voice.png" alt="RustyTranslationNow" width="640"></p>

## 🚀 Installation

1. Lade die Datei für dein System unter [**Releases**](../../../../releases) herunter:

   | System | Datei | Installation |
   |---|---|---|
   | 🪟 **Windows** 10, 11 | `x64-setup.exe` | Starte sie. Lieber ohne Installation? Das **portable** ZIP speichert seine Daten im eigenen Ordner |
   | 🍎 **Mac**, macOS 14.2 oder neuer | `universal.dmg` | Öffne es und ziehe die App nach **Applications** |
   | 🐧 **Linux**, 64-bit | `amd64.deb` oder `amd64.AppImage` | Öffne die `.deb` mit der Softwareverwaltung, oder mache das `.AppImage` ausführbar und starte es |

2. Virtuelles Mikrofon. **Windows und Mac:** Installiere das kostenlose [**VB-CABLE**](https://vb-audio.com/Cable/) als Administrator und starte neu. **Linux:** Nichts zu installieren, die App erstellt es selbst.
3. Öffne **Settings > Engine**, wähle eine Engine und füge ihren Schlüssel ein.
4. Öffne **Computer check**. Die Prüfung testet alles Nötige und sagt, was zu beheben ist.
5. Öffne in Discord **Einstellungen > Sprache & Video > Eingabegerät** und wähle das virtuelle Mikrofon: **CABLE Output** oder **Rusty Mic** unter Windows, **VB-Cable** am Mac, **Rusty-Mic** unter Linux. Schalte dort die Rauschunterdrückung aus.

> [!WARNING]
> Das Installationsprogramm ist nicht signiert, daher kann Windows warnen. Wähle **Weitere Informationen** und dann **Trotzdem ausführen**. Mit `SHA256SUMS.txt` lässt sich die Datei prüfen.
>
> **Mac:** Blockiert macOS die App, öffne **Systemeinstellungen > Datenschutz & Sicherheit** und wähle **Dennoch öffnen**. Erlaube das Mikrofon und für Tastenkürzel die **Eingabeüberwachung**.
>
> **Linux:** In einer X11-Sitzung funktionieren Tastenkürzel auch in Spielen. Unter Wayland funktionieren sie nur über manchen Programmen.

## 🧠 Engines

| Engine | Kosten | Sprachen, die andere hören | Voraussetzung |
|---|---|:---:|---|
| 🔵 **Google Gemini** | Kostenlos, mit Kontingent | **78** | Ein kostenloser Schlüssel |
| 🟢 **OpenAI** | Etwa $2 pro Stunde | **13** | Ein API-Schlüssel |
| 🟣 **Palabra AI** | Etwa $2.40 pro Stunde | **Etwa 35** | Ein API-Schlüssel |
| 🟠 **Auf meinem Computer** | Kostenlos, ohne Kontingent | **26** | NVIDIA-Karte mit 8 GB, 16 GB Arbeitsspeicher, 25 GB Speicherplatz |

> [!NOTE]
> Ein API-Schlüssel ist unabhängig von einem ChatGPT- oder Gemini-Abo. In der kostenlosen Stufe von Gemini darf Google dein Audio zur Verbesserung seiner Produkte nutzen. Ist die Abrechnung im Projekt des Schlüssels deaktiviert, entstehen keine Kosten. Mit der lokalen Engine verlässt nichts, was du sagst, deinen Computer.
>
> **Auf meinem Computer** braucht Windows oder Linux. Ein Mac hat keine NVIDIA-Karte, nutze dort eine Cloud-Engine. Unter Linux ist diese Engine neu und wurde noch nicht mit einer echten NVIDIA-Karte ausprobiert.

## ⏱️ Zur Verzögerung

Die App selbst fügt nur einen Bruchteil einer Sekunde hinzu. Der Rest ist der Übersetzungsdienst, der erst einen Teil des Satzes hören muss. Rechne also mit ungefähr **einer bis drei Sekunden**. Das Fenster zeigt die tatsächliche Verzögerung.

> [!TIP]
> Sag den anderen, dass sie eine Übersetzung hören, und nimm nur Proben deiner eigenen Stimme auf.

## 📜 Lizenz

**Copyright © 2026 EladWidawski. Alle Rechte vorbehalten.** Der Quellcode ist öffentlich, damit du ihn lesen und prüfen kannst. Du darfst die App kostenlos nutzen, aber den Code nicht für ein Konkurrenzprodukt verwenden, weiterverbreiten oder verkaufen. Die vollständigen Bedingungen stehen in [LICENSE](../../LICENSE). Für Komponenten Dritter gelten deren Lizenzen: [THIRD_PARTY.md](../../THIRD_PARTY.md).
