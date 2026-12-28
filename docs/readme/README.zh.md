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
<img src="../../ui/flags/cn.svg" width="18" alt=""> <b>中文</b> &nbsp;
<img src="../../ui/flags/jp.svg" width="18" alt=""> <a href="README.ja.md">日本語</a> &nbsp;
<img src="../../ui/flags/ru.svg" width="18" alt=""> <a href="README.ru.md">Русский</a> &nbsp;
<img src="../../ui/flags/ua.svg" width="18" alt=""> <a href="README.uk.md">Українська</a> &nbsp;
<img src="../../ui/flags/es.svg" width="18" alt=""> <a href="README.es.md">Español</a> &nbsp;
<img src="../../ui/flags/de.svg" width="18" alt=""> <a href="README.de.md">Deutsch</a> &nbsp;
<img src="../../ui/flags/pl.svg" width="18" alt=""> <a href="README.pl.md">Polski</a> &nbsp;
<img src="../../ui/flags/fr.svg" width="18" alt=""> <a href="README.fr.md">Français</a>
</p>

<h3 align="center">说你的语言，让 Discord、Zoom 或游戏里的人听到他们的语言。</h3>
<p align="center">个人使用免费，支持 Windows、Mac 和 Linux。程序在你的电脑上运行，中间没有我们的服务器。</p>

<p align="center"><img src="../../docs/screenshot.png" alt="RustyTranslationNow" width="820"></p>

## ⚡ 工作原理

```mermaid
flowchart LR
    A["你的麦克风"] --> B["降噪"] --> C["实时翻译"] --> D["虚拟麦克风"] --> E["Discord、Zoom、游戏"]
    style A fill:#3b4a9c,stroke:#3b4a9c,color:#ffffff
    style B fill:#4c5fd0,stroke:#4c5fd0,color:#ffffff
    style C fill:#b7410e,stroke:#b7410e,color:#ffffff
    style D fill:#9c2f5c,stroke:#9c2f5c,color:#ffffff
    style E fill:#2f8f6b,stroke:#2f8f6b,color:#ffffff
```

## ✨ 功能

- 🎙️ **三种模式：** 翻译、原声或静音，支持全局快捷键和按键说话
- 💬 **实时字幕**，也可悬浮在其他窗口之上（游戏需使用无边框模式）
- 👂 **听懂对方：** 把对方的话显示为你的语言的字幕（云端引擎） · Windows, Linux
- 🔊 **声音清晰：** 内置降噪，并可监听自己的声音
- 📇 **希伯来语姓名：** 使用本地引擎时，12,000 多个名字和姓氏会保留其英文拼写：מעיין 会译为 Maayan，而不是“泉水”
- 🗣️ **你的声音：** 本地引擎和 Palabra 支持声音克隆，也可选择内置的男声或女声
- 🎓 **训练您的声音：** 用七种语言之一朗读几分钟句子，本地语音就会在您的电脑上完成训练，支持备份和删除
- 🔀 **混合模式：** 云端引擎翻译，由您的电脑发声，声音更个性化
- 🎛️ **尽在掌控：** 付费引擎每日限额、配置档案和文字记录导出
- 🪶 **轻量：** 翻译时关闭窗口可释放内存，程序仍留在托盘中
- 🛟 **遇到问题时：** 检查更新，以及不含密钥、录音和文字记录的故障报告

<p align="center"><img src="../../docs/voice.png" alt="RustyTranslationNow" width="640"></p>

## 🚀 安装

1. 从 [**Releases**](../../../../releases) 下载适合你系统的文件：

   | 系统 | 文件 | 安装方法 |
   |---|---|---|
   | 🪟 **Windows** 10, 11 | `x64-setup.exe` | 运行它。不想安装？可以使用**便携版** ZIP，数据保存在它自己的文件夹中 |
   | 🍎 **Mac**, macOS 14.2 或更高版本 | `universal.dmg` | 打开后把应用拖到 **Applications** |
   | 🐧 **Linux**, 64-bit | `amd64.deb` 或 `amd64.AppImage` | 用软件中心打开 `.deb`，或将 `.AppImage` 设为可执行后运行 |

2. 虚拟麦克风。**Windows 和 Mac：** 以管理员身份安装免费的 [**VB-CABLE**](https://vb-audio.com/Cable/)，然后重启电脑。**Linux：** 无需安装，应用会自动创建。
3. 打开 **Settings > Engine**，选择引擎并粘贴密钥。
4. 打开 **Computer check**。它会检查应用所需的一切，并告诉你要修复什么。
5. 在 Discord 中打开 **设置 > 语音和视频 > 输入设备**，选择虚拟麦克风（Windows 为 **CABLE Output** 或 **Rusty Mic**，Mac 为 **VB-Cable**，Linux 为 **Rusty-Mic**），并关闭那里的噪音抑制。

> [!WARNING]
> 安装程序没有代码签名，Windows 可能会显示警告。请点击 **更多信息**，然后点击 **仍要运行**。可用 `SHA256SUMS.txt` 校验文件。
>
> **Mac：** 如果 macOS 阻止该应用，请打开 **系统设置 > 隐私与安全性**，选择 **仍要打开**。请允许使用麦克风；快捷键需要允许 **输入监控**。
>
> **Linux：** 在 X11 会话中，快捷键在游戏里也有效。在 Wayland 中只在部分程序上有效。

## 🧠 翻译引擎

| 引擎 | 费用 | 对方可听到的语言 | 需要 |
|---|---|:---:|---|
| 🔵 **Google Gemini** | 免费，有配额 | **78** | 免费密钥 |
| 🟢 **OpenAI** | 每小时约 $2 | **13** | API 密钥 |
| 🟣 **Palabra AI** | 每小时约 $2.40 | **约 35** | API 密钥 |
| 🟠 **在我的电脑上** | 免费，无配额 | **26** | 8GB 显存的 NVIDIA 显卡、16GB 内存、25GB 磁盘空间 |

> [!NOTE]
> API 密钥与 ChatGPT 或 Gemini 订阅是分开的。使用 Gemini 免费层级时，Google 可能会用你的音频改进其产品。如果密钥所属项目未启用结算，则不会收费。使用本地引擎时，你说的话不会离开你的电脑。
>
> **在我的电脑上** 需要 Windows 或 Linux。Mac 没有 NVIDIA 显卡，请使用云端引擎。此引擎在 Linux 上是新功能，尚未在真实的 NVIDIA 显卡上试过。

## ⏱️ 关于延迟

应用本身只增加极短的延迟。其余来自翻译服务，它需要先听到句子的一部分，因此预计约为 **1 到 3 秒**。窗口会显示实际延迟。

> [!TIP]
> 请告诉对方他们听到的是翻译，并且只录制你自己的声音样本。

## 📜 许可

**Copyright © 2026 EladWidawski。保留所有权利。** 源代码公开，供你阅读和检查。你可以免费使用本应用，但不得用这些代码开发竞争产品，也不得再分发或出售。完整条款见 [LICENSE](../../LICENSE)。第三方组件沿用各自的许可：[THIRD_PARTY.md](../../THIRD_PARTY.md)。
