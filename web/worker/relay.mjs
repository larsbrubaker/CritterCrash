// The pad relay: a Cloudflare Worker on obliterhex.com that joins the spider lab running in a
// browser to the phone that steers it. A browser game cannot run a server, so both ends open a
// WebSocket here instead and the relay passes their messages across. Its rules (which
// addresses, which messages, how fast) are in rules.mjs; wrangler.toml sends only /pad/ws/*
// here before the static files.
//
//   wss://<host>/pad/ws/<room>?role=host   the game (crates/spider-lab-web)
//   wss://<host>/pad/ws/<room>?role=pad    a phone (web/lab/pad/index.html)
//
// One Durable Object per room code holds the room's sockets.
//   phone to game:  the stick message {"l":[x,y],"r":[x,y]}, from the newest phone only
//   game to phones: an event (trick:SLAM, hit:0.42, smash, goal), to every phone
//   relay to game:  {"pad":true} when a phone joins (and on the game's own arrival if one is
//                   there), {"pad":false} when the last has left (and on arrival if none is)
//   relay to phone: {"host":true} / {"host":false}, the same for the game
// Anything else a socket sends is dropped, as is whatever comes faster than rules.mjs allows.
// A second game in a room takes the first one's place, and a fifth phone the oldest phone's;
// the one replaced is closed with code 4001.
//
// The sockets use the hibernation API, so a room with nothing to say costs nothing; what must
// outlive a sleep (each socket's number) is kept in the socket's attachment.
import { DurableObject } from "cloudflare:workers";

import {
  Bucket,
  LIMITS,
  MAX_PADS,
  RELAY_PREFIX,
  REPLACED,
  isEvent,
  isStickMessage,
  originAllowed,
  parseTarget,
} from "./rules.mjs";

const text = (body, status, headers = {}) =>
  new Response(body + "\n", { status, headers: { "Content-Type": "text/plain; charset=utf-8", ...headers } });

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    // Everything that is not the relay is the site's static files, as before there was a Worker.
    if (!url.pathname.startsWith(RELAY_PREFIX)) return env.ASSETS.fetch(request);
    const target = parseTarget(url);
    if (!target) return text("no such room or role", 404);
    if (!originAllowed(request.headers.get("Origin"), url.host)) {
      return text("this relay serves its own site only", 403);
    }
    if ((request.headers.get("Upgrade") || "").toLowerCase() !== "websocket") {
      return text("this address is a WebSocket", 426, { Upgrade: "websocket" });
    }
    return env.PAD_ROOM.get(env.PAD_ROOM.idFromName(target.room)).fetch(request);
  },
};

// One room: the game's socket and its phones'.
export class PadRoom extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    // Each socket's rate limit, by the socket's number. Lost when the room sleeps, which only
    // happens when nobody is sending.
    this.buckets = new Map();
  }

  async fetch(request) {
    const target = parseTarget(new URL(request.url));
    if (!target) return text("no such room or role", 404);
    const { 0: client, 1: server } = new WebSocketPair();
    const others = this.open(target.role);
    if (target.role === "host") {
      for (const old of others) this.replace(old, "another game took this room");
    } else {
      // Oldest first, so the ones over the limit are the ones that have been here longest.
      others.sort((a, b) => numberOf(a) - numberOf(b));
      for (const old of others.slice(0, Math.max(0, others.length + 1 - MAX_PADS))) {
        this.replace(old, "another phone took this place");
      }
    }
    const number = 1 + Math.max(0, ...this.ctx.getWebSockets().map(numberOf));
    this.ctx.acceptWebSocket(server, [target.role]);
    server.serializeAttachment({ number });
    if (target.role === "host") {
      say(server, { pad: this.open("pad").length > 0 });
      for (const pad of this.open("pad")) say(pad, { host: true });
    } else {
      say(server, { host: this.open("host").length > 0 });
      for (const host of this.open("host")) say(host, { pad: true });
    }
    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(socket, message) {
    const role = this.ctx.getTags(socket)[0];
    const limits = LIMITS[role];
    if (typeof message !== "string" || message.length > limits.maxLength) return;
    const number = numberOf(socket);
    let bucket = this.buckets.get(number);
    if (!bucket) {
      bucket = new Bucket(limits, Date.now());
      this.buckets.set(number, bucket);
    }
    if (!bucket.take(Date.now())) {
      if (bucket.abusive) socket.close(1008, "too many messages");
      return;
    }
    if (role === "pad") {
      // Only the newest phone steers; an older one still open gets the events and no say.
      if (!isStickMessage(message) || number !== this.newestPad()) return;
      for (const host of this.open("host")) send(host, message);
    } else if (isEvent(message)) {
      for (const pad of this.open("pad")) send(pad, message);
    }
  }

  async webSocketClose(socket, code, reason) {
    // Answer the close so the other end sees a clean one. 1005 and 1006 mean "no code given"
    // and may not be sent back.
    try {
      socket.close(code === 1005 || code === 1006 ? 1000 : code, reason);
    } catch {
      // Already closed: nothing to answer.
    }
    this.left(socket);
  }

  async webSocketError(socket) {
    this.left(socket);
  }

  // Tells the other end of the room when `socket` was the last of its role.
  left(socket) {
    const role = this.ctx.getTags(socket)[0];
    const number = numberOf(socket);
    this.buckets.delete(number);
    if (this.open(role).some((other) => numberOf(other) !== number)) return;
    if (role === "pad") {
      for (const host of this.open("host")) say(host, { pad: false });
    } else {
      for (const pad of this.open("pad")) say(pad, { host: false });
    }
  }

  // The sockets of a role that can still be sent to.
  open(role) {
    return this.ctx.getWebSockets(role).filter((socket) => socket.readyState === WebSocket.OPEN);
  }

  // The number of the phone that joined last, or 0 when there is none.
  newestPad() {
    return Math.max(0, ...this.open("pad").map(numberOf));
  }

  replace(socket, why) {
    this.buckets.delete(numberOf(socket));
    try {
      socket.close(REPLACED, why);
    } catch {
      // It closed by itself first.
    }
  }
}

// The number a socket was given when it joined: later sockets have larger ones.
function numberOf(socket) {
  const kept = socket.deserializeAttachment();
  return kept && typeof kept.number === "number" ? kept.number : 0;
}

function send(socket, message) {
  try {
    socket.send(message);
  } catch {
    // It closed between being listed and being sent to; its close handler tidies up.
  }
}

function say(socket, value) {
  send(socket, JSON.stringify(value));
}
