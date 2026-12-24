class Element extends EventTarget {
  constructor(tag) {
    super();
    this.tagName = tag.toUpperCase();
    this.children = [];
    this.attributes = {};
    this.dataset = {};
    this.className = "";
    this.text = "";
    this.parentNode = null;
    this.style = { setProperty: (name, value) => (this.style[name] = value) };
  }

  get classList() {
    const names = () => this.className.split(" ").filter(Boolean);
    const set = (name, on) => (this.className = [...names().filter((each) => each !== name), ...(on ? [name] : [])].join(" "));
    return {
      add: (...added) => added.forEach((name) => set(name, true)),
      remove: (...gone) => gone.forEach((name) => set(name, false)),
      contains: (name) => names().includes(name),
      toggle: (name, on = !names().includes(name)) => set(name, on),
    };
  }

  closest(selector) {
    for (let at = this; at; at = at.parentNode) if (at.matches(selector)) return at;
    return null;
  }

  setAttribute(name, value) {
    this.attributes[name] = String(value);
    if (name === "id") this.id = String(value);
  }

  getAttribute(name) {
    return this.attributes[name] ?? null;
  }

  removeAttribute(name) {
    delete this.attributes[name];
  }

  hasAttribute(name) {
    return name in this.attributes;
  }

  toggleAttribute(name, on) {
    if (on) this.setAttribute(name, "");
    else this.removeAttribute(name);
  }

  cloneNode() {
    const copy = new Element(this.tagName);
    copy.className = this.className;
    copy.text = this.text;
    for (const [name, value] of Object.entries(this.attributes)) copy.setAttribute(name, value);
    copy.append(...this.children.map((each) => each.cloneNode()));
    return copy;
  }

  get innerHTML() {
    return this.markup || "";
  }

  set innerHTML(markup) {
    this.markup = markup;
    this.replaceChildren();
    this.append(new Element(markup.match(/^<([a-z]+)/)?.[1] || "span"));
    this.children[0].text = markup.replace(/<[^>]*>/g, "");
  }

  get childNodes() {
    return [...this.children];
  }

  get firstElementChild() {
    return this.children[0] || null;
  }

  get textContent() {
    return this.text + this.children.map((child) => child.textContent).join("");
  }

  set textContent(value) {
    this.replaceChildren();
    this.text = String(value);
  }

  append(...children) {
    for (const child of children) {
      child.remove();
      child.parentNode = this;
      this.children.push(child);
    }
  }

  prepend(child) {
    child.remove();
    child.parentNode = this;
    this.children.unshift(child);
  }

  replaceChildren() {
    for (const child of this.children) child.parentNode = null;
    this.children = [];
  }

  replaceWith(next) {
    const parent = this.parentNode;
    if (!parent) return;
    next.remove();
    parent.children = parent.children.map((child) => (child === this ? next : child));
    next.parentNode = parent;
    this.parentNode = null;
  }

  remove() {
    if (!this.parentNode) return;
    this.parentNode.children = this.parentNode.children.filter((child) => child !== this);
    this.parentNode = null;
  }

  contains(other) {
    for (let at = other; at; at = at.parentNode) if (at === this) return true;
    return false;
  }

  get isConnected() {
    return globalThis.document.body.contains(this);
  }

  matches(selector) {
    if (selector.startsWith("#")) return this.id === selector.slice(1);
    if (selector.startsWith("[")) return this.hasAttribute(selector.slice(1, -1));
    return selector.startsWith(".") && this.className.split(" ").includes(selector.slice(1));
  }

  querySelectorAll(selector) {
    return this.children.flatMap((child) => [...(child.matches(selector) ? [child] : []), ...child.querySelectorAll(selector)]);
  }

  querySelector(selector) {
    return this.querySelectorAll(selector)[0] || null;
  }

  click() {
    this.dispatchEvent(new Event("click"));
  }

  focus() {
    globalThis.document.activeElement = this;
  }

  scrollIntoView() {}

  getBoundingClientRect() {
    return { left: 100, right: 200, top: 300, bottom: 324, width: 100, height: 24 };
  }

  get offsetWidth() {
    return 240;
  }

  get clientWidth() {
    return 240;
  }

  get offsetHeight() {
    return 120;
  }
}

export class Watcher {
  static all = [];

  constructor(heard) {
    this.heard = heard;
    this.on = false;
    Watcher.all.push(this);
  }

  observe() {
    this.on = true;
  }

  disconnect() {
    this.on = false;
  }

  static changed() {
    for (const each of Watcher.all) if (each.on) each.heard();
  }
}

export function fakeDom() {
  const body = new Element("body");
  const text = (value) => Object.assign(new Element("#text"), { text: value });
  globalThis.Node = Element;
  globalThis.MutationObserver = Watcher;
  globalThis.window = Object.assign(new EventTarget(), { innerWidth: 1280, innerHeight: 800 });
  globalThis.document = { body, activeElement: body, createElement: (tag) => new Element(tag), createTextNode: text };
  return body;
}

export function element(tag = "button") {
  return new Element(tag);
}

export function press(target, key) {
  const event = new Event("keydown", { cancelable: true });
  event.key = key;
  target.dispatchEvent(event);
  return event;
}
