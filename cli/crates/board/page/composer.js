import * as dom from "./dom.js";
import { api, attempt, card as cardOf, isCommand, isSkill, open, pickDefaults, state, toast } from "./app.js";
import { brand } from "./brand.js";
import { openConsole } from "./consolepanel.js";
import { ACTIONS, actionsFor, chipOf, facing, marked, placeOf, placeholderOf, sentNote, stageOf, toneOf } from "./dock.js";
import { buttonOf, commandGroups, editedText, effortGroups, matching, pictured, queueKey, replaced, sendable, titled, tokenAt } from "./draft.js";
import { attachMenu, toggleMenu } from "./menu.js";
import { EFFORTS, effortLabel, modelLabel, modelRows } from "./models.js";
import { MOST, chooseImages, dataOf, imagesIn, pictureOf, roomFor } from "./pictures.js";
import { createQueue, sendQueued, takeQueued } from "./queue.js";
import { stageMark } from "./stages.js";
import { t } from "./words.js";

const { h, icon, replace, split } = dom;
const HISTORY = "board.history";
const TALL = 132;
const GLYPHS = {
  clip: [20, '<path d="M16.2 9.2 9.7 15.7a3.9 3.9 0 0 1-5.5-5.5l7-7a2.6 2.6 0 0 1 3.7 3.7l-6.9 6.9a1.3 1.3 0 0 1-1.8-1.8l6-6"/>'],
  hash: [20, '<path d="M8 3.2 6.2 16.8M13.8 3.2 12 16.8M3.5 7.5h13.5M3 12.5h13.5"/>'],
  at: [20, '<circle cx="10" cy="10" r="3.2"/><path d="M13.2 7v4.2a2.3 2.3 0 0 0 4.3 1.1A7.5 7.5 0 1 0 14 16.6"/>'],
  slash: [20, '<path d="M12.8 3.2 7.2 16.8"/>'],
  chevron: [12, '<path d="m3.2 4.8 2.8 2.8 2.8-2.8"/>'],
  pencil: [20, '<path d="m3.5 16.5.8-3.6 9.3-9.3a1.7 1.7 0 0 1 2.4 0l.4.4a1.7 1.7 0 0 1 0 2.4l-9.3 9.3Z"/><path d="m12.2 5 2.8 2.8"/>'],
  bolt: [16, '<path d="M8.9 1.9 3.6 9h3.9l-.6 5.1L12.4 7H8.4l.5-5.1z"/>'],
  gauge: [16, '<path d="M2.6 11.4a5.6 5.6 0 1 1 10.8 0"/><path d="M8 9.6l2.6-3.2"/>'],
  spark: [16, '<path d="M8 2v12M2.8 5l10.4 6M13.2 5 2.8 11"/>'],
  stop: [10, '<rect x="1.5" y="1.5" width="7" height="7" rx="1" fill="currentColor" stroke="none"/>'],
};
const MARKS = {
  plan: () => stageMark("plan", 14),
  stop: () => glyph("stop", 10),
  pull: () => icon("pull"),
  bolt: () => glyph("bolt", 16),
  gauge: () => glyph("gauge", 16),
  spark: () => glyph("spark", 16),
  terminal: () => icon("terminal"),
};

function glyph(name, size = 20) {
  const [box, markup] = GLYPHS[name];
  return h("span.glyph", { html: `<svg width="${size}" height="${size}" viewBox="0 0 ${box} ${box}" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${markup}</svg>` });
}

function taskMark(card) {
  const tone = toneOf(card);
  return h(`span.dock-mark${tone ? `.${tone}` : ""}`, {}, stageMark(card ? stageOf(card) : "brief", 14));
}

function told(text, label, run) {
  if (dom.toast) return dom.toast(text, { action: { label, run } });
  toast(text);
}

function remembered() {
  return JSON.parse(localStorage.getItem(HISTORY) || "[]");
}

function remember(text) {
  localStorage.setItem(HISTORY, JSON.stringify([text, ...remembered().filter((each) => each !== text)].slice(0, 100)));
}

