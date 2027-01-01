import { Text } from "nsh";
import { Radio, RadioGroup } from "nsh/base";

export function SegmentedControl<T extends string>(props: {
  accessibilityLabel: string;
  options: readonly { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
}) {
  return (
    <RadioGroup accessibilityLabel={props.accessibilityLabel} class="flex-row gap-1 rounded-xl border border-border bg-background p-1">
      <Each of={props.options}>
        {(option) => (
          <Radio
            checked={props.value === option().value}
            onChange={() => props.onChange(option().value)}
            accessibilityLabel={option().label}
            class="group h-8 justify-center rounded-lg px-3 checked:bg-primary focus-visible:outline-2 focus-visible:outline-ring"
          >
            <Text class="text-sm text-muted-foreground group-checked:font-semibold group-checked:text-primary-foreground">
              {option().label}
            </Text>
          </Radio>
        )}
      </Each>
    </RadioGroup>
  );
}
