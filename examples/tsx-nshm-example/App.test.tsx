// Runs in NSH's headless runner built from the `tinto` Rust nshm alone (no app-owned Rust crate).
import { expect, open, test } from "nsh/test";

test("starts Tinto from the tinto nshm and renders tinto/components", async () => {
  const app = await open("./App.tsx");
  await app.waitFor("text:Ready");
  expect(app.texts()).toContain("Tinto TSX nshm Example");
  expect(app.texts()).toContain("Pure TSX with Tinto nshm");
  expect(
    app.texts().some((line) => line === "theme light" || line === "theme dark"),
  ).toBe(true);
  await app.press("text:Increment");
  await app.waitFor("text:Pressed 1 times with zero app-owned Rust code.");
  await app.press("text:Reset");
  await app.waitFor("text:Pressed 0 times with zero app-owned Rust code.");
});
