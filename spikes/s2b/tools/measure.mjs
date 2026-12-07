// SPDX-License-Identifier: Apache-2.0 OR MIT
// Chrome --no-sandbox is for these local headless pages only.

import { createRequire } from "node:module";
import { createServer } from "node:http";
import { readFileSync, writeFileSync, readdirSync, statSync } from "node:fs";
import { extname, join, resolve } from "node:path";
import puppeteer from "puppeteer-core";

const require = createRequire(import.meta.url);
const axeSource = readFileSync(require.resolve("axe-core/axe.min.js"), "utf8");

const distArg = process.argv[2];
const logPath = resolve(process.argv[3]);
const dist = resolve(distArg);
const chrome = process.env.CHROME_PATH || "/usr/bin/google-chrome";

const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".wasm": "application/wasm",
  ".json": "application/json",
};

function readStatus(pid) {
  try {
    const text = readFileSync(`/proc/${pid}/status`, "utf8");
    const grab = (name) => {
      const match = new RegExp(`^${name}:\\s+(\\d+)`, "m").exec(text);
      return match ? Number(match[1]) : null;
    };
    return { pid, ppid: grab("PPid"), hwmKb: grab("VmHWM"), rssKb: grab("VmRSS") };
  } catch {
    return null;
  }
}

function processTree(root) {
  const ids = readdirSync("/proc").filter((name) => /^\d+$/.test(name)).map(Number);
  const children = new Map();
  for (const pid of ids) {
    const row = readStatus(pid);
    if (!row || row.ppid == null) {
      continue;
    }
    const list = children.get(row.ppid) || [];
    list.push(pid);
    children.set(row.ppid, list);
  }
  const out = [];
  const stack = [root];
  const seen = new Set();
  while (stack.length) {
    const pid = stack.pop();
    if (seen.has(pid)) {
      continue;
    }
    seen.add(pid);
    const row = readStatus(pid);
    if (row) {
      out.push(row);
    }
    for (const child of children.get(pid) || []) {
      stack.push(child);
    }
  }
  return out;
}

function serve(root) {
  const server = createServer((req, res) => {
    const url = new URL(req.url || "/", "http://127.0.0.1");
    const raw = decodeURIComponent(url.pathname);
    const path = join(root, raw === "/" ? "index.html" : raw);
    if (!path.startsWith(root)) {
      res.writeHead(403);
      res.end("forbidden");
      return;
    }
    try {
      const body = readFileSync(path);
      res.writeHead(200, { "content-type": types[extname(path)] || "application/octet-stream" });
      res.end(body);
    } catch {
      res.writeHead(404);
      res.end("missing");
    }
  });
  return new Promise((done) => {
    server.listen(0, "127.0.0.1", () => done(server));
  });
}

function median(values) {
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  if (sorted.length === 0) {
    return null;
  }
  if (sorted.length % 2 === 0) {
    return (sorted[mid - 1] + sorted[mid]) / 2;
  }
  return sorted[mid];
}

async function runAxe(page) {
  await page.evaluate(axeSource);
  return page.evaluate(async () => {
    const result = await window.axe.run(document);
    const brief = (list) =>
      list.map((item) => ({
        id: item.id,
        impact: item.impact,
        nodes: item.nodes.length,
        help: item.help,
      }));
    return {
      violations: brief(result.violations),
      incomplete: brief(result.incomplete),
      passCount: result.passes.length,
    };
  });
}

const server = await serve(dist);
const address = server.address();
const origin = `http://127.0.0.1:${address.port}`;
const browser = await puppeteer.launch({
  executablePath: chrome,
  headless: true,
  args: ["--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage", "--window-size=1280,800"],
});
const samples = [];
const rootPid = browser.process().pid;
const timer = setInterval(() => {
  samples.push(processTree(rootPid));
}, 250);

