// SPDX-License-Identifier: Apache-2.0 OR MIT
// Fetch pinned source files from raw.githubusercontent.com only.
// TLS 1.3 with X25519MLKEM768 only. No classical group fallback.
// Verify every file with SHA-512. Fail closed: no partial tree on error.

import crypto from "node:crypto";
import fs from "node:fs";
import https from "node:https";
import path from "node:path";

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
    if (parts.length !== 5) fail(`bad manifest line: ${line}`);
    const [sha512, repo, commit, filePath, dest] = parts;
    if (!/^[0-9a-f]{128}$/.test(sha512)) fail(`bad SHA-512 for ${dest}`);
    if (!/^[0-9a-f]{40}$/.test(commit)) fail(`bad commit for ${dest}`);
    if (repo.includes("..") || filePath.includes("..") || dest.includes("..")) {
      fail(`refusing path with .. in ${dest}`);
    }
    if (dest.startsWith("/") || filePath.startsWith("/")) fail(`absolute path ${dest}`);
    rows.push({ sha512, repo, commit, filePath, dest });
  }
  if (rows.length === 0) fail("manifest has no files");
  return rows;
}

function get(url) {
  return new Promise((resolve, reject) => {
    const req = https.get(
      url,
      {
        minVersion: "TLSv1.3",
        maxVersion: "TLSv1.3",
        ecdhCurve: "X25519MLKEM768",
        headers: { "User-Agent": "meldilorn-fetch-raw", Accept: "*/*" },
      },
      (res) => {
        if (res.statusCode !== 200) {
          res.resume();
          reject(new Error(`HTTP ${res.statusCode} for ${url}`));
          return;
        }
        const chunks = [];
        res.on("data", (chunk) => chunks.push(chunk));
        res.on("end", () => resolve(Buffer.concat(chunks)));
      },
    );
    req.on("error", reject);
  });
}

async function main() {
  const args = parseArgs(process.argv);
  const rows = parseManifest(fs.readFileSync(args.manifest, "utf8"));
  fs.mkdirSync(path.dirname(path.resolve(args.dest)), { recursive: true });
  const staging = fs.mkdtempSync(path.join(path.dirname(path.resolve(args.dest)), "fetch-raw-"));
  try {
    for (const row of rows) {
      const url = `https://raw.githubusercontent.com/${row.repo}/${row.commit}/${row.filePath}`;
      let body;
      try {
        body = await get(url);
      } catch (err) {
        fail(`fetch failed for ${row.dest}: ${err.message}`);
      }
      const digest = crypto.createHash("sha512").update(body).digest("hex");
      if (digest !== row.sha512) fail(`SHA-512 mismatch for ${row.dest}`);
      const staged = path.join(staging, row.dest);
      fs.mkdirSync(path.dirname(staged), { recursive: true });
      fs.writeFileSync(staged, body);
    }
    fs.rmSync(args.dest, { recursive: true, force: true });
    fs.renameSync(staging, args.dest);
  } catch (err) {
    fs.rmSync(staging, { recursive: true, force: true });
    fs.rmSync(args.dest, { recursive: true, force: true });
    console.error(`fetch-raw: ${err.message || String(err)}`);
    process.exit(1);
  }
}

await main();
