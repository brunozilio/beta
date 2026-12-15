import { h, icon, replace, split } from "./dom.js";
import { api, attempt, modelLabel, state } from "./app.js";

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
  const textarea = h("textarea", { rows: 1, placeholder: options.placeholder || "Ask Beta", "aria-label": options.placeholder || "Ask Beta" });
  const popHost = h("div");
  const bar = h("div.composer-bar");
  const box = h("div.composer.idle", {}, textarea, bar);
  const element = h("div.inner", {}, popHost, box);

  const grow = () => {
    textarea.style.height = "auto";
    textarea.style.height = `${Math.min(textarea.scrollHeight, 240)}px`;
  };

  const close = () => {
    local.pop = null;
    replace(popHost);
    paintBar();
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

  function commands() {
    const skills = state.skills.map((skill) => ({
      group: "Flow skills",
      name: `/${skill.name}`,
      description: skill.description,
      run: () => insert(`/${skill.name} `),
    }));
    const actions = (options.actions?.() || []).map((action) => ({ group: "Actions", ...action }));
    const query = local.filter.toLowerCase();
    return [...actions, ...skills].filter((each) => `${each.name} ${each.description || ""}`.toLowerCase().includes(query));
  }

  function paintPalette(focus = true) {
    const listed = commands();
    local.hot = Math.min(local.hot, Math.max(0, listed.length - 1));
    const filter = h("input.filter", {
      value: local.filter,
      placeholder: "Filter commands...",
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
          close();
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
      rows.push(
        h(
          `div.cmd${index === local.hot ? ".hot" : ""}`,
          {
            onclick: () => {
              close();
              each.run();
            },
            onmouseenter: () => (local.hot = index),
          },
          h("span.cname", {}, each.label || each.name),
          h("span.cdesc", {}, each.description || ""),
          each.icon ? icon(each.icon, "icon-l") : null,
        ),
      );
    });
    replace(popHost, h("div.pop.palette", {}, filter, h("div.list", {}, rows.length ? rows : h("div.none", {}, "No command matches."))));
    if (focus) {
      filter.focus();
      filter.setSelectionRange(filter.value.length, filter.value.length);
    }
  }

  function selects() {
    const models = state.models.map((id) => ({ value: id, label: modelLabel(id), description: id === state.model ? "Default" : "" }));
    if (local.model && !state.models.includes(local.model)) models.push({ value: local.model, label: modelLabel(local.model) });
    return [
      ...(options.selects?.() || []),
      {
        name: "model",
        label: "Model",
        value: local.model || state.model,
        choices: models,
        choose: (value) => {
          local.model = value === state.model ? "" : value;
          options.onModel?.(local.model);
        },
      },
      {
        name: "effort",
        label: "Effort",
        value: local.effort,
        choices: EFFORTS,
        choose: (value) => {
          local.effort = value;
          options.onEffort?.(value);
        },
      },
    ];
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
        { role: "option", "aria-selected": String(choice.value === spec.value), onclick: () => choose(choice), onmouseenter: () => ((local.hot = index), paintSelect(false)) },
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
    replace(popHost, h("div.pop.select-pop", {}, h("div.pop-head", {}, spec.label), list));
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
    else replace(popHost);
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
    replace(
      popHost,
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
    const placeholder = busy ? "Queue another message..." : options.placeholder || "Ask Beta";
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
