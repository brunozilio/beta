import { AGENT } from "./agent.js";
import { attach, childFrames, onEvent, send, sendIn } from "./cdp.js";
import { clip, refuse } from "./results.js";

const RESTRICTED = /^(chrome|chrome-extension|edge|about|devtools|view-source|chrome-search):/i;
const MOST_TEXT = 100000;
const MOST_JS = 100000;

function hostOf(url) {
  try {
    return new URL(url).hostname;
  } catch {
    return "";
  }
}

function restricted(tab) {
  const url = tab.url || tab.pendingUrl || "";
  if (RESTRICTED.test(url) || hostOf(url) === "chromewebstore.google.com") {
    refuse(`Tab ${tab.id} shows ${url || "a browser page"}, which extensions cannot read or script. Navigate it to a web page first.`);
  }
}

const worlds = new Map();
const FRAME_REF = /^ref_f(\d+)_(\d+)$/;
const frameNumbers = new Map();
const MOST_FRAMES = 20;

onEvent((tabId, method, params) => {
  if (method === "Runtime.executionContextsCleared") worlds.delete(tabId);
  if (method === "Runtime.executionContextDestroyed" && worlds.get(tabId) === params.executionContextId) worlds.delete(tabId);
});

async function frameIdOf(tabId, frame) {
  if (frame) return frame.frameId;
  const { frameTree } = await send(tabId, "Page.getFrameTree");
  return frameTree.frame.id;
}

async function world(tabId, frame) {
  const key = frame ? frame.frameId : tabId;
  if (worlds.has(key)) return worlds.get(key);
  const frameId = await frameIdOf(tabId, frame);
  const made = await sendIn(tabId, frame?.sessionId, "Page.createIsolatedWorld", { frameId, worldName: "agent", grantUniveralAccess: true });
  worlds.set(key, made.executionContextId);
  return made.executionContextId;
}

async function evaluated(tabId, frame, expression) {
  for (let tries = 0; ; tries += 1) {
    const contextId = await world(tabId, frame);
    try {
      return await sendIn(tabId, frame?.sessionId, "Runtime.evaluate", { expression, contextId, returnByValue: true, awaitPromise: true });
    } catch (error) {
      worlds.delete(frame ? frame.frameId : tabId);
      if (tries > 0) throw error;
    }
  }
}

async function inFrame(tab, frame, name, args = []) {
  restricted(tab);
  await attach(tab.id);
  const expression = `${AGENT}\n;globalThis.__browserAgent.call(${JSON.stringify(name)}, ${JSON.stringify(args)})`;
  const answer = await evaluated(tab.id, frame, expression);
  if (answer?.exceptionDetails) refuse(`The page script failed: ${answer.exceptionDetails.exception?.description || answer.exceptionDetails.text}`);
  const found = answer?.result?.value;
  if (found && found.error) refuse(found.error);
  return found?.value;
}

export function inPage(tab, name, args = []) {
  return inFrame(tab, null, name, args);
}

function numberOf(tabId, frame) {
  if (!frameNumbers.has(tabId)) frameNumbers.set(tabId, new Map());
  const numbers = frameNumbers.get(tabId);
  if (!numbers.has(frame.frameId)) numbers.set(frame.frameId, numbers.size + 1);
  return numbers.get(frame.frameId);
}

function flatten(tree, found = []) {
  for (const child of tree.childFrames || []) {
    found.push({ frame: child.frame, parentId: tree.frame.id });
    flatten(child, found);
  }
  return found;
}

async function framesOfDocument(tabId, sessionId, rootParent) {
  const { frameTree } = await sendIn(tabId, sessionId, "Page.getFrameTree");
  const root = frameTree.frame.id;
  return flatten(frameTree).map(({ frame, parentId }) => ({
    frameId: frame.id,
    url: frame.url,
    sessionId,
    ownerSession: sessionId,
    parentId: parentId === root ? rootParent : parentId,
  }));
}

