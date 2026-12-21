import { h, replace } from "./dom.js";
import { api, attempt, state, toast } from "./app.js";
import { asked, busy, connectBox, ended, repainted, since, stage, walkedAway } from "./connect.js";
import { connectorsSection } from "./catalogue.js";
import { pickByKey } from "./dialogs.js";
import { hubLine } from "./hubline.js";
import { plug } from "./logos.js";
import { mcpRow } from "./mcp.js";
import { providersSection } from "./providers.js";
import { rolesSection } from "./roles.js";
import { t } from "./words.js";

const SURE = 4000;

function placeOf(server) {
  const root = server ? "/api/console" : "/api/mine";
  return { card: () => (server ? state.console : state.mine), send: root, answer: `${root}/dialog`, stop: `${root}/stop` };
}

export function mountAccounts(body, { server = false, part = "all" } = {}) {
  const mine = !server;
  const place = placeOf(server);
  const shows = (section) => part === "all" || part === section;
  const list = h("div.set-sections", {}, h("div.set-empty", {}, t("Loading…")));
  const github = mine || !state.allowed.own ? hubLine(() => paint()) : null;
  const fresh = [];
  let found = null;
  let asking = 0;
  let sure = "";
  let sureTimer = 0;
  let heard = state.mineAt;
  let granted = state.allowed;
  let run = null;
  let adding = null;
  replace(body, list);

  const act = {
    get steps() {
      return run?.steps;
    },
    get kept() {
      return run.paste;
    },
    next: (step) => {
      run.opened = step;
      follow();
    },
    answer: (given) => run?.pending && answer(run.pending, given),
    close: () => closeBox(),
  };

  function answer(item, given) {
    attempt(() => api("POST", place.answer, { asked: item.asked, ...given }));
  }

  function closeBox() {
    if (run && !run.over) {
      if (run.pending) answer(run.pending, { closed: true });
      else attempt(() => api("POST", place.stop));
    }
    run?.box?.close();
    if (run) run.box = null;
  }

  function openBox() {
    run.box = connectBox(run.title, run.mark ? run.mark() : plug(), act);
    document.body.append(run.box.element);
  }

  async function begin(text, how) {
    if (run && !run.over) return;
    run?.box?.close();
    run = { text, before: asked(place.card(), text), seen: false, heard: false, opened: 0, over: false, paste: { text: "" }, box: null, ...how };
    if (how.title && !how.row) openBox();
    paint();
    follow();
    const sent = await attempt(() => api("POST", place.send, { text }));
    if (mine && sent) state.mine = sent;
    if (sent) return follow();
    run.over = true;
    run.box?.close();
    run.row?.follow([{ kind: "error", text: t("Try again") }], true);
    paint();
    load();
  }

  function follow() {
    if (!run || run.over) return;
    const card = place.card();
    const items = since(card, run.text, run.before);
    if (items.length && busy(card)) run.seen = true;
    const over = items.length > 0 && (ended(items, card, run.seen) || run.heard);
    const now = stage(items, { opened: run.opened, over, command: run.text.split(" ")[0] });
    run.pending = now.item || null;
    if (now.phase === "signing") run.steps = now.steps;
    if (run.row) {
      const phase = run.row.follow(items, over);
      if (phase === "done" || phase === "failed") finish(now);
      return;
    }
    if (!run.box && (now.phase === "dialog" || now.phase === "signing")) {
      run.title = run.title || t("Connect");
      openBox();
    }
    run.box?.paint(now);
    if (over) finish(now);
  }

  function finish(now) {
    run.over = true;
    if (now.phase === "failed" && now.item) answer(now.item, { closed: true });
    if (run.row && now.phase === "done") {
      fresh.unshift(run.row.name());
      adding = null;
    }
    const said = now.phase === "failed" || !run.quiet;
    if (!run.box && !run.row && now.text && said) toast(now.text, now.phase === "failed");
    load();
  }

  function confirmed(id, work) {
    clearTimeout(sureTimer);
    if (sure !== id) {
      sure = id;
      sureTimer = setTimeout(() => {
        sure = "";
        paint();
      }, SURE);
      return paint();
    }
    sure = "";
    work();
  }

  const rows = {
    mine,
    server,
    get allowed() {
      return state.allowed;
    },
    fresh,
    get adding() {
      return adding;
    },
    get described() {
      return state.described;
    },
    get running() {
      return Boolean(run && !run.over);
    },
    begin,
    choose: (role, field, value, line) => {
      if (rows.running) return;
      role[field] = value;
      begin(line, { quiet: true });
    },
    action: (label, work, ghost = false) => h(`button.btn${ghost ? ".ghost" : ""}`, { type: "button", disabled: Boolean(run && !run.over), onclick: work }, label),
    disconnect: (id, text) =>
      h(
        `button.btn.ghost${sure === id ? ".sure" : ""}`,
        {
          type: "button",
          disabled: Boolean(run && !run.over),
          "data-keep": id,
          onclick: () => confirmed(id, () => begin(text, {})),
          onblur: () => {
            if (sure !== id || !walkedAway()) return;
            sure = "";
            setTimeout(paint);
          },
        },
        sure === id ? t("Confirm") : t("Disconnect"),
      ),
    badge: (from) => (mine && from === "server" ? h("span.set-badge", {}, t("From the server")) : null),
    startAdding,
  };

  function startAdding() {
    adding = mcpRow({
      start: (line) => begin(line, { row: adding }),
      stop: () => attempt(() => api("POST", place.stop)),
      answer,
      remove: () => {
        adding = null;
        paint();
        requestAnimationFrame(() => list.querySelector(".set-add")?.focus());
      },
    });
    paint();
  }

  function paint() {
    if (!found) return;
    const focused = list.contains(document.activeElement) ? document.activeElement : null;
    const kept = focused?.dataset.keep;
    const locked = mine && !state.allowed.sandboxed && !state.may.manage;
    repainted(() =>
      replace(
        list,
        locked && part !== "models" ? h("p.set-problem", {}, t("Connecting your own accounts needs the sandbox on this server. Ask an administrator.")) : null,
        shows("providers") ? providersSection(found, rows) : null,
        shows("models") ? rolesSection(found, rows) : null,
        shows("connectors") ? connectorsSection(found, rows, github) : null,
      ),
    );
    const again = focused?.isConnected ? focused : kept ? list.querySelector(`[data-keep="${CSS.escape(kept)}"]`) : null;
    again?.focus({ preventScroll: true });
  }

  async function load() {
    const ticket = ++asking;
    const answered = await attempt(() => api("GET", `/api/accounts${server ? "?of=server&fresh=1" : ""}`));
    if (!answered || ticket !== asking) return;
    found = answered;
    paint();
  }

  function onKey(event) {
    if (!run?.box || event.target.closest?.(".set-adding")) return;
    if (run.pending?.dialog?.kind !== "signing" && pickByKey(event)) return;
    if (event.key !== "Escape") return;
    event.preventDefault();
    closeBox();
  }
  document.addEventListener("keydown", onKey);

  load();
  return {
    update: () => {
      if (granted !== state.allowed) {
        granted = state.allowed;
        paint();
      }
      if (heard !== state.mineAt) {
        heard = state.mineAt;
        if (run && !run.over) run.heard = true;
        else load();
      }
      follow();
    },
    destroy: () => {
      document.removeEventListener("keydown", onKey);
      clearTimeout(sureTimer);
      github?.stop();
      if (run && !run.over) run.box?.close();
    },
  };
}
