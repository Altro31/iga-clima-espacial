import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { Button } from "@ui-sdk/react/button";
import {
  Collapsible,
  CollapsiblePanel,
  CollapsibleTrigger,
} from "@ui-sdk/react/collapsible";
import {
  SegmentedControl,
  SegmentedControlItem,
} from "@ui-sdk/react/segmented-control";
import { Switch, SwitchThumb } from "@ui-sdk/react/switch";
import {
  Alert,
  AlertDescription,
  AlertTitle,
} from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Separator } from "@/components/ui/separator";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { cn } from "@/lib/utils";
import {
  Api,
  inTauri,
  realApi,
  Rejected,
  Preview,
  QueueItem,
  Settings,
  Status,
} from "./api";
import { mockApi, registerFiles } from "./mock";
import HelpTip from "./HelpTip";
import { STEPS } from "./help";

const api: Api = inTauri ? realApi : mockApi;

type Db = "checking" | "online" | "offline";
type Log = {
  id: number;
  t: string;
  kind: "ok" | "warn" | "err" | "info";
  msg: string;
};

const GROUPS = [
  { label: "Registro", n: 2 },
  { label: "Viento · dirección", n: 3 },
  { label: "Viento · velocidad", n: 3 },
  { label: "Atmósfera", n: 3 },
  { label: "Lluvia", n: 3 },
  { label: "Granizo", n: 3 },
];
const SHORT = [
  "fecha y hora",
  "estación",
  "mín",
  "media",
  "máx",
  "mín",
  "media",
  "máx",
  "temp.",
  "humedad",
  "presión",
  "acum.",
  "duración",
  "intens.",
  "acum.",
  "duración",
  "intens.",
];
const STATUS: Record<Status, string> = {
  pending: "Pendiente",
  partial: "Parcial",
  uploaded: "Subido",
  duplicate: "Ya estaba en la BD",
  error: "Error",
};
const STATUS_CLASS: Record<Status, string> = {
  pending: "border-warning/40 bg-warning/10 text-warning",
  partial: "border-info/40 bg-info/10 text-info",
  uploaded: "border-success/40 bg-success/10 text-success",
  duplicate: "border-border bg-muted text-muted-foreground",
  error: "border-destructive/40 bg-destructive/10 text-destructive",
};
const now = () => new Date().toLocaleTimeString("es", { hour12: false });

