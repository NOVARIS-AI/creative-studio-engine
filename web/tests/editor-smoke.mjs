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
  const context = await browser.newContext({ acceptDownloads: true, hasTouch: true });
  const page = await context.newPage();
  page.on("pageerror", error => errors.push(error.message));
  page.on("console", message => { if (message.type() === "error") errors.push(message.text()); });
  await page.goto("http://127.0.0.1:4173/", { waitUntil: "networkidle" });
  await page.getByRole("status").filter({ hasText: "Rust creative engine connected." }).waitFor({ timeout: 30000 });

  await page.locator("#addLayerBtn").click();
  await page.locator("#layerList .layer-item").first().waitFor();
  if (await page.locator("#layerList .layer-item").count() !== 1) {
    throw new Error("The canvas did not create the expected first layer.");
  }

  // Verify the layer controls expose real, labelled button semantics and that
  // visibility changes reach the Rust-backed scene rather than only the DOM.
  const firstLayerSelect = page.locator("#layerList .layer-item .layer-select").first();
  if (await firstLayerSelect.getAttribute("aria-pressed") !== "true") {
    throw new Error("The newly created layer does not expose its selected state.");
  }
  const hideLayer = page.getByRole("button", { name: "Hide layer Rectangle" });
  await hideLayer.click();
  await page.waitForFunction(() => document.querySelectorAll("#artwork [data-id]").length === 0);
  const showLayer = page.getByRole("button", { name: "Show layer Rectangle" });
  if (await showLayer.getAttribute("aria-pressed") !== "false") {
    throw new Error("A hidden layer does not expose its pressed state.");
  }
  await showLayer.click();
  await page.waitForFunction(() => document.querySelectorAll("#artwork [data-id]").length === 1);

  await page.locator("#addLayerBtn").click();
  await page.waitForFunction(() => document.querySelectorAll("#layerList .layer-item").length === 2);
  const lowerLayer = page.locator("#layerList .layer-item .layer-select").nth(1);
  await lowerLayer.focus();
  await page.keyboard.press("Enter");
  const refreshedRows = page.locator("#layerList .layer-item .layer-select");
  if (await refreshedRows.nth(1).getAttribute("aria-pressed") !== "true") {
    throw new Error("Keyboard layer selection did not select the focused layer.");
  }
  const topLayer = page.locator("#layerList .layer-item .layer-select").first();
  await topLayer.focus();
  await page.keyboard.press("Enter");
  const topObject = page.locator("#artwork [data-id]").last();
  const topBox = await topObject.boundingBox();
  if (!topBox) throw new Error("The selected scene node has no browser hit area.");
  const initialX = Number(await page.locator("#xField").inputValue());
  await page.mouse.move(topBox.x + topBox.width / 2, topBox.y + topBox.height / 2);
  await page.mouse.down();
  await page.mouse.move(topBox.x + topBox.width / 2 + 30, topBox.y + topBox.height / 2 + 15);
  await page.mouse.up();
  const movedX = Number(await page.locator("#xField").inputValue());
  if (movedX <= initialX) throw new Error("Browser pointer drag did not commit through the Rust scene runtime.");

  const dragBox = await page.locator("#artwork [data-id]").last().boundingBox();
  if (!dragBox) throw new Error("The scene node disappeared before cancellation coverage.");
  await page.mouse.move(dragBox.x + dragBox.width / 2, dragBox.y + dragBox.height / 2);
  await page.mouse.down();
  await page.mouse.move(dragBox.x + dragBox.width / 2 + 40, dragBox.y + dragBox.height / 2 + 20);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await page.locator("#layerList .layer-item .layer-select").first().focus();
  await page.keyboard.press("Enter");
  const afterRuntimeCancel = Number(await page.locator("#xField").inputValue());
  if (afterRuntimeCancel !== movedX) {
    throw new Error("Escape did not roll back the runtime-backed pointer gesture.");
  }

  const resizeHandle = page.locator("#selectionLayer [data-resize='se']");
  const handleBox = await resizeHandle.boundingBox();
  if (!handleBox) throw new Error("The selected object has no southeast resize handle.");
  await page.mouse.move(handleBox.x + handleBox.width / 2, handleBox.y + handleBox.height / 2);
  await page.mouse.down();
  await page.mouse.move(handleBox.x + handleBox.width / 2 + 30, handleBox.y + handleBox.height / 2 + 20);
  await page.mouse.up();
  const resizedWidth = Number(await page.locator("#wField").inputValue());
  const resizedHeight = Number(await page.locator("#hField").inputValue());
  if (resizedWidth <= 220 || resizedHeight <= 150) {
    throw new Error(`Canvas resize handle did not update object dimensions: ${resizedWidth}x${resizedHeight}`);
  }
  const keyboardHandle = page.locator("#selectionLayer [data-resize='se']");
  await keyboardHandle.focus();
  await page.keyboard.press("ArrowRight");
  const keyboardWidth = Number(await page.locator("#wField").inputValue());
  if (keyboardWidth !== resizedWidth + 1) {
    throw new Error("Keyboard arrow did not resize the selected object by one canvas unit.");
  }
  const cancelHandle = await page.locator("#selectionLayer [data-resize='se']").boundingBox();
  if (!cancelHandle) throw new Error("Resize handle disappeared before cancellation test.");
  await page.mouse.move(cancelHandle.x + cancelHandle.width / 2, cancelHandle.y + cancelHandle.height / 2);
  await page.mouse.down();
  await page.mouse.move(cancelHandle.x + cancelHandle.width / 2 + 45, cancelHandle.y + cancelHandle.height / 2 + 25);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  // Escape can clear transient selection while cancelling; reselect the
  // object before reading inspector values so this tests rollback, not focus.
  await page.locator("#layerList .layer-item .layer-select").first().click();
  await page.locator("#wField").waitFor({ state: "visible" });
  const cancelledWidth = Number(await page.locator("#wField").inputValue());
  const cancelledHeight = Number(await page.locator("#hField").inputValue());
  if (cancelledWidth !== keyboardWidth || cancelledHeight !== resizedHeight) {
    throw new Error("Cancelling a resize gesture did not restore the original dimensions.");
  }

  const imageData = await page.evaluate(() => {
    const canvas = document.createElement("canvas");
    canvas.width = 100;
    canvas.height = 50;
    const context = canvas.getContext("2d");
    context.fillStyle = "#e63946";
    context.fillRect(0, 0, 100, 50);
    return canvas.toDataURL("image/png").split(",")[1];
  });
  await page.locator("#imageInput").setInputFiles({
    name: "fixture.png",
    mimeType: "image/png",
    buffer: Buffer.from(imageData, "base64"),
  });
  await page.locator("#layerList .layer-item").nth(0).waitFor();
  await page.waitForFunction(() => document.querySelectorAll("#layerList .layer-item").length === 3);
  const imageObject = page.locator("#artwork [data-id]").last();
  await page.waitForFunction(() => {
    const image = document.querySelector("#artwork [data-id]:last-child");
    return image?.dataset.runtimeId;
  });
  // Deliberately select a different layer first: otherwise the image's default
  // selection on creation would make this hit-test assertion pass falsely.
  await page.locator("#layerList .layer-item .layer-select").nth(1).click();
  const imageBox = await imageObject.boundingBox();
  if (!imageBox) throw new Error("The raster image has no browser hit area.");
  await page.mouse.click(imageBox.x + imageBox.width / 2, imageBox.y + imageBox.height / 2);
  await page.waitForFunction(() => document.querySelector("#selectionStatus")?.textContent.includes("fixture.png selected"));
  if (!(await page.locator("#selectionStatus").textContent()).includes("fixture.png selected")) {
    throw new Error("Browser-native image hit testing did not select the image node in Rust.");
  }
  const textTool = page.locator('[data-tool="text"]');
  await textTool.click();
  const stageBox = await page.locator("#stage").boundingBox();
  if (!stageBox) throw new Error("The browser canvas has no visible stage.");
  await page.mouse.click(stageBox.x + stageBox.width * 0.55, stageBox.y + stageBox.height * 0.45);
  await page.waitForFunction(() => document.querySelectorAll("#layerList .layer-item").length === 4);
  const textObject = page.locator("#artwork [data-id]").last();
  await page.waitForFunction(() => {
    const text = document.querySelector("#artwork [data-id]:last-child");
    return text?.dataset.runtimeId;
  });
  // Move selection away from the newly created text before testing glyph targeting.
  await page.locator("#layerList .layer-item .layer-select").nth(1).click();
  const textBox = await textObject.boundingBox();
  if (!textBox) throw new Error("The text node has no browser-rendered glyph bounds.");
  await page.mouse.click(textBox.x + textBox.width / 2, textBox.y + textBox.height / 2);
  await page.waitForFunction(() => document.querySelector("#selectionStatus")?.textContent.includes("Text selected"));
  if (!(await page.locator("#selectionStatus").textContent()).includes("Text selected")) {
    throw new Error("Browser-native text glyph hit testing did not select the text node in Rust.");
  }

  // Exercise the same pointer bridge with emulated touchscreen input, not only mouse events.
  const touch = await context.newCDPSession(page);
  const textXBeforeTouch = Number(await page.locator("#xField").inputValue());
  const touchBox = await textObject.boundingBox();
  if (!touchBox) throw new Error("The text node has no touch target.");
  const touchX = touchBox.x + touchBox.width / 2;
  const touchY = touchBox.y + touchBox.height / 2;
  await touch.send("Input.dispatchTouchEvent", {
    type: "touchStart",
    touchPoints: [{ id: 1, x: touchX, y: touchY }],
  });
  await touch.send("Input.dispatchTouchEvent", {
    type: "touchMove",
    touchPoints: [{ id: 1, x: touchX + 24, y: touchY + 12 }],
  });
  await touch.send("Input.dispatchTouchEvent", {
    type: "touchEnd",
    touchPoints: [],
  });
  await page.waitForFunction(
    previous => Number(document.querySelector("#xField")?.value) > previous,
    textXBeforeTouch,
  );
  const textXAfterTouch = Number(await page.locator("#xField").inputValue());
  if (textXAfterTouch <= textXBeforeTouch) {
    throw new Error("Touchscreen drag did not commit through the Rust scene runtime.");
  }

  // A cancelled touch must discard the Rust preview and leave the committed
  // inspector position unchanged.
  const cancelTouchBox = await textObject.boundingBox();
  if (!cancelTouchBox) throw new Error("The text node has no target for touch-cancel coverage.");
  const cancelTouchX = cancelTouchBox.x + cancelTouchBox.width / 2;
  const cancelTouchY = cancelTouchBox.y + cancelTouchBox.height / 2;
  const committedBeforeCancel = Number(await page.locator("#xField").inputValue());
  const renderedXBeforeCancel = Number(await textObject.getAttribute("x"));
  await touch.send("Input.dispatchTouchEvent", {
    type: "touchStart",
    touchPoints: [{ id: 2, x: cancelTouchX, y: cancelTouchY }],
  });
  await touch.send("Input.dispatchTouchEvent", {
    type: "touchMove",
    touchPoints: [{ id: 2, x: cancelTouchX + 35, y: cancelTouchY + 18 }],
  });
  await page.waitForFunction(
    previous => Number(document.querySelector("#artwork [data-id]:last-child")?.getAttribute("x")) > previous,
    renderedXBeforeCancel,
  );
  await touch.send("Input.dispatchTouchEvent", {
    type: "touchCancel",
    touchPoints: [],
  });
  await page.waitForFunction(
    previous => Number(document.querySelector("#artwork [data-id]:last-child")?.getAttribute("x")) === previous,
    renderedXBeforeCancel,
  );
  if (Number(await page.locator("#xField").inputValue()) !== committedBeforeCancel) {
    throw new Error("Cancelling a touchscreen gesture committed its preview unexpectedly.");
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
  await page.waitForFunction(() => {
    const message = document.querySelector("#toast")?.textContent || "";
    return message === "Native project opened." || message === "Could not open native project.";
  }, null, { timeout: 15000 });
  if ((await page.locator("#toast").textContent()) !== "Native project opened.") {
    throw new Error("Native archive reopen failed: " + await page.locator("#toast").textContent() + (errors.length ? " Browser diagnostics: " + errors.join("; ") : ""));
  }
  if (await page.locator("#layerList .layer-item").count() !== 4) {
    throw new Error("The native project did not restore its saved layers.");
  }
  await page.locator("#layerList .layer-item .layer-select").nth(2).click();
  const restoredX = Number(await page.locator("#xField").inputValue());
  if (restoredX !== movedX) {
    throw new Error(`Runtime-backed pointer transform was not preserved by native archive round-trip: ${restoredX} vs ${movedX}`);
  }
  await page.locator("#layerList .layer-item .layer-select").nth(1).click();
  const restoredWidth = Number(await page.locator("#wField").inputValue());
  const restoredHeight = Number(await page.locator("#hField").inputValue());
  if (restoredWidth !== 100 || restoredHeight !== 50) {
    throw new Error(`Image dimensions changed after archive reopen: ${restoredWidth}x${restoredHeight}`);
  }
  if (errors.length) throw new Error("Browser errors: " + errors.join("; "));
  process.stdout.write("PASS: WASM runtime boot, layer creation, native save and native reopen.\n");
} finally {
  if (browser) await browser.close();
  server.kill("SIGTERM");
  await rm(temp, { recursive: true, force: true });
}
