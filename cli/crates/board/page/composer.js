import { queued as inLine } from "./lanes.js";
import { h, icon, replace, split, toast } from "./dom.js";
import { api, attempt, card as cardOf, isCommand, isSkill, mayOn, open, pickDefaults, render, state } from "./app.js";
import { createPlanBar, judge, planWaits } from "./planbar.js";
import { askedBy } from "./askmodel.js";
import { onEdited } from "./planedit.js";
import { pendingAsk } from "./asking.js";
import { brand } from "./brand.js";
import { openConsole } from "./consolepanel.js";
import { ACTIONS, actionsFor, facing, followed, marked, placeOf, placeholderOf, sentNote, stageOf, toneOf } from "./dock.js";
import { agentKept, loadAgent } from "./agentstore.js";
import { apartOf, partEntry, seenIn } from "./apart.js";
import { endPart } from "./apartview.js";
import { createChips } from "./chips.js";
import { buttonOf, commandGroups, createDrafts, editedText, matching, pictured, queueKey, replaced, sendable, tokenAt } from "./draft.js";
import { attachMenu, toggleMenu } from "./menu.js";
import { openPull } from "./mergeway.js";
import { lastPicked } from "./lastmodels.js";
import { chooseModels } from "./taskmodels.js";
import { startTask } from "./taskmenu.js";
import { createLimitNotice } from "./limits.js";
import { lastMode } from "./modes.js";
import { createPicker } from "./picker.js";
import { MOST, chooseImages, dataOf, imagesIn, pictureOf, roomFor } from "./pictures.js";
import { inQueue, sendShown, unsentTexts } from "./sending.js";
import { createQueue, sendQueued, takeQueued } from "./queue.js";
import { stageMark } from "./stages.js";
import { createStarts, noTasks } from "./starts.js";
import { createWorkerChip } from "./workers.js";
import { t } from "./words.js";

const HISTORY = "board.history";
const TALL = 132;
const GLYPHS = {
  clip: [20, '<path d="M16.2 9.2 9.7 15.7a3.9 3.9 0 0 1-5.5-5.5l7-7a2.6 2.6 0 0 1 3.7 3.7l-6.9 6.9a1.3 1.3 0 0 1-1.8-1.8l6-6"/>'],
  hash: [20, '<path d="M8 3.2 6.2 16.8M13.8 3.2 12 16.8M3.5 7.5h13.5M3 12.5h13.5"/>'],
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
  toast(text, { action: { label, run } });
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
  if (id === "plan") return startTask(card.id);
  return openPull(card.id);
}

