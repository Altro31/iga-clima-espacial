import { signal, Text } from "nsh";
import { Button as BaseButton, Collapsible } from "nsh/base";
import type { Rejected } from "../api";
import { Alert } from "./ui/Badge";
import { IssueList } from "./ui/IssueList";

export default function RejectedFile(props: { entry: Rejected; initiallyOpen: boolean }) {
  const open = signal(props.initiallyOpen);
  return (
    <Alert tone="destructive">
      <Collapsible
        open={open()}
        content={
          <If when={props.entry.issues.length > 1 || props.entry.issues.some((issue) => issue.message !== props.entry.reason)}>
            <IssueList issues={props.entry.issues} limit={8} class="pt-2" />
          </If>
        }
      >
        <BaseButton
          onPress={() => open.set(!open())}
          expanded={open()}
          accessibilityLabel={`${props.entry.name} — ${props.entry.reason}`}
          class="focus-visible:outline-2 focus-visible:outline-ring"
        >
          <Text class="font-semibold text-destructive">{props.entry.name} — {props.entry.reason}</Text>
        </BaseButton>
      </Collapsible>
    </Alert>
  );
}
