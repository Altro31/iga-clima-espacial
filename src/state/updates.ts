// Actualizaciones con nsh/updater. La app completa la pide el aviso propio de nsh
// (promptForUpdate); los paquetes OTA no tienen aviso en nsh: `ready` muestra el nuestro.
// Sin "updater" en nsh.json (ver README) no se encuentra nada. Llamar dentro de un componente.
import { cleanup, signal } from "nsh";
import { checkForPackage, downloadPackage, promptForUpdate, restartToPackage } from "nsh/updater";
import type { Log } from "./log";

const EVERY = 6 * 60 * 60 * 1000;

export function createUpdates(log: Log) {
  const ready = signal(false);

  const check = async () => {
    if (ready()) return;
    try {
      if (await checkForPackage()) {
        await downloadPackage();
        ready.set(true);
        return;
      }
    } catch (error) {
      console.warn("no se pudo buscar el paquete:", error); // p. ej. sin conexión: a la próxima
    }
    await promptForUpdate({ quiet: true }); // nunca falla
  };
  // La primera, con la app ya montada, como pide la guía de nsh.
  const first = setTimeout(() => void check(), 0);
  const timer = setInterval(() => void check(), EVERY);
  cleanup(() => {
    clearTimeout(first);
    clearInterval(timer);
  });

  const restart = () => void restartToPackage().catch(log.fail);

  return { ready, restart };
}
