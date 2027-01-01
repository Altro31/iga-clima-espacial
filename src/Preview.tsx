import { signal, Text, View } from "nsh";
import { Collapsible, DataTable, type DataTableColumn } from "nsh/base";
import type { Preview } from "./api";
import { Alert, Badge, Button, Card, HelpTip } from "./ui";

const GROUPS = [
  { label: "Registro", span: 2 },
  { label: "Viento · dirección", span: 3 },
  { label: "Viento · velocidad", span: 3 },
  { label: "Atmósfera", span: 3 },
  { label: "Lluvia", span: 3 },
  { label: "Granizo", span: 3 },
];
const COLUMNS: DataTableColumn[] = [
  "fecha y hora", "estación", "mín", "media", "máx", "mín", "media", "máx", "temp.",
  "humedad", "presión", "acum.", "duración", "intens.", "acum.", "duración", "intens.",
].map((title, index) => ({
  key: String(index),
  title,
  width: index === 0 ? 150 : index === 1 ? 90 : 72,
  align: index === 0 ? "start" : "end",
  fixed: index === 0,
}));

export default function PreviewCard(props: { preview: Preview }) {
  const open = signal(true);
  const summary = () => {
    const p = props.preview;
    const temp = p.temp_min != null ? ` · ${p.temp_min}–${p.temp_max} °C` : "";
    return `${p.rows_total.toLocaleString("es")} registros → ${p.rows_out.toLocaleString("es")} a enviar${temp}`;
  };
  return (
    <Card label="Vista previa">
      <View class="flex-row flex-wrap items-start justify-between gap-3">
        <View class="gap-1">
          <View class="flex-row flex-wrap items-center gap-2">
            <Text class="font-semibold text-foreground">Vista previa · {props.preview.file_name}</Text>
            <HelpTip k="preview" />
          </View>
          <Text class="text-sm text-muted-foreground">{summary()}</Text>
        </View>
        <If when={props.preview.rain_total != null}>
          <Badge label={`Lluvia: ${props.preview.rain_total} mm`} />
        </If>
      </View>
      <Each of={props.preview.notes}>
        {(note) => (
          <Alert tone="warning">
            <Text class="text-sm text-warning">{note()}</Text>
          </Alert>
        )}
      </Each>
      <If when={props.preview.issues.length > 0}>
        <Alert tone="warning">
          <Collapsible
            open={open()}
            class="gap-2"
            content={
              <View class="gap-1">
                <Each of={props.preview.issues.slice(0, 10)}>
                  {(issue) => (
                    <Text class="text-sm text-muted-foreground">
                      • {issue().line ? `Línea ${issue().line}: ` : ""}{issue().message}
                    </Text>
                  )}
                </Each>
              </View>
            }
          >
            <View class="flex-row items-center gap-2">
              <Button
                label={`Avisos y filas descartadas (${props.preview.issues.length})`}
                expanded={open()}
                onPress={() => open.set(!open())}
              />
              <HelpTip k="issues" />
            </View>
          </Collapsible>
        </Alert>
      </If>
      <DataTable
        accessibilityLabel="Tabla de vista previa"
        columns={COLUMNS}
        groups={[GROUPS]}
        data={props.preview.preview.map((row) => row.slice(0, 17))}
        rowHeight={28}
        class="h-80"
        classes={{
          root: "rounded-xl border border-border bg-background",
          header: "bg-secondary",
          groupCell: "items-center justify-center border-l border-border bg-secondary text-xs font-semibold uppercase text-primary",
          headerCell: "justify-center bg-secondary px-2 text-xs text-muted-foreground",
          row: "border-t border-border",
          cell: "justify-center px-2 text-xs text-foreground",
        }}
        empty={<Text class="p-3 text-xs text-muted-foreground">Todavía no hay horas completas para mostrar.</Text>}
      />
    </Card>
  );
}
