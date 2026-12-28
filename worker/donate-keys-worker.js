const REPO = "primee07/Keys-DB";
const FILE_PATH = "keys.json";
const MAX_KEYS_PER_REQ = 5000;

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
      return json({ ok: false, error: "Expected { keys: { depotId: hexKey } }" }, 400);
    }

    const incoming = {};
    let count = 0;
    for (const [depotId, key] of Object.entries(rawKeys)) {
      if (!/^\d{1,12}$/.test(depotId)) continue;
      if (typeof key !== "string" || !/^[0-9a-fA-F]{16,128}$/.test(key.trim())) continue;
      incoming[depotId] = key.trim().toLowerCase();
      count++;
      if (count >= MAX_KEYS_PER_REQ) break;
    }

    if (count === 0) {
      return json({ ok: false, error: "No valid depot keys in payload" }, 400);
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

