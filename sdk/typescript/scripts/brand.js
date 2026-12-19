const { mkdirSync, readFileSync, writeFileSync } = require("node:fs");
const { join } = require("node:path");

const toml = readFileSync(join(__dirname, "..", "..", "..", "brand.toml"), "utf8");
const found = /^name = "([a-z][a-z0-9-]{0,31})"$/m.exec(toml);
if (found === null) {
  process.stderr.write('brand.toml names no program; give it name = "<name>" in lowercase letters, digits and hyphens\n');
  process.exit(1);
}
const name = found[1];
const cargo = readFileSync(join(__dirname, "..", "..", "..", "Cargo.toml"), "utf8");
const release = /\[workspace\.package\][^[]*?^version = "([^"]+)"$/m.exec(cargo);
const version = release === null ? "0.0.0" : release[1];
const variable = name.toUpperCase().replace(/-/g, "_");
writeFileSync(
  join(__dirname, "..", "src", "brand.ts"),
  `export const NAME = "${name}";\nexport const VARIABLE = "${variable}";\nexport const VERSION = "${version}";\n`,
);

const link = join(__dirname, "..", "dist", "link");
mkdirSync(link, { recursive: true });
const linked = { name: `@${name}/sdk`, version, private: true, main: "index.js", types: "index.d.ts" };
writeFileSync(join(link, "package.json"), `${JSON.stringify(linked, null, 2)}\n`);
writeFileSync(join(link, "index.js"), 'module.exports = require("../src/index.js");\n');
writeFileSync(join(link, "index.d.ts"), 'export * from "../src/index";\n');
