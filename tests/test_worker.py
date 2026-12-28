"""The local engine without its models: python tests/test_worker.py (needs only numpy)."""
import base64
import json
import sys
import unittest
import unittest.mock
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parents[1] / "local_engine"))
import numpy as np
import worker

SR = worker.SR


def loud(audio):
    """Stands in for the speech detector: spans that are not silent."""
    on = np.flatnonzero(np.abs(audio) > 0.01)
    if not len(on):
        return []
    cuts = np.flatnonzero(np.diff(on) > SR // 5)
    return list(zip([on[0], *on[cuts + 1]], [*(on[cuts] + 1), on[-1] + 1]))


class Models:
    find, notice, ending = staticmethod(loud), "voice_silent", "."

    def __init__(self, source, voice, spare, preset, only_voice, trained, target, built_in):
        self.preset = preset

    def listen(self, audio):
        return f"{len(audio) / SR:.1f}" + self.ending

    def speak(self, text, target):
        yield b"\1\0", 24000
        yield b"\2\0", 24000


class Marks(unittest.TestCase):
    def test_marks_go_to_their_letters(self):
        marks = worker.VowelMarks
        self.assertEqual(len(marks.KINDS), 29)
        # A start token, three letters and a space; then a Latin letter, which gets nothing.
        places, kinds = [(0, 0), (0, 1), (1, 2), (2, 3), (3, 4), (4, 5)], [5, 12, 0, 1, 5, 5]
        self.assertEqual(marks.join("שלו a", places, kinds, [1, 1, 0, 0, 0, 0]), "ש\u05c2\u05b9לו a")

    def test_without_the_model_the_text_stays(self):
        self.assertEqual(worker.hebrew_marks("שלום"), "שלום")


class Names(unittest.TestCase):
    """With the real list. Only the question to the language model is answered here."""

    def write(self, text, people=()):
        asked = []
        names = worker.HebrewNames(str(Path(worker.__file__).with_name("names.tsv")),
                                   lambda sentence, word: asked.append(word) or word in people)
        return names(text), asked

    def test_first_names_and_surnames(self):
        self.assertEqual(self.write("אני מעיין ואני גר בחיפה.", ["מעיין"])[0], "אני Maayan ואני גר בחיפה.")
        self.assertEqual(self.write("יעל מזרחי ואיתי פרץ כאן")[0], "Yael Mizrahi ו-Itay Peretz כאן")
        self.assertEqual(self.write("תגידי לנועם שאני מחכה.")[0], "תגידי ל-Noam שאני מחכה.")

    def test_an_ordinary_word_stays(self):
        text = "שתינו מים מהמעיין ויש אור בחדר."
        self.assertEqual(self.write(text)[0], text)
        self.assertEqual(self.write("הדר שאלה אותי.", ["הדר", "אלה"])[0], "Hadar שאלה אותי.")
        text = "הספר שלי לא טוב, מה זה אומר לך?"
        self.assertEqual(self.write(text), (text, []))  # and nothing had to be asked

    def test_a_very_common_word_is_a_name_next_to_a_surname(self):
        self.assertEqual(self.write("שלום כהן הגיע.", ["שלום"])[0], "Shalom Cohen הגיע.")
        self.assertEqual(self.write("ברוך השם, הכול בסדר.", ["ברוך"])[0], "ברוך השם, הכול בסדר.")
        self.assertEqual(self.write("אמרתי שלום והלכתי."), ("אמרתי שלום והלכתי.", []))

    def test_every_line_can_be_read(self):
        names = worker.HebrewNames(str(Path(worker.__file__).with_name("names.tsv")), None).names
        self.assertGreater(len(names), 12000)
        for name, (first, last, kind, _) in names.items():
            self.assertTrue((first or last) and kind in "=?!+", name)
            self.assertFalse(any("\u0590" < c < "\u0600" for c in first + last), name)


def talk(sound, **config):
    out, step = [], SR // 25
    lines = [json.dumps({"source": "he", "target": "en", **config})]
    for i in range(0, len(sound), step):
        pcm = (sound[i:i + step] * 32767).astype("<i2").tobytes()
        lines.append(json.dumps({"t": "audio", "d": base64.b64encode(pcm).decode()}))
    worker.serve(iter(lines), out.append, Models, lambda text, a, b: "Hello to all my good friends. Bye.")
    return out


speech, rest = np.full(SR * 2, 0.5, np.float32), np.zeros(SR // 2, np.float32)


class Worker(unittest.TestCase):
    def test_a_sentence_in_parts_with_its_times(self):
        out = talk(np.concatenate([speech, rest]))
        self.assertEqual([m["t"] for m in out], ["notice", "ready", "source", "target", "audio", "steps", "audio", "audio", "audio"])
        s = next(m for m in out if m["t"] == "steps")
        self.assertAlmostEqual(s["pause"] + s["listen"] + s["translate"] + s["voice"], s["total"], places=5)
        self.assertTrue(0.3 <= s["pause"] <= 0.45, s)

    def test_accurate_waits_longer(self):
        sound = np.concatenate([speech, rest, speech, rest, rest])
        self.assertEqual(sum(m["t"] == "source" for m in talk(sound, fast=True)), 2)
        self.assertEqual(sum(m["t"] == "source" for m in talk(sound, fast=False)), 1)

    def test_a_pause_in_the_middle_does_not_cut_the_sentence(self):
        long = np.zeros(SR * 2, np.float32)
        sound = np.concatenate([speech, rest, rest, rest[: SR // 4], speech, long])
        with unittest.mock.patch.object(Models, "ending", ""):  # an unfinished sentence has no full stop
            heard = [m["text"] for m in talk(sound, fast=False) if m["t"] == "source"]
        self.assertEqual(len(heard), 1)
        self.assertTrue(4.0 <= float(heard[0]) <= 4.5, heard)  # the pause itself is shortened
        self.assertEqual(sum(m["t"] == "source" for m in talk(sound, fast=False)), 2)
        self.assertTrue(worker.complete('"Yes."') and worker.complete("מה שלומך?"))
        self.assertFalse(worker.complete("אני רוצה") or worker.complete("אני..."))

    def test_a_hum_is_not_a_sentence(self):
        for text in ("אה...", "אממ", "אהה", "\u202bאו...", "ו...", "Um... uh.", "Hmm.", "Э-э", "...", ""):
            self.assertFalse(worker.is_speech(text, -0.1), text)
        self.assertFalse(worker.is_speech("תודה רבה", -0.68))  # what it writes for a cough
        self.assertTrue(worker.is_speech("Йди сюди", -0.64, "uk"))
        for text in ("תודה רבה.", "לא", "מה?", "אמא", "הוא", "אוקיי", "No.", "אה, הבנתי", "Да"):
            self.assertTrue(worker.is_speech(text, -0.27), text)

    def test_only_the_voice(self):
        out = []
        lines = [{"source": "he", "target": "en", "say": True}, {"t": "say", "text": "Good morning to you all. How are you?"}]
        worker.serve(iter(map(json.dumps, lines)), out.append, Models, None)
        self.assertEqual([m["t"] for m in out], ["notice", "ready"] + ["audio"] * 4)

    def test_training_plan(self):
        import trainer

        lines = [{"file": f"{i}"} for i in range(40)]
        train, judge = trainer.split(lines)
        self.assertEqual((len(train), len(judge)), (36, 4))
        self.assertFalse([x for x in judge if x in train])
        self.assertEqual(trainer.seconds_left(0, 100, 150, 300, 10), 30)  # after a stop, only new steps count
        self.assertGreater(trainer.alike("שלום, מה שלומך?", "שלום מה שלומך"), 0.99)
        self.assertLess(trainer.alike("משהו אחר לגמרי", "שלום מה שלומך"), 0.6)

    def test_a_click_is_not_a_voice(self):
        sound = np.zeros(SR * 12, np.float32)
        sound[1000:1100] = 0.8
        self.assertLess(worker.speech_share(sound), 0.05)
        self.assertGreater(worker.speech_share(np.tile(np.concatenate([speech, rest]), 4)), 0.5)


if __name__ == "__main__":
    unittest.main()
