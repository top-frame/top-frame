#!/usr/bin/env node
// Ask My Mac — one plain-language question about this Mac's own recorded history.
// Reads the JSONL recordings Top Frame already writes (battery_history.jsonl, dvr-*.jsonl,
// disk_history.jsonl) and asks a model the user configured. Nothing leaves the machine unless the
// user deliberately points it at a hosted backend; a local backend (Ollama) never does.
"use strict";
const fs = require("fs");
const path = require("path");
const { spawnSync } = require("child_process");

const SEP = " | "; // the plugin engine's row field separator
const MID = "\u00b7"; // what " | " becomes inside row text
const GUIDE = "https://github.com/top-frame/top-frame/blob/main/ASK-MY-MAC.md";
const DEFAULT_OLLAMA = "http://localhost:11434";
const rows = [];

// ` | ` and control characters would break the engine's row parser, so a title is cleaned first.
const strip = (s) =>
  String(s)
    .replace(/[\u0000-\u001f\u007f]+/g, " ")
    .replace(/\s*\|\s*/g, ` ${MID} `)
    .replace(/\s+/g, " ")
    .trim();
const line = (title, opts) => rows.push(opts ? `${strip(title)}${SEP}${opts}` : strip(title));
const sep = () => rows.push("---");
const flush = () => process.stdout.write(`${rows.join("\n")}\n`);

const num = (v) => (typeof v === "number" && Number.isFinite(v) ? v : undefined);
const pct = (v) => (num(v) === undefined ? "?" : `${Math.round(v)}%`);
const round1 = (v) => (num(v) === undefined ? "0" : String(Math.round(v * 10) / 10));
const pad = (n) => String(n).padStart(2, "0");
const stamp = (ts) => {
  const d = new Date(ts * 1000);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
};
const hourLabel = (ts) => `${stamp(ts).slice(0, 13)}:00`;
const bytes = (v) => {
  const n = num(v);
  if (n === undefined) return "?";
  const u = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  let x = Math.abs(n);
  while (x >= 1024 && i < u.length - 1) {
    x /= 1024;
    i += 1;
  }
  return `${i === 0 || x >= 10 ? Math.round(x) : x.toFixed(1)}${u[i]}`;
};

function wrap(text, width) {
  const out = [];
  let cur = "";
  for (let word of String(text).split(/\s+/).filter(Boolean)) {
    while (word.length > width) {
      if (cur) {
        out.push(cur);
        cur = "";
      }
      out.push(word.slice(0, width));
      word = word.slice(width);
    }
    if (!cur) cur = word;
    else if (cur.length + 1 + word.length <= width) cur += ` ${word}`;
    else {
      out.push(cur);
      cur = word;
    }
  }
  if (cur) out.push(cur);
  return out.length ? out : [""];
}

function readJsonl(file) {
  let text;
  try {
    text = fs.readFileSync(file, "utf8");
  } catch {
    return []; // absent, or the sandbox refused it; the caller reports that separately
  }
  const out = [];
  for (const raw of text.split("\n")) {
    const s = raw.trim();
    if (!s) continue;
    try {
      out.push(JSON.parse(s));
    } catch {
      /* a torn last line is normal in an append-only file */
    }
  }
  return out;
}

function why(dir, err) {
  const code = err && err.code;
  if (code === "EACCES" || code === "EPERM") return `the plugin sandbox does not allow reading ${dir}`;
  if (code === "ENOENT") return `no such folder: ${dir}`;
  return `${dir}: ${err && err.message ? err.message : String(err)}`;
}

function loadData(dir) {
  let names;
  try {
    names = fs.readdirSync(dir);
  } catch (err) {
    return { missing: why(dir, err) };
  }
  const dvr = [];
  for (const name of names.filter((n) => /^dvr-\d+\.jsonl$/.test(n)).sort().slice(-3)) {
    dvr.push(...readJsonl(path.join(dir, name)));
  }
  const battery = readJsonl(path.join(dir, "battery_history.jsonl"));
  const disk = readJsonl(path.join(dir, "disk_history.jsonl"));
  if (!dvr.length && !battery.length && !disk.length) return { missing: `${dir} holds no recordings yet` };
  return { dvr, battery, disk, dir };
}

