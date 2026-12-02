// A pure-TSX Tinto app using `tinto` as an NSH module (`nshm`): no app-owned Rust crate.
import { mount, Text, View } from "nsh";
import { Button } from "tinto/components";
import { colorMode, press, presses, reset, start, status } from "./App.ts";
import { GreetingCard } from "./src/GreetingCard";

function App() {
  return (
    <View class="flex-1 bg-surface-app p-inset7 gap-gap5">
      <Text class="text-surface-text" style={{ fontSize: 24, fontWeight: "700" }}>
        Tinto TSX nshm Example
      </Text>
      <View class="flex-row items-center gap-gap3">
        <Text class="text-surface-text-muted" style={{ fontSize: 14 }}>{status()}</Text>
        <Text class="text-surface-text-muted" style={{ fontSize: 14 }}>{`theme ${colorMode()}`}</Text>
      </View>
      <GreetingCard
        title="Pure TSX with Tinto nshm"
        body={`Pressed ${presses()} times with zero app-owned Rust code.`}
        actionLabel="Increment"
        onAction={press}
      />
      <View class="flex-row items-center gap-gap3">
        <Button testID="reset" text="Reset" variant="ghost" onPress={reset} />
      </View>
    </View>
  );
}

start();
mount(App);