export default function App() {
  const [items, setItems] = useState<QueueItem[]>([]);
  const [settings, setSettings] = useState<Settings>({
    auto_upload: true,
    resolution: "hour",
    watch_dir: null,
  });
  const [db, setDb] = useState<Db>("checking");
  const [rejected, setRejected] = useState<Rejected[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [busy, setBusy] = useState(false);
  const [drag, setDrag] = useState(false);
  const [logs, setLogs] = useState<Log[]>([]);
  const [logOpen, setLogOpen] = useState(false);
  const [guidePreference, setGuidePreference] = useState<boolean | null>(null);
  const logId = useRef(0);

  const log = useCallback(
    (kind: Log["kind"], msg: string) =>
      setLogs((current) =>
        [{ id: logId.current++, t: now(), kind, msg }, ...current].slice(
          0,
          200,
        ),
      ),
    [],
  );
  const refresh = useCallback(() => api.list().then(setItems), []);
  const checkDb = useCallback(() => {
    setDb("checking");
    api
      .checkDb()
      .then((online) => setDb(online ? "online" : "offline"))
      .catch(() => setDb("offline"));
  }, []);

  useEffect(() => {
    refresh();
    checkDb();
    api.getSettings().then(setSettings);
    const subscriptions = [
      api.onQueue(refresh),
      api.onDb((online) => setDb(online ? "online" : "offline")),
    ];
    return () => {
      subscriptions.forEach((subscription) =>
        subscription.then((unsubscribe) => unsubscribe()),
      );
    };
  }, [refresh, checkDb]);

  const addPaths = useCallback(
    async (paths: string[]) => {
      if (!paths.length) return;
      try {
        const report = await api.enqueue(paths);
        for (const accepted of report.accepted) {
          const extra = accepted.error_count
            ? ` (${accepted.error_count} filas descartadas)`
            : "";
          log(
            accepted.error_count ? "warn" : "info",
            accepted.outcome === "unchanged"
              ? `${accepted.file_name}: ya estaba en la cola, sin cambios`
              : `${accepted.file_name}: ${accepted.outcome === "merged" ? accepted.new_rows + " filas nuevas añadidas" : accepted.rows + " filas en la cola"}${extra}`,
          );
        }
        setRejected((current) => [...report.rejected, ...current]);
        report.rejected.forEach((entry) =>
          log("err", `${entry.name}: ${entry.reason}`),
        );
        refresh();
      } catch (error) {
        log("err", String(error));
      }
    },
    [log, refresh],
  );

  useEffect(() => {
    if (!inTauri) return;
    const unsubscribe = getCurrentWebview().onDragDropEvent((event) => {
      const type = event.payload.type;
      if (type === "over" || type === "enter") setDrag(true);
      else if (type === "leave") setDrag(false);
      else if (type === "drop") {
        setDrag(false);
        addPaths(event.payload.paths);
      }
    });
    return () => {
      unsubscribe.then((unlisten) => unlisten());
    };
  }, [addPaths]);

  useEffect(() => {
    if (!selected) {
      setPreview(null);
      return;
    }
    api
      .preview(selected)
      .then(setPreview)
      .catch((error) => log("err", String(error)));
  }, [selected, items, settings.resolution, log]);

  const update = async (patch: Partial<Settings>) => {
    try {
      setSettings(await api.setSettings({ ...settings, ...patch }));
    } catch (error) {
      log("err", String(error));
    }
  };
  const flush = async () => {
    setBusy(true);
    try {
      const report = await api.flush();
      log(
        "ok",
        report.uploaded.length
          ? `Enviado: ${report.rows_inserted} filas nuevas en ${report.uploaded.length} archivo(s)`
          : "No había nada nuevo que enviar",
      );
      report.failed.forEach(([file, message]) =>
        log("err", `${file}: ${message}`),
      );
    } catch (error) {
      log("err", String(error));
      setDb("offline");
    }
    setBusy(false);
    refresh();
  };
  const exportCsv = async (file: string) => {
    const destination = await api.pickCsvDest(file);
    if (!destination) return;
    try {
      log(
        "ok",
        `CSV guardado: ${await api.exportCsv(file, destination)} filas → ${destination}`,
      );
    } catch (error) {
      log("err", String(error));
    }
  };

  const pending = items.filter(
    (item) => item.status === "pending" || (item.status === "partial" && settings.resolution === "hour"),
  ).length;
  const empty = items.length === 0;
  const guideOpen = guidePreference ?? empty;
  const stats = preview;

  return (
    <div className="min-h-screen bg-[radial-gradient(1200px_500px_at_80%_-10%,#14304a55,transparent)]">
      <div className="mx-auto flex min-h-screen w-full max-w-6xl flex-col gap-4 px-4 py-5 sm:px-7">
        <Collapsible
          className="flex flex-col gap-4"
          open={guideOpen}
          onOpenChange={setGuidePreference}
        >
          <header className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-3">
              <svg
                viewBox="0 0 32 32"
                className="size-8 shrink-0 text-primary"
                aria-hidden="true"
              >
                <circle cx="16" cy="16" r="6" fill="currentColor" />
                <ellipse
                  cx="16"
                  cy="16"
                  rx="14"
                  ry="5.5"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.4"
                  transform="rotate(-24 16 16)"
                  opacity=".7"
                />
              </svg>
              <div>
                <h1 className="flex items-center gap-2 text-lg font-semibold">
                  IGA Meteo Importer <HelpTip k="main" big />
                </h1>
                <p className="text-xs text-muted-foreground">
                  Instituto de Geofísica y Astronomía · estación meteorológica
                </p>
              </div>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <CollapsibleTrigger className="inline-flex h-9 items-center justify-center rounded-lg border border-border bg-transparent px-3 text-sm text-muted-foreground transition-colors hover:border-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring motion-reduce:transition-none">
                {guideOpen ? "Ocultar guía" : "¿Cómo funciona?"}
              </CollapsibleTrigger>
              <div className="flex items-center gap-2">
                <Button
                  className={cn(
                    "inline-flex h-9 items-center gap-2 rounded-full border border-border bg-card px-3 text-sm transition-colors hover:border-muted-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring",
                    db === "online" && "border-success/50 text-success",
                    db === "offline" && "border-destructive/50 text-destructive",
                    db === "checking" && "text-warning",
                  )}
                  onClick={checkDb}
                  title="Comprobar conexión"
                >
                  <span
                    className={cn(
                      "size-2 rounded-full bg-warning",
                      db === "online" && "bg-success shadow-[0_0_8px_var(--success)]",
                      db === "offline" && "bg-destructive",
                    )}
                    aria-hidden="true"
                  />
                  {db === "online"
                    ? "Base de datos conectada"
                    : db === "checking"
                      ? "Comprobando…"
                      : "Sin conexión a la base de datos"}
                </Button>
                <HelpTip k="db" />
              </div>
            </div>
          </header>

          <CollapsiblePanel>
            <Card className="border-primary/30 bg-gradient-to-br from-accent to-card">
              <CardHeader>
                <CardTitle>Qué hace esta app</CardTitle>
                <CardDescription>
                  Toma los datos que genera la estación meteorológica y los
                  lleva a la base de datos del instituto. Si en ese momento no
                  hay conexión,{" "}
                  <strong className="text-foreground">
                    los guarda aquí y los envía solos cuando vuelva
                  </strong>
                  .
                </CardDescription>
              </CardHeader>
              <CardContent>
                <ol className="grid gap-3 md:grid-cols-3">
                  {STEPS.map((step) => (
                    <li
                      key={step.n}
                      className="flex gap-3 rounded-xl border border-border bg-background/70 p-3"
                    >
                      <span className="grid size-7 shrink-0 place-items-center rounded-full bg-primary font-semibold text-primary-foreground">
                        {step.n}
                      </span>
                      <span className="flex flex-col text-sm">
                        <strong>{step.t}</strong>
                        <span className="text-muted-foreground">{step.d}</span>
                      </span>
                    </li>
                  ))}
                </ol>
              </CardContent>
            </Card>
          </CollapsiblePanel>
        </Collapsible>

        <Card aria-label="Opciones de importación">
          <CardHeader className="pb-0">
            <CardTitle className="text-base">Opciones</CardTitle>
            <CardDescription>
              Configura cómo se procesan y envían los datos meteorológicos.
            </CardDescription>
          </CardHeader>
          <CardContent className="flex flex-wrap items-end gap-x-6 gap-y-4 pt-4">
            <div className="flex flex-col gap-2">
              <div className="flex items-center gap-2 text-xs font-medium uppercase tracking-wide text-muted-foreground">
                <span>Resolución</span>
                <HelpTip k="resolution" />
              </div>
              <SegmentedControl
                aria-label="Resolución"
                value={settings.resolution}
                onValueChange={(value) => {
                  if (value === "hour" || value === "original")
                    void update({ resolution: value });
                }}
                className="relative inline-flex items-center gap-1 rounded-xl border border-border bg-background p-1"
              >
                <SegmentedControlItem
                  value="hour"
                  className="inline-flex h-8 items-center justify-center rounded-lg px-3 text-sm text-muted-foreground transition-colors data-checked:bg-primary data-checked:font-semibold data-checked:text-primary-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring motion-reduce:transition-none"
                >
                  Cada hora
                </SegmentedControlItem>
                <SegmentedControlItem
                  value="original"
                  className="inline-flex h-8 items-center justify-center rounded-lg px-3 text-sm text-muted-foreground transition-colors data-checked:bg-primary data-checked:font-semibold data-checked:text-primary-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring motion-reduce:transition-none"
                >
                  Original
                </SegmentedControlItem>
              </SegmentedControl>
            </div>

            <div className="flex flex-col gap-2">
              <div className="flex items-center gap-2 text-xs font-medium uppercase tracking-wide text-muted-foreground">
                <span>Envío automático</span>
                <HelpTip k="auto" />
              </div>
              <label className="flex min-h-9 cursor-pointer items-center gap-3 text-sm">
                <Switch
                  aria-label="Envío automático"
                  checked={settings.auto_upload}
                  onCheckedChange={(checked) =>
                    void update({ auto_upload: checked })
                  }
                  className="relative inline-flex h-6 w-11 shrink-0 items-center rounded-full border border-input bg-muted transition-colors data-checked:border-primary data-checked:bg-primary focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring data-disabled:cursor-not-allowed data-disabled:opacity-50 motion-reduce:transition-none"
                >
                  <SwitchThumb className="pointer-events-none block size-4 translate-x-1 rounded-full bg-foreground shadow-sm transition-transform data-checked:translate-x-5 data-checked:bg-primary-foreground motion-reduce:transition-none" />
                </Switch>
                <span className="text-muted-foreground">
                  {settings.auto_upload ? "Activado" : "Desactivado"}
                </span>
              </label>
            </div>

            <div className="flex min-w-56 flex-1 flex-col gap-2">
              <div className="flex items-center gap-2 text-xs font-medium uppercase tracking-wide text-muted-foreground">
                <span>Carpeta vigilada</span>
                <HelpTip k="watch" />
              </div>
              <div className="flex min-w-0 items-center gap-2">
                <span
                  className="min-w-0 flex-1 truncate font-mono text-xs text-muted-foreground"
                  title={settings.watch_dir ?? ""}
                >
                  {settings.watch_dir ?? "Ninguna"}
                </span>
                <Button
                  className="inline-flex h-8 shrink-0 items-center justify-center rounded-lg border border-border px-3 text-sm text-muted-foreground transition-colors hover:border-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring motion-reduce:transition-none"
                  onClick={async () => {
                    const directory = await api.pickFolder();
                    if (directory) void update({ watch_dir: directory });
                  }}
                >
                  Elegir…
                </Button>
                {settings.watch_dir && (
                  <Button
                    className="inline-flex h-8 shrink-0 items-center justify-center rounded-lg border border-border px-3 text-sm text-muted-foreground transition-colors hover:border-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring motion-reduce:transition-none"
                    onClick={() => void update({ watch_dir: null })}
                  >
                    Quitar carpeta
                  </Button>
                )}
              </div>
            </div>

            <div className="flex flex-col gap-2">
              <div className="flex items-center gap-2 text-xs font-medium uppercase tracking-wide text-muted-foreground">
                <span className="sr-only">Envío de archivos pendientes</span>
                <HelpTip k="flush" />
              </div>
              <Button
                className="inline-flex h-9 items-center justify-center rounded-lg bg-primary px-4 text-sm font-semibold text-primary-foreground transition-colors hover:bg-primary/85 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:cursor-not-allowed disabled:opacity-45 motion-reduce:transition-none"
                disabled={busy || pending === 0}
                onClick={flush}
                pendingAnnouncement="Enviando datos"
                data-agent-confirm="Envía los registros meteorológicos pendientes a la base de datos del instituto"
              >
                {busy
                  ? "Enviando…"
                  : `Enviar pendientes${pending ? ` (${pending})` : ""}`}
              </Button>
            </div>
          </CardContent>
        </Card>

        <main className="flex flex-col gap-4">
          <section
            className={cn(
              "flex min-h-28 cursor-default items-center justify-center rounded-2xl border-2 border-dashed border-border bg-card p-4 text-center transition-colors hover:border-primary hover:bg-accent focus-within:border-primary motion-reduce:transition-none",
              empty && "min-h-48",
              drag && "border-primary bg-accent",
            )}
            aria-label="Carga de archivos"
            onClick={async () => addPaths(await api.pickFiles())}
            onDragOver={
              inTauri
                ? undefined
                : (event) => {
                    event.preventDefault();
                    setDrag(true);
                  }
            }
            onDragLeave={inTauri ? undefined : () => setDrag(false)}
            onDrop={
              inTauri
                ? undefined
                : (event) => {
                    event.preventDefault();
                    setDrag(false);
                    void addPaths(
                      registerFiles(Array.from(event.dataTransfer.files)),
                    );
                  }
            }
            data-drag-over={drag || undefined}
          >
            <div className="flex flex-col items-center gap-3">
              <div>
                <h2 className="flex flex-wrap items-center justify-center gap-2 text-lg font-semibold">
                  Suelta aquí los archivos de la estación <HelpTip k="drop" />
                </h2>
                <p className="mt-1 text-sm text-muted-foreground">
                  Archivos{" "}
                  <code className="font-mono text-primary">AAAA-MM-DD.txt</code>{" "}
                  o un <code className="font-mono text-primary">.csv</code> · o
                  examinar en el equipo
                </p>
              </div>
              <Button
                className="inline-flex h-9 items-center justify-center rounded-lg bg-primary px-4 text-sm font-semibold text-primary-foreground transition-colors hover:bg-primary/85 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring motion-reduce:transition-none"
                onClick={async (event) => {
                  event.stopPropagation();
                  await addPaths(await api.pickFiles());
                }}
              >
                Examinar archivos
              </Button>
            </div>
          </section>

          {rejected.length > 0 && (
            <section aria-label="Archivos rechazados">
              <div className="mb-2 flex flex-wrap items-center justify-between gap-3">
                <h3 className="flex items-center gap-2 text-base font-semibold">
                  Archivos rechazados <HelpTip k="rejected" />
                </h3>
                <Button
                  className="inline-flex h-8 items-center justify-center rounded-lg border border-border px-3 text-sm text-muted-foreground transition-colors hover:border-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring motion-reduce:transition-none"
                  onClick={() => setRejected([])}
                >
                  Descartar avisos
                </Button>
              </div>
              <div className="flex flex-col gap-2">
                {rejected.map((entry) => (
                  <Collapsible
                    key={`${entry.name}-${entry.reason}-${entry.issues.map((issue) => `${issue.line}-${issue.code}`).join("-")}`}
                    defaultOpen={rejected[0] === entry}
                  >
                    <Alert
                      variant="destructive"
                      className="border-destructive/40 bg-destructive/10"
                    >
                      <AlertTitle>
                        <CollapsibleTrigger className="w-full text-left font-semibold focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring">
                          {entry.name} — {entry.reason}
                        </CollapsibleTrigger>
                      </AlertTitle>
                      <CollapsiblePanel>
                        {entry.issues.length > 1 && (
                          <AlertDescription>
                            <ul className="mt-2 list-inside list-disc">
                              {entry.issues.slice(0, 8).map((issue) => (
                                <li
                                  key={`${issue.line}-${issue.code}-${issue.message}`}
                                >
                                  {issue.line ? `Línea ${issue.line}: ` : ""}
                                  {issue.message}
                                </li>
                              ))}
                            </ul>
                          </AlertDescription>
                        )}
                      </CollapsiblePanel>
                    </Alert>
                  </Collapsible>
                ))}
              </div>
            </section>
          )}

          {!empty && (
            <section aria-label="Cola de envío">
              <Card>
                <CardHeader className="flex-row items-center justify-between gap-3">
                  <div className="grid gap-1">
                    <CardTitle className="flex items-center gap-2">
                      Cola de envío <HelpTip k="queue" />
                    </CardTitle>
                    <CardDescription>
                      {items.length} día(s) · {pending} pendiente(s)
                    </CardDescription>
                  </div>
                  <Badge variant="outline">{items.length} en cola</Badge>
                </CardHeader>
                <CardContent className="flex flex-col gap-2">
                  <ul className="flex flex-col gap-2">
                    {items.map((item) => (
                      <li
                        key={item.file_name}
                        className={cn(
                          "flex flex-wrap items-center gap-2 rounded-xl border border-border bg-background p-2 transition-colors",
                          selected === item.file_name && "border-primary",
                        )}
                      >
                        <Button
                          className="flex min-w-0 flex-1 flex-wrap items-center gap-2 rounded-lg px-2 py-2 text-left text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
                          onClick={() =>
                            setSelected(
                              selected === item.file_name
                                ? null
                                : item.file_name,
                            )
                          }
                          aria-expanded={selected === item.file_name}
                          aria-label={`Vista previa de ${item.date}, ${STATUS[item.status]}`}
                        >
                          <span className="font-mono text-sm font-semibold">
                            {item.date}
                          </span>
                          <Badge variant="secondary">{item.source.toUpperCase()}</Badge>
                          <span className="text-xs text-muted-foreground">
                            {item.rows.toLocaleString("es")} filas
                          </span>
                          <Badge
                            variant="outline"
                            className={STATUS_CLASS[item.status]}
                          >
                            {STATUS[item.status]}
                          </Badge>
                          {item.error_count > 0 && (
                            <Badge
                              variant="outline"
                              className="border-warning/40 bg-warning/10 text-warning"
                            >
                              {item.error_count} descartadas
                            </Badge>
                          )}
                          <span className="min-w-28 flex-1 text-xs text-muted-foreground">
                            {item.message}
                          </span>
                        </Button>
                        <div className="flex flex-wrap items-center gap-1.5">
                          <Button
                            className="inline-flex h-8 items-center justify-center rounded-lg border border-border px-2.5 text-xs text-muted-foreground transition-colors hover:border-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring motion-reduce:transition-none"
                            onClick={() => void exportCsv(item.file_name)}
                            aria-label={`Guardar CSV de ${item.date}`}
                          >
                            Guardar CSV
                          </Button>
                          {(item.status === "error" ||
                            item.status === "duplicate") && (
                            <Button
                              className="inline-flex h-8 items-center justify-center rounded-lg border border-border px-2.5 text-xs text-muted-foreground transition-colors hover:border-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring motion-reduce:transition-none"
                              onClick={() => void api.retry(item.file_name)}
                              aria-label={`Reintentar ${item.date}`}
                            >
                              Reintentar
                            </Button>
                          )}
                          <Button
                            className="inline-flex h-8 items-center justify-center rounded-lg border border-border px-2.5 text-xs text-muted-foreground transition-colors hover:border-destructive hover:text-destructive focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring motion-reduce:transition-none"
                            onClick={() => {
                              void api.remove(item.file_name);
                              if (selected === item.file_name)
                                setSelected(null);
                            }}
                            aria-label={`Quitar ${item.date}`}
                            data-agent-confirm={`Quita el archivo ${item.file_name} de la cola de importación`}
                          >
                            Quitar
                          </Button>
                        </div>
                      </li>
                    ))}
                  </ul>
                </CardContent>
              </Card>
            </section>
          )}

          {stats && (
            <section aria-label="Vista previa">
              <Card>
                <CardHeader className="flex-row flex-wrap items-start justify-between gap-3">
                  <div className="grid gap-1">
                    <CardTitle className="flex flex-wrap items-center gap-2">
                      Vista previa ·{" "}
                      <span className="font-mono text-sm">
                        {stats.file_name}
                      </span>
                      <HelpTip k="preview" />
                    </CardTitle>
                    <CardDescription>
                      {stats.rows_total.toLocaleString("es")} registros →{" "}
                      {stats.rows_out.toLocaleString("es")} a enviar
                      {stats.temp_min != null &&
                        ` · ${stats.temp_min}–${stats.temp_max} °C`}
                    </CardDescription>
                  </div>
                  {stats.rain_total != null && (
                    <Badge variant="secondary">
                      Lluvia: {stats.rain_total} mm
                    </Badge>
                  )}
                </CardHeader>
                <CardContent className="flex flex-col gap-3">
                  {stats.notes.map((note) => (
                    <Alert
                      key={note}
                      className="border-warning/40 bg-warning/10 text-warning"
                    >
                      <AlertDescription className="text-warning">
                        {note}
                      </AlertDescription>
                    </Alert>
                  ))}
                  {stats.issues.length > 0 && (
                    <Collapsible defaultOpen>
                      <Alert className="border-warning/40 bg-warning/10">
                        <AlertTitle className="flex items-center gap-2">
                          <CollapsibleTrigger className="text-left font-semibold text-warning focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring">
                            Avisos y filas descartadas ({stats.issues.length})
                          </CollapsibleTrigger>
                          <HelpTip k="issues" />
                        </AlertTitle>
                        <CollapsiblePanel>
                          <AlertDescription>
                            <ul className="mt-2 list-inside list-disc">
                              {stats.issues.slice(0, 10).map((issue) => (
                                <li
                                  key={`${issue.line}-${issue.code}-${issue.message}`}
                                >
                                  {issue.line ? `Línea ${issue.line}: ` : ""}
                                  {issue.message}
                                </li>
                              ))}
                            </ul>
                          </AlertDescription>
                        </CollapsiblePanel>
                      </Alert>
                    </Collapsible>
                  )}
                  <div
                    className="max-h-80 overflow-auto rounded-xl border border-border"
                    tabIndex={0}
                    aria-label="Tabla de vista previa"
                  >
                    <Table className="min-w-max text-xs">
                      <TableHeader>
                        <TableRow className="border-0 hover:bg-transparent">
                          {GROUPS.map((group) => (
                            <TableHead
                              key={group.label}
                              colSpan={group.n}
                              className="sticky top-0 z-10 border-l border-border bg-secondary text-center text-[11px] uppercase tracking-wider text-primary"
                            >
                              {group.label}
                            </TableHead>
                          ))}
                        </TableRow>
                        <TableRow className="hover:bg-transparent">
                          {SHORT.map((heading, index) => (
                            <TableHead
                              key={`${heading}-${index}`}
                              className="sticky top-10 z-10 bg-secondary px-2 py-1 text-right text-xs text-muted-foreground first:text-left"
                            >
                              {heading}
                            </TableHead>
                          ))}
                        </TableRow>
                      </TableHeader>
                      <TableBody>
                        {stats.preview.map((row) => (
                          <TableRow key={`${stats.file_name}-${row[0]}`}>
                            {row.slice(0, 17).map((cell, index) => (
                              <TableCell
                                key={`${row[0]}-${index}`}
                                className="border-t border-border/70 px-2 py-1 text-right font-mono first:text-left"
                              >
                                {cell}
                              </TableCell>
                            ))}
                          </TableRow>
                        ))}
                      </TableBody>
                    </Table>
                    {stats.rows_out === 0 && (
                      <p className="m-0 p-3 text-xs text-muted-foreground">
                        Todavía no hay horas completas para mostrar.
                      </p>
                    )}
                  </div>
                </CardContent>
              </Card>
            </section>
          )}
        </main>

        <footer className="mt-auto">
          <Separator className="mb-2" />
          <Collapsible
            className="flex flex-wrap items-center gap-2"
            open={logOpen}
            onOpenChange={setLogOpen}
          >
            <CollapsibleTrigger className="flex flex-wrap items-center gap-2 text-left text-sm text-muted-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring">
              <span>Registro de actividad</span>
              {logs[0] && (
                <span
                  className={cn(
                    "font-mono text-xs",
                    logs[0].kind === "ok" && "text-success",
                    logs[0].kind === "err" && "text-destructive",
                    logs[0].kind === "warn" && "text-warning",
                  )}
                >
                  · {logs[0].t} {logs[0].msg}
                </span>
              )}
            </CollapsibleTrigger>
            <HelpTip k="log" />
            <CollapsiblePanel className="w-full">
              <ul className="mt-2 max-h-36 w-full overflow-auto text-xs text-muted-foreground">
                {logs.length ? (
                  logs.map((entry) => (
                    <li
                      key={entry.id}
                      className={cn(
                        "font-mono",
                        entry.kind === "ok" && "text-success",
                        entry.kind === "err" && "text-destructive",
                        entry.kind === "warn" && "text-warning",
                      )}
                    >
                      {entry.t} {entry.msg}
                    </li>
                  ))
                ) : (
                  <li>Sin actividad</li>
                )}
              </ul>
            </CollapsiblePanel>
          </Collapsible>
        </footer>
      </div>
    </div>
  );
}
