# Third-party components

The project's own code is covered by [LICENSE](LICENSE). These parts have their own terms.

| Part | Used for | Terms | How it arrives |
|---|---|---|---|
| [VB-CABLE](https://vb-cable.com) by VB-Audio | Virtual microphone on Windows and Mac | Donationware. If you find it useful, please support its author | The user downloads it |
| Rust crates listed in `Cargo.lock` (Tauri, cpal, tokio and others) | The program | Mostly MIT or Apache-2.0, see each crate | Compiled in |
| [RNNoise](https://github.com/xiph/rnnoise) through nnnoiseless | Noise removal | BSD-3-Clause | Compiled in |
| [Rubik](https://github.com/googlefonts/rubik) | Font | OFL-1.1, see `ui/fonts/OFL.txt` | Included |
| [flag-icons](https://github.com/lipis/flag-icons) | Flags | MIT, Copyright (c) 2013 Panayiotis Lipiridis | Included |
| Gemini, OpenAI and Palabra APIs | Cloud translation | Each provider's terms | The user's own key |
| [uv](https://github.com/astral-sh/uv), [Ollama](https://ollama.com), PyTorch | Local engine | MIT, Apache-2.0, BSD | Downloaded during local setup |
| [TranslateGemma](https://ai.google.dev/gemma/terms) | Local translation | Gemma Terms of Use | Downloaded during local setup |
| [ivrit.ai Whisper](https://huggingface.co/ivrit-ai/whisper-large-v3-turbo-ct2) | Hebrew recognition | Apache-2.0 | Downloaded during local setup |
| [Chatterbox](https://github.com/resemble-ai/chatterbox) | Local voice | MIT. Its output carries an inaudible watermark | Downloaded during local setup |
| [ZONOS3-Mini](https://huggingface.co/Zyphra/ZONOS3-Mini-hf), by Zyphra | Local voice in Ukrainian and in the languages where it is clearer | Apache-2.0, its code MIT. The licenses of its parts are on its page | Downloaded during local setup |
| [DictaBERT menaked](https://huggingface.co/dicta-il/dictabert-large-char-menaked), by Dicta | Hebrew vowel marks | [CC-BY-4.0](https://creativecommons.org/licenses/by/4.0/). Used as [converted to ONNX](https://github.com/thewh1teagle/dicta-onnx) by thewh1teagle | Downloaded during local setup |
| [Wikidata](https://www.wikidata.org) | English spelling of Hebrew names, in `local_engine/names.tsv` | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | Included |
| [hebrew-names](https://github.com/alumag/hebrew-names), from the Israel Central Bureau of Statistics | Which Hebrew names exist and how common they are, in the same file | Public domain | Included |
| [FrequencyWords](https://github.com/hermitdave/FrequencyWords) | Used to find names that are also ordinary words | [CC-BY-SA-4.0](https://creativecommons.org/licenses/by-sa/4.0/) | Not included |
| `core/voices` | The built-in man's and woman's voice | Computer voices made with Chatterbox, MIT. They are not recordings of a person | Included |
| `core/speech` | The sentence of the full check | Computer voices made with Chatterbox, MIT | Included |
