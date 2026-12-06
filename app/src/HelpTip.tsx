import {
  Popover,
  PopoverContent,
  PopoverDescription,
  PopoverTitle,
  PopoverTrigger,
} from "@ui-sdk/react/popover";
import { cn } from "@/lib/utils";
import { HELP, HelpKey } from "./help";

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

export default function HelpTip({ k, big }: { k: HelpKey; big?: boolean }) {
  const help = HELP[k];

  return (
    <Popover>
      <PopoverTrigger
        aria-label={HELP_LABEL[k]}
        onClick={(event) => event.stopPropagation()}
        className={cn(
          "inline-flex shrink-0 items-center justify-center rounded-full border border-muted-foreground text-xs font-semibold leading-none text-muted-foreground transition-colors hover:border-primary hover:text-primary focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring motion-reduce:transition-none",
          big ? "size-6 text-sm" : "size-5",
        )}
      >
        <span aria-hidden="true">?</span>
      </PopoverTrigger>
      <PopoverContent className="w-72 max-w-[calc(100vw-2rem)] rounded-xl border border-primary/50 bg-popover p-3 text-sm text-popover-foreground shadow-xl">
        <PopoverTitle className="mb-1 font-semibold text-primary">
          {help.title}
        </PopoverTitle>
        <PopoverDescription className="text-muted-foreground">
          {help.text}
        </PopoverDescription>
      </PopoverContent>
    </Popover>
  );
}
