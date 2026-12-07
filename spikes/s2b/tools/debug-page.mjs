// SPDX-License-Identifier: Apache-2.0 OR MIT

import { createServer } from "node:http";
import { readFileSync } from "node:fs";
import { extname, join } from "node:path";
import puppeteer from "puppeteer-core";

const root = process.argv[2];
const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".wasm": "application/wasm",
};
const server = createServer((req, res) => {
  const url = new URL(req.url || "/", "http://127.0.0.1");
  const raw = decodeURIComponent(url.pathname);
  const path = join(root, raw === "/" ? "index.html" : raw);
  try {
    const body = readFileSync(path);
    res.writeHead(200, { "content-type": types[extname(path)] || "application/octet-stream" });
    res.end(body);
  } catch (err) {
    res.writeHead(404);
    res.end(String(err));
  }
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const port = server.address().port;
const browser = await puppeteer.launch({
  executablePath: "/usr/bin/google-chrome",
  headless: true,
  args: ["--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage"],
});
const page = await browser.newPage();
page.on("console", (msg) => console.log("CONSOLE", msg.type(), msg.text()));
page.on("pageerror", (err) => console.log("PAGEERROR", err.message));
page.on("requestfailed", (req) => console.log("FAIL", req.url(), req.failure() && req.failure().errorText));
page.on("response", (res) => {
  if (res.status() >= 400) console.log("HTTP", res.status(), res.url());
});
const query = process.argv[3] || "?measure=1";
const resp = await page.goto(`http://127.0.0.1:${port}/${query}`, { waitUntil: "networkidle0", timeout: 30000 });
console.log("STATUS", resp && resp.status());
await new Promise((done) => setTimeout(done, 4000));
console.log("HTML_START");
console.log((await page.content()).slice(0, 3000));
console.log("HTML_END");
await browser.close();
server.close();
