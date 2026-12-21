import { h, icon, replace, split } from "./dom.js";
import { api, attempt, card, isSkill, state, toast } from "./app.js";
import { brand } from "./brand.js";
import { buttonOf, commandGroups, editedText, effortGroups, pictured, queueKey, replaced, sendable, titled, tokenAt } from "./draft.js";
import { attachMenu, filtered, toggleMenu } from "./menu.js";
import { EFFORTS, effortLabel, modelLabel, modelRows } from "./models.js";
import { MOST, chooseImages, dataOf, imagesIn, pictureOf, roomFor } from "./pictures.js";
import { createQueue, sendQueued, takeQueued } from "./queue.js";
import { t } from "./words.js";

const HISTORY = "board.history";
const TALL = 146;
const GLYPHS = {
  clip: '<path d="M16.2 9.2 9.7 15.7a3.9 3.9 0 0 1-5.5-5.5l7-7a2.6 2.6 0 0 1 3.7 3.7l-6.9 6.9a1.3 1.3 0 0 1-1.8-1.8l6-6"/>',
  hash: '<path d="M8 3.2 6.2 16.8M13.8 3.2 12 16.8M3.5 7.5h13.5M3 12.5h13.5"/>',
  at: '<circle cx="10" cy="10" r="3.2"/><path d="M13.2 7v4.2a2.3 2.3 0 0 0 4.3 1.1A7.5 7.5 0 1 0 14 16.6"/>',
  slash: '<path d="M12.8 3.2 7.2 16.8"/>',
  chevron: '<path d="m3.2 4.8 2.8 2.8 2.8-2.8"/>',
  pencil: '<path d="m3.5 16.5.8-3.6 9.3-9.3a1.7 1.7 0 0 1 2.4 0l.4.4a1.7 1.7 0 0 1 0 2.4l-9.3 9.3Z"/><path d="m12.2 5 2.8 2.8"/>',
};

function glyph(name, size = 20) {
  const box = name === "chevron" ? 12 : 20;
  return h("span.glyph", { html: `<svg width="${size}" height="${size}" viewBox="0 0 ${box} ${box}" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${GLYPHS[name]}</svg>` });
}

function stateMark(task) {
  if (task.state === "running") return h("span.working-mark", {}, h("i"), h("i"), h("i"));
  if (task.state === "waiting") return h("span.dot.blue");
  if (task.state === "failed") return h("span.dot.red");
  if (task.column === "review") return h("span.dot.green");
  return h("span.dot");
}

