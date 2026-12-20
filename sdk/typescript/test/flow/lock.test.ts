import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { hostname, tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { ConflictError } from "../../src/flow/index";
import { acquire, release, system } from "../../src/flow/journals/lock";
import type { Disk } from "../../src/flow/journals/lock";
import { NAME } from "../../src/brand";

type Operation = "rename" | "unlink" | "rmdir" | "list" | "read";

function staged(at: Operation, call: number, meanwhile: () => void, pid = 4242): Disk {
  let calls = 0;
  const before = (operation: Operation) => {
    if (operation !== at) return;
    calls += 1;
    if (calls === call) meanwhile();
  };
  return {
    ...system,
    pid,
    alive: (asked) => asked === pid || system.alive(asked),
    rename: (from, to) => {
      before("rename");
      system.rename(from, to);
    },
    unlink: (path) => {
      before("unlink");
      system.unlink(path);
    },
    rmdir: (path) => {
      before("rmdir");
      system.rmdir(path);
    },
    list: (path) => {
      before("list");
      return system.list(path);
    },
    read: (path) => {
      before("read");
      return system.read(path);
    },
  };
}

function scene(work: (lock: string, dir: string) => void): void {
  const dir = mkdtempSync(join(tmpdir(), `${NAME}-lock-`));
  try {
    work(join(dir, "run.jsonl.lock"), dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

function dead(lock: string): void {
  mkdirSync(lock);
  writeFileSync(join(lock, "dead"), JSON.stringify({ host: hostname(), pid: 999999999, token: "dead" }));
}

function owner(lock: string): string {
  const names = readdirSync(lock);
  assert.equal(names.length, 1, `the lock holds ${names.join(", ")}`);
  return (JSON.parse(readFileSync(join(lock, names[0]), "utf8")) as { token: string }).token;
}

function conflict(work: () => unknown): void {
  try {
    work();
  } catch (error) {
    assert.ok(error instanceof ConflictError, String(error));
    return;
  }
  assert.fail("the contender took a lock another one holds");
}

test("of two contenders that judge one stale lock, the one that removes it second finds it gone, starts over and is told the lock is held", () => {
  scene((lock, dir) => {
    dead(lock);
    let first = "";
    conflict(() =>
      acquire(
        lock,
        "run",
        staged("unlink", 2, () => (first = acquire(lock, "run"))),
      ),
    );
    assert.equal(owner(lock), first);
    release(lock, first);
    assert.deepEqual(readdirSync(dir), []);
  });
});

test("a contender whose stale lock was taken over, released and taken fresh meanwhile never removes the fresh lock", () => {
  scene((lock) => {
    dead(lock);
    let fresh = "";
    const meanwhile = () => {
      release(lock, acquire(lock, "run"));
      fresh = acquire(lock, "run");
    };
    conflict(() => acquire(lock, "run", staged("unlink", 2, meanwhile)));
    assert.equal(owner(lock), fresh);
    release(lock, fresh);
  });
});

test("a contender that judged a lock between its holder's listing and reading never removes the holder that came next", () => {
  scene((lock) => {
    const gone = acquire(lock, "run");
    let fresh = "";
    const meanwhile = () => {
      release(lock, gone);
      fresh = acquire(lock, "run");
    };
    conflict(() => acquire(lock, "run", staged("read", 1, meanwhile)));
    assert.equal(owner(lock), fresh);
    release(lock, fresh);
  });
});

test("of two contenders that take a lock freed from a stale holder at once, only one wins and the other is told the lock is held", () => {
  scene((lock) => {
    dead(lock);
    let first = "";
    conflict(() =>
      acquire(
        lock,
        "run",
        staged("rename", 2, () => (first = acquire(lock, "run"))),
      ),
    );
    assert.equal(owner(lock), first);
    release(lock, first);
  });
});

test("a contender whose holder releases while it judges takes the lock on its next round", () => {
  scene((lock) => {
    const leaving = acquire(lock, "run");
    const disk = staged("list", 1, () => release(lock, leaving));
    const taken = acquire(lock, "run", disk);
    assert.equal(owner(lock), taken);
    release(lock, taken, disk);
  });
});

test("a release that meets a new holder between removing its owner and its folder leaves the new holder's lock in place", () => {
  scene((lock) => {
    const leaving = acquire(lock, "run");
    let next = "";
    release(
      lock,
      leaving,
      staged("rmdir", 1, () => (next = acquire(lock, "run"))),
    );
    assert.equal(owner(lock), next);
    release(lock, next);
  });
});

test("a lock folder left empty, and a folder a contender prepared before it died, never keep the lock from being taken", () => {
  scene((lock, dir) => {
    mkdirSync(lock);
    mkdirSync(`${lock}.prepared`);
    writeFileSync(join(`${lock}.prepared`, "prepared"), JSON.stringify({ host: hostname(), pid: 999999999, token: "prepared" }));
    const taken = acquire(lock, "run");
    assert.equal(owner(lock), taken);
    release(lock, taken);
    assert.deepEqual(readdirSync(dir), ["run.jsonl.lock.prepared"]);
  });
});

test("a contender that keeps losing every round to others gives up with a conflict that says to try again", () => {
  scene((lock) => {
    let held = "";
    const disk: Disk = {
      ...system,
      rename: (from, to) => {
        if (held === "") held = acquire(lock, "run", { ...system, alive: () => false });
        system.rename(from, to);
      },
      list: (path) => {
        const names = system.list(path);
        system.unlink(join(path, held));
        held = "";
        return names;
      },
      alive: () => false,
    };
    assert.throws(() => acquire(lock, "run", disk), /keep taking its lock; try the append again/);
  });
});

function left(lock: string, thread: number): void {
  mkdirSync(lock);
  writeFileSync(join(lock, "left"), JSON.stringify({ host: hostname(), pid: process.pid, thread, token: "left" }));
}

test("a lock this process left behind without releasing it is taken over by this process", () => {
  scene((lock) => {
    left(lock, system.thread);
    const taken = acquire(lock, "run");
    assert.equal(owner(lock), taken);
    release(lock, taken);
  });
});

test("a lock this process holds is never taken over by this process", () => {
  scene((lock) => {
    const held = acquire(lock, "run");
    conflict(() => acquire(lock, "run"));
    assert.equal(owner(lock), held);
    release(lock, held);
  });
});

test("a lock another thread of this process holds is never taken over", () => {
  scene((lock) => {
    left(lock, system.thread + 1);
    conflict(() => acquire(lock, "run"));
    assert.equal(owner(lock), "left");
  });
});
