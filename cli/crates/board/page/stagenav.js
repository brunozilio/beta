import { h, replace } from "./dom.js";
import { made } from "./made.js";
import { againWith } from "./opinion.js";
import { delivering } from "./pulls.js";
import { keepFocus } from "./reviewstep.js";
import { reviewSteps } from "./reviewsteps.js";
import { folding, restore, sash } from "./sash.js";
import { opinionStep, reachOf, reviewState, stagesOf, toneOf } from "./stages.js";
import { stagesPane } from "./stepper.js";
import { agentBusy } from "./stopping.js";
import { t } from "./words.js";

const LEADS = ["ready", "failed"];
const STIR = 600;

export const leadsToReview = (card, doc) => LEADS.includes(reviewState(card, doc));

function countSaid(reading) {
  const { done, all } = reading.counted();
  return `${done}/${all}`;
}

function againOf(card, doc) {
  const model = againWith(card, doc);
  return model ? { model, why: agentBusy(card), asked: Boolean(doc.asked) } : null;
}

export function navOf({ card, doc, look, reading, drive = false }) {
  const reach = reachOf(card);
  const again = (each) => (each.again && drive ? againOf(card, doc) : null);
  const review = reviewState(card, doc);
  const inReview = look === "review";
  return stagesOf(card).map((stage, index) => {
    const own = stage.id === "review";
    const ready = own && review === "ready" && reading.files.length > 0;
    const listed = ready || (own && Boolean(reading.waiting));
    const shown = inReview ? own : index === (doc.stage < 0 ? reach : doc.stage);
    const read = ready && (stage.side || delivering(card)) ? countSaid(reading) : "";
    const steps = listed
      ? [...opinionStep(card).map((each) => ({ key: "opinion", name: each.name, brand: each.brand, state: each.state, again: again(each), at: null, on: false })), ...reviewSteps(reading).map((each) => ({ ...each, on: inReview && each.on }))]
      : stage.steps.map((each, at) => ({ key: `step:${stage.id}:${at}`, name: each.name, brand: each.brand, state: each.state, again: again(each), at: each.item ? { item: each.item } : null, on: Boolean(each.item) && each.item === doc.picked }));
    return {
      id: stage.id,
      mark: stage.mark,
      name: stage.name,
      when: stage.when,
      tone: stage.when === "now" ? toneOf(card, stage) : "",
      shown,
      off: own && index > reach && !LEADS.includes(review),
      side: (own && review === "none") || shown ? "" : read || stage.side,
      steps,
    };
  });
}

export function stirred(before, stages) {
  return stages.map((stage) => {
    const was = before.find((each) => each.id === stage.id);
    if (!was) return stage;
    const steps = stage.steps.map((each) => {
      const known = was.shown && was.steps.find((other) => other.key === each.key && other.name === each.name);
      return { ...each, fill: each.state === "done" && Boolean(known) && known.state !== "done" };
    });
    return { ...stage, steps, fill: stage.when === "past" && was.when !== "past", grow: stage.shown && !was.shown };
  });
}

export function createStages({ read, reading, onStage, onStep, onAgain = null, models = null, modes = null }) {
  restore("stages-w");
  const element = h("nav.task-stages", { "aria-label": t("Stages"), tabindex: "-1" });
  const fold = folding("stages", () => element);
  const border = sash({
    name: "stages-w",
    label: t("Resize the stages"),
    measure: () => element.getBoundingClientRect().width,
    bounds: () => ({ min: 200, max: 420 }),
    shut: fold.shut,
    onShut: fold.onShut,
  });
  border.dataset.show = t("Show stages");
  fold.paint();
  let drawn = "";
  let marked = "";
  let before = [];
  let resting = 0;

  function count() {
    const { card, doc } = read();
    return card && reviewState(card, doc) === "ready" ? countSaid(reading) : "";
  }

  function rest() {
    for (const each of element.querySelectorAll(".fill, .grow")) each.classList.remove("fill", "grow");
  }

  function paint() {
    const { card, doc, look, drive } = read();
    if (!card) return;
    reading.refresh(card);
    const stages = navOf({ card, doc, look, reading, drive });
    modes?.paint();
    const beside = new Map(stages.map((stage) => [stage.id, (made(card) && stage.id !== "build" ? null : models?.of(stage.id)) || null]));
    const whole = (models?.key() || "") + JSON.stringify(stages, (key, value) => (key === "files" ? undefined : value));
    if (whole === drawn) return;
    drawn = whole;
    const held = document.activeElement;
    keepFocus(element, () => replace(element, stagesPane(stirred(before, stages), { onStage, onStep, onAgain, beside }), modes ? h("div.stages-foot", {}, modes.element) : null));
    if (held !== document.activeElement && element.contains(held)) held.focus({ preventScroll: true });
    before = stages;
    clearTimeout(resting);
    resting = setTimeout(rest, STIR);
    const on = stages.flatMap((stage) => (stage.shown ? stage.steps : [])).find((each) => each.on)?.key || "";
    if (on && on !== marked) element.querySelector(".step.on")?.scrollIntoView({ block: "nearest" });
    marked = on;
  }

  return { element, sash: border, paint, side: { edge: "start", element, fold, show: t("Show stages"), hide: t("Hide stages"), count } };
}
