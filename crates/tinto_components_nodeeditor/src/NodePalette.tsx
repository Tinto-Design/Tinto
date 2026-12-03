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
        class="rounded-(--tinto.nodeeditor.radius) bg-(--tinto.nodeeditor.overlay.bg) border border-(--tinto.nodeeditor.overlay.border) overflow-hidden"
      >
        <View class="flex-row items-center gap-2 p-2 border-b border-(--tinto.nodeeditor.node.border-muted) bg-(--tinto.nodeeditor.node.bg)">
          <Input
            testID="node-palette-search"
            accessibilityLabel="Search nodes"
            placeholder="Search nodes..."
            value={query()}
            onChange={(e) => query.set(e.value)}
            class="flex-1 h-7 px-2 rounded-(--tinto.nodeeditor.radius-small) bg-(--tinto.nodeeditor.input.bg) border border-(--tinto.nodeeditor.node.border-muted) text-(--tinto.nodeeditor.text) text-xs"
          />
          <View
            testID="node-palette-close"
            role="button"
            accessibilityLabel="Close node palette"
            onPress={() => {
              query.set("");
              props.onClose();
            }}
            class="w-6 h-6 rounded-(--tinto.nodeeditor.radius-small) items-center justify-center hover:bg-(--tinto.nodeeditor.hover.bg)"
            style={{ cursor: "pointer" }}
          >
            <Text class="text-(--tinto.nodeeditor.text-muted) text-xs">×</Text>
          </View>
        </View>

        <Scroll class="p-2" style={{ maxHeight: 268 }}>
          <If
            when={groups().length > 0}
            else={
              <View class="py-4 items-center justify-center">
                <Text class="text-(--tinto.nodeeditor.text-subtle) text-xs">No matching nodes</Text>
              </View>
            }
          >
            <View class="gap-2">
              <Each of={groups()} key={(g) => g.category}>
                {(group) => (
                  <View class="gap-1">
                    <Text class="px-2 text-(--tinto.nodeeditor.text-subtle) text-xs font-semibold">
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
                          class="flex-row items-center gap-2 px-2 py-1 rounded-(--tinto.nodeeditor.radius-small) hover:bg-(--tinto.nodeeditor.hover.bg) active:bg-(--tinto.nodeeditor.selected.bg)"
                          style={{ cursor: "pointer" }}
                        >
                          <View
                            class={`w-2 h-2 rounded-full ${nodeAccentClass(
                              item().kind,
                              item().category,
                            )}`}
                          />
                          <View class="flex-1">
                            <Text class="text-(--tinto.nodeeditor.text) text-xs line-clamp-1">
                              {item().label}
                            </Text>
                            <If when={Boolean(item().description)}>
                              <Text class="text-(--tinto.nodeeditor.text-subtle) text-xs line-clamp-1">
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
