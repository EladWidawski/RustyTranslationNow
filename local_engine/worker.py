"""Local engine: speech -> text (Whisper) -> translation (Ollama) -> cloned speech (Chatterbox).

Runs in its own Python 3.11 environment. Protocol: one JSON object per line.
  in : {"t":"config",...} once, then {"t":"audio","d":base64 PCM16 mono 16 kHz}
  out: ready | source | target | audio (PCM16, "sr") | error
"""
from __future__ import annotations

import base64
import json
import os
import queue
import re
import sys
import threading
import traceback
import urllib.request

import numpy as np

SR = 16000
OLLAMA = os.environ.get("LIVETRANSLATE_OLLAMA", "http://127.0.0.1:11434")
MODEL = "translategemma:4b"
TTS_CODES = {"pt-BR": "pt", "pt-PT": "pt", "zh-Hans": "zh", "zh-Hant": "zh"}
WHISPER_CODES = {"pt-BR": "pt", "pt-PT": "pt", "zh-Hans": "zh", "zh-Hant": "zh",
                 "fil": "tl", "jv": "jw"}
NAMES = {
    "ar": "Arabic", "da": "Danish", "de": "German", "el": "Greek", "en": "English",
    "es": "Spanish", "fi": "Finnish", "fr": "French", "he": "Hebrew", "hi": "Hindi",
    "it": "Italian", "ja": "Japanese", "ko": "Korean", "ms": "Malay", "nl": "Dutch",
    "no": "Norwegian", "pl": "Polish", "pt-BR": "Portuguese", "pt-PT": "Portuguese",
    "ru": "Russian", "sv": "Swedish", "sw": "Swahili", "tr": "Turkish",
    "zh-Hans": "Chinese", "zh-Hant": "Chinese",
}


