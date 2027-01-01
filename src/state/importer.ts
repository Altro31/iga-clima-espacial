// Reúne el estado de la app. Llamar una sola vez, dentro del componente raíz.
import { createConnection } from "./connection";
import { createImports } from "./imports";
import { createLog } from "./log";
import { createQueue } from "./queue";
import { createSettings } from "./settings";
import { createSync } from "./sync";
import { createUpdates } from "./updates";

export function createImporter() {
  const log = createLog();
  const settings = createSettings(log);
  const queue = createQueue(settings, log);
  const connection = createConnection();
  const imports = createImports(queue, log);
  const sync = createSync(connection, queue, imports, log);
  const updates = createUpdates(log);
  return { log, settings, queue, connection, imports, sync, updates };
}
