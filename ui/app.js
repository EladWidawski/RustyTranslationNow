"use strict";
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (q, from = document) => from.querySelector(q);
let A = {}, S = {}, tab = "engine", running = false, status = "stopped", checks = [], checking = false, install = null, recording = false;

const t = (key, value) => (WORDS[key]?.[S.ui === "en" ? 1 : 0] ?? key).replace("{}", value ?? "");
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
  region: "engine", model: "engine", language: "engine", local_missing: "engine", local: "engine", limit: "engine", no_cable: "check" };
function fail(raw, detail = "") {
  const [code, ...rest] = raw.split(": ");
  const known = WORDS["e_" + code];
  detail = detail || (known ? rest.join(": ") : raw);
  const place = PLACES[code];
  toast(t(known ? "e_" + code : "e_other") + (detail ? "\n" + detail.slice(0, 260) : ""),
    place && { text: t("open_settings"), go: () => openSettings(place) });
}

// ---- conversation ---------------------------------------------------------------------
const boxes = { source: "#said", target: "#heard", incoming: "#friends .speech" };
function hints() {
  for (const [kind, key] of [["source", "hint_me"], ["target", "hint_them"]]) {
    const box = $(boxes[kind]);
    if (!box.children.length || $(".hint", box)) box.replaceChildren(el("p", { class: "hint" }, t(key)));
  }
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

function drawTalk() {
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
    "aria-pressed": String(S[k]), disabled: k === "incoming" && S.engine === "local",
    onclick: () => attempt(() => change({ [k]: !S[k] })) }, t("t_" + k))));
  hints();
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
  const cell = l => el("button", { "aria-pressed": String(S[picking] === l.code), title: S.ui === "en" ? l.en : l.he,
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
async function ribbon(now) {
  requestAnimationFrame(ribbon);
  if (document.hidden || $("#talk").hidden || now - lastLevels < 33) return;
  lastLevels = now;
  let mic = -100, out = -100;
  if (running) [mic, out] = await invoke("levels");
  const size = v => Math.max(0, Math.min(1, (v + 58) / 50));
  for (const [k, v] of [["mic", mic], ["out", out]]) { history[k].copyWithin(1, 0); history[k][0] = size(v); }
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
  drawSettings();
}
const section = (title, ...kids) => el("section", {}, title && el("h2", {}, title), ...kids);
const note = text => el("p", { class: "quiet" }, text);
const button = (text, onclick, main, disabled) => el("button", { class: "do" + (main ? " main" : ""), onclick, disabled }, text);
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

let devs = { inputs: [], outputs: [] }, hardware = null;
async function loadDevices() { devs = await invoke("devices"); if (tab === "sound") drawSettings(); }
async function loadLocal() { hardware = await invoke("check_local"); if (tab === "engine") drawSettings(); }

const keyText = {}, keyNote = {};
function keyBox(name) {
  const input = el("input", { type: "password", autocomplete: "off", spellcheck: "false", "aria-label": t("key_ph"),
    placeholder: A.keys[name] ? t("key_saved") : t("key_ph"), oninput: e => { keyText[name] = e.target.value; } });
  input.value = keyText[name] ?? "";
  const save = async key => {
    keyNote[name] = ["quiet", t("checking")];
    drawSettings();
    const r = await attempt(() => invoke("save_key", { engine: name, key })) ?? { result: "network" };
    if (r.result !== "cut") delete keyText[name];
    keyNote[name] = [{ ok: "ok", removed: "quiet", network: "warnc", quota: "warnc" }[r.result] ?? "badc",
      t("key_" + r.result) + (r.detail ? " " + r.detail.slice(0, 220) : "")];
    drawSettings();
  };
  return el("div", { class: "more" },
    el("div", { class: "keyrow" }, input, button(t("key_save"), () => keyText[name]?.trim() && save(keyText[name]), true),
      button(t("key_get"), () => invoke("open", { name }))),
    keyNote[name] && el("p", { class: keyNote[name][0], role: "status" }, keyNote[name][1]),
    A.keys[name] && el("button", { class: "ghost", onclick: () => save("") }, t("key_remove")));
}
function localBox() {
  const done = A.installed;
  const run = async () => {
    install = { percent: 0, text: "" };
    drawSettings();
    try { await invoke("install_local"); }
    catch (e) {
      const code = String(e);
      if (!code.includes("cancelled")) toast(WORDS[code] ? t(code) : `${t("install_failed")}\n${code.slice(0, 300)}`);
    }
    install = null;
    await reload();
    drawSettings();
  };
  const pick = async () => { const r = await attempt(() => invoke("choose_folder")); if (r) { A.local_root = r.root; A.installed = r.installed; loadLocal(); } };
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
      ? el("div", {}, el("progress", { max: 100, value: install.percent }), el("p", { class: "quiet" }, el("code", {}, install.text)), button(t("cancel"), () => invoke("cancel_install")))
      : el("div", { class: "line" }, done && el("b", { class: "ok" }, t("installed")), button(t(done ? "reinstall" : "install"), run, !done), done && button(t("uninstall"), remove)));
}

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
      S.engine === "local" ? section(t("voice"), note(t("voice_note")), el("div", { class: "line" },
        button(t(recording ? "recording" : "record"), recordVoice, false, recording), S.voice_sample && button(t("voice_del"), async () => { S = await invoke("delete_voice"); drawSettings(); }))) : null,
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
      section(null, tick(t("denoise"), "denoise"), field(t("gate"), slider("gate_db", -75, -20, v => `\u2066${v} dB\u2069`), t("gate_note"))),
      section(null, field(t("out_vol"), slider("output_volume", 0, 200, percent, 100)), field(t("mon_vol"), slider("monitor_volume", 0, 150, percent, 100)),
        field(t("orig"), slider("original_mix", 0, 60, percent, 100)))];
  },
  keys() {
    return [section(null, note(t("keys_note")), tick(t("ptt_on"), "ptt"),
      ...["ptt", "translate", "mute", "overlay"].map(k => el("div", { class: "row" }, el("span", {}, t("k_" + k)),
        el("div", {}, el("button", { class: "do", onclick: e => record(k, e.currentTarget) }, el("kbd", {}, keyName(S.hotkeys[k])))))))];
  },
  view() {
    return [section(null,
      field(t("ui"), select([["he", "עברית"], ["en", "English"]], S.ui, v => change({ ui: v }))),
      field(t("theme"), select(["auto", "light", "dark"].map(v => [v, t("th_" + v)]), S.theme, v => change({ theme: v }))),
      field(t("cap_size"), slider("overlay_size", 14, 44, v => v)))];
  },
  more() {
    const name = el("input", { type: "text", placeholder: t("prof_name"), maxlength: 40 });
    const save = async () => { if (!name.value.trim()) return name.focus(); S = await invoke("save_profile", { name: name.value.trim() }); drawSettings(); };
    const drop = k => { const p = { ...S.profiles }; delete p[k]; change({ profiles: p }); };
    const names = Object.fromEntries(["source", "target", "incoming"].map(k => [k, t("n_" + k)]));
    return [section(t("profiles"), note(t("profiles_note")),
        ...Object.keys(S.profiles).map(k => el("div", { class: "row" }, el("b", {}, k), el("div", { class: "line" }, button(t("use"), () => attempt(() => change(S.profiles[k])), true), button(t("del"), () => drop(k))))),
        el("div", { class: "row" }, name, el("div", {}, button(t("prof_save"), save)))),
      section(t("text"), el("div", { class: "line" }, button(t("text_save"), async () => {
        if (!$("[data-id]")) return toast(t("text_none"));
        if (await attempt(() => invoke("save_text", { names }))) toast(t("saved"));
      }), button(t("text_clear"), async () => { await invoke("clear_text"); Object.values(boxes).forEach(b => $(b).replaceChildren()); hints(); toast(t("saved")); }))),
      section(null, note(`LiveTranslate ${A.version}`))];
  },
  check() {
    const app = checks.filter(i => i.scope === "app"), local = checks.filter(i => i.scope === "local");
    const bad = app.some(i => i.status === "fail");
    return [section(null, note(t("check_intro")), el("div", { class: "line" }, button(t(checking ? "checking" : "check_go"), runCheck, true, checking),
        !checking && app.length > 0 && el("b", { class: bad ? "badc" : "ok" }, t(bad ? "check_bad" : "check_ok")))),
      app.length > 0 && section(null, ...app.map(result)), local.length > 0 && section(t("check_local"), ...local.map(result))];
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
    fix && button(t("fix_" + fix), () => fix === "key" ? openSettings("engine") : invoke("open", { name: fix })));
}
async function runCheck() {
  checks = []; checking = true;
  drawSettings();
  await attempt(() => invoke("check_computer"));
  checking = false;
  if (!S.welcomed) S = await invoke("change", { patch: { welcomed: true } });
  drawSettings();
}
async function recordVoice() {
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
  $("#tabs").replaceChildren(...Object.keys(PANELS).map(k => el("button", { "aria-current": String(tab === k), onclick: () => openSettings(k) },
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
    if (!running) $("#latency").textContent = "";
    drawTalk();
  },
  settings(s) { S = s; if (!$("#panel").contains(document.activeElement)) draw(); else drawTalk(); },
  keys(k) { A.keys = k; },
  mode(m) { A.mode = m; drawTalk(); },
  line: showLine,
  latency(v) { $("#latency").textContent = t("delay", v.toFixed(1)); },
  error(e) { fail(e.code, e.detail); },
  check(i) { checks.push(i); if (tab === "check") drawSettings(); },
  install(p) { if (install) { install = { percent: Math.max(install.percent, p.percent), text: p.text }; drawSettings(); } },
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
})();