// One row per local hour: peaks are what a "why was it loud / what ate the battery" question needs,
// and an hourly digest is small enough to hand a model whole.
function hourly(samples) {
  const byHour = new Map();
  for (const s of samples) {
    const ts = num(s.ts);
    if (ts === undefined) continue;
    // By the clock on the wall: in India an hour starts 30 minutes into the UTC one.
    const shift = new Date(ts * 1000).getTimezoneOffset() * 60;
    const key = Math.floor((ts - shift) / 3600) * 3600 + shift;
    let h = byHour.get(key);
    if (!h) {
      h = { ts: key, n: 0, cpuN: 0, cpu: 0, cpuMax: 0, temp: undefined, mem: 0, batt: undefined, sysW: 0, chgW: 0, down: 0, up: 0, marks: new Set(), top: [] };
      byHour.set(key, h);
    }
    h.n += 1;
    if (num(s.cpu) !== undefined) {
      h.cpu += s.cpu;
      h.cpuN += 1;
      h.cpuMax = Math.max(h.cpuMax, s.cpu);
    }
    if (num(s.temp) !== undefined) h.temp = h.temp === undefined ? s.temp : Math.max(h.temp, s.temp);
    if (num(s.mem) !== undefined) h.mem = Math.max(h.mem, s.mem);
    if (num(s.battery) !== undefined) h.batt = h.batt === undefined ? s.battery : Math.min(h.batt, s.battery);
    if (num(s.system_watts) !== undefined) h.sysW = Math.max(h.sysW, s.system_watts);
    if (num(s.charger_watts) !== undefined) h.chgW = Math.max(h.chgW, s.charger_watts);
    if (num(s.down) !== undefined) h.down = Math.max(h.down, s.down);
    if (num(s.up) !== undefined) h.up = Math.max(h.up, s.up);
    for (const m of Array.isArray(s.marks) ? s.marks : []) h.marks.add(String(m));
    const busy = s.marks && s.marks.length && s.top && Array.isArray(s.top.cpu) && s.top.cpu[0];
    if (busy) h.top.push(`${busy.name} ${pct(busy.cpu)}`);
  }
  return [...byHour.values()].sort((a, b) => a.ts - b.ts);
}

function digest(data) {
  const out = [];
  const now = Math.floor(Date.now() / 1000);
  out.push(`Local data recorded by Top Frame on this Mac. Today is ${stamp(now)}.`);
  out.push("The 10-second samples cover the last 3 days at most; battery and disk history keep one row per day.");
  const hours = hourly(data.dvr).filter((h) => h.ts > now - 3 * 86400);
  out.push("");
  out.push(`## Hourly system samples (${hours.length} hours, oldest first)`);
  out.push("columns: hour cpu_avg% cpu_peak% temp_peakC mem_peak battery_low% system_peakW charger_peakW down_peak up_peak marks [busiest process at a marked sample]");
  for (const h of hours) {
    out.push(
      [
        hourLabel(h.ts),
        `cpu=${h.cpuN ? Math.round(h.cpu / h.cpuN) : "?"}/${Math.round(h.cpuMax)}`,
        `temp=${h.temp === undefined ? "?" : Math.round(h.temp)}`,
        `mem=${bytes(h.mem)}`,
        `batt=${h.batt === undefined ? "?" : Math.round(h.batt)}`,
        `sysW=${round1(h.sysW)}`,
        `chgW=${round1(h.chgW)}`,
        `down=${bytes(h.down)}/s`,
        `up=${bytes(h.up)}/s`,
        `marks=${h.marks.size ? [...h.marks].join(", ") : "-"}`,
        h.top.length ? `busy=${[...new Set(h.top)].slice(0, 2).join(", ")}` : "",
      ]
        .filter(Boolean)
        .join(" ")
    );
  }
  if (data.battery.length) {
    out.push("");
    out.push("## Battery, one row per day (oldest first): date health% cycles avoided_cycles charge_limit");
    for (const r of data.battery.slice(-30)) {
      out.push(`${r.date} health=${r.health ?? "?"} cycles=${r.cycles ?? "?"} avoided=${r.avoided_cycles ?? "?"} limit=${r.charge_limit ?? "-"}`);
    }
  }
  if (data.disk.length) {
    out.push("");
    out.push("## Disk, one row per day (oldest first): date device status written written_delta wear%");
    for (const r of data.disk.slice(-30)) {
      out.push(`${r.date} ${r.device} ${r.status ?? "?"} written=${bytes(r.written)} delta=${bytes(r.written_delta)} wear=${r.wear_used_pct ?? "?"}`);
    }
  }
  return out.join("\n");
}

