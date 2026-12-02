// A props-only component built with Tinto's component library (`tinto/components`).
import { Text, View } from "nsh";
import { Button } from "tinto/components";

export interface GreetingCardProps {
  /** Heading shown at the top of the card. */
  title: string;
  /** Optional supporting copy beneath the heading. */
  body?: string;
  /** Visual emphasis of the card's action button. */
  variant?: "primary" | "ghost";
  /** Label on the action button. */
  actionLabel?: string;
  /** Called when the user presses the action button. */
  onAction?: () => void;
}

/** A simple greeting card with an optional action button. */
export function GreetingCard(props: GreetingCardProps) {
  return (
    <View
      class="bg-surface-panel1 border border-surface-border-muted p-inset5 gap-gap3"
      style={{ borderRadius: 10 }}
    >
      <Text class="text-surface-text" style={{ fontSize: 18, fontWeight: "600" }}>
        {props.title}
      </Text>
      {props.body ? (
        <Text class="text-surface-text-muted" style={{ fontSize: 14 }}>
          {props.body}
        </Text>
      ) : null}
      {props.actionLabel ? (
        <View class="flex-row">
          <Button
            testID="greeting-action"
            text={props.actionLabel}
            variant={props.variant ?? "primary"}
            onPress={props.onAction}
          />
        </View>
      ) : null}
    </View>
  );
}
