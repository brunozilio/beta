import { avatar } from "./avatar.js";
import { api, attempt, card as cardOf, mayOn, render, state } from "./app.js";
import { h, icon, replace } from "./dom.js";
import { glyph, working } from "./glyphs.js";
import { askFix, chooseMethod, closePulls, mergePulls, methodNow, openPull } from "./mergeway.js";
import { planWaits } from "./planbar.js";
import { webLink } from "./prrows.js";
import { brokenSteps, openingSteps } from "./pullsteps.js";
import { FIXES, calls, conflicted, failedNames, isOpen, passed, pullNext, pullsOf, sentBack } from "./pulls.js";
import { keepFocus } from "./reviewstep.js";
import { heldBy } from "./rights.js";
import { many, t } from "./words.js";
import { adopted } from "./tasksync.js";

export const SETTLE = 500;
const NAMED = 4;
const STATES = { OPEN: () => t("open|pull"), MERGED: () => t("merged|pull"), CLOSED: () => t("closed|pull") };
const REVIEWS = { APPROVED: () => t("Approved"), CHANGES_REQUESTED: () => t("Asked for changes"), COMMENTED: () => t("Reviewed") };

const line = (look, mark, ...inside) => h(`li.pl-line${look ? `.${look}` : ""}`, {}, h("span.pl-i", {}, mark), h("span.pl-said", {}, inside));

function checkLines(pull) {
  const total = Number(pull.checksTotal) || 0;
  if (pull.checks === "failing") {
    const failed = failedNames(pull);
    if (!failed.length) return [line("stop", glyph("fail"), t("Checks failing"))];
    const shown = failed.slice(0, NAMED).map((check) => {
      const href = webLink(check.link);
      return line("stop", glyph("fail"), href ? h("a", { href, target: "_blank", rel: "noopener noreferrer" }, check.name) : check.name);
    });
    return failed.length > NAMED ? [...shown, line("stop", null, `+${failed.length - NAMED}`)] : shown;
  }
  if (pull.checks === "pending") return [line("", working(), t("Checks running"), h("span.pl-count", {}, `${Number(pull.checksPassed) || 0}/${total}`))];
  return [];
}

export function linesOf(pull, fixing = "") {
  if (!isOpen(pull)) return [];
  const reviews = (pull.reviews || []).filter((review) => REVIEWS[review.state]);
  return [
    ...(conflicted(pull) && fixing !== "conflict" ? [line("stop", glyph("fail"), t("Conflict with {}", pull.base || t("the base")))] : []),
    ...(fixing === "checks" ? [] : checkLines(pull)),
    ...reviews.map((review) => line(review.state === "CHANGES_REQUESTED" ? "wait" : "", avatar({ name: review.by }, { tag: "span.avatar.pl-who", people: state.people }), `${review.by} · ${REVIEWS[review.state]()}`)),
  ];
}

function calling(card, read) {
  if (!calls(card) || passed(card, read) || !pullsOf(card).some(isOpen)) return null;
  const { why, line: scores, judge } = card.opinion.risk;
  const judges = { domain: t("Only a specialist can judge it"), outcome: t("Only a person can judge the result") }[judge];
  const tip = [why, judges, scores ? `CIRK ${scores.split(",")[0]}` : t("The risk was not scored")].filter(Boolean).join(" · ");
  return h("div.pl-line", {}, h("span.pl-call", { tabindex: "0", "aria-description": tip, "data-tip": tip, "data-side": "top" }, t("Needs you")));
}

const listOf = (lines) => (lines.length ? h("ul.pl-lines", {}, lines) : null);

function passedMark(pull) {
  if (!isOpen(pull) || pull.checks !== "passing") return null;
  const said = many("{} check passed", "{} checks passed", Number(pull.checksTotal) || 0);
  return h("span.pl-passed", { role: "img", "aria-label": said, "data-tip": said, "data-side": "top" }, glyph("check"));
}

function headOf(pull) {
  const href = webLink(pull.url);
  const said = STATES[pull.state]?.() || "";
  const words = [pull.repo, pull.repo && isOpen(pull) ? "" : said].filter(Boolean).join(" · ");
  return h(
    "div.pl-head",
    {},
    h(`span.pl-mark.${String(pull.state).toLowerCase()}`, pull.repo ? { role: "img", "aria-label": said } : {}, icon(pull.state === "MERGED" ? "merged" : "pull")),
    h("b", {}, `#${pull.number}`),
    h("span.pl-state", {}, words),
    passedMark(pull),
    Number(pull.additions) || Number(pull.deletions) ? h("span.pl-delta", {}, h("span.d-add", {}, `+${Number(pull.additions) || 0}`), h("span.d-del", {}, `−${Number(pull.deletions) || 0}`)) : null,
    href ? h("a.pl-view", { href, target: "_blank", rel: "noopener noreferrer", "aria-label": t("View PR"), "data-tip": t("View PR"), "data-side": "top", "data-focus": `pull:${pull.number}` }, glyph("out")) : null,
  );
}

