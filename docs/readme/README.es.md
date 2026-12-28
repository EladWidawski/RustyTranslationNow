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
<img src="../../ui/flags/es.svg" width="18" alt=""> <b>Español</b> &nbsp;
<img src="../../ui/flags/de.svg" width="18" alt=""> <a href="README.de.md">Deutsch</a> &nbsp;
<img src="../../ui/flags/pl.svg" width="18" alt=""> <a href="README.pl.md">Polski</a> &nbsp;
<img src="../../ui/flags/fr.svg" width="18" alt=""> <a href="README.fr.md">Français</a>
</p>

<h3 align="center">Habla en tu idioma y en Discord, Zoom o un juego te oirán en el suyo.</h3>
<p align="center">Gratis para uso personal, para Windows, Mac y Linux. Funciona en tu ordenador, sin ningún servidor nuestro de por medio.</p>

<p align="center"><img src="../../docs/screenshot.png" alt="RustyTranslationNow" width="820"></p>

## ⚡ Cómo funciona

```mermaid
flowchart LR
    A["Tu micrófono"] --> B["Reducción de ruido"] --> C["Traducción en vivo"] --> D["Micrófono virtual"] --> E["Discord, Zoom, juegos"]
    style A fill:#3b4a9c,stroke:#3b4a9c,color:#ffffff
    style B fill:#4c5fd0,stroke:#4c5fd0,color:#ffffff
    style C fill:#b7410e,stroke:#b7410e,color:#ffffff
    style D fill:#9c2f5c,stroke:#9c2f5c,color:#ffffff
    style E fill:#2f8f6b,stroke:#2f8f6b,color:#ffffff
```

## ✨ Funciones

- 🎙️ **Tres modos:** traducción, tu propia voz o silencio, con atajos globales y pulsar para hablar
- 💬 **Subtítulos en vivo**, también flotando sobre otras ventanas (juegos en modo sin bordes)
- 👂 **Entiende a los demás:** subtítulos de lo que dicen, en tu idioma (motores en la nube) · Windows, Linux
- 🔊 **Sonido limpio:** reducción de ruido integrada y opción de oírte
- 📇 **Nombres hebreos:** más de 12 000 nombres y apellidos conservan su grafía inglesa con el motor local: מעיין se convierte en Maayan, no en «manantial»
- 🗣️ **Tu voz:** clonación de voz con el motor local y Palabra; o una voz integrada de hombre o de mujer
- 🎓 **Entrena tu voz:** lee frases en voz alta unos minutos, en uno de siete idiomas, y la voz local se entrena en tu ordenador. Incluye copia de seguridad y borrado
- 🔀 **Mixto:** un motor en la nube traduce y tu ordenador habla, con una voz más personal
- 🎛️ **Bajo control:** límite diario para motores de pago, perfiles y exportación de transcripciones
- 🪶 **Ligera:** al cerrar la ventana mientras traduce se libera memoria, y la app sigue en la bandeja
- 🛟 **Ayuda si algo falla:** comprobación de actualizaciones e informe de errores sin claves, grabaciones ni transcripciones

<p align="center"><img src="../../docs/voice.png" alt="RustyTranslationNow" width="640"></p>

## 🚀 Instalación

1. Descarga el archivo para tu sistema desde [**Releases**](../../../../releases):

   | Sistema | Archivo | Cómo instalar |
   |---|---|---|
   | 🪟 **Windows** 10, 11 | `x64-setup.exe` | Ejecútalo. ¿Sin instalar? Usa el ZIP **portátil**: guarda sus datos en su propia carpeta |
   | 🍎 **Mac**, macOS 14.2 o posterior | `universal.dmg` | Ábrelo y arrastra la app a **Applications** |
   | 🐧 **Linux**, 64-bit | `amd64.deb` o `amd64.AppImage` | Abre el `.deb` con tu centro de software, o haz ejecutable el `.AppImage` y ejecútalo |

2. Micrófono virtual. **Windows y Mac:** instala como administrador el gratuito [**VB-CABLE**](https://vb-audio.com/Cable/) y reinicia. **Linux:** no hay que instalar nada, la app lo crea sola.
3. Abre **Settings > Engine**, elige un motor y pega su clave.
4. Abre **Computer check**. Comprueba todo lo que la app necesita e indica qué corregir.
5. En Discord, abre **Ajustes > Voz y vídeo > Dispositivo de entrada** y elige el micrófono virtual: **CABLE Output** o **Rusty Mic** en Windows, **VB-Cable** en Mac, **Rusty-Mic** en Linux. Desactiva allí la supresión de ruido.

> [!WARNING]
> El instalador no tiene firma digital, así que Windows puede mostrar un aviso. Elige **Más información** y luego **Ejecutar de todas formas**. Puedes verificar el archivo con `SHA256SUMS.txt`.
>
> **Mac:** si macOS bloquea la app, abre **Ajustes del Sistema > Privacidad y seguridad** y elige **Abrir igualmente**. Permite el micrófono y, para los atajos, **Monitorización de entrada**.
>
> **Linux:** en una sesión X11 los atajos funcionan también en los juegos. En Wayland solo funcionan sobre algunos programas.

## 🧠 Motores

| Motor | Precio | Idiomas que oirán los demás | Requisitos |
|---|---|:---:|---|
| 🔵 **Google Gemini** | Gratis, con cuota | **78** | Una clave gratuita |
| 🟢 **OpenAI** | Unos $2 por hora | **13** | Una clave de API |
| 🟣 **Palabra AI** | Unos $2.40 por hora | **Unos 35** | Una clave de API |
| 🟠 **En mi ordenador** | Gratis, sin cuota | **26** | Tarjeta NVIDIA de 8 GB, 16 GB de memoria, 25 GB de disco |

> [!NOTE]
> Una clave de API es independiente de una suscripción a ChatGPT o Gemini. En el nivel gratuito de Gemini, Google puede usar tu audio para mejorar sus productos. Si la facturación está desactivada en el proyecto de la clave, no se te cobra. Con el motor local, nada de lo que dices sale de tu ordenador.
>
> **En mi ordenador** necesita Windows o Linux. Un Mac no tiene tarjeta NVIDIA, así que usa allí un motor en la nube. En Linux este motor es nuevo y aún no se ha probado con una tarjeta NVIDIA real.

## ⏱️ Sobre el retraso

La app añade solo una pequeña fracción de segundo. El resto es el servicio de traducción, que primero debe oír parte de la frase, así que espera aproximadamente **de uno a tres segundos**. La ventana muestra el retraso real.

> [!TIP]
> Avisa a los demás de que están oyendo una traducción y graba solo muestras de tu propia voz.

## 📜 Licencia

**Copyright © 2026 EladWidawski. Todos los derechos reservados.** El código es público para que puedas leerlo y comprobarlo. Puedes usar la app gratis, pero no puedes usar el código para crear un producto competidor, ni redistribuirlo o venderlo. Las condiciones completas están en [LICENSE](../../LICENSE). Los componentes de terceros conservan sus licencias: [THIRD_PARTY.md](../../THIRD_PARTY.md).
