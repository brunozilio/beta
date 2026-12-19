import { asked } from "./asks.js";
import { el } from "./dom.js";
import { fresh, Talk, take } from "./talk.js";
import { Timeline } from "./timeline.js";

const root = document.getElementById("app");
const post = (path, body = {}) => fetch(path, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });

async function begin() {
  const code = new URLSearchParams(location.hash.slice(1)).get("code");
  if (code) {
    history.replaceState(null, "", "/");
    await post("/api/enter", { key: code });
  }
  const me = await (await fetch("/api/me")).json();
  document.documentElement.lang = me.language;
  document.title = me.brand;
  if (me.name === null) entering(me);
  else if (me.board && location.pathname !== "/sessions") location.replace("/");
  else new App(me).show();
}

function entering({ words, brand, sso }) {
  const problem = el("p", { class: "reason", role: "alert" });
  const name = el("input", { id: "name", autocomplete: "username", autocapitalize: "none", spellcheck: "false", required: true });
  const password = el("input", { type: "password", id: "password", autocomplete: "current-password", required: true });
  const enter = el("button", { class: "main" }, words.enter);
  const form = el(
    "form",
    {
      class: "enter",
      onsubmit: async (event) => {
        event.preventDefault();
        problem.textContent = "";
        enter.disabled = true;
        const answer = await post("/api/enter", { name: name.value, password: password.value }).catch(() => null);
        enter.disabled = false;
        if (answer?.ok) begin();
        else problem.textContent = answer === null ? words.lost : answer.status === 429 ? words.busy : words.wrong;
      },
    },
    el("h1", {}, brand),
    el("label", { for: "name" }, words.name),
    name,
    el("label", { for: "password" }, words.password),
    password,
    problem,
    enter,
    sso ? el("a", { class: "button", href: "/api/sso" }, words.sso) : null,
  );
  root.replaceChildren(form);
  name.focus();
}

class App {
  constructor(me) {
    Object.assign(this, { me, words: me.words, may: me.may, sessions: [], ended: [], workspaces: [], open: null, view: fresh() });
    this.talk = new Talk((message) => this.heard(message));
  }

  show() {
    const { words } = this;
    this.list = el("ul", { class: "sessions" });
    this.status = el("p", { class: "banner", role: "status", hidden: true });
    this.stage = el("section", { class: "stage" });
    this.dialog = el("dialog", { "aria-label": words.new });
    root.replaceChildren(
      el(
        "div",
        { class: "shell" },
        el(
          "nav",
          { "aria-label": words.sessions },
          el("header", {}, el("strong", {}, this.me.brand), this.may.start ? el("button", { class: "main", onclick: () => this.starting() }, words.new) : null),
          this.list,
          el("footer", {}, el("span", {}, this.me.name), el("button", { onclick: () => this.leave() }, words.leave)),
        ),
        el("div", { class: "side" }, this.status, this.stage),
      ),
      this.dialog,
    );
    this.empty();
    this.talk.connect();
  }

  async leave() {
    this.talk.close();
    await post("/api/leave");
    begin();
  }

  empty() {
    this.stage.replaceChildren(el("p", { class: "nothing" }, this.sessions.length ? this.words.pick : this.words.none));
  }

  banner(text) {
    this.status.textContent = text;
    this.status.hidden = text === "";
  }

  heard(message) {
    switch (message.type) {
      case "sessions": {
        Object.assign(this, { sessions: message.sessions, ended: message.ended, workspaces: message.workspaces });
        this.listed();
        this.banner("");
        if (this.again) this.enter(this.again);
        else if (!this.open) this.empty();
        this.again = null;
        break;
      }
      case "event":
        if (message.session === this.open) {
          take(this.view, message.event);
          this.later();
        }
        break;
      case "started":
        this.enter(message.session);
        break;
      case "closed":
        if (message.session === this.open) {
          this.open = null;
          this.banner(this.words.closed);
          this.empty();
        }
        break;
      case "error":
        this.banner(message.text);
        break;
      case "lost":
        this.again = this.open;
        this.banner(this.words.lost);
        fetch("/api/me").then((answer) => answer.json()).then((me) => me.name === null && this.leave()).catch(() => undefined);
        break;
    }
  }

  listed() {
    const { words } = this;
    const row = (each, state, act) =>
      el(
        "li",
        {},
        el(
          "button",
          { class: `session ${state}`, "aria-current": each.id === this.open ? "true" : null, onclick: act, disabled: !act },
          el("span", { class: "title" }, each.title || each.workspace.split("/").pop()),
          el("small", {}, el("span", { class: "dot" }), `${words[state]} · ${each.workspace.split("/").pop()}`),
        ),
      );
    const live = [...this.sessions].sort((a, b) => b.touched - a.touched).map((each) => row(each, each.state, () => this.enter(each.id)));
    const revive = (each) => (this.may.start ? () => this.talk.send({ type: "start", workspace: each.workspace, resume: each.id }) : null);
    const past = this.ended.map((each) => row({ ...each, workspace: each.workspace || "" }, "ended", revive(each)));
    this.list.replaceChildren(...live, ...past);
  }

