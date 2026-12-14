import { expect, open, test } from "nsh/test";

test("renders shell navigation and switches primary sections", async () => {
  const app = await open(".");
  await app.waitFor("发现");
  expect(app.texts()).toContain("排行榜");
  expect(app.texts()).toContain("搜索");
  expect(app.texts()).toContain("设置");
  await app.press("设置");
  await app.waitFor("外观主题");
});
