// PROTOTYPE: passes the browser's events to the app and asks it for a frame at each screen refresh.
const canvas = document.getElementById("canvas"), typed = document.getElementById("typed"), wait = document.getElementById("wait");
const mac = /Mac/.test(navigator.platform), dark = matchMedia("(prefers-color-scheme: dark)");
const now = () => performance.now();
const size = () => { const s = devicePixelRatio; return [Math.round(innerWidth * s), Math.round(innerHeight * s), s]; };
const held = e => (e.shiftKey ? 1 : 0) | (e.ctrlKey ? 2 : 0) | (e.altKey ? 4 : 0) | (e.metaKey ? 8 : 0);
const say = text => { wait.textContent = text; wait.hidden = false; wait.style.display = "grid"; };

(async () => {
  const emoji = fetch("emoji.ttf").then(r => r.ok ? r.arrayBuffer() : null).catch(() => null);
  const app = await createNotebook({ canvas, print: console.log, printErr: console.error,
    onAbort: why => say("The demo stopped: " + why + ". Reload to start again.") });
  const font = await emoji;
  if (font) app.FS.writeFile("/emoji.ttf", new Uint8Array(font));

  const [w, h, s] = size();
  canvas.width = w; canvas.height = h;
  const context = app.GL.createContext(canvas, { majorVersion: 2, alpha: false, antialias: false, depth: false, stencil: true, powerPreference: "high-performance" });
  if (!context) return say("This browser offers no WebGL 2.");
  app.GL.makeContextCurrent(context);

  // The zone's offsets, looked up a day at a time from 1970 to 2100, so notes show the viewer's own time.
  const offset = t => -new Date(t * 1000).getTimezoneOffset() * 60;
  let last = offset(0); const first = last;
  for (let t = 0; t < 4102444800; t += 86400) {
    const next = offset(t + 86400);
    if (next !== last) {
      let a = t, b = t + 86400;
      while (b - a > 1) { const m = Math.floor((a + b) / 2); if (offset(m) === last) a = m; else b = m; }
      app._wd_zone_change(b, next); last = next;
    }
  }
  if (!app._wd_start(now(), w, h, s, dark.matches ? 1 : 0, mac ? 1 : 0, first)) return say("The demo could not draw. See the console.");

  const withText = (text, act) => { const n = app.lengthBytesUTF8(text) + 1, p = app._malloc(n); app.stringToUTF8(text, p, n); act(p); app._free(p); };
  const obey = () => {
    for (const line of app.UTF8ToString(app._wd_told(now())).split("\n")) {
      const at = line.indexOf(" "), what = at < 0 ? line : line.slice(0, at), rest = line.slice(at + 1);
      if (what === "cursor") canvas.style.cursor = rest;
      else if (what === "caret") { const [x, y, height] = rest.split(" "); Object.assign(typed.style, { left: x + "px", top: y + "px", height: height + "px" }); }
      else if (what === "copy") navigator.clipboard?.writeText(rest.replace(/\\(.)/g, (_, c) => c === "n" ? "\n" : c)).catch(console.warn);
    }
  };

  const resize = () => { app._wd_resize(now(), ...size()); };
  addEventListener("resize", resize);
  dark.addEventListener("change", () => app._wd_appearance(now(), dark.matches ? 1 : 0));
  addEventListener("focus", () => { app._wd_focus(now(), 1); typed.focus({ preventScroll: true }); });
  addEventListener("blur", () => app._wd_focus(now(), 0));

  const pointer = (phase, e) => { const s = devicePixelRatio; app._wd_pointer(now(), phase, e.clientX * s, e.clientY * s, Math.max(e.button, 0), held(e)); obey(); };
  canvas.addEventListener("pointermove", e => pointer(0, e));
  canvas.addEventListener("pointerdown", e => { e.preventDefault(); canvas.setPointerCapture(e.pointerId); typed.focus({ preventScroll: true }); pointer(1, e); });
  // The browser reports a second button of a chord as a move; the demo leaves chords out.
  canvas.addEventListener("pointerup", e => pointer(2, e));
  canvas.addEventListener("mousedown", e => e.preventDefault());
  addEventListener("contextmenu", e => e.preventDefault());

  // A mouse wheel comes in jumps of about 100 pixels, which are spread over a few frames; a touchpad's come as they are.
  let glide = 0, glideHeld = 0;
  addEventListener("wheel", e => {
    e.preventDefault();
    if (e.ctrlKey && !mac) return;
    const s = devicePixelRatio, unit = e.deltaMode === 1 ? 40 : e.deltaMode === 2 ? innerHeight : 1;
    const notch = !e.deltaX && Math.abs(e.deltaY * unit) >= 50 && Math.abs(e.wheelDeltaY) % 120 === 0;
    if (notch) { glide += e.deltaY * unit * s; glideHeld = held(e); return; }
    glide = 0;
    app._wd_wheel(now(), e.deltaX * unit * s, e.deltaY * unit * s, held(e)); obey();
  }, { passive: false });

  const key = (down, name, e) => withText(name, p => app._wd_key(now(), down, p, e.repeat ? 1 : 0, held(e)));
  const copied = e => (mac ? e.metaKey : e.ctrlKey) && !e.altKey;
  addEventListener("keydown", e => {
    if (e.isComposing || e.key === "Dead" || e.key === "Process" || e.key === "Unidentified") return;
    // Reload, developer tools and new tabs stay the browser's; a paste waits for the browser's paste event.
    if (/^F\d/.test(e.key) || (copied(e) && /^[rwtnlq]$/i.test(e.key) && !e.shiftKey) || (copied(e) && e.shiftKey && /^[ijcr]$/i.test(e.key))) return;
    if (copied(e) && e.key.toLowerCase() === "v") { pasteKey = { key: e.key, repeat: false, shiftKey: e.shiftKey, ctrlKey: e.ctrlKey, altKey: false, metaKey: e.metaKey }; return; }
    e.preventDefault();
    key(1, e.key, e); obey();
  });
  addEventListener("keyup", e => { if (!e.isComposing) { key(0, e.key, e); obey(); } });
  let pasteKey = null;
  addEventListener("paste", e => {
    e.preventDefault();
    const text = e.clipboardData.getData("text/plain").replace(/\r\n?/g, "\n");
    if (text) withText(text, p => app._wd_clipboard(p));
    if (pasteKey) { key(1, pasteKey.key, pasteKey); key(0, pasteKey.key, pasteKey); pasteKey = null; }
    obey();
  });

  let composing = false;
  typed.addEventListener("compositionstart", () => { composing = true; });
  typed.addEventListener("compositionupdate", e => { withText(e.data, p => app._wd_compose(now(), 0, p)); obey(); });
  typed.addEventListener("compositionend", e => { composing = false; withText(e.data, p => app._wd_compose(now(), 1, p)); typed.value = ""; obey(); });
  typed.addEventListener("input", e => { if (composing || e.isComposing || e.inputType === "insertCompositionText") return; if (e.data) withText(e.data, p => app._wd_compose(now(), 1, p)); typed.value = ""; obey(); });

  const times = window.frameTimes = [];
  const refresh = () => {
    if (Math.abs(glide) > 0) {
      const step = Math.abs(glide) < 2 ? glide : glide * 0.28; glide -= step;
      app._wd_wheel(now(), 0, step, glideHeld);
    }
    const [w, h] = size();
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; resize(); }
    const started = now();
    if (app._wd_refresh(started)) { times.push(now() - started); if (times.length > 600) times.shift(); }
    obey();
    requestAnimationFrame(refresh);
  };
  typed.focus({ preventScroll: true });
  wait.style.display = "none";
  refresh();
  window.demoReady = true;
})().catch(why => { console.error(why); say("The demo did not start: " + why); });