  enter(session) {
    this.open = session;
    this.view = fresh();
    this.talk.send({ type: "open", session, form: "events" });
    this.banner("");
    this.opened();
    this.listed();
  }

  opened() {
    const { words, may } = this;
    this.timeline = new Timeline(words);
    this.asks = el("div", { class: "asks" });
    this.shown = new Map();
    this.title = el("h1", {});
    this.facts = el("small", {});
    this.mode = el("select", { "aria-label": words.mode, disabled: !may.drive, onchange: () => this.talk.send({ type: "mode", mode: this.mode.value }) });
    this.running = el("pre", { class: "output", hidden: true });
    this.stop = el("button", { type: "button", hidden: true, onclick: () => this.talk.send({ type: "cancel" }) }, words.stop);
    const field = el("textarea", {
      rows: "2",
      "aria-label": words.message,
      placeholder: words.message,
      onkeydown: (event) => {
        if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
          event.preventDefault();
          form.requestSubmit();
        }
      },
    });
    const form = el(
      "form",
      {
        class: "composer",
        onsubmit: (event) => {
          event.preventDefault();
          const text = field.value.trim();
          if (text && this.talk.send({ type: "say", session: this.open, text })) field.value = "";
        },
      },
      field,
      el("div", { class: "row" }, this.mode, this.facts, this.stop, el("button", { class: "main" }, words.send)),
    );
    const end = () => confirm(words.sure) && this.talk.send({ type: "end", session: this.open });
    this.stage.replaceChildren(
      el("header", {}, this.title, may.end ? el("button", { onclick: end }, words.end) : null),
      this.timeline.node,
      this.running,
      this.asks,
      may.drive ? form : el("p", { class: "nothing" }, words.watching),
    );
    if (may.drive) field.focus();
  }

  later() {
    if (this.waiting) return;
    this.waiting = true;
    requestAnimationFrame(() => {
      this.waiting = false;
      if (this.open) this.draw();
    });
  }

  draw() {
    const { view, words, may } = this;
    const { settings } = view;
    const found = this.sessions.find((each) => each.id === this.open);
    this.title.textContent = found?.title || settings.title || this.me.brand;
    const queued = settings.queued?.length ? `${words.queued}: ${settings.queued.length}` : "";
    this.facts.textContent = [view.working ? words.working : "", settings.model, settings.context, queued].filter(Boolean).join(" · ");
    const modes = settings.modes ?? [];
    if (this.mode.options.length !== modes.length) this.mode.replaceChildren(...modes.map((mode) => el("option", { value: mode }, mode.replace(/_/g, " "))));
    if (settings.mode) this.mode.value = settings.mode;
    this.stop.hidden = !view.working;
    this.running.hidden = !view.running;
    this.running.textContent = view.running;
    this.timeline.draw(view.items);
    const reply = (id, given) => this.talk.send({ type: "reply", id, reply: given });
    for (const [id, node] of this.shown) {
      if (view.asks.some((each) => each.id === id)) continue;
      node.remove();
      this.shown.delete(id);
    }
    for (const ask of view.asks) {
      if (this.shown.has(ask.id)) continue;
      const node = asked(ask, { words, may, reply });
      this.shown.set(ask.id, node);
      this.asks.append(node);
    }
  }

  starting() {
    const { words } = this;
    const folder = el("input", { id: "folder", list: "folders", required: true, value: this.workspaces[0] ?? "" });
    const task = el("textarea", { id: "task", rows: "4", required: true });
    const start = (event) => {
      event.preventDefault();
      this.talk.send({ type: "start", workspace: folder.value.trim(), prompt: task.value.trim() });
      this.dialog.close();
    };
    this.dialog.replaceChildren(
      el(
        "form",
        { onsubmit: start },
        el("h2", {}, words.new),
        el("label", { for: "folder" }, words.folder),
        folder,
        el("datalist", { id: "folders" }, this.workspaces.map((each) => el("option", { value: each }))),
        el("label", { for: "task" }, words.task),
        task,
        el("div", { class: "row" }, el("button", { type: "button", onclick: () => this.dialog.close() }, words.cancel), el("button", { class: "main" }, words.start)),
      ),
    );
    this.dialog.showModal();
    task.focus();
  }
}

begin();
