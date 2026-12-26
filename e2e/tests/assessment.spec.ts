import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";

// Every test fails if its page logged an error: wasm panics show up here first.
let errors: string[] = [];
test.beforeEach(({ page }) => {
  errors = [];
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(e.message));
});
test.afterEach(() => expect(errors).toEqual([]));

const response = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true });
const item = (page: Page, n: number) =>
  expect(page.getByRole("heading", { name: `Item ${n}`, exact: true })).toBeVisible();

async function open(page: Page) {
  await page.goto("/assessment");
  await expect(response(page, "Agree")).toBeEnabled();
}

test("an answer moves to the next item, by click or key, and can be revisited", async ({ page }) => {
  await open(page);
  await item(page, 1);
  await response(page, "Agree").click();
  await item(page, 2);
  await page.keyboard.press("2");
  await item(page, 3);
  await page.keyboard.press("ArrowLeft");
  await item(page, 2);
  await expect(response(page, "Disagree")).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("Control+z");
  await expect(page.getByText("1 of 221 answered")).toBeVisible();
});

test("saved answers are still there after a reload", async ({ page }) => {
  await open(page);
  await response(page, "Disagree").click();
  await response(page, "Neutral").click();
  await item(page, 3);
  // Saving is asynchronous; wait for the write itself rather than for a fixed time.
  await expect.poll(() => saved(page)).toMatch(/"current_focus_idx":\s*2/);
  await page.reload();
  await expect(response(page, "Agree")).toBeEnabled();
  await item(page, 3);
  await expect(page.getByText("2 of 221 answered")).toBeVisible();
});

// The v1.6.2 builds kept the answers under this key, as the fixture the migration tests use.
test("an assessment saved by the previous app resumes, with its theme", async ({ page }) => {
  const old = readFileSync("../crates/shared/tests/fixtures/ipip_neo_v1_6_2.json", "utf8");
  await page.addInitScript((raw) => localStorage.setItem("revisited_ipip_neo_state", raw), old);
  await open(page);
  await expect(page.locator("html")).toHaveAttribute("data-theme", "high-contrast-dark");
  await expect(page.locator("html")).toHaveAttribute("data-dyslexia", "true");
  await expect(page.getByText(/^[1-9]\d* of \d+ answered$/)).toBeVisible();
});

test("a new visitor keeps the browser's light preference after saving", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await open(page);
  await response(page, "Agree").click();
  await page.reload();
  await expect(page.getByText("1 of 221 answered")).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
});

test("answering everything leads to results that can be exported and imported", async ({ page }) => {
  await open(page);
  // The rapid protocol: the same flow with half the items.
  await page.getByLabel(/Rapid/).check();
  await expect(page.getByText("0 of 112 answered")).toBeVisible();
  const done = page.getByRole("link", { name: "All answered: see your results" });
  // Dispatched in the page: 112 round trips would be most of the suite's time.
  await page.evaluate(async () => {
    const link = () => document.querySelector('.card a[href="/results"]');
    for (let i = 0; i < 221 && !link(); i++) {
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "4", bubbles: true }));
      await new Promise(requestAnimationFrame);
    }
  });
  await expect(done).toBeVisible();
  await expect.poll(() => saved(page)).toMatch(/"admin_mode":\s*"Rapid112"/);
  await done.click();
  await expect(page.getByText(/112 of 112 items answered/)).toBeVisible();
  await expect(page.getByRole("row")).toHaveCount(38);

  await page.getByRole("button", { name: "Save a snapshot" }).click();
  await page.getByLabel("Compare with").selectOption({ index: 1 });
  await expect(page.getByRole("columnheader", { name: "Change" })).toBeVisible();

  const download = page.waitForEvent("download");
  await page.getByRole("button", { name: "CSV" }).click();
  const file = await download;
  expect(file.suggestedFilename()).toBe("ipip_neo_tga_results.csv");

  await open(page);
  await page.getByText("Your data").click();
  await page.getByRole("button", { name: "Reset the assessment" }).click();
  const kept = () => page.evaluate(() => [localStorage.getItem("revisited_ipip_neo_state"), localStorage.getItem("app")]);
  await page.evaluate(() => {
    localStorage.setItem("revisited_ipip_neo_state", "old answers");
    localStorage.setItem("app", "old answers");
  });
  await page.getByRole("button", { name: "Yes, clear them" }).click();
  await expect(page.getByText(/^0 of \d+ answered$/)).toBeVisible();
  await expect.poll(kept).toEqual([null, null]);
  await page.getByLabel(/Restore from a backup file/).setInputFiles(await file.path());
  await expect(page.getByText(/Restored \d+ answers/)).toBeVisible();
});

