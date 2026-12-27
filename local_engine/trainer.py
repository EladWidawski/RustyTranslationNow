"""Trains the local voice on recordings of one speaker, on this computer only.

  python trainer.py <folder with lines.json and the recordings>
  out: one JSON object per line: phase | skipped | progress | done | stopped | error
  A file named "stop" in the folder saves the state and ends. Starting again continues from there.
  (Not a line on standard input: on Windows, waiting for one blocks the loading of libraries.)

The transformer that chooses the speech tokens gets small extra matrices (LoRA); everything else
of Chatterbox stays as it is. A tenth of the recordings is never trained on. It shows whether the
result really came closer to the speaker, and the best moment is kept, not the last.
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import sys
import time
from difflib import SequenceMatcher
from pathlib import Path

import numpy as np

from worker import OWN_VOICE, SR, Voice, adapter_places, adapt, hebrew_marks, speech_share

RANK, SCALE = 16, 2.0
RATE = 1e-4
NEEDS = 6.0  # GB of free graphics memory
SAMPLES = {"en": "Hello everyone, this is how my translated voice sounds. Shall we start with the first question?",
           "he": "שלום לכולם, ככה נשמע הקול שלי אחרי התרגום. נתחיל עם השאלה הראשונה?",
           "de": "Hallo zusammen, so klingt meine übersetzte Stimme. Wollen wir mit der ersten Frage anfangen?",
           "ru": "Всем привет, так звучит мой голос после перевода. Начнём с первого вопроса?",
           "ar": "مرحبا بالجميع، هكذا يبدو صوتي بعد الترجمة. هل نبدأ بالسؤال الأول؟",
           "es": "Hola a todos, así suena mi voz traducida. ¿Empezamos con la primera pregunta?",
           "fr": "Bonjour à tous, voici ma voix après la traduction. On commence par la première question ?"}
STRENGTHS = [1.0, 0.6, 0.3, 0.15]  # how much of the training to use, tried in this order
HURRY = 1.12  # the trained voice may speak this much faster than the untrained one, not more


class Stopped(Exception):
    pass


class Refused(Exception):
    """A reason that the window can explain, as a code."""


def plain(text: str) -> str:
    return re.sub(r"[\W_]", "", text.lower())


def alike(a: str, b: str) -> float:
    return SequenceMatcher(None, plain(a), plain(b)).ratio()


def split(lines: list) -> tuple[list, list]:
    """Every tenth line is kept for judging."""
    return [x for i, x in enumerate(lines) if i % 10 != 4], lines[4::10]


def seconds_left(started: float, first: int, step: int, steps: int, now: float) -> float:
    return (now - started) / max(1, step - first) * (steps - step)


class Trainer:
    def __init__(self, folder: Path, emit):
        self.folder, self.emit = folder, emit

    def go_on(self):
        if (self.folder / "stop").exists():
            raise Stopped

    def phase(self, name: str):
        self.go_on()
        self.emit({"t": "phase", "name": name})

    def read_back(self, lines: list) -> list:
        """Leaves out Hebrew recordings in which something else was said. Only with the speech
        recognition that is already installed: nothing is downloaded for this."""
        if not any(x["language"] == "he" for x in lines):
            return lines
        import librosa
        import torch
        from faster_whisper import WhisperModel

        try:
            ears = WhisperModel("ivrit-ai/whisper-large-v3-turbo-ct2", device="cuda", compute_type="int8_float16",
                                local_files_only=True)
        except Exception:
            self.emit({"t": "unread"})
            return lines
        good = []
        for x in lines:
            self.go_on()
            if x["language"] == "he":
                sound = librosa.load(self.folder / x["file"], sr=SR)[0]
                heard = " ".join(s.text for s in ears.transcribe(sound, language="he", beam_size=1)[0])
                if alike(heard, x["text"]) < 0.6:
                    self.emit({"t": "skipped", "file": x["file"], "heard": heard.strip()})
                    continue
            good.append(x)
        del ears
        torch.cuda.empty_cache()
        return good

    def make_reference(self, lines: list) -> str:
        """The first ten seconds or so of good recordings, as the clip that the voice imitates."""
        import librosa
        import soundfile

        parts, length = [], 0
        for x in lines:
            sound = librosa.load(self.folder / x["file"], sr=24000)[0]
            parts += [sound / max(0.05, float(np.abs(sound).max())) * 0.8, np.zeros(3600, np.float32)]
            length += len(sound)
            if length > 24000 * 11:
                break
        path = str(self.folder / "reference.wav")
        soundfile.write(path, np.concatenate(parts), 24000)
        return path

    def run(self) -> None:
        self.phase("load")
        lines = json.loads((self.folder / "lines.json").read_text("utf-8"))
        import torch

        if not torch.cuda.is_available():
            raise Refused("train_gpu")
        free = torch.cuda.mem_get_info()[0] / 2 ** 30
        self.emit({"t": "memory", "free": round(free, 1), "needs": NEEDS})
        if free < NEEDS:
            raise Refused("train_memory")
        torch.manual_seed(7)
        self.phase("check")
        lines = self.read_back(lines)
        if len(lines) < 20:
            raise Refused("train_few")
        reference = self.make_reference(lines)

        from chatterbox.mtl_tts import ChatterboxMultilingualTTS

        self.phase("prepare")
        tts = ChatterboxMultilingualTTS.from_pretrained(device="cuda")
        # The same sentences before and after, with the same chance.
        voice = Voice(tts)
        voice.use_voice(reference)
        voice.guidance = OWN_VOICE
        clips, calm = {"before": self.sample(voice, lines, "before")}, self.lengths(voice)
        data = self.prepare(tts, lines, reference)
        # Work that began on Hebrew without vowel marks does not continue with them.
        mark = hashlib.sha256(json.dumps([lines, RANK, RATE, hebrew_marks("שלום")]).encode()).hexdigest()
        best = self.train(tts, data, mark)
        self.phase("compare")
        # Training also learns the reader's haste. The most of it that can still be followed is used.
        used = 0.0
        for strength in STRENGTHS:
            adapt(tts.t3.tfmr, self.folder / "adapter.safetensors", strength - used)
            used = strength
            hurry = float(np.median(calm / self.lengths(voice)))
            self.emit({"t": "strength", "used": used, "hurry": round(hurry, 2)})
            if hurry <= HURRY:
                break
        self.keep_strength(used)
        clips["after"] = self.sample(voice, lines, "after")
        closeness = {name: self.closeness(tts, lines, clips[name]) for name in clips}
        result = {"lines": len(lines), "loss_before": round(best["first"], 3), "loss_after": round(best["loss"], 3), "strength": used, **closeness}
        (self.folder / "result.json").write_text(json.dumps(result), "utf-8")
        (self.folder / "state.pt").unlink(missing_ok=True)
        self.emit({"t": "done", **result})

    def lengths(self, voice) -> np.ndarray:
        """How long a few sentences take in the languages that others will hear."""
        import librosa
        import torch

        out = []
        for i, language in enumerate(("en", "de", "es", "fr", "ru")):
            self.go_on()
            torch.manual_seed(i)
            sound = np.concatenate(list(voice.stream(SAMPLES[language], language)))
            out.append(max(1, len(librosa.effects.trim(sound, top_db=35)[0])))
        return np.array(out, float)

    def keep_strength(self, strength: float) -> None:
        from safetensors import safe_open
        from safetensors.torch import save_file

        path, part = self.folder / "adapter.safetensors", self.folder / "adapter.part"
        with safe_open(str(path), framework="pt") as file:
            about, tensors = file.metadata(), {k: file.get_tensor(k).clone() for k in file.keys()}
        save_file(tensors, str(part), metadata={**about, "strength": str(strength)})
        os.replace(part, path)

    def sample(self, voice, lines, name) -> list:
        """Saves what the user compares, and returns more sentences for the measurement."""
        import librosa
        import soundfile
        import torch

        for language in SAMPLES:
            self.go_on()
            if language != "en" and not any(x["language"] == language for x in lines):
                continue
            torch.manual_seed(11)
            sound = np.concatenate(list(voice.stream(SAMPLES[language], language)))
            soundfile.write(str(self.folder / f"{name}-{language}.wav"), sound, 24000)
        clips = []
        for i, x in enumerate(split(lines)[1][:6]):
            self.go_on()
            torch.manual_seed(i)
            sound = np.concatenate(list(voice.stream(x["text"], x["language"])))
            clips.append(librosa.resample(sound, orig_sr=24000, target_sr=SR))
        return clips

    def closeness(self, tts, lines, clips) -> float:
        """Likeness of the made sentences to recordings that were not trained on, by the model's own
        speaker encoder: 1 is the same."""
        import librosa

        load = lambda p: librosa.load(p, sr=SR)[0]
        encode = lambda clips: tts.ve.embeds_from_wavs(clips, sample_rate=SR).mean(axis=0)
        real = encode([load(self.folder / x["file"]) for x in split(lines)[1]])
        likeness = [np.dot(real, made) / np.linalg.norm(real) / np.linalg.norm(made) for made in map(lambda c: encode([c]), clips)]
        return round(float(np.mean(likeness)), 3)

    def prepare(self, tts, lines, reference):
        import librosa
        import torch
        import torch.nn.functional as F
        from chatterbox.mtl_tts import punc_norm

        t3, rows = tts.t3, []
        with torch.no_grad():
            tts.prepare_conditionals(reference)
            final = t3.prepare_conditioning(tts.conds.t3)
            for x in lines:
                self.go_on()
                path = self.folder / x["file"]
                codes, lengths = tts.s3gen.tokenizer([librosa.load(path, sr=SR)[0]])
                codes = codes.reshape(1, -1)[:, : int(lengths[0])].long().to(tts.device).clone()
                text = tts.tokenizer.text_to_tokens(punc_norm(x["text"]), language_id=x["language"]).long().to(tts.device)
                text = F.pad(F.pad(text, (1, 0), value=t3.hp.start_text_token), (0, 1), value=t3.hp.stop_text_token)
                tts.prepare_conditionals(str(path))
                rows.append({"codes": codes, "text": text, "voice": t3.prepare_conditioning(tts.conds.t3)})
            tts.prepare_conditionals(reference)
        train, judge = split(rows)
        return {"train": train, "judge": judge, "final": final}

    @staticmethod
    def loss(t3, row, voice, with_text=True):
        """The same input as when the voice speaks: voice, text, a start mark twice, and tokens."""
        import torch
        import torch.nn.functional as F

        start = torch.full_like(row["codes"][:, :1], t3.hp.start_speech_token)
        text = t3.text_emb(row["text"])
        text = (text if with_text else torch.zeros_like(text)) + t3.text_pos_emb(row["text"])
        tokens = torch.cat([start, row["codes"]], dim=1)
        sound = t3.speech_emb(tokens) + t3.speech_pos_emb(tokens)
        once = t3.speech_emb(start) + t3.speech_pos_emb(start)
        out = t3.tfmr(inputs_embeds=torch.cat([voice, text, once, sound], dim=1), use_cache=False, return_dict=True)
        guess = t3.speech_head(out.last_hidden_state[:, -tokens.size(1):])
        goal = F.pad(row["codes"], (0, 1), value=t3.hp.stop_speech_token)
        return F.cross_entropy(guess.transpose(1, 2).float(), goal)

    def train(self, tts, data, mark) -> dict:
        import torch
        from safetensors.torch import save_file

        t3, state_file = tts.t3, self.folder / "state.pt"
        t3.requires_grad_(False)
        extra, hooks = {}, []
        for name, layer in adapter_places(t3.tfmr):
            a = torch.nn.Parameter(torch.randn(RANK, layer.in_features, device=tts.device) / RANK)
            b = torch.nn.Parameter(torch.zeros(layer.out_features, RANK, device=tts.device))
            extra[name + ".a"], extra[name + ".b"] = a, b
            hooks.append(layer.register_forward_hook(lambda _m, i, o, a=a, b=b: o + (i[0] @ a.T @ b.T) * SCALE))
        optimizer = torch.optim.AdamW(extra.values(), lr=RATE, weight_decay=0.01)
        train, judge, final = data["train"], data["judge"], data["final"]
        rounds = 12
        steps, step, patience = rounds * len(train), 0, 0

        def judged() -> float:
            with torch.no_grad():
                return float(np.mean([self.loss(t3, row, final).item() for row in judge]))

        best = {"loss": 1e9, "first": 0.0}
        if state_file.exists():
            state = torch.load(state_file, map_location=tts.device, weights_only=True)
            if state["mark"] == mark:  # the same recordings
                for name, value in extra.items():
                    value.data.copy_(state["extra"][name])
                optimizer.load_state_dict(state["optimizer"])
                step, patience, best = state["step"], state["patience"], state["best"]
        self.phase("train")
        if step == 0:
            best["first"] = judged()
        started, first = time.monotonic(), step

        def save():
            part = state_file.with_suffix(".part")
            torch.save({"mark": mark, "extra": {k: v.data for k, v in extra.items()}, "optimizer": optimizer.state_dict(),
                        "step": step, "patience": patience, "best": best}, part)
            os.replace(part, state_file)

        while step < steps and patience < 3:
            if (self.folder / "stop").exists():
                save()
                raise Stopped
            order = np.random.default_rng(step // len(train)).permutation(len(train))  # the same after a stop
            row, chance = train[order[step % len(train)]], np.random.default_rng(step + 10_000)
            speaker = final if chance.random() < 0.5 else train[int(chance.integers(len(train)))]["voice"]
            for group in optimizer.param_groups:
                group["lr"] = RATE * min(1.0, (step + 1) / 20) * (1 - 0.8 * step / steps)
            optimizer.zero_grad(set_to_none=True)
            loss = self.loss(t3, row, speaker, chance.random() > 0.1)
            loss.backward()
            torch.nn.utils.clip_grad_norm_(extra.values(), 1.0, error_if_nonfinite=True)
            optimizer.step()
            step += 1
            if step % 5 == 0:
                self.emit({"t": "progress", "step": step, "steps": steps, "loss": round(loss.item(), 3),
                           "left": round(seconds_left(started, first, step, steps, time.monotonic()))})
            if step % len(train) == 0:
                now = judged()
                patience = 0 if now < best["loss"] else patience + 1
                if now < best["loss"]:
                    best["loss"] = now
                    save_file({k: v.data.contiguous() for k, v in extra.items()}, str(self.folder / "adapter.part"),
                              metadata={"scale": str(SCALE), "base": "chatterbox-multilingual-v2"})
                    os.replace(self.folder / "adapter.part", self.folder / "adapter.safetensors")
                self.emit({"t": "judged", "round": step // len(train), "loss": round(now, 3)})
                save()
        for hook in hooks:
            hook.remove()
        self.emit({"t": "peak", "gb": round(torch.cuda.max_memory_allocated() / 2 ** 30, 1)})
        return best


def main() -> int:
    wire = os.fdopen(os.dup(1), "wb", buffering=0)
    os.dup2(2, 1)
    sys.stdout = sys.stderr

    def emit(message: dict) -> None:
        wire.write(json.dumps(message).encode() + b"\n")

    try:
        Trainer(Path(sys.argv[1]), emit).run()
    except Stopped:
        emit({"t": "stopped"})
    except Refused as why:
        emit({"t": "error", "code": str(why), "text": ""})
        return 1
    except Exception as exc:
        import traceback

        traceback.print_exc()
        memory = "out of memory" in str(exc).lower()
        emit({"t": "error", "code": "train_memory" if memory else "train", "text": f"{type(exc).__name__}: {exc}"[:300]})
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
