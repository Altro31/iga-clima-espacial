// Envío a la base de datos: manual y pasada de fondo. Llamar dentro de un componente.
import { cleanup, signal } from "nsh";
import * as api from "../api";
import { errorText } from "../lib/format";
import type { Connection } from "./connection";
import type { Imports } from "./imports";
import type { Log } from "./log";
import type { Queue } from "./queue";

export type Sync = ReturnType<typeof createSync>;

export function createSync(connection: Connection, queue: Queue, imports: Imports, log: Log) {
  const busy = signal(false);
  const unreadableFolder = signal<string | null>(null);

  // Pasada de fondo: carpeta vigilada, estado de la BD y subida automática.
  let timer: ReturnType<typeof setTimeout>;
  let alive = true;
  const loop = async () => {
    try {
      const { online, error, changed, files, watch_unavailable } = await api.tick();
      connection.report(online, error);
      if (watch_unavailable && watch_unavailable !== unreadableFolder())
        log.add("err", `No se puede leer la carpeta vigilada: ${watch_unavailable}`);
      unreadableFolder.set(watch_unavailable);
      imports.watched(files);
      if (changed) await queue.refresh();
    } catch (error) {
      log.fail(error);
    }
    if (alive) timer = setTimeout(loop, 30_000);
  };
  void loop();
  cleanup(() => {
    alive = false;
    clearTimeout(timer);
  });

  const flush = async () => {
    busy.set(true);
    try {
      const report = await api.flush();
      log.add(
        "ok",
        report.uploaded.length
          ? `Enviado: ${report.rows_inserted} filas nuevas en ${report.uploaded.length} archivo(s)`
          : "No había nada nuevo que enviar",
      );
      report.failed.forEach(([file, message]) => log.add("err", `${file}: ${message}`));
    } catch (error) {
      log.fail(error);
      connection.report(false, errorText(error));
    }
    busy.set(false);
    await queue.refresh();
  };

  return { busy, flush, unreadableFolder };
}