test("a shared link shows those results and leaves your own alone", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await open(page);
  await response(page, "Strongly Agree").click();
  await item(page, 2);
  await expect.poll(() => saved(page)).toMatch(/"current_focus_idx":\s*1/);
  await page.goto("/results");
  await page.getByRole("button", { name: "Copy a share link" }).click();
  await expect(page.getByText("Share link copied.")).toBeVisible();
  const link = new URL(await page.evaluate(() => navigator.clipboard.readText()));

  const other = await context.browser()!.newContext();
  const friend = await other.newPage();
  friend.on("pageerror", (e) => errors.push(e.message));
  // Earlier versions shared `/#r=…`, which must still open.
  await friend.goto(`${new URL(page.url()).origin}/${link.hash}`);
  await expect(friend.getByText("You are viewing shared results.")).toBeVisible();
  await expect(friend.getByText(/1 of 221 items answered/)).toBeVisible();
  await expect(friend.getByRole("button", { name: "Save a snapshot" })).toBeDisabled();
  await friend.getByRole("link", { name: "See your own results" }).click();
  await expect(friend.getByText(/0 of 221 items answered/)).toBeVisible();
  await other.close();
});

test("the skip link's fragment is not read as shared answers", async ({ page }) => {
  await open(page);
  await response(page, "Agree").click();
  await expect.poll(() => saved(page)).toMatch(/"current_focus_idx":\s*1/);
  await page.getByRole("link", { name: "Skip to main content" }).press("Enter");
  await expect(page).toHaveURL(/#main-content$/);
  await page.reload();
  await expect(response(page, "Agree")).toBeEnabled();
  await expect(page.getByText("1 of 221 answered")).toBeVisible();
});

test("arrows and the scroll wheel step through the items, and changes are announced", async ({ page }) => {
  await open(page);
  await response(page, "Agree").click();
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  await page.keyboard.press("ArrowUp");
  await item(page, 1);
  await page.keyboard.press("ArrowDown");
  await item(page, 2);
  await page.locator(".card .statement").hover();
  await page.mouse.wheel(0, 120);
  await item(page, 3);
  // Zooming and sideways swipes stay the browser's: the event is not cancelled.
  const cancelled = await page.locator(".card .statement").evaluate((el) =>
    [{ deltaY: 120, ctrlKey: true }, { deltaX: 120 }].map(
      (init) => !el.dispatchEvent(new WheelEvent("wheel", { ...init, bubbles: true, cancelable: true })),
    ),
  );
  expect(cancelled).toEqual([false, false]);
  await item(page, 3);
  // A second turn within the cooldown is ignored, so wait it out by polling.
  await expect
    .poll(async () => {
      await page.mouse.wheel(0, -120);
      return page.locator("#question-heading").textContent();
    })
    .toBe("Item 2");
  await page.keyboard.press("Control+z");
  await expect(page.getByText("Undone", { exact: true })).toBeVisible();
  await page.keyboard.press("Control+y");
  await expect(page.getByText("Redone", { exact: true })).toBeVisible();
  await expect(response(page, "Agree")).toHaveAttribute("title", /Agree \(\+0\.5 points\)/);
});

test("the time left, live results and a hidden header", async ({ page }) => {
  await page.clock.install();
  await open(page);
  for (const n of [2, 3, 4]) {
    await page.keyboard.press("4");
    await item(page, n);
    await page.clock.fastForward(4000);
  }
  await expect(page.getByText(/^About .+ left$/)).toBeVisible();
  await page.getByRole("button", { name: "Live results" }).click();
  await expect(page.getByRole("complementary", { name: "Live results" }).getByRole("row")).toHaveCount(38);
  await page.getByRole("button", { name: "Hide header" }).click();
  await expect(page.locator("body > header")).toBeHidden();
  await page.getByRole("button", { name: "Show header" }).click();
  await expect(page.locator("body > header")).toBeVisible();
});

test("the command palette runs commands here and on the other page", async ({ page }) => {
  await open(page);
  const theme = () => page.locator("html").getAttribute("data-theme");
  const before = await theme();
  await page.keyboard.press("Control+k");
  await page.getByRole("searchbox", { name: "Filter commands" }).fill("theme");
  await page.keyboard.press("Enter");
  await expect.poll(theme).not.toBe(before);
  await page.keyboard.press("Control+k");
  await page.getByRole("button", { name: "Preview a JSON export" }).click();
  await expect(page).toHaveURL(/\/results#export-preview$/);
  await expect(page.getByRole("textbox", { name: "Export text" })).toHaveValue(/^\s*\{/);
  await page.getByRole("combobox", { name: "Format" }).press("Escape");
  await expect(page).toHaveURL(/\/results#export-preview$/);
  await page.getByRole("heading", { level: 1 }).click();
  await page.keyboard.press("Escape");
  await expect(page).toHaveURL(/\/assessment$/);
  await expect(response(page, "Agree")).toBeEnabled();
  await page.getByRole("button", { name: "Commands" }).click();
  // Escape closes the palette, and nothing behind it reacts to keys while it is open.
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toBeHidden();
  await item(page, 1);
});

test("storage warnings, diagnostics and installing", async ({ page }) => {
  await open(page);
  const warning = page.getByRole("alert");
  await expect(warning).toContainText("may clear your answers");
  const download = page.waitForEvent("download");
  await warning.getByRole("button", { name: "Save a backup" }).click();
  expect((await download).suggestedFilename()).toBe("ipip_neo_assessment_backup.bson");
  await warning.getByRole("button", { name: "Dismiss" }).click();
  await expect(warning).toBeHidden();
  await page.getByText("Storage and offline diagnostics").click();
  await expect(page.getByText(/^Persistence: best effort/)).toBeVisible();
  await page.evaluate(() => {
    const event = new Event("beforeinstallprompt");
    Object.assign(event, { prompt: () => ((window as any).prompted = true) });
    dispatchEvent(event);
  });
  await page.getByRole("button", { name: "Install app" }).first().click();
  await expect.poll(() => page.evaluate(() => (window as any).prompted)).toBe(true);
  await expect(page.getByRole("button", { name: "Install app" })).toHaveCount(0);
});

const THEMES = ["light", "dark", "high-contrast-light", "high-contrast-dark"];

for (const path of ["/", "/assessment", "/results", "/about", "/privacy", "/nowhere"]) {
  test(`${path} has no detectable accessibility violations in any theme`, async ({ page }) => {
    const response = await page.goto(path);
    if (path === "/nowhere") {
      expect(response!.status()).toBe(404);
      errors = errors.filter((e) => !e.includes("404"));
    }
    if (path === "/assessment") {
      await expect(page.getByRole("button", { name: "Agree", exact: true })).toBeEnabled();
      await page.getByText("Your data").click();
      await page.getByText("Item map", { exact: true }).click();
      await page.getByText("Storage and offline diagnostics").click();
      await page.getByRole("button", { name: "Live results" }).click();
    }
    if (path === "/results") await page.getByText("Preview an export").click();
    for (const theme of THEMES) {
      await page.evaluate((t) => document.documentElement.setAttribute("data-theme", t), theme);
      const { violations } = await new AxeBuilder({ page }).analyze();
      expect(
        violations.map((v) => `${theme} ${v.id}: ${v.nodes.map((n) => n.target).join(" ")}`),
      ).toEqual([]);
    }
  });
}

/** The saved assessment, as the app's database holds it. */
function saved(page: Page) {
  return page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((ok) => {
      indexedDB.open("revisited-ipip-neo.state").onsuccess = (e) =>
        ok((e.target as IDBOpenDBRequest).result);
    });
    let text = "";
    for (const store of db.objectStoreNames) {
      const values = await new Promise<Uint8Array[]>((ok) => {
        const request = db.transaction(store).objectStore(store).getAll();
        request.onsuccess = () => ok(request.result);
      });
      text += values.map((v) => new TextDecoder().decode(v)).join("");
    }
    db.close();
    return text;
  });
}
