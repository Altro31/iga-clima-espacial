// La capa `ui` de la app: controles de `nsh/base` con su aspecto.
import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { Button as BaseButton, Popover } from "nsh/base";
import { HELP, type HelpKey } from "./help";

const FOCUS = "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring";

const BUTTON = {
  primary: ["h-9 rounded-lg bg-primary px-4 hover:bg-primary/85 active:bg-primary/75 disabled:opacity-45", "text-sm font-semibold text-primary-foreground"],
  outline: ["h-8 rounded-lg border border-border px-3 hover:border-muted-foreground active:bg-muted disabled:opacity-45", "text-sm text-muted-foreground"],
  danger: ["h-8 rounded-lg border border-border px-3 hover:border-destructive active:bg-destructive/10", "text-sm text-muted-foreground"],
} as const;

export function Button(props: {
  label: string;
  onPress: () => void;
  variant?: keyof typeof BUTTON;
  disabled?: boolean;
  accessibilityLabel?: string;
  expanded?: boolean;
}) {
  const look = () => BUTTON[props.variant ?? "outline"];
  return (
    <BaseButton
      onPress={props.onPress}
      disabled={props.disabled}
      expanded={props.expanded}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      class={`flex-row items-center justify-center transition-colors ${FOCUS} ${look()[0]}`}
    >
      <Text class={look()[1]}>{props.label}</Text>
    </BaseButton>
  );
}

export function Card(props: { children: JSX.Element; class?: string; label?: string }) {
  return (
    <View
      accessibilityLabel={props.label}
      class={`gap-3 rounded-(--radius) border border-border bg-card p-4 ${props.class ?? ""}`}
    >
      {props.children}
    </View>
  );
}

const TONE = {
  neutral: ["border-border bg-muted", "text-muted-foreground"],
  warning: ["border-warning/40 bg-warning/10", "text-warning"],
  info: ["border-info/40 bg-info/10", "text-info"],
  success: ["border-success/40 bg-success/10", "text-success"],
  destructive: ["border-destructive/40 bg-destructive/10", "text-destructive"],
} as const;
export type Tone = keyof typeof TONE;

export function Badge(props: { label: string; tone?: Tone }) {
  return (
    <View class={`rounded-full border px-2 py-0.5 ${TONE[props.tone ?? "neutral"][0]}`}>
      <Text class={`text-xs font-medium ${TONE[props.tone ?? "neutral"][1]}`}>{props.label}</Text>
    </View>
  );
}

export function Alert(props: { tone: Tone; children: JSX.Element }) {
  return <View class={`gap-2 rounded-xl border p-3 ${TONE[props.tone][0]}`}>{props.children}</View>;
}

export function SectionLabel(props: { label: string; help: HelpKey }) {
  return (
    <View class="flex-row items-center gap-2">
      <Text class="text-xs font-medium uppercase tracking-wide text-muted-foreground">{props.label}</Text>
      <HelpTip k={props.help} />
    </View>
  );
}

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
          class={`size-5 items-center justify-center rounded-full border border-muted-foreground hover:border-primary ${FOCUS}`}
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
