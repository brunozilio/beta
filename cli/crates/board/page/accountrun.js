import { api, attempt, state, toast } from "./app.js";
import { asked, busy, connectBox, ended, since, stage } from "./connect.js";
import { pickByKey } from "./dialogs.js";
import { plug } from "./logos.js";
import { mcpRow } from "./mcp.js";
import { t } from "./words.js";

export function createRun({ server, changed, finished, closed }) {
  const root = server ? "/api/console" : "/api/mine";
  const card = () => (server ? state.console : state.mine);
  let run = null;
  let adding = null;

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
    close: closeBox,
  };

  const running = () => Boolean(run && !run.over);
  const stop = () => attempt(() => api("POST", `${root}/stop`));

  function answer(item, given) {
    attempt(() => api("POST", `${root}/dialog`, { asked: item.asked, ...given }));
  }

  function closeBox() {
    if (running()) {
      run.left = true;
      if (run.pending) answer(run.pending, { closed: true });
      else stop();
    }
    run?.box?.close();
    if (run) run.box = null;
    closed();
  }

  function openBox() {
    run.box = connectBox(run.title, run.mark ? run.mark() : plug(), act);
    document.body.append(run.box.element);
  }

  async function begin(text, how = {}) {
    if (running()) return;
    run?.box?.close();
    if (!server) state.mine = null;
    run = { text, before: asked(card(), text), seen: false, heard: false, opened: 0, over: false, paste: { text: "" }, box: null, ...how };
    if (how.title && !how.row) openBox();
    changed();
    follow();
    const sent = await attempt(() => api("POST", root, { text }));
    if (!server && sent) state.mine = sent;
    if (sent) return follow();
    run.over = true;
    run.box?.close();
    run.row?.follow([{ kind: "error", text: t("Try again") }], true);
    changed();
  }

  function follow() {
    if (!running()) return;
    const items = since(card(), run.text, run.before);
    if (items.length && busy(card())) run.seen = true;
    const over = items.length > 0 && (ended(items, card(), run.seen) || run.heard);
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
    const made = now.phase !== "done" || run.left ? "" : run.row ? run.row.name() : run.makes || "";
    if (run.row && made) adding = null;
    if (!run.box && !run.row && now.text) toast(now.text, now.phase === "failed");
    finished(made);
  }

  function addServer(left, address = "") {
    adding = mcpRow({
      address,
      start: (line) => begin(line, { row: adding }),
      stop,
      answer,
      remove: () => {
        adding = null;
        left();
      },
    });
    return adding.element;
  }

  function onKey(event) {
    if (!run?.box || event.target.closest?.(".set-adding")) return;
    if (run.pending?.dialog?.kind !== "signing" && pickByKey(event)) return;
    if (event.key !== "Escape") return;
    event.preventDefault();
    closeBox();
  }
  document.addEventListener("keydown", onKey);

  return {
    begin,
    running,
    follow,
    addServer,
    adding: () => adding?.element || null,
    heard: () => running() && (run.heard = true),
    destroy: () => {
      document.removeEventListener("keydown", onKey);
      if (running()) run.box?.close();
    },
  };
}