// The few rows the dropdown shows, so every answer can be checked against the recording it cites.
function evidence(data) {
  const out = [];
  const hours = hourly(data.dvr);
  for (const h of hours.filter((x) => x.marks.size).slice(-3)) {
    out.push(`${hourLabel(h.ts)} ${MID} ${[...h.marks].join(", ")} ${MID} cpu peak ${Math.round(h.cpuMax)}% ${MID} temp ${h.temp === undefined ? "?" : Math.round(h.temp)}C`);
  }
  const hot = hours.slice().sort((a, b) => (b.temp ?? -1) - (a.temp ?? -1))[0];
  if (hot && hot.temp !== undefined) out.push(`Hottest hour ${hourLabel(hot.ts)} ${MID} ${Math.round(hot.temp)}C ${MID} cpu peak ${Math.round(hot.cpuMax)}%`);
  for (const r of data.battery.slice(-2)) out.push(`Battery ${r.date} ${MID} ${r.health ?? "?"}% health ${MID} ${r.cycles ?? "?"} cycles`);
  const d = data.disk.slice(-1)[0];
  if (d) out.push(`Disk ${d.date} ${MID} ${d.device} ${MID} ${d.status ?? "?"} ${MID} ${bytes(d.written)} written`);
  return out.slice(0, 8);
}

const SYSTEM_PROMPT =
  "You answer questions about THIS Mac's own recorded history, which Top Frame recorded locally. " +
  "Use only the data given: never invent a reading. Name the day (and hour where it matters) and the metric each claim rests on. " +
  "If the recordings do not cover the period asked about, say so in one line instead of guessing. At most 4 sentences.";

function callModel({ provider, baseUrl, model, apiKey, question, data }) {
  const messages = [
    { role: "system", content: SYSTEM_PROMPT },
    { role: "user", content: `Data:\n${data}\n\nQuestion: ${question}` },
  ];
  const url = provider === "ollama" ? `${baseUrl}/api/chat` : `${baseUrl}/chat/completions`;
  const body = provider === "ollama" ? { model, stream: false, messages } : { model, messages };
  // Everything is handed over on standard input as a curl config, so neither the key nor the question
  // shows up in the process list.
  const option = (name, value) => `${name} = "${String(value).replace(/[\r\n]+/g, " ").replace(/[\\"]/g, "\\$&")}"\n`;
  let conf = option("url", url) + option("header", "content-type: application/json");
  if (provider !== "ollama" && apiKey) conf += option("header", `authorization: Bearer ${apiKey}`);
  conf += option("data-binary", JSON.stringify(body));
  const run = spawnSync("/usr/bin/curl", ["-q", "-sS", "--max-time", "25", "-K", "-"], { input: conf, encoding: "utf8", maxBuffer: 4 * 1024 * 1024 });
  if (run.error) return { error: run.error.message };
  if (run.status !== 0) return { error: (run.stderr || "").trim() || `backend exited with code ${run.status}` };
  let reply;
  try {
    reply = JSON.parse(run.stdout);
  } catch {
    return { error: "the model backend did not answer with JSON" };
  }
  const content = provider === "ollama" ? reply && reply.message && reply.message.content : reply && reply.choices && reply.choices[0] && reply.choices[0].message && reply.choices[0].message.content;
  if (!content) {
    const reason = (reply && reply.error && (reply.error.message || reply.error)) || "the model backend returned no answer";
    return { error: String(reason) };
  }
  return { answer: String(content).trim() };
}

function config(env) {
  const provider = (env.ASK_PROVIDER || "ollama").trim().toLowerCase();
  const baseUrl = (env.ASK_BASE_URL || (provider === "ollama" ? DEFAULT_OLLAMA : "")).trim().replace(/\/+$/, "");
  return {
    question: (env.ASK_QUESTION || "").trim(),
    provider,
    model: (env.ASK_MODEL || "").trim(),
    apiKey: (env.ASK_API_KEY || "").trim(),
    baseUrl,
    dataDir: (env.ASK_DATA_DIR || env.TOPFRAME_CONFIG_DIR || "").trim(),
  };
}

function setup(missing, cfg) {
  rows.length = 0;
  line("Ask My Mac !");
  sep();
  if (missing.question) line("Set ASK_QUESTION in Settings › Plugins to the question to answer");
  if (missing.backend) {
    line("Choose a model backend: ASK_MODEL and ASK_BASE_URL are required");
    line(`Local: ASK_PROVIDER=ollama ASK_BASE_URL=${DEFAULT_OLLAMA} ASK_MODEL=llama3.1`);
    line("Hosted: ASK_PROVIDER=openai ASK_BASE_URL=https://api.openai.com/v1 ASK_API_KEY=…");
  }
  if (missing.data) {
    line(`Recordings not readable ${MID} ${missing.data}`);
    line("Turn on the recording in Settings › System history, then press Run now");
  }
  if (missing.backend || missing.data) line("Privacy: nothing is sent anywhere until you set a backend");
  sep();
  line("Ask My Mac setup guide", `href=${GUIDE}`);
  flush();
}

