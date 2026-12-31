const REPO = "primee07/Keys-DB";
const FILE_PATH = "keys.json";
const MAX_KEYS_PER_REQ = 500;
const DEPOT_ID_RE = /^[1-9]\d{0,9}$/;
const DEPOT_KEY_RE = /^[0-9a-f]{64}$/;

function isValidDepotKey(hex) {
  if (!DEPOT_KEY_RE.test(hex)) return false;
  // Real AES-256 depot keys are 32 pseudorandom bytes: reject repeated/dummy patterns.
  const uniqueBytes = new Set();
  for (let i = 0; i < 64; i += 2) {
    uniqueBytes.add(hex.slice(i, i + 2));
  }
  if (uniqueBytes.size < 20) return false;
  // Reject simple repeating chunks (2, 4, 8, or 16 hex chars).
  for (const period of [2, 4, 8, 16]) {
    if (hex.slice(0, period).repeat(64 / period) === hex) return false;
  }
  // Reject sequential nibble runs (e.g. 0123456789abcdef...).
  let seq = 0;
  for (let i = 1; i < 64; i++) {
    const a = parseInt(hex[i - 1], 16);
    const b = parseInt(hex[i], 16);
    if ((a + 1) % 16 === b || (b + 1) % 16 === a) seq++;
  }
  if (seq > 24) return false;
  return true;
}

export default async function handler(req, res) {
  if (req.method !== "POST") {
    return res.status(405).json({ ok: false, error: "Method not allowed" });
  }

  const contentType = String(req.headers["content-type"] || "");
  if (!contentType.toLowerCase().includes("application/json")) {
    return res.status(415).json({ ok: false, error: "Content-Type must be application/json" });
  }

  const requiredAuth = process.env.DONATE_AUTH_TOKEN;
  if (requiredAuth && req.headers.authorization !== `Bearer ${requiredAuth}`) {
    return res.status(401).json({ ok: false, error: "Unauthorized" });
  }

  const token = process.env.GITHUB_TOKEN;
  if (!token) {
    return res.status(500).json({ ok: false, error: "GITHUB_TOKEN env var is not configured" });
  }

  const payload = req.body;
  const rawKeys =
    payload && typeof payload.keys === "object" && !Array.isArray(payload.keys)
      ? payload.keys
      : payload;

  if (!rawKeys || typeof rawKeys !== "object" || Array.isArray(rawKeys)) {
    return res.status(400).json({ ok: false, error: "Expected { keys: { depotId: 64-hex key } }" });
  }

  const entries = Object.entries(rawKeys);
  if (entries.length === 0 || entries.length > MAX_KEYS_PER_REQ) {
    return res.status(400).json({
      ok: false,
      error: `Expected between 1 and ${MAX_KEYS_PER_REQ} depot keys per request`,
    });
  }

  const incoming = {};
  let count = 0;
  let rejected = 0;
  for (const [depotId, rawKey] of entries) {
    const id = String(depotId).trim();
    const key = typeof rawKey === "string" ? rawKey.trim().toLowerCase() : "";
    if (!DEPOT_ID_RE.test(id) || !isValidDepotKey(key)) {
      rejected++;
      continue;
    }
    incoming[id] = key;
    count++;
  }

  if (count === 0) {
    return res.status(400).json({ ok: false, error: "No valid 64-hex Steam depot keys in payload", rejected });
  }
  if (rejected > count) {
    return res.status(400).json({ ok: false, error: "Payload rejected: too many invalid depot keys", rejected });
  }

  const apiUrl = `https://api.github.com/repos/${REPO}/contents/${FILE_PATH}`;
  const ghHeaders = {
    Authorization: `Bearer ${token}`,
    Accept: "application/vnd.github+json",
    "User-Agent": "Keys-DB-Vercel",
    "X-GitHub-Api-Version": "2022-11-28",
  };

  let existing = {};
  let sha = undefined;

  const getRes = await fetch(apiUrl, { headers: ghHeaders });
  if (getRes.status === 200) {
    const fileData = await getRes.json();
    sha = fileData.sha;
    if (fileData.content) {
      try {
        existing = JSON.parse(Buffer.from(fileData.content, "base64").toString("utf8"));
      } catch {
        existing = {};
      }
    }
  } else if (getRes.status !== 404) {
    const errText = await getRes.text();
    return res.status(502).json({ ok: false, error: `GitHub GET failed (${getRes.status}): ${errText}` });
  }

  let added = 0;
  for (const [depotId, key] of Object.entries(incoming)) {
    if (!(depotId in existing)) {
      existing[depotId] = key;
      added++;
    }
  }

  const total = Object.keys(existing).length;
  if (added === 0) {
    return res.status(200).json({ ok: true, added: 0, total });
  }

  const sorted = Object.fromEntries(
    Object.entries(existing).sort((a, b) => Number(a[0]) - Number(b[0]))
  );
  const body = {
    message: `Donate ${added} depot key(s)`,
    content: Buffer.from(JSON.stringify(sorted, null, 2) + "\n", "utf8").toString("base64"),
    ...(sha ? { sha } : {}),
  };

  const putRes = await fetch(apiUrl, {
    method: "PUT",
    headers: { ...ghHeaders, "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });

  if (!putRes.ok) {
    const errText = await putRes.text();
    return res.status(502).json({ ok: false, error: `GitHub PUT failed (${putRes.status}): ${errText}` });
  }

  return res.status(200).json({ ok: true, added, total });
}

