// The Tinto gallery: Tinto's components as the Figma file shows them, in code. Its screens are TSX
// (hot reload); the components are Rust (`tinto_components`), imported from Tinto's library set,
// `tinto/components`, which the app's crate serves.
import { mount, signal } from "nsh";
import { TintoAppBuilder, ThemeService } from "tinto-gallery/native";
import { Gallery, type GalleryTheme, type TintoStart } from "./src/gallery";
import tintoLook from "./themes/tinto.look.json";

// Tinto's start, with the four services the host requires (platform state, suspension, assets and
// fonts) and the theme service (`addTheme`, which follows the system's light or dark): the
// crate's `tinto` features. The theme service picks before `mount`, so the first frame already
// shows the system's light or dark. The pages draw while Tinto starts; a start that fails says why
// in the toolbar.
const tinto = signal<TintoStart>("starting");
const theme = signal<GalleryTheme | null>(null);
new TintoAppBuilder()
  .addPlatform()
  .addSuspension()
  .addAssets()
  .addFonts()
  .addTheme((options) => options.lookJson(JSON.stringify(tintoLook)))
  .start()
  .then((services) => {
    // The toolbar's pickers follow the theme service's snapshot.
    const service = services.getRequiredService(ThemeService);
    theme.set({ service, snapshot: service.current() });
    service.onChange((snapshot) => theme.set({ service, snapshot }));
    tinto.set("started");
  })
  .catch((error) => tinto.set(`Tinto did not start: ${error}`));

mount(() => <Gallery tinto={tinto()} theme={theme()} />);
