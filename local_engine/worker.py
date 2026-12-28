"""Local engine: speech -> text (Whisper) -> translation (Ollama) -> cloned speech (Chatterbox).

Runs in its own Python 3.11 environment. Protocol: one JSON object per line.
  in : {"t":"config",...} once, then {"t":"audio","d":base64 PCM16 mono 16 kHz}
       with "say": true in config: {"t":"say","text":...} and only the voice is loaded
  out: ready | source | target | audio (PCM16, "sr", in parts) | steps (seconds) | notice | error
"""
from __future__ import annotations

import base64
import json
import os
import queue
import re
import sys
import threading
import time
import traceback
import urllib.error
import urllib.request

import numpy as np

SR = 16000
OLLAMA = os.environ.get("LIVETRANSLATE_OLLAMA", "http://127.0.0.1:11434")
MODEL = "translategemma:4b"
VOICES = os.environ.get("LIVETRANSLATE_VOICES", "")  # the folder of ZONOS3-Mini, or nothing
MARKS = os.environ.get("LIVETRANSLATE_MARKS", "")  # the folder of the model that adds Hebrew vowel marks
TTS_CODES = {"pt-BR": "pt", "pt-PT": "pt", "zh-Hans": "zh", "zh-Hant": "zh"}
WHISPER_CODES = {"pt-BR": "pt", "pt-PT": "pt", "zh-Hans": "zh", "zh-Hant": "zh",
                 "fil": "tl", "jv": "jw"}
NAMES = {
    "ar": "Arabic", "da": "Danish", "de": "German", "el": "Greek", "en": "English",
    "es": "Spanish", "fi": "Finnish", "fr": "French", "he": "Hebrew", "hi": "Hindi",
    "it": "Italian", "ja": "Japanese", "ko": "Korean", "ms": "Malay", "nl": "Dutch",
    "no": "Norwegian", "pl": "Polish", "pt-BR": "Portuguese", "pt-PT": "Portuguese",
    "ru": "Russian", "sv": "Swedish", "sw": "Swahili", "tr": "Turkish", "uk": "Ukrainian",
    "zh-Hans": "Chinese", "zh-Hant": "Chinese",
}


# Fast answers sooner; accurate waits for whole sentences and works longer on each step.
FAST = {"silence": 0.3, "patience": 0.9, "longest": 6.0, "beam": 1, "steps": 5, "first": 24, "next": 20}
ACCURATE = {"silence": 0.9, "patience": 1.5, "longest": 12.0, "beam": 5, "steps": 8, "first": 32, "next": 32}


# A recording of the user is often in another language than the translation. Then the usual 0.5 speaks too fast.
OWN_VOICE = 0.35


