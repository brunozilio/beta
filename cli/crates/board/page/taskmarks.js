const PATHS = {
  flask: '<path d="M6.2 1.8h3.6M6.8 1.8v4.4L3.2 12.4a1.2 1.2 0 0 0 1 1.8h7.6a1.2 1.2 0 0 0 1-1.8L9.2 6.2V1.8"/>',
  clock: '<circle cx="8" cy="8" r="6.3"/><path d="M8 4.6V8l2.3 1.4"/>',
  token: '<circle cx="8" cy="8" r="6.3"/><path d="M8 5.4v5.2M5.4 8h5.2"/>',
  eye: '<path d="M1.5 8s2.4-4.5 6.5-4.5S14.5 8 14.5 8s-2.4 4.5-6.5 4.5S1.5 8 1.5 8z"/><circle cx="8" cy="8" r="2"/>',
  pull: '<circle cx="4.2" cy="3.8" r="1.6"/><circle cx="4.2" cy="12.2" r="1.6"/><circle cx="11.8" cy="12.2" r="1.6"/><path d="M4.2 5.4v5.2M11.8 10.6V7.2a2 2 0 0 0-2-2H8M9.6 3.6L8 5.2l1.6 1.6"/>',
  merged: '<circle cx="4.2" cy="3.8" r="1.6"/><circle cx="4.2" cy="12.2" r="1.6"/><circle cx="11.8" cy="8.4" r="1.6"/><path d="M4.2 5.4v5.2M4.2 5.4c0 2 1.8 3 6 3"/>',
  check: '<path d="M3.2 8.4l3 3 6.6-7"/>',
  doc: '<path d="M4 1.8h5.2L12 4.6v9.6H4zM9 1.8v3h3"/>',
  box: '<rect x="2.4" y="2.4" width="11.2" height="11.2" rx="3.4"/>',
  done: '<circle cx="8" cy="8" r="6.6" fill="currentColor" stroke="none"/><path d="M5.1 8.3l2 2 3.9-4.3" stroke="var(--bg-panel)" stroke-width="1.7"/>',
  plus: '<path d="M8 3.2v9.6M3.2 8h9.6"/>',
  grip: '<path d="M6 4v.1M10 4v.1M6 8v.1M10 8v.1M6 12v.1M10 12v.1" stroke-width="1.8"/>',
  wait: '<rect x="2.4" y="2.4" width="11.2" height="11.2" rx="3.4"/><path d="M6.5 6.1v3.8M9.5 6.1v3.8"/>',
};

export function mark(name, size = 16) {
  const holder = document.createElement("span");
  holder.innerHTML = `<svg class="glyph" width="${size}" height="${size}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${PATHS[name] || ""}</svg>`;
  return holder.firstElementChild;
}
