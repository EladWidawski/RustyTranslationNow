<p align="center"><img src="docs/banner.svg" alt="RustyTranslationNow" width="100%"></p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-3b4a9c?style=for-the-badge" alt="Windows 10 | 11">
  <img src="https://img.shields.io/badge/macOS-14.2%2B-4c5fd0?style=for-the-badge" alt="macOS 14.2+">
  <img src="https://img.shields.io/badge/Linux-x86__64-2f8f6b?style=for-the-badge" alt="Linux x86_64">
  <img src="https://img.shields.io/badge/Rust-b7410e?style=for-the-badge&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/languages-78-2f8f6b?style=for-the-badge" alt="78 languages">
  <img src="https://img.shields.io/badge/license-all%20rights%20reserved-9c2f5c?style=for-the-badge" alt="All rights reserved">
</p>

<p align="center">
<img src="ui/flags/gb.svg" width="18" alt=""> <b>English</b> &nbsp;
<img src="ui/flags/il.svg" width="18" alt=""> <a href="docs/readme/README.he.md">עברית</a> &nbsp;
<img src="ui/flags/cn.svg" width="18" alt=""> <a href="docs/readme/README.zh.md">中文</a> &nbsp;
<img src="ui/flags/jp.svg" width="18" alt=""> <a href="docs/readme/README.ja.md">日本語</a> &nbsp;
<img src="ui/flags/ru.svg" width="18" alt=""> <a href="docs/readme/README.ru.md">Русский</a> &nbsp;
<img src="ui/flags/ua.svg" width="18" alt=""> <a href="docs/readme/README.uk.md">Українська</a> &nbsp;
<img src="ui/flags/es.svg" width="18" alt=""> <a href="docs/readme/README.es.md">Español</a> &nbsp;
<img src="ui/flags/de.svg" width="18" alt=""> <a href="docs/readme/README.de.md">Deutsch</a> &nbsp;
<img src="ui/flags/pl.svg" width="18" alt=""> <a href="docs/readme/README.pl.md">Polski</a> &nbsp;
<img src="ui/flags/fr.svg" width="18" alt=""> <a href="docs/readme/README.fr.md">Français</a>
</p>

<h3 align="center">Speak your language. People on Discord, Zoom or in a game hear you in theirs.</h3>
<p align="center">Free for personal use, for Windows, Mac and Linux. It runs on your computer, and there is no server of ours in the middle.</p>

<p align="center"><img src="docs/screenshot.png" alt="RustyTranslationNow" width="820"></p>

## ⚡ How it works

```mermaid
flowchart LR
    A["Your microphone"] --> B["Noise removal"] --> C["Live translation"] --> D["Virtual microphone"] --> E["Discord, Zoom, games"]
    style A fill:#3b4a9c,stroke:#3b4a9c,color:#ffffff
    style B fill:#4c5fd0,stroke:#4c5fd0,color:#ffffff
    style C fill:#b7410e,stroke:#b7410e,color:#ffffff
    style D fill:#9c2f5c,stroke:#9c2f5c,color:#ffffff
    style E fill:#2f8f6b,stroke:#2f8f6b,color:#ffffff
```

## ✨ Features

- 🎙️ **Three modes:** translation, your own voice, or mute, with global hotkeys and push-to-talk
- 💬 **Live captions**, also floating above other windows (games in borderless mode)
- 👂 **Understand others:** captions for what they say, in your language (cloud engines) · Windows, Linux
- 🔊 **Clear sound:** built-in noise removal, and an option to hear yourself
- 📇 **Hebrew names:** more than 12,000 first names and surnames keep their English spelling with the local engine: מעיין becomes Maayan, not "spring"
- 🗣️ **Your voice:** voice cloning with the local engine and Palabra; or a built-in man's or woman's voice
- 🎓 **Train your voice:** read sentences aloud for a few minutes, in any of seven languages, and the local voice is trained on your computer. Backup and deletion included
- 🔀 **Mix:** a cloud engine translates and your computer speaks, for a more personal voice
- 🎛️ **In control:** a daily limit for paid engines, profiles and transcript export
- 🪶 **Light:** closing the window while translating frees its memory, and the app stays in the tray
- 🛟 **Help when stuck:** an update check, and a fault report without keys, recordings or transcripts

<p align="center"><img src="docs/voice.png" alt="RustyTranslationNow" width="640"></p>

## 🚀 Install

1. Download the file for your system from [**Releases**](../../releases):

   | System | File | How to install |
   |---|---|---|
   | 🪟 **Windows** 10, 11 | `x64-setup.exe` | Run it. No installation wanted? Take the **portable** ZIP: it keeps its data in its own folder |
   | 🍎 **Mac**, macOS 14.2 or newer | `universal.dmg` | Open it and drag the app to **Applications** |
   | 🐧 **Linux**, 64-bit | `amd64.deb` or `amd64.AppImage` | Open the `.deb` with your software center, or make the `.AppImage` executable and run it |

2. Virtual microphone. **Windows and Mac:** install the free [**VB-CABLE**](https://vb-audio.com/Cable/) as administrator, then restart. **Linux:** nothing to install, the app makes it by itself.
3. Open **Settings > Engine**, choose an engine and paste its key.
4. Open **Computer check**. It tests everything the app needs and says what to fix.
5. In Discord, open **Settings > Voice & Video > Input device** and choose the virtual microphone: **CABLE Output** or **Rusty Mic** on Windows, **VB-Cable** on Mac, **Rusty-Mic** on Linux. Turn off noise suppression there.

> [!WARNING]
> The installer is not code-signed, so Windows may show a warning. Choose **More info**, then **Run anyway**. `SHA256SUMS.txt` lets you verify the file.
>
> **Mac:** if macOS blocks the app, open **System Settings > Privacy & Security** and choose **Open Anyway**. Allow the microphone, and **Input Monitoring** for the hotkeys.
>
> **Linux:** hotkeys work inside games in an X11 session. In Wayland they work only above some programs.

## 🧠 Engines

| Engine | Cost | Languages others can hear | Needs |
|---|---|:---:|---|
| 🔵 **Google Gemini** | Free, with a quota | **78** | A free key |
| 🟢 **OpenAI** | About $2 an hour | **13** | An API key |
| 🟣 **Palabra AI** | About $2.40 an hour | **About 35** | An API key |
| 🟠 **On my computer** | Free, no quota | **26** | NVIDIA card with 8GB, 16GB memory, 25GB disk |

> [!NOTE]
> An API key is separate from a ChatGPT or Gemini subscription. On Gemini's free tier, Google may use your audio to improve its products. If billing is off on the key's project, you are not charged. With the local engine, nothing you say leaves your computer.
>
> **On my computer** needs Windows or Linux. A Mac has no NVIDIA card, so use a cloud engine there. On Linux this engine is new and was not yet tried on a real NVIDIA card.

## ⏱️ About the delay

The app adds only a small fraction of a second. The rest is the translation service, which has to hear part of the sentence first, so expect roughly **one to three seconds**. The window shows the delay you really get.

> [!TIP]
> Tell people that they are hearing a translation, and record a voice sample only of yourself.

## 📜 License

**Copyright © 2026 EladWidawski. All rights reserved.** The source is public so that you can read it and check it. You may use the app for free, but you may not use the code to build a competing product, and you may not redistribute or sell it. The full terms are in [LICENSE](LICENSE). Third-party parts keep their own licenses: [THIRD_PARTY.md](THIRD_PARTY.md).
