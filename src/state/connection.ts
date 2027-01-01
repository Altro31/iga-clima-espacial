// Estado de la conexión con la base de datos.
import { signal } from "nsh";
import * as api from "../api";

export type DbStatus = "checking" | "online" | "offline";
export type Connection = ReturnType<typeof createConnection>;

export function createConnection() {
  const status = signal<DbStatus>("checking");
  const report = (online: boolean) => status.set(online ? "online" : "offline");
  const ask = () => api.checkDb().then(report, () => report(false));
  const check = () => {
    status.set("checking");
    void ask();
  };
  void ask();
  return { status, report, check };
}