def tighten(audio: np.ndarray, spans) -> np.ndarray:
    """Without the long pauses, around which Whisper mishears words. Short ones are left as they were spoken."""
    joined = [list(spans[0])]
    for start, end in spans[1:]:
        if start - joined[-1][1] < SR // 2:
            joined[-1][1] = end
        else:
            joined.append([start, end])
    spans, side, parts = joined, SR // 8, []
    for i, (start, end) in enumerate(spans):
        left = max(0, start - (SR // 10 if i == 0 else min(side, (start - spans[i - 1][1]) // 2)))
        right = end if i == len(spans) - 1 else end + min(side, (spans[i + 1][0] - end) // 2)
        parts.append(audio[left:right])
    return np.concatenate(parts)


def complete(text: str) -> bool:
    """Whisper ends a whole sentence with a mark, and usually leaves it out when someone stopped in the middle."""
    return text.rstrip("\"'\u201d\u201c\u05f4 \u202c").endswith((".", "!", "?", "\u3002", "\uff01", "\uff1f", "\u061f")) and not text.endswith("...")


FILLERS = re.compile("(?:[\u05d0\u05d4]+|\u05d0\u05d5+|\u05d5|\u05d0?[\u05de\u05dd]+|\u05d4+[\u05de\u05dd]+|a+h*|u+[hm]+|e+r*[hm]+|o+h+|h*m+|[\u0430\u044d\u0435]+|[\u0433\u0445]?\u043c+)", re.IGNORECASE)


def is_speech(text: str, sure: float, language: str = "he") -> bool:
    """Whisper always finds words, also in a cough or a hum: "thank you" more than anything. Then it is not sure of them:
    -0.6 and less, while real single words had -0.4 and more, and whole sentences -0.2. Its own answer to "was there
    speech?" is always yes. In other languages it is less sure of real words too, down to -0.65. A hum that it writes as a hum is not worth translating either."""
    words = re.findall(r"[^\W_]+", text)
    if all(FILLERS.fullmatch(word) for word in words):
        return False
    return sure > (-1.0 if len(words) > 3 else -0.5 if language == "he" else -0.8)


class Segmenter:
    """Cuts the stream into utterances. `find(audio)` returns [(start, end)] in samples. After a short silence
    `whole(utterance)` says if the sentence is over. If not, it is cut only after `patience`: people stop to think
    in the middle of a sentence, and half a sentence is misheard and mistranslated."""

    def __init__(self, find, silence=0.35, longest=12.0, step=0.1, patience=None, whole=lambda _: True):
        self._find, self._silence = find, int(silence * SR)
        self._patience, self._whole, self._asked = int((patience or silence) * SR), whole, 0
        self._longest, self._step = int(longest * SR), int(step * SR)
        self._buffer, self._fresh = np.zeros(0, np.float32), 0
        self.waited = 0.0  # seconds from the end of the last utterance until it was cut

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
        quiet = len(self._buffer) - end
        finished = quiet >= self._patience
        # The end moves a little while more silence arrives, and by much more when speech goes on.
        if not finished and quiet >= self._silence and abs(end - self._asked) > SR // 5:
            self._asked = end
            finished = self._whole(tighten(self._buffer, spans))
        if not finished and len(self._buffer) < self._longest:
            return None
        if not finished:  # a very long sentence: cut at its last pause if there is one
            spans = spans[:-1] if len(spans) > 1 else [(spans[0][0], len(self._buffer))]
            end = spans[-1][1]
        utterance = tighten(self._buffer, spans)
        self._asked = 0
        self._buffer = self._buffer[end:]
        self.waited = len(self._buffer) / SR
        return utterance if len(utterance) >= SR * 0.3 else None


def apply_glossary(text: str, glossary: dict[str, str]) -> str:
    """Whole-word replacement before translation, longest terms first."""
    terms = [t for t in sorted(glossary, key=len, reverse=True) if t.strip()]
    if not terms:
        return text
    pattern = re.compile(r"(?<!\w)(" + "|".join(map(re.escape, terms)) + r")(?!\w)", re.IGNORECASE)
    lower = {t.lower(): glossary[t] for t in terms}
    return pattern.sub(lambda m: lower.get(m.group(1).lower(), m.group(1)), text)


class HebrewNames:
    """Writes people's names in English letters before the translation, which then keeps them. Otherwise "Maayan" turned
    into "spring", "Maya" or "student". Many Hebrew names are also ordinary words, so for these the language model is asked
    what the word means in the sentence."""

    BEFORE = ("ו", "ל", "ש", "ב", "מ", "כ", "ול", "וש", "וב", "ומ", "של")  # and, to, that, in, from, like
    QUESTION = (
        "In spoken Hebrew, many first names and surnames are also ordinary words. Decide if the word is a person's name in "
        "the sentence. Answer person or thing.\n\n" + "".join(
            f"Sentence: {sentence}\nWord: {word}\nAnswer: {answer}\n\n" for sentence, word, answer in (
                ("דקל סיפר לי בדיחה.", "דקל", "person"), ("יש דקל גבוה בחצר.", "דקל", "thing"),
                ("ורד, תסגרי את הדלת.", "ורד", "person"), ("קיבלתי ורד אדום.", "ורד", "thing"),
                ("אני גפן ואני מתל אביב.", "גפן", "person"), ("נגה צור עובדת איתנו.", "צור", "person"),
                ("ראיתי את ארז בחדר.", "ארז", "person"), ("ארז הוא סוג של עץ.", "ארז", "thing"))))
    WORD = re.compile(r"[\u05d0-\u05ea]+(?:['\u05f3\"\u05f4][\u05d0-\u05ea]+)*['\u05f3]?")

    def __init__(self, path: str, ask=None):
        """Each line: the name, its English spelling as a first name and as a surname, whether it is clear ("="), has to be
        asked about ("?"), is so common a word that it is asked about only next to a surname or a comma ("!"), or counts
        only after a first name ("+"), and the letters that make another word before it."""
        self.ask, self.names, self.longest = ask or self.ask_model, {}, 1
        with open(path, encoding="utf-8") as lines:
            for line in lines:
                name, first, last, kind, never = line.rstrip("\n").split("\t")
                self.names[name] = first, last, kind, never.split()
                self.longest = max(self.longest, name.count(" ") + 1)

    def ask_model(self, sentence: str, word: str) -> bool:
        return chat(f"{self.QUESTION}Sentence: {sentence}\nWord: {word}\nAnswer:", 4).lower().startswith("person")

    def likely(self, text: str, words, i: int) -> bool:
        """Next to it is a surname, or a comma as when someone is called, or "my name is"."""
        follows = self.names.get(words[i + 1].group()) if i + 1 < len(words) else None
        return bool(text[words[i].end():words[i].end() + 1] == "," or follows and follows[1] and follows[2] in "=?"
                    or re.search(r"(קוראים ל\S+|שמי|שמו|שמה|השם שלי|השם שלו|השם שלה|בשם)( הוא| היא)? $", text[:words[i].start()]))

    def candidates(self, word: str):
        """The word as it is, then without the small words that Hebrew writes together with it."""
        yield "", word
        for before in self.BEFORE:
            if word.startswith(before) and len(word) > len(before) + 1:
                yield before, word[len(before):]

    def __call__(self, text: str) -> str:
        words = list(self.WORD.finditer(text))
        out, at, i, after_first, asked = [], 0, 0, False, 0
        while i < len(words):
            found = None
            for size in range(min(self.longest, len(words) - i), 0, -1):
                part = words[i:i + size]
                if any(text[a.end():b.start()] not in (" ", "-") for a, b in zip(part, part[1:])):
                    continue
                whole = " ".join(w.group() for w in part).replace("\u05f3", "'")
                for before, name in self.candidates(whole):
                    entry = self.names.get(name)
                    if not entry or before in entry[3]:
                        continue
                    first, last, kind, _ = entry
                    joined = after_first and last and not before  # a surname right after a first name
                    if kind == "+" and not joined:
                        continue
                    if kind == "!" and not joined and not self.likely(text, words, i):
                        continue
                    if name == "ברוך" and not joined and re.match(" (השם|הבא|הבאה|הוא)", text[words[i].end():]):
                        continue  # "thank God", "welcome"
                    if kind in "?!" and not joined:
                        if asked == 4:
                            continue
                        asked += 1
                        if not self.ask(text, name):
                            continue
                    found = size, before, (last if joined else first or last), bool(first) and not joined
                    break
                if found:
                    break
            if not found:
                after_first, i = False, i + 1
                continue
            size, before, english, after_first = found
            end = words[i + size - 1].end()
            out += [text[at:words[i].start()], before + "-" if before else "", english]
            at, i = end, i + size
            after_first = after_first and i < len(words) and text[end:words[i].start()] == " "
        return "".join(out) + text[at:]


_names = None


def hebrew_names(text: str) -> str:
    """The text with its names in English letters, or as it is when the list is missing or fails."""
    global _names
    try:
        if _names is None:
            path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "names.tsv")
            _names = HebrewNames(path) if os.path.exists(path) else False
        return _names(text) if _names else text
    except Exception:
        traceback.print_exc()
        return text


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
    return chat(prompt, 400)


def chat(prompt: str, longest: int) -> str:
    """One answer of the language model on this computer."""
    body = {"model": MODEL, "messages": [{"role": "user", "content": prompt}], "stream": False,
            "keep_alive": "30m", "options": {"temperature": 0, "num_predict": longest, "num_ctx": 2048}}
    request = urllib.request.Request(f"{OLLAMA}/api/chat", json.dumps(body).encode(),
                                     {"Content-Type": "application/json"})
    for wait in (1, 3, 0):  # right after a restart the graphics card may still be full of the previous engine
        try:
            with urllib.request.urlopen(request, timeout=60) as reply:
                return json.loads(reply.read())["message"]["content"].strip()
        except urllib.error.HTTPError as error:
            print(f"translation: {error} {error.read()[:500]!r}", file=sys.stderr)
            if error.code < 500 or not wait:
                raise
            time.sleep(wait)


def sentences(text: str) -> list[str]:
    """Short pieces, so that the first one is heard while the rest is still being made."""
    pieces, out = re.split(r"(?<=[.!?。！？])\s*", text), []
    for piece in filter(None, (p.strip() for p in pieces)):
        if out and len(out[-1]) < 20:
            out[-1] += " " + piece
        else:
            out.append(piece)
    return out


def speech_share(samples: np.ndarray) -> float:
    """How much of a recording is louder than a whisper, from 0 to 1."""
    frames = samples[: len(samples) // 1600 * 1600].reshape(-1, 1600)
    return float((np.sqrt((frames ** 2).mean(axis=1)) > 0.006).mean()) if len(frames) else 0.0


def adapter_places(transformer):
    """The layers that training changes, by name."""
    for i, layer in enumerate(transformer.layers):
        for name in ("q_proj", "k_proj", "v_proj", "o_proj"):
            yield f"{i}.{name}", getattr(layer.self_attn, name)


def strength_of(path) -> float:
    """How much of the training to use. Training also learns how fast someone reads, and all of it can make the
    voice too fast to follow, so the trainer measures that. Older trainings were not measured: a little of them."""
    from safetensors import safe_open

    with safe_open(str(path), framework="pt") as file:
        return float(file.metadata().get("strength", 0.3))


def adapt(transformer, path, strength: float) -> None:
    """Adds what training learned to the weights. Speaking takes as long as before."""
    import torch
    from safetensors import safe_open

    with safe_open(str(path), framework="pt") as file, torch.no_grad():
        scale = float(file.metadata()["scale"])
        for name, layer in adapter_places(transformer):
            a, b = (file.get_tensor(f"{name}.{x}").to(layer.weight) for x in "ab")
            layer.weight += b @ a * scale * strength


class VowelMarks:
    """Adds vowel marks to Hebrew, with Dicta's model: the voice learned Hebrew with them, and guesses without."""

    DOT = "\u05bc"
    VOWELS = [chr(c) for c in range(0x05B0, 0x05BC)]
    # What each output stands for: nothing, a silent letter, then the marks.
    KINDS = ["", "", DOT, *VOWELS, *map(DOT.__add__, VOWELS), "\u05c7", DOT + "\u05c7"]

    def __init__(self, folder: str):
        import onnxruntime
        from tokenizers import Tokenizer

        options = onnxruntime.SessionOptions()
        options.intra_op_num_threads = 4  # leaves processor time for a game
        self.letters = Tokenizer.from_file(os.path.join(folder, "tokenizer.json"))
        self.model = onnxruntime.InferenceSession(os.path.join(folder, "dicta-1.0.onnx"), options,
                                                  providers=["CPUExecutionProvider"])

    def __call__(self, text: str) -> str:
        text = re.sub("[\u05b0-\u05bd\u05c1\u05c2\u05c7]", "", text)
        read = self.letters.encode(text)
        ids = np.array([read.ids], np.int64)
        kinds, shins = self.model.run(["nikud_logits", "shin_logits"], {
            "input_ids": ids, "attention_mask": np.ones_like(ids), "token_type_ids": np.zeros_like(ids)})
        return self.join(text, read.offsets, kinds[0].argmax(-1), shins[0].argmax(-1))

    @classmethod
    def join(cls, text: str, places, kinds, shins) -> str:
        made = list(text)
        for (start, end), kind, shin in zip(places, kinds, shins):
            if end - start == 1 and "א" <= text[start] <= "ת":
                made[start] += ("\u05c1\u05c2"[shin] if text[start] == "ש" else "") + cls.KINDS[kind]
        return "".join(made)


_marks = None


def hebrew_marks(text: str) -> str:
    """The text with vowel marks, or as it is when the model is missing or fails."""
    global _marks
    try:
        if _marks is None:
            _marks = VowelMarks(MARKS) if os.path.isdir(MARKS) else False
        return _marks(text) if _marks else text
    except Exception:
        traceback.print_exc()
        _marks = False
        return text


class Voice:
    """Chatterbox, heard while it is still being made: speech tokens are turned into sound in
    parts, and each part is blended into the one before it."""

    LOOK_AHEAD = 3  # tokens that the sound model keeps back until more arrive
    OVERLAP = 8  # mel frames of 20 ms that two parts share

    def __init__(self, tts, steps: int = 5, first: int = 24, next: int = 20):
        """`first` and `next` are the tokens in each part; 25 are one second of speech."""
        import chatterbox.models.tokenizers.tokenizer as library
        import torch

        library.add_hebrew_diacritics = hebrew_marks
        self.torch, self.tts, self.steps, self.sr = torch, tts, steps, int(tts.sr)
        self.first, self.next = first, next
        self.guidance = 0.5  # how closely the text is followed; less is slower and calmer
        flow = tts.s3gen.flow.decoder
        noise = torch.randn(1, 80, 6000, device=tts.device)

        def decode(mu, mask, n_timesteps, temperature=1.0, spks=None, cond=None, noised_mels=None, meanflow=False):
            # The same noise for every part of a sentence, or its parts would not fit together.
            span = torch.linspace(0, 1, n_timesteps + 1, device=mu.device, dtype=mu.dtype)
            span = 1 - torch.cos(span * 0.5 * torch.pi)
            z = noise[:, :, : mu.size(2)].to(mu.dtype)
            # One sentence, no padding. The library's own mask is too long for an unfinished one.
            mask = torch.ones_like(mu[:, :1])
            return flow.solve_euler(z, t_span=span, mu=mu, mask=mask, spks=spks, cond=cond, meanflow=False), None

        flow.forward = decode
        self.speed_up(tts.t3.tfmr)
        size = self.OVERLAP * 480
        fade = np.hamming(2 * size).astype(np.float32)
        self.fade_in, self.fade_out = fade[:size], fade[size:]

    @staticmethod
    def speed_up(model):
        """Slow attention, which also reports its weights, only in the layers that are watched.
        The results are the same."""
        import copy

        from chatterbox.models.t3.inference.alignment_stream_analyzer import LLAMA_ALIGNED_HEADS

        watched = copy.copy(model.config)
        watched._attn_implementation = "eager"
        for layer, _ in LLAMA_ALIGNED_HEADS:
            model.layers[layer].self_attn.config = watched
        plain = model.forward

        def forward(*args, **options):
            single = options["inputs_embeds"].size(1) == 1  # the first step also needs a mask
            model.config._attn_implementation = "sdpa" if single else "eager"
            return plain(*args, **options)

        model.forward = forward

    def use_voice(self, path: str):
        self.tts.prepare_conditionals(path)

    def reference(self) -> dict:
        """The voice to imitate, at most 4 seconds of it: every part of a sentence goes through it again."""
        voice = self.tts.conds.gen
        n = min(100, voice["prompt_token"].size(1), voice["prompt_feat"].size(1) // 2)
        return {**voice, "prompt_token": voice["prompt_token"][:, -n:], "prompt_feat": voice["prompt_feat"][:, -2 * n:],
                "prompt_token_len": self.torch.full_like(voice["prompt_token_len"], n)}

    def tokens(self, text: str, language: str):
        """Speech tokens, one by one. The library's own loop, which only returns at the end and
        leaves its hooks behind, so that every sentence was slower than the one before."""
        import torch.nn.functional as F
        from chatterbox.models.t3.inference.alignment_stream_analyzer import LLAMA_ALIGNED_HEADS, AlignmentStreamAnalyzer
        from chatterbox.models.t3.inference.t3_hf_backend import T3HuggingfaceBackend
        from chatterbox.mtl_tts import punc_norm
        from transformers.generation.logits_process import MinPLogitsWarper, RepetitionPenaltyLogitsProcessor

        torch, t3 = self.torch, self.tts.t3
        ids = self.tts.tokenizer.text_to_tokens(punc_norm(text), language_id=language).to(self.tts.device)
        ids = F.pad(F.pad(torch.cat([ids, ids]), (1, 0), value=t3.hp.start_text_token), (0, 1), value=t3.hp.stop_text_token)
        start = t3.hp.start_speech_token
        embeds, before = t3.prepare_input_embeds(t3_cond=self.tts.conds.t3, text_tokens=ids,
                                                 speech_tokens=start * torch.ones_like(ids[:, :1]), cfg_weight=self.guidance)
        hooks = [dict(layer.self_attn._forward_hooks) for layer in t3.tfmr.layers]
        try:
            watcher = AlignmentStreamAnalyzer(t3.tfmr, None, text_tokens_slice=(before, before + ids.size(-1)),
                                              alignment_layer_idx=9, eos_idx=t3.hp.stop_speech_token)
            for slot, (index, head) in enumerate(LLAMA_ALIGNED_HEADS):
                layer = t3.tfmr.layers[index].self_attn
                for key in [k for k in layer._forward_hooks if k not in hooks[index]]:
                    del layer._forward_hooks[key]  # each waits for the graphics card; ours do not

                def keep(_module, _input, output, slot=slot, head=head):
                    watcher.last_aligned_attns[slot] = output[1][0, head]

                layer.register_forward_hook(keep)
            model = T3HuggingfaceBackend(config=t3.cfg, llama=t3.tfmr, speech_enc=t3.speech_emb,
                                         speech_head=t3.speech_head, alignment_stream_analyzer=watcher)
            likely, fresh = MinPLogitsWarper(min_p=0.05), RepetitionPenaltyLogitsProcessor(penalty=2.0)
            made = torch.tensor([[start]], device=embeds.device)
            step = t3.speech_emb(made) + t3.speech_pos_emb.get_fixed_embedding(0)
            step, past, last = torch.cat([embeds, torch.cat([step, step])], dim=1), None, start
            for i in range(1000):
                out = model(inputs_embeds=step, past_key_values=past, use_cache=True, output_attentions=True,
                            output_hidden_states=True, return_dict=True)
                past = out.past_key_values
                with_text, without = out.logits[0:1, -1], out.logits[1:2, -1]
                logits = watcher.step(with_text + self.guidance * (with_text - without), next_token=last)
                logits = likely(made, fresh(made, logits) / 0.8)
                token = torch.multinomial(torch.softmax(logits.float(), dim=-1), num_samples=1)
                last = int(token)
                if last == t3.hp.stop_speech_token:
                    return
                made = torch.cat([made, token], dim=1)
                if last < 6561:  # the rest are not sounds
                    yield last
                step = t3.speech_emb(token) + t3.speech_pos_emb.get_fixed_embedding(i + 1)
                step = torch.cat([step, step])
        finally:
            for layer, old in zip(t3.tfmr.layers, hooks):
                kept = layer.self_attn._forward_hooks
                for key in [k for k in kept if k not in old]:
                    del kept[key]

    def stream(self, text: str, language: str):
        """Sound in parts, as float samples."""
        torch, gen = self.torch, self.tts.s3gen
        done, tail, held, tokens = 0, None, None, []
        reference = self.reference()

        def sound(final: bool):
            nonlocal done, tail, held
            all_tokens = torch.tensor([tokens], device=self.tts.device)
            mel = gen.flow_inference(all_tokens, ref_dict=reference, n_cfm_timesteps=self.steps, finalize=final)
            new = mel[:, :, done:]
            done = mel.size(2)
            if tail is not None:
                new = torch.cat([tail[0], new], dim=2)
            wave, source = gen.hift_inference(new.to(gen.dtype), None if tail is None else tail[1])
            size = self.OVERLAP * 480
            tail = new[:, :, -self.OVERLAP:], source[:, :, -size:]
            wave = wave.squeeze().float().cpu().numpy()
            # The mark that says "made by a computer", as in the library. Before blending, so that
            # the parts still meet without a click.
            wave = np.array(self.tts.watermarker.apply_watermark(wave, sample_rate=self.sr), np.float32)[: len(wave)]
            if held is None:
                quiet = gen.trim_fade.cpu().numpy()
                wave[: len(quiet)] *= quiet[: len(wave)]
            else:
                wave[:size] = wave[:size] * self.fade_in + held * self.fade_out
            if final:
                return wave
            held = wave[-size:]
            return wave[:-size]

        goal = self.first
        with torch.inference_mode():
            for token in self.tokens(text, language):
                tokens.append(token)
                if len(tokens) >= goal:
                    yield sound(False)
                    goal = len(tokens) + self.next
            if len(tokens) > self.LOOK_AHEAD:
                yield sound(True)


class Zonos:
    """ZONOS3-Mini: clearer than Chatterbox, and speaks Ukrainian. The model's own `generate` returns only a whole
    sentence. Here its sound comes in parts, while the rest is still being made."""

    RATE = 15  # frames in one second of speech
    CODES = {"en": "en_us"}
    # Where people would understand it at least as well as Chatterbox: words that Whisper misheard, new and old voice.
    # English 5 and 10%, German 0 and 25%, Hebrew 4 and 11%, Spanish 0 and 14%, Italian and Russian about the same. French,
    # Arabic, Turkish, Portuguese and short Polish sentences were better with the old one. Ukrainian only exists here.
    LANGUAGES = {"en", "de", "he", "it", "ru", "es", "uk"}
    # Someone who was born into the language, given as a real sample of speech: then short sentences end where they
    # should. With only a description of the voice, "Okay." often went on in something like Spanish.
    NATIVE = {"en": ("Wyatt", "Savannah"), "de": ("Wolfgang", "Liesel"), "es": ("Rodrigo", "Ximena"),
              "it": ("Lorenzo", "Ginevra")}
    SHORT = 25, 8  # letters, by description and by sample. Such a sentence is checked before it is heard

    def __init__(self, folder: str, first: int = 6, next: int = 10):
        import torch
        from transformers import AutoModel

        self.torch, self.first, self.next = torch, first, next
        self.model = AutoModel.from_pretrained(folder, trust_remote_code=True, local_files_only=True).to("cuda")
        self.code = sys.modules[type(self.model).__module__]
        self.sr = int(self.model.config.sampling_rate)
        self.who = self.sample = None
        self.speed_up(self.model.lm)

    def speed_up(self, lm):
        """The model asks the graphics card which experts were chosen, and waits, in every layer. For one row all can be
        done together. The results are the same."""
        torch, F, rms, plain = self.torch, self.torch.nn.functional, self.code._rms, lm._feed_forward

        def feed_forward(x, layer):
            if layer == 0 or len(x) > 1:
                return plain(x, layer)
            c, f = lm.c, lm.layers[layer].feed_forward
            logits = F.linear(rms(x, f.router.rmsnorm_eda.weight, c["norm_eps"]), f.router.router_linear.weight).float()
            chosen = torch.topk(logits - f.router.balancing_biases.float(), c["moe_topk"], -1).indices
            weights = logits.gather(-1, chosen).softmax(-1)
            latent, half, chosen = F.linear(x, f.latent_down.weight), c["moe_hidden"], chosen[0]
            both = torch.matmul(f.experts.gate_up_proj[chosen], latent[0])
            hidden = F.silu(both[:, :half]) * both[:, half:]
            out = torch.bmm(f.experts.down_proj[chosen], hidden.unsqueeze(-1)).squeeze(-1)
            out = (out.float() * weights[0, :, None]).to(x.dtype).sum(0, keepdim=True)
            return F.linear(out, f.latent_up.weight)

        lm._feed_forward = feed_forward

    def use_voice(self, path: str):
        """A recording."""
        import librosa

        sound, rate = librosa.load(path, sr=None)
        self.who, self.sample = self.model.embed_speaker(sound, rate), None

    def use_built_in(self, who: str, language: str):
        """The "man" or the "woman" that suits the language."""
        name = self.NATIVE.get(language, self.NATIVE["it"])[who == "woman"]
        codes, description = self.model.voice(name)
        # A sample of another language would bring its sounds along.
        self.who, self.sample = (None, codes) if language in self.NATIVE else (description, None)

    def stream(self, text: str, language: str):
        """Sound in parts, as float samples."""
        torch, model, code = self.torch, self.model, self.code
        c, g = model.config.lm, model.config.generation
        n, stop, hop = c["n_codebooks"], c["eoa_id"], int(model.config.codec["hop"])
        language = self.CODES.get(language, language)
        letters = max(1, sum(ch.isalnum() for ch in text))
        # Faster or slower than anyone speaks means that words are missing, or that it does not stop.
        short = letters < self.SHORT[self.sample is not None]
        least, most = int(letters / 26 * self.RATE), int((letters / 9 + 1.1 if short else letters / 7 + 1.5) * self.RATE)
        how = code._Sampling(g["temperature"], g["topk"], g["top_p"], g["min_p"], g["repetition_window"],
                             g["repetition_penalty"], g["repetition_codebooks"])
        branch, _, silence = model.build_prompt(model.normalize_text(text, language), speaker_embedding=self.who,
                                                speaker_reference_codes=self.sample,
                                                condition_ids=model._condition_ids(None, None),
                                                silence_prefill_frames=g["silence_prefill_frames"])
        with torch.inference_mode():
            for attempt in range(4):
                draw = torch.Generator(device="cuda").manual_seed(torch.randint(2**31, (1,)).item())
                cache, rows = code.Zonos3MiniCache(), list(silence)
                quiet, end, goal, sent = len(rows), None, self.first, (len(rows) - 1) * hop
                history = branch.rows[:, :n].clone()
                logits = model.lm(branch.rows, cache, speaker_rows=branch.speaker_rows(),
                                  condition_rows=branch.condition_rows(), logits_to_keep=1)[-1].float()
                while True:
                    made = len(rows) - quiet
                    row = code._sample_row(logits, how, history, made, codebook_size=c["codebook_size"],
                                           pad=c["audio_pad_id"], stop=stop, text_vocab=c["text_vocab"], generator=draw)
                    rows.append(row)
                    history = torch.cat((history, row[None, :n]))
                    ends = [j for j, token in enumerate(row[:n].tolist()) if token == stop]
                    if ends:
                        here = max(0, made - max(ends))
                        end = here if end is None else min(end, here)
                    ready = made + 1 - (n - 1)  # each codebook is one row later than the one before it
                    over = made >= most + n or end is not None and ready >= end
                    if end is not None:
                        ready = min(ready, end)
                    # It left words out, or did not stop after the last one. Nothing was heard yet: once more.
                    failed = over and (end < least if end is not None else short)
                    if failed and sent < quiet * hop and attempt < 3:
                        break
                    if over or ready >= goal and not short:
                        if ready > 0:
                            codes = code._undelay(torch.stack(rows)[:, :n].long(), 0, quiet + ready, n, c["audio_pad_id"])
                            sound = model.output_stage(model.decode_codes(codes)).numpy()
                            until = len(sound) if over else len(sound) - hop  # the last frame still changes
                            if until > sent:
                                yield sound[sent:until]
                                sent = until
                        if over:
                            return
                        goal = ready + self.next
                    logits = model.lm(row[None], cache, logits_to_keep=1)[-1].float()


class Models:
    def __init__(self, source: str, voice: str, spare: str = "", preset: dict = FAST, only_voice: bool = False,
                 trained=None, target: str = "", built_in: str = "man"):
        import torch  # first: loads the CUDA libraries that CTranslate2 also needs

        if not torch.cuda.is_available():
            raise RuntimeError("CUDA is not available. Update the NVIDIA driver.")
        if not only_voice:
            self.load_ears(source, preset)
        # Training belongs to Chatterbox, so a trained voice stays there. Only Ukrainian it cannot speak.
        self.new = bool(VOICES) and target in Zonos.LANGUAGES and (not trained or target == "uk")
        if self.new:
            self.voice = Zonos(VOICES)
            voice = trained[1] if trained else voice
        else:
            from chatterbox.mtl_tts import ChatterboxMultilingualTTS

            self.voice = Voice(ChatterboxMultilingualTTS.from_pretrained(device="cuda"),
                               preset["steps"], preset["first"], preset["next"])
        if trained and not self.new:  # what was learned, and the clip that belongs to it
            adapt(self.voice.tts.t3.tfmr, trained[0], strength_of(trained[0]))
            voice = trained[1]
        mine = bool(voice) and self.imitate(voice)
        if mine and not self.new:
            self.voice.guidance = OWN_VOICE
        self.notice = "voice_silent" if voice and not mine else ""
        if self.new and not mine:
            self.voice.use_built_in(built_in, target)
        elif spare and not mine and not self.imitate(spare):
            raise RuntimeError("the built-in voice could not be read")
        # The first use of each model is slow. Better now than in the first sentence.
        if not only_voice:
            self.listen(np.zeros(SR, np.float32))
        for _ in self.speak("Hello there.", "en"):
            pass

    def load_ears(self, source: str, preset: dict):
        from faster_whisper import WhisperModel
        from faster_whisper.vad import VadOptions, get_speech_timestamps

        options = VadOptions(min_silence_duration_ms=250, speech_pad_ms=100)
        self.find = lambda audio: [
            (s["start"], s["end"]) for s in get_speech_timestamps(audio, options)]
        name = "ivrit-ai/whisper-large-v3-turbo-ct2" if source == "he" else "large-v3-turbo"
        self.language = WHISPER_CODES.get(source, source)
        self.whisper = WhisperModel(name, device="cuda", compute_type="int8_float16")
        self.beam = preset["beam"]

    def imitate(self, path: str) -> bool:
        """Uses the recorded voice, unless there is no speech in it."""
        import librosa

        try:
            if speech_share(librosa.load(path, sr=SR)[0]) < 0.15:
                return False
            self.voice.use_voice(path)
            return True
        except Exception:
            traceback.print_exc()
            return False

    hotwords = None  # names and terms of the user

    def listen(self, audio: np.ndarray) -> str:
        rest = np.zeros(SR // 2, np.float32)  # words at the very edge are often misheard
        segments, _ = self.whisper.transcribe(
            np.concatenate([rest, audio, rest]), hotwords=self.hotwords, language=self.language, beam_size=self.beam, condition_on_previous_text=False,
            without_timestamps=True, temperature=0.0)  # a second, bolder guess only invents words
        return " ".join(s.text.strip() for s in segments
                        if s.no_speech_prob < 0.7 and is_speech(s.text, s.avg_logprob, self.language)).strip()

    def speak(self, text: str, target: str):
        """Yields (PCM16, sample rate), part after part."""
        for samples in self.voice.stream(text, TTS_CODES.get(target, target)):
            yield (np.clip(samples, -1, 1) * 32767).astype("<i2").tobytes(), self.voice.sr


def serve(lines, emit, make_models=Models, translator=translate) -> None:
    config = json.loads(next(lines))
    preset = FAST if config.get("fast", True) else ACCURATE
    only_voice = bool(config.get("say"))
    models = make_models(config["source"], config.get("voice", ""), config.get("spare", ""), preset, only_voice, config.get("trained"),
                         config["target"], config.get("built_in", "man"))
    models.hotwords = ", ".join(config.get("glossary", {})) or None
    if getattr(models, "notice", ""):
        emit({"t": "notice", "text": models.notice})
    if config["target"] == "he" and not getattr(models, "new", False):
        hebrew_marks("שלום")  # loading takes a moment. Better now than in the first sentence
    if not only_voice:
        translator("שלום" if config["source"] == "he" else "Hello", config["source"], config["target"])
    heard: queue.Queue = queue.Queue()
    understood: queue.Queue = queue.Queue()
    said: queue.Queue = queue.Queue()

    def guard(step, source, sink):
        while (item := source.get()) is not None:
            try:
                step(item)
            except Exception:  # one bad sentence must not end the call
                traceback.print_exc()
        if sink is not None:
            sink.put(None)

    latest = ["", 0]  # what was heard last, and in how many samples

    def whole(utterance):
        latest[:] = models.listen(utterance), len(utterance)
        return not latest[0] or complete(latest[0])

    segmenter = None if only_voice else Segmenter(models.find, preset["silence"], preset["longest"],
                                                  patience=preset["patience"], whole=whole)

    def hear(item):
        pcm, arrived = item
        utterance = segmenter.feed(pcm)
        if utterance is None:
            return
        # The same sound was often heard already, to decide if the sentence is over.
        same = latest[1] and abs(latest[1] - len(utterance)) < SR // 5
        text = latest[0] if same else models.listen(utterance)
        latest[:] = "", 0
        if text:
            emit({"t": "source", "text": text})
            understood.put((text, arrived - segmenter.waited, arrived, time.monotonic()))

    def understand(item):
        text, ended, cut, listened = item
        text = apply_glossary(text, config.get("glossary", {}))
        if config["source"] == "he" and config["target"] != "he":
            text = hebrew_names(text)
        result = translator(text, config["source"], config["target"])
        if result:
            emit({"t": "target", "text": result})
            translated = time.monotonic()
            for i, piece in enumerate(sentences(result)):
                said.put((piece, None if i else (ended, cut, listened, translated)))

    def voice(item):
        text, times = item
        for data, rate in models.speak(text, config["target"]):
            emit({"t": "audio", "d": base64.b64encode(data).decode(), "sr": rate})
            if times:  # seconds from the end of the speaker's sentence to the first sound
                ended, cut, listened, translated = times
                now, times = time.monotonic(), None
                emit({"t": "steps", "pause": cut - ended, "listen": listened - cut,
                      "translate": translated - listened, "voice": now - translated, "total": now - ended})

    threads = [threading.Thread(target=guard, args=(hear, heard, understood), daemon=True),
               threading.Thread(target=guard, args=(understand, understood, said), daemon=True),
               threading.Thread(target=guard, args=(voice, said, None), daemon=True)]
    for thread in threads:
        thread.start()
    emit({"t": "ready"})
    for line in lines:
        message = json.loads(line)
        if message.get("t") == "say":
            for piece in sentences(message["text"]):
                said.put((piece, None))
        elif message.get("t") == "audio" and segmenter:
            pcm = np.frombuffer(base64.b64decode(message["d"]), "<i2").astype(np.float32) / 32768
            heard.put((pcm, time.monotonic()))
    heard.put(None)
    for thread in threads:
        thread.join()


def self_test() -> None:
    models = Models("he", "")
    print("translation:", translate("שלום, מה שלומך?", "he", "en"))
    parts = list(models.speak("Hello, this is a test.", "en"))
    if sum(len(data) for data, _ in parts) < 24_000:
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
