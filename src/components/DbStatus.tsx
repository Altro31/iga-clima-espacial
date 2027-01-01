import { Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import type { DbStatus as Status } from "../state/connection";

const LOOK: Record<Status, [string, string, string]> = {
  online: ["Base de datos conectada", "border-success/50", "bg-success"],
  checking: ["Comprobando…", "border-border", "bg-warning"],
  offline: ["Sin conexión a la base de datos", "border-destructive/50", "bg-destructive"],
};

export default function DbStatus(props: { status: Status; onPress: () => void }) {
  return (
    <BaseButton
      onPress={props.onPress}
      accessibilityLabel={LOOK[props.status][0]}
      accessibilityHint="Comprobar conexión"
      class={`h-9 flex-row items-center gap-2 rounded-full border bg-card px-3 focus-visible:outline-2 focus-visible:outline-ring ${LOOK[props.status][1]}`}
    >
      <View class={`size-2 rounded-full ${LOOK[props.status][2]}`} />
      <Text class="text-sm text-foreground">{LOOK[props.status][0]}</Text>
    </BaseButton>
  );
}
