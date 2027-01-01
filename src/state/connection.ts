// Estado de la conexión con la base de datos.
import { signal } from "nsh";
import * as api from "../api";
import { errorText } from "../lib/format";

export type DbStatus = "checking" | "online" | "offline";
export type Connection = ReturnType<typeof createConnection>;

export function createConnection() {
  const status = signal<DbStatus>("checking");
  const reason = signal<string | null>(null);
  const report = (online: boolean, error: string | null = null) => {
    status.set(online ? "online" : "offline");
    reason.set(online ? null : error);
  };
  const ask = () => api.checkDb().then(() => report(true), (error) => report(false, errorText(error)));
  const check = () => {
    status.set("checking");
    reason.set(null);
    void ask();
  };
  void ask();
  return { status, reason, report, check };
}