class Segmenter:
    """Cuts the stream into utterances. `find(audio)` returns [(start, end)] in samples."""

    def __init__(self, find, silence=0.35, longest=12.0, step=0.1):
        self._find, self._silence = find, int(silence * SR)
        self._longest, self._step = int(longest * SR), int(step * SR)
        self._buffer, self._fresh = np.zeros(0, np.float32), 0

    def feed(self, samples: np.ndarray) -> np.ndarray | None:
        self._buffer = np.concatenate([self._buffer, samples])
        self._fresh += len(samples)
        if self._fresh < self._step:
            return None
        self._fresh = 0
        spans = self._find(self._buffer)
        if not spans:
            self._buffer = self._buffer[-SR // 2:]
            return None
        end = spans[-1][1]
        finished = len(self._buffer) - end >= self._silence
        if not finished and len(self._buffer) < self._longest:
            return None
        if not finished:  # a very long sentence: cut at its last pause if there is one
            end = spans[-2][1] if len(spans) > 1 else len(self._buffer)
        utterance = self._buffer[max(0, spans[0][0] - SR // 10): end]
        self._buffer = self._buffer[end:]
        return utterance if len(utterance) >= SR * 0.3 else None


def apply_glossary(text: str, glossary: dict[str, str]) -> str:
    """Whole-word replacement before translation, longest terms first."""
    terms = [t for t in sorted(glossary, key=len, reverse=True) if t.strip()]
    if not terms:
        return text
    pattern = re.compile(r"(?<!\w)(" + "|".join(map(re.escape, terms)) + r")(?!\w)", re.IGNORECASE)
    lower = {t.lower(): glossary[t] for t in terms}
    return pattern.sub(lambda m: lower.get(m.group(1).lower(), m.group(1)), text)


def translate(text: str, source: str, target: str) -> str:
    if source == target:
        return text
    a, b = NAMES.get(source, source), NAMES.get(target, target)
    prompt = (
        f"You are a professional {a} ({source}) to {b} ({target}) translator. Your goal is to "
        f"accurately convey the meaning and nuances of the original {a} text while adhering to "
        f"{b} grammar, vocabulary, and cultural sensitivities.\nProduce only the {b} translation, "
        f"without any additional explanations or commentary. Please translate the following {a} "
        f"text into {b}:\n\n\n{text}")
    body = {"model": MODEL, "messages": [{"role": "user", "content": prompt}], "stream": False,
            "keep_alive": "30m", "options": {"temperature": 0, "num_predict": 400, "num_ctx": 2048}}
    request = urllib.request.Request(f"{OLLAMA}/api/chat", json.dumps(body).encode(),
                                     {"Content-Type": "application/json"})
    with urllib.request.urlopen(request, timeout=60) as reply:
        return json.loads(reply.read())["message"]["content"].strip()


def sentences(text: str) -> list[str]:
    """Short pieces, so that the first one is heard while the rest is still being made."""
    pieces, out = re.split(r"(?<=[.!?。！？])\s*", text), []
    for piece in filter(None, (p.strip() for p in pieces)):
        if out and len(out[-1]) < 20:
            out[-1] += " " + piece
        else:
            out.append(piece)
    return out


class Models:
    def __init__(self, source: str, voice: str):
        import torch  # first: loads the CUDA libraries that CTranslate2 also needs

        if not torch.cuda.is_available():
            raise RuntimeError("CUDA is not available. Update the NVIDIA driver.")
        from chatterbox.mtl_tts import ChatterboxMultilingualTTS
        from faster_whisper import WhisperModel
        from faster_whisper.vad import VadOptions, get_speech_timestamps

        options = VadOptions(min_silence_duration_ms=250, speech_pad_ms=100)
        self.find = lambda audio: [
            (s["start"], s["end"]) for s in get_speech_timestamps(audio, options)]
        name = "ivrit-ai/whisper-large-v3-turbo-ct2" if source == "he" else "large-v3-turbo"
        self.language = WHISPER_CODES.get(source, source)
        self.whisper = WhisperModel(name, device="cuda", compute_type="int8_float16")
        self.tts = ChatterboxMultilingualTTS.from_pretrained(device="cuda")
        if voice and os.path.exists(voice):
            self.tts.prepare_conditionals(voice)

    def listen(self, audio: np.ndarray) -> str:
        segments, _ = self.whisper.transcribe(
            audio, language=self.language, beam_size=2, condition_on_previous_text=False,
            without_timestamps=True)
        return " ".join(s.text.strip() for s in segments
                        if s.no_speech_prob < 0.7 and s.avg_logprob > -1.2).strip()

    def speak(self, text: str, target: str) -> tuple[bytes, int]:
        wav = self.tts.generate(text, language_id=TTS_CODES.get(target, target))
        samples = wav.squeeze().detach().cpu().numpy()
        return (np.clip(samples, -1, 1) * 32767).astype("<i2").tobytes(), int(self.tts.sr)


def serve(lines, emit, make_models=Models, translator=translate) -> None:
    config = json.loads(next(lines))
    models = make_models(config["source"], config.get("voice", ""))
    translator("שלום" if config["source"] == "he" else "Hello", config["source"], config["target"])
    heard: queue.Queue = queue.Queue()
    said: queue.Queue = queue.Queue()

    def guard(step, source, sink):
        while (item := source.get()) is not None:
            try:
                step(item)
            except Exception:  # one bad sentence must not end the call
                traceback.print_exc()
        if sink is not None:
            sink.put(None)

    def understand(audio):
        text = models.listen(audio)
        if not text:
            return
        emit({"t": "source", "text": text})
        result = translator(apply_glossary(text, config.get("glossary", {})),
                            config["source"], config["target"])
        if result:
            emit({"t": "target", "text": result})
            for piece in sentences(result):
                said.put(piece)

    def voice(text):
        data, rate = models.speak(text, config["target"])
        emit({"t": "audio", "d": base64.b64encode(data).decode(), "sr": rate})

    threads = [threading.Thread(target=guard, args=(understand, heard, said), daemon=True),
               threading.Thread(target=guard, args=(voice, said, None), daemon=True)]
    for thread in threads:
        thread.start()
    emit({"t": "ready"})
    segmenter = Segmenter(models.find)
    for line in lines:
        message = json.loads(line)
        if message.get("t") == "audio":
            pcm = np.frombuffer(base64.b64decode(message["d"]), "<i2").astype(np.float32) / 32768
            utterance = segmenter.feed(pcm)
            if utterance is not None:
                heard.put(utterance)
    heard.put(None)
    for thread in threads:
        thread.join()


def self_test() -> None:
    models = Models("he", "")
    print("translation:", translate("שלום, מה שלומך?", "he", "en"))
    data, rate = models.speak("Hello, this is a test.", "en")
    if len(data) < rate:
        raise RuntimeError("The voice model produced no sound")
    models.find(np.zeros(SR, np.float32))
    models.listen(np.zeros(SR, np.float32))
    print("OK")


def main() -> int:
    if "--self-test" in sys.argv:
        self_test()
        return 0
    # Libraries print to stdout; keep the real one for the protocol only.
    wire = os.fdopen(os.dup(1), "wb", buffering=0)
    os.dup2(2, 1)
    sys.stdout = sys.stderr
    lock = threading.Lock()

    def emit(message: dict) -> None:
        with lock:
            wire.write(json.dumps(message).encode() + b"\n")

    try:
        serve(iter(sys.stdin.buffer.readline, b""), emit)
        return 0
    except Exception as exc:
        traceback.print_exc()
        emit({"t": "error", "text": f"{type(exc).__name__}: {exc}"})
        return 1


if __name__ == "__main__":
    sys.exit(main())
