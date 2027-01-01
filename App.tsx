import { cleanup, effect, Image, mount, platform, Scroll, signal, Text, View } from "nsh";
import { Button as BaseButton, Collapsible, Radio, RadioGroup, Switch } from "nsh/base";
import { Window } from "nsh/desktop";
import { Importer } from "iga-native";
import * as api from "./app/src/api";
import type { EnqueueReport, Preview, QueueItem, Rejected, Settings, Status } from "./app/src/api";
import { STEPS } from "./app/src/help";
import logo from "./app/src/logo.svg";
import PreviewCard from "./app/src/Preview";
import { Alert, Badge, Button, Card, HelpTip, SectionLabel, type Tone } from "./app/src/ui";

type Db = "checking" | "online" | "offline";
type Log = { id: number; t: string; kind: "ok" | "warn" | "err" | "info"; msg: string };
type Notice = Rejected & { id: number };

const STATUS: Record<Status, [string, Tone]> = {
  pending: ["Pendiente", "warning"],
  partial: ["Parcial", "info"],
  uploaded: ["Subido", "success"],
  duplicate: ["Ya estaba en la BD", "neutral"],
  error: ["Error", "destructive"],
};
const LOG_COLOR = { ok: "text-success", warn: "text-warning", err: "text-destructive", info: "text-muted-foreground" };
const DB: Record<Db, [string, string, string]> = {
  online: ["Base de datos conectada", "border-success/50", "bg-success"],
  checking: ["Comprobando…", "border-border", "bg-warning"],
  offline: ["Sin conexión a la base de datos", "border-destructive/50", "bg-destructive"],
};
const now = () => new Date().toLocaleTimeString("es", { hour12: false });
const text = (error: unknown) => (error instanceof Error ? error.message : String(error));