function answer(cfg, text, data) {
  const result = callModel({ provider: cfg.provider, baseUrl: cfg.baseUrl, model: cfg.model, apiKey: cfg.apiKey, question: cfg.question, data: text });
  rows.length = 0;
  line(result.answer ? "Ask My Mac" : "Ask My Mac !");
  sep();
  line(`Q: ${cfg.question}`);
  if (result.answer) for (const w of wrap(result.answer, 78).slice(0, 12)) line(w);
  else {
    line(`No answer: ${result.error}`);
    line("Check ASK_BASE_URL, ASK_MODEL and ASK_API_KEY in Settings › Plugins");
  }
  sep();
  const ev = evidence(data);
  if (ev.length) {
    line("From your own recordings:");
    for (const e of ev) line(e);
  } else {
    line("No recorded samples in the last 3 days to cite");
  }
  sep();
  line(`Backend ${cfg.provider} ${cfg.model} at ${cfg.baseUrl}`);
  line("Ask My Mac guide", `href=${GUIDE}`);
  flush();
}

function main() {
  const cfg = config(process.env);
  const missing = { question: !cfg.question, backend: !cfg.model || !cfg.baseUrl, data: "" };
  const data = cfg.dataDir ? loadData(cfg.dataDir) : null;
  if (data && data.missing) missing.data = data.missing;
  if (!cfg.dataDir) missing.data = "ASK_DATA_DIR is not set";
  if (missing.question || missing.backend || !data || missing.data) return setup(missing, cfg);
  return answer(cfg, digest(data), data);
}

// `node ask-my-mac.cjs --self-check` — no network, no real data; proves the digest and the row
// cleaner behave before a model is ever involved.
function selfCheck() {
  const dir = fs.mkdtempSync(path.join(require("os").tmpdir(), "ask-my-mac-"));
  const now = Math.floor(Date.now() / 1000);
  fs.writeFileSync(
    path.join(dir, "dvr-1.jsonl"),
    [
      { ts: now - 3600, cpu: 92, temp: 78.4, mem: 9 * 1024 ** 3, battery: 64, system_watts: 14.2, charger_watts: 0, down: 1024, up: 100, marks: ["Thermal pressure"], top: { cpu: [{ name: "WindowServer", cpu: 41.5 }] } },
      { ts: now - 1800, cpu: 20, temp: 40, mem: 4 * 1024 ** 3, battery: 60, marks: [] },
    ].map((r) => JSON.stringify(r)).join("\n") + "\n"
  );
  fs.writeFileSync(path.join(dir, "battery_history.jsonl"), `${JSON.stringify({ date: "2026-01-02", health: 91, cycles: 123, avoided_cycles: 4, charge_limit: 80 })}\n`);
  fs.writeFileSync(path.join(dir, "disk_history.jsonl"), `${JSON.stringify({ date: "2026-01-02", device: "disk0", status: "Verified", written: 1024 ** 4, written_delta: 12 * 1024 ** 3, wear_used_pct: 3 })}\n`);
  const text = digest(loadData(dir));
  fs.rmSync(dir, { recursive: true, force: true });
  const check = (ok, what) => {
    if (!ok) {
      process.stderr.write(`self-check failed: ${what}\n`);
      process.exit(1);
    }
  };
  check(text.includes("Thermal pressure"), "the marked hour reached the digest");
  check(text.includes("WindowServer 42%"), "the marked hour's busiest process reached the digest");
  check(text.includes("health=91"), "battery history reached the digest");
  check(text.includes("written=1.0TB"), "disk history reached the digest");
  check(!strip("a | b").includes("|"), "a pipe inside a row title is neutralised");
  check(wrap("one two three four", 8).join(" ") === "one two three four", "wrapping keeps every word");
  rows.length = 0;
  line("Ask My Mac guide", `href=${GUIDE}`);
  check(rows[0] === `Ask My Mac guide | href=${GUIDE}`, "a clickable row keeps its href option");
  rows.length = 0;
  process.stdout.write("ask-my-mac self-check ok\n");
}

if (process.argv.includes("--self-check")) selfCheck();
else main();
