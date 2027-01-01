import { Text, View } from "nsh";
import type { Issue } from "../../api";
import { issueText } from "../../lib/format";

export function IssueList(props: { issues: Issue[]; limit: number; class?: string }) {
  return (
    <View class={`gap-1 ${props.class ?? ""}`}>
      <Each of={props.issues.slice(0, props.limit)}>
        {(issue) => <Text class="text-sm text-muted-foreground">{issueText(issue())}</Text>}
      </Each>
    </View>
  );
}
