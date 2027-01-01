// Actualizaciones: paquete OTA, app completa, fallos y repeticiones.
import { expect, test } from "nsh/test";
import { start } from "./helpers";

const READY = "Hay una actualización lista.";
const SIX_HOURS = 6 * 60 * 60 * 1000;

const updater = (overrides: Record<string, unknown>) => ({
  "nsh/updater": {
    checkForPackage: async () => null,
    downloadPackage: async () => {},
    restartToPackage: async () => {},
    promptForUpdate: async () => {},
    ...overrides,
  },
});

test("si no se puede reiniciar, queda en el registro", async () => {
  const app = await start({
    modules: updater({
      checkForPackage: async () => ({ version: "0.2.0", build: 2 }),
      restartToPackage: async () => {
        throw new Error("no se pudo reiniciar");
      },
    }),
  });
  await app.waitFor(READY);
  await app.press("Reiniciar");
  await app.waitFor("text:/no se pudo reiniciar/");
});

for (const [when, broken] of [
  ["buscar", "checkForPackage"],
  ["descargar", "downloadPackage"],
]) {
  test(`si falla al ${when} el paquete, no se anuncia y se mira la app completa`, async () => {
    let asked = false;
    const app = await start({
      modules: updater({
        checkForPackage: async () => ({ version: "0.2.0", build: 2 }),
        [broken]: async () => {
          throw new Error("sin conexión");
        },
        promptForUpdate: async () => void (asked = true),
      }),
    });
    await app.waitUntil(() => asked);
    expect(app.shows(READY)).toBe(false);
  });
}

test("se vuelve a buscar cada seis horas hasta que hay una lista", async () => {
  let checks = 0;
  let pending: { version: string; build: number } | null = null;
  const app = await start({
    clock: {},
    modules: updater({ checkForPackage: async () => (checks++, pending) }),
  });
  await app.wait(10);
  await app.waitUntil(() => checks === 1);
  await app.clock!.fastForward(SIX_HOURS);
  await app.waitUntil(() => checks === 2);
  pending = { version: "0.2.0", build: 2 };
  await app.clock!.fastForward(SIX_HOURS);
  await app.waitFor(READY);
  await app.clock!.fastForward(SIX_HOURS);
  await app.wait(10);
  expect(checks).toBe(3);
});
