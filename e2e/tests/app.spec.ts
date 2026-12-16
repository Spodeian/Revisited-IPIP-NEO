import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

// egui draws to a <canvas>; egui-web-accesskit mirrors its widgets into an invisible ARIA tree,
// which is what screen readers read and what these tests drive. Controls are activated the way
// assistive technology does it: a DOM click event, not a mouse click at a position.

const press = (page: Page, name: string | RegExp) =>
  page.getByRole("button", { name }).first().dispatchEvent("click");

const progress = (page: Page, item: number) =>
  expect(page.getByRole("progressbar")).toHaveAccessibleName(new RegExp(`Item #${item} of 221`));

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByRole("button", { name: /Strongly Disagree/ })).toBeAttached();
}

// Every test fails if its page logged an error: wasm panics show up here first.
let errors: string[] = [];
test.beforeEach(({ page }) => {
  errors = [];
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(e.message));
});
test.afterEach(() => expect(errors).toEqual([]));

test("an answer moves to the next item, and Prev goes back", async ({ page }) => {
  await open(page);
  await progress(page, 1);
  await press(page, /\[4\] Agree/);
  await progress(page, 2);
  await press(page, /Prev/);
  await progress(page, 1);
});

test("saved answers are still there after a reload", async ({ page }) => {
  await open(page);
  await press(page, /\[2\] Disagree/);
  await progress(page, 2);
  await press(page, /\[3\] Neutral/);
  await progress(page, 3);
  // Saving is debounced; wait for the write itself rather than for a fixed time.
  await expect.poll(() => savedRecords(page)).toBeGreaterThan(0);
  await page.reload();
  await expect(page.getByRole("button", { name: /Strongly Disagree/ })).toBeAttached();
  await progress(page, 3);
});

test("answering every item shows the results, which can be downloaded", async ({ page }) => {
  test.setTimeout(240_000);
  await open(page);
  for (let item = 1; item < 221; item++) {
    await press(page, /\[3\] Neutral/);
    await progress(page, item + 1);
  }
  await press(page, /\[3\] Neutral/);
  await expect(page.getByText("Assessment Results").first()).toBeAttached();
  const download = page.waitForEvent("download");
  await press(page, /Download File/);
  expect((await download).suggestedFilename()).toMatch(/results/);
});

test("a backup of the answers can be saved", async ({ page }) => {
  await open(page);
  const download = page.waitForEvent("download");
  await press(page, /Save \.bson Backup/);
  expect((await download).suggestedFilename()).toMatch(/\.bson$/);
});

test("the page has no detectable accessibility violations", async ({ page }) => {
  await open(page);
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(" ")}`)).toEqual([]);
});

function savedRecords(page: Page) {
  return page.evaluate(async () => {
    let count = 0;
    for (const { name } of await indexedDB.databases()) {
      const db = await new Promise<IDBDatabase>((ok) => {
        indexedDB.open(name!).onsuccess = (e) => ok((e.target as IDBOpenDBRequest).result);
      });
      for (const store of db.objectStoreNames) {
        count += await new Promise<number>((ok) => {
          const request = db.transaction(store).objectStore(store).count();
          request.onsuccess = () => ok(request.result);
        });
      }
      db.close();
    }
    return count;
  });
}
