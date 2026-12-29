import http from "node:http";
import { ActivityType, Client, GatewayIntentBits } from "discord.js";

const TOKEN = process.env.DISCORD_BOT_TOKEN;
const PORT = Number(process.env.PORT || 3080);
const GUILD_ID = process.env.GUILD_ID || "";

if (!TOKEN) {
  console.error("Missing DISCORD_BOT_TOKEN env var");
  process.exit(1);
}

const client = new Client({
  intents: [
    GatewayIntentBits.Guilds,
    GatewayIntentBits.GuildMembers,
    GatewayIntentBits.GuildPresences,
  ],
});

function activityKindLabel(type) {
  switch (type) {
    case ActivityType.Playing:
      return "Playing";
    case ActivityType.Streaming:
      return "Streaming";
    case ActivityType.Listening:
      return "Listening to";
    case ActivityType.Watching:
      return "Watching";
    case ActivityType.Competing:
      return "Competing in";
    default:
      return "Active in";
  }
}

async function getPresenceForUser(userId) {
  const guilds = GUILD_ID
    ? [client.guilds.cache.get(GUILD_ID)].filter(Boolean)
    : [...client.guilds.cache.values()];

  for (const guild of guilds) {
    let member = guild.members.cache.get(userId);
    if (!member) {
      try {
        member = await guild.members.fetch({ user: userId, withPresences: true });
      } catch {
        continue;
      }
    }
    if (!member) continue;

    const p = member.presence;
    const status = p?.status || "offline";
    const activities = p?.activities || [];

    const custom = activities.find((a) => a.type === ActivityType.Custom);
    const customStatus = custom?.state || null;

    const rich = activities.find((a) => a.type !== ActivityType.Custom);
    const activity = rich
      ? {
          kind: activityKindLabel(rich.type),
          name: rich.name || "",
          details: rich.details || null,
          state: rich.state || null,
        }
      : null;

    return { status, customStatus, activity };
  }

  return null;
}

const server = http.createServer(async (req, res) => {
  const url = new URL(req.url || "/", `http://localhost:${PORT}`);
  if (req.method !== "GET" || !url.pathname.startsWith("/presence")) {
    res.writeHead(404, { "Content-Type": "application/json" });
    res.end(JSON.stringify({ error: "Not found" }));
    return;
  }

  const parts = url.pathname.split("/").filter(Boolean);
  const userId = (url.searchParams.get("id") || parts[1] || "").trim();
  if (!/^\d{15,22}$/.test(userId)) {
    res.writeHead(400, { "Content-Type": "application/json" });
    res.end(JSON.stringify({ error: "Invalid user id" }));
    return;
  }

  try {
    const data = await getPresenceForUser(userId);
    if (!data) {
      res.writeHead(404, { "Content-Type": "application/json" });
      res.end(JSON.stringify({ error: "User not in shared server" }));
      return;
    }
    res.writeHead(200, {
      "Content-Type": "application/json",
      "Cache-Control": "no-store",
    });
    res.end(JSON.stringify(data));
  } catch (err) {
    res.writeHead(500, { "Content-Type": "application/json" });
    res.end(JSON.stringify({ error: String(err) }));
  }
});

client.once("ready", () => {
  console.log(`Presence bot logged in as ${client.user.tag}`);
  server.listen(PORT, "0.0.0.0", () => {
    console.log(`Presence API listening on :${PORT}/presence?id=<userId>`);
  });
});

client.login(TOKEN);

