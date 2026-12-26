# Which models run on your computer, and why

Checked on 27 December 2026, only from the official pages linked below. Speed and quality claims are the makers' own unless a line says "measured here".

## Voices

| | [Chatterbox Multilingual](https://github.com/resemble-ai/chatterbox) | [VoxCPM2](https://huggingface.co/openbmb/VoxCPM2) | [GPT-SoVITS](https://github.com/RVC-Boss/GPT-SoVITS) | [Qwen3-TTS](https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-Base) |
|---|---|---|---|---|
| Languages | 23, Hebrew included | 30, Hebrew included | 5: English, Japanese, Korean, Cantonese, Chinese | 10: Chinese, English, Japanese, Korean, German, French, Russian, Portuguese, Spanish, Italian |
| Terms | MIT | Apache-2.0 | MIT | Apache-2.0 |
| Training on one voice | Official script, clips of 2 to 20 s | LoRA or full, "as little as 5–10 minutes" | "Just 1 minute" | Base models can be used for fine-tuning |
| Graphics memory | 3.6 GB together with Whisper (measured here) | About 8 GB | Not stated on the page | Not stated on the page |
| Speed | First sound after 0.75 to 0.85 s on an RTX 4060 Ti (measured here) | Real-time factor 0.3 on an RTX 4090 | Not compared | Not compared |
| State | **No longer maintained since August 2026** | Active | Active | Active |

**In use: Chatterbox.** It speaks every language that the local engine offers, fits next to speech recognition and translation on one card, and starts to speak within a second.

**To watch: VoxCPM2.** It is the only other one with Hebrew, and it is maintained. It needs about 8 GB for the voice alone, and its published speed is for a much faster card, so it has to be tried here before a switch.

GPT-SoVITS and Qwen3-TTS lack languages that the app already speaks.

## Simultaneous translation: Hibiki-Zero

[Hibiki-Zero](https://huggingface.co/kyutai/hibiki-zero-3b-pytorch-bf16) translates while a person is still speaking. It is **not used** here:

- It translates only from French, Spanish, Portuguese and German, and only to English.
- Its terms are CC BY-NC-SA 4.0, which excludes commercial use.
- Its package asks for 8 to 12 GB of graphics memory.

It would be worth another look if its languages or terms change.

## Training a voice

**Train my voice** changes only small extra matrices (LoRA) in the part of Chatterbox that chooses speech tokens. A tenth of the recordings is kept aside and never trained on: the best moment is chosen by them, and the window reports the measured likeness before and after, also when it did not improve. On an RTX 4060 Ti, about five minutes of speech took one to two minutes to train and 4 GB of graphics memory. This was measured with a computer voice, not with a person.
