import { h, icon, replace, split } from "./dom.js";
import { api, attempt, isSkill, state, toast } from "./app.js";
import { brand } from "./brand.js";
import { brandOf, logo } from "./logos.js";
import { modelChoices, modelLabel } from "./models.js";
import { MOST, chooseImages, dataOf, imagesIn, pictureOf } from "./pictures.js";
import { t } from "./words.js";

const EFFORTS = [
  { value: "low", label: () => t("Low") },
  { value: "medium", label: () => t("Medium") },
  { value: "high", label: () => t("High") },
  { value: "xhigh", label: () => t("Extra high") },
  { value: "max", label: () => t("Max") },
];

const GROUPS = { Actions: () => t("Actions"), Model: () => t("Model"), Commands: () => t("Commands"), Skills: () => t("Skills") };

const HISTORY = "board.history";

function remembered() {
  return JSON.parse(localStorage.getItem(HISTORY) || "[]");
}

function remember(text) {
  localStorage.setItem(HISTORY, JSON.stringify([text, ...remembered().filter((each) => each !== text)].slice(0, 100)));
}

function agentsLike(text) {
  return state.mentions.agents.map((each) => each.name).filter((name) => name.toLowerCase().includes(text.toLowerCase()));
}

export function createComposer(options) {
  const local = {
    mode: options.mode?.() || "",
    effort: options.effort?.() || state.effort || "high",
    model: options.model?.() || "",
    pop: null,
    hot: 0,
    filter: "",
    files: [],
    refs: [],
    images: [],
  };
  let past = null;
  const mention = options.files ? { sign: "#", title: t("Mention a file") } : { sign: "@", title: t("Mention an agent") };
  const textarea = h("textarea", { rows: 1, placeholder: options.placeholder || t("Ask {}", brand.title), "aria-label": options.placeholder || t("Ask {}", brand.title) });
  const popHost = h("div");
  const bar = h("div.composer-bar");
  const box = h("div.composer.idle", {}, textarea, bar);
  const element = h("div.inner", {}, popHost, box);

  const grow = () => {
    textarea.style.height = "auto";
    textarea.style.height = `${Math.min(textarea.scrollHeight, 264)}px`;
  };

  const close = () => {
    local.pop = null;
    local.shown = null;
    replace(popHost);
    paintBar();
  };

  const show = (node) => {
    if (local.shown === local.pop) node.classList.add("settled");
    local.shown = local.pop;
    replace(popHost, node);
    node.querySelector(".hot")?.scrollIntoView({ block: "nearest" });
  };

  const mark = (row, index) => {
    local.hot = index;
    for (const other of popHost.querySelectorAll(".hot")) if (other !== row) other.classList.remove("hot");
    row.classList.add("hot");
  };

  const running = () => Boolean(options.running?.());

  function send() {
    const text = textarea.value.trim();
    if (!sendable(text)) return;
    const refs = [...local.refs];
    const images = local.images.map(dataOf);
    if (text) remember(text);
    past = null;
    options.onSend({ text, refs, images, mode: local.mode, effort: local.effort, model: local.model });
    textarea.value = "";
    local.refs = [];
    local.images = [];
    grow();
    paintBar();
  }

  const sendable = (text) => Boolean(text || (local.images.length && !options.titled));

  async function attach(files) {
    for (const file of files) {
      if (local.images.length >= MOST) return toast(t("{} images at most", MOST), true);
      try {
        local.images.push(await pictureOf(file));
      } catch {
        toast(t("Unable to read {}", file.name), true);
      }
      paintBar();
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
    const draft = past?.draft ?? textarea.value;
    past = index < 0 ? null : { index, draft };
    textarea.value = index < 0 ? draft : lines[index];
    textarea.setSelectionRange(textarea.value.length, textarea.value.length);
    grow();
    paintBar();
    return true;
  }

  function runNow(text) {
    textarea.value = text;
    send();
  }

  function commands() {
    const listed = new Map(state.skills.map((skill) => [skill.name, skill.description]));
    for (const entry of state.menu?.entries || []) if (isSkill(entry.name) && !listed.has(entry.name)) listed.set(entry.name, entry.description);
    const skills = [...listed].map(([name, description]) => ({
      group: "Skills",
      name: `/${name}`,
      description,
      run: () => insert(`/${name} `),
    }));
    const slash = (state.menu?.entries || [])
      .filter((entry) => !isSkill(entry.name))
      .map((entry) => ({
        group: "Commands",
        name: `/${entry.name}`,
        description: entry.description,
        run: () => runNow(`/${entry.name}`),
      }));
    const attaching = options.images ? [{ name: t("Attach an image"), description: t("Or paste it"), run: () => chooseImages(attach) }] : [];
    const actions = [...attaching, ...(options.actions?.() || [])].map((action) => ({ group: "Actions", ...action }));
    const model = [
      { group: "Model", name: t("Switch model"), description: modelLabel(local.model || state.model), run: () => setTimeout(openModels) },
      { group: "Model", name: t("Effort"), slider: true, run: () => {} },
    ];
    const query = local.filter.toLowerCase();
    return [...actions, ...model, ...slash, ...skills].filter((each) => `${each.name} ${each.description || ""}`.toLowerCase().includes(query));
  }

  function paintPalette(focus = true) {
    const listed = commands();
    local.hot = Math.min(local.hot, Math.max(0, listed.length - 1));
    const filter = h("input.filter", {
      value: local.filter,
      placeholder: t("Filter"),
      "aria-label": t("Filter commands"),
      oninput: (event) => {
        local.filter = event.target.value;
        local.hot = 0;
        paintPalette();
      },
      onkeydown: (event) => {
        if (event.key === "ArrowDown") local.hot = Math.min(local.hot + 1, listed.length - 1);
        else if (event.key === "ArrowUp") local.hot = Math.max(local.hot - 1, 0);
        else if (event.key === "Enter") {
          event.preventDefault();
          const chosen = listed[local.hot];
          close();
          chosen?.run();
          return;
        } else if (event.key === "Escape") {
          event.preventDefault();
          close();
          textarea.focus();
          return;
        } else return;
        event.preventDefault();
        paintPalette();
      },
    });
    let group = "";
    const rows = [];
    listed.forEach((each, index) => {
      if (each.group !== group) {
        group = each.group;
        rows.push(h("div.group", {}, GROUPS[group]()));
      }
      if (each.slider) {
        rows.push(h(`div.cmd.slider-cmd${index === local.hot ? ".hot" : ""}`, { onmouseenter: (event) => mark(event.currentTarget, index) }, slider()));
        return;
      }
      rows.push(
        h(
          `div.cmd${index === local.hot ? ".hot" : ""}`,
          {
            onclick: () => {
              close();
              each.run();
            },
            onmouseenter: (event) => mark(event.currentTarget, index),
            title: each.group === "Model" ? "" : each.description || "",
          },
          h("span.cname", {}, each.label || each.name),
          each.group === "Model" && each.description ? h("span.cdesc", {}, each.description) : null,
        ),
      );
    });
    show(h("div.pop.palette", {}, filter, h("div.list", {}, rows.length ? rows : h("div.none", {}, t("No matches")))));
    if (focus) {
      filter.focus();
      filter.setSelectionRange(filter.value.length, filter.value.length);
    }
  }

  function effortOf() {
    return EFFORTS.find((each) => each.value === local.effort) || EFFORTS[2];
  }

  function setEffort(value) {
    if (value === local.effort) return;
    local.effort = value;
    options.onEffort?.(value);
    paintBar();
  }

  function setModel(value) {
    if (value === local.model) return;
    local.model = value;
    options.onModel?.(value);
    paintBar();
  }

  function slider() {
    const index = EFFORTS.indexOf(effortOf());
    const track = h(
      "div.effort-slider",
      {
        role: "slider",
        tabindex: 0,
        "aria-label": t("Effort"),
        "aria-valuemin": 0,
        "aria-valuemax": EFFORTS.length - 1,
        "aria-valuenow": index,
        "aria-valuetext": effortOf().label(),
        style: { "--at": index / (EFFORTS.length - 1) },
        onkeydown: (event) => {
          const step = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[event.key];
          if (!step) return;
          event.preventDefault();
          event.stopPropagation();
          setEffort(EFFORTS[Math.max(0, Math.min(EFFORTS.length - 1, index + step))].value);
          repaintPop();
          popHost.querySelector(".effort-slider")?.focus();
        },
        onpointerdown: (event) => {
          event.preventDefault();
          const box = track.getBoundingClientRect();
          const place = (x) => {
            const at = Math.round(((x - box.left - 9) / Math.max(1, box.width - 18)) * (EFFORTS.length - 1));
            setEffort(EFFORTS[Math.max(0, Math.min(EFFORTS.length - 1, at))].value);
            const now = EFFORTS.indexOf(effortOf());
            track.style.setProperty("--at", now / (EFFORTS.length - 1));
            track.setAttribute("aria-valuenow", now);
            track.querySelectorAll(".dot").forEach((dot, at) => dot.classList.toggle("under", at < now));
            track.closest(".effort-row")?.querySelector(".soft")?.replaceChildren(`(${effortOf().label()})`);
          };
          place(event.clientX);
          track.setPointerCapture(event.pointerId);
          track.onpointermove = (move) => place(move.clientX);
          track.onpointerup = () => ((track.onpointermove = null), (track.onpointerup = null));
        },
      },
      h("span.fill"),
      EFFORTS.map((_, at) => h(`span.dot${at < index ? ".under" : ""}`, { style: { "--i": at / (EFFORTS.length - 1) } })),
      h("span.knob"),
    );
    return h("div.effort-row", {}, h("span", {}, t("Effort"), " ", h("span.soft", {}, `(${effortOf().label()})`)), h("span.grow"), track);
  }

  function modelRows() {
    const chosen = local.model;
    const ids = chosen && !state.models.includes(chosen) ? [...state.models, chosen] : state.models;
    const rows = [{ value: "", title: t("Default"), line: modelLabel(state.model) }, ...modelChoices(ids)];
    return rows.map((row) => ({ ...row, on: row.value === chosen }));
  }

  function paintModels(focus = true) {
    const rows = modelRows();
    const pickRow = (row) => {
      setModel(row.value);
      close();
      textarea.focus();
    };
    const list = h(
      "div.model-list",
      {
        role: "listbox",
        tabindex: -1,
        "aria-label": t("Model"),
        onkeydown: (event) => {
          if (event.key === "ArrowDown" || event.key === "ArrowUp") local.hot = (local.hot + (event.key === "ArrowDown" ? 1 : -1) + rows.length) % rows.length;
          else if (event.key === "Enter" || event.key === " ") return (event.preventDefault(), pickRow(rows[local.hot]));
          else if (event.key === "Escape") return (event.preventDefault(), close(), textarea.focus());
          else return;
          event.preventDefault();
          paintModels();
        },
      },
      rows.map((row, index) =>
        h(
          `div.model-row${index === local.hot ? ".hot" : ""}`,
          { role: "option", "aria-selected": String(row.on), onclick: () => pickRow(row), onmouseenter: (event) => mark(event.currentTarget, index) },
          logo(brandOf(row.value || state.model)),
          h("div.texts", {}, h("div.name", {}, row.title), row.line ? h("div.line", {}, row.line) : null),
          row.on ? icon("check", "tick") : null,
        ),
      ),
    );
    show(h("div.pop.model-pop", {}, h("div.pop-head", {}, t("Model")), list, slider()));
    if (focus) list.focus();
  }

  function repaintPop() {
    if (local.pop === "models") paintModels(false);
    else if (local.pop === "palette") paintPalette(false);
    else if (local.pop?.startsWith("select:")) paintSelect(false);
  }

  function openModels() {
    if (local.pop === "models") return close();
    local.pop = "models";
    local.hot = Math.max(0, modelRows().findIndex((row) => row.on));
    paintModels();
    paintBar();
  }

  function selects() {
    return options.selects?.() || [];
  }

  function paintSelect(focus = true) {
    const spec = selects().find((each) => `select:${each.name}` === local.pop);
    if (!spec) return close();
    const choose = (choice) => {
      close();
      if (choice.value !== spec.value) spec.choose(choice.value);
      paintBar();
      textarea.focus();
    };
    const rows = spec.choices.map((choice, index) =>
      h(
        `div.mode-item${index === local.hot ? ".hot" : ""}`,
        { role: "option", "aria-selected": String(choice.value === spec.value), onclick: () => choose(choice), onmouseenter: (event) => mark(event.currentTarget, index) },
        h("div", {}, h("div.name", {}, choice.label), choice.description ? h("div.desc", {}, choice.description) : null),
        choice.value === spec.value ? icon("check", "tick") : null,
      ),
    );
    const list = h("div.mode-list", {
      role: "listbox",
      tabindex: -1,
      "aria-label": spec.label,
      onkeydown: (event) => {
        if (event.key === "ArrowDown" || event.key === "ArrowUp") local.hot = (local.hot + (event.key === "ArrowDown" ? 1 : -1) + rows.length) % rows.length;
        else if (event.key === "Enter" || event.key === " ") return (event.preventDefault(), choose(spec.choices[local.hot]));
        else if (event.key === "Escape") return (event.preventDefault(), close(), textarea.focus());
        else return;
        event.preventDefault();
        paintSelect();
      },
    }, rows);
    const footer = spec.footer
      ? h("div.select-foot", {}, h("button.link", { onclick: () => (close(), spec.footer.run()) }, spec.footer.label))
      : null;
    show(h("div.pop.select-pop", {}, h("div.pop-head", {}, spec.label), list, footer));
    if (focus) list.focus();
  }

  function openSelect(spec) {
    if (local.pop === `select:${spec.name}`) return close();
    local.pop = `select:${spec.name}`;
    local.hot = Math.max(0, spec.choices.findIndex((choice) => choice.value === spec.value));
    paintSelect();
    paintBar();
  }

  function insert(text) {
    const start = textarea.selectionStart ?? textarea.value.length;
    textarea.value = textarea.value.slice(0, start) + text + textarea.value.slice(textarea.selectionEnd ?? start);
    textarea.focus();
    textarea.setSelectionRange(start + text.length, start + text.length);
    grow();
    paintBar();
  }

  function mentionQuery() {
    const before = textarea.value.slice(0, textarea.selectionStart);
    const found = before.match(/(?:^|\s)([@#])([\w./-]*)$/);
    return found ? { sign: found[1], text: found[2] } : null;
  }

  let asking = 0;
  async function lookFiles() {
    const query = mentionQuery();
    if (query === null || (query.sign === "#" && !options.files)) {
      if (local.pop === "mention") close();
      return;
    }
    const ticket = ++asking;
    const found = query.sign === "@" ? agentsLike(query.text) : await options.files(query.text);
    if (ticket !== asking) return;
    local.files = found;
    local.hot = 0;
    local.pop = found.length ? "mention" : null;
    if (found.length) paintMentions(query.text);
    else (local.shown = null), replace(popHost);
  }

  function pick(path) {
    const { sign, text } = mentionQuery() ?? { sign: "#", text: "" };
    const start = textarea.selectionStart - text.length - 1;
    textarea.value = `${textarea.value.slice(0, start)}${sign}${path} ${textarea.value.slice(textarea.selectionStart)}`;
    const caret = start + path.length + 2;
    textarea.setSelectionRange(caret, caret);
    if (sign === "#" && !local.refs.includes(path)) local.refs.push(path);
    close();
    textarea.focus();
  }

  function paintMentions(query) {
    show(
      h(
        "div.pop.mentions",
        { role: "listbox" },
        local.files.map((path, index) => {
          const { base, dir } = split(path);
          const cut = base.toLowerCase().startsWith(query.toLowerCase()) ? query.length : 0;
          return h(
            `div.mention${index === local.hot ? ".hot" : ""}`,
            { role: "option", onmousedown: (event) => (event.preventDefault(), pick(path)) },
            icon(mentionQuery()?.sign === "@" ? "lines" : "file", "icon-l"),
            h("span.base", {}, cut ? h("b", {}, base.slice(0, cut)) : null, base.slice(cut)),
            h("span.dir", {}, dir ? `${dir}/` : ""),
          );
        }),
      ),
    );
  }

  function paintBar() {
    local.model = options.model?.() ?? local.model;
    local.effort = options.effort?.() || local.effort;
    const text = textarea.value.trim();
    const busy = running();
    const placeholder = busy ? t("Queue a message") : options.placeholder || t("Ask {}", brand.title);
    if (textarea.placeholder !== placeholder) textarea.placeholder = placeholder;
    box.classList.toggle("idle", !busy && !text && !local.images.length && !local.pop && !options.alwaysActive?.());
    box.classList.toggle("plan", local.mode === "plan");
    const chips = [
      ...(options.chips?.() || []),
      ...local.refs.map((path) =>
        h(
          "span.chip",
          {},
          icon("file"),
          h("span", {}, split(path).base),
          h("button", { "aria-label": t("Remove {}", path), onclick: () => ((local.refs = local.refs.filter((each) => each !== path)), paintBar()) }, icon("x")),
        ),
      ),
      ...local.images.map((url) =>
        h(
          "span.chip.shot",
          {},
          h("img", { src: url, alt: t("Attached image") }),
          h("button", { "aria-label": t("Remove the image"), onclick: () => ((local.images = local.images.filter((each) => each !== url)), paintBar()) }, icon("x")),
        ),
      ),
    ];
    replace(
      bar,
      h("button.icon-btn", { title: mention.title, "aria-label": mention.title, onclick: () => (insert(`${textarea.value && !/\s$/.test(textarea.value) ? " " : ""}${mention.sign}`), lookFiles()) }, icon("plus", "icon-l")),
      h(
        `button.icon-btn${local.pop === "palette" ? ".on" : ""}`,
        {
          title: t("Commands"),
          "aria-label": t("Commands"),
          "data-commands": "",
          onclick: () => {
            if (local.pop === "palette") return close();
            local.pop = "palette";
            local.filter = "";
            local.hot = 0;
            paintPalette();
            paintBar();
          },
        },
        icon("slash", "icon-l"),
      ),
      options.extra?.() || null,
      selects().map((spec) =>
        h(
          `button.pill-btn${local.pop === `select:${spec.name}` ? ".on" : ""}`,
          { title: spec.label, "aria-label": `${spec.label}: ${spec.choices.find((choice) => choice.value === spec.value)?.label || t("none|project")}`, "aria-haspopup": "listbox", onclick: () => openSelect(spec) },
          spec.icon ? icon(spec.icon) : null,
          h("span", {}, spec.choices.find((choice) => choice.value === spec.value)?.label || spec.empty || spec.label),
          icon("down", "caret"),
        ),
      ),
      h(
        `button.pill-btn.model-pill${local.pop === "models" ? ".on" : ""}`,
        { title: t("Model and effort"), "aria-haspopup": "listbox", "aria-label": t("Model {}, effort {}", modelLabel(local.model || state.model), effortOf().label()), onclick: openModels },
        logo(brandOf(local.model || state.model)),
        h("span", {}, modelLabel(local.model || state.model)),
        h("span.soft", {}, effortOf().label()),
      ),
      h("div.chip-row", {}, chips),
      h("span.grow"),
      busy && !sendable(text)
        ? h("button.send.stop", { title: t("Stop the agent"), "aria-label": t("Stop the agent"), onclick: () => options.onStop?.() }, h("span.square"))
        : h("button.send", { title: t("Send"), "aria-label": t("Send"), disabled: !sendable(text), onclick: send }, icon("arrowUp", "icon-l")),
    );
  }

  textarea.addEventListener("input", () => {
    grow();
    paintBar();
    lookFiles();
  });
  textarea.addEventListener("keydown", (event) => {
    if (local.pop === "mention") {
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        local.hot = (local.hot + (event.key === "ArrowDown" ? 1 : -1) + local.files.length) % local.files.length;
        paintMentions(mentionQuery()?.text ?? "");
        return;
      }
      if (event.key === "Enter" || event.key === "Tab") {
        event.preventDefault();
        pick(local.files[local.hot]);
        return;
      }
      if (event.key === "Escape") {
        event.preventDefault();
        close();
        return;
      }
    }
    if (event.key === "Escape" && local.pop) {
      event.preventDefault();
      close();
      return;
    }
    if ((event.key === "ArrowUp" || event.key === "ArrowDown") && !event.shiftKey && recall(event.key === "ArrowUp" ? 1 : -1)) {
      event.preventDefault();
      return;
    }
    if (event.key === "/" && !textarea.value) {
      event.preventDefault();
      local.pop = "palette";
      local.filter = "";
      local.hot = 0;
      paintPalette();
      paintBar();
      return;
    }
    if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
      event.preventDefault();
      send();
    }
  });
  const received = (event, transfer) => {
    const files = options.images ? imagesIn(transfer) : [];
    if (!files.length) return;
    event.preventDefault();
    attach(files);
  };
  textarea.addEventListener("paste", (event) => received(event, event.clipboardData));
  box.addEventListener("dragover", (event) => options.images && event.dataTransfer.types.includes("Files") && event.preventDefault());
  box.addEventListener("drop", (event) => received(event, event.dataTransfer));
  textarea.addEventListener("focus", paintBar);
  textarea.addEventListener("blur", () => setTimeout(paintBar, 120));
  document.addEventListener("mousedown", (event) => {
    if (local.pop && !element.contains(event.target)) close();
  });

  paintBar();
  return {
    element,
    textarea,
    refresh: paintBar,
    focus: () => textarea.focus(),
    setMode: (mode) => {
      local.mode = mode;
      paintBar();
    },
    keep: () => ({ text: textarea.value, refs: local.refs, images: local.images, start: textarea.selectionStart, end: textarea.selectionEnd }),
    take: (held) => {
      if (!held?.text && !held?.images?.length) return;
      textarea.value = held.text;
      local.images = held.images || [];
      local.refs = held.refs;
      textarea.setSelectionRange(held.start, held.end);
      grow();
      paintBar();
    },
    fill: (text) => {
      textarea.value = text;
      grow();
      paintBar();
      textarea.focus();
    },
  };
}

export async function filesOf(id, query) {
  const found = await attempt(() => api("GET", `/api/cards/${id}/files?q=${encodeURIComponent(query)}`));
  return found?.files || [];
}