async function allFrames(tab) {
  await attach(tab.id);
  const remote = childFrames(tab.id);
  const remoteIds = new Set(remote.map((frame) => frame.frameId));
  const found = [];
  const documents = [{ sessionId: undefined, parentId: null }, ...remote.map((frame) => ({ sessionId: frame.sessionId, parentId: frame.frameId }))];
  for (const frame of remote) {
    const parent = remote.find((each) => each.sessionId === frame.parent);
    found.push({ frameId: frame.frameId, url: frame.url, sessionId: frame.sessionId, ownerSession: frame.parent || undefined, parentId: parent ? parent.frameId : null });
  }
  for (const document of documents) {
    const local = await framesOfDocument(tab.id, document.sessionId, document.parentId).catch(() => []);
    found.push(...local.filter((frame) => !remoteIds.has(frame.frameId)));
  }
  return found;
}

function frameRef(number, ref) {
  return String(ref).replace(/^ref_(\d+)$/, `ref_f${number}_$1`);
}

function frameRefs(number, line) {
  return line.replace(/\[ref_(\d+)\]/g, `[ref_f${number}_$1]`);
}

async function located(tab, ref) {
  const match = FRAME_REF.exec(String(ref || ""));
  if (!match) return { frame: null, ref };
  const number = Number(match[1]);
  const frameId = Array.from(frameNumbers.get(tab.id) || []).find(([, each]) => each === number)?.[0];
  const frame = (await allFrames(tab)).find((each) => each.frameId === frameId);
  if (!frame) refuse(`Element ${ref} was in a frame that is gone. Call read_page or find again for fresh references.`);
  return { frame, ref: `ref_${match[2]}` };
}

const OWNER_BOX = `function () {
  const rect = this.getBoundingClientRect();
  const style = getComputedStyle(this);
  const x = rect.left + parseFloat(style.borderLeftWidth) + parseFloat(style.paddingLeft);
  const y = rect.top + parseFloat(style.borderTopWidth) + parseFloat(style.paddingTop);
  const shown = rect.width > 1 && rect.height > 1 && style.visibility !== "hidden" && style.display !== "none";
  return { x, y, shown };
}`;

async function ownerBox(tabId, frame) {
  const session = frame.ownerSession;
  const owner = await sendIn(tabId, session, "DOM.getFrameOwner", { frameId: frame.frameId });
  const { object } = await sendIn(tabId, session, "DOM.resolveNode", { backendNodeId: owner.backendNodeId });
  const { result } = await sendIn(tabId, session, "Runtime.callFunctionOn", { objectId: object.objectId, functionDeclaration: OWNER_BOX, returnByValue: true });
  await sendIn(tabId, session, "Runtime.releaseObject", { objectId: object.objectId }).catch(() => {});
  return result.value;
}

async function placeOf(tabId, frame, frames) {
  const box = await ownerBox(tabId, frame);
  const parent = frame.parentId && frames.find((each) => each.frameId === frame.parentId);
  if (!parent) return box;
  const above = await placeOf(tabId, parent, frames);
  return { x: box.x + above.x, y: box.y + above.y, shown: box.shown && above.shown };
}

async function shownFrames(tab) {
  const frames = await allFrames(tab);
  const shown = [];
  for (const frame of frames) {
    if (shown.length >= MOST_FRAMES) break;
    const place = await placeOf(tab.id, frame, frames).catch(() => null);
    if (place?.shown) shown.push(frame);
  }
  return shown;
}

async function frameTrees(tab, options) {
  const lines = [];
  for (const frame of await shownFrames(tab)) {
    const tree = await inFrame(tab, frame, "readTree", [options]).catch(() => null);
    if (!tree?.lines.length) continue;
    const number = numberOf(tab.id, frame);
    lines.push(`iframe "${frame.url}"`, ...tree.lines.map((line) => ` ${frameRefs(number, line)}`));
  }
  return lines;
}

async function treeLines(tab, options) {
  const { frame, ref } = await located(tab, options.refId);
  if (frame) {
    const tree = await inFrame(tab, frame, "readTree", [{ ...options, refId: ref }]);
    const number = numberOf(tab.id, frame);
    return tree.lines.map((line) => frameRefs(number, line));
  }
  const tree = await inPage(tab, "readTree", [options]);
  if (options.refId) return tree.lines;
  return [...tree.lines, ...(await frameTrees(tab, options))];
}

async function onRef(tab, name, ref, rest = []) {
  const { frame, ref: local } = await located(tab, ref);
  const value = await inFrame(tab, frame, name, [local, ...rest]);
  if (!frame || !value || !Number.isFinite(value.x)) return value;
  const place = await placeOf(tab.id, frame, await allFrames(tab));
  return { ...value, x: value.x + place.x, y: value.y + place.y };
}

