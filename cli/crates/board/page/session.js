import { h, icon, replace, ago } from "./dom.js";
import { markdown } from "./md.js";
import { api, attempt, card as cardOf, open, newTask, projectName, projectOf, repoName, state, toast } from "./app.js";
import { createComposer, filesOf } from "./composer.js";
import { timeline, planTitle } from "./timeline.js";
import { diffView } from "./diff.js";
import { answersOf, pendingAsk, permissionCard, permissionMenu, questionCard } from "./asking.js";
import { closeDialog, dialogCard, pendingDialog, pickByKey } from "./dialogs.js";
import { commentable, commentList } from "./comments.js";
import { sash } from "./sash.js";
import { brand, LOGO } from "./brand.js";
import { many, t } from "./words.js";

const hasRepos = (card) => (card.trees ? card.trees.length > 0 : Boolean(card.repo));

const still = window.matchMedia("(prefers-reduced-motion: reduce)");

function rise(element) {
  if (still.matches) return;
  element.animate([{ opacity: 0, transform: "translateY(8px)" }, { opacity: 1, transform: "none" }], { duration: 200, easing: "cubic-bezier(0.2, 0, 0, 1)" });
}

const SEND_CHOICES = [{ id: "send", label: () => t("Send and keep planning") }];

const PLAN_CHOICES = [
  { id: "accept", label: () => t("Yes, start working") },
  { id: "keep", label: () => t("No, keep planning") },
];

