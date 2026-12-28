// Every sentence of the window exists in all seven languages, with the same placeholders.
import { readFileSync } from "node:fs";
const read = f => readFileSync(new URL(`../ui/${f}`, import.meta.url), "utf8");
const { WORDS, MORE, UI_LANGS, sentence, sentenceOn } = new Function(`${read("words-more.js")}\n${read("words.js")}\nreturn { WORDS, MORE, UI_LANGS, sentence, sentenceOn };`)();
const NAMES = new Set(["gemini", "openai", "palabra", "c_os"]); // the same in every language
const holes = s => (s.match(/\{\}/g) ?? []).length;
const bad = [];
for (const [ui] of UI_LANGS) for (const [key, [he, en]] of Object.entries(WORDS)) {
  const own = ui === "he" ? he : ui === "en" ? en : MORE[ui]?.[key];
  if (!own && !NAMES.has(key)) bad.push(`${ui}: ${key} is missing`);
  // Another system must never be told about Windows.
  if (/Windows/.test(sentenceOn("macos", ui, key) + sentenceOn("linux", ui, key))) bad.push(`${ui}: ${key} speaks of Windows elsewhere`);
  if (holes(sentence(ui, key)) !== holes(en)) bad.push(`${ui}: ${key} has other placeholders`);
}
for (const [ui, words] of Object.entries(MORE)) for (const key of Object.keys(words)) if (!WORDS[key]) bad.push(`${ui}: ${key} is not used`);
// Keys that the program asks for by name.
const app = read("app.js") + read("voice.js");
for (const [, key] of app.matchAll(/\bt\("([a-z0-9_]+)"[,)]/g)) if (!WORDS[key]) bad.push(`app.js asks for ${key}`);
console.log(bad.length ? bad.join("\n") : `${Object.keys(WORDS).length} sentences in ${UI_LANGS.length} languages`);
process.exit(bad.length ? 1 : 0);
