const SHAPE = (code, reserved = []) => {
  const OPENERS = "([{";
  const CLOSERS = ")]}";
  const CONTINUES = /[,([{=+\-*/%&|^!?:<>.]$/;
  const LEADS = /^[.,)\]}?:+\-*/%&|^=<>]/;
  const KEYWORDS = /^(const|let|var|if|for|while|do|return|throw|function|async\s+function|class|try|switch|break|continue|import|export|\})\b/;
  const bounds = [];
  let depth = 0;
  let begun = 0;
  let at = 0;
  const skipString = (quote) => {
    at += 1;
    while (at < code.length && code[at] !== quote) {
      if (code[at] === "\\") at += 1;
      else if (quote === "`" && code[at] === "$" && code[at + 1] === "{") {
        let inner = 1;
        at += 2;
        while (at < code.length && inner > 0) {
          if (code[at] === "{") inner += 1;
          else if (code[at] === "}") inner -= 1;
          else if (code[at] === "'" || code[at] === '"' || code[at] === "`") skipString(code[at]);
          if (inner > 0) at += 1;
        }
      }
      at += 1;
    }
  };
  const close = (end) => {
    const text = code.slice(begun, end);
    if (text.trim() !== "") bounds.push([begun, end]);
    begun = end + 1;
  };
  while (at < code.length) {
    const char = code[at];
    if (char === "/" && code[at + 1] === "/") {
      while (at < code.length && code[at] !== "\n") at += 1;
      continue;
    }
    if (char === "/" && code[at + 1] === "*") {
      at = code.indexOf("*/", at + 2);
      at = at < 0 ? code.length : at + 2;
      continue;
    }
    if (char === "'" || char === '"' || char === "`") skipString(char);
    else if (OPENERS.includes(char)) depth += 1;
    else if (CLOSERS.includes(char)) {
      depth -= 1;
      if (depth === 0 && char === "}") {
        const head = code.slice(begun, at).trimStart();
        const after = code.slice(at + 1).trimStart();
        if (/^(if|for|while|function|async\s+function|class|try|switch)\b/.test(head) && !/^(else|catch|finally)\b/.test(after) && !LEADS.test(after)) close(at + 1);
      }
    } else if (depth === 0 && char === ";") close(at);
    else if (depth === 0 && char === "\n") {
      const before = code.slice(begun, at).trimEnd();
      const after = code.slice(at + 1).trimStart();
      if (before !== "" && !CONTINUES.test(before) && !LEADS.test(after) && !/^=>/.test(after)) close(at);
    }
    at += 1;
  }
  close(code.length);
  const declarators = (text) => {
    const parts = [];
    let level = 0;
    let from = 0;
    let quote = null;
    for (let index = 0; index < text.length; index += 1) {
      const char = text[index];
      if (quote !== null) {
        if (char === "\\") index += 1;
        else if (char === quote) quote = null;
      } else if (char === "'" || char === '"' || char === "`") quote = char;
      else if (OPENERS.includes(char)) level += 1;
      else if (CLOSERS.includes(char)) level -= 1;
      else if (char === "," && level === 0) {
        parts.push(text.slice(from, index));
        from = index + 1;
      }
    }
    parts.push(text.slice(from));
    return parts;
  };
  const shaped = bounds.map(([from, to], index) => {
    const lead = code.slice(from, to).match(/^\s*/)[0];
    const text = code.slice(from, to);
    const body = text.trim();
    const kept = body.replace(/^(const|let|var)\s+/, "");
    const left = kept.split(/=(?!=|>)/)[0];
    const names = kept === body ? [] : (left.match(/[A-Za-z_$][\w$]*(?!\s*:)/g) ?? []);
    const declaredName = /^(?:async\s+)?(?:function\s*\*?|class)\s+([A-Za-z_$][\w$]*)/.exec(body);
    const taken = names.concat(declaredName ? [declaredName[1]] : []).find((name) => reserved.includes(name));
    if (taken !== undefined) {
      throw new SyntaxError("the name " + taken + " is a global of the script and cannot be declared; use another name");
    }
    if (kept !== body) {
      const fresh = !/^var\s/.test(body);
      const filled = declarators(kept.replace(/;$/, "")).map((part) => {
        const name = part.trim();
        if (!/^[A-Za-z_$][\w$]*$/.test(name)) return part;
        return fresh ? name + " = undefined" : name + " = typeof " + name + ' === "undefined" ? undefined : ' + name;
      }).join(",");
      const assigned = filled.trimStart().startsWith("{") ? "(" + filled + ")" : filled;
      return lead + ";" + assigned;
    }
    const declared = /^(async\s+)?function\s*\*?\s*([A-Za-z_$][\w$]*)/.exec(body) ?? /^class\s+([A-Za-z_$][\w$]*)/.exec(body);
    if (declared) {
      const name = declared[2] ?? declared[1];
      return lead + ";globalThis[" + JSON.stringify(name) + "] = " + body.replace(/;$/, "");
    }
    const last = index === bounds.length - 1;
    if (last && !KEYWORDS.test(body)) return lead + "return (" + body.replace(/;$/, "") + "\n)";
    return text;
  });
  let out = "";
  let from = 0;
  bounds.forEach(([start, end], index) => {
    out += code.slice(from, start) + shaped[index];
    from = end;
  });
  return out + code.slice(from);
};
