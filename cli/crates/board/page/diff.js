import { createChanges } from "./changes.js";
import { parse } from "./patch.js";

export { parse };

const columns = new WeakMap();

export function diffView(text, keep) {
  if (!parse(text).length) return null;
  let column = columns.get(keep);
  if (!column) {
    column = createChanges({ titled: false });
    columns.set(keep, column);
  }
  column.update({ diff: text });
  return column.element;
}
