<p align="center"><img src="../../docs/banner.svg" alt="RustyTranslationNow" width="100%"></p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-3b4a9c?style=for-the-badge" alt="Windows 10 | 11">
  <img src="https://img.shields.io/badge/Rust-b7410e?style=for-the-badge&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/languages-78-2f8f6b?style=for-the-badge" alt="78 languages">
  <img src="https://img.shields.io/badge/license-all%20rights%20reserved-9c2f5c?style=for-the-badge" alt="All rights reserved">
</p>

<p align="center">
<img src="../../ui/flags/gb.svg" width="18" alt=""> <a href="../../README.md">English</a> &nbsp;
<img src="../../ui/flags/il.svg" width="18" alt=""> <a href="README.he.md">עברית</a> &nbsp;
<img src="../../ui/flags/cn.svg" width="18" alt=""> <a href="README.zh.md">中文</a> &nbsp;
<img src="../../ui/flags/jp.svg" width="18" alt=""> <a href="README.ja.md">日本語</a> &nbsp;
<img src="../../ui/flags/ru.svg" width="18" alt=""> <b>Русский</b> &nbsp;
<img src="../../ui/flags/ua.svg" width="18" alt=""> <a href="README.uk.md">Українська</a> &nbsp;
<img src="../../ui/flags/es.svg" width="18" alt=""> <a href="README.es.md">Español</a> &nbsp;
<img src="../../ui/flags/de.svg" width="18" alt=""> <a href="README.de.md">Deutsch</a> &nbsp;
<img src="../../ui/flags/pl.svg" width="18" alt=""> <a href="README.pl.md">Polski</a> &nbsp;
<img src="../../ui/flags/fr.svg" width="18" alt=""> <a href="README.fr.md">Français</a>
</p>

<h3 align="center">Говорите на своём языке, а в Discord, Zoom или игре вас услышат на своём.</h3>
<p align="center">Бесплатно для личного использования, для Windows 10 и 11. Программа работает на вашем компьютере, без нашего сервера посередине.</p>

<p align="center"><img src="../../docs/screenshot.png" alt="RustyTranslationNow" width="820"></p>

## ⚡ Как это работает

```mermaid
flowchart LR
    A["Ваш микрофон"] --> B["Шумоподавление"] --> C["Живой перевод"] --> D["Виртуальный микрофон"] --> E["Discord, Zoom, игры"]
    style A fill:#3b4a9c,stroke:#3b4a9c,color:#ffffff
    style B fill:#4c5fd0,stroke:#4c5fd0,color:#ffffff
    style C fill:#b7410e,stroke:#b7410e,color:#ffffff
    style D fill:#9c2f5c,stroke:#9c2f5c,color:#ffffff
    style E fill:#2f8f6b,stroke:#2f8f6b,color:#ffffff
```

## ✨ Возможности

- 🎙️ **Три режима:** перевод, ваш голос или без звука, с глобальными горячими клавишами и рацией
- 💬 **Живые субтитры**, в том числе поверх других окон (игры в режиме без рамки)
- 👂 **Понимать других:** субтитры к их речи на вашем языке (облачные движки)
- 🔊 **Чистый звук:** встроенное шумоподавление и возможность слышать себя
- 🗣️ **Ваш голос:** клонирование голоса в локальном движке и Palabra; или встроенный мужской или женский голос
- 🎓 **Обучение вашего голоса:** несколько минут читаете фразы вслух на одном из семи языков, и локальный голос обучается на вашем компьютере. Есть копия и удаление
- 🔀 **Сочетание:** облачный движок переводит, а говорит ваш компьютер, более личным голосом
- 🎛️ **Контроль:** дневной лимит для платных движков, профили и экспорт расшифровки
- 🪶 **Лёгкость:** если закрыть окно во время перевода, память освободится, а программа останется в трее
- 🛟 **Если что-то не работает:** проверка обновлений и отчёт об ошибке без ключей, записей и расшифровок

<p align="center"><img src="../../docs/voice.png" alt="RustyTranslationNow" width="640"></p>

## 🚀 Установка

1. Скачайте установщик из [**Releases**](../../../../releases) и запустите его. Программа называется **RustyTranslationNow**. Не хотите устанавливать? Есть **портативный** ZIP: он хранит данные в своей папке.
2. Установите бесплатный виртуальный микрофон [**VB-CABLE**](https://vb-audio.com/Cable/) от имени администратора и перезагрузите компьютер.
3. Откройте **Settings > Engine**, выберите движок и вставьте его ключ.
4. Откройте **Computer check**. Проверка покажет, всё ли готово и что исправить.
5. В Discord откройте **Настройки > Голос и видео > Устройство ввода** и выберите **CABLE Output** (**Rusty Mic**). Отключите там шумоподавление.

> [!WARNING]
> Установщик не имеет цифровой подписи, поэтому Windows может показать предупреждение. Нажмите **Подробнее**, затем **Выполнить в любом случае**. Файл можно проверить по `SHA256SUMS.txt`.

## 🧠 Движки перевода

| Движок | Цена | Языков для собеседников | Что нужно |
|---|---|:---:|---|
| 🔵 **Google Gemini** | Бесплатно, с квотой | **78** | Бесплатный ключ |
| 🟢 **OpenAI** | Около $2 в час | **13** | Ключ API |
| 🟣 **Palabra AI** | Около $2.40 в час | **Около 35** | Ключ API |
| 🟠 **На моём компьютере** | Бесплатно, без квоты | **25** | Видеокарта NVIDIA с 8 ГБ, 16 ГБ памяти, 25 ГБ на диске |

> [!NOTE]
> Ключ API не входит в подписку ChatGPT или Gemini. На бесплатном тарифе Gemini компания Google может использовать ваше аудио для улучшения своих продуктов. Если в проекте ключа не включена оплата, деньги не списываются. С локальным движком ваша речь не покидает компьютер.

## ⏱️ О задержке

Сама программа добавляет лишь малую долю секунды. Остальное занимает сервис перевода, которому нужно сначала услышать часть фразы, поэтому ожидайте примерно **от одной до трёх секунд**. Реальная задержка видна в окне.

> [!TIP]
> Предупреждайте людей, что они слышат перевод, и записывайте образец только своего голоса.

## 📜 Лицензия

**Copyright © 2026 EladWidawski. Все права защищены.** Исходный код открыт для чтения и проверки. Программой можно пользоваться бесплатно, но нельзя использовать код для создания конкурирующего продукта, распространять или продавать его. Полные условия: [LICENSE](../../LICENSE). У сторонних компонентов свои лицензии: [THIRD_PARTY.md](../../THIRD_PARTY.md).
