// Entrada de archivos a la cola y avisos de los rechazados.
import { signal } from "nsh";
import * as api from "../api";
import { acceptedText } from "../lib/format";
import type { Log } from "./log";
import type { Queue } from "./queue";

export type Notice = api.Rejected & { id: number };

export function createImports(queue: Queue, log: Log) {
  const rejected = signal<Notice[]>([]);
  let nextId = 0;

  const add = async (source: Promise<api.EnqueueReport | null>) => {
    try {
      const report = await source;
      if (!report) return;
      for (const accepted of report.accepted) log.add(accepted.error_count ? "warn" : "info", acceptedText(accepted));
      rejected.update((current) => [...report.rejected.map((entry) => ({ ...entry, id: nextId++ })), ...current]);
      report.rejected.forEach((entry) => log.add("err", `${entry.name}: ${entry.reason}`));
      await queue.refresh();
    } catch (error) {
      log.fail(error);
    }
  };

  return {
    rejected,
    pick: () => add(api.pickAndEnqueue()),
    enqueue: (uris: string[]) => add(api.enqueueUris(uris)),
    dismiss: () => rejected.set([]),
  };
}
