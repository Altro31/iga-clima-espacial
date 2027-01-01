import { platform, Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import type { QueueItem } from "../api";
import { STATUS } from "./status";
import { Badge } from "./ui/Badge";
import { Button } from "./ui/Button";

export default function QueueRow(props: {
  item: QueueItem;
  held: boolean;
  selected: boolean;
  onToggle: () => void;
  onSaveCsv: () => void;
  onRetry: () => void;
  onRemove: () => void;
}) {
  return (
    <View
      class={`flex-row flex-wrap items-center gap-2 rounded-xl border bg-background p-2 ${props.selected ? "border-primary" : "border-border"}`}
    >
      <BaseButton
        onPress={props.onToggle}
        expanded={props.selected}
        accessibilityLabel={`Vista previa de ${props.item.date}, ${STATUS[props.item.status].label}`}
        class="min-w-0 flex-1 flex-row flex-wrap items-center gap-2 rounded-lg p-2 focus-visible:outline-2 focus-visible:outline-ring"
      >
        <Text class="text-sm font-semibold text-foreground">{props.item.date}</Text>
        <Badge label={props.item.source.toUpperCase()} />
        <Text class="text-xs text-muted-foreground">{props.item.rows.toLocaleString("es")} filas</Text>
        <Badge label={STATUS[props.item.status].label} tone={STATUS[props.item.status].tone} />
        <If when={props.item.error_count > 0}>
          <Badge label={`${props.item.error_count} descartadas`} tone="warning" />
        </If>
        <Text class="flex-1 text-xs text-muted-foreground">
          {props.held && props.item.status !== "uploaded" && props.item.status !== "duplicate"
            ? "Ya se subió «Cada hora»: se envía con esa resolución."
            : props.item.message}
        </Text>
      </BaseButton>
      <View class="flex-row flex-wrap items-center gap-1.5">
        <Button
          label={platform.desktop ? "Guardar CSV" : "Compartir CSV"}
          accessibilityLabel={`Guardar CSV de ${props.item.date}`}
          onPress={props.onSaveCsv}
        />
        <If when={props.item.status === "error" || props.item.status === "duplicate"}>
          <Button label="Reintentar" accessibilityLabel={`Reintentar ${props.item.date}`} onPress={props.onRetry} />
        </If>
        <Button
          variant="danger"
          label="Quitar"
          accessibilityLabel={`Quitar ${props.item.date}`}
          onPress={props.onRemove}
        />
      </View>
    </View>
  );
}