function createComposer(options) {
  const task = () => options.task?.() || null;
  const beside = () => options.beside?.() || null;
  const slotNow = () => beside()?.key || task()?.id || "";
  const local = { effort: options.effort?.() || state.effort || "high", model: options.model?.() || "", images: [] };
  const look = { token: null, shut: "", files: [] };
  const drafts = createDrafts();
  let past = null;
  let asking = 0;
  const textarea = h("textarea.dock-text", { rows: 1, role: "combobox" });
  const mirror = h("div.dock-mirror", { "aria-hidden": "true" });
  const thumbs = h("ul.dock-files", { "aria-label": t("Attached images") });
  const context = h("div.dock-context");
  const tool = (name, tip, keys, run, extra = {}) => h("button.icon-btn", { type: "button", "data-tip": tip, "data-keys": keys, "data-side": "top", "aria-label": tip, onclick: run, ...extra }, glyph(name, 16));
  const tools = h("span.dock-tools", {}, options.images ? tool("clip", t("Attach images"), null, () => chooseImages(attach)) : null, tool("hash", t("Mention a file"), "#", () => start("#"), { "data-mention": "" }), tool("slash", t("Run a command"), "/", () => start("/"), { "data-commands": "" }));
  const picker = createPicker({ now: chosen, choose: setChoice, stands: () => (task() ? sendButton : null), leads: () => (task() && !["backlog", "planning"].includes(task().column) ? "execute" : "main") });
  const sendButton = h("button.send", { type: "button", "data-side": "top", onclick: () => (buttonOf(draft()) === "stop" ? options.onStop?.() : send()) });
  const bar = h("div.dock-bar", {}, tools, h("span.dock-run", {}, options.worker?.button || null, picker.button, sendButton));
  const queue = createQueue({ glyph, onNow: (entry) => sendNow(entry), onEdit: (entry) => edit(entry), onRemove: (entry) => takeBack(entry, false) });
  const box = h("div.dock.composer", {}, options.head || null, queue.element, thumbs, h("div.dock-field", {}, mirror, textarea), bar);
  const menu = attachMenu({ field: textarea, anchor: box, label: t("Suggestions"), side: "top", fit: true, className: "dock-list", onEscape: back });
  const element = h("div.dock-inner", {}, context, options.above || null, box);

  const running = () => (beside() || { running: task()?.state === "running" }).running;
  const queued = () => (beside() ? [] : task()?.queued || []);
  const sending = () => (beside() ? [] : inQueue(task()).map((entry) => ({ ...entry, sending: true })));
  const draft = () => ({ text: textarea.value, images: local.images.length, titled: !task(), running: running() || (!beside() && inLine(task())) });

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

  function begin(change) {
    const text = change(textarea.value);
    write(text, text.length);
  }

  function start(sign) {
    const from = textarea.selectionStart ?? textarea.value.length;
    const gap = from > 0 && !/\s/.test(textarea.value[from - 1]) ? " " : "";
    look.shut = "";
    write(`${textarea.value.slice(0, from)}${gap}${sign}${textarea.value.slice(textarea.selectionEnd ?? from)}`, from + gap.length + 1);
  }

  function bring(slot, change) {
    const next = drafts.give(slot, typed(), change);
    if (!next) return false;
    local.images = next.images.slice(0, MOST);
    if (next.text !== textarea.value) {
      const after = textarea.value.length - textarea.selectionEnd;
      textarea.value = next.text;
      if (document.activeElement === textarea) textarea.setSelectionRange(next.text.length - after, next.text.length - after);
      grow();
    }
    paint();
    return true;
  }

  const before = (kept) => (now) => ({ text: editedText(kept.text, now.text), images: [...kept.images, ...now.images] });

  async function send() {
    const kept = typed();
    const text = kept.text.trim();
    if (!sendable(draft())) return;
    if (!beside() && !local.model && !isCommand(text)) return picker.open("model");
    const images = kept.images.map(dataOf);
    if (text) remember(text);
    past = null;
    const slot = drafts.held();
    const back = () => bring(slot, before(kept)) && textarea.focus();
    const sent = options.onSend({ text, images, effort: local.effort, model: local.model }, { shown: kept.images, back });
    textarea.value = "";
    local.images = [];
    hide();
    grow();
    paint();
    if (!(await sent)) bring(slot, before(kept));
  }

  async function takeBack(entry, editing) {
    const id = task()?.id;
    const slot = drafts.held();
    const taken = id && (await takeQueued(id, entry.id));
    if (drafts.held() === slot) textarea.focus();
    if (!taken || !editing) return;
    if (!bring(slot, before({ text: taken.text, images: pictured(taken.images) }))) return;
    textarea.setSelectionRange(taken.text.length, taken.text.length);
    lookUp();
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
    const slot = drafts.held();
    const room = roomFor(local.images.length, files.length);
    if (room < files.length) toast(t("{} images at most", MOST), true);
    for (const file of files.slice(0, room)) {
      try {
        const url = await pictureOf(file);
        bring(slot, (now) => ({ ...now, images: [...now.images, url].slice(0, MOST) }));
      } catch {
        toast(t("Unable to read {}", file.name), true);
      }
    }
    if (drafts.held() === slot) textarea.focus();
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

  function chosen() {
    return { models: state.models, smalls: state.smalls, model: local.model, effort: local.effort, tiers: options.tiers?.() || {} };
  }

  function setChoice(given) {
    const fields = Object.fromEntries(Object.entries(given).filter(([field, value]) => value && value !== local[field]));
    if (!Object.keys(fields).length) return;
    Object.assign(local, fields);
    options.onChoose?.(fields);
    paint();
  }

  function actionRows() {
    const card = task();
    return actionsFor(card).map((id) => ({ id, label: ACTIONS[id].label(), word: ACTIONS[id].word, run: () => act(id, card, () => options.onStop?.()) }));
  }

  function groupsFor(token) {
    if (token.sign === "#") return [{ items: look.files.map((path) => ({ kind: "file", value: path, label: split(path).base, dim: split(path).dir ? `${split(path).dir}/` : "", icon: "file" })) }];
    if (token.sign === "@") return matching([{ items: state.mentions.agents.map((each) => ({ kind: "agent", value: each.name, label: each.name, icon: "person" })) }], token.query);
    const entries = (state.menu?.entries || []).filter((entry) => !isSkill(entry.name));
    return matching(commandGroups({ actions: actionRows(), entries, skills: skillsListed(), model: local.model, effort: local.effort }), token.query);
  }

  function hide() {
    look.token = null;
    menu.hide();
  }

  function back() {
    look.shut = look.token ? `${look.token.sign}:${look.token.start}` : "";
    hide();
  }

  function runnable(groups) {
    return groups.map((group) => ({ ...group, items: group.items.map((item) => ({ ...item, icon: item.mark ? MARKS[item.mark]() : item.icon, code: item.code || item.kind === "file", run: () => choose(item) })) }));
  }

  async function lookUp() {
    const signs = beside() ? ["#"] : ["#", "@", "/"];
    const token = tokenAt(textarea.value, textarea.selectionStart, signs);
    const key = token ? `${token.sign}:${token.start}` : "";
    if (!token) look.shut = "";
    if (!token || key === look.shut || document.activeElement !== textarea) return hide();
    const ticket = ++asking;
    if (token.sign === "#") look.files = await options.files(token.query);
    if (ticket !== asking) return;
    const same = menu.open() && look.token && look.token.sign === token.sign && look.token.query === token.query;
    look.token = token;
    const groups = groupsFor(token);
    const rows = groups.flatMap((group) => group.items);
    if (!rows.length) return hide();
    const at = same ? menu.at() : 0;
    menu.show(runnable(groups), at);
  }

  function put(word) {
    const next = replaced(textarea.value, look.token, textarea.selectionStart, word);
    write(next.text, next.caret);
  }

  function choose(item) {
    if (item.kind === "file") return put(`#${item.value} `);
    if (item.kind === "agent") return put(`@${item.value} `);
    if (item.kind === "skill") return put(`/${item.value} `);
    const rest = replaced(textarea.value, look.token, textarea.selectionStart, "");
    if (item.kind === "command" && !rest.text.trim()) {
      textarea.value = `/${item.value}`;
      return send();
    }
    if (item.kind === "command") return put(`/${item.value} `);
    write(rest.text, rest.caret);
    if (item.kind === "action") item.run();
    if (item.kind === "model" || item.kind === "effort") picker.open(item.kind);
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
    const tip = kind === "stop" ? t("Stop") : running() && !beside() ? t("Queue") : t("Send");
    sendButton.classList.toggle("stop", kind === "stop");
    sendButton.disabled = kind === "off";
    sendButton.dataset.tip = tip;
    sendButton.dataset.keys = kind === "stop" ? "Esc" : "↵";
    sendButton.setAttribute("aria-label", tip);
    const want = kind === "stop" ? "stop" : "arrowUp";
    if (sendButton.dataset.glyph !== want) replace(sendButton, kind === "stop" ? glyph("stop", 12) : icon(want));
    sendButton.dataset.glyph = want;
  }

  const typed = () => ({ text: textarea.value, images: local.images });

  function lay(draft) {
    if (!draft) return;
    past = null;
    hide();
    textarea.value = draft.text;
    local.images = draft.images.slice(0, MOST);
    grow();
  }

  function carry() {
    lay(drafts.carry(slotNow(), typed()));
    paint();
  }

  function paint() {
    lay(drafts.turn(slotNow(), typed()));
    local.model = options.model?.() ?? local.model;
    local.effort = options.effort?.() || local.effort;
    const card = task();
    const agent = beside();
    const placeholder = agent ? (agent.gone ? t("{} has ended", agent.name) : t("Message {}", agent.name)) : placeholderOf({ card, review: Boolean(options.review?.()), running: running(), plan: planWaits(card), draws: Boolean(card && pendingAsk(card)?.drawing), reply: Boolean(options.reply?.()) }, brand.title);
    if (textarea.placeholder !== placeholder) {
      textarea.placeholder = placeholder;
      textarea.setAttribute("aria-label", placeholder);
    }
    textarea.disabled = Boolean(agent?.gone);
    for (const button of tools.children) button.hidden = Boolean(agent) && !("mention" in button.dataset);
    picker.button.hidden = Boolean(task());
    picker.paint();
    options.worker?.paint();
    replace(context, options.context?.() || null);
    paintThumbs();
    paintSend();
    queue.show([...queued(), ...sending()]);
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
      if (options.onEscape?.()) return;
      if (buttonOf(draft()) === "stop") return options.onStop?.(true);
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
    const files = options.images && !beside() ? imagesIn(transfer) : [];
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

  let width = 0;
  new ResizeObserver(() => {
    if (textarea.clientWidth === width) return;
    width = textarea.clientWidth;
    grow();
  }).observe(textarea);

  paint();
  const texts = () => drafts.texts(typed());

  function fill(kept) {
    lay(drafts.fill(kept, typed()));
    paint();
  }

  return { element, refresh: paint, carry, focus: () => textarea.focus(), begin, texts, fill, pick: (left) => picker.open("model", left) };
}

async function filesOf(path, query) {
  const found = await attempt(() => api("GET", `${path}?q=${encodeURIComponent(query)}`));
  return found?.files || [];
}

function squadName(id) {
  return (state.squads || state.projects).find((each) => each.id === id)?.name || "";
}

function createDock() {
  const known = (id) => Boolean(cardOf(id));
  let place = "";
  let chosen = null;
  let wanted = null;
  const picked = () => lastPicked(state.picked, state);
  const face = () => facing(state.view, known);
  const target = () => {
    const now = face();
    if (now) return cardOf(now.id);
    return cardOf(chosen ?? followed(state.view, known)) || null;
  };
  const blank = () => state.view.name === "board" && state.may.drive && noTasks(state);
  const sendTo = h("button.ctx", { type: "button", "aria-haspopup": "dialog", onclick: () => pickTarget() });

  function context() {
    const card = target();
    if (face() || (!card && blank())) return null;
    const label = card ? card.key || card.title : t("New task");
    sendTo.setAttribute("aria-label", t("Send to: {}", label));
    replace(sendTo, taskMark(card), h("span", {}, label), glyph("chevron", 12));
    return sendTo;
  }

  function pickTarget() {
    const card = target();
    const fresh = { label: t("New task"), icon: taskMark(null), on: !card, run: () => aim("") };
    const tasks = state.cards.filter((each) => mayOn(each).drive).map((each) => ({ label: each.title, side: each.key || "", icon: taskMark(each), on: each.id === card?.id, run: () => aim(each.id) }));
    toggleMenu({ anchor: sendTo, label: t("Send to"), search: true, placeholder: t("Send to…"), side: "top-end", width: 340, groups: [{ items: [fresh] }, { label: t("Tasks"), items: tasks }] });
  }

  function aim(id) {
    chosen = id;
    composer.carry();
    requestAnimationFrame(() => composer.focus());
  }

  function opener(card) {
    return [t("Open"), () => open({ name: "card", id: card.id })];
  }

  async function stop(keyed = false) {
    if (agentNow()) return attempt(() => endPart(face().id, partNow()));
    const card = target();
    if (!card) return;
    if (keyed) return escStop(card.id);
    if (face()) return stopTask(card.id);
    if (await attempt(() => api("POST", `/api/cards/${card.id}/stop`))) told(t("Stopped {}", card.key || card.title), ...opener(card));
  }

  function patch(fields) {
    const card = target();
    if (!card) return pickDefaults({ ...state.picked, ...fields });
    const sent = chooseModels(card.id, fields);
    const asked = wanted;
    if (asked?.id !== card.id) return;
    asked.close();
    sent.then((made) => made && asked.then());
  }

  function ask(id, then) {
    if (!face()) chosen = id;
    update();
    const close = composer.pick(() => (wanted = null));
    wanted = { id, then, close };
  }

  async function create({ text, images, model, effort }) {
    if (isCommand(text)) {
      if (!state.may.manage) return toast(t("Only admins can run commands"), true);
      openConsole();
      return attempt(async () => (await api("POST", "/api/console", { text }), true));
    }
    const project = state.squad || "";
    const made = await attempt(() => api("POST", "/api/cards", { description: text, project, images, model, effort, tiers: picked().tiers, buildMode: lastMode(), worker: worker.worker(), start: true }));
    if (!made) return false;
    const squad = squadName(project);
    told(squad ? t("Task created in {}", squad) : t("Task created"), t("Undo"), () => attempt(() => api("DELETE", `/api/cards/${made.id}`, { stop: true })));
    return true;
  }

  function agentNow() {
    const part = partNow();
    if (part?.kind !== "agent") return null;
    const { id } = face();
    const entry = partEntry(cardOf(id), part);
    const kept = agentKept(id, part.id);
    return entry && { key: `${id}/${part.id}`, name: entry.name, running: entry.running, gone: Boolean(kept?.record.gone) };
  }

  async function sayTo(text) {
    const [{ id }, part] = [face(), partNow()];
    const sent = text && (await attempt(() => api("POST", `/api/cards/${id}/agent`, { agent: part.id, text })));
    if (sent) await loadAgent(id, part.id).then(render);
    return Boolean(sent);
  }

  function post(id, { text, images, effort }, name) {
    const card = cardOf(id);
    const alone = text && !images?.length;
    if (planWaits(card) && alone && !isCommand(text)) return judge(id, "keep", text);
    const asking = pendingAsk(card);
    if (asking?.ask === "permission" && alone) return attempt(() => api("POST", `/api/cards/${id}/answer`, { asked: asking.asked, choice: "instead", text }));
    return attempt(() => api("POST", `/api/cards/${id}/message`, { id: name, text, images, effort }));
  }

  async function send(draft, { shown, back }) {
    if (agentNow()) return sayTo(draft.text);
    const card = target();
    if (!card) return create(draft);
    const work = (name) => post(card.id, draft, name);
    if (face() && !face().review) {
      sendShown(card.id, { text: draft.text, images: shown, work, back });
      return true;
    }
    const running = card.state === "running" && !planWaits(card);
    const sent = await work();
    if (sent && !face()) told(sentNote(card, running), ...opener(card));
    return Boolean(sent);
  }

  const seen = seenIn(localStorage);
  const chips = createChips({ onOpen: turnTo, onEnd: (each) => attempt(() => endPart(face().id, each.part)) });
  let lingers = 0;

  const partNow = () => (face() && !face().review ? state.view.part : null);

  function turnTo(each) {
    const same = partNow()?.kind === each.part.kind && partNow().id === each.part.id;
    if (each.failed) seen.add(each.key);
    open({ name: "card", id: face().id, look: "activity", part: same ? undefined : each.part });
  }

  function paintChips() {
    const card = face() && cardOf(face().id);
    const part = partNow();
    const key = partEntry(card, part)?.key || "";
    const entries = mayOn(card).drive ? apartOf(card, { seen: (each) => each !== key && seen.has(each) }) : [];
    chips.update(entries, key);
    clearTimeout(lingers);
    if (entries.some((each) => !each.running && !each.failed)) lingers = setTimeout(paintChips, 1000);
  }

  function escape() {
    if (!partNow()) return false;
    open({ name: "card", id: face().id, look: "activity" });
    return true;
  }

  const worker = createWorkerChip({ task: target, drives: () => (target() ? mayOn(target()).drive : state.may.drive) });
  const plan = createPlanBar(() => composer.focus());
  const limit = createLimitNotice();
  const above = h("div.dock-above", {}, limit.element, chips.element);
  const composer = createComposer({
    head: plan.element,
    worker,
    above,
    onEscape: escape,
    beside: () => agentNow(),
    task: target,
    review: () => Boolean(face()?.review),
    reply: () => state.view.name === "inbox",
    files: (query) => (target() ? filesOf(`/api/cards/${target().id}/files`, query) : state.may.drive ? filesOf("/api/squad/files", query) : []),
    model: () => (target() || picked()).model || "",
    effort: () => (target() || picked()).effort || state.effort,
    tiers: () => (target() || picked()).tiers || {},
    onChoose: patch,
    onStop: stop,
    onSend: send,
    images: true,
    context,
  });
  const starts = createStarts(composer, { go: open, facts: () => state });
  const again = h("button.btn.dock-again", { type: "button", hidden: true, onclick: () => adjust() }, t("Ask for an adjustment"));
  const element = h("div.dock-wrap", {}, starts.question, starts.steps, composer.element, again, starts.row);
  let adjusting = "";
  let screen = "";
  new ResizeObserver(() => element.closest(".panel")?.style.setProperty("--plan-bar", `${plan.element.offsetHeight}px`)).observe(plan.element);
  new ResizeObserver(() => element.closest(".panel")?.style.setProperty("--chips", `${above.offsetHeight}px`)).observe(above);

  function adjust() {
    adjusting = face()?.id || "";
    update();
    composer.focus();
  }

  function rests() {
    const card = face() && cardOf(face().id);
    const calm = card?.column === "done" && !["running", "waiting"].includes(card.state);
    const rest = Boolean(calm && adjusting !== card.id && !composer.texts().length && !partNow());
    again.hidden = !rest;
    composer.element.hidden = rest;
  }

  function settle() {
    rests();
    const now = blank();
    const moves = screen === state.view.name && element.classList.contains("blank") !== now && !window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const from = moves ? composer.element.getBoundingClientRect().bottom : 0;
    screen = state.view.name;
    element.classList.toggle("blank", now);
    starts.show(now);
    if (moves) element.animate([{ translate: `0 ${from - composer.element.getBoundingClientRect().bottom}px` }, { translate: "0 0" }], { duration: 250, easing: "cubic-bezier(0.23, 1, 0.32, 1)" });
  }

  function update() {
    const now = placeOf(state.view, known);
    if (now !== place) {
      place = now;
      chosen = null;
    }
    composer.refresh();
    const card = target();
    plan.show(face() || (card && card.id === followed(state.view, known)) ? card : null);
    limit.show(card ? card.project : state.view.name === "projects" ? "" : state.squad);
    paintChips();
    settle();
  }

  function focus(fresh) {
    if (!again.hidden) return adjust();
    if (fresh && !face()) {
      chosen = "";
      composer.refresh();
    }
    composer.focus();
  }

  function typed() {
    const texts = [...composer.texts(), ...unsentTexts()];
    return texts.length ? { texts, place, chosen } : null;
  }

  function fill(kept) {
    ({ place, chosen } = kept);
    composer.fill(kept.texts);
  }

  return { element, update, focus, typed, fill, ask };
}

const docks = new WeakMap();
let latest = null;
let back = null;
onEdited(() => latest?.update());
askedBy((id, then) => latest?.ask(id, then));

export function mountDock(panel, foot = panel) {
  let dock = docks.get(panel);
  if (!dock) {
    dock = createDock();
    docks.set(panel, dock);
    if (back) dock.fill(back);
    back = null;
  }
  if (dock.element.parentNode !== foot) foot.append(dock.element);
  latest = dock;
  dock.update();
  return dock;
}

export function hideDock(panel) {
  docks.get(panel)?.element.remove();
}

export const dockTyped = () => latest?.typed() ?? back;

export function bringDock(kept) {
  if (latest) latest.fill(kept);
  else back = kept;
}

export function focusDock(fresh = false) {
  latest?.focus(fresh);
}
