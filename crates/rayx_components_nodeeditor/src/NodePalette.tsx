// Searchable, categorized floating node palette for spawning nodes onto the graph canvas.

import { Scroll, signal, Text, View } from "nsh";
import { Input } from "nsh/base";
import { nodeAccentClass, type NodePaletteItem, type Point2D } from "./types";

export interface NodePaletteProps {
  open: boolean;
  palette: NodePaletteItem[];
  position: Point2D;
  onSelect: (item: NodePaletteItem) => void;
  onClose: () => void;
}

interface PaletteGroup {
  category: string;
  items: NodePaletteItem[];
}

export function NodePalette(props: NodePaletteProps) {
  const query = signal("");

  const groups = (): PaletteGroup[] => {
    const needle = query().trim().toLowerCase();
    const filtered = needle
      ? props.palette.filter(
          (item) =>
            item.label.toLowerCase().includes(needle) ||
            item.kind.toLowerCase().includes(needle) ||
            item.category.toLowerCase().includes(needle) ||
            (item.description ?? "").toLowerCase().includes(needle),
        )
      : props.palette;

    const byCategory = new Map<string, NodePaletteItem[]>();
    for (const item of filtered) {
      const cat = item.category || "General";
      const list = byCategory.get(cat);
      if (list) {
        list.push(item);
      } else {
        byCategory.set(cat, [item]);
      }
    }

    const out: PaletteGroup[] = [];
    for (const [category, items] of byCategory.entries()) {
      out.push({ category, items });
    }
    return out;
  };

  return (
    <If when={props.open}>
      <View
        testID="node-palette"
        accessibilityLabel="Add node palette"
        style={{
          position: "absolute",
          left: Math.max(8, Math.round(props.position.x)),
          top: Math.max(8, Math.round(props.position.y)),
          width: 264,
          maxHeight: 320,
          zIndex: 40,
        }}
        class="rounded-default bg-surface-overlay border border-surface-border overflow-hidden"
      >
        <View class="flex-row items-center gap-gap2 p-inset2 border-b border-surface-border-muted bg-surface-panel1">
          <Input
            testID="node-palette-search"
            accessibilityLabel="Search nodes"
            placeholder="Search nodes..."
            value={query()}
            onChange={(e) => query.set(e.value)}
            class="flex-1 h-7 px-inset2 rounded-small bg-surface-panel2 border border-surface-border-muted text-surface-text text-small-regular"
          />
          <View
            testID="node-palette-close"
            role="button"
            accessibilityLabel="Close node palette"
            onPress={() => {
              query.set("");
              props.onClose();
            }}
            class="w-6 h-6 rounded-small items-center justify-center hover:bg-intent-neutral-bg-hover"
            style={{ cursor: "pointer" }}
          >
            <Text class="text-surface-text-muted text-small-regular">×</Text>
          </View>
        </View>

        <Scroll class="p-inset2" style={{ maxHeight: 268 }}>
          <If
            when={groups().length > 0}
            else={
              <View class="py-inset4 items-center justify-center">
                <Text class="text-surface-text-subtle text-small-regular">No matching nodes</Text>
              </View>
            }
          >
            <View class="gap-gap2">
              <Each of={groups()} key={(g) => g.category}>
                {(group) => (
                  <View class="gap-gap1">
                    <Text class="px-inset2 text-surface-text-subtle text-small-title1-bold">
                      {group().category}
                    </Text>
                    <Each of={group().items} key={(item) => item.kind}>
                      {(item) => (
                        <View
                          testID={`node-palette-item-${item().kind}`}
                          role="button"
                          accessibilityLabel={item().label}
                          onPress={() => {
                            query.set("");
                            props.onSelect(item());
                          }}
                          class="flex-row items-center gap-gap2 px-inset2 py-inset1 rounded-small hover:bg-intent-neutral-bg-hover active:bg-intent-neutral-bg-selected"
                          style={{ cursor: "pointer" }}
                        >
                          <View
                            class={`w-2 h-2 rounded-full ${nodeAccentClass(
                              item().kind,
                              item().category,
                            )}`}
                          />
                          <View class="flex-1">
                            <Text class="text-surface-text text-small-regular line-clamp-1">
                              {item().label}
                            </Text>
                            <If when={Boolean(item().description)}>
                              <Text class="text-surface-text-subtle text-small-regular line-clamp-1">
                                {item().description ?? ""}
                              </Text>
                            </If>
                          </View>
                        </View>
                      )}
                    </Each>
                  </View>
                )}
              </Each>
            </View>
          </If>
        </Scroll>
      </View>
    </If>
  );
}
