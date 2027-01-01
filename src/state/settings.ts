// Ajustes guardados por la extensión.
import { signal } from "nsh";
import * as api from "../api";
import type { Log } from "./log";

export type SettingsStore = ReturnType<typeof createSettings>;

export function createSettings(log: Log) {
  const value = signal<api.Settings>({ auto_upload: true, resolution: "hour", watch_dir: null });
  api.settings().then((next) => value.set(next), log.fail);

  const update = async (patch: Partial<api.Settings>) => {
    try {
      value.set(await api.setSettings({ ...value(), ...patch }));
    } catch (error) {
      log.fail(error);
    }
  };
  const chooseFolder = async () => {
    try {
      const directory = await api.pickFolder();
      if (directory) await update({ watch_dir: directory });
    } catch (error) {
      log.fail(error);
    }
  };
  return { value, update, chooseFolder };
}