const report = {
  origin,
  chrome,
  dist: distArg,
  headSha: process.env.SPIKE_HEAD || "",
  sandbox: "Chrome --no-sandbox is for these local headless pages only.",
  gpuFrameTime: "not measured. Chrome launched with --disable-gpu. No GPU frame timer ran.",
  screenReader: "not measured. This script does not drive a screen reader.",
};
try {
  const page = await browser.newPage();
  const consoleLines = [];
  page.on("console", (msg) => consoleLines.push(`${msg.type()}: ${msg.text()}`));
  page.on("pageerror", (err) => consoleLines.push(`pageerror: ${err.message}`));
  await page.goto(`${origin}/?measure=1`, { waitUntil: "networkidle0", timeout: 120000 });
  await page.waitForFunction(
    () => {
      const el = document.querySelector("#spike-measure");
      return el && el.textContent.trim().startsWith("{");
    },
    { timeout: 120000 },
  );
  const measure = JSON.parse(await page.$eval("#spike-measure", (el) => el.textContent));
  const pans = measure.pan_frame_ms;
  report.measure = measure;
  report.panFrameMs = {
    count: pans.length,
    min: Math.min(...pans),
    median: median(pans),
    max: Math.max(...pans),
  };
  report.axeDiff = await runAxe(page);
  await page.click("#show-graph");
  await page.waitForSelector("#graph-view");
  report.axeGraph = await runAxe(page);

  const keys = await browser.newPage();
  keys.on("pageerror", (err) => consoleLines.push(`keys pageerror: ${err.message}`));
  await keys.goto(`${origin}/`, { waitUntil: "networkidle0", timeout: 120000 });
  await keys.waitForSelector("#graph-view");
  await keys.focus("#graph-view");
  const before = await keys.$eval("#graph-status", (el) => el.textContent);
  await keys.keyboard.press("ArrowRight");
  const after = await keys.$eval("#graph-status", (el) => el.textContent);
  const graphOutline = await keys.$eval("#graph-view", (el) => {
    const style = getComputedStyle(el);
    return { outlineStyle: style.outlineStyle, outlineWidth: style.outlineWidth };
  });
  await keys.click("#show-diff");
  await keys.waitForSelector("#diff-view");
  await keys.focus("#diff-view");
  const diffBefore = await keys.$eval("#diff-status", (el) => el.textContent);
  await keys.keyboard.press("ArrowDown");
  const diffAfter = await keys.$eval("#diff-status", (el) => el.textContent);
  const diffOutline = await keys.$eval("#diff-view", (el) => {
    const style = getComputedStyle(el);
    return { outlineStyle: style.outlineStyle, outlineWidth: style.outlineWidth };
  });
  const heap = await keys.evaluate(() => {
    const memory = performance.memory;
    if (!memory) {
      return null;
    }
    return {
      usedJsHeapSize: memory.usedJSHeapSize,
      totalJsHeapSize: memory.totalJSHeapSize,
    };
  });
  report.keyboard = {
    graphBefore: before,
    graphAfter: after,
    graphChanged: before !== after,
    graphOutline,
    diffBefore,
    diffAfter,
    diffChanged: diffBefore !== diffAfter,
    diffOutline,
  };
  report.jsHeap = heap;
  report.console = consoleLines;
} finally {
  clearInterval(timer);
  samples.push(processTree(rootPid));
  await browser.close();
  server.close();
}

let maxHwm = null;
for (const sample of samples) {
  for (const row of sample) {
    if (row.hwmKb == null) {
      continue;
    }
    if (maxHwm == null || row.hwmKb > maxHwm.hwmKb) {
      maxHwm = row;
    }
  }
}
report.memory = {
  note: "VmHWM is the peak resident set of one Chrome process, in KiB, from /proc/PID/status. It is not a GPU counter and it is not the wasm heap alone.",
  largestProcess: maxHwm,
  sampleCount: samples.length,
};
report.distBytes = statSync(dist).isDirectory()
  ? readdirSync(dist).map((name) => {
      const path = join(dist, name);
      return { name, bytes: statSync(path).size };
    })
  : [];

writeFileSync(logPath, `${JSON.stringify(report, null, 2)}\n`);
console.log(logPath);