export function mountSession(root, id) {
  const view = state.docs[id] || (state.docs[id] = { doc: "", expanded: new Set(), folded: new Set(), diff: null, diffAt: 0, hot: 0, feedback: "", docOpen: window.innerWidth > 760 });
  const docTabs = h("div.tabs");
  const docTools = h("div.tools");
  const docBody = h("div.doc");
  const docPane = h("section.pane.doc-pane", {}, h("div.tabbar", {}, docTabs, docTools), docBody);
  const head = h("div.agent-head");
  const title = h("div.agent-title");
  const scroller = h("div.timeline");
  const inner = h("div.timeline-inner");
  scroller.append(inner);
  const agentPane = h("section.pane.agent-pane", {}, head, title, scroller);
  const dock = h("div.ask-dock");
  const composerWrap = h("div.composer-wrap");
  agentPane.append(dock, composerWrap);
  const agentSash = sash({
    name: "agent-w",
    label: t("Resize the agent panel"),
    invert: true,
    measure: () => agentPane.getBoundingClientRect().width,
    bounds: () => ({ min: 340, max: Math.max(340, root.getBoundingClientRect().width - 280) }),
  });
  root.append(docPane, agentSash, agentPane);

  const current = () => cardOf(id);
  let stick = true;
  scroller.addEventListener("scroll", () => {
    stick = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 80;
  });

  const composer = createComposer({
    placeholder: t("Ask {}", brand.title),
    mode: () => current()?.mode,
    effort: () => current()?.effort,
    model: () => current()?.model,
    running: () => current()?.state === "running",
    files: (query) => filesOf(id, query),
    onEffort: (effort) => ((current().effort = effort), attempt(() => api("PATCH", `/api/cards/${id}`, { effort }))),
    onModel: (model) => ((current().model = model), attempt(() => api("PATCH", `/api/cards/${id}`, { model }))),
    onStop: () => attempt(() => api("POST", `/api/cards/${id}/stop`)),
    images: true,
    onSend: ({ text, images, effort }) => {
      stick = true;
      attempt(() => api("POST", `/api/cards/${id}/message`, { text, images, effort }));
    },
    actions: () => actions(),
  });
  composerWrap.append(composer.element);

  function actions() {
    const card = current();
    if (!card) return [];
    const list = [];
    if (card.column === "backlog" && card.state !== "running") list.push({ name: t("Start planning"), description: t("Explore the code and plan"), icon: "play", run: start });
    if (card.state === "running") list.push({ name: t("Stop agent"), description: t("End the current run"), run: () => attempt(() => api("POST", `/api/cards/${id}/stop`)) });
    if (card.worktree && hasRepos(card) && !card.pull) list.push({ name: t("Open pull request"), description: t("Push the branch"), icon: "pull", run: deliver });
    if (card.pull) list.push({ name: t("View pull request"), description: t("#{} on GitHub", card.pull.number), icon: "external", run: () => window.open(card.pull.url, "_blank") });
    if (card.link) list.push({ name: t("Open issue"), description: card.key, icon: "external", run: () => window.open(card.link, "_blank") });
    if (card.worktree)
      list.push({
        name: t("Copy terminal command"),
        description: t("Open this worktree in a terminal"),
        icon: "terminal",
        run: () => navigator.clipboard?.writeText(`cd '${card.worktree}' && ${brand.name}`).then(() => toast(t("Command copied"))),
      });
    list.push({ name: t("Move to done"), description: t("Close the task"), run: () => attempt(() => api("POST", `/api/cards/${id}/move`, { column: "done" })) });
    list.push({ name: t("Delete task"), description: t("Remove the card and its worktree"), icon: "trash", run: remove });
    return list;
  }

  async function start() {
    const card = current();
    await attempt(() => api("POST", `/api/cards/${id}/start`));
  }

  async function deliver() {
    const done = await attempt(() => api("POST", `/api/cards/${id}/deliver`));
    if (done?.pull) toast(t("Pull request #{} opened", done.pull.number));
  }

  async function remove() {
    const card = current();
    if (!window.confirm(t("Delete “{}”? Unpushed work is lost.", card.title))) return;
    const done = await attempt(() => api("DELETE", `/api/cards/${id}`));
    if (done) open({ name: "board" });
  }

  async function choosePlan(choice, text = "") {
    const card = current();
    if (!card || card.planState !== "pending") return;
    const comments = view.comments || [];
    if (choice === "dismiss") {
      view.feedback = "";
      view.comments = [];
      adopt(await attempt(() => api("POST", `/api/cards/${id}/plan`, { choice: "dismiss" })));
      return;
    }
    if (choice === "feedback" || choice === "send" || (choice === "keep" && comments.length)) {
      if (!text && !comments.length) return;
      view.feedback = "";
      view.comments = [];
      await attempt(() => api("POST", `/api/cards/${id}/plan`, { choice: "keep", feedback: text, comments }));
      return;
    }
    adopt(await attempt(() => api("POST", `/api/cards/${id}/plan`, { choice })));
  }

  function adopt(changed) {
    const card = current();
    if (card && changed?.id === card.id) Object.assign(card, changed);
  }

  function answerDialog(item, body) {
    attempt(() => api("POST", `/api/cards/${id}/dialog`, { asked: item.asked, ...body }));
  }

  async function reply(asked, body) {
    view.feedback = "";
    adopt(await attempt(() => api("POST", `/api/cards/${id}/answer`, { asked, ...body })));
  }

  function activeMenu(card) {
    if (!card) return null;
    const pendingOne = pendingAsk(card);
    if (pendingOne?.ask === "permission")
      return {
        key: `ask-${pendingOne.asked}`,
        choices: permissionMenu(pendingOne),
        choose: (choice) => reply(pendingOne.asked, { choice }),
        submit: state.may.drive ? (text) => text && reply(pendingOne.asked, { choice: "instead", text }) : null,
        escape: "no",
      };
    if (pendingOne) return null;
    if (card.planState === "pending" && card.state !== "running")
      return {
        key: view.comments?.length ? "plan-comments" : "plan",
        choices: (view.comments?.length ? SEND_CHOICES : PLAN_CHOICES).filter((each) => state.may.drive || each.id !== "keep").map((each) => ({ ...each, label: each.label() })),
        choose: (choice) => choosePlan(choice),
        submit: state.may.drive ? (text) => choosePlan("feedback", text) : null,
        escape: "dismiss",
      };
    return null;
  }

  function onKey(event) {
    if (view.rewind) {
      if (event.key === "Escape") return closeRewind();
      if ((event.key === "Enter" || event.key === "1") && !event.target.closest?.("textarea, input")) return rewindNow();
      if (event.key === "2") return closeRewind();
      return;
    }
    if (view.menuFor && event.key === "Escape") return ((view.menuFor = null), update());
    const dialog = pendingDialog(current());
    if (dialog && event.key === "Escape" && !event.target.closest?.(".composer")) {
      event.preventDefault();
      return closeDialog(dialog, (body) => answerDialog(dialog, body));
    }
    if (dialog && pickByKey(event)) return;
    const asking = pendingAsk(current());
    if (asking?.ask === "question" && event.key === "Escape" && !event.target.closest?.(".composer")) {
      event.preventDefault();
      return reply(asking.asked, { dismiss: true });
    }
    const menu = activeMenu(current());
    if (!menu) {
      if (event.key === "Escape" && !event.defaultPrevented && current()?.state === "running") attempt(() => api("POST", `/api/cards/${id}/stop`));
      return;
    }
    const typing = event.target.closest?.("textarea, input");
    if (typing && !event.target.closest(".ask")) return;
    const writes = Boolean(menu.submit);
    const count = menu.choices.length + (writes ? 1 : 0);
    if (event.key === "Escape") return (event.preventDefault(), menu.choose(menu.escape));
    if (/^[1-9]$/.test(event.key) && !typing && Number(event.key) <= count) {
      view.hot = Number(event.key) - 1;
      if (writes && view.hot === count - 1) return update(), document.querySelector(".ask input")?.focus();
      return view.pick ? view.pick(menu.choices[view.hot].id) : menu.choose(menu.choices[view.hot].id);
    }
    if ((event.key === "ArrowDown" || event.key === "ArrowUp") && !typing) {
      event.preventDefault();
      view.hot = (view.hot + (event.key === "ArrowDown" ? 1 : count - 1)) % count;
      update();
      if (writes && view.hot === count - 1) document.querySelector(".ask input")?.focus();
    }
    if (event.key === "Enter" && !typing && view.hot < menu.choices.length) menu.choose(menu.choices[view.hot].id);
  }
  document.addEventListener("keydown", onKey);

  function choicesOf(menu) {
    if (view.menuKey !== menu.key) {
      view.menuKey = menu.key;
      view.hot = 0;
      view.feedback = "";
    }
    const last = menu.choices.length;
    const field = h("input", {
      value: view.feedback,
      placeholder: t("Do something else"),
      "aria-label": t("Tell the agent what to do instead"),
      onfocus: () => {
        if (view.hot !== last) {
          view.hot = last;
          paintChoices();
        }
      },
      oninput: (event) => (view.feedback = event.target.value),
      onkeydown: (event) => {
        if (event.key === "Enter") menu.submit(view.feedback.trim());
        if (event.key === "ArrowUp") {
          view.hot = last - 1;
          event.target.blur();
          update();
        }
      },
    });
    const choices = h("div.choices", { role: "listbox" });
    const sending = () => view.sending?.key === menu.key;
    async function pick(choiceId) {
      if (sending()) return;
      view.sending = { key: menu.key, id: choiceId };
      paintChoices();
      try {
        await menu.choose(choiceId);
      } finally {
        view.sending = null;
        update();
      }
    }
    view.pick = pick;
    function hover(index) {
      if (view.hot === index || sending() || document.activeElement === field) return;
      view.hot = index;
      choices.querySelectorAll(".choice").forEach((row, at) => {
        row.classList.toggle("on", at === index);
        row.setAttribute("aria-selected", String(at === index));
      });
    }
    function paintChoices() {
      choices.classList.toggle("sending", sending());
      replace(
        choices,
        menu.choices.map((choice, index) => {
          const sent = sending() && view.sending.id === choice.id;
          return h(
            `button.choice${view.hot === index ? ".on" : ""}${sent ? ".sent" : ""}`,
            {
              role: "option",
              "aria-selected": String(view.hot === index),
              "aria-busy": String(sent),
              onmouseenter: () => hover(index),
              onclick: () => pick(choice.id),
            },
            h("span.num", {}, index + 1),
            choice.label,
            sent ? h("span.hint.spin", { "aria-hidden": "true" }) : choice.hint ? h("span.hint", {}, choice.hint) : null,
          );
        }),
        menu.submit ? h(`label.choice.field${view.hot === last ? ".on" : ""}`, { onmouseenter: () => hover(last) }, h("span.num", {}, last + 1), field) : null,
      );
    }
    paintChoices();
    return choices;
  }

  function planCard(menu) {
    const comments = view.comments || [];
    const count = comments.length;
    return h(
      `div.ask${count ? ".quiet" : ""}`,
      {},
      h(
        "div.ask-head",
        {},
        h("h2", {}, count ? many("Send {} comment?", "Send {} comments?", count) : t("Accept this plan?")),
        h("button.icon-btn", { title: t("Open the plan"), "aria-label": t("Open the plan"), onclick: () => setDoc("plan") }, icon("down")),
      ),
      h("div.ask-sub", {}, h("span", {}, count ? many("Remove it to accept the plan", "Remove them to accept the plan", count) : ""), h("span.ask-esc", {}, t("Esc to dismiss"))),
      count
        ? commentList(comments, (index) => {
            comments.splice(index, 1);
            update();
          })
        : null,
      choicesOf(menu),
    );
  }

  function questionOf(item) {
    const kept = (view.questions ||= {});
    const held = (kept[item.asked] ||= { picked: [], others: [] });
    const submit = () => reply(item.asked, { answers: answersOf(item, held.picked, held.others) });
    return questionCard(
      item,
      held.picked,
      held.others,
      (index, label, single) => {
        const chosen = (held.picked[index] ||= new Set());
        if (single) return reply(item.asked, { answers: [[label]] });
        if (!item.questions[index].multi) chosen.clear();
        chosen.has(label) ? chosen.delete(label) : chosen.add(label);
        paintAgent(current());
      },
      state.may.drive ? (index, text) => (held.others[index] = text) : null,
      submit,
    );
  }

  function bottom(card) {
    const dialog = pendingDialog(card);
    if (dialog) return dialogCard(dialog, (body) => answerDialog(dialog, body));
    const pendingOne = pendingAsk(card);
    if (pendingOne?.ask === "question") return questionOf(pendingOne);
    const menu = activeMenu(card);
    if (!menu) return null;
    if (menu.key.startsWith("plan")) return planCard(menu);
    return permissionCard(pendingOne, ctx.root, choicesOf(menu));
  }

  function setDoc(doc) {
    view.doc = doc;
    view.docOpen = true;
    update();
  }

  async function loadDiff(force = false) {
    if (!current()?.worktree) return;
    if (!force && Date.now() - view.diffAt < 2500) return;
    view.diffAt = Date.now();
    const found = await api("GET", `/api/cards/${id}/diff`).catch(() => null);
    if (!found) return;
    view.diff = found.diff;
    const card = current();
    if (card && (view.doc || defaultDoc(card)) === "changes") paintDoc(card);
  }

  function defaultDoc(card) {
    if (card.planState === "pending" && card.plan) return "plan";
    if (card.worktree && (card.added || card.removed)) return "changes";
    if (card.plan) return "plan";
    return "issue";
  }

  function paintTabs(card) {
    const doc = view.doc || defaultDoc(card);
    const tab = (name, children, extra) =>
      h(`div.tab${doc === name ? ".on" : ""}`, { onclick: () => setDoc(name), role: "tab", "aria-selected": String(doc === name) }, children, extra || null);
    replace(
      docTabs,
      tab("issue", [icon(card.source === "local" ? "lines" : "issue"), h("span", {}, card.key || t("Task"))]),
      card.plan ? tab("plan", [icon("plan"), h("span", {}, planTitle(card.plan).slice(0, 34))]) : null,
      card.worktree
        ? tab("changes", [
            icon("diff"),
            h("span", {}, t("Changes")),
            card.added || card.removed ? h("span.diffstat.bare", { style: { fontSize: "11px" } }, h("span.plus", {}, `+${card.added}`), h("span.minus", {}, `-${card.removed}`)) : null,
          ])
        : null,
    );
    replace(
      docTools,
      card.state === "running"
        ? h("span.working-mark", { title: t("Working"), style: { marginRight: "8px" } }, h("i"), h("i"), h("i"))
        : card.state === "waiting"
          ? h("span.dot.blue", { title: t("Waiting for you"), style: { marginRight: "10px" } })
          : null,
      card.pull
        ? h("button.icon-btn", { title: t("Pull request #{}", card.pull.number), "aria-label": t("Open pull request"), onclick: () => window.open(card.pull.url, "_blank") }, icon(card.pull.state === "MERGED" ? "merged" : "pull", "icon-l"))
        : null,
      doc === "changes" ? h("button.icon-btn", { title: t("Refresh changes"), "aria-label": t("Refresh changes"), onclick: () => loadDiff(true) }, icon("refresh", "icon-l")) : null,
      h("button.icon-btn", { title: t("Hide this pane"), "aria-label": t("Hide this pane"), onclick: () => ((view.docOpen = false), update()) }, icon("split", "icon-l")),
      h(
        "button.icon-btn",
        {
          title: t("More"),
          "aria-label": t("More"),
          onclick: () => {
            composer.focus();
            composer.element.querySelector("[data-commands]")?.click();
          },
        },
        icon("more", "icon-l"),
      ),
    );
  }

  function issueDoc(card) {
    const project = projectOf(card);
    const repoPicker = project
      ? h(
          "span.ref-chip",
          { title: project.repos.map((repo) => repo.path).join("\n") },
          icon("repo"),
          project.name,
          card.branch ? h("span", { style: { color: "var(--muted)" } }, card.branch) : null,
        )
      : null;
    return [
      card.source === "local" ? null : h(
        "div.doc-banner",
        {},
        h("b", {}, card.key),
        card.jiraStatus ? h("span.status-pill.blue", {}, card.jiraStatus) : null,
        card.issueType ? h("span", {}, card.issueType) : null,
        h("span.grow"),
        card.link ? h("a", { href: card.link, target: "_blank", rel: "noreferrer", style: { display: "inline-flex", gap: "6px", alignItems: "center", fontSize: "12px" } }, t("Open issue"), icon("external")) : null,
      ),
      h(
        "div.plan-doc",
        {},
        h(
          "div.prose",
          {},
          h("h1", {}, card.title),
          card.description ? h("div", { html: markdown(card.description) }) : null,
        ),
        h(
          "div",
          { style: { display: "flex", gap: "10px", alignItems: "center", marginTop: "28px", flexWrap: "wrap" } },
          repoPicker,
          card.column === "backlog"
            ? h("button.btn.primary", { disabled: card.state === "running", onclick: start }, icon("play"), t("Start planning"))
            : null,
          card.worktree && hasRepos(card) && !card.pull && card.state !== "running" ? h("button.btn", { onclick: deliver }, icon("pull"), t("Open pull request")) : null,
          h("button.btn.ghost", { onclick: remove }, icon("trash"), t("Delete")),
        ),
      ),
    ];
  }

  function planDoc(card) {
    const pending = card.planState === "pending";
    return [
      h(
        "div.doc-banner",
        {},
        h("b", {}, pending ? t("Plan ready") : card.planState === "accepted" ? t("Approved") : t("Plan")),
        h("span", {}, pending ? (state.may.drive ? t("Select text to comment") : "") : Date.now() - card.updatedAt < 60000 ? t("Updated just now") : t("Updated {} ago", ago(card.updatedAt))),
      ),
      planBody(card, pending),
    ];
  }

  function planBody(card, pending) {
    const prose = h("div.prose", { html: markdown(card.plan) });
    const holder = h("div.plan-doc", {}, prose);
    if (pending && state.may.drive) holder.append(commentable(prose, view, update));
    return holder;
  }

  function changesDoc(card) {
    if (view.diff === null) {
      loadDiff(true);
      return h("div.blank-doc", {}, t("Loading…"));
    }
    const shown = diffView(view.diff, view.folded, (path) => {
      view.folded.has(path) ? view.folded.delete(path) : view.folded.add(path);
      paintDoc(current());
    });
    return shown || h("div.blank-doc", {}, icon("diff"), t("No changes yet"));
  }

  function paintDoc(card) {
    const doc = view.doc || defaultDoc(card);
    const top = docBody.scrollTop;
    const same = docBody.dataset.doc === doc;
    if (!same && docBody.dataset.doc && !still.matches) docBody.animate([{ opacity: 0, transform: "translateY(3px)" }, { opacity: 1, transform: "none" }], { duration: 160, easing: "cubic-bezier(0.2, 0, 0, 1)" });
    if (doc === "plan" && card.plan) replace(docBody, planDoc(card));
    else if (doc === "changes" && card.worktree) replace(docBody, changesDoc(card));
    else replace(docBody, issueDoc(card));
    docBody.dataset.doc = doc;
    if (same) docBody.scrollTop = top;
  }

  function paintAgent(card) {
    replace(
      head,
      h("span.label", {}, brand.name.toUpperCase()),
      h("button.icon-btn", { title: t("Tasks"), "aria-label": t("Show or hide tasks"), onclick: () => ((state.sidebar = !state.sidebar), update(), import("./app.js").then((m) => m.render())) }, icon("history", "icon-l")),
      h("button.icon-btn", { title: t("New task"), "aria-label": t("New task"), onclick: newTask }, icon("plus", "icon-l")),
      h("span", { style: { width: "1px", height: "16px", background: "var(--line-strong)", margin: "0 4px" } }),
      h("button.icon-btn", { title: view.docOpen ? t("Expand") : t("Show documents"), "aria-label": t("Expand"), onclick: () => ((view.docOpen = !view.docOpen), update()) }, icon("expand", "icon-l")),
    );
    replace(
      title,
      h("h1", { title: card.title }, card.title),
      card.added || card.removed
        ? h("button.diffstat", { title: t("Show changes"), onclick: () => setDoc("changes") }, h("span.plus", {}, `+${card.added}`), h("span.minus", {}, `-${card.removed}`))
        : null,
      card.link
        ? h("a.icon-btn", { href: card.link, target: "_blank", rel: "noreferrer", title: t("Open {}", card.key), "aria-label": t("Open {}", card.key) }, icon("bookmark", "icon-l"))
        : h("button.icon-btn", { title: t("Task"), "aria-label": t("Task details"), onclick: () => setDoc("issue") }, icon("bookmark", "icon-l")),
    );
    const rewinding = view.rewind ? [rewindCard()] : null;
    const nodes = rewinding || (card.items.length || card.state === "running" ? timeline(card, ctx) : []);
    const asking = nodes.length && !rewinding ? bottom(card) : null;
    const focusedField = document.activeElement?.closest?.(".ask") ? document.activeElement.selectionStart : null;
    replace(inner, nodes.length ? nodes : empty(card));
    title.hidden = !nodes.length;
    replace(dock, asking || []);
    const docked = asking ? (asking.classList.contains("question") ? "question" : view.menuKey || "ask") : "";
    if (asking && docked !== view.docked) rise(asking);
    if (!asking && view.docked) rise(composerWrap);
    view.docked = docked;
    dock.hidden = !asking;
    composerWrap.hidden = Boolean(asking);
    composerWrap.classList.toggle("dimmed", Boolean(rewinding));
    if (asking && focusedField !== null) {
      const input = dock.querySelector(".ask input");
      input?.focus();
      input?.setSelectionRange(focusedField, focusedField);
    }
    if (stick) scroller.scrollTop = scroller.scrollHeight;
  }

  function empty(card) {
    const recent = state.cards.filter((each) => each.id !== card.id && each.items.length).slice(0, 3);
    return h(
      "div.empty-agent",
      {},
      h("div.wordmark", {}, h("img.brand-mark", { src: LOGO, alt: "" }), brand.title),
      view.docOpen ? null : h(
        "div.start-card",
        {},
        h("div.k", {}, icon(card.source === "local" ? "lines" : "issue"), card.key || t("Task"), card.jiraStatus ? h("span.status-pill", {}, card.jiraStatus) : null),
        h("h2", {}, card.title),
        card.description ? h("p", {}, card.description) : null,
        h(
          "div.row",
          {},
          projectName(card) ? h("span.ref-chip", {}, icon("repo"), projectName(card)) : null,
          h("button.btn.primary", { disabled: !card.project, onclick: start }, icon("play"), t("Start planning")),
        ),
      ),
      recent.length
        ? h(
            "div.recent",
            {},
            h("h3", {}, t("Recent")),
            recent.map((each) => h("div.recent-row", { onclick: () => open({ name: "card", id: each.id }) }, h("span.r-name", {}, each.title), h("span.r-age", {}, ago(each.updatedAt)))),
          )
        : null,
    );
  }

  function onOutside(event) {
    if (view.menuFor && !event.target.closest?.(".bubble-act")) {
      view.menuFor = null;
      paintAgent(current());
    }
  }
  document.addEventListener("click", onOutside);

  function closeRewind() {
    view.rewind = null;
    update();
  }

  async function rewindTo(item) {
    const card = current();
    view.menuFor = null;
    view.rewind = { item, files: null };
    update();
    const loaded = await attempt(() => api("GET", `/api/cards/${card.id}/rewind?item=${encodeURIComponent(item.id)}`));
    if (!loaded || view.rewind?.item !== item) return closeRewind();
    view.rewind.files = loaded.files;
    update();
  }

  async function rewindNow() {
    const card = current();
    const chosen = view.rewind;
    if (!chosen?.files || chosen.busy) return;
    chosen.busy = true;
    update();
    const rewound = await attempt(() => api("POST", `/api/cards/${card.id}/rewind`, { item: chosen.item.id }));
    if (rewound?.id === card.id) Object.assign(card, rewound);
    view.rewind = null;
    stick = true;
    update();
  }

  function rewindCard() {
    const { item, files, busy } = view.rewind;
    const added = (files || []).reduce((sum, file) => sum + file.removed, 0);
    const removed = (files || []).reduce((sum, file) => sum + file.added, 0);
    const summary = !files
      ? h("div.rw-sum", {}, t("Loading…"))
      : files.length
        ? h("div.rw-sum", {}, h("span.plus", {}, `+${added}`), " ", h("span.minus", {}, `-${removed}`), ` · ${many("{} file", "{} files", files.length)}`)
        : h("div.rw-sum", {}, t("No changes since this message"));
    return h(
      "div.rewind-card",
      { role: "dialog", "aria-label": t("Rewind code") },
      h("h2", {}, t("Rewind code")),
      h("div.rw-quote", {}, item.text),
      summary,
      files?.length ? h("div.rw-files", {}, files.map((file) => h("div", {}, file.path))) : null,
      files?.length
        ? h("div.rw-warn", {}, icon("warn"), h("span", {}, t("Later edits to these files are lost. Other files stay.")))
        : null,
      h(
        "div.choices",
        {},
        h(`button.choice${busy ? "" : ".on"}`, { disabled: !files?.length || busy, onclick: rewindNow }, h("span.num", {}, "1"), h("span.choice-text", {}, busy ? t("Rewinding...") : t("Rewind"))),
        h("button.choice", { onclick: closeRewind }, h("span.num", {}, "2"), h("span.choice-text", {}, t("Cancel"))),
      ),
    );
  }

  const ctx = {
    get menuFor() {
      return view.menuFor;
    },
    menu: (itemId) => ((view.menuFor = itemId), paintAgent(current())),
    get rewindTo() {
      const card = current();
      return state.may.drive && card?.worktree && card.state !== "running" ? rewindTo : null;
    },
    get root() {
      return current()?.worktree || current()?.repo || "";
    },
    expanded: view.expanded,
    toggle: (itemId) => {
      view.expanded.has(itemId) ? view.expanded.delete(itemId) : view.expanded.add(itemId);
      stick = false;
      paintAgent(current());
    },
    openPlan: () => setDoc("plan"),
    openFile: () => setDoc("changes"),
    focus: () => composer.focus(),
    repoName,
    projectName: () => projectName(current()),
  };

  let lastItems = -1;
  let lastState = "";
  function update() {
    const card = current();
    if (!card) return;
    docPane.style.display = view.docOpen ? "" : "none";
    agentPane.classList.toggle("wide", !view.docOpen);
    agentSash.hidden = !view.docOpen;
    paintTabs(card);
    const changed = card.items.length !== lastItems || card.state !== lastState;
    if (changed && card.worktree && (card.state === "running" || lastState === "running")) loadDiff(lastState === "running" && card.state !== "running");
    lastItems = card.items.length;
    lastState = card.state;
    const selecting = !window.getSelection()?.isCollapsed && docBody.contains(window.getSelection()?.anchorNode);
    if (!document.activeElement?.closest?.(".doc select, .cmt-pop") && !docBody.querySelector(".cmt-add") && !selecting) paintDoc(card);
    paintAgent(card);
    composer.setMode(card.mode);
    composer.refresh();
  }

  return {
    update,
    keep: composer.keep,
    take: composer.take,
    destroy: () => (document.removeEventListener("keydown", onKey), document.removeEventListener("click", onOutside)),
  };
}
