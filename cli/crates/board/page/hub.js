import { h, icon, replace } from "./dom.js";
import { api, attempt } from "./app.js";
import { t } from "./words.js";

const EVERY = 3000;

export function githubRow(element) {
  let timer = null;

  function signing(pending) {
    if (pending.problem) return h("p.sign-problem", { role: "alert" }, pending.problem);
    return h(
      "div.sign-row",
      {},
      h("a.btn.primary.sign-link", { href: pending.url, target: "_blank", rel: "noreferrer" }, t("Open the sign-in page"), icon("external")),
      h("p.sign-code", {}, t("Code"), h("code", {}, pending.code)),
    );
  }

  function paint(now) {
    clearTimeout(timer);
    const waiting = now.pending && !now.pending.problem;
    const own = now.connected && now.from === "own";
    const button = waiting
      ? h("button.btn.ghost", { onclick: () => ask("POST", "/api/github/cancel") }, t("Cancel"))
      : own
        ? h("button.btn.ghost", { onclick: () => ask("DELETE", "/api/github") }, t("Disconnect"))
        : now.own
          ? h("button.btn", { onclick: connect }, now.connected ? t("Use mine") : t("Connect"))
          : null;
    replace(
      element,
      h("div.use-head", {}, icon("github", "icon-l"), h("h2", {}, "GitHub"), now.connected ? h("span.use-note", {}, now.login) : null, now.connected && !own && now.own ? h("span.status-pill", {}, t("From the server")) : null, h("span.grow"), button),
      now.pending ? signing(now.pending) : null,
    );
    if (waiting) timer = setTimeout(() => element.isConnected && load(), EVERY);
  }

  async function ask(method, path) {
    const now = await attempt(() => api(method, path));
    if (now) paint(now);
    else load();
  }

  function connect(event) {
    event.currentTarget.disabled = true;
    ask("POST", "/api/github");
  }

  async function load() {
    const now = await attempt(() => api("GET", "/api/github"));
    if (now) paint(now);
  }

  load();
  return load;
}

export function repositories({ chosen, toggle }) {
  const element = h("div.browse-pane");
  const listing = h("div.browse-list", { role: "listbox", "aria-label": t("Repositories") });
  const places = {};
  let all = [];
  let hot = 0;
  let cloning = "";
  const field = h("input", {
    placeholder: t("Filter, or type owner/name"),
    "aria-label": t("Filter repositories"),
    spellcheck: false,
    oninput: () => ((hot = 0), paint()),
    onkeydown: (event) => {
      const found = matching();
      if (event.key === "ArrowDown" || event.key === "ArrowUp") hot = (hot + (event.key === "ArrowDown" ? 1 : -1) + found.length) % Math.max(1, found.length);
      else if (event.key === "Enter") found[hot] && choose(found[hot]);
      else return;
      event.preventDefault();
      paint();
      listing.querySelector(".hot")?.scrollIntoView({ block: "nearest" });
    },
  });
  const signIn = h("div.use-card.browse-sign");

  function matching() {
    const query = field.value.trim().toLowerCase();
    const found = all.filter((each) => each.name.toLowerCase().includes(query));
    const typed = /^[\w.-]+\/[\w.-]+$/.test(field.value.trim()) && !found.some((each) => each.name.toLowerCase() === query);
    return typed ? [...found, { name: field.value.trim() }] : found;
  }

  const isOn = (name) => places[name] !== undefined && chosen().includes(places[name]);

  async function choose(each) {
    if (cloning) return;
    if (places[each.name]) return toggle(places[each.name]), paint();
    cloning = each.name;
    paint();
    const made = await attempt(() => api("POST", "/api/github/clone", { repo: each.name }));
    cloning = "";
    if (made) {
      places[each.name] = made.path;
      if (!chosen().includes(made.path)) toggle(made.path);
    }
    paint();
  }

  function paint() {
    const found = matching();
    replace(
      listing,
      found.length
        ? found.map((each, index) =>
            h(
              `div.combo-row${index === hot ? ".hot" : ""}`,
              { role: "option", "aria-selected": String(isOn(each.name)), onclick: () => choose(each) },
              h("span.proj-kind.git", {}, icon("github")),
              h("span.combo-name", {}, each.name),
              each.private ? h("span.soft", {}, t("Private")) : null,
              cloning === each.name ? h("span.tick", { title: t("Cloning…") }, h("span.working-mark", {}, h("i"), h("i"), h("i"))) : isOn(each.name) ? icon("check", "tick") : null,
            ),
          )
        : h("div.combo-empty", {}, t("No matches")),
    );
  }

  async function open() {
    replace(element, h("div.set-empty.browse-none", {}, t("Loading…")));
    const now = await attempt(() => api("GET", "/api/github"));
    if (!now) return;
    if (!now.connected) {
      replace(element, signIn);
      githubRow(signIn);
      const wait = setInterval(async () => {
        if (!signIn.isConnected) return clearInterval(wait);
        const later = await api("GET", "/api/github").catch(() => null);
        if (later?.connected) clearInterval(wait), open();
      }, EVERY);
      return;
    }
    const found = await attempt(() => api("GET", "/api/github/repos"));
    all = found?.repos || [];
    replace(element, field, listing);
    paint();
    field.focus();
  }

  return { element, open };
}
