"use strict";
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (q, from = document) => from.querySelector(q);
let A = {}, S = {}, tab = "engine", running = false, status = "stopped", checks = [], checking = false, full = [], fullOn = false, install = null, recording = false;

const t = (key, value) => (sentenceOn(A.os, S.ui, key) ?? key).replace("{}", value ?? "");
let devs = { inputs: [], outputs: [] }, hardware = null;
const lang = code => A.langs.find(l => l.code === code) ?? A.langs[0];

/** el("button", {class: "do", onclick}, "text", child) */
function el(tag, props = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (v === true) e.setAttribute(k, "");
    else if (v !== false && v != null) e.setAttribute(k, v);
  }
  e.append(...kids.filter(k => k != null && k !== false));
  return e;
}
const flag = l => el("img", { class: "flag", src: `flags/${l.flag}.svg`, alt: "" });

async function change(patch) {
  S = await invoke("change", { patch });
  draw();
}
async function attempt(work) {
  try { return await work(); } catch (e) { fail(String(e)); }
}
// The last net: a call that nobody waited for still has to tell the user that it failed.
addEventListener("unhandledrejection", e => { e.preventDefault(); fail(String(e.reason)); });

/** Shows that a button works until its task ends, and ignores more presses meanwhile. */
const pressed = work => async e => {
  const b = e.currentTarget;
  if (b.getAttribute("aria-busy") === "true") return;
  b.setAttribute("aria-busy", "true");
  await attempt(() => work(e));
  b.removeAttribute("aria-busy");
};

// ---- messages -------------------------------------------------------------------------
let toastTimer;
function toast(text, action) {
  const box = $("#toast");
  $("p", box).textContent = text;
  const close = () => { box.hidden = true; };
  $(".acts", box).replaceChildren(
    ...(action ? [el("button", { onclick: () => { close(); action.go(); } }, action.text)] : []),
    el("button", { onclick: close }, t("close")));
  box.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(close, action ? 15000 : 7000);
}
const PLACES = { no_mic: "sound", no_output: "sound", device: "sound", no_key: "engine", auth: "engine", quota: "engine",
  region: "engine", model: "engine", language: "engine", local_missing: "engine", local_voices: "engine", local: "engine", limit: "engine", no_cable: "check" };
function fail(raw, detail = "") {
  const [code, ...rest] = raw.split(": ");
  const known = WORDS["e_" + code];
  detail = detail || (known ? rest.join(": ") : raw);
  const place = PLACES[code];
  toast(t(known ? "e_" + code : "e_other") + (detail ? "\n" + detail.slice(0, 260) : ""),
    place && { text: t("open_settings"), go: () => openSettings(place) });
}

/** Opens a page or a Windows settings screen. The address is always shown, because the browser may be hidden behind. */
async function openLink(name) {
  const r = await invoke("open", { name });
  const web = r.url.startsWith("https:"), address = `\u2066${r.url}\u2069`;
  const text = r.opened ? (web ? `${t("link_ok")}\n${address}` : t("link_windows")) : `${t("link_failed")}\n${address}\n${r.detail}`;
  toast(text, web || !r.opened ? { text: t("copy"), go: () => copy(r.url) } : null);
}
async function copy(text) {
  try { await invoke("copy", { text }); toast(t("copied")); }
  catch { toast(`${t("copy_failed")}\n\u2066${text}\u2069`); }
}

