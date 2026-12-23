const PATHS = {
  doc: '<path d="M4 1.8h5.2L12 4.6v9.6H4zM9 1.8v3h3"/>',
  pencil: '<path d="M2.5 13.5l.6-3 7.6-7.6 2.4 2.4-7.6 7.6-3 .6z"/>',
  added: '<rect x="2.4" y="2.4" width="11.2" height="11.2" rx="3.2"/><path d="M8 5.6v4.8M5.6 8h4.8"/>',
  terminal: '<path d="M3 4.5L6.5 8 3 11.5M8.5 12H13"/>',
  search: '<circle cx="7" cy="7" r="4.4"/><path d="M10.3 10.3l3.2 3.2"/>',
  out: '<path d="M5 11l6-6M6 5h5v5"/>',
  list: '<path d="M6.5 4h7M6.5 8h7M6.5 12h7"/><path d="M2.6 4h.8M2.6 8h.8M2.6 12h.8" stroke-width="1.8"/>',
  todo: '<rect x="2.4" y="2.4" width="11.2" height="11.2" rx="3.4"/><path d="M5.4 8.2l1.8 1.8 3.6-3.9"/>',
  spark: '<path d="M8 2v12M2.8 5l10.4 6M13.2 5L2.8 11"/>',
  tool: '<path d="M10.2 2.2a3.3 3.3 0 0 0-3.9 4.4L2.4 10.5a1.5 1.5 0 0 0 2.1 2.1l3.9-3.9a3.3 3.3 0 0 0 4.4-3.9l-2 2-1.9-.5-.5-1.9z"/>',
  agent: '<path d="M8 2.6v1.6M5.2 13.6v-.8a2.8 2.8 0 0 1 5.6 0v.8"/><rect x="4.2" y="4.2" width="7.6" height="5.4" rx="2"/><path d="M6.7 6.9v.1M9.3 6.9v.1"/>',
  help: '<circle cx="8" cy="8" r="6.3"/><path d="M6.2 6.3a1.9 1.9 0 0 1 3.7.6c0 1.3-1.9 1.6-1.9 2.8M8 11.7v.1"/>',
  shield: '<path d="M8 1.8l5 1.9v4c0 3.2-2.2 5.4-5 6.5-2.8-1.1-5-3.3-5-6.5v-4z"/>',
  message: '<path d="M2.4 4.6a1.8 1.8 0 0 1 1.8-1.8h7.6a1.8 1.8 0 0 1 1.8 1.8v4.6a1.8 1.8 0 0 1-1.8 1.8H7.4l-3 2.4V11h-.2a1.8 1.8 0 0 1-1.8-1.8z"/>',
  memory: '<path d="M4.4 2.2h7.2a.8.8 0 0 1 .8.8v10.8L8 10.9l-4.4 2.9V3a.8.8 0 0 1 .8-.8z"/>',
  branch: '<circle cx="4.4" cy="3.6" r="1.6"/><circle cx="4.4" cy="12.4" r="1.6"/><circle cx="11.6" cy="5.4" r="1.6"/><path d="M4.4 5.2v5.6M11.6 7c0 2.6-3 2.8-7.2 3.4"/>',
  info: '<circle cx="8" cy="8" r="6.3"/><path d="M8 7.4v3.8M8 4.9v.1"/>',
  check: '<path d="M3.2 8.4l3 3 6.6-7"/>',
  cross: '<path d="M4 4l8 8M12 4l-8 8"/>',
  fail: '<circle cx="8" cy="8" r="6.3"/><path d="M5.9 5.9l4.2 4.2M10.1 5.9l-4.2 4.2"/>',
  wait: '<rect x="2.4" y="2.4" width="11.2" height="11.2" rx="3.4"/><path d="M6.5 6.1v3.8M9.5 6.1v3.8"/>',
  box: '<rect x="2.4" y="2.4" width="11.2" height="11.2" rx="3.4"/>',
  done: '<circle cx="8" cy="8" r="6.6" fill="currentColor" stroke="none"/><path d="M5.1 8.3l2 2 3.9-4.3" stroke="var(--bg-panel)" stroke-width="1.7"/>',
  radio: '<circle cx="8" cy="8" r="5.6"/>',
  picked: '<circle cx="8" cy="8" r="5.6"/><circle cx="8" cy="8" r="2.6" fill="currentColor" stroke="none"/>',
  copy: '<rect x="5.5" y="5.5" width="8" height="8" rx="2"/><path d="M10.5 5.5V4A1.5 1.5 0 0 0 9 2.5H4A1.5 1.5 0 0 0 2.5 4v5A1.5 1.5 0 0 0 4 10.5h1.5"/>',
  chevron: '<path d="M4.5 6.2L8 9.7l3.5-3.5"/>',
  unfold: '<path d="M5 6l3-3 3 3M5 10l3 3 3-3"/>',
  undo: '<path d="M5.5 3.2l-3 3 3 3M2.5 6.2h6.7a4 4 0 0 1 0 8H6"/>',
  think: '<path d="M8 2.2a4.2 4.2 0 0 0-2.4 7.65c.5.36.8.9.8 1.5v.25h3.2v-.25c0-.6.3-1.14.8-1.5A4.2 4.2 0 0 0 8 2.2z"/><path d="M6.6 13.8h2.8"/>',
  up: '<path d="M8 12.5v-9M4.5 7L8 3.5 11.5 7"/>',
  down: '<path d="M8 3.5v9M4.5 9L8 12.5 11.5 9"/>',
  pause: '<path d="M5.8 3.8v8.4M10.2 3.8v8.4"/>',
  play: '<path d="M5.2 3.6v8.8L12 8 5.2 3.6z"/>',
  camera: '<path d="M2.3 5.7a1.4 1.4 0 0 1 1.4-1.4h1.6l1-1.5h3.4l1 1.5h1.6a1.4 1.4 0 0 1 1.4 1.4v5.6a1.4 1.4 0 0 1-1.4 1.4H3.7a1.4 1.4 0 0 1-1.4-1.4V5.7z"/><circle cx="8" cy="8.4" r="2.2"/>',
  expand: '<path d="M9.6 2.8h3.6v3.6M6.4 13.2H2.8V9.6M13 3L9.2 6.8M3 13l3.8-3.8"/>',
};

export function glyph(name, size = 16) {
  const holder = document.createElement("span");
  holder.innerHTML = `<svg class="glyph" width="${size}" height="${size}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${PATHS[name]}</svg>`;
  return holder.firstElementChild;
}

export function working() {
  const grid = document.createElement("span");
  grid.className = "grid9";
  grid.setAttribute("aria-hidden", "true");
  for (let at = 0; at < 9; at++) grid.append(document.createElement("i"));
  return grid;
}
