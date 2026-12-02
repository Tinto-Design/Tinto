// The app's composition root and state, beside `App.tsx`: Tinto is installed as a Rust `nshm`
// (`"dependencies": { "tinto": ... }` in `nsh.json`), with zero app-owned Rust code.
import { signal } from "nsh";
import { TintoAppBuilder, ThemeService } from "tinto";

/** Adds the app's services to `builder`: the four the host requires plus Tinto's theme service. */
export function configure(builder: TintoAppBuilder): TintoAppBuilder {
  return builder
    .addPlatform()
    .addSuspension()
    .addAssets()
    .addFonts()
    .addTheme();
}

/** How Tinto's startup went. */
export const status = signal("Starting");
/** Active color mode reported by `ThemeService`. */
export const colorMode = signal("system");
/** How many times the primary action button was pressed. */
export const presses = signal(0);

/** Starts Tinto on the current surface. */
export function start() {
  configure(new TintoAppBuilder())
    .start()
    .then((services) => {
      const theme = services.getRequiredService(ThemeService);
      const updateMode = (snapshot: ReturnType<ThemeService["current"]>) => {
        const axis = snapshot.modifiers?.find((m) => m.name === "colorMode");
        colorMode.set(axis?.selected ?? "light");
      };
      updateMode(theme.current());
      theme.onChange(updateMode);
      status.set("Ready");
    })
    .catch((error) => status.set(`Failed: ${error}`));
}

/** Increments the press counter. */
export function press() {
  presses.set(presses() + 1);
}

/** Resets the press counter to zero. */
export function reset() {
  presses.set(0);
}
