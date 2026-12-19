import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { test } from "node:test";
import { NAME, VARIABLE, VERSION } from "../src/brand";
import { binary, onPath } from "../src/binary";

const root = join(__dirname, "..", "..", "..", "..");

test("the engine is the one given, then the variable's, then the platform package's", () => {
  assert.equal(binary({ binary: "/given" }, {}), "/given");
  assert.equal(binary({}, { [`${VARIABLE}_BINARY`]: "/chosen" }), "/chosen");
  assert.throws(() => binary({}, {}, "plan9-mips"), new RegExp(`@${NAME}/sdk-plan9-mips`));
});

test("without a platform package the engine is the first runnable one on the PATH, found without a shell", () => {
  const folder = mkdtempSync(join(tmpdir(), "sdk-path-"));
  try {
    const empty = join(folder, "empty");
    const bin = join(folder, "bin");
    mkdirSync(empty);
    mkdirSync(bin);
    const program = join(bin, `${NAME}-engine`);
    writeFileSync(program, "#!/bin/sh\n");
    chmodSync(program, 0o644);
    const path = ["", empty, bin].join(delimiter);
    assert.equal(onPath(`${NAME}-engine`, path), undefined);
    assert.throws(() => binary({}, { PATH: path }, "plan9-mips"), /make compile/);
    chmodSync(program, 0o755);
    assert.equal(onPath(`${NAME}-engine`, path), program);
    assert.equal(binary({}, { PATH: path }, "plan9-mips"), program);
    assert.equal(onPath(`${NAME}-engine`, undefined), undefined);
    assert.equal(
      onPath("engine", `a${delimiter}b`, (candidate) => candidate === join("b", "engine")),
      join("b", "engine"),
    );
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("the npm script packs the SDK and one package per engine built, named after the brand, and the SDK asks a registry for nothing", () => {
  const folder = mkdtempSync(join(tmpdir(), "sdk-npm-"));
  try {
    const engines = join(folder, "engines");
    mkdirSync(join(engines, "linux-arm64"), { recursive: true });
    writeFileSync(join(engines, "linux-arm64", `${NAME}-engine`), "#!/bin/sh\n");
    const out = join(folder, "npm");
    execFileSync("sh", [join(root, "scripts", "npm.sh"), engines, out], { encoding: "utf8" });
    const platform = JSON.parse(readFileSync(join(out, "sdk-linux-arm64", "package.json"), "utf8"));
    assert.equal(platform.name, `@${NAME}/sdk-linux-arm64`);
    assert.deepEqual([platform.os, platform.cpu, platform.version], [["linux"], ["arm64"], VERSION]);
    assert.equal(statSync(join(out, "sdk-linux-arm64", "bin", `${NAME}-engine`)).mode & 0o111, 0o111);
    const sdk = JSON.parse(readFileSync(join(out, "sdk", "package.json"), "utf8"));
    assert.equal(sdk.name, `@${NAME}/sdk`);
    assert.equal(sdk.version, VERSION);
    for (const kind of ["dependencies", "optionalDependencies", "peerDependencies", "bundledDependencies", "scripts"]) {
      assert.equal(sdk[kind], undefined, `the packed SDK must name no package npm would fetch from a registry (${kind})`);
    }
    assert.equal(platform.scripts, undefined);
    assert.equal(platform.dependencies, undefined);
    assert.ok(readFileSync(join(out, "sdk", "dist", "src", "brand.js"), "utf8").includes(NAME));
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("building starts from an empty dist, so a compiled test whose source was deleted never runs again", () => {
  const folder = mkdtempSync(join(tmpdir(), "sdk-clean-"));
  try {
    const scripts = JSON.parse(readFileSync(join(__dirname, "..", "..", "package.json"), "utf8")).scripts as Record<string, string>;
    assert.match(scripts.build, /^npm run clean && /);
    assert.match(scripts.test, /^npm run build && /);
    const program = /^node -e "(.*)"$/.exec(scripts.clean)?.[1] ?? "";
    assert.notEqual(program, "", scripts.clean);
    mkdirSync(join(folder, "dist", "test"), { recursive: true });
    writeFileSync(join(folder, "dist", "test", "gone.test.js"), "throw new Error('stale');\n");
    execFileSync(process.execPath, ["-e", program], { encoding: "utf8", cwd: folder });
    assert.deepEqual(readdirSync(folder), []);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});
