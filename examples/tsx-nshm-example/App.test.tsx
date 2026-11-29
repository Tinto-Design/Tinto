// Runs in NSH's headless runner built from the `rayx` Rust nshm alone (no app-owned Rust crate).
import { expect, open, test } from "nsh/test";

test("starts RayX from the rayx nshm and renders rayx/components", async () => {
  const app = await open("./App.tsx");
  await app.waitFor("text:Ready");
  expect(app.texts()).toContain("RayX TSX nshm Example");
  expect(app.texts()).toContain("Pure TSX with RayX nshm");
  expect(
    app.texts().some((line) => line === "theme light" || line === "theme dark"),
  ).toBe(true);
  await app.press("text:Increment");
  await app.waitFor("text:Pressed 1 times with zero app-owned Rust code.");
  await app.press("text:Reset");
  await app.waitFor("text:Pressed 0 times with zero app-owned Rust code.");
});
