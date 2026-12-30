import { spawn } from "node:child_process";
import { mkdtemp, stat, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright";

const server = spawn("python3", ["-m", "http.server", "4173", "--directory", "web"], {
  stdio: "ignore",
});
const errors = [];
let browser;
const temp = await mkdtemp(join(tmpdir(), "creative-studio-e2e-"));

try {
  let ready = false;
  for (let attempt = 0; attempt < 40; attempt += 1) {
    try {
      const response = await fetch("http://127.0.0.1:4173/");
      if (response.ok) { ready = true; break; }
    } catch {}
    await new Promise(resolve => setTimeout(resolve, 250));
  }
  if (!ready) throw new Error("The local editor server did not start.");

  browser = await chromium.launch({ headless: true });
  const page = await browser.newPage({ acceptDownloads: true });
  page.on("pageerror", error => errors.push(error.message));
  await page.goto("http://127.0.0.1:4173/", { waitUntil: "networkidle" });
  await page.getByRole("status").filter({ hasText: "Rust creative engine connected." }).waitFor({ timeout: 30000 });

  await page.locator("#addLayerBtn").click();
  await page.locator("#layerList .layer-item").first().waitFor();
  if (await page.locator("#layerList .layer-item").count() !== 1) {
    throw new Error("The canvas did not create the expected first layer.");
  }

  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.locator("#saveBtn").click(),
  ]);
  if (!download.suggestedFilename().endsWith(".nvcs")) {
    throw new Error("Save did not produce a native .nvcs project archive.");
  }
  const archivePath = join(temp, download.suggestedFilename());
  await download.saveAs(archivePath);
  if ((await stat(archivePath)).size < 20) {
    throw new Error("The native project archive is unexpectedly empty.");
  }

  await page.getByRole("button", { name: "Open" }).click();
  await page.locator("#projectInput").setInputFiles(archivePath);
  await page.getByRole("status").filter({ hasText: "Native project opened." }).waitFor({ timeout: 15000 });
  if (await page.locator("#layerList .layer-item").count() !== 1) {
    throw new Error("The native project did not restore its saved layer.");
  }
  if (errors.length) throw new Error("Browser errors: " + errors.join("; "));
  process.stdout.write("PASS: WASM runtime boot, layer creation, native save and native reopen.\n");
} finally {
  if (browser) await browser.close();
  server.kill("SIGTERM");
  await rm(temp, { recursive: true, force: true });
}
