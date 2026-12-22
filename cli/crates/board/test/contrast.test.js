import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { HUES } from "../page/cardview.js";

const css = (name) => readFileSync(new URL(`../page/${name}.css`, import.meta.url), "utf8");
const tokensOf = (block) => Object.fromEntries([...block.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map(([, name, value]) => [name, value]));
const [dark, light] = [/:root \{([^}]*)\}/, /\[data-theme="light"\] \{([^}]*)\}/].map((block) => tokensOf(css("styles").match(block)[1]));
const themes = { dark, light: { ...dark, ...light } };

function colour(theme, name) {
  const value = themes[theme][name];
  const named = value.match(/^var\((--[\w-]+)\)$/);
  if (named) return colour(theme, named[1]);
  if (value.startsWith("#")) return [1, 3, 5].map((at) => parseInt(value.slice(at, at + 2), 16));
  return value.match(/[\d.]+/g).map(Number);
}

const over = ([r, g, b, a = 1], under) => [r, g, b].map((part, at) => part * a + under[at] * (1 - a));
const linear = (part) => (part / 255 <= 0.04045 ? part / 255 / 12.92 : ((part / 255 + 0.055) / 1.055) ** 2.4);
const luminance = (rgb) => 0.2126 * linear(rgb[0]) + 0.7152 * linear(rgb[1]) + 0.0722 * linear(rgb[2]);

function contrast(text, ground) {
  const [low, high] = [luminance(text), luminance(ground)].sort((a, b) => a - b);
  return (high + 0.05) / (low + 0.05);
}

function painted(hue, saturation, light) {
  const reach = (saturation / 100) * Math.min(light / 100, 1 - light / 100);
  return [0, 8, 4].map((at) => {
    const step = (at + hue / 30) % 12;
    return 255 * (light / 100 - reach * Math.max(-1, Math.min(step - 3, 9 - step, 1)));
  });
}

for (const theme of ["dark", "light"]) {
  test(`what was travelled of the stages' line stands out from what is ahead, still in sight, in the ${theme} theme`, () => {
    const sheet = css("task");
    const line = (name) => colour(theme, sheet.match(new RegExp(`--line-${name}: var\\((--[\\w-]+)\\)`))[1]);
    const panel = colour(theme, "--bg-panel");
    const [done, ahead] = [line("done"), over(line("ahead"), panel)];
    assert.ok(contrast(done, panel) >= 4.5);
    assert.ok(contrast(ahead, panel) >= 1.4);
    assert.ok(contrast(done, ahead) >= 3);
    assert.match(sheet, /forced-colors: active\) \{\s*\.task-stages \{ --line-done: CanvasText; --line-ahead: GrayText; \}/);
  });

  test(`an unread count reads on its own tint in the ${theme} theme`, () => {
    const text = colour(theme, "--unread");
    const tint = Number(css("inbox").match(/\.side-item\.unread \.side-count \{[^}]*var\(--unread\) (\d+)%/)[1]) / 100;
    for (const ground of ["--bg-panel", "--bg-page", "--bg-selected"]) assert.ok(contrast(text, over([...text, tint], colour(theme, ground))) >= 4.5, ground);
  });

  test(`code reads inside the stronger highlight of a changed word in the ${theme} theme`, () => {
    const rule = css("timeline").match(/\.snip \.mark \{([^}]*)\}/)[1];
    const mixes = [...rule.matchAll(/--tok-[\w-]+: color-mix\(in srgb, var\((--syn-[\w-]+)\) (\d+)%, var\(--text\)\)/g)];
    assert.equal(mixes.length, 9);
    for (const [, name, share] of mixes) {
      const text = over([...colour(theme, name), Number(share) / 100], colour(theme, "--text"));
      for (const side of ["add", "del"]) for (const ground of ["--bg-card", "--bg-panel"]) {
        const line = over(colour(theme, `--${side}-bg`), colour(theme, ground));
        assert.ok(contrast(text, over(colour(theme, `--${side}-bg-strong`), line)) >= 4.5, `${name} ${side} ${ground}`);
      }
    }
  });

  test(`a function's name reads on added and removed lines in the ${theme} theme`, () => {
    for (const line of ["--diff-add-bg", "--diff-del-bg"]) for (const ground of ["--bg-card", "--bg-panel"]) assert.ok(contrast(colour(theme, "--syn-fn"), over(colour(theme, line), colour(theme, ground))) >= 4.5, `${line} ${ground}`);
  });

  test(`a deactivated person's name is quiet and still reads in the ${theme} theme`, () => {
    const rules = css("users").match(/\.us-row\.off[^{]*\{[^}]*\}/g);
    assert.ok(rules.filter((rule) => rule.includes("opacity")).every((rule) => /^\.us-row\.off \.us-face \{/.test(rule)));
    assert.ok(rules.some((rule) => rule.startsWith(".us-row.off .set-line > .set-two strong") && rule.includes("var(--text-3)")));
    assert.ok(contrast(colour(theme, "--text-3"), colour(theme, "--bg-card")) >= 4.5);
  });

  test(`the keyboard's outline stands out on every ground and a focused field still reads in the ${theme} theme`, () => {
    for (const ground of ["--bg-page", "--bg-panel", "--bg-card", "--bg-float", "--bg-selected"]) assert.ok(contrast(over(colour(theme, "--focus"), colour(theme, ground)), colour(theme, ground)) >= 3, ground);
    for (const text of ["--text", "--text-3"]) assert.ok(contrast(colour(theme, text), colour(theme, "--bg-selected")) >= 4.5, text);
  });

  test(`a squad's initial reads on every colour a squad may take in the ${theme} theme`, () => {
    const rule = css("styles").match(theme === "dark" ? /^\.avatar \{([^}]*)\}/m : /^\[data-theme="light"\] \.avatar \{([^}]*)\}/m)[1];
    const [ground, text] = [...rule.matchAll(/hsl\(var\(--hue, 220\) (\d+)% (\d+)%\)/g)].map((found) => found.slice(1).map(Number));
    for (const hue of HUES) assert.ok(contrast(painted(hue, ...text), painted(hue, ...ground)) >= 4.5, String(hue));
  });
}
