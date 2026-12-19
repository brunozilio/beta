import { accessSync, constants } from "node:fs";
import { delimiter, join } from "node:path";
import { NAME, VARIABLE } from "./brand";
import { EngineError } from "./errors";
import type { EngineOptions } from "./types";

function runnable(path: string): boolean {
  try {
    accessSync(path, constants.X_OK);
    return true;
  } catch {
    return false;
  }
}

export function onPath(program: string, path: string | undefined, found = runnable): string | undefined {
  const folders = (path ?? "").split(delimiter).filter((folder) => folder.length > 0);
  return folders.map((folder) => join(folder, program)).find((candidate) => found(candidate));
}

export function binary(options: Pick<EngineOptions, "binary">, env = process.env, platform = `${process.platform}-${process.arch}`): string {
  if (options.binary !== undefined) return options.binary;
  const chosen = env[`${VARIABLE}_BINARY`];
  if (chosen !== undefined && chosen.length > 0) return chosen;
  const name = `@${NAME}/sdk-${platform}`;
  try {
    return require.resolve(`${name}/bin/${NAME}-engine`);
  } catch {
    const installed = onPath(`${NAME}-engine`, env.PATH);
    if (installed !== undefined) return installed;
    throw new EngineError(
      `no engine for ${platform}: install ${name}, run make compile in the engine's repository to put ${NAME}-engine on the PATH, set ${VARIABLE}_BINARY to a ${NAME}-engine program, or pass binary`,
    );
  }
}
