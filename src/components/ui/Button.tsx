import { Text } from "nsh";
import { Button as BaseButton } from "nsh/base";

const LOOK = {
  primary: ["h-9 rounded-lg bg-primary px-4 hover:bg-primary/85 active:bg-primary/75 disabled:opacity-45", "text-sm font-semibold text-primary-foreground"],
  outline: ["h-8 rounded-lg border border-border px-3 hover:border-muted-foreground active:bg-muted disabled:opacity-45", "text-sm text-muted-foreground"],
  danger: ["h-8 rounded-lg border border-border px-3 hover:border-destructive active:bg-destructive/10", "text-sm text-muted-foreground"],
} as const;

export function Button(props: {
  label: string;
  onPress: () => void;
  variant?: keyof typeof LOOK;
  disabled?: boolean;
  accessibilityLabel?: string;
  expanded?: boolean;
}) {
  const look = () => LOOK[props.variant ?? "outline"];
  return (
    <BaseButton
      onPress={props.onPress}
      disabled={props.disabled}
      expanded={props.expanded}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      class={`flex-row items-center justify-center transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring ${look()[0]}`}
    >
      <Text class={look()[1]}>{props.label}</Text>
    </BaseButton>
  );
}
