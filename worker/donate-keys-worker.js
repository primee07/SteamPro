const REPO = "primee07/Keys-DB";
const FILE_PATH = "keys.json";
const MAX_KEYS_PER_REQ = 500;
const DEPOT_ID_RE = /^[1-9]\d{0,9}$/;
const DEPOT_KEY_RE = /^[0-9a-f]{64}$/;

function isValidDepotKey(hex) {
  if (!DEPOT_KEY_RE.test(hex)) return false;
  const uniqueBytes = new Set();
  for (let i = 0; i < 64; i += 2) {
    uniqueBytes.add(hex.slice(i, i + 2));
  }
  if (uniqueBytes.size < 20) return false;
  for (const period of [2, 4, 8, 16]) {
    if (hex.slice(0, period).repeat(64 / period) === hex) return false;
  }
  let seq = 0;
  for (let i = 1; i < 64; i++) {
    const a = parseInt(hex[i - 1], 16);
    const b = parseInt(hex[i], 16);
    if ((a + 1) % 16 === b || (b + 1) % 16 === a) seq++;
  }
  if (seq > 24) return false;
  return true;
}

function json(data, status = 200) {
  return new Response(JSON.stringify(data), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

function encodeBase64Utf8(str) {
  const bytes = new TextEncoder().encode(str);
  let bin = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    bin += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(bin);
}

function decodeBase64Utf8(b64) {
  const bin = atob(b64.replace(/\s+/g, ""));
  const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
  return new TextDecoder().decode(bytes);
}

export default {
  async fetch(request, env) {
    if (request.method !== "POST") {
      return json({ ok: false, error: "Method not allowed" }, 405);
    }
    const contentType = request.headers.get("content-type") || "";
    if (!contentType.toLowerCase().includes("application/json")) {
      return json({ ok: false, error: "Content-Type must be application/json" }, 415);
    }
    if (env.DONATE_AUTH_TOKEN && request.headers.get("authorization") !== `Bearer ${env.DONATE_AUTH_TOKEN}`) {
      return json({ ok: false, error: "Unauthorized" }, 401);
    }
    if (!env.GITHUB_TOKEN) {
      return json({ ok: false, error: "GITHUB_TOKEN secret is not configured" }, 500);
    }

    let payload;
    try {
      payload = await request.json();
    } catch {
      return json({ ok: false, error: "Invalid JSON body" }, 400);
    }

    const rawKeys = payload && typeof payload.keys === "object" && !Array.isArray(payload.keys)
      ? payload.keys
      : payload;

    if (!rawKeys || typeof rawKeys !== "object" || Array.isArray(rawKeys)) {
      return json({ ok: false, error: "Expected { keys: { depotId: 64-hex key } }" }, 400);
    }

    const entries = Object.entries(rawKeys);
    if (entries.length === 0 || entries.length > MAX_KEYS_PER_REQ) {
      return json({ ok: false, error: `Expected between 1 and ${MAX_KEYS_PER_REQ} depot keys per request` }, 400);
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
      return json({ ok: false, error: "No valid 64-hex Steam depot keys in payload", rejected }, 400);
    }
    if (rejected > count) {
      return json({ ok: false, error: "Payload rejected: too many invalid depot keys", rejected }, 400);
    }

    const apiUrl = `https://api.github.com/repos/${REPO}/contents/${FILE_PATH}`;
    const ghHeaders = {
      Authorization: `Bearer ${env.GITHUB_TOKEN}`,
      Accept: "application/vnd.github+json",
      "User-Agent": "Keys-DB-Worker",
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
          existing = JSON.parse(decodeBase64Utf8(fileData.content));
        } catch {
          existing = {};
        }
      }
    } else if (getRes.status !== 404) {
      const errText = await getRes.text();
      return json({ ok: false, error: `GitHub GET failed (${getRes.status}): ${errText}` }, 502);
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
      return json({ ok: true, added: 0, total });
    }

    const sorted = Object.fromEntries(
      Object.entries(existing).sort((a, b) => Number(a[0]) - Number(b[0]))
    );
    const body = {
      message: `Donate ${added} depot key(s)`,
      content: encodeBase64Utf8(JSON.stringify(sorted, null, 2) + "\n"),
      ...(sha ? { sha } : {}),
    };

    const putRes = await fetch(apiUrl, {
      method: "PUT",
      headers: { ...ghHeaders, "Content-Type": "application/json" },
      body: JSON.stringify(body),
    });

    if (!putRes.ok) {
      const errText = await putRes.text();
      return json({ ok: false, error: `GitHub PUT failed (${putRes.status}): ${errText}` }, 502);
    }

    return json({ ok: true, added, total });
  },
};

