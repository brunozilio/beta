const LONGEST = 2_147_483_647;

export class Wakes {
  private timers = new Map<string, ReturnType<typeof setTimeout>>();

  arm(run: string, wake: number, fire: (run: string) => void): void {
    this.clear(run);
    const delay = Math.min(Math.max(0, wake - Date.now()), LONGEST);
    const timer = setTimeout(() => {
      this.timers.delete(run);
      if (Date.now() >= wake) fire(run);
      else this.arm(run, wake, fire);
    }, delay);
    this.timers.set(run, timer);
  }

  clear(run: string): void {
    const timer = this.timers.get(run);
    if (timer !== undefined) clearTimeout(timer);
    this.timers.delete(run);
  }

  clearAll(): void {
    for (const timer of this.timers.values()) clearTimeout(timer);
    this.timers.clear();
  }
}
