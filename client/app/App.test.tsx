// The Rust root tested from TypeScript: `nsh test` runs this file in a
// headless runner it builds with the crate, and `open(".")` starts the root
// (`nsh.json` "root").
import { expect, open, test } from "nsh/test";

test("renders HG Videos discover shell and switches tabs", async () => {
  const app = await open(".");
  await app.waitFor("发现");
  await app.press("榜单");
  await app.waitFor("热播榜");
  expect(app.texts()).toContain("推荐榜");
});
