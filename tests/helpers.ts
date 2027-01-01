// Utilidades de las pruebas de la interfaz.
import { open, type OpenOptions, type PickFile } from "nsh/test";
import type { QueueItem } from "../src/api";

export const DROP = "text:Suelta aquí los archivos de la estación";

export const fixture = (path: string) => new URL(`../core/tests/fixtures/${path}`, import.meta.url).href;

/** La app de escritorio ya montada. */
export async function start(options: OpenOptions = {}) {
  const app = await open("../App.tsx", { platform: "linux", ...options });
  await app.waitFor("Examinar archivos");
  return app;
}

/** Sin envío automático, para que nada se mueva solo durante la prueba. */
export async function manual(options: OpenOptions = {}) {
  const app = await start(options);
  await app.press("label:Envío automático");
  await app.waitFor("Desactivado");
  return app;
}

export const file = (name: string, content: string): PickFile => ({ name, type: "text/plain", data: new TextEncoder().encode(content) });

const HEADER = "date_time,id_station,Dn,Dm,Dx,Sn,Sm,Sx,Ta,Ua,Pa,Rc,Rd,Ri,Hc,Hd,Hi";

/** Un CSV con una lectura por fecha, de la estación dada (una estación nueva nunca está en la BD). */
export const csv = (station: string, ...times: string[]) =>
  file("datos.csv", [HEADER, ...times.map((at) => `${at},${station},021,080,108,0.2,0.4,0.6,27.3,76.7,1.0094,0.00,0,0.0,0.0,0,0.0`)].join("\n"));

export const newStation = () => `prueba_${Date.now()}_${Math.floor(Math.random() * 1e6)}`;

/** La app de móvil sin envío automático; cada «Examinar» entrega lo que devuelva `next`. */
export async function phone(next: () => PickFile[] | null, options: OpenOptions = {}) {
  const app = await open("../App.tsx", { platform: "android", ...options });
  app.onPick(next);
  await app.waitFor("Examinar archivos");
  await app.press("label:Envío automático");
  await app.waitFor("Desactivado");
  return app;
}

export const item = (patch: Partial<QueueItem> = {}): QueueItem => ({
  file_name: "2021-10-16.txt", date: "2021-10-16", rows: 720, status: "pending", message: "", source: "txt",
  added_at: "2021-10-17 00:00:00", uploaded_at: "", attempts: 0, inserted: 0, skipped: 0,
  error_count: 0, warning_count: 0, issues: [], hourly: false, ...patch,
});

export const idle = { online: true, error: null, changed: false, watch_unavailable: null, files: { accepted: [], rejected: [] } };
