import { Scroll, signal, Text, View } from "nsh";
import { Button as BaseButton, Collapsible } from "nsh/base";
import type { LogEntry, LogKind } from "../state/log";
import { HelpTip } from "./ui/HelpTip";

const COLOR: Record<LogKind, string> = {
  ok: "text-success",
  warn: "text-warning",
  err: "text-destructive",
  info: "text-muted-foreground",
};

export default function ActivityLog(props: { entries: LogEntry[] }) {
  const open = signal(false);
  return (
    <View class="gap-2 border-t border-border pt-2">
      <View class="flex-row items-center gap-2">
        <BaseButton
          onPress={() => open.set(!open())}
          expanded={open()}
          accessibilityLabel="Registro de actividad"
          class="flex-1 flex-row flex-wrap items-center gap-2 focus-visible:outline-2 focus-visible:outline-ring"
        >
          <Text class="text-sm text-muted-foreground">Registro de actividad</Text>
          <If when={props.entries[0]}>
            <Text class={`text-xs ${COLOR[props.entries[0].kind]}`}>
              · {props.entries[0].t} {props.entries[0].msg}
            </Text>
          </If>
        </BaseButton>
        <HelpTip k="log" />
      </View>
      <Collapsible
        open={open()}
        content={
          <Scroll class="max-h-36">
            <If when={props.entries.length === 0}>
              <Text class="text-xs text-muted-foreground">Sin actividad</Text>
            </If>
            <Each of={props.entries} key={(entry) => entry.id}>
              {(entry) => <Text class={`text-xs ${COLOR[entry().kind]}`}>{entry().t} {entry().msg}</Text>}
            </Each>
          </Scroll>
        }
      />
    </View>
  );
}