// ---- conversation ---------------------------------------------------------------------
const boxes = { source: "#said", target: "#heard", incoming: "#friends .speech" };
function hints() {
  const empty = kind => { const box = $(boxes[kind]); return (!box.children.length || $(".hint", box)) && box; };
  const mic = devs.virtual_mic?.replace(/ \(.*/, "") ?? { macos: "VB-Cable", linux: "Rusty-Mic" }[A.os] ?? "CABLE Output";
  empty("source")?.replaceChildren?.(el("ol", { class: "hint" }, ...["step1", "step2", "step3"].map(k => el("li", {}, t(k, mic)))));
  empty("target")?.replaceChildren?.(el("p", { class: "hint" }, t("hint_them")));
}
function showLine(line) {
  const box = $(boxes[line.kind]);
  $(".hint", box)?.remove();
  const follow = box.scrollHeight - box.scrollTop - box.clientHeight < 80;
  let p = box.lastElementChild;
  if (p?.dataset.id !== String(line.id)) {
    p = $(`[data-id="${line.id}"]`, box);
    if (!p) { p = el("p", { "data-id": line.id }); box.append(p); }
    while (box.children.length > 80) box.firstElementChild.remove();
  }
  p.textContent = line.text;
  if (follow) box.scrollTop = box.scrollHeight;
}

let delay = null; // which text, and seconds
function drawDelay() {
  $("#latency").textContent = delay ? t(delay[0], delay[1].toFixed(1)) : "";
  $("#latency").title = delay?.[0] === "delay_end" ? stepsText() : "";
}
function drawTalk() {
  drawDelay();
  const word = status === "connecting" && S.engine === "local" ? "loading" : status;
  $("#state span").textContent = t(word);
  $("#state").dataset.s = status === "ready" ? "ready" : status === "stopped" ? "off" : "busy";
  $("#open-check").textContent = t("check");
  $("#open-settings").textContent = t("settings");
  $("#me-title").textContent = t("me");
  $("#them-title").textContent = t("them");
  for (const id of ["source", "target"]) {
    const l = lang(S[id]);
    $("#" + id).replaceChildren(flag(l), l.native);
  }
  $("#swap").title = t("swap");
  $("#swap").setAttribute("aria-label", t("swap"));
  $("#friends").hidden = !S.incoming;
  $("#friends h2").textContent = t("friends");
  const go = $("#go");
  go.textContent = t(running ? "halt" : "go");
  go.classList.toggle("on", running);
  $("#modes").replaceChildren(...[0, 1, 2].map(m => el("button", { role: "radio", "aria-checked": String(A.mode === m),
    onclick: () => invoke("set_mode", { mode: m }) }, t("mode" + m))));
  $("#toggles").replaceChildren(...["monitor", "incoming", "overlay"].map(k => el("button", {
    "aria-pressed": String(S[k] && !blocked(k)), class: blocked(k) ? "blocked" : null, title: t("tip_" + k),
    onclick: () => attempt(() => toggle(k)) }, t("t_" + k))));
  const label = (key, control) => el("label", {}, el("span", {}, t(key)), control);
  $("#quick").replaceChildren(
    label("q_engine", select(["gemini", "openai", "palabra", "local"].map(e => [e, t(e)]), S.engine, v => attempt(() => change({ engine: v })))),
    S.engine === "local" || S.own_speaker ? label("speaker", select(voices().map(v => [v, voiceName(v)]), speaker(), v => attempt(() => setVoice(v)))) : "");
  hints();
}

// Captions for others need a cloud engine: the local one is busy with the user's own voice.
const blocked = k => k === "incoming" && (S.engine === "local" || A.os === "macos");
async function toggle(k) {
  if (blocked(k) && A.os === "macos") return toast(t("incoming_mac"));
  if (blocked(k)) return toast(t("incoming_cloud"), { text: t("open_settings"), go: () => openSettings("engine") });
  await change({ [k]: !S[k] });
  if (k === "monitor" && S.monitor) running ? toast(t("monitor_on")) : toast(t("monitor_start"), { text: t("go"), go: startStop });
}
async function startStop() {
  $("#go").disabled = true;
  await attempt(() => invoke(running ? "stop" : "start"));
  $("#go").disabled = false;
}
async function swap() {
  if (!lang(S.source).engines.includes(S.engine)) return fail("language");
  await attempt(() => change({ source: S.target, target: S.source }));
}

// ---- language picker ------------------------------------------------------------------
let picking = "target";
function openPicker(which) {
  picking = which;
  $("#find").value = "";
  $("#find").placeholder = t("find");
  $("#close-picker").textContent = t("close");
  drawLangs();
  $("#picker").showModal();
  $("#find").focus();
}
function drawLangs() {
  const q = $("#find").value.trim().toLowerCase();
  // Any engine can be spoken to in many languages; only the target has to be supported.
  const usable = A.langs.filter(l => picking === "source" || l.engines.includes(S.engine));
  const found = usable.filter(l => [l.native, l.en, l.he, l.code].some(n => n.toLowerCase().includes(q)));
  const cell = l => el("button", { "aria-pressed": String(S[picking] === l.code), title: S.ui === "he" ? l.he : l.en,
    onclick: () => { $("#picker").close(); attempt(() => change({ [picking]: l.code })); } }, flag(l), l.native);
  const box = $("#langs");
  box.replaceChildren();
  const recent = q ? [] : S.recent.map(lang).filter(l => usable.includes(l));
  if (recent.length) box.append(el("h3", {}, t("recent")), el("div", { class: "grid" }, ...recent.map(cell)));
  if (!q) box.append(el("h3", {}, t("all")));
  box.append(found.length ? el("div", { class: "grid" }, ...found.map(cell)) : el("p", { class: "quiet" }, t("no_lang")));
}

// ---- voice ribbon ---------------------------------------------------------------------
const history = { mic: new Float32Array(90), out: new Float32Array(90) };
let lastLevels = 0, still = 0;
const calm = matchMedia("(prefers-reduced-motion: reduce)");
async function ribbon(now) {
  requestAnimationFrame(ribbon);
  if (document.hidden || $("#talk").hidden || now - lastLevels < 33) return;
  lastLevels = now;
  let mic = -100, out = -100;
  if (running) [mic, out] = await invoke("levels");
  const size = v => Math.max(0, Math.min(1, (v + 58) / 50));
  // While connecting or loading, one slow ripple crosses from my side to theirs.
  const waiting = status !== "ready" && status !== "stopped" && !calm.matches;
  const ripple = shift => waiting ? 0.05 + 0.13 * Math.max(0, Math.sin(now / 520 - shift)) ** 2 : 0;
  for (const [k, v, shift] of [["mic", mic, 0], ["out", out, 1.6]]) { history[k].copyWithin(1, 0); history[k][0] = Math.max(size(v), ripple(shift)); }
  // Nothing moves, so nothing is drawn.
  still = history.mic.some(v => v) || history.out.some(v => v) ? 0 : still + 1;
  if (still < 3) drawRibbon();
}
function drawRibbon() {
  const c = $("#wave"), r = devicePixelRatio, w = c.clientWidth, h = c.clientHeight;
  if (c.width !== Math.round(w * r) || c.height !== Math.round(h * r)) { c.width = Math.round(w * r); c.height = Math.round(h * r); }
  const g = c.getContext("2d"), css = getComputedStyle(document.documentElement);
  g.setTransform(r, 0, 0, r, 0, 0);
  g.clearRect(0, 0, w, h);
  const rtl = document.dir === "rtl", mid = w / 2, n = 90, step = mid / (n - 1), base = h / 2;
  // My voice enters at the outer edge and runs to the middle; theirs leaves the middle outwards.
  const half = (data, color, x) => {
    g.beginPath();
    for (let i = 0; i < n; i++) g.lineTo(x(i), base - 2 - data[i] * (h / 2 - 8));
    for (let i = n - 1; i >= 0; i--) g.lineTo(x(i), base + 2 + data[i] * (h / 2 - 8));
    g.closePath();
    g.fillStyle = css.getPropertyValue(color);
    g.fill();
  };
  half(history.mic, "--me", i => rtl ? w - i * step : i * step);
  half(history.out, "--them", i => rtl ? mid - i * step : mid + i * step);
}

// ---- settings -------------------------------------------------------------------------
function openSettings(name = tab) {
  tab = name;
  $("#talk").hidden = true;
  $("#settings").hidden = false;
  if (tab === "sound") loadDevices();
  if (tab === "engine") loadLocal();
  if (tab === "voice") attempt(() => loadVoice());
  drawSettings();
}
const section = (title, ...kids) => el("section", {}, title && el("h2", {}, title), ...kids);
const note = text => el("p", { class: "quiet" }, text);
const button = (text, onclick, main, disabled) => el("button", { class: "do" + (main ? " main" : ""), onclick: pressed(onclick), disabled }, text);
const field = (text, control, small) => el("label", { class: "row" }, el("span", {}, text), control, small && el("small", {}, small));
const tick = (text, key) => el("label", { class: "check" }, el("input", { type: "checkbox", checked: S[key],
  onchange: e => attempt(() => change({ [key]: e.target.checked })) }), text);
function select(options, value, set) {
  const s = el("select", { onchange: e => set(e.target.value) }, ...options.map(([v, text]) => el("option", { value: v }, text)));
  s.value = value;
  return s;
}
function slider(key, low, high, show, scale = 1) {
  const out = el("span", { class: "quiet" }, show(Math.round(S[key] * scale)));
  const input = el("input", { type: "range", min: low, max: high, value: Math.round(S[key] * scale),
    oninput: e => { out.textContent = show(e.target.value); },
    onchange: async e => { S = await invoke("change", { patch: { [key]: e.target.value / scale } }); } });
  return el("span", { class: "slide" }, input, out);
}

async function loadDevices() { devs = await invoke("devices"); hints(); if (tab === "sound") drawSettings(); }
async function loadLocal() { hardware = await invoke("check_local"); if (tab === "engine") drawSettings(); }

const keyText = {}, keyNote = {};
// How the keys of each service begin. Only a hint after a refusal: services change this.
const KEY_STARTS = { gemini: ["AQ.", "AIza"], openai: ["sk-"] };
function keyBox(name) {
  const input = el("input", { type: "password", autocomplete: "off", spellcheck: "false", "aria-label": t("key_ph"),
    placeholder: A.keys[name] ? t("key_saved") : t("key_ph"), oninput: e => { keyText[name] = e.target.value; } });
  input.value = keyText[name] ?? "";
  const save = async key => {
    keyNote[name] = ["quiet", t("checking")];
    drawSettings();
    const r = await invoke("save_key", { engine: name, key }).catch(e => ({ result: "unsaved", detail: String(e) }));
    const starts = KEY_STARTS[name];
    if (r.result === "auth" && starts && !starts.some(s => key.trim().startsWith(s))) r.result = "shape";
    if (["ok", "removed", "network", "quota"].includes(r.result)) delete keyText[name];
    keyNote[name] = [{ ok: "ok", removed: "quiet", network: "warnc", quota: "warnc" }[r.result] ?? "badc",
      t("key_" + r.result, starts?.join(" / ")) + (r.detail ? " " + r.detail.slice(0, 220) : "")];
    drawSettings();
  };
  const submit = () => {
    if (keyText[name]?.trim()) return save(keyText[name]);
    keyNote[name] = ["warnc", t(A.keys[name] ? "key_empty_saved" : "key_empty")];
    drawSettings();
    $(".keyrow input")?.focus();
  };
  input.onkeydown = e => { if (e.key === "Enter") submit(); };
  return el("div", { class: "more" },
    el("div", { class: "keyrow" }, input, button(t("key_save"), submit, true),
      button(t("key_get"), () => openLink(name))),
    keyNote[name] && el("p", { class: keyNote[name][0], role: "status" }, keyNote[name][1]),
    A.keys[name] && el("button", { class: "ghost", onclick: pressed(() => save("")) }, t("key_remove")));
}
function localBox() {
  const done = A.installed;
  const run = async name => {
    install = { percent: 0, text: "" };
    drawSettings();
    try { await invoke(name); if (name !== "install_local") toast(t(name === "install_marks" ? "marks_done" : "voices_done")); }
    catch (e) {
      const code = String(e);
      if (code.includes("cancelled")) toast(t("install_cancelled"));
      else toast(WORDS[code] ? t(code) : `${t("install_failed")}\n${code.slice(0, 300)}`);
    }
    install = null;
    await reload();
    drawSettings();
  };
  const pick = async () => { const r = await attempt(() => invoke("choose_folder")); if (r) { A.local_root = r.root; A.installed = r.installed; A.marks = r.marks; A.voices = r.voices; loadLocal(); } };
  const remove = async () => {
    if (!await ask(t("uninstall_q"), A.local_root, t("uninstall"))) return;
    await attempt(() => invoke("remove_local"));
    await reload();
    drawSettings();
  };
  return el("div", { class: "more" },
    ...(hardware ?? []).filter(i => i.status !== "ok").map(result),
    el("div", { class: "row" }, el("span", {}, t("folder")), el("div", { class: "line" }, el("code", {}, A.local_root), button(t("folder_pick"), pick, false, !!install))),
    note(done ? "" : t("install_note")),
    install
      ? el("div", {}, el("progress", { max: 100, value: install.percent }), el("p", { class: "quiet" }, el("code", {}, install.text)), button(t(install.stopping ? "stopping" : "cancel"), async () => { install.stopping = true; await invoke("cancel_install"); drawSettings(); }, false, install.stopping))
      : el("div", { class: "line" }, done && el("b", { class: "ok" }, t("installed")), button(t(done ? "reinstall" : "install"), () => run("install_local"), !done), done && button(t("uninstall"), remove)),
    done && !A.marks && !install && el("div", {}, note(t("marks_note")), button(t("marks_get"), () => run("install_marks"), true)),
    done && !A.voices && !install && el("div", {}, note(t("voices_note")), button(t("voices_get"), () => run("install_voices"), true)));
}

const TABS = ["engine", "sound", "voice", "general", "more", "check"];
const PANELS = {
  engine() {
    const boxes = ["gemini", "openai", "palabra", "local"].map(name => {
      const on = S.engine === name;
      const e = el("div", { class: "engine", onclick: ev => { if (!on && !ev.target.closest(".more")) attempt(() => change({ engine: name })); } },
        el("input", { type: "radio", name: "engine", checked: on, "aria-label": t(name) }),
        el("div", {}, el("b", {}, t(name)), el("span", { class: "tag" + (name === "openai" || name === "palabra" ? " pay" : "") }, t(name + "_tag"))),
        el("p", { class: "more quiet" }, t(name + "_about")));
      if (on) e.append(name === "local" ? localBox() : keyBox(name));
      return e;
    });
    const words = el("textarea", { dir: "auto" });
    words.value = Object.entries(S.glossary).map(([a, b]) => `${a} = ${b}`).join("\n");
    const saveWords = () => {
      const pairs = words.value.split("\n").filter(l => l.includes("=")).map(l => { const i = l.indexOf("="); return [l.slice(0, i).trim(), l.slice(i + 1).trim()]; });
      attempt(async () => { await change({ glossary: Object.fromEntries(pairs.filter(p => p[0])) }); toast(t("saved")); });
    };
    return [section(null, note(t("engine_intro")), ...boxes),
      S.engine === "local" ? section(t("speed"), el("div", { class: "uis", role: "radiogroup", "aria-label": t("speed") }, ...[true, false].map(fast =>
        el("button", { role: "radio", "aria-checked": String(S.local_fast === fast), onclick: pressed(() => change({ local_fast: fast })) }, t(fast ? "fast" : "accurate")))),
        note(t(S.local_fast ? "fast_note" : "accurate_note")), steps && note(`${t("last_steps")}: ${stepsText()}`)) : null,
      S.engine !== "local" ? section(t("own_speaker"), tick(t("own_speaker_on"), "own_speaker"),
        note(t(A.installed ? "own_speaker_note" : "e_hybrid_missing"))) : null,
      S.engine === "local" || S.own_speaker ? voiceBox() : null,
      S.engine === "local" ? section(t("glossary"), note(t("glossary_note")), words, el("div", { class: "line", style: "margin-top:10px" }, button(t("save"), saveWords))) : null,
      S.engine !== "local" ? section(null, S.engine === "gemini" && tick(t("echo"), "echo"), S.engine === "palabra" && tick(t("clone"), "clone_voice"),
        S.engine !== "gemini" && field(t("limit"), el("input", { type: "number", min: 0, max: 1440, value: S.daily_limit, onchange: e => change({ daily_limit: Math.max(0, Math.round(+e.target.value || 0)) }) }), t("limit_note")),
        note(t("key_safe"))) : null];
  },
  sound() {
    const pick = (key, list, first) => {
      const options = [["", first], ...list.map(d => [d.name, d.name])];
      if (S[key] && !list.some(d => d.name === S[key])) options.push([S[key], `${S[key]} (${t("gone")})`]);
      return select(options, S[key], v => attempt(() => change({ [key]: v })));
    };
    const real = l => l.filter(d => !d.cable), percent = v => v + "%";
    return [section(null,
        field(t("mic"), pick("mic", real(devs.inputs), t("auto"))),
        field(t("cable"), pick("virtual_out", devs.outputs, t("auto_cable"))),
        field(t("phones"), pick("headphones", real(devs.outputs), t("auto")))),
      devs.renamed != null && section(t("ren"), note(t("ren_note")), el("div", { class: "line" }, el("b", {}, devs.virtual_mic ?? ""),
        button(t(devs.renamed ? "ren_back" : "ren_go"), async () => { await invoke("rename_mic", { ours: !devs.renamed }); toast(t("ren_ok")); await loadDevices(); }))),
      section(null, tick(t("denoise"), "denoise"), field(t("gate"), slider("gate_db", -75, -20, v => `\u2066${v} dB\u2069`), t("gate_note"))),
      section(null, field(t("out_vol"), slider("output_volume", 0, 200, percent, 100)), field(t("mon_vol"), slider("monitor_volume", 0, 150, percent, 100)),
        field(t("orig"), slider("original_mix", 0, 60, percent, 100)))];
  },
  general() {
    return [...this.view(), ...this.keys()];
  },
  keys() {
    return [section(t("tab_keys"), note(t("keys_note")), tick(t("ptt_on"), "ptt"),
      ...["ptt", "translate", "mute", "overlay"].map(k => el("div", { class: "row" }, el("span", {}, t("k_" + k)),
        el("div", {}, el("button", { class: "do", onclick: e => record(k, e.currentTarget) }, el("kbd", {}, keyName(S.hotkeys[k])))))))];
  },
  view() {
    return [section(null,
      el("div", { class: "row" }, el("span", {}, t("ui")), el("div", { class: "uis", role: "radiogroup" }, ...UI_LANGS.map(([code, name, f]) =>
        el("button", { role: "radio", "aria-checked": String(S.ui === code), onclick: pressed(() => change({ ui: code })) }, flag({ flag: f }), name)))),
      field(t("theme"), select(["auto", "light", "dark"].map(v => [v, t("th_" + v)]), S.theme, v => change({ theme: v }))),
      field(t("cap_size"), slider("overlay_size", 14, 44, v => v)))];
  },
  more() {
    const name = el("input", { type: "text", placeholder: t("prof_name"), maxlength: 40 });
    const save = async () => { if (!name.value.trim()) { name.focus(); return toast(t("prof_empty")); } S = await invoke("save_profile", { name: name.value.trim() }); drawSettings(); toast(t("saved")); };
    const drop = async k => { const p = { ...S.profiles }; delete p[k]; await change({ profiles: p }); toast(t("prof_gone", `\u2068${k}\u2069`)); };
    const names = Object.fromEntries(["source", "target", "incoming"].map(k => [k, t("n_" + k)]));
    return [section(t("profiles"), note(t("profiles_note")),
        ...Object.keys(S.profiles).map(k => el("div", { class: "row" }, el("b", {}, k), el("div", { class: "line" }, button(t("use"), async () => { await change(S.profiles[k]); toast(t("prof_on", `\u2068${k}\u2069`)); }, true), button(t("del"), () => drop(k))))),
        el("div", { class: "row" }, name, el("div", {}, button(t("prof_save"), save)))),
      section(t("text"), el("div", { class: "line" }, button(t("text_save"), async () => {
        if (!$("[data-id]")) return toast(t("text_none"));
        const path = await invoke("save_text", { names });
        if (path) toast(t("saved_to", `\u2066${path}\u2069`));
      }), button(t("text_clear"), async () => { await invoke("clear_text"); Object.values(boxes).forEach(b => $(b).replaceChildren()); hints(); toast(t("text_cleared")); }))),
      section(t("about"), note(`RustyTranslationNow ${A.version}` + (A.portable ? ` · ${t("portable")}` : "")),
        el("div", { class: "line" }, button(t("upd_check"), async () => {
          const u = await invoke("check_update");
          if (u.state !== "newer") return toast(t(u.state === "none" ? "upd_none" : "upd_current"));
          if (await ask(t("upd_newer", u.version), t("upd_how"), t("upd_open"))) await openLink("releases");
        }), button(t("rep_save"), async () => { const path = await invoke("save_report"); if (path) toast(t("saved_to", `\u2066${path}\u2069`)); })),
        note(t("rep_note")))];
  },
  check() {
    const app = checks.filter(i => i.scope === "app"), local = checks.filter(i => i.scope === "local");
    const bad = app.some(i => i.status === "fail"), fullBad = full.some(i => i.status !== "ok");
    return [section(null, note(t("check_intro")), el("div", { class: "line" }, button(t(checking ? "checking" : "check_go"), runCheck, true, checking),
        !checking && app.length > 0 && el("b", { class: bad ? "badc" : "ok" }, t(bad ? "check_bad" : "check_ok")))),
      app.length > 0 && section(null, ...app.map(result)),
      section(t("full"), note(t("full_intro")), el("div", { class: "line" }, button(t("full_go"), runFull, true, checking),
        !fullOn && full.length > 0 && el("b", { class: fullBad ? "badc" : "ok" }, t(fullBad ? "full_bad" : "full_ok"))), ...full.map(fullResult)),
      local.length > 0 && section(t("check_local"), ...local.map(result))];
  },
};
const FIX = { cable: "cable", mic: "privacy", speaker: "sound", loop: "sound", key: "key", gpu: "driver" };
function result(i) {
  const soft = i.scope === "local" && i.status === "fail";
  const [mark, color] = i.status === "ok" ? ["✓", "ok"] : i.status === "warn" || soft ? ["!", "warnc"] : ["✕", "badc"];
  const why = i.id === "key" ? (i.why ? "key_" + i.why : "") : i.why ? `${i.id}_${i.why}` : "";
  const fix = i.status === "ok" || (i.id === "gpu" && i.why !== "driver") ? null : FIX[i.id];
  return el("div", { class: "result" }, el("i", { class: color }, mark), el("b", {}, t("c_" + i.id)),
    el("span", {}, [why && t(why), i.info && `\u2068${i.info}\u2069`].filter(Boolean).join(" ")),
    fix && button(t("fix_" + fix), () => fix === "key" ? openSettings("engine") : openLink(fix)));
}
const FULL_FIX = { none: "cable", silent: "sound", error: "sound", other: null, mixed: null };
function fullResult(i) {
  const [mark, color] = { ok: ["✓", "ok"], warn: ["!", "warnc"], fail: ["✕", "badc"], skip: ["–", "quiet"], run: ["", "spin"], wait: ["", ""] }[i.status];
  const key = i.status === "run" ? "f_run" : i.why === "missing" ? "key_missing" : ["f_", "e_"].map(p => p + i.why).find(k => WORDS[k]);
  const text = key && t(key, i.info), info = i.info && !(key && WORDS[key][1].includes("{}")) && `\u2068${i.info}\u2069`;
  const engine = i.status === "fail" && i.id !== "f_cable", fix = i.status === "fail" && FULL_FIX[i.why];
  return el("div", { class: "result" }, el("i", { class: color }, mark), el("b", {}, t("c_" + i.id)), el("span", {}, [text, info].filter(Boolean).join(" ")),
    engine ? button(t("open_settings"), () => openSettings("engine")) : fix && button(t("fix_" + fix), () => openLink(fix)));
}
/** A sentence through the whole chain. Only a paid engine asks first. */
async function runFull() {
  const price = { openai: 0.034, palabra: 0.04 }[S.engine];
  if (price && A.keys[S.engine] && !await ask(t("full_cost"), `$${(price / 2).toFixed(2)}`, t("full_yes"))) return;
  full = ["f_connect", "f_heard", "f_said", "f_voice", "f_cable"].map(id => ({ id, status: "wait" }));
  fullOn = checking = true;
  drawSettings();
  const done = await attempt(async () => { await invoke("full_check"); return true; });
  if (!done) full = [];
  fullOn = checking = false;
  drawSettings();
}
async function runCheck() {
  checks = []; checking = true;
  drawSettings();
  await attempt(() => invoke("check_computer"));
  checking = false;
  if (!S.welcomed) S = await invoke("change", { patch: { welcomed: true } });
  drawSettings();
}
let steps = null; // seconds in the last sentence of the local engine
const stepsText = () => ["s_pause", "s_listen", "s_translate", "s_voice"].map((k, i) => `${t(k)} ${steps[i].toFixed(1)}`).join(" · ");
// The voice that speaks now: the recording only when there is one.
const speaker = () => S.local_voice === "mine" && !S.voice_sample || S.local_voice === "trained" && !A.trained ? S.spare_voice : S.local_voice;
let playing = null;
async function hearVoice() {
  if (playing) { playing.pause(); playing = null; return drawSettings(); }
  const sound = new Audio(await invoke("hear_voice", { name: speaker() }));
  sound.onended = () => { if (playing === sound) { playing = null; drawSettings(); } };
  await sound.play();
  playing = sound;
  drawSettings();
}
const voices = () => ["man", "woman", ...(S.voice_sample ? ["mine"] : []), ...(A.trained ? ["trained"] : [])];
const voiceName = v => t(v === "mine" ? "voice" : v === "trained" ? "vt_voice" : v);
async function setVoice(voice) {
  if (voice === "mine" && !S.voice_sample) return toast(t("voice_first"));
  playing?.pause(); playing = null;
  await change(voice === "mine" || voice === "trained" ? { local_voice: voice } : { local_voice: voice, spare_voice: voice });
}
function voiceBox() {
  const now = speaker();
  return section(t("speaker"),
    el("div", { class: "uis", role: "radiogroup", "aria-label": t("speaker") }, ...["man", "woman", "mine", ...(A.trained ? ["trained"] : [])].map(v =>
      el("button", { role: "radio", "aria-checked": String(now === v), onclick: pressed(() => setVoice(v)) }, voiceName(v)))),
    el("div", { class: "line", style: "margin:10px 0" }, button(t(playing ? "hear_stop" : "hear"), hearVoice, false, recording)),
    note(t("spare_note", t(S.spare_voice))), note(t("voice_note")),
    el("div", { class: "line" }, button(t(recording ? "recording" : "record"), recordVoice, false, recording),
      button(t("tab_voice"), () => openSettings("voice")),
      S.voice_sample && button(t("voice_del"), async () => { playing?.pause(); playing = null; S = await invoke("delete_voice"); drawSettings(); })));
}
async function recordVoice() {
  playing?.pause(); playing = null;
  recording = true;
  drawSettings();
  try { S = await invoke("record_voice"); toast(t("voice_ok")); }
  catch (e) { String(e) === "quiet" ? toast(t("quiet")) : fail(String(e)); }
  recording = false;
  drawSettings();
}

function drawSettings() {
  if ($("#settings").hidden) return;
  $("#settings h1").textContent = t("settings");
  $("#back").textContent = t("back");
  $("#tabs").replaceChildren(...TABS.map(k => el("button", { "aria-current": String(tab === k), onclick: () => openSettings(k) },
    t(k === "check" ? "check" : "tab_" + k))));
  const panel = $("#panel"), at = panel.dataset.tab === tab ? panel.scrollTop : 0;
  panel.replaceChildren(...PANELS[tab]().filter(Boolean));
  panel.dataset.tab = tab;
  panel.scrollTop = at;
}

// ---- hotkeys --------------------------------------------------------------------------
const KEYS = { 8: "Backspace", 9: "Tab", 13: "Enter", 20: "Caps Lock", 32: "Space", 33: "Page Up", 34: "Page Down", 35: "End", 36: "Home", 37: "←", 38: "↑", 39: "→", 40: "↓", 45: "Insert", 46: "Delete", 186: ";", 187: "=", 188: ",", 189: "-", 190: ".", 191: "/", 192: "`", 219: "[", 220: "\\", 221: "]", 222: "'" };
function keyName(combo) {
  if (!combo) return t("none");
  return combo.split("+").map(p => {
    const n = +p;
    if (p === "win") return { macos: "Cmd", linux: "Super" }[A.os] ?? "Win";
    if (!n) return p[0].toUpperCase() + p.slice(1);
    if (n >= 112 && n <= 135) return "F" + (n - 111);
    if (n >= 96 && n <= 105) return "Num " + (n - 96);
    return KEYS[n] ?? String.fromCharCode(n);
  }).join(" + ");
}
function record(name, target) {
  target.replaceChildren(t("press"));
  const onKey = e => {
    e.preventDefault();
    e.stopPropagation();
    if ([16, 17, 18, 91, 92].includes(e.keyCode)) return;
    removeEventListener("keydown", onKey, true);
    const mods = [e.ctrlKey && "ctrl", e.altKey && "alt", e.shiftKey && "shift", e.metaKey && "win"].filter(Boolean);
    change({ hotkeys: { ...S.hotkeys, [name]: e.keyCode === 27 ? "" : [...mods, e.keyCode].join("+") } });
  };
  addEventListener("keydown", onKey, true);
}

function ask(text, detail, yes) {
  return new Promise(done => {
    const d = $("#ask");
    $("form", d).replaceChildren(el("p", {}, text), el("code", {}, detail),
      el("div", { class: "line" }, el("button", { class: "do main", value: "yes" }, yes), el("button", { class: "do", value: "" }, t("cancel"))));
    d.returnValue = "";
    d.onclose = () => done(d.returnValue === "yes");
    d.showModal();
  });
}

// ---- start ----------------------------------------------------------------------------
const darkQuery = matchMedia("(prefers-color-scheme: dark)");
function draw() {
  document.documentElement.lang = S.ui;
  document.dir = S.ui === "he" ? "rtl" : "ltr";
  document.documentElement.dataset.theme = S.theme === "auto" ? (darkQuery.matches ? "dark" : "light") : S.theme;
  drawTalk();
  drawSettings();
  drawRibbon();
}
async function reload() {
  A = await invoke("load");
  S = A.settings;
  running = A.running;
  status = A.status;
}
async function usage() {
  const u = await invoke("usage");
  $("#usage").textContent = u.minutes < 0.5 ? "" : t("used", Math.round(u.minutes)) + (u.dollars != null ? ` ($${u.dollars.toFixed(2)})` : "");
}
const ON = {
  status(s) {
    if (s === "device_back") s = "ready";
    status = s;
    running = s !== "stopped";
    if (!running) delay = null;
    drawTalk();
  },
  settings(s) { S = s; if (!$("#panel").contains(document.activeElement)) draw(); else drawTalk(); },
  keys(k) { A.keys = k; },
  mode(m) { A.mode = m; drawTalk(); },
  line: showLine,
  latency(v) { delay = ["delay", v]; drawDelay(); },
  steps(s) {
    steps = s;
    delay = ["delay_end", s[4]];
    drawDelay();
    if (tab === "engine" && !$("#panel").contains(document.activeElement)) drawSettings();
  },
  notice(code) { toast(t("e_" + code)); },
  error(e) { fail(e.code, e.detail); },
  full(i) { full = full.map(f => f.id === i.id ? i : f); if (tab === "check") drawSettings(); },
  check(i) { checks.push(i); if (tab === "check") drawSettings(); },
  install(p) { if (install) { install = { ...install, percent: Math.max(install.percent, p.percent), text: p.text }; drawSettings(); } },
};
(async () => {
  await listen("lt", e => ON[e.payload.kind]?.(e.payload.data));
  await reload();
  if (A.installing) install = { percent: 0, text: "" };
  $("#go").onclick = startStop;
  $("#swap").onclick = swap;
  $("#source").onclick = () => openPicker("source");
  $("#target").onclick = () => openPicker("target");
  $("#find").oninput = drawLangs;
  $("#find").onkeydown = e => { if (e.key === "Enter") { e.preventDefault(); $("#langs .grid button")?.click(); } };
  $("#close-picker").onclick = () => $("#picker").close();
  $("#picker").onclick = e => { if (e.target.id === "picker") e.target.close(); };
  $("#open-settings").onclick = () => openSettings(tab === "check" ? "engine" : tab);
  $("#open-check").onclick = () => openSettings("check");
  $("#back").onclick = () => { $("#settings").hidden = true; $("#talk").hidden = false; draw(); };
  darkQuery.onchange = draw;
  addEventListener("resize", drawRibbon);
  addEventListener("contextmenu", e => { if (!e.target.closest("input,textarea,.speech")) e.preventDefault(); });
  draw();
  A.lines.forEach(showLine);
  requestAnimationFrame(ribbon);
  usage();
  setInterval(usage, 5000);
  if (!S.welcomed) openSettings("check");
  loadDevices();
})();
