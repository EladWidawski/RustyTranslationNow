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
<img src="../../ui/flags/pl.svg" width="18" alt=""> <a href="README.pl.md">Polski</a> &nbsp;
<img src="../../ui/flags/fr.svg" width="18" alt=""> <b>Français</b>
</p>

<h3 align="center">Parlez votre langue : sur Discord, Zoom ou en jeu, on vous entend dans la sienne.</h3>
<p align="center">Gratuit pour un usage personnel, pour Windows, Mac et Linux. L'application tourne sur votre ordinateur, sans serveur à nous entre les deux.</p>

<p align="center"><img src="../../docs/screenshot.png" alt="RustyTranslationNow" width="820"></p>

## ⚡ Comment ça marche

```mermaid
flowchart LR
    A["Votre micro"] --> B["Réduction du bruit"] --> C["Traduction en direct"] --> D["Micro virtuel"] --> E["Discord, Zoom, jeux"]
    style A fill:#3b4a9c,stroke:#3b4a9c,color:#ffffff
    style B fill:#4c5fd0,stroke:#4c5fd0,color:#ffffff
    style C fill:#b7410e,stroke:#b7410e,color:#ffffff
    style D fill:#9c2f5c,stroke:#9c2f5c,color:#ffffff
    style E fill:#2f8f6b,stroke:#2f8f6b,color:#ffffff
```

## ✨ Fonctionnalités

- 🎙️ **Trois modes :** traduction, votre propre voix ou muet, avec raccourcis globaux et appuyer pour parler
- 💬 **Sous-titres en direct**, y compris au-dessus des autres fenêtres (jeux en mode sans bordure)
- 👂 **Comprendre les autres :** sous-titres de ce qu'ils disent, dans votre langue (moteurs cloud) · Windows, Linux
- 🔊 **Son clair :** réduction du bruit intégrée et possibilité de vous entendre
- 📇 **Noms hébreux :** plus de 12 000 prénoms et noms de famille gardent leur orthographe anglaise avec le moteur local : מעיין devient Maayan, et non « source »
- 🗣️ **Votre voix :** clonage vocal avec le moteur local et Palabra ; ou une voix intégrée d'homme ou de femme
- 🎓 **Entraînez votre voix :** lisez des phrases à voix haute pendant quelques minutes, dans une des sept langues proposées, et la voix locale s'entraîne sur votre PC. Sauvegarde et suppression incluses
- 🔀 **Mixte :** un moteur cloud traduit et votre PC parle, avec une voix plus personnelle
- 🎛️ **Sous contrôle :** limite quotidienne pour les moteurs payants, profils et export des transcriptions
- 🪶 **Légère :** fermer la fenêtre pendant la traduction libère de la mémoire, et l'application reste dans la zone de notification
- 🛟 **En cas de problème :** recherche de mise à jour et rapport d'erreur sans clés, enregistrements ni transcriptions

<p align="center"><img src="../../docs/voice.png" alt="RustyTranslationNow" width="640"></p>

## 🚀 Installation

1. Téléchargez le fichier pour votre système depuis [**Releases**](../../../../releases) :

   | Système | Fichier | Installation |
   |---|---|---|
   | 🪟 **Windows** 10, 11 | `x64-setup.exe` | Lancez-le. Sans installation ? Le ZIP **portable** garde ses données dans son propre dossier |
   | 🍎 **Mac**, macOS 14.2 ou plus récent | `universal.dmg` | Ouvrez-le et glissez l'application dans **Applications** |
   | 🐧 **Linux**, 64-bit | `amd64.deb` ou `amd64.AppImage` | Ouvrez le `.deb` avec votre logithèque, ou rendez l'`.AppImage` exécutable et lancez-la |

2. Micro virtuel. **Windows et Mac :** installez en tant qu'administrateur le [**VB-CABLE**](https://vb-audio.com/Cable/) gratuit, puis redémarrez. **Linux :** rien à installer, l'application le crée elle-même.
3. Ouvrez **Settings > Engine**, choisissez un moteur et collez sa clé.
4. Ouvrez **Computer check**. Le test vérifie tout ce dont l'application a besoin et indique quoi corriger.
5. Dans Discord, ouvrez **Paramètres > Voix et vidéo > Périphérique d'entrée** et choisissez le micro virtuel : **CABLE Output** ou **Rusty Mic** sous Windows, **VB-Cable** sur Mac, **Rusty-Mic** sous Linux. Désactivez-y la suppression du bruit.

> [!WARNING]
> L'installateur n'est pas signé, Windows peut donc afficher un avertissement. Choisissez **Informations complémentaires**, puis **Exécuter quand même**. `SHA256SUMS.txt` permet de vérifier le fichier.
>
> **Mac :** si macOS bloque l'application, ouvrez **Réglages Système > Confidentialité et sécurité** et choisissez **Ouvrir quand même**. Autorisez le micro et, pour les raccourcis, la **Surveillance de l'entrée**.
>
> **Linux :** dans une session X11, les raccourcis marchent aussi dans les jeux. Sous Wayland, ils ne marchent que par-dessus certains programmes.

## 🧠 Moteurs

| Moteur | Prix | Langues entendues par les autres | Prérequis |
|---|---|:---:|---|
| 🔵 **Google Gemini** | Gratuit, avec quota | **78** | Une clé gratuite |
| 🟢 **OpenAI** | Environ $2 par heure | **13** | Une clé API |
| 🟣 **Palabra AI** | Environ $2.40 par heure | **Environ 35** | Une clé API |
| 🟠 **Sur mon ordinateur** | Gratuit, sans quota | **26** | Carte NVIDIA de 8 Go, 16 Go de mémoire, 25 Go de disque |

> [!NOTE]
> Une clé API est distincte d'un abonnement ChatGPT ou Gemini. Avec l'offre gratuite de Gemini, Google peut utiliser votre audio pour améliorer ses produits. Si la facturation est désactivée sur le projet de la clé, rien ne vous est facturé. Avec le moteur local, rien de ce que vous dites ne quitte votre ordinateur.
>
> **Sur mon ordinateur** demande Windows ou Linux. Un Mac n'a pas de carte NVIDIA, utilisez-y un moteur cloud. Sous Linux, ce moteur est nouveau et n'a pas encore été essayé sur une vraie carte NVIDIA.

## ⏱️ À propos du délai

L'application n'ajoute qu'une petite fraction de seconde. Le reste vient du service de traduction, qui doit d'abord entendre une partie de la phrase : comptez environ **une à trois secondes**. La fenêtre affiche le délai réel.

> [!TIP]
> Prévenez les autres qu'ils entendent une traduction, et n'enregistrez que votre propre voix comme échantillon.

## 📜 Licence

**Copyright © 2026 EladWidawski. Tous droits réservés.** Le code source est public pour que vous puissiez le lire et le vérifier. Vous pouvez utiliser l'application gratuitement, mais pas utiliser le code pour créer un produit concurrent, ni le redistribuer ou le vendre. Conditions complètes : [LICENSE](../../LICENSE). Les composants tiers gardent leurs propres licences : [THIRD_PARTY.md](../../THIRD_PARTY.md).
