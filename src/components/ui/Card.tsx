import type { JSX } from "nsh";
import { Text, View } from "nsh";
import type { HelpKey } from "../../help";
import { HelpTip } from "./HelpTip";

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

/** Título de una sección con su «?». */
export function CardTitle(props: { title: string; help: HelpKey }) {
  return (
    <View class="flex-row items-center gap-2">
      <Text class="font-semibold text-foreground">{props.title}</Text>
      <HelpTip k={props.help} />
    </View>
  );
}
