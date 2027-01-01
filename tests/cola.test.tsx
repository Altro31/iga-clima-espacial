// La cola de envío y la vista previa de cada día.
import { expect, test } from "nsh/test";
import { csv, DROP, file, fixture, item, manual, newStation, phone, start } from "./helpers";

const DAY = "label:Vista previa de 2021-10-16, Pendiente";
const OTHER = "label:Vista previa de 2021-10-17, Pendiente";
const PREVIEW = "text:/Vista previa · /";

test("pulsar un día abre su vista previa, otro la cambia y el mismo la cierra", async () => {
  const app = await phone(() => [csv("e1", "2021-10-16 00:00:00", "2021-10-17 00:00:00")]);
  await app.press("Examinar archivos");
  await app.waitFor(OTHER);
  await app.waitFor("text:/2 día\\(s\\) · 2 pendiente\\(s\\)/");
  await app.waitFor("2 en cola");
  await app.press(DAY);
  await app.waitFor("Vista previa · 2021-10-16.txt");
  await app.press(OTHER);
  await app.waitFor("Vista previa · 2021-10-17.txt");
  await app.press(OTHER);
  await app.waitUntil(() => !app.shows(PREVIEW));
});

test("la vista previa resume filas, temperatura, lluvia y horas incompletas", async () => {
  const app = await manual();
  await app.dropFiles(DROP, [fixture("2021-10-16.txt")]);
  await app.waitFor(DAY);
  await app.press(DAY);
  await app.waitFor("text:/720 registros → 1 a enviar · .* °C/");
  await app.waitFor("Lluvia: 0 mm");
  await app.waitFor("label:Tabla de vista previa");
});

test("un día con pocas lecturas lo avisa en la vista previa", async () => {
  const app = await phone(() => [csv("e1", "2021-10-16 00:00:00")]);
  await app.press("Examinar archivos");
  await app.waitFor(DAY);
  await app.press(DAY);
  await app.waitFor("text:/00:00 tiene 1 de 720 muestras posibles/");
});

test("la hora que aún no está completa se explica y no hay nada que enviar ni guardar", async () => {
  const app = await phone(() => [csv("e1", "2099-01-01 10:00:00")]);
  await app.press("Examinar archivos");
  await app.waitFor("label:Vista previa de 2099-01-01, Pendiente");
  await app.press("label:Vista previa de 2099-01-01, Pendiente");
  await app.waitFor("text:/aún no está completa/");
  await app.waitFor("text:/1 registros → 0 a enviar$/");
  await app.waitFor("Todavía no hay horas completas para mostrar.");
  expect(app.shows("text:/Lluvia:/")).toBe(false);
});

test("los avisos de la vista previa se pliegan", async () => {
  const app = await manual();
  await app.dropFiles(DROP, [fixture("cortado/2021-10-16.txt")]);
  await app.waitFor(DAY);
  await app.press(DAY);
  await app.waitFor("text:/Líneas 2–4, descartadas/");
  await app.press("Avisos y filas descartadas (3)");
  await app.waitUntil(() => !app.shows("text:/Líneas 2–4, descartadas/"));
  await app.press("Avisos y filas descartadas (3)");
  await app.waitFor("text:/Líneas 2–4, descartadas/");
});

test("quitar un día sin enviar avisa de que se pierde; cancelar no lo quita", async () => {
  const app = await manual();
  await app.dropFiles(DROP, [fixture("2021-10-16.txt")]);
  await app.waitFor(DAY);
  await app.press(DAY);
  await app.waitFor(PREVIEW);
  let answer = "Cancelar";
  app.onDialog(() => answer);
  await app.press("label:Quitar 2021-10-16");
  await app.waitUntil(() => app.dialogs().length === 1);
  expect(app.dialogs()[0].title).toBe("¿Quitar 2021-10-16 de la cola?");
  expect(app.dialogs()[0].message!).toContain("Lo que falte por enviar se perderá");
  expect(app.shows(DAY)).toBe(true);
  answer = "Quitar";
  await app.press("label:Quitar 2021-10-16");
  await app.waitUntil(() => !app.shows("Cola de envío") && !app.shows(PREVIEW));
});

for (const status of ["uploaded", "duplicate"] as const) {
  test(`quitar un día ya enviado (${status}) dice que la base de datos no se toca`, async () => {
    const app = await start({
      modules: { "iga-native": { "Importer.list": async () => [item({ status })] } },
    });
    await app.waitFor("Cola de envío");
    await app.press("label:Quitar 2021-10-16");
    await app.waitUntil(() => app.dialogs().length === 1);
    expect(app.dialogs()[0].message).toBe("Lo que ya está en la base de datos no se borra.");
  });
}

