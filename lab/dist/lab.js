// src/color.ts
var HEX = /^#[0-9a-f]{6}$/i;
function isHex(value) {
  return typeof value === "string" && HEX.test(value);
}
var toLinear = (channel) => {
  const value = channel / 255;
  return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
};
var toGamma = (value) => {
  if (value <= 0) return 0;
  if (value >= 1) return 1;
  return value <= 31308e-7 ? 12.92 * value : 1.055 * value ** (1 / 2.4) - 0.055;
};
function hexToOklch(hex) {
  const n = Number.parseInt(hex.slice(1), 16);
  const r = toLinear(n >> 16 & 255);
  const g = toLinear(n >> 8 & 255);
  const b = toLinear(n & 255);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const lightness = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return { l: lightness, c: Math.hypot(a, bb), h: (Math.atan2(bb, a) * 180 / Math.PI + 360) % 360 };
}
function oklchToHex({ l, c, h }) {
  const a = c * Math.cos(h * Math.PI / 180);
  const b = c * Math.sin(h * Math.PI / 180);
  const lc = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const mc = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const sc = (l - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const rgb = [
    4.0767416621 * lc - 3.3077115913 * mc + 0.2309699292 * sc,
    -1.2684380046 * lc + 2.6097574011 * mc - 0.3413193965 * sc,
    -0.0041960863 * lc - 0.7034186147 * mc + 1.707614701 * sc
  ];
  return `#${rgb.map((value) => Math.round(toGamma(value) * 255).toString(16).padStart(2, "0")).join("")}`;
}

// src/model.ts
function isRecord(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function isStringArray(value) {
  return Array.isArray(value) && value.every((item) => typeof item === "string");
}
function parsePalette(value) {
  if (!isRecord(value) || typeof value.name !== "string" || !isStringArray(value.own) || !isRecord(value.values)) {
    throw new Error("a palette of the lab state is malformed");
  }
  return { name: value.name, own: value.own, values: value.values };
}
function parseState(value) {
  if (!isRecord(value) || typeof value.selected !== "string" || typeof value.preview !== "boolean" || !Array.isArray(value.palettes)) {
    throw new Error("the lab state is malformed");
  }
  return { selected: value.selected, preview: value.preview, palettes: value.palettes.map(parsePalette) };
}
function colorEntries(values, prefix = "") {
  return Object.entries(values).flatMap(([key, value]) => {
    const path = prefix ? `${prefix}.${key}` : key;
    if (isRecord(value)) return colorEntries(value, path);
    if (!isHex(value)) return [];
    return [{ key: path, table: prefix, value: value.toLowerCase() }];
  });
}
function changes(entries, drafts2) {
  const changed2 = {};
  for (const entry of entries) {
    const draft = drafts2.get(entry.key);
    if (draft !== void 0 && draft !== entry.value) changed2[entry.key] = draft;
  }
  return changed2;
}

// src/api.ts
async function request(path, init) {
  const response = await fetch(path, init);
  if (!response.ok) {
    const body = await response.json().catch(() => null);
    const message = typeof body === "object" && body !== null && "error" in body && typeof body.error === "string" ? body.error : response.statusText;
    throw new Error(message);
  }
  return response;
}
function post(path, body) {
  return request(path, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
}
async function state(response) {
  const body = await response.json();
  return parseState(body);
}
async function fetchState() {
  return state(await request("api/state"));
}
async function fetchPreview(name, values) {
  return (await post("api/preview", { name, values })).text();
}
async function save(name, values) {
  return state(await post("api/save", { name, values }));
}
async function apply(name) {
  return state(await post("api/apply", { name }));
}

// src/main.ts
var PREVIEW_DELAY_MS = 120;
var DECIMALS = [2, 3, 0];
function byId(id, type) {
  const found = document.getElementById(id);
  if (!(found instanceof type)) throw new Error(`the page lacks the element #${id}`);
  return found;
}
var tabs = byId("tabs", HTMLElement);
var reference = byId("reference", HTMLSelectElement);
var editors = byId("editors", HTMLElement);
var previews = byId("previews", HTMLElement);
var status = byId("status", HTMLElement);
var saveButton = byId("save", HTMLButtonElement);
var revertButton = byId("revert", HTMLButtonElement);
var applyButton = byId("apply", HTMLButtonElement);
var state2 = { selected: "", preview: false, palettes: [] };
var current = "";
var compared = "";
var drafts = /* @__PURE__ */ new Map();
var previewTimer;
function draftsOf(name) {
  let palette = drafts.get(name);
  if (!palette) {
    palette = /* @__PURE__ */ new Map();
    drafts.set(name, palette);
  }
  return palette;
}
function entriesOf(name) {
  const palette = state2.palettes.find((candidate) => candidate.name === name);
  return palette ? colorEntries(palette.values) : [];
}
function report(message, failed = false) {
  status.textContent = message;
  status.classList.toggle("failed", failed);
}
function make(tag, className = "", text = "") {
  const made = document.createElement(tag);
  made.className = className;
  made.textContent = text;
  return made;
}
function slider(label, max, step) {
  const box = make("label");
  const input = make("input");
  input.type = "range";
  input.min = "0";
  input.max = String(max);
  input.step = String(step);
  const value = make("i");
  box.append(make("b", "", label), value, input);
  return { box, input, value };
}
function row(entry, own) {
  const box = make("div", own ? "row" : "row inherited");
  box.dataset.key = entry.key;
  const picker = make("input");
  picker.type = "color";
  picker.setAttribute("aria-label", entry.key);
  const hex = make("span", "hex");
  const sliders = [slider("L", 1, 5e-3), slider("C", 0.37, 2e-3), slider("h", 360, 1)];
  const group = make("span", "sliders");
  group.append(...sliders.map((part) => part.box));
  box.append(picker, make("span", "name", entry.key), hex, group);
  const sync = (source) => {
    const value = draftsOf(current).get(entry.key) ?? entry.value;
    const { l, c, h } = hexToOklch(value);
    if (source !== "picker") picker.value = value;
    if (source !== "sliders") {
      const parts = [l, c, h];
      sliders.forEach((part, index) => {
        part.input.value = String(parts[index] ?? 0);
      });
    }
    sliders.forEach((part, index) => {
      part.value.textContent = Number(part.input.value).toFixed(DECIMALS[index] ?? 0);
    });
    hex.textContent = value;
    box.classList.toggle("changed", value !== entry.value);
  };
  const edit = (value, source) => {
    draftsOf(current).set(entry.key, value);
    sync(source);
    changed();
  };
  picker.addEventListener("input", () => edit(picker.value, "picker"));
  for (const part of sliders) {
    part.input.addEventListener("input", () => {
      const [l, c, h] = sliders.map((each) => Number(each.input.value));
      edit(oklchToHex({ l: l ?? 0, c: c ?? 0, h: h ?? 0 }), "sliders");
    });
  }
  sync("all");
  return box;
}
function renderEditors() {
  const palette = state2.palettes.find((candidate) => candidate.name === current);
  editors.replaceChildren();
  if (!palette) return;
  let table;
  for (const entry of colorEntries(palette.values)) {
    if (entry.table !== table) {
      table = entry.table;
      editors.append(make("h2", "", table || "top level"));
    }
    editors.append(row(entry, palette.own.includes(entry.key)));
  }
}
function renderTabs() {
  tabs.replaceChildren(
    ...state2.palettes.map(({ name }) => {
      const button = make("button", name === current ? "active" : "", name === state2.selected ? `${name} (selected)` : name);
      button.type = "button";
      button.addEventListener("click", () => {
        current = name;
        render();
      });
      return button;
    })
  );
  reference.replaceChildren(...state2.palettes.map(({ name }) => new Option(name, name, false, name === compared)));
}
function swatches(name, values) {
  const grid = make("div", "swatches");
  for (const entry of entriesOf(name)) {
    const swatch = make("span", "swatch", entry.key);
    swatch.style.background = values[entry.key] ?? entry.value;
    swatch.title = entry.key;
    grid.append(swatch);
  }
  return grid;
}
async function previewOf(name, values) {
  const figure = make("figure");
  figure.append(make("figcaption", "", name === current ? `${name}, editing` : name));
  if (state2.preview) {
    const frame = make("iframe");
    frame.title = `preview of ${name}`;
    frame.srcdoc = await fetchPreview(name, values);
    figure.append(frame);
  } else {
    figure.append(swatches(name, values));
  }
  return figure;
}
async function renderPreviews() {
  try {
    const edited = changes(entriesOf(current), draftsOf(current));
    previews.replaceChildren(await previewOf(current, edited), await previewOf(compared || current, {}));
  } catch (error) {
    report(error instanceof Error ? error.message : String(error), true);
  }
}
function changed() {
  const count = Object.keys(changes(entriesOf(current), draftsOf(current))).length;
  saveButton.disabled = count === 0;
  revertButton.disabled = count === 0;
  applyButton.disabled = count > 0;
  applyButton.title = count > 0 ? "Save the changes before applying the palette" : "";
  clearTimeout(previewTimer);
  previewTimer = setTimeout(() => void renderPreviews(), PREVIEW_DELAY_MS);
}
function render() {
  renderTabs();
  renderEditors();
  changed();
}
async function act(work, done) {
  try {
    report("working");
    state2 = await work();
    drafts.delete(current);
    render();
    report(done);
  } catch (error) {
    report(error instanceof Error ? error.message : String(error), true);
  }
}
saveButton.addEventListener("click", () => void act(() => save(current, changes(entriesOf(current), draftsOf(current))), `saved ${current}`));
applyButton.addEventListener("click", () => void act(() => apply(current), `applied ${current}`));
revertButton.addEventListener("click", () => {
  drafts.delete(current);
  render();
  report(`reverted ${current}`);
});
reference.addEventListener("change", () => {
  compared = reference.value;
  void renderPreviews();
});
async function start() {
  try {
    state2 = await fetchState();
    current = state2.selected;
    compared = state2.palettes.find(({ name }) => name !== current)?.name ?? current;
    render();
    report("");
  } catch (error) {
    report(error instanceof Error ? error.message : String(error), true);
  }
}
void start();