export async function readPage(tab, input) {
  const options = {
    filter: input.filter === "interactive" ? "interactive" : "all",
    depth: Number.isFinite(Number(input.depth)) ? Math.max(1, Number(input.depth)) : 15,
    refId: input.ref_id || null,
  };
  const lines = await treeLines(tab, options);
  const most = Number.isFinite(Number(input.max_chars)) ? Math.max(1000, Number(input.max_chars)) : 50000;
  const body = lines.join("\n");
  if (!body) {
    return options.filter === "interactive"
      ? "No interactive elements found on the page. Take a screenshot to see its content, or read_page without the filter."
      : "The page has no readable elements. It may still be loading, or draw its content on a canvas; take a screenshot to see it.";
  }
  if (body.length <= most) return body;
  const cut = body.lastIndexOf("\n", most);
  const kept = body.slice(0, cut > 0 ? cut : most);
  return `${kept}\n\n[Output truncated at ${kept.length} of ${body.length} characters. Pass a larger max_chars, or use depth or ref_id to focus on part of the page.]`;
}

export async function candidates(tab) {
  const found = await inPage(tab, "candidates", []);
  for (const frame of await shownFrames(tab)) {
    const inside = await inFrame(tab, frame, "candidates", []).catch(() => null);
    if (!inside) continue;
    const number = numberOf(tab.id, frame);
    const where = `iframe ${new URL(frame.url).host}`;
    for (const each of inside.candidates) {
      found.candidates.push({ ...each, ref: frameRef(number, each.ref), context: each.context ? `${where} › ${each.context}` : where });
    }
  }
  return found;
}

export async function pageText(tab) {
  const found = await inPage(tab, "pageText", []);
  let body = found.text;
  if (body.length > MOST_TEXT) {
    body = `${body.slice(0, MOST_TEXT)}\n\n[Text truncated at ${MOST_TEXT} of ${found.text.length} characters. Use read_page or find to reach a specific part.]`;
  }
  return `Title: ${found.title}\nURL: ${found.url}\nSource element: <${found.source}>\n---\n${body || "(no text on this page)"}`;
}

export async function formInput(tab, ref, value) {
  if (!ref) refuse("`ref` is required: an element reference from read_page or find.");
  if (value === undefined) refuse("`value` is required.");
  return onRef(tab, "formInput", ref, [value]);
}

export async function refPoint(tab, ref) {
  return onRef(tab, "refPoint", ref);
}

export async function scrollTo(tab, ref) {
  return onRef(tab, "scrollTo", ref);
}

export async function putFiles(tab, target, files) {
  if (!target.ref) return inPage(tab, "putFiles", [target, files]);
  const { frame, ref } = await located(tab, target.ref);
  return inFrame(tab, frame, "putFiles", [{ ...target, ref }, files]);
}

export async function javascript(tab, code, contextId) {
  if (!code || !String(code).trim()) refuse("`text` is required: the JavaScript to run.");
  restricted(tab);
  const answer = await send(tab.id, "Runtime.evaluate", {
    expression: String(code),
    ...(contextId === undefined ? {} : { contextId }),
    replMode: true,
    awaitPromise: true,
    returnByValue: true,
    userGesture: true,
    includeCommandLineAPI: true,
    generatePreview: true,
  });
  if (answer.exceptionDetails) {
    const details = answer.exceptionDetails;
    const description = details.exception?.description || details.exception?.value || details.text;
    return { error: `Error: ${description}` };
  }
  return { value: clip(shown(answer.result), MOST_JS), ...structured(answer.result) };
}

function structured(result) {
  if (!result || result.type === "undefined" || !("value" in result)) return { json: null };
  const text = JSON.stringify(result.value) ?? "null";
  if (text.length > MOST_JS) return { json: null, tooLarge: true };
  return { json: JSON.parse(text) };
}

function shown(result) {
  if (!result) return "undefined";
  if (result.type === "undefined") return "undefined";
  if (result.unserializableValue) return result.unserializableValue;
  if (result.subtype === "node") return result.description || "[DOM node]";
  if ("value" in result) {
    if (typeof result.value === "string") return result.value;
    const json = JSON.stringify(result.value, null, 2);
    if (json !== undefined && !(json === "{}" && result.description && result.description !== "Object")) return json;
  }
  return result.description || String(result.value);
}
