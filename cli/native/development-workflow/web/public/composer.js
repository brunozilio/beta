import { h, icon, replace, split } from "./dom.js";
import { api, attempt, isSkill, modelLabel, state } from "./app.js";
import { brand } from "./brand.js";

const EFFORTS = [
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High" },
  { value: "xhigh", label: "Extra high" },
  { value: "max", label: "Max" },
];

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
  };
  const textarea = h("textarea", { rows: 1, placeholder: options.placeholder || `Ask ${brand.title}`, "aria-label": options.placeholder || `Ask ${brand.title}` });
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
    if (!text) return;
    const refs = [...local.refs];
    options.onSend({ text, refs, mode: local.mode, effort: local.effort, model: local.model });
    textarea.value = "";
    local.refs = [];
    grow();
    paintBar();
  }

  function runNow(text) {
    textarea.value = text;
    send();
  }

  function argumentsOf(name) {
    return state.menu?.arguments?.[name] || [];
  }

  function commands() {
    if (local.args) {
      const query = local.filter.toLowerCase();
      return argumentsOf(local.args)
        .map((each) => ({ group: `/${local.args}`, name: each.name, description: each.description, run: () => insert(`${each.name} `) }))
        .filter((each) => `${each.name} ${each.description || ""}`.toLowerCase().includes(query));
    }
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
        run: () => {
          if (!argumentsOf(entry.name).length) return runNow(`/${entry.name}`);
          textarea.value = `/${entry.name} `;
          grow();
          local.pop = "palette";
          local.args = entry.name;
          local.filter = "";
          local.hot = 0;
          setTimeout(() => paintPalette());
        },
      }));
    const actions = (options.actions?.() || []).map((action) => ({ group: "Actions", ...action }));
    const model = [
      { group: "Model", name: "Switch model", description: about(local.model || state.model).family, run: () => setTimeout(openModels) },
      { group: "Model", name: "Effort", slider: true, run: () => {} },
    ];
    const query = local.filter.toLowerCase();
    return [...actions, ...model, ...slash, ...skills].filter((each) => `${each.name} ${each.description || ""}`.toLowerCase().includes(query));
  }

  function paintPalette(focus = true) {
    const listed = commands();
    local.hot = Math.min(local.hot, Math.max(0, listed.length - 1));
    const filter = h("input.filter", {
      value: local.filter,
      placeholder: local.args ? `Choose for /${local.args}, or type your own...` : "Filter commands...",
      "aria-label": "Filter commands",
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
          const typedArgument = local.args && !chosen ? local.filter.trim() : "";
          close();
          if (typedArgument) insert(`${typedArgument} `);
          chosen?.run();
          return;
        } else if (event.key === "Escape") {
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
        rows.push(h("div.group", {}, group));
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
    show(h("div.pop.palette", {}, filter, h("div.list", {}, rows.length ? rows : h("div.none", {}, "No command matches."))));
    if (focus) {
      filter.focus();
      filter.setSelectionRange(filter.value.length, filter.value.length);
    }
  }

  const FAMILY = {
    opus: "For complex work and everyday tasks",
    fable: "Most capable for your hardest and longest-running tasks",
    sonnet: "Most efficient for simpler tasks",
    haiku: "Fastest for quick answers",
  };

  function about(id) {
    const name = modelLabel(id);
    const family = name.split(" ")[0].toLowerCase();
    return { family: name.split(" ")[0], line: FAMILY[family] ? `${name} · ${FAMILY[family]}` : name };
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
        "aria-label": "Effort",
        "aria-valuemin": 0,
        "aria-valuemax": EFFORTS.length - 1,
        "aria-valuenow": index,
        "aria-valuetext": effortOf().label,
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
            track.closest(".effort-row")?.querySelector(".soft")?.replaceChildren(`(${effortOf().label})`);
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
    return h("div.effort-row", {}, h("span", {}, "Effort ", h("span.soft", {}, `(${effortOf().label})`)), h("span.grow"), track);
  }

  function modelRows() {
    const chosen = local.model;
    const rows = [{ value: "", title: "Default (recommended)", line: about(state.model).line }];
    for (const id of state.models) rows.push({ value: id, title: about(id).family, line: about(id).line });
    if (chosen && !state.models.includes(chosen)) rows.push({ value: chosen, title: about(chosen).family, line: about(chosen).line });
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
        "aria-label": "Select a model",
        onkeydown: (event) => {
          if (event.key === "ArrowDown" || event.key === "ArrowUp") local.hot = (local.hot + (event.key === "ArrowDown" ? 1 : -1) + rows.length) % rows.length;
          else if (event.key === "Enter" || event.key === " ") return (event.preventDefault(), pickRow(rows[local.hot]));
          else if (event.key === "Escape") return (close(), textarea.focus());
          else return;
          event.preventDefault();
          paintModels();
        },
      },
      rows.map((row, index) =>
        h(
          `div.model-row${index === local.hot ? ".hot" : ""}`,
          { role: "option", "aria-selected": String(row.on), onclick: () => pickRow(row), onmouseenter: (event) => mark(event.currentTarget, index) },
          h("div.texts", {}, h("div.name", {}, row.title), h("div.line", {}, row.line)),
          row.on ? icon("check", "tick") : null,
        ),
      ),
    );
    show(h("div.pop.model-pop", {}, h("div.pop-head", {}, "Select a model"), list, slider()));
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
        else if (event.key === "Escape") return (close(), textarea.focus());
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
    const found = before.match(/(?:^|\s)@([\w./-]*)$/);
    return found ? found[1] : null;
  }

  let asking = 0;
  async function lookFiles() {
    const query = mentionQuery();
    if (query === null || !options.files) {
      if (local.pop === "mention") close();
      return;
    }
    const ticket = ++asking;
    const found = await options.files(query);
    if (ticket !== asking) return;
    local.files = found;
    local.hot = 0;
    local.pop = found.length ? "mention" : null;
    if (found.length) paintMentions(query);
    else (local.shown = null), replace(popHost);
  }

  function pick(path) {
    const query = mentionQuery() ?? "";
    const start = textarea.selectionStart - query.length - 1;
    textarea.value = `${textarea.value.slice(0, start)}@${path} ${textarea.value.slice(textarea.selectionStart)}`;
    const caret = start + path.length + 2;
    textarea.setSelectionRange(caret, caret);
    if (!local.refs.includes(path)) local.refs.push(path);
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
            icon("file", "icon-l"),
            h("span.base", {}, cut ? h("b", {}, base.slice(0, cut)) : null, base.slice(cut)),
            h("span.dir", {}, dir ? `${dir}/` : ""),
          );
        }),
      ),
    );
  }

  function paintBar() {
    const text = textarea.value.trim();
    const busy = running();
    const placeholder = busy ? "Queue another message..." : options.placeholder || `Ask ${brand.title}`;
    if (textarea.placeholder !== placeholder) textarea.placeholder = placeholder;
    box.classList.toggle("idle", !busy && !text && !local.pop && !options.alwaysActive?.());
    box.classList.toggle("plan", local.mode === "plan");
    const chips = [
      ...(options.chips?.() || []),
      ...local.refs.map((path) =>
        h(
          "span.chip",
          {},
          icon("file"),
          h("span", {}, split(path).base),
          h("button", { "aria-label": `Remove ${path}`, onclick: () => ((local.refs = local.refs.filter((each) => each !== path)), paintBar()) }, icon("x")),
        ),
      ),
    ];
    replace(
      bar,
      h("button.icon-btn", { title: "Mention a file", "aria-label": "Mention a file", onclick: () => insert(textarea.value && !/\s$/.test(textarea.value) ? " @" : "@") }, icon("plus", "icon-l")),
      h(
        `button.icon-btn${local.pop === "palette" ? ".on" : ""}`,
        {
          title: "Commands",
          "aria-label": "Commands",
          onclick: () => {
            if (local.pop === "palette") return close();
            local.pop = "palette";
            local.args = null;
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
          { title: spec.label, "aria-label": `${spec.label}: ${spec.choices.find((choice) => choice.value === spec.value)?.label || "none"}`, "aria-haspopup": "listbox", onclick: () => openSelect(spec) },
          spec.icon ? icon(spec.icon) : null,
          h("span", {}, spec.choices.find((choice) => choice.value === spec.value)?.label || spec.empty || spec.label),
          icon("down", "caret"),
        ),
      ),
      h(
        `button.pill-btn.model-pill${local.pop === "models" ? ".on" : ""}`,
        { title: "Model and effort", "aria-haspopup": "listbox", "aria-label": `Model ${modelLabel(local.model || state.model)}, effort ${effortOf().label}`, onclick: openModels },
        h("span", {}, modelLabel(local.model || state.model)),
        h("span.soft", {}, effortOf().label),
      ),
      h("div.chip-row", {}, chips),
      h("span.grow"),
      busy && !text
        ? h("button.send.stop", { title: "Stop the agent", "aria-label": "Stop the agent", onclick: () => options.onStop?.() }, h("span.square"))
        : h("button.send", { title: "Send", "aria-label": "Send", disabled: !text, onclick: send }, icon("arrowUp", "icon-l")),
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
        paintMentions(mentionQuery() ?? "");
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
      close();
      return;
    }
    if (event.key === "/" && !textarea.value) {
      event.preventDefault();
      local.pop = "palette";
      local.args = null;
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
