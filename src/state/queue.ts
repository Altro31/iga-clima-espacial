// La cola de envío y el día que se está previsualizando. Llamar dentro de un componente.
import { cleanup, effect, signal } from "nsh";
import * as api from "../api";
import type { Log } from "./log";
import type { SettingsStore } from "./settings";

export type Queue = ReturnType<typeof createQueue>;

export function createQueue(settings: SettingsStore, log: Log) {
  const items = signal<api.QueueItem[]>([]);
  const selected = signal<string | null>(null);
  const preview = signal<api.Preview | null>(null);

  const refresh = () => api.list().then((next) => items.set(next), log.fail);
  refresh();

  effect(() => {
    const file = selected();
    items();
    settings.value();
    if (!file) return;
    let stale = false;
    cleanup(() => (stale = true));
    api.preview(file).then((next) => {
      if (!stale) preview.set(next);
    }, log.fail);
  });

  return {
    items,
    selected,
    refresh,
    empty: () => items().length === 0,
    pending: () =>
      items().filter(
        (item) => item.status === "pending" || (item.status === "partial" && settings.value().resolution === "hour"),
      ).length,
    currentPreview: () => (selected() ? preview() : null),
    toggle: (file: string) => selected.set(selected() === file ? null : file),
    saveCsv: (file: string) =>
      api.saveCsv(file).then((message) => {
        if (message) log.add("ok", message);
      }, log.fail),
    retry: (file: string) => api.retry(file).then(refresh, log.fail),
    remove: (file: string) => {
      if (selected() === file) selected.set(null);
      return api.remove(file).then(refresh, log.fail);
    },
  };
}
