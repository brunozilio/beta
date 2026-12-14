const { readFileSync, writeFileSync } = require("node:fs");
const { join } = require("node:path");

const toml = readFileSync(join(__dirname, "..", "..", "..", "brand.toml"), "utf8");
const found = /^name = "([a-z][a-z0-9-]{0,31})"$/m.exec(toml);
if (found === null) {
  process.stderr.write("brand.toml names no program; give it name = \"<name>\" in lowercase letters, digits and hyphens\n");
  process.exit(1);
}
const name = found[1];
const cargo = readFileSync(join(__dirname, "..", "..", "..", "Cargo.toml"), "utf8");
const release = /\[workspace\.package\][^[]*?^version = "([^"]+)"$/m.exec(cargo);
const version = release === null ? "0.0.0" : release[1];
const variable = name.toUpperCase().replace(/-/g, "_");
writeFileSync(join(__dirname, "..", "src", "brand.ts"), `export const NAME = "${name}";\nexport const VARIABLE = "${variable}";\nexport const VERSION = "${version}";\n`);
