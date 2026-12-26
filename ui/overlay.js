"use strict";
const timers = {};
// The end of a long line is what matters, so only the last words are shown.
const tail = text => { const w = text.split(" "); return w.length > 26 ? "…" + w.slice(-24).join(" ") : text; };
function show(id, text, seconds) {
  document.getElementById(id).textContent = tail(text);
  clearTimeout(timers[id]);
  timers[id] = setTimeout(() => { document.getElementById(id).textContent = ""; }, seconds * 1000);
}
const size = s => { document.body.style.fontSize = s.overlay_size + "px"; };
window.__TAURI__.event.listen("lt", ({ payload: { kind, data } }) => {
  if (kind === "line" && data.kind !== "source") show(data.kind, data.text, 6);
  if (kind === "settings") size(data);
});
window.__TAURI__.core.invoke("load").then(a => {
  size(a.settings);
  show("target", WORDS.cap_hint[a.settings.ui === "en" ? 1 : 0], 6);
});
