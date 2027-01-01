import { Text, View } from "nsh";
import type { Queue } from "../state/queue";
import QueueRow from "./QueueRow";
import { Badge } from "./ui/Badge";
import { Card, CardTitle } from "./ui/Card";

export default function QueueCard(props: { queue: Queue }) {
  return (
    <Card label="Cola de envío">
      <View class="flex-row items-center justify-between gap-3">
        <View class="gap-1">
          <CardTitle title="Cola de envío" help="queue" />
          <Text class="text-sm text-muted-foreground">
            {props.queue.items().length} día(s) · {props.queue.pending()} pendiente(s)
          </Text>
        </View>
        <Badge label={`${props.queue.items().length} en cola`} />
      </View>
      <Each of={props.queue.items()} key={(item) => item.file_name}>
        {(item) => (
          <QueueRow
            item={item()}
            held={props.queue.held(item())}
            selected={props.queue.selected() === item().file_name}
            onToggle={() => props.queue.toggle(item().file_name)}
            onSaveCsv={() => void props.queue.saveCsv(item().file_name)}
            onRetry={() => void props.queue.retry(item().file_name)}
            onRemove={() => void props.queue.remove(item().file_name)}
          />
        )}
      </Each>
    </Card>
  );
}
