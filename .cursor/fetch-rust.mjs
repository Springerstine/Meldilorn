// SPDX-License-Identifier: Apache-2.0 OR MIT
// Fetch pinned Rust standalone archives from static.rust-lang.org only.
// TLS 1.3 with X25519MLKEM768 only. No classical group fallback.
// Verify every archive with SHA-512. Fail closed: no partial tree on error.

import crypto from "node:crypto";
import fs from "node:fs";
import https from "node:https";
import path from "node:path";

const MAX_FILE_BYTES = 256 * 1024 * 1024;
const REQUEST_TIMEOUT_MS = 180_000;
const SAFE_NAME = /^[A-Za-z0-9._-]+$/;

function fail(message) {
  throw new Error(message);
}

function parseArgs(argv) {
  const out = { manifest: "", dest: "" };
  for (let i = 2; i < argv.length; i += 1) {
    if (argv[i] === "--manifest") out.manifest = argv[++i];
    else if (argv[i] === "--dest") out.dest = argv[++i];
    else fail(`unknown argument ${argv[i]}`);
  }
  if (!out.manifest || !out.dest) fail("need --manifest and --dest");
  return out;
}

function parseManifest(text) {
  const rows = [];
  for (const raw of text.split(/\n/)) {
    const line = raw.trim();
    if (!line || line.startsWith("#")) continue;
    const parts = line.split(/\s+/);
    if (parts.length !== 3) fail(`bad manifest line: ${line}`);
    const [sha512, url, name] = parts;
    if (!/^[0-9a-f]{128}$/.test(sha512)) fail(`bad SHA-512 for ${name}`);
    if (!SAFE_NAME.test(name)) fail(`unsafe archive name ${name}`);
    let parsed;
    try {
      parsed = new URL(url);
    } catch {
      fail(`bad URL for ${name}`);
    }
    if (parsed.protocol !== "https:" || parsed.hostname !== "static.rust-lang.org") {
      fail(`refusing non-Rust host for ${name}`);
    }
    if (parsed.username || parsed.password || parsed.search || parsed.hash) {
      fail(`refusing URL extras for ${name}`);
    }
    rows.push({ sha512, url, name });
  }
  if (rows.length === 0) fail("manifest has no files");
  return rows;
}

function logNegotiatedGroup(socket, label) {
  const info = socket.getEphemeralKeyInfo() || {};
  if (info.name) {
    console.error(`fetch-rust: negotiated group ${info.name} for ${label}`);
  }
}

function get(url, label) {
  return new Promise((resolve, reject) => {
    const req = https.get(
      url,
      {
        minVersion: "TLSv1.3",
        maxVersion: "TLSv1.3",
        ecdhCurve: "X25519MLKEM768",
        headers: { "User-Agent": "meldilorn-fetch-rust", Accept: "*/*" },
      },
      (res) => {
        logNegotiatedGroup(res.socket, label);
        if (res.statusCode !== 200) {
          res.resume();
          reject(new Error(`HTTP ${res.statusCode} for ${url}`));
          return;
        }
        const declared = Number(res.headers["content-length"]);
        if (Number.isFinite(declared) && declared > MAX_FILE_BYTES) {
          res.resume();
          reject(new Error(`response exceeds size cap for ${label}`));
          return;
        }
        const chunks = [];
        let size = 0;
        res.on("data", (chunk) => {
          size += chunk.length;
          if (size > MAX_FILE_BYTES) {
            req.destroy();
            reject(new Error(`response exceeds size cap for ${label}`));
            return;
          }
          chunks.push(chunk);
        });
        res.on("end", () => resolve(Buffer.concat(chunks)));
        res.on("error", reject);
      },
    );
    req.setTimeout(REQUEST_TIMEOUT_MS, () => {
      req.destroy();
      reject(new Error(`request timed out for ${label}`));
    });
    req.on("error", reject);
  });
}

async function main() {
  const args = parseArgs(process.argv);
  const rows = parseManifest(fs.readFileSync(args.manifest, "utf8"));
  fs.mkdirSync(path.dirname(path.resolve(args.dest)), { recursive: true });
  let staging = "";
  try {
    staging = fs.mkdtempSync(path.join(path.dirname(path.resolve(args.dest)), "fetch-rust-"));
    const stagingRoot = path.resolve(staging) + path.sep;
    for (const row of rows) {
      let body;
      try {
        body = await get(row.url, row.name);
      } catch (err) {
        fail(`fetch failed for ${row.name}: ${err.message}`);
      }
      const digest = crypto.createHash("sha512").update(body).digest("hex");
      if (digest !== row.sha512) fail(`SHA-512 mismatch for ${row.name}`);
      const staged = path.join(staging, row.name);
      const resolved = path.resolve(staged);
      if (!resolved.startsWith(stagingRoot)) fail(`staged path escapes staging for ${row.name}`);
      fs.writeFileSync(staged, body);
    }
    fs.rmSync(args.dest, { recursive: true, force: true });
    fs.renameSync(staging, args.dest);
  } catch (err) {
    if (staging) fs.rmSync(staging, { recursive: true, force: true });
    fs.rmSync(args.dest, { recursive: true, force: true });
    console.error(`fetch-rust: ${err.message || String(err)}`);
    process.exit(1);
  }
}

try {
  await main();
} catch (err) {
  console.error(`fetch-rust: ${err.message || String(err)}`);
  process.exit(1);
}
