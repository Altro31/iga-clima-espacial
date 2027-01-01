import { Text, View } from "nsh";
import { Popover } from "nsh/base";
import { HELP, type HelpKey } from "../../help";

const HELP_LABEL: Record<HelpKey, string> = {
  main: "Ayuda sobre la aplicación",
  db: "Ayuda sobre la conexión",
  drop: "Ayuda sobre la selección",
  resolution: "Ayuda sobre la agregación",
  auto: "Ayuda sobre la automatización",
  watch: "Ayuda sobre la vigilancia",
  flush: "Ayuda sobre la transferencia",
  queue: "Ayuda sobre el seguimiento",
  preview: "Ayuda sobre el resultado",
  csv: "Ayuda sobre la exportación",
  issues: "Ayuda sobre la calidad de datos",
  rejected: "Ayuda sobre archivos incompatibles",
  log: "Ayuda sobre el historial",
};

export function HelpTip(props: { k: HelpKey }) {
  return (
    <Popover
      offset={6}
      popupClass="w-72 gap-1 rounded-xl border border-primary/50 bg-popover p-3 shadow-xl"
      trigger={
        <View
          role="button"
          accessibilityLabel={HELP_LABEL[props.k]}
          class="size-5 items-center justify-center rounded-full border border-muted-foreground hover:border-primary focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
        >
          <Text class="text-xs font-semibold text-muted-foreground">?</Text>
        </View>
      }
    >
      <Text class="font-semibold text-primary">{HELP[props.k].title}</Text>
      <Text class="text-sm text-muted-foreground">{HELP[props.k].text}</Text>
    </Popover>
  );
}
