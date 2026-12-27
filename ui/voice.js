"use strict";
// "Training my voice": reading aloud, training, comparing, and a backup.
let V = null, line = 0, reading = false, train = null, sound = null;
const readLang = () => V?.lang ?? (S.ui === "he" ? "he" : "en");
const clock = s => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, "0")}`;

async function loadVoice(code = readLang()) {
  const other = V?.lang !== code;
  V = { ...await invoke("my_voice", { language: code }), lang: code };
  A.trained = V.trained;
  if (other) line = Math.max(0, V.lines.findIndex(s => !s));
  if (tab === "voice") drawSettings();
}

/** One sound at a time. The same button stops it. */
async function hearClip(name) {
  const was = sound?.name;
  sound?.audio.pause();
  sound = null;
  if (was !== name) {
    const audio = new Audio(await invoke("voice_hear", { name, language: V.lang }));
    const mine = sound = { name, audio };
    audio.onended = () => { if (sound === mine) { sound = null; drawSettings(); } };
    await audio.play();
  }
  drawSettings();
}
const hearButton = name => button(t(sound?.name === name ? "hear_stop" : "vt_hear"), () => hearClip(name), false, reading || !!train);

async function readLine() {
  if (reading) { reading = "ending"; drawSettings(); return invoke("voice_stop"); }
  sound?.audio.pause();
  sound = null;
  reading = true;
  drawSettings();
  try {
    V = { ...await invoke("voice_line", { language: V.lang, index: line }), lang: V.lang };
    const next = V.lines.findIndex((s, i) => !s && i > line);
    if (next > 0) line = next;
    else if (V.lines.every(Boolean)) toast(t("vt_all"));
  } catch (e) { fail(String(e)); }
  reading = false;
  drawSettings();
  $("#read-go")?.focus();
}

async function startTraining() {
  train = { phase: "load", part: 0 };
  drawSettings();
  try {
    await invoke("voice_train");
    toast(t(train.done ? "vt_done" : "vt_paused"));
  } catch (e) { fail(String(e)); }
  train = null;
  await loadVoice();
}

ON.train = m => {
  if (!train) return;
  if (m.t === "phase") train.phase = m.name;
  if (m.t === "progress") { train.part = m.step / m.steps; train.left = m.left; }
  if (m.t === "skipped") train.skipped = (train.skipped ?? 0) + 1;
  if (m.t === "done") train.done = true;
  if (tab === "voice") drawSettings();
};

PANELS.voice = () => {
  if (!V) { attempt(() => loadVoice()); return [note("…")]; }
  const go = i => () => { line = Math.max(0, Math.min(V.texts.length - 1, i)); drawSettings(); };
  const busy = reading || !!train, done = V.lines.filter(Boolean).length, enough = V.total >= V.enough;
  const record = button(t(reading === "ending" ? "vt_checking" : reading ? "vt_end" : V.lines[line] ? "vt_again" : "vt_record"), readLine, true, reading === "ending" || !!train);
  record.id = "read-go";
  const read = section(t("vt_read"), note(t("vt_intro")),
    el("div", { class: "uis", role: "radiogroup", "aria-label": t("vt_language") }, ...V.langs.map(code =>
      el("button", { role: "radio", "aria-checked": String(V.lang === code), disabled: busy, onclick: pressed(() => loadVoice(code)) }, flag(lang(code)), lang(code).native))),
    el("div", { class: "reader" + (reading ? " live" : "") },
      el("small", {}, `${line + 1} / ${V.texts.length}`, V.lines[line] ? el("b", { class: "ok" }, ` ✓ ${V.lines[line].toFixed(1)}`) : null),
      el("p", { dir: ["he", "ar"].includes(V.lang) ? "rtl" : "ltr", lang: V.lang }, V.texts[line])),
    el("div", { class: "line" }, record, button(t("vt_prev"), go(line - 1), false, busy || line === 0), button(t("vt_next"), go(line + 1), false, busy || line === V.texts.length - 1),
      V.lines[line] > 0 && hearButton(`line-${line}`),
      V.lines[line] > 0 && button(t("del"), async () => { V = { ...await invoke("voice_forget", { language: V.lang, index: line }), lang: V.lang }; drawSettings(); }, false, busy)),
    el("progress", { max: 300, value: Math.min(300, V.total), "aria-label": t("vt_read") }),
    note(t("vt_total", `\u2066${clock(V.total)}\u2069`) + (enough ? "" : " " + t("vt_need", `\u2066${clock(V.enough)}\u2069`))));
  const left = train?.phase === "train" && train.left != null ? " " + t("vt_left", `\u2066${clock(train.left)}\u2069`) : "";
  const learn = section(t("vt_train"), note(t(A.installed ? "vt_train_note" : "e_local_missing")),
    train ? el("div", {}, el("progress", train.phase === "train" ? { max: 1, value: train.part } : {}),
        note(t("vt_" + (train.phase === "train" ? "training" : train.phase)) + left + (train.skipped ? " " + t("vt_skipped", train.skipped) : "")),
        button(t(train.pausing ? "stopping" : "vt_pause"), () => { train.pausing = true; drawSettings(); return invoke("voice_stop"); }, false, !!train.pausing))
      : el("div", { class: "line" }, button(t(V.paused ? "vt_continue" : V.trained ? "vt_retrain" : "vt_start"), startTraining, true, busy || !enough || !A.installed),
        V.paused && note(t("vt_can_continue"))));
  const r = V.result, langs = V.langs.filter(l => V.samples.includes("after-" + l));
  const compare = V.trained && section(t("vt_compare"), note(t("vt_compare_note")),
    ...langs.map(l => el("div", { class: "row" }, el("span", { class: "named" }, flag(lang(l)), lang(l).native), el("div", { class: "line" },
      ...["before", "after"].map(k => { const name = `${k}-${l}`, b = hearButton(name); b.prepend(`${t("vt_" + k)}: `); return b; })))),
    r && note(t(r.after - r.before >= 0.01 ? "vt_closer" : r.after - r.before <= -0.01 ? "vt_further" : "vt_same", `\u2066${Math.round(r.before * 100)}% → ${Math.round(r.after * 100)}%\u2069`)),
    el("div", { class: "line" }, S.local_voice === "trained" ? el("b", { class: "ok" }, t("vt_used"))
      : button(t("vt_use"), async () => { await change({ local_voice: "trained" }); toast(t("vt_used")); }, true, busy)));
  const keep = section(t("vt_backup"), note(t("vt_backup_note")), el("div", { class: "line" },
    button(t("vt_export"), async () => { const path = await invoke("voice_export"); if (path) toast(t("saved_to", `\u2066${path}\u2069`)); }, false, busy || (!V.total && !V.trained)),
    button(t("vt_import"), async () => {
      if ((V.total || V.trained) && !await ask(t("vt_import_q"), V.folder, t("vt_import"))) return;
      if (await invoke("voice_import")) { V.lang = null; await loadVoice(S.ui === "he" ? "he" : "en"); toast(t("vt_imported")); }
    }, false, busy),
    button(t("vt_delete"), async () => {
      if (!await ask(t("vt_delete_q"), V.folder, t("vt_delete"))) return;
      S = await invoke("voice_delete");
      line = 0;
      await loadVoice();
      toast(t("vt_deleted"));
    }, false, busy || (!V.total && !V.trained))));
  return [read, learn, compare, keep, section(t("vt_model"), note(t("vt_model_note")))];
};
