import { markdown } from "./md.js";

export const PAPER = { width: 794, height: 1123 };
const TURNS = /((?:page-)?break-(?:before|after))\s*:\s*(?:page|always)/gi;
const LOOK = `:root{--turn:column;color-scheme:light}
html{height:1123px;overflow:hidden;background:#fff}
body{box-sizing:border-box;height:979px;margin:72px 64px;columns:666px 1;column-width:666px;column-count:auto;column-gap:128px;column-fill:auto;transform:translateX(calc(var(--page,0) * -794px));font:15px/1.6 ui-sans-serif,system-ui,-apple-system,"Segoe UI",Roboto,sans-serif;color:#1c1c1c;overflow-wrap:break-word}
h1,h2,h3,h4{line-height:1.25;break-after:avoid;text-wrap:balance}h1{margin:0 0 20px;font-size:30px}h2{margin:32px 0 10px;font-size:20px}h3{margin:24px 0 8px;font-size:16px}p,ul,ol{margin:0 0 12px}
table{width:100%;margin:0 0 16px;border-collapse:collapse}th,td{padding:8px 10px;border-bottom:1px solid #ddd;text-align:left;vertical-align:top}tr,img,svg,figure,pre,blockquote{break-inside:avoid}img,svg{max-width:100%;max-height:979px}
@page{size:A4;margin:19mm 17mm}
@media print{:root{--turn:page}html,body{height:auto;margin:0;columns:auto;column-width:auto;overflow:visible;transform:none}}`;

export function paperOf(name, text, page = 0) {
  const own = name.endsWith(".md") ? markdown(text) : String(text).replace(TURNS, (_, way) => `${way.replace(/^page-/i, "")}:var(--turn)`);
  return `<style>${LOOK}</style><style>:root{--page:${page}}</style>${own}`;
}