function App() {
  const items = signal<QueueItem[]>([]);
  const settings = signal<Settings>({ auto_upload: true, resolution: "hour", watch_dir: null });
  const db = signal<Db>("checking");
  const rejected = signal<Notice[]>([]);
  const selected = signal<string | null>(null);
  const preview = signal<Preview | null>(null);
  const busy = signal(false);
  const drag = signal(false);
  const logs = signal<Log[]>([]);
  const logOpen = signal(false);
  const guidePreference = signal<boolean | null>(null);
  let nextId = 0;

  const log = (kind: Log["kind"], msg: string) =>
    logs.update((current) => [{ id: nextId++, t: now(), kind, msg }, ...current].slice(0, 200));
  const fail = (error: unknown) => log("err", text(error));
  const refresh = () => api.list().then((next) => items.set(next), fail);
  const askDb = () =>
    Importer.checkDb().then((online) => db.set(online ? "online" : "offline"), () => db.set("offline"));
  const checkDb = () => {
    db.set("checking");
    void askDb();
  };

  refresh();
  void askDb();
  api.settings().then((next) => settings.set(next), fail);

  // Pasada de fondo: carpeta vigilada, estado de la BD y subida automática.
  let timer: ReturnType<typeof setTimeout>;
  let alive = true;
  const loop = async () => {
    try {
      const { online, changed } = await api.tick();
      db.set(online ? "online" : "offline");
      if (changed) await refresh();
    } catch (error) {
      fail(error);
    }
    if (alive) timer = setTimeout(loop, 30_000);
  };
  void loop();
  cleanup(() => {
    alive = false;
    clearTimeout(timer);
  });

  const addFiles = async (source: Promise<EnqueueReport | null>) => {
    try {
      const report = await source;
      if (!report) return;
      for (const accepted of report.accepted) {
        const extra = accepted.error_count ? ` (${accepted.error_count} filas descartadas)` : "";
        log(
          accepted.error_count ? "warn" : "info",
          accepted.outcome === "unchanged"
            ? `${accepted.file_name}: ya estaba en la cola, sin cambios`
            : `${accepted.file_name}: ${accepted.outcome === "merged" ? accepted.new_rows + " filas nuevas añadidas" : accepted.rows + " filas en la cola"}${extra}`,
        );
      }
      rejected.update((current) => [...report.rejected.map((entry) => ({ ...entry, id: nextId++ })), ...current]);
      report.rejected.forEach((entry) => log("err", `${entry.name}: ${entry.reason}`));
      await refresh();
    } catch (error) {
      fail(error);
    }
  };
  const pick = () => addFiles(api.pickAndEnqueue());

  effect(() => {
    const file = selected();
    items();
    settings();
    if (!file) return;
    let stale = false;
    cleanup(() => (stale = true));
    api.preview(file).then((next) => {
      if (!stale) preview.set(next);
    }, fail);
  });

  const update = async (patch: Partial<Settings>) => {
    try {
      settings.set(await api.setSettings({ ...settings(), ...patch }));
    } catch (error) {
      fail(error);
    }
  };
  const chooseFolder = async () => {
    const directory = await api.pickFolder();
    if (directory) await update({ watch_dir: directory });
  };
  const flush = async () => {
    busy.set(true);
    try {
      const report = await api.flush();
      log(
        "ok",
        report.uploaded.length
          ? `Enviado: ${report.rows_inserted} filas nuevas en ${report.uploaded.length} archivo(s)`
          : "No había nada nuevo que enviar",
      );
      report.failed.forEach(([file, message]) => log("err", `${file}: ${message}`));
    } catch (error) {
      fail(error);
      db.set("offline");
    }
    busy.set(false);
    await refresh();
  };
  const saveCsv = (file: string) =>
    api.saveCsv(file).then((message) => {
      if (message) log("ok", message);
    }, fail);
  const retry = (file: string) => Importer.retry(file).then(refresh, fail);
  const remove = (file: string) => {
    if (selected() === file) selected.set(null);
    return Importer.remove(file).then(refresh, fail);
  };

  const pending = () =>
    items().filter(
      (item) => item.status === "pending" || (item.status === "partial" && settings().resolution === "hour"),
    ).length;
  const empty = () => items().length === 0;
  const guideOpen = () => guidePreference() ?? empty();

  return (
    <View
      class="flex-1 bg-background"
      onFileDragEnter={() => drag.set(true)}
      onFileDragLeave={() => drag.set(false)}
      onFileDrop={({ uris }) => {
        drag.set(false);
        if (uris.length) void addFiles(api.enqueueUris(uris));
      }}
    >
      <Scroll class="flex-1">
        <View class="w-full max-w-6xl gap-4 self-center px-4 py-5 pt-[env(safe-area-inset-top)] sm:px-7">
          <Collapsible
            class="gap-4"
            open={guideOpen()}
            content={
              <Card class="border-primary/30 bg-accent">
                <Text class="font-semibold text-foreground">Qué hace esta app</Text>
                <Text class="text-sm text-muted-foreground">
                  Toma los datos que genera la estación meteorológica y los lleva a la base de datos del
                  instituto. Si en ese momento no hay conexión, los guarda aquí y los envía solos cuando
                  vuelva.
                </Text>
                <View class="gap-3 md:flex-row">
                  <Each of={STEPS}>
                    {(step) => (
                      <View class="flex-row gap-3 rounded-xl border border-border bg-background/70 p-3 md:flex-1">
                        <View class="size-7 items-center justify-center rounded-full bg-primary">
                          <Text class="font-semibold text-primary-foreground">{step().n}</Text>
                        </View>
                        <View class="flex-1">
                          <Text class="text-sm font-semibold text-foreground">{step().t}</Text>
                          <Text class="text-sm text-muted-foreground">{step().d}</Text>
                        </View>
                      </View>
                    )}
                  </Each>
                </View>
              </Card>
            }
          >
            <View class="flex-row flex-wrap items-center justify-between gap-3">
              <View class="flex-row items-center gap-3">
                <Image src={logo} class="size-8" accessible={false} />
                <View>
                  <View class="flex-row items-center gap-2">
                    <Text role="header" class="text-lg font-semibold text-foreground">IGA Meteo Importer</Text>
                    <HelpTip k="main" />
                  </View>
                  <Text class="text-xs text-muted-foreground">
                    Instituto de Geofísica y Astronomía · estación meteorológica
                  </Text>
                </View>
              </View>
              <View class="flex-row flex-wrap items-center gap-2">
                <Button
                  label={guideOpen() ? "Ocultar guía" : "¿Cómo funciona?"}
                  expanded={guideOpen()}
                  onPress={() => guidePreference.set(!guideOpen())}
                />
                <BaseButton
                  onPress={checkDb}
                  accessibilityLabel={DB[db()][0]}
                  accessibilityHint="Comprobar conexión"
                  class={`h-9 flex-row items-center gap-2 rounded-full border bg-card px-3 focus-visible:outline-2 focus-visible:outline-ring ${DB[db()][1]}`}
                >
                  <View class={`size-2 rounded-full ${DB[db()][2]}`} />
                  <Text class="text-sm text-foreground">{DB[db()][0]}</Text>
                </BaseButton>
                <HelpTip k="db" />
              </View>
            </View>
          </Collapsible>

          <Card label="Opciones de importación">
            <View class="gap-1">
              <Text class="font-semibold text-foreground">Opciones</Text>
              <Text class="text-sm text-muted-foreground">
                Configura cómo se procesan y envían los datos meteorológicos.
              </Text>
            </View>
            <View class="flex-row flex-wrap items-end gap-6">
              <View class="gap-2">
                <SectionLabel label="Resolución" help="resolution" />
                <RadioGroup accessibilityLabel="Resolución" class="flex-row gap-1 rounded-xl border border-border bg-background p-1">
                  <Each of={[{ value: "hour", label: "Cada hora" }, { value: "original", label: "Original" }] as const}>
                    {(option) => (
                      <Radio
                        checked={settings().resolution === option().value}
                        onChange={() => void update({ resolution: option().value })}
                        accessibilityLabel={option().label}
                        class="group h-8 justify-center rounded-lg px-3 checked:bg-primary focus-visible:outline-2 focus-visible:outline-ring"
                      >
                        <Text class="text-sm text-muted-foreground group-checked:font-semibold group-checked:text-primary-foreground">
                          {option().label}
                        </Text>
                      </Radio>
                    )}
                  </Each>
                </RadioGroup>
              </View>

              <View class="gap-2">
                <SectionLabel label="Envío automático" help="auto" />
                <Switch
                  accessibilityLabel="Envío automático"
                  checked={settings().auto_upload}
                  onChange={({ checked }) => void update({ auto_upload: checked })}
                  class="min-h-9 flex-row items-center gap-3"
                  trackClass="h-6 w-11 rounded-full border border-input bg-muted p-1 transition-colors checked:border-primary checked:bg-primary"
                  thumbClass="size-3.5 rounded-full bg-foreground transition-transform checked:translate-x-5 checked:bg-primary-foreground"
                >
                  <Text class="text-sm text-muted-foreground">{settings().auto_upload ? "Activado" : "Desactivado"}</Text>
                </Switch>
              </View>

              <If when={platform.desktop}>
                <View class="min-w-56 flex-1 gap-2">
                  <SectionLabel label="Carpeta vigilada" help="watch" />
                  <View class="flex-row items-center gap-2">
                    <Text class="min-w-0 flex-1 truncate text-xs text-muted-foreground">
                      {settings().watch_dir ?? "Ninguna"}
                    </Text>
                    <Button label="Elegir…" onPress={() => void chooseFolder().catch(fail)} />
                    <If when={settings().watch_dir}>
                      <Button label="Quitar carpeta" onPress={() => void update({ watch_dir: null })} />
                    </If>
                  </View>
                </View>
              </If>

              <View class="gap-2">
                <HelpTip k="flush" />
                <Button
                  variant="primary"
                  disabled={busy() || pending() === 0}
                  onPress={() => void flush()}
                  label={busy() ? "Enviando…" : `Enviar pendientes${pending() ? ` (${pending()})` : ""}`}
                />
              </View>
            </View>
          </Card>

          <View
            onPress={() => void pick()}
            accessible={false}
            class={`items-center justify-center gap-3 rounded-2xl border-2 border-dashed p-4 transition-colors hover:border-primary hover:bg-accent ${empty() ? "min-h-48" : "min-h-28"} ${drag() ? "border-primary bg-accent" : "border-border bg-card"}`}
          >
            <View class="flex-row flex-wrap items-center justify-center gap-2">
              <Text class="text-lg font-semibold text-foreground">
                {platform.desktop ? "Suelta aquí los archivos de la estación" : "Archivos de la estación"}
              </Text>
              <HelpTip k="drop" />
            </View>
            <Text class="text-sm text-muted-foreground">
              Archivos AAAA-MM-DD.txt o un .csv · o examinar en el equipo
            </Text>
            <Button variant="primary" label="Examinar archivos" onPress={() => void pick()} />
          </View>

          <If when={rejected().length > 0}>
            <View accessibilityLabel="Archivos rechazados" class="gap-2">
              <View class="flex-row flex-wrap items-center justify-between gap-3">
                <View class="flex-row items-center gap-2">
                  <Text class="font-semibold text-foreground">Archivos rechazados</Text>
                  <HelpTip k="rejected" />
                </View>
                <Button label="Descartar avisos" onPress={() => rejected.set([])} />
              </View>
              <Each of={rejected()} key={(entry) => entry.id}>
                {(entry, index) => {
                  const open = signal(index() === 0);
                  return (
                    <Alert tone="destructive">
                      <Collapsible
                        open={open()}
                        content={
                          <If when={entry().issues.length > 1}>
                            <View class="gap-1 pt-2">
                              <Each of={entry().issues.slice(0, 8)}>
                                {(issue) => (
                                  <Text class="text-sm text-muted-foreground">
                                    • {issue().line ? `Línea ${issue().line}: ` : ""}{issue().message}
                                  </Text>
                                )}
                              </Each>
                            </View>
                          </If>
                        }
                      >
                        <BaseButton
                          onPress={() => open.set(!open())}
                          expanded={open()}
                          accessibilityLabel={`${entry().name} — ${entry().reason}`}
                          class="focus-visible:outline-2 focus-visible:outline-ring"
                        >
                          <Text class="font-semibold text-destructive">{entry().name} — {entry().reason}</Text>
                        </BaseButton>
                      </Collapsible>
                    </Alert>
                  );
                }}
              </Each>
            </View>
          </If>

          <If when={!empty()}>
            <Card label="Cola de envío">
              <View class="flex-row items-center justify-between gap-3">
                <View class="gap-1">
                  <View class="flex-row items-center gap-2">
                    <Text class="font-semibold text-foreground">Cola de envío</Text>
                    <HelpTip k="queue" />
                  </View>
                  <Text class="text-sm text-muted-foreground">{items().length} día(s) · {pending()} pendiente(s)</Text>
                </View>
                <Badge label={`${items().length} en cola`} />
              </View>
              <Each of={items()} key={(item) => item.file_name}>
                {(item) => (
                  <View
                    class={`flex-row flex-wrap items-center gap-2 rounded-xl border bg-background p-2 ${selected() === item().file_name ? "border-primary" : "border-border"}`}
                  >
                    <BaseButton
                      onPress={() => selected.set(selected() === item().file_name ? null : item().file_name)}
                      expanded={selected() === item().file_name}
                      accessibilityLabel={`Vista previa de ${item().date}, ${STATUS[item().status][0]}`}
                      class="min-w-0 flex-1 flex-row flex-wrap items-center gap-2 rounded-lg p-2 focus-visible:outline-2 focus-visible:outline-ring"
                    >
                      <Text class="text-sm font-semibold text-foreground">{item().date}</Text>
                      <Badge label={item().source.toUpperCase()} />
                      <Text class="text-xs text-muted-foreground">{item().rows.toLocaleString("es")} filas</Text>
                      <Badge label={STATUS[item().status][0]} tone={STATUS[item().status][1]} />
                      <If when={item().error_count > 0}>
                        <Badge label={`${item().error_count} descartadas`} tone="warning" />
                      </If>
                      <Text class="flex-1 text-xs text-muted-foreground">{item().message}</Text>
                    </BaseButton>
                    <View class="flex-row flex-wrap items-center gap-1.5">
                      <Button
                        label={platform.desktop ? "Guardar CSV" : "Compartir CSV"}
                        accessibilityLabel={`Guardar CSV de ${item().date}`}
                        onPress={() => void saveCsv(item().file_name)}
                      />
                      <If when={item().status === "error" || item().status === "duplicate"}>
                        <Button
                          label="Reintentar"
                          accessibilityLabel={`Reintentar ${item().date}`}
                          onPress={() => void retry(item().file_name)}
                        />
                      </If>
                      <Button
                        variant="danger"
                        label="Quitar"
                        accessibilityLabel={`Quitar ${item().date}`}
                        onPress={() => void remove(item().file_name)}
                      />
                    </View>
                  </View>
                )}
              </Each>
            </Card>
          </If>

          <If when={selected() ? preview() : null}>{(current) => <PreviewCard preview={current()} />}</If>

          <View class="gap-2 border-t border-border pt-2">
            <View class="flex-row items-center gap-2">
              <BaseButton
                onPress={() => logOpen.set(!logOpen())}
                expanded={logOpen()}
                accessibilityLabel="Registro de actividad"
                class="flex-1 flex-row flex-wrap items-center gap-2 focus-visible:outline-2 focus-visible:outline-ring"
              >
                <Text class="text-sm text-muted-foreground">Registro de actividad</Text>
                <If when={logs()[0]}>
                  <Text class={`text-xs ${LOG_COLOR[logs()[0].kind]}`}>· {logs()[0].t} {logs()[0].msg}</Text>
                </If>
              </BaseButton>
              <HelpTip k="log" />
            </View>
            <Collapsible
              open={logOpen()}
              content={
                <Scroll class="max-h-36">
                  <If when={logs().length === 0}>
                    <Text class="text-xs text-muted-foreground">Sin actividad</Text>
                  </If>
                  <Each of={logs()} key={(entry) => entry.id}>
                    {(entry) => <Text class={`text-xs ${LOG_COLOR[entry().kind]}`}>{entry().t} {entry().msg}</Text>}
                  </Each>
                </Scroll>
              }
            />
          </View>
        </View>
      </Scroll>
    </View>
  );
}

mount(() => <Window id="main">{App}</Window>);
