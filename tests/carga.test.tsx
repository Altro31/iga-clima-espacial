// Todas las formas de meter archivos y lo que se dice de cada uno.
import { expect, test } from "nsh/test";
import { csv, DROP, file, fixture, manual, phone, start } from "./helpers";

const ROW = "label:Vista previa de 2021-10-16, Pendiente";

test("examinar en escritorio: cancelar no hace nada y elegir encola", async () => {
  let paths: string[] = [];
  const app = await manual({ modules: { "nsh/desktop": { "FileDialog.openFiles": async () => paths } } });
  await app.press("Examinar archivos");
  expect(app.shows("Cola de envío")).toBe(false);
  expect(app.shows("Archivos rechazados")).toBe(false);
  paths = [new URL(fixture("2021-10-16.txt")).pathname];
  await app.press("Examinar archivos");
  await app.waitFor(ROW);
});

test("la zona de soltar también abre el selector al pulsarla", async () => {
  let asked = false;
  const app = await start({
    modules: { "nsh/desktop": { "FileDialog.openFiles": async () => ((asked = true), []) } },
  });
  await app.press(DROP);
  await app.waitUntil(() => asked);
});

test("si el selector falla, queda en el registro", async () => {
  const app = await start({
    modules: {
      "nsh/desktop": {
        "FileDialog.openFiles": async () => {
          throw new Error("el sistema no abrió el selector");
        },
      },
    },
  });
  await app.press("Examinar archivos");
  await app.waitFor("text:/el sistema no abrió el selector/");
});

test("cargar lo mismo dice que ya estaba; un archivo que creció dice cuántas filas nuevas", async () => {
  let picked = [csv("e1", "2021-10-16 00:00:00")];
  const app = await phone(() => picked);
  await app.press("Examinar archivos");
  await app.waitFor("text:/2021-10-16.txt: 1 filas en la cola/");
  await app.press("Examinar archivos");
  await app.waitFor("text:/ya estaba en la cola, sin cambios/");
  picked = [csv("e1", "2021-10-16 00:00:00", "2021-10-16 00:00:05")];
  await app.press("Examinar archivos");
  await app.waitFor("text:/2021-10-16.txt: 1 filas nuevas añadidas/");
});

test("en el móvil, cancelar el selector no hace nada", async () => {
  const app = await phone(() => null);
  await app.press("Examinar archivos");
  await app.waitUntil(() => app.picks().length === 1);
  expect(app.shows("Cola de envío")).toBe(false);
  expect(app.shows("Archivos rechazados")).toBe(false);
});

test("en el móvil, varios archivos a la vez: unos entran y otros se explican", async () => {
  const app = await phone(() => [csv("e1", "2021-10-17 00:00:00", "2021-10-18 00:00:00"), file("2021-10-19.txt", ""), file("nota.pdf", "x")]);
  await app.press("Examinar archivos");
  await app.waitFor("label:Vista previa de 2021-10-17, Pendiente");
  await app.waitFor("label:Vista previa de 2021-10-18, Pendiente");
  await app.waitFor("text:/2021-10-19.txt — El archivo no contiene ninguna línea válida/");
  await app.waitFor("text:/nota.pdf — Solo se aceptan/");
});

test("en el móvil, un archivo demasiado grande se dice", async () => {
  const app = await phone(() => [], {
    modules: { nsh: { "Picker.pickFiles": async () => [{ name: "enorme.csv" }] } },
  });
  await app.press("Examinar archivos");
  await app.waitFor("text:/enorme.csv — El archivo es demasiado grande/");
});

test("las filas descartadas se cuentan al cargar y en la cola", async () => {
  const app = await manual();
  await app.dropFiles(DROP, [fixture("cortado/2021-10-16.txt")]);
  await app.waitFor("text:/\\(3 filas descartadas\\)/");
  await app.waitFor("3 descartadas");
});

test("un archivo que no existe se explica", async () => {
  const app = await manual();
  await app.dropFiles(DROP, [fixture("no-existe.txt")]);
  await app.waitFor("text:/no-existe.txt — No se pudo leer el archivo/");
  expect(app.shows("Cola de envío")).toBe(false);
});

test("el primer rechazo se ve desplegado, los demás se despliegan al pulsarlos", async () => {
  const rejected = ["uno.csv", "dos.csv"].map((name) => ({
    name,
    reason: "No sirve.",
    issues: Array.from({ length: 10 }, (_, i) => ({
      line: i + 1, severity: "error", code: "X", message: `${name} fallo ${i + 1}`, lines: [[i + 1, i + 1]],
    })),
  }));
  const app = await start({ modules: { "iga-native": { "Importer.enqueue": async () => ({ accepted: [], rejected }) } } });
  await app.dropFiles(DROP, [fixture("2021-10-16.txt")]);
  await app.waitFor("text:/uno.csv fallo 8/");
  // como mucho 8 motivos por archivo
  expect(app.shows("text:/uno.csv fallo 9/")).toBe(false);
  expect(app.shows("text:/dos.csv fallo 1/")).toBe(false);
  await app.press("label:dos.csv — No sirve.");
  await app.waitFor("text:/dos.csv fallo 1/");
  await app.press("label:uno.csv — No sirve.");
  await app.waitUntil(() => !app.shows("text:/uno.csv fallo 1:?$/"));
  await app.press("Descartar avisos");
  await app.waitUntil(() => !app.shows("Archivos rechazados"));
});

test("si la app no puede encolar, queda en el registro", async () => {
  const app = await start({
    modules: {
      "iga-native": {
        "Importer.enqueue": async () => {
          throw new Error("error en el almacén local: disco lleno");
        },
      },
    },
  });
  await app.dropFiles(DROP, [fixture("2021-10-16.txt")]);
  await app.waitFor("text:/disco lleno/");
});
