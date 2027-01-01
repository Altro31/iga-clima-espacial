// Solo monta la ventana y coloca las secciones. El estado vive en `src/state/`.
import { mount, Scroll, signal, View } from "nsh";
import { Window } from "nsh/desktop";
import ActivityLog from "./src/components/ActivityLog";
import DropZone from "./src/components/DropZone";
import Header from "./src/components/Header";
import Options from "./src/components/Options";
import PreviewCard from "./src/components/PreviewCard";
import QueueCard from "./src/components/QueueCard";
import RejectedFiles from "./src/components/RejectedFiles";
import UpdateReady from "./src/components/UpdateReady";
import { createImporter } from "./src/state/importer";

function App() {
  const { log, settings, queue, connection, imports, sync, updates } = createImporter();
  const dragging = signal(false);

  return (
    <View
      class="flex-1 bg-background"
      onFileDragEnter={() => dragging.set(true)}
      onFileDragLeave={() => dragging.set(false)}
      onFileDrop={({ uris }) => {
        dragging.set(false);
        if (uris.length) void imports.enqueue(uris);
      }}
    >
      <Scroll class="flex-1">
        <View class="w-full max-w-6xl gap-4 self-center px-4 py-5 pt-[env(safe-area-inset-top)] sm:px-7">
          <Header empty={queue.empty()} connection={connection} />
          <If when={updates.ready()}>
            <UpdateReady onRestart={updates.restart} />
          </If>
          <Options settings={settings} queue={queue} sync={sync} />
          <DropZone large={queue.empty()} dragging={dragging()} onPick={() => void imports.pick()} />
          <If when={imports.rejected().length > 0}>
            <RejectedFiles entries={imports.rejected()} onDismiss={imports.dismiss} />
          </If>
          <If when={!queue.empty()}>
            <QueueCard queue={queue} />
          </If>
          <If when={queue.currentPreview()}>{(current) => <PreviewCard preview={current()} />}</If>
          <ActivityLog entries={log.entries()} />
        </View>
      </Scroll>
    </View>
  );
}

mount(() => <Window id="main">{App}</Window>);
