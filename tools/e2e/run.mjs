// End-to-end browser check: serves the workspace, opens receiver-e2e.html in installed Edge
// through playwright-core (no browser download), and prints the receiver's verdict.
//
// Setup: npm install playwright-core (once, inside tools/e2e)
// Run:   node tools/e2e/run.mjs
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "..", "..");
const mime = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".png": "image/png",
  ".bin": "application/octet-stream",
  ".wasm": "application/wasm",
};

const server = http.createServer((req, res) => {
  const urlPath = decodeURIComponent(new URL(req.url, "http://x").pathname);
  const file = path.resolve(root, "." + urlPath);
  if (!file.startsWith(root + path.sep) && file !== root) {
    res.writeHead(403); res.end("forbidden"); return;
  }
  fs.readFile(file, (err, data) => {
    if (err) { res.writeHead(404); res.end("not found: " + urlPath); return; }
    res.writeHead(200, {
      "content-type": mime[path.extname(file)] || "application/octet-stream",
      "cache-control": "no-store",
    });
    res.end(data);
  });
});

await new Promise(r => server.listen(0, "127.0.0.1", r));
const port = server.address().port;
const url = `http://127.0.0.1:${port}/tools/e2e/receiver-e2e.html`;

const edgeCandidates = [
  process.env.EDGE_PATH,
  "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
  "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
].filter(Boolean);
const executablePath = edgeCandidates.find(p => fs.existsSync(p));
if (!executablePath) {
  console.error("Microsoft Edge not found; set EDGE_PATH");
  server.close();
  process.exit(2);
}

const browser = await chromium.launch({
  executablePath,
  headless: true,
  args: ["--use-fake-ui-for-media-stream", "--autoplay-policy=no-user-gesture-required"],
});
let failed = false;
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 860 } });
  page.on("console", msg => { if (msg.type() === "error") console.log("[browser error]", msg.text()); });
  page.on("pageerror", err => console.log("[pageerror]", err.message));
  await page.goto(url, { waitUntil: "load" });
  await page.waitForFunction(() => window.__e2e !== undefined, null, { timeout: 60000 });
  const result = await page.evaluate(() => window.__e2e);
  console.log(JSON.stringify(result, null, 2));
  await page.screenshot({ path: path.join(here, "e2e-result.png"), fullPage: true });
  failed = !result.ok;
} catch (e) {
  console.error("runner error:", e.message);
  failed = true;
} finally {
  await browser.close();
  server.close();
}
process.exit(failed ? 1 : 0);
