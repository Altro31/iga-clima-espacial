// Flujos de la interfaz sobre el crate real (cola SQLite y envío a Postgres).
// El envío necesita `IGA_DATABASE_URL` apuntando a una base de pruebas con las tablas
// `csv_file` y `metrics` (ver core/tests/db_integration.rs).
import { expect, open, test } from "nsh/test";
import { fileURLToPath } from "url";

const fixture = new URL("./core/tests/fixtures/2021-10-16.txt", import.meta.url).href;
const DROP = "text:Suelta aquí los archivos de la estación";
const DAY = "label:Vista previa de 2021-10-16, Pendiente";

test("un archivo soltado se revisa, se envía y se puede quitar", async () => {
  const app = await open("./App.tsx", { platform: "linux" });
  await app.waitFor("Examinar archivos");
  await app.press("label:Envío automático"); // que no se envíe solo durante la prueba
  await app.waitFor("Desactivado");

  await app.dropFiles(DROP, [fixture]);
  await app.waitFor(DAY);
  await app.waitFor("text:/2021-10-16.txt: 720 filas en la cola/");
  await app.press(DAY);
  await app.waitFor("text:/720 registros → 1 a enviar/");
  await app.press("Original");
  await app.waitFor("text:/720 registros → 720 a enviar/");
  await app.press("Cada hora");

  await app.waitFor("Base de datos conectada", { timeout: 10_000 });
  await app.press("Enviar pendientes (1)");
  await app.waitFor("text:/Enviado: [0-9]+ filas nuevas/", { timeout: 10_000 });
  await app.waitFor("text:/Subido|Ya estaba en la BD/");

  // quitar pide confirmación: cancelar lo deja donde está
  let answer = "Cancelar";
  app.onDialog(() => answer);
  await app.press("label:Quitar 2021-10-16");
  await app.waitUntil(() => app.dialogs().length === 1);
  expect(app.shows("Cola de envío")).toBe(true);
  answer = "Quitar";
  await app.press("label:Quitar 2021-10-16");
  await app.waitUntil(() => !app.shows("Cola de envío"));
});

test("un archivo que no sirve se explica y el aviso se descarta", async () => {
  const app = await open("./App.tsx", { platform: "linux" });
  await app.waitFor("Examinar archivos");
  await app.dropFiles(DROP, [new URL("./nsh.json", import.meta.url).href]);
  await app.waitFor("text:/nsh.json — Solo se aceptan/");
  await app.press("Descartar avisos");
  await app.waitUntil(() => !app.shows("Archivos rechazados"));
});

test("guardar CSV escribe las filas en el destino elegido", async () => {
  const dest = `/tmp/iga-test-${Date.now()}.csv`;
  const app = await open("./App.tsx", {
    platform: "linux",
    modules: { "nsh/desktop": { "FileDialog.saveFile": async () => dest } },
  });
  await app.waitFor("Examinar archivos");
  await app.dropFiles(DROP, [fixture]);
  await app.waitFor("label:Guardar CSV de 2021-10-16");
  await app.press("label:Guardar CSV de 2021-10-16");
  await app.waitFor("text:/CSV guardado: 1 filas/");
});

test("en el móvil los archivos se eligen con el selector y no hay carpeta vigilada", async () => {
  const app = await open("./App.tsx", { platform: "android" });
  app.onPick(() => [{ name: "malo.csv", data: new TextEncoder().encode("a,b,c\n1,2,3\n"), type: "text/csv" }]);
  await app.waitFor("Examinar archivos");
  expect(app.shows("Carpeta vigilada")).toBe(false);
  await app.press("Examinar archivos");
  await app.waitFor("text:/malo.csv —/");
});

test("una actualización OTA se descarga y se aplica al reiniciar", async () => {
  let restarted = false;
  const app = await open("./App.tsx", {
    platform: "linux",
    modules: {
      "nsh/updater": {
        checkForPackage: async () => ({ version: "0.2.0", build: 2 }),
        downloadPackage: async () => {},
        restartToPackage: async () => {
          restarted = true;
        },
      },
    },
  });
  await app.waitFor("Hay una actualización lista.");
  await app.press("Reiniciar");
  await app.waitUntil(() => restarted);
});

test("sin paquete OTA se ofrece la app completa con el aviso de nsh", async () => {
  let asked: unknown;
  const app = await open("./App.tsx", {
    platform: "linux",
    modules: {
      "nsh/updater": {
        checkForPackage: async () => null,
        promptForUpdate: async (options: unknown) => {
          asked = options;
        },
      },
    },
  });
  await app.waitUntil(() => JSON.stringify(asked) === '{"quiet":true}');
});

async function watching(dir: string, clock?: {}) {
  const app = await open("./App.tsx", {
    platform: "linux",
    clock,
    modules: { "nsh/desktop": { "FileDialog.openFolder": async () => dir } },
  });
  await app.waitFor("Examinar archivos");
  await app.press("Elegir…");
  await app.waitFor("Quitar carpeta");
  return app;
}

// La pasada de fondo es cada 30 s: si aparece antes, es que la carpeta avisó.
test("la carpeta vigilada se lee al momento y avisa de un archivo que no sirve", async () => {
  const app = await watching(fileURLToPath(new URL("./core/tests/fixtures/carpeta", import.meta.url).href));
  await app.waitFor("text:/2021-10-17.txt — El archivo no contiene/", { timeout: 10_000 });
  await app.press("Descartar avisos");
  await app.waitUntil(() => !app.shows("Archivos rechazados"));
});

test("una carpeta que no está disponible se avisa", async () => {
  const app = await watching("/no/existe/iga", {});
  await app.clock!.fastForward(30_000); // la siguiente pasada de fondo
  await app.waitFor("text:/No se puede leer esta carpeta/");
});

test("sin conexión se dice por qué", async () => {
  const error = "no se pudo conectar a la base de datos: el servidor no respondió en 10 s";
  const app = await open("./App.tsx", {
    platform: "linux",
    modules: {
      "iga-native": {
        "Importer.checkDb": async () => {
          throw new Error(error);
        },
        "Importer.tick": async () => ({
          online: false, error, changed: false, watch_unavailable: null, files: { accepted: [], rejected: [] },
        }),
      },
    },
  });
  await app.waitFor("text:/el servidor no respondió en 10 s/");
});

test("las líneas con el mismo motivo salen en una sola entrada", async () => {
  const app = await open("./App.tsx", { platform: "linux" });
  await app.waitFor("Examinar archivos");
  await app.press("label:Envío automático");
  await app.waitFor("Desactivado");
  await app.dropFiles(DROP, [new URL("./core/tests/fixtures/cortado/2021-10-16.txt", import.meta.url).href]);
  await app.waitFor("label:Vista previa de 2021-10-16, Pendiente");
  await app.press("label:Vista previa de 2021-10-16, Pendiente");
  await app.waitFor("Avisos y filas descartadas (3)");
  await app.waitFor("text:/Líneas 2–4, descartadas: la línea está incompleta/");
});
