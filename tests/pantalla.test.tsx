// Lo que se ve al abrir la app, la guía, las ayudas y el registro de actividad.
import { expect, test } from "nsh/test";
import { DROP, fixture, manual, start } from "./helpers";

const GUIDE = "Qué hace esta app";

test("recién instalada: guía abierta, sin cola, sin vista previa y nada que enviar", async () => {
  const app = await start();
  expect(app.shows(GUIDE)).toBe(true);
  expect(app.shows("Cola de envío")).toBe(false);
  expect(app.shows("label:Vista previa")).toBe(false);
  expect(app.shows("Archivos rechazados")).toBe(false);
  expect(app.shows("Hay una actualización lista.")).toBe(false);
  expect(app.enabled("label:Enviar pendientes")).toBe(false);
  await app.press("label:Registro de actividad");
  await app.waitFor("Sin actividad");
});

test("la guía se oculta y se vuelve a mostrar", async () => {
  const app = await start();
  await app.press("Ocultar guía");
  await app.waitUntil(() => !app.shows(GUIDE));
  await app.press("¿Cómo funciona?");
  await app.waitFor(GUIDE);
});

test("la guía se cierra sola al tener datos, salvo que se haya pedido", async () => {
  const app = await manual();
  await app.dropFiles(DROP, [fixture("2021-10-16.txt")]);
  await app.waitFor("Cola de envío");
  await app.waitUntil(() => !app.shows(GUIDE));
  await app.press("¿Cómo funciona?");
  await app.waitFor(GUIDE);
  await app.press("label:Quitar 2021-10-16");
  await app.waitFor("label:Vista previa de 2021-10-16, Pendiente"); // sin respuesta se cancela
});

for (const [label, title] of [
  ["Ayuda sobre la aplicación", "¿Qué hace esta app?"],
  ["Ayuda sobre la conexión", "Conexión con la base de datos"],
  ["Ayuda sobre la selección", "Cargar archivos"],
  ["Ayuda sobre la agregación", "Resolución"],
  ["Ayuda sobre la automatización", "Envío automático"],
  ["Ayuda sobre la vigilancia", "Carpeta vigilada"],
  ["Ayuda sobre la transferencia", "Enviar pendientes"],
  ["Ayuda sobre el historial", "Registro de actividad"],
  ["Ayuda sobre el seguimiento", "Cola de envío"],
  ["Ayuda sobre el resultado", "Vista previa"],
  ["Ayuda sobre la calidad de datos", "Avisos y filas descartadas"],
  ["Ayuda sobre archivos incompatibles", "Archivos rechazados"],
]) {
  test(`se abre: ${label}`, async () => {
    const app = await manual();
    // con datos, avisos y un rechazo están a la vista todas las secciones
    await app.dropFiles(DROP, [fixture("cortado/2021-10-16.txt"), fixture("../../../nsh.json")]);
    await app.waitFor("label:Vista previa de 2021-10-16, Pendiente");
    await app.press("label:Vista previa de 2021-10-16, Pendiente");
    await app.waitFor("label:Vista previa");
    const before = app.count(`text:${title}`);
    await app.press(`label:${label}`);
    await app.waitUntil(() => app.count(`text:${title}`) > before);
  });
}

test("el registro muestra lo último en su cabecera y guarda como mucho 200 entradas", async () => {
  const accepted = Array.from({ length: 205 }, (_, i) => ({
    file_name: `dia-${i}.txt`, rows: 1, outcome: "added", new_rows: 1, error_count: 0, warning_count: 0,
  }));
  const app = await start({ modules: { "iga-native": { "Importer.enqueue": async () => ({ accepted, rejected: [] }) } } });
  await app.dropFiles(DROP, [fixture("2021-10-16.txt")]);
  await app.waitFor("text:/dia-204.txt: 1 filas en la cola/");
  await app.press("label:Registro de actividad");
  await app.waitFor("text:/dia-5.txt:/");
  expect(app.shows("text:/dia-4.txt:/")).toBe(false);
  await app.press("label:Registro de actividad");
  await app.waitUntil(() => !app.shows("text:/dia-5.txt:/"));
});