export function createPullBlock({ id, read = () => null, onReview = null, clock = Date.now }) {
  const element = h("section.pl", { "aria-label": t("Pull request"), tabindex: "-1", hidden: true });
  const method = h("button.btn.pl-method", { type: "button", "data-focus": "pull:method", "aria-haspopup": "menu", "aria-expanded": "false", "aria-label": t("Merge method"), "data-tip": t("Merge method"), "data-side": "top", onclick: () => (shut = chooseMethod(method, update)) }, icon("down"));
  let busy = "";
  let shown = "";
  let since = 0;
  let drawn = "";
  let shut = null;

  async function act(name, work) {
    if (busy || clock() - since < SETTLE) return;
    busy = name;
    update();
    const done = await work();
    busy = "";
    adopted(cardOf(id), done);
    drawn = "";
    render();
    update();
  }

  const merge = () => act("merge", () => mergePulls(id));
  const button = (look, name, run, ...inside) => h(`button.btn${look}`, { type: "button", "data-focus": `pull:${name}`, disabled: Boolean(busy), onclick: run }, inside);

  const holder = (card) => heldBy(card, { me: state.me?.id, may: state.may, people: state.people });
  const take = () => act("take", () => attempt(() => api("POST", `/api/cards/${id}/owner`)));

  function held(name) {
    if (!name) return [];
    return [h("p.pl-now", {}, t("Only {} may change this task", name)), state.may.manage ? button("", "take", take, t("Take over task")) : null];
  }

  function actionOf(card, next) {
    const fixing = next === "fixing" ? card.fixing.what : "";
    if (fixing) return h("p.pl-now", { role: "status" }, working(), fixing === "conflict" ? t("Resolving the conflict…") : t("Fixing the check…"));
    if ((next === "opening" || busy === "open") && card.gate) return openingSteps(card.gate);
    if (next === "opening" || busy === "open") return h("p.pl-now", { role: "status" }, working(), t("Opening…"));
    if (!mayOn(cardOf(id)).drive) return null;
    if (next === "reopen") return button(".primary", "open", () => act("open", () => openPull(id)), t("Try again|verb"));
    if (next === "close") return button(".primary", "close", () => act("close", () => closePulls(id)), t("Close pull request"));
    if (FIXES[next] && sentBack(card) && card.items.some((item) => item.status === "pending" && (item.kind === "ask" || item.kind === "dialog"))) {
      const why = t("Answer the agent first");
      return h("button.btn", { type: "button", "data-focus": `pull:${next}`, "aria-disabled": "true", "aria-description": why, "data-tip": why, "data-side": "top" }, FIXES[next]());
    }
    if (FIXES[next]) return button(planWaits(card) ? "" : ".primary", next, () => act(next, () => askFix(id, next)), FIXES[next]());
    const review = next === "review" && onReview ? button(".primary", "review", () => onReview(), t("Review|verb")) : null;
    if (next === "merge" && isOpen(card.pull)) return merging(".primary");
    return [review, onReview ? skip(card, next) : null];
  }

  function skip(card = cardOf(id), next = shown) {
    const skips = card?.gate && isOpen(card.pull) && (next === "review" || next === "reading");
    return skips && mayOn(cardOf(id)).drive ? merging(".ghost") : null;
  }

  function merging(look) {
    const { short, long } = methodNow();
    const go = button(look, "merge", merge, busy === "merge" ? t("Merging…") : short);
    go.setAttribute("data-tip", long);
    go.setAttribute("data-side", "top");
    method.classList.toggle("ghost", look === ".ghost");
    return h("div.pl-merge", { role: "group", "aria-label": t("Merge") }, go, method);
  }

  function update() {
    const card = cardOf(id);
    const pulls = pullsOf(card);
    const next = pullNext(card, read());
    const theirs = holder(card);
    element.hidden = !theirs && !pulls.length && !["opening", "reopen", ...(onReview && mayOn(cardOf(id)).drive ? ["review"] : [])].includes(next);
    if (element.hidden) return;
    if (next !== shown) since = shown ? clock() : 0;
    shown = next;
    const whole = JSON.stringify([pulls, next, theirs, state.may.manage, card.state, card.column, card.planState, card.items.filter((item) => item.status === "pending").length, card.fixing, card.gate?.failed, card.gate?.step, card.gate?.broke, card.opinion?.risk, passed(card, read()), busy, mayOn(cardOf(id)).drive, methodNow().short]);
    if (whole === drawn) return;
    drawn = whole;
    const action = [actionOf(card, next), held(theirs)].flat().filter(Boolean);
    const failed = next === "reopen" && busy !== "open" ? brokenSteps(card.gate) || listOf([line("stop", glyph("fail"), card.gate.failed)]) : null;
    keepFocus(element, () => replace(element, failed, pulls.map((pull) => [headOf(pull), listOf(linesOf(pull, next === "fixing" ? card.fixing.what : ""))]), calling(card, read()), action.length ? h("div.pl-next", {}, action) : null));
    if (method.isConnected) return;
    shut?.(false);
    shut = null;
  }

  const reviews = () => !element.hidden && shown === "review" && Boolean(onReview && mayOn(cardOf(id)).drive);

  return { element, update, reviews, skip: () => skip(), acts: () => Boolean(element.querySelector(".btn.primary")), merge: () => shown === "merge" && merge() };
}