test("cada estado se nombra y solo los fallidos y repetidos se pueden reintentar", async () => {
  const states = [
    ["2021-10-11", "pending", "Pendiente", false],
    ["2021-10-12", "partial", "Parcial", false],
    ["2021-10-13", "uploaded", "Subido", false],
    ["2021-10-14", "duplicate", "Ya estaba en la BD", true],
    ["2021-10-15", "error", "Error", true],
  ] as const;
  const list = states.map(([date, status]) =>
    item({ date, file_name: `${date}.txt`, status, source: "csv", message: `motivo ${status}`, error_count: status === "error" ? 2 : 0 }),
  );
  const retried: string[] = [];
  const app = await start({
    modules: {
      "iga-native": {
        "Importer.list": async () => list,
        "Importer.retry": async (name: string) => void retried.push(name),
      },
    },
  });
  await app.waitFor("Cola de envío");
  for (const [date, status, label, retry] of states) {
    expect(app.shows(`label:Vista previa de ${date}, ${label}`)).toBe(true);
    expect(app.shows(`motivo ${status}`)).toBe(true);
    expect(app.shows(`label:Reintentar ${date}`)).toBe(retry);
  }
  expect(app.shows("2 descartadas")).toBe(true);
  expect(app.count("CSV")).toBe(5);
  await app.press("label:Reintentar 2021-10-15");
  await app.waitUntil(() => retried.length === 1);
  expect(retried[0]).toBe("2021-10-15.txt");
});

test("un día que ya estaba en la base de datos se marca y se puede reintentar", async () => {
  const station = newStation();
  const app = await phone(() => [csv(station, "2021-10-16 00:00:00")]);
  await app.waitFor("Base de datos conectada", { timeout: 10_000 });
  await app.press("Examinar archivos");
  await app.waitFor(DAY);
  await app.press("Enviar pendientes (1)");
  await app.waitFor("text:/Enviado: 1 filas nuevas en 1 archivo/", { timeout: 10_000 });
  await app.waitFor("label:Vista previa de 2021-10-16, Subido");
  app.onDialog(() => "Quitar");
  await app.press("label:Quitar 2021-10-16");
  await app.waitUntil(() => !app.shows("Cola de envío"));
  await app.press("Examinar archivos");
  await app.waitFor(DAY);
  await app.press("Enviar pendientes (1)");
  await app.waitFor("label:Vista previa de 2021-10-16, Ya estaba en la BD", { timeout: 10_000 });
  await app.waitFor("Todo esto ya estaba en la base de datos.");
  await app.press("label:Reintentar 2021-10-16");
  await app.waitFor(DAY);
});

test("cancelar «Guardar CSV» no hace nada", async () => {
  let asked: unknown;
  const app = await manual({
    modules: { "nsh/desktop": { "FileDialog.saveFile": async (options: unknown) => ((asked = options), null) } },
  });
  await app.dropFiles(DROP, [fixture("2021-10-16.txt")]);
  await app.waitFor("label:Guardar CSV de 2021-10-16");
  await app.press("label:Guardar CSV de 2021-10-16");
  await app.waitUntil(() => asked !== undefined);
  expect((asked as { fileName: string }).fileName).toBe("2021-10-16.csv");
  expect(app.shows("text:/CSV guardado/")).toBe(false);
});

test("un CSV que no se puede escribir se explica", async () => {
  const app = await manual({ modules: { "nsh/desktop": { "FileDialog.saveFile": async () => "/no/existe/x.csv" } } });
  await app.dropFiles(DROP, [fixture("2021-10-16.txt")]);
  await app.waitFor("label:Guardar CSV de 2021-10-16");
  await app.press("label:Guardar CSV de 2021-10-16");
  await app.waitFor("text:/No se pudo escribir el CSV/");
});

test("en el móvil el CSV se comparte", async () => {
  const app = await phone(() => [file("2021-10-16.txt", "2021-10-16,00:00:00,0R0,Dn=021D,Dm=080D,Dx=108D,Sn=0.2M,Sm=0.4M,Sx=0.6M,Ta=27.3C,Ua=76.7P,Pa=1.0094B,Rc=0.00M,Rd=0s,Ri=0.0M,Hc=0.0M,Hd=0s,Hi=0.0M")], {
    modules: { "iga-native": { "Importer.shareCsv": async () => 1 } },
  });
  await app.press("Examinar archivos");
  await app.waitFor("Compartir CSV");
  await app.press("label:Guardar CSV de 2021-10-16");
  await app.waitFor("text:/CSV compartido: 1 filas/");
});

test("si la cola no se puede leer, queda en el registro", async () => {
  const app = await start({
    modules: {
      "iga-native": {
        "Importer.list": async () => {
          throw new Error("error en el almacén local: dañado");
        },
      },
    },
  });
  await app.waitFor("text:/almacén local: dañado/");
});
