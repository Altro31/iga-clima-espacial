// Envío manual y automático y estado de la conexión.
import { expect, test } from "nsh/test";
import { csv, idle, item, manual, newStation, phone, start } from "./helpers";

const DOWN = "Sin conexión a la base de datos";
const report = (uploaded: string[] = [], failed: [string, string][] = [], rows_inserted = 0) => ({ uploaded, failed, rows_inserted });

test("con el envío automático, lo cargado sale solo en la siguiente pasada", async () => {
  const station = newStation();
  const app = await start({ platform: "android", clock: {} });
  app.onPick(() => [csv(station, "2021-10-16 00:00:00")]);
  await app.press("Examinar archivos");
  await app.waitFor("label:Vista previa de 2021-10-16, Pendiente");
  await app.clock!.fastForward(30_000);
  await app.waitFor("label:Vista previa de 2021-10-16, Subido", { timeout: 10_000 });
});

test("sin envío automático, las pasadas no envían nada", async () => {
  const app = await phone(() => [csv(newStation(), "2021-10-16 00:00:00")], { clock: {} });
  await app.press("Examinar archivos");
  await app.waitFor("label:Vista previa de 2021-10-16, Pendiente");
  await app.clock!.fastForward(30_000);
  await app.wait(500);
  expect(app.shows("label:Vista previa de 2021-10-16, Pendiente")).toBe(true);
});

test("mientras envía, el botón lo dice y no se puede pulsar otra vez", async () => {
  let finish: (value: unknown) => void = () => {};
  const app = await manual({
    modules: {
      "iga-native": {
        "Importer.list": async () => [item()],
        "Importer.flush": () => new Promise((resolve) => (finish = resolve)),
      },
    },
  });
  await app.press("Enviar pendientes (1)");
  await app.waitFor("Enviando…");
  expect(app.enabled("label:Enviando…")).toBe(false);
  finish(report(["2021-10-16.txt"], [], 24));
  await app.waitFor("text:/Enviado: 24 filas nuevas en 1 archivo/");
  await app.waitFor("Enviar pendientes (1)");
});

test("cada archivo que falla se anota con su motivo", async () => {
  const app = await manual({
    modules: {
      "iga-native": {
        "Importer.list": async () => [item()],
        "Importer.flush": async () => report([], [["2021-10-16.txt", "error de base de datos: sin permiso"]]),
      },
    },
  });
  await app.press("Enviar pendientes (1)");
  await app.waitFor("text:/2021-10-16.txt: error de base de datos: sin permiso/");
  await app.press("label:Registro de actividad");
  await app.waitFor("text:/No había nada nuevo que enviar/");
});

test("si se cae la conexión al enviar, se marca sin conexión y se dice por qué", async () => {
  const app = await manual({
    modules: {
      "iga-native": {
        "Importer.list": async () => [item()],
        "Importer.flush": async () => {
          throw new Error("no se pudo conectar a la base de datos: el servidor no respondió en 10 s");
        },
      },
    },
  });
  await app.waitFor("Base de datos conectada", { timeout: 10_000 });
  await app.press("Enviar pendientes (1)");
  await app.waitFor(DOWN);
  await app.waitFor("text:/^no se pudo conectar.*10 s$/");
  await app.waitFor("Enviar pendientes (1)");
});

test("pulsar el estado vuelve a comprobar la conexión", async () => {
  let up = false;
  let release: () => void = () => {};
  const app = await start({
    modules: {
      "iga-native": {
        "Importer.checkDb": async () => {
          if (!up) throw new Error("apagada");
          await new Promise<void>((resolve) => (release = resolve));
        },
        "Importer.tick": () => new Promise(() => {}),
      },
    },
  });
  await app.waitFor(DOWN);
  await app.waitFor("apagada");
  up = true;
  await app.press(`label:${DOWN}`);
  await app.waitFor("Comprobando…");
  expect(app.shows("apagada")).toBe(false);
  release();
  await app.waitFor("Base de datos conectada");
});

test("cuando vuelve la conexión, la pasada de fondo lo nota", async () => {
  let online = false;
  const app = await start({
    clock: {},
    modules: {
      "iga-native": {
        "Importer.checkDb": () => new Promise(() => {}),
        "Importer.tick": async () => ({ ...idle, online, error: online ? null : "sin red" }),
      },
    },
  });
  await app.waitFor(DOWN);
  online = true;
  await app.clock!.fastForward(30_000);
  await app.waitFor("Base de datos conectada");
  expect(app.shows("sin red")).toBe(false);
});

test("una pasada que falla se anota y la siguiente se hace igual", async () => {
  let passes = 0;
  const app = await start({
    clock: {},
    modules: {
      "iga-native": {
        "Importer.tick": async () => {
          if (++passes === 1) throw new Error("pasada rota");
          return idle;
        },
      },
    },
  });
  await app.waitFor("text:/pasada rota/");
  await app.clock!.fastForward(30_000);
  await app.waitUntil(() => passes === 2);
});

for (const [resolution, status, inserted, pending] of [
  ["Cada hora", "partial", 1, 1],
  ["Original", "partial", 0, 0],
  ["Cada hora", "error", 1, 1],
  ["Original", "error", 0, 1],
  ["Original", "error", 1, 0],
  ["Original", "pending", 0, 1],
  ["Cada hora", "uploaded", 1, 0],
  ["Cada hora", "duplicate", 0, 0],
] as const) {
  test(`el botón cuenta ${pending} con un día ${status} (${inserted} filas subidas) en «${resolution}»`, async () => {
    const app = await manual({ modules: { "iga-native": { "Importer.list": async () => [item({ status, inserted })] } } });
    await app.press(resolution);
    await app.waitFor(pending ? "Enviar pendientes (1)" : "text:/^Enviar pendientes$/");
    expect(app.enabled("label:Enviar pendientes" + (pending ? " (1)" : ""))).toBe(pending === 1);
  });
}

test("en «Original» un día ya subido «Cada hora» no se envía y se dice por qué", async () => {
  const note = "Ya se subió «Cada hora»: se envía con esa resolución.";
  const app = await manual({
    modules: { "iga-native": { "Importer.list": async () => [item({ hourly: true, inserted: 1 })] } },
  });
  await app.waitFor("Enviar pendientes (1)");
  expect(app.shows(note)).toBe(false);
  await app.press("Original");
  await app.waitFor(note);
  expect(app.enabled("label:Enviar pendientes")).toBe(false);
});
