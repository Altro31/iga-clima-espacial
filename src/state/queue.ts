// La cola de envío y el día que se está previsualizando. Llamar dentro de un componente.
import { cleanup, effect, signal } from "nsh";
import { AlertDialog } from "nsh/base";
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

  const confirmRemove = async (file: string) => {
    const item = items().find((i) => i.file_name === file);
    const sent = item?.status === "uploaded" || item?.status === "duplicate";
    const { action } = await AlertDialog.show({
      title: `¿Quitar ${item?.date ?? file} de la cola?`,
      description: sent
        ? "Lo que ya está en la base de datos no se borra."
        : "Lo que falte por enviar se perderá de la cola. Para recuperarlo habrá que cargar el archivo otra vez.",
      actions: [
        { id: "cancel", label: "Cancelar", role: "cancel" },
        { id: "remove", label: "Quitar", role: "destructive" },
      ],
    });
    if (action !== "remove") return;
    if (selected() === file) selected.set(null);
    await api.remove(file);
    await refresh();
  };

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

  // En «Original» no se envía un día que ya tiene horas resumidas en la BD.
  const held = (item: api.QueueItem) => item.hourly && settings.value().resolution === "original";

  return {
    items,
    held,
    selected,
    refresh,
    empty: () => items().length === 0,
    pending: () =>
      items().filter(
        // La misma regla que `Queue::pending` en `core/`.
        (item) =>
          !held(item) &&
          (item.status === "pending" ||
            (item.status === "partial" && settings.value().resolution === "hour") ||
            (item.status === "error" && (settings.value().resolution === "hour" || item.inserted === 0))),
      ).length,
    currentPreview: () => (selected() ? preview() : null),
    toggle: (file: string) => selected.set(selected() === file ? null : file),
    saveCsv: (file: string) =>
      api.saveCsv(file).then((message) => {
        if (message) log.add("ok", message);
      }, log.fail),
    retry: (file: string) => api.retry(file).then(refresh, log.fail),
    remove: (file: string) => confirmRemove(file).catch(log.fail),
  };
}
