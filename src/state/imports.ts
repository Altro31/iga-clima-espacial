// Entrada de archivos a la cola y avisos de los rechazados.
import { signal } from "nsh";
import * as api from "../api";
import { acceptedText } from "../lib/format";
import type { Log } from "./log";
import type { Queue } from "./queue";

export type Notice = api.Rejected & { id: number };
export type Imports = ReturnType<typeof createImports>;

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

  // Lo que leyó la carpeta vigilada: un mismo aviso no se repite, y se retira si el archivo ya sirve.
  const watched = ({ accepted, rejected: failed }: api.EnqueueReport) => {
    const current = rejected();
    const ok = accepted.map((entry) => entry.file_name);
    const fresh = failed.filter((entry) => !current.some((n) => n.name === entry.name && n.reason === entry.reason));
    const replaced = [...ok, ...fresh.map((entry) => entry.name)];
    const kept = current.filter((n) => !replaced.includes(n.name));
    if (!fresh.length && kept.length === current.length) return;
    rejected.set([...fresh.map((entry) => ({ ...entry, id: nextId++ })), ...kept]);
    fresh.forEach((entry) => log.add("err", `${entry.name}: ${entry.reason}`));
  };

  return {
    rejected,
    watched,
    pick: () => add(api.pickAndEnqueue()),
    enqueue: (uris: string[]) => add(api.enqueueUris(uris)),
    dismiss: () => rejected.set([]),
  };
}