function skillsListed() {
  const listed = new Map(state.skills.map((skill) => [skill.name, skill.description]));
  for (const entry of state.menu?.entries || []) if (isSkill(entry.name) && !listed.has(entry.name)) listed.set(entry.name, entry.description);
  return [...listed];
}

function knownWord(word) {
  const name = word.slice(1);
  if (word[0] === "#") return true;
  if (word[0] === "@") return state.mentions.agents.some((each) => each.name === name);
  return isSkill(name) || (state.menu?.entries || []).some((entry) => entry.name === name);
}

async function act(id, card, stop) {
  if (id === "stop") return stop();
  if (id === "plan") return attempt(() => api("POST", `/api/cards/${card.id}/start`));
  const delivered = await attempt(() => api("POST", `/api/cards/${card.id}/deliver`));
  if (delivered?.pull) toast(t("Pull request #{} opened", delivered.pull.number));
}

export function createComposer(options) {
  const task = () => options.task?.() || null;
  const local = { effort: options.effort?.() || state.effort || "high", model: options.model?.() || "", images: [] };
  const look = { token: null, level: null, shut: "", files: [] };
  let past = null;
  let asking = 0;
  const filing = () => Boolean(options.files && task());
  const textarea = h("textarea.dock-text", { rows: 1, role: "combobox" });
  const mirror = h("div.dock-mirror", { "aria-hidden": "true" });
  const thumbs = h("ul.dock-files", { "aria-label": t("Attached images") });
  const context = h("div.dock-context");
  const tool = (name, tip, keys, run, extra = {}) => h("button.icon-btn", { type: "button", "data-tip": tip, "data-keys": keys, "data-side": "top", "aria-label": tip, onclick: run, ...extra }, glyph(name, 16));
  const hashTool = tool("hash", t("Mention a file"), "#", () => start("#"));
  const atTool = tool("at", t("Mention an agent"), "@", () => start("@"));
  const tools = h("span.dock-tools", {}, options.images ? tool("clip", t("Attach images"), null, () => chooseImages(attach)) : null, hashTool, atTool, tool("slash", t("Run a command"), "/", () => start("/"), { "data-commands": "" }));
  const modelButton = h("button.drop", { type: "button", "aria-haspopup": "dialog", onclick: () => openModels() });
  const effortButton = h("button.drop", { type: "button", "aria-haspopup": "dialog", onclick: () => openEfforts() });
  const sendButton = h("button.send", { type: "button", "data-side": "top", onclick: () => (buttonOf(draft()) === "stop" ? options.onStop?.() : send()) });
  const bar = h("div.dock-bar", {}, tools, h("span.dock-run", {}, modelButton, effortButton, sendButton));
  const queue = createQueue({ glyph, onNow: (entry) => sendNow(entry), onEdit: (entry) => edit(entry), onRemove: (entry) => takeBack(entry, false) });
  const box = h("div.dock.composer", {}, queue.element, thumbs, h("div.dock-field", {}, mirror, textarea), bar);
  const menu = attachMenu({ field: textarea, anchor: box, label: t("Suggestions"), side: "top", fit: true, className: "dock-list", onEscape: back });
  const element = h("div.dock-inner", {}, context, box);

  const running = () => task()?.state === "running";
  const queued = () => task()?.queued || [];
  const draft = () => ({ text: textarea.value, images: local.images.length, titled: !task(), running: running() });

  function grow() {
    textarea.style.height = "auto";
    textarea.style.height = `${Math.min(textarea.scrollHeight, TALL)}px`;
    textarea.style.overflowY = textarea.scrollHeight > TALL ? "auto" : "hidden";
    paintMirror();
  }

  function paintMirror() {
    replace(
      mirror,
      marked(textarea.value, knownWord).map((part) => (typeof part === "string" ? part : h("mark", {}, part.mark))),
      "\n",
    );
    mirror.scrollTop = textarea.scrollTop;
  }

  function write(text, caret) {
    textarea.value = text;
    textarea.focus();
    textarea.setSelectionRange(caret, caret);
    grow();
    paint();
    lookUp();
  }

  function start(sign) {
    const from = textarea.selectionStart ?? textarea.value.length;
    const gap = from > 0 && !/\s/.test(textarea.value[from - 1]) ? " " : "";
    look.shut = "";
    look.level = null;
    write(`${textarea.value.slice(0, from)}${gap}${sign}${textarea.value.slice(textarea.selectionEnd ?? from)}`, from + gap.length + 1);
  }

  function send() {
    const text = textarea.value.trim();
    if (!sendable(draft())) return;
    const images = local.images.map(dataOf);
    if (text) remember(text);
    past = null;
    options.onSend({ text, images, effort: local.effort, model: local.model, ...(task() ? {} : titled(text)) });
    textarea.value = "";
    local.images = [];
    hide();
    grow();
    paint();
  }

  async function takeBack(entry, editing) {
    const id = task()?.id;
    const taken = id && (await takeQueued(id, entry.id));
    textarea.focus();
    if (!taken || !editing) return;
    local.images = [...pictured(taken.images), ...local.images].slice(0, MOST);
    write(editedText(taken.text, textarea.value), taken.text.length);
  }

  function edit(entry) {
    return takeBack(entry, true);
  }

  function sendNow(entry) {
    const id = task()?.id;
    if (id) sendQueued(id, entry.id);
    textarea.focus();
  }

  async function attach(files) {
    const room = roomFor(local.images.length, files.length);
    if (room < files.length) toast(t("{} images at most", MOST), true);
    for (const file of files.slice(0, room)) {
      try {
        local.images.push(await pictureOf(file));
      } catch {
        toast(t("Unable to read {}", file.name), true);
      }
      paint();
    }
    textarea.focus();
  }

  function recall(step) {
    const at = textarea.selectionStart;
    const edge = step > 0 ? textarea.value.slice(0, at) : textarea.value.slice(at);
    if (edge.includes("\n") || (step < 0 && !past)) return false;
    const lines = remembered();
    const index = (past?.index ?? -1) + step;
    if (index >= lines.length) return false;
    const before = past?.draft ?? textarea.value;
    past = index < 0 ? null : { index, draft: before };
    write(index < 0 ? before : lines[index], (index < 0 ? before : lines[index]).length);
    return true;
  }

  function setEffort(value) {
    if (value === local.effort) return;
    local.effort = value;
    options.onEffort?.(value);
    paint();
  }

  function setModel(value) {
    if (value === local.model) return;
    local.model = value;
    options.onModel?.(value);
    paint();
  }

  function modelItems(kind) {
    return modelRows(state.models, state.model, local.model).map((row) => ({ kind, value: row.value, label: row.title, note: row.line, on: row.on, mark: kind === "pickModel" ? "bolt" : null, run: () => setModel(row.value) }));
  }

  function openModels() {
    toggleMenu({ anchor: modelButton, label: t("Model"), side: "top-end", groups: [{ items: modelItems("model") }] });
  }

  function openEfforts() {
    toggleMenu({ anchor: effortButton, label: t("Effort"), side: "top-end", groups: [{ items: EFFORTS.map((each) => ({ label: each.label(), on: each.value === local.effort, run: () => setEffort(each.value) })) }] });
  }

  function actionRows() {
    const card = task();
    return actionsFor(card).map((id) => ({ id, label: ACTIONS[id].label(), word: ACTIONS[id].word, run: () => act(id, card, () => options.onStop?.()) }));
  }

  function groupsFor(token) {
    if (token.sign === "#") return [{ items: look.files.map((path) => ({ kind: "file", value: path, label: split(path).base, dim: split(path).dir ? `${split(path).dir}/` : "", icon: "file" })) }];
    if (token.sign === "@") return matching([{ items: state.mentions.agents.map((each) => ({ kind: "agent", value: each.name, label: each.name, icon: "person" })) }], token.query);
    if (look.level === "model") return [{ label: t("Model"), items: modelItems("pickModel") }];
    if (look.level === "effort") return effortGroups(local.effort);
    const entries = (state.menu?.entries || []).filter((entry) => !isSkill(entry.name));
    return matching(commandGroups({ actions: actionRows(), entries, skills: skillsListed(), model: local.model || state.model, effort: local.effort }), token.query);
  }

  function hide() {
    look.token = null;
    look.level = null;
    menu.hide();
  }

  function back() {
    if (look.level) {
      look.level = null;
      look.token = null;
      return lookUp();
    }
    look.shut = look.token ? `${look.token.sign}:${look.token.start}` : "";
    hide();
  }

  function runnable(groups) {
    return groups.map((group) => ({ ...group, items: group.items.map((item) => ({ ...item, icon: item.mark ? MARKS[item.mark]() : item.icon, code: item.code || item.kind === "file", run: () => choose(item) })) }));
  }

  async function lookUp() {
    const signs = filing() ? ["#", "@", "/"] : ["@", "/"];
    const token = tokenAt(textarea.value, textarea.selectionStart, signs);
    const key = token ? `${token.sign}:${token.start}` : "";
    if (!token) look.shut = "";
    if (!token || key === look.shut || document.activeElement !== textarea) return hide();
    if (look.token && `${look.token.sign}:${look.token.start}` !== key) look.level = null;
    const ticket = ++asking;
    if (token.sign === "#") look.files = await options.files(token.query);
    if (ticket !== asking) return;
    const same = menu.open() && look.token && look.token.sign === token.sign && look.token.query === token.query;
    look.token = token;
    const groups = groupsFor(token);
    const rows = groups.flatMap((group) => group.items);
    if (!rows.length && !look.level) return hide();
    const at = same ? menu.at() : look.level ? Math.max(0, rows.findIndex((row) => row.on)) : 0;
    menu.show(runnable(groups), at);
  }

  function put(word) {
    const next = replaced(textarea.value, look.token, textarea.selectionStart, word);
    look.level = null;
    write(next.text, next.caret);
  }

  function choose(item) {
    if (item.kind === "file") return put(`#${item.value} `);
    if (item.kind === "agent") return put(`@${item.value} `);
    if (item.kind === "skill") return put(`/${item.value} `);
    if (item.kind === "model" || item.kind === "effort") {
      look.level = item.kind;
      look.token = null;
      return lookUp();
    }
    if (item.kind === "pickModel") setModel(item.value);
    if (item.kind === "pickEffort") setEffort(item.value);
    const rest = replaced(textarea.value, look.token, textarea.selectionStart, "");
    if (item.kind === "command" && !rest.text.trim()) {
      textarea.value = `/${item.value}`;
      return send();
    }
    if (item.kind === "command") return put(`/${item.value} `);
    look.level = null;
    write(rest.text, rest.caret);
    if (item.kind === "action") item.run();
  }

  function paintThumbs() {
    replace(
      thumbs,
      local.images.map((url, index) =>
        h(
          "li.dock-thumb",
          {},
          h("img", { src: url, alt: t("Attached image {}", index + 1) }),
          h("button", { type: "button", "aria-label": t("Remove image {}", index + 1), onclick: () => ((local.images = local.images.filter((each) => each !== url)), paint(), textarea.focus()) }, icon("x")),
        ),
      ),
    );
    thumbs.hidden = !local.images.length;
  }

  function paintSend() {
    const kind = buttonOf(draft());
    const tip = kind === "stop" ? t("Stop") : running() ? t("Queue") : t("Send");
    sendButton.classList.toggle("stop", kind === "stop");
    sendButton.disabled = kind === "off";
    sendButton.dataset.tip = tip;
    sendButton.dataset.keys = kind === "stop" ? "Esc" : "↵";
    sendButton.setAttribute("aria-label", tip);
    const want = kind === "stop" ? "stop" : "arrowUp";
    if (sendButton.dataset.glyph !== want) replace(sendButton, kind === "stop" ? glyph("stop", 12) : icon(want));
    sendButton.dataset.glyph = want;
  }

  function paint() {
    local.model = options.model?.() ?? local.model;
    local.effort = options.effort?.() || local.effort;
    const card = task();
    const placeholder = placeholderOf({ card, review: Boolean(options.review?.()), running: running() }, brand.title);
    if (textarea.placeholder !== placeholder) {
      textarea.placeholder = placeholder;
      textarea.setAttribute("aria-label", placeholder);
    }
    hashTool.hidden = !filing();
    atTool.hidden = filing();
    box.classList.toggle("plan", card?.mode === "plan");
    const model = modelLabel(local.model || state.model);
    replace(modelButton, h("span", {}, model), glyph("chevron", 12));
    modelButton.setAttribute("aria-label", t("Model: {}", model));
    replace(effortButton, h("span", {}, effortLabel(local.effort)), glyph("chevron", 12));
    effortButton.setAttribute("aria-label", t("Effort: {}", effortLabel(local.effort)));
    replace(context, options.context?.() || null);
    paintThumbs();
    paintSend();
    queue.show(queued());
  }

  textarea.addEventListener("input", () => {
    grow();
    paint();
    lookUp();
  });
  textarea.addEventListener("scroll", () => (mirror.scrollTop = textarea.scrollTop));
  textarea.addEventListener("keydown", (event) => {
    if (event.isComposing) return;
    if (menu.key(event)) return;
    if (event.key === "Escape") {
      event.preventDefault();
      if (buttonOf(draft()) === "stop") return options.onStop?.();
      return textarea.blur();
    }
    const waiting = queued();
    const asked = queueKey({ key: event.key, shift: event.shiftKey, command: event.metaKey || event.ctrlKey, empty: !sendable(draft()), queued: waiting.length });
    if (asked) {
      event.preventDefault();
      return asked === "now" ? sendNow(waiting[0]) : edit(waiting[waiting.length - 1]);
    }
    if ((event.key === "ArrowUp" || event.key === "ArrowDown") && !event.shiftKey && recall(event.key === "ArrowUp" ? 1 : -1)) return event.preventDefault();
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      send();
    }
  });
  textarea.addEventListener("click", lookUp);
  textarea.addEventListener("focus", () => ((look.shut = ""), lookUp()));
  textarea.addEventListener("blur", hide);
  const received = (event, transfer) => {
    const files = options.images ? imagesIn(transfer) : [];
    if (!files.length) return;
    event.preventDefault();
    attach(files);
  };
  textarea.addEventListener("paste", (event) => received(event, event.clipboardData));
  box.addEventListener("dragover", (event) => {
    if (!options.images || !event.dataTransfer.types.includes("Files")) return;
    event.preventDefault();
    box.classList.add("over");
  });
  box.addEventListener("dragleave", (event) => !box.contains(event.relatedTarget) && box.classList.remove("over"));
  box.addEventListener("drop", (event) => {
    box.classList.remove("over");
    received(event, event.dataTransfer);
  });

  paint();
  return {
    element,
    textarea,
    refresh: paint,
    focus: () => textarea.focus(),
    setMode: () => paint(),
    keep: () => ({ text: textarea.value, images: local.images, start: textarea.selectionStart, end: textarea.selectionEnd }),
    take: (held) => {
      if (!held?.text && !held?.images?.length) return;
      textarea.value = held.text;
      local.images = held.images || [];
      textarea.setSelectionRange(held.start, held.end);
      grow();
      paint();
    },
    fill: (text) => write(text, text.length),
  };
}

