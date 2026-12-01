/** UI request ordering only. Native still owns every permission and result. */
export class ResourceCommandGate {
  private active = false;
  private generation = 0n;
  get busy() {
    return this.active;
  }
  interrupt() {
    this.generation++;
  }
  async run(
    waitForRead: () => Promise<void>,
    work: () => Promise<unknown>,
    refresh: () => Promise<void>,
  ): Promise<"busy" | "interrupted" | "completed"> {
    if (this.active) return "busy";
    this.active = true;
    const issued = this.generation;
    try {
      await waitForRead();
      if (issued !== this.generation) return "interrupted";
      await work();
      await refresh();
      return issued === this.generation ? "completed" : "interrupted";
    } finally {
      this.active = false;
    }
  }
}
