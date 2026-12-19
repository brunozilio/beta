import { createHash } from "node:crypto";

const KEPT = /^[A-Za-z0-9_-]$/;
const LONGEST = 200;

export function fileName(run: string): string {
  const bytes = new TextEncoder().encode(run);
  let encoded = "";
  for (const byte of bytes) {
    const letter = String.fromCharCode(byte);
    encoded += byte < 128 && KEPT.test(letter) ? letter : `%${byte.toString(16).toUpperCase().padStart(2, "0")}`;
  }
  if (encoded.length > LONGEST) encoded = `~${createHash("sha256").update(run).digest("hex")}`;
  return `${encoded}.jsonl`;
}