export async function filesOf(id, query) {
  const found = await attempt(() => api("GET", `/api/cards/${id}/files?q=${encodeURIComponent(query)}`));
  return found?.files || [];
}

function squadName(id) {
  return (state.squads || state.projects).find((each) => each.id === id)?.name || "";
}

function createDock() {
  const known = (id) => Boolean(cardOf(id));
  let place = "";
  let chosen = "";
  const face = () => facing(state.view, known);
  const target = () => {
    const now = face();
    if (now) return cardOf(now.id);
    return chosen ? cardOf(chosen) || null : null;
  };
  const sendTo = h("button.ctx", { type: "button", "aria-haspopup": "dialog", onclick: () => pickTarget() });

  function context() {
    const card = target();
    if (face() && card) {
      const chip = chipOf(card, face().review);
      return h("span.ctx.still", { "data-tip": card.title, "data-side": "top" }, chip.pull ? h("span.dock-mark.pull", {}, icon("pull")) : taskMark(card), h("span", {}, chip.label));
    }
    const label = card ? card.key || card.title : t("New task");
    sendTo.setAttribute("aria-label", t("Send to: {}", label));
    replace(sendTo, taskMark(card), h("span", {}, label), glyph("chevron", 12));
    return sendTo;
  }

  function pickTarget() {
    const card = target();
    const fresh = { label: t("New task"), icon: taskMark(null), on: !card, run: () => aim("") };
    const tasks = state.cards.map((each) => ({ label: each.title, side: each.key || "", icon: taskMark(each), on: each.id === card?.id, run: () => aim(each.id) }));
    toggleMenu({ anchor: sendTo, label: t("Send to"), search: true, placeholder: t("Send to…"), side: "top-end", groups: [{ items: [fresh] }, { label: t("Tasks"), items: tasks }] });
  }

  function aim(id) {
    chosen = id;
    composer.refresh();
    requestAnimationFrame(() => composer.focus());
  }

  function opener(card) {
    return [t("Open"), () => open({ name: "card", id: card.id })];
  }

  async function stop() {
    const card = target();
    if (!card || !(await attempt(() => api("POST", `/api/cards/${card.id}/stop`)))) return;
    if (!face()) told(t("Stopped {}", card.key || card.title), ...opener(card));
  }

  function patch(field, value) {
    const card = target();
    if (!card) return pickDefaults({ ...state.picked, [field]: value });
    card[field] = value;
    attempt(() => api("PATCH", `/api/cards/${card.id}`, { [field]: value }));
  }

  async function create({ text, title, description, images, model, effort }) {
    if (isCommand(text)) {
      if (!state.may.manage) return toast(t("Only admins can run commands"), true);
      openConsole();
      await attempt(() => api("POST", "/api/console", { text }));
      return;
    }
    const project = state.squad || "";
    const made = await attempt(() => api("POST", "/api/cards", { title, description, project, images, model, effort, start: true }));
    if (!made) return;
    const squad = squadName(project);
    told(squad ? t("Task created in {}", squad) : t("Task created"), t("Undo"), () => attempt(() => api("DELETE", `/api/cards/${made.id}`)));
  }

  async function send(draft) {
    const card = target();
    if (!card) return create(draft);
    const running = card.state === "running";
    const sent = await attempt(() => api("POST", `/api/cards/${card.id}/message`, { text: draft.text, images: draft.images, effort: draft.effort }));
    if (sent && !face()) told(sentNote(card, running), ...opener(card));
  }

  const composer = createComposer({
    task: target,
    review: () => Boolean(face()?.review),
    files: (query) => (target() ? filesOf(target().id, query) : []),
    model: () => (target() ? target().model : state.picked.model) || "",
    effort: () => (target() ? target().effort : state.picked.effort) || state.effort,
    onModel: (model) => patch("model", model),
    onEffort: (effort) => patch("effort", effort),
    onStop: stop,
    onSend: send,
    images: true,
    context,
  });
  const element = h("div.dock-wrap", {}, composer.element);

  function update() {
    const now = placeOf(state.view, known);
    if (now !== place) {
      place = now;
      chosen = "";
    }
    composer.refresh();
  }

  return { element, update, focus: composer.focus };
}

const docks = new WeakMap();
let latest = null;

export function mountDock(panel) {
  let dock = docks.get(panel);
  if (!dock) {
    dock = createDock();
    docks.set(panel, dock);
  }
  if (dock.element.parentNode !== panel) panel.append(dock.element);
  latest = dock;
  dock.update();
  return dock;
}

export function focusDock() {
  latest?.focus();
}
