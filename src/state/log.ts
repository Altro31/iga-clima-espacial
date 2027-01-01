// Registro de actividad de la sesión.
import { signal } from "nsh";
import { errorText } from "../lib/format";

export type LogKind = "ok" | "warn" | "err" | "info";
export type LogEntry = { id: number; t: string; kind: LogKind; msg: string };
export type Log = ReturnType<typeof createLog>;

export function createLog() {
  const entries = signal<LogEntry[]>([]);
  let nextId = 0;
  const add = (kind: LogKind, msg: string) =>
    entries.update((current) => {
      const t = new Date().toLocaleTimeString("es", { hour12: false });
      return [{ id: nextId++, t, kind, msg }, ...current].slice(0, 200);
    });
  const fail = (error: unknown) => add("err", errorText(error));
  return { entries, add, fail };
}