function aimed() {
  const task = state.view?.name === "card" ? card(state.view.id) : null;
  return task ? h("span.ctx.still", { "data-tip": task.title, "data-side": "top" }, stateMark(task), h("span", {}, task.key || task.title)) : null;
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

export function createComposer(options) {
  const local = { mode: options.mode?.() || "", effort: options.effort?.() || state.effort || "high", model: options.model?.() || "", images: [] };
  const look = { token: null, level: null, shut: "", files: [] };
  let past = null;
  let asking = 0;
  const signs = options.files ? ["#", "@", "/"] : ["@", "/"];
  const mention = options.files ? { sign: "#", glyph: "hash", tip: t("Mention a file") } : { sign: "@", glyph: "at", tip: t("Mention an agent") };
  const textarea = h("textarea.compose-text", { rows: 1, role: "combobox" });
  const thumbs = h("ul.compose-files", { "aria-label": t("Attached images") });
  const context = h("div.compose-context");
  const tool = (name, tip, keys, run, extra = {}) => h("button.icon-btn", { type: "button", "data-tip": tip, "data-keys": keys, "data-side": "top", "aria-label": tip, onclick: run, ...extra }, glyph(name));
  const tools = h(
    "span.compose-tools",
    {},
    options.images ? tool("clip", t("Attach images"), null, () => chooseImages(attach)) : null,
    tool(mention.glyph, mention.tip, mention.sign, () => start(mention.sign)),
    tool("slash", t("Run a command"), "/", () => start("/"), { "data-commands": "" }),
  );
  const modelButton = h("button.drop", { type: "button", "aria-haspopup": "dialog", onclick: () => openModels() });
  const effortButton = h("button.drop", { type: "button", "aria-haspopup": "dialog", onclick: () => openEfforts() });
  const sendButton = h("button.send", { type: "button", "data-side": "top", onclick: () => (buttonOf(draft()) === "stop" ? options.onStop?.() : send()) });
  const bar = h("div.compose-bar", {}, tools, h("span.compose-run", {}, modelButton, effortButton, sendButton));
  const queue = createQueue({ glyph, onNow: (entry) => sendNow(entry), onEdit: (entry) => edit(entry), onRemove: (entry) => takeBack(entry, false) });
  const box = h("div.composer", {}, queue.element, thumbs, h("div.compose-field", {}, textarea), bar);
  const menu = attachMenu({ field: textarea, anchor: box, label: t("Suggestions"), side: "top", fit: true, className: "compose-list", onEscape: back });
  const element = h("div.inner", {}, context, box);

  const running = () => Boolean(options.running?.());
  const task = () => (options.files && state.view?.name === "card" ? card(state.view.id) : null);
  const queued = () => task()?.queued || [];
  const draft = () => ({ text: textarea.value, images: local.images.length, titled: Boolean(options.titled), running: running() });

  function grow() {
    textarea.style.height = "auto";
    textarea.style.height = `${Math.min(textarea.scrollHeight, TALL)}px`;
    textarea.style.overflowY = textarea.scrollHeight > TALL ? "auto" : "hidden";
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
    options.onSend({ text, images, mode: local.mode, effort: local.effort, model: local.model, ...(options.titled ? titled(text) : {}) });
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
    return modelRows(state.models, state.model, local.model).map((row) => ({ kind, value: row.value, label: row.title, note: row.line, on: row.on, run: () => setModel(row.value) }));
  }

  function openModels() {
    toggleMenu({ anchor: modelButton, label: t("Model"), side: "top", groups: [{ items: modelItems("pickModel") }] });
  }

  function openEfforts() {
    toggleMenu({ anchor: effortButton, label: t("Effort"), side: "top", groups: [{ items: EFFORTS.map((each) => ({ label: each.label(), on: each.value === local.effort, run: () => setEffort(each.value) })) }] });
  }

  function groupsFor(token) {
    if (token.sign === "#") return [{ items: look.files.map((path) => ({ kind: "file", value: path, label: split(path).base, dim: split(path).dir ? `${split(path).dir}/` : "", icon: "file" })) }];
    if (token.sign === "@") {
      const agents = state.mentions.agents.map((each) => ({ kind: "agent", value: each.name, label: each.name, icon: "person" }));
      return filtered([{ items: agents }], token.query);
    }
    if (look.level === "model") return [{ label: t("Model"), items: modelItems("pickModel") }];
    if (look.level === "effort") return effortGroups(local.effort);
    const actions = [...(options.images ? [{ name: t("Attach images"), description: t("Or paste them"), icon: "plus", run: () => chooseImages(attach) }] : []), ...(options.actions?.() || [])];
    const entries = (state.menu?.entries || []).filter((entry) => !isSkill(entry.name));
    return filtered(commandGroups({ actions, entries, skills: skillsListed(), model: local.model || state.model, effort: local.effort }), token.query);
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
    return groups.map((group) => ({ ...group, items: group.items.map((item) => ({ ...item, code: item.kind === "file", run: () => choose(item) })) }));
  }

  async function lookUp() {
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

  function paintContext() {
    const specs = options.selects?.() || [];
    if (!specs.length) return replace(context, options.files ? aimed() : null);
    replace(
      context,
      specs.map((spec) => {
        const chosen = spec.choices.find((choice) => choice.value === spec.value);
        const anchor = h(
          "button.ctx",
          { type: "button", "aria-haspopup": "dialog", "aria-label": `${spec.label}: ${chosen?.label || spec.label}` },
          spec.icon ? icon(spec.icon) : null,
          h("span", {}, chosen?.label || spec.label),
          glyph("chevron", 12),
        );
        const groups = [{ items: spec.choices.map((choice) => ({ label: choice.label, note: choice.description || "", on: choice.value === spec.value, run: () => (choice.value !== spec.value && spec.choose(choice.value), paint(), textarea.focus()) })) }];
        if (spec.footer) groups.push({ items: [{ label: spec.footer.label, icon: "plus", run: spec.footer.run }] });
        anchor.addEventListener("click", () => toggleMenu({ anchor, label: spec.label, side: "top", groups }));
        return anchor;
      }),
    );
  }

  function paintThumbs() {
    replace(
      thumbs,
      local.images.map((url, index) =>
        h(
          "li.compose-thumb",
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
    const tip = kind === "stop" ? t("Stop") : running() && task() ? t("Queue") : t("Send");
    sendButton.classList.toggle("stop", kind === "stop");
    sendButton.disabled = kind === "off";
    sendButton.dataset.tip = tip;
    sendButton.dataset.keys = kind === "stop" ? "Esc" : "↵";
    sendButton.setAttribute("aria-label", tip);
    const want = kind === "stop" ? "stop" : "arrowUp";
    if (sendButton.dataset.glyph !== want) replace(sendButton, icon(want));
    sendButton.dataset.glyph = want;
  }

  function paint() {
    local.model = options.model?.() ?? local.model;
    local.effort = options.effort?.() || local.effort;
    const placeholder = running() ? t("Queue a message") : options.placeholder || t("Ask {}", brand.title);
    if (textarea.placeholder !== placeholder) {
      textarea.placeholder = placeholder;
      textarea.setAttribute("aria-label", placeholder);
    }
    box.classList.toggle("plan", local.mode === "plan");
    const model = modelLabel(local.model || state.model);
    replace(modelButton, h("span", {}, model), glyph("chevron", 12));
    modelButton.setAttribute("aria-label", t("Model: {}", model));
    replace(effortButton, h("span", {}, effortLabel(local.effort)), glyph("chevron", 12));
    effortButton.setAttribute("aria-label", t("Effort: {}", effortLabel(local.effort)));
    paintContext();
    paintThumbs();
    paintSend();
    queue.show(queued());
  }

  textarea.addEventListener("input", () => {
    grow();
    paint();
    lookUp();
  });
  textarea.addEventListener("keydown", (event) => {
    if (event.isComposing) return;
    if (menu.key(event)) return;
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
    setMode: (mode) => {
      local.mode = mode;
      paint();
    },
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
