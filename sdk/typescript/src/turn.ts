import type { Json, Outcome, SessionEvent, Turn as TurnApi } from "./types";

export class Turn implements TurnApi {
  private queue: SessionEvent[] = [];
  private waiters: ((next: IteratorResult<SessionEvent>) => void)[] = [];
  private finished = false;
  private outcome: Promise<Outcome>;

  constructor(
    answer: Promise<Json>,
    private stop: () => void,
  ) {
    this.outcome = answer.then(
      (value) => {
        this.finish();
        return value as unknown as Outcome;
      },
      (error: unknown) => {
        this.finish();
        throw error;
      },
    );
  }

  push(event: SessionEvent): void {
    const waiter = this.waiters.shift();
    if (waiter !== undefined) waiter({ value: event, done: false });
    else this.queue.push(event);
  }

  cancel(): void {
    this.stop();
  }

  then<A = Outcome, B = never>(
    resolved?: ((value: Outcome) => A | PromiseLike<A>) | null,
    rejected?: ((reason: unknown) => B | PromiseLike<B>) | null,
  ): Promise<A | B> {
    return this.outcome.then(resolved, rejected);
  }

  [Symbol.asyncIterator](): AsyncIterator<SessionEvent> {
    return {
      next: () => {
        const event = this.queue.shift();
        if (event !== undefined) return Promise.resolve({ value: event, done: false });
        if (this.finished) return Promise.resolve({ value: undefined, done: true });
        return new Promise((resolve) => this.waiters.push(resolve));
      },
    };
  }

  private finish(): void {
    this.finished = true;
    for (const waiter of this.waiters.splice(0)) waiter({ value: undefined, done: true });
  }
}
