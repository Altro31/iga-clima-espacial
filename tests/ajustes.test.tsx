// Resolución, envío automático y carpeta vigilada.
import { expect, test } from "nsh/test";
import { DROP, fixture, idle, manual, start } from "./helpers";

const GONE = "text:/No se puede leer esta carpeta/";

test("cambiar la resolución recalcula la vista previa abierta", async () => {
  const app = await manual();
  await app.dropFiles(DROP, [fixture("2021-10-16.txt")]);
  await app.waitFor("label:Vista previa de 2021-10-16, Pendiente");
  await app.press("label:Vista previa de 2021-10-16, Pendiente");
  await app.waitFor("text:/720 registros → 1 a enviar/");
  await app.press("Original");
  await app.waitFor("text:/720 registros → 720 a enviar/");
  await app.press("Cada hora");
  await app.waitFor("text:/720 registros → 1 a enviar/");
});

test("el envío automático se apaga y se enciende", async () => {
  const app = await manual();
  await app.press("label:Envío automático");
  await app.waitFor("Activado");
});

test("los ajustes guardados se muestran al abrir", async () => {
  const saved = { auto_upload: false, resolution: "original", watch_dir: "/datos/estacion" };
  const app = await start({ modules: { "iga-native": { "Importer.settings": async () => saved } } });
  await app.waitFor("/datos/estacion");
  await app.waitFor("Desactivado");
  await app.waitFor("Quitar carpeta");
});

test("si no se pueden guardar los ajustes, no cambian y queda en el registro", async () => {
  const app = await start({
    modules: {
      "iga-native": {
        "Importer.setSettings": async () => {
          throw new Error("error en el almacén local: solo lectura");
        },
      },
    },
  });
  await app.press("label:Envío automático");
  await app.waitFor("text:/solo lectura/");
  expect(app.shows("Activado")).toBe(true);
});

test("si no se pueden leer los ajustes, se usan los de fábrica y queda en el registro", async () => {
  const app = await start({
    modules: {
      "iga-native": {
        "Importer.settings": async () => {
          throw new Error("ajustes ilegibles");
        },
      },
    },
  });
  await app.waitFor("text:/ajustes ilegibles/");
  expect(app.shows("Ninguna")).toBe(true);
});

test("cancelar la elección de carpeta no cambia nada", async () => {
  let asked = false;
  const app = await start({ modules: { "nsh/desktop": { "FileDialog.openFolder": async () => ((asked = true), null) } } });
  await app.press("Elegir…");
  await app.waitUntil(() => asked);
  expect(app.shows("Ninguna")).toBe(true);
  expect(app.shows("Quitar carpeta")).toBe(false);
});

test("si el selector de carpeta falla, queda en el registro", async () => {
  const app = await start({
    modules: {
      "nsh/desktop": {
        "FileDialog.openFolder": async () => {
          throw new Error("sin permiso para esa carpeta");
        },
      },
    },
  });
  await app.press("Elegir…");
  await app.waitFor("text:/sin permiso para esa carpeta/");
});

test("quitar la carpeta vigilada", async () => {
  const app = await start({ modules: { "nsh/desktop": { "FileDialog.openFolder": async () => "/no/existe/iga" } } });
  await app.press("Elegir…");
  await app.waitFor("/no/existe/iga");
  await app.press("Quitar carpeta");
  await app.waitFor("Ninguna");
  expect(app.shows("Quitar carpeta")).toBe(false);
});

test("un archivo bueno de la carpeta vigilada entra en la cola sin tocar nada", async () => {
  const dir = new URL("../core/tests/fixtures/cortado", import.meta.url).pathname;
  const app = await manual({ modules: { "nsh/desktop": { "FileDialog.openFolder": async () => dir } } });
  await app.press("Elegir…");
  await app.waitFor("label:Vista previa de 2021-10-16, Pendiente", { timeout: 10_000 });
});

test("una carpeta caída se anota una vez, y al volver se quita el aviso", async () => {
  let gone: string | null = "/datos/estacion";
  let passes = 0;
  const app = await start({
    clock: {},
    modules: {
      "iga-native": {
        "Importer.settings": async () => ({ auto_upload: true, resolution: "hour", watch_dir: "/datos/estacion" }),
        "Importer.tick": async () => (passes++, { ...idle, watch_unavailable: gone }),
      },
    },
  });
  await app.waitFor(GONE);
  await app.clock!.fastForward(30_000);
  await app.waitUntil(() => passes === 2);
  await app.press("label:Registro de actividad");
  // una vez en la cabecera del registro y otra en la lista
  await app.waitUntil(() => app.count("text:/No se puede leer la carpeta vigilada/") === 2);
  gone = null;
  await app.clock!.fastForward(30_000);
  await app.waitUntil(() => !app.shows(GONE));
});

test("el aviso de un archivo de la carpeta no se repite y se retira cuando ya sirve", async () => {
  const bad = { name: "2021-10-16.txt", reason: "El archivo no contiene ninguna línea válida.", issues: [] };
  let files: { accepted: unknown[]; rejected: unknown[] } = { accepted: [], rejected: [bad] };
  let passes = 0;
  const app = await start({
    clock: {},
    modules: { "iga-native": { "Importer.tick": async () => (passes++, { ...idle, files }) } },
  });
  const NOTICE = `label:${bad.name} — ${bad.reason}`;
  await app.waitFor(NOTICE);
  await app.clock!.fastForward(30_000);
  await app.waitUntil(() => passes === 2);
  expect(app.count(NOTICE)).toBe(1);
  // el mismo archivo con otro problema: el aviso se cambia
  files = { accepted: [], rejected: [{ ...bad, reason: "Otro motivo." }] };
  await app.clock!.fastForward(30_000);
  await app.waitFor(`label:${bad.name} — Otro motivo.`);
  expect(app.shows(NOTICE)).toBe(false);
  files = {
    accepted: [{ file_name: bad.name, rows: 1, outcome: "added", new_rows: 1, error_count: 0, warning_count: 0 }],
    rejected: [],
  };
  await app.clock!.fastForward(30_000);
  await app.waitUntil(() => !app.shows("Archivos rechazados"));
});
