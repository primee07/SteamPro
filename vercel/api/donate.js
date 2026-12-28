const REPO = "primee07/Keys-DB";
const FILE_PATH = "keys.json";
const MAX_KEYS_PER_REQ = 5000;

export default async function handler(req, res) {
  if (req.method !== "POST") {
    return res.status(405).json({ ok: false, error: "Method not allowed" });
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
    return res.status(400).json({ ok: false, error: "Expected { keys: { depotId: hexKey } }" });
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
    return res.status(400).json({ ok: false, error: "No valid depot keys in payload" });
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

