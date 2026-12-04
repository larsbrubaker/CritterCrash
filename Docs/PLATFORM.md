# oneanddone.games: the platform

A home for many games. ObliterHex is the first. Everything is Rust. The domain's DNS is already on
Cloudflare (Lars's account also holds greatfriendsgames.com, thisgirlgames.com,
thisguygames.com and instant-astronomer.com).

## 1. What it does

1. **Serves the games**: `oneanddone.games` is a portal listing the games. Each game is at
   `oneanddone.games/<game>` (for example `/obliterhex`), and a game with its own domain is also
   served there: **obliterhex.com** is ObliterHex's home and the address we advertise.
   One account covers every game, whichever address it's played at (see Domains below).
2. **Accounts** that work on any device.
3. **Cloud saves**: progress follows you from phone to tablet to desktop.
4. **Leaderboards and stats.**
5. **Matchmaking**: create a room, show a QR code, a friend scans it and joins.
6. **Peer-to-peer play**: players connect directly to each other; the server only helps them find
   each other, and relays traffic when a direct link is impossible.

## 2. Recommended architecture: Rust on Cloudflare

Since the domain is already on Cloudflare, we recommend building the server as Rust compiled to
wasm on Cloudflare Workers (`workers-rs`), using Cloudflare's storage:

| Piece | Cloudflare product | What for |
|---|---|---|
| Game files (wasm, assets) | Workers static assets (or R2 for big asset packs) behind the CDN | Fast global download, cached at the edge |
| API (accounts, saves, leaderboards) | Worker in Rust | Stateless HTTP API |
| Database | D1 (SQLite) | Accounts, saves' metadata, leaderboards |
| Big blobs | R2 | Save files, replays, user uploads |
| Rooms and matchmaking | Durable Objects (one per room) | Holds a room's members and relays WebRTC signalling over WebSocket |
| Relays ("tunnelling") | Cloudflare Realtime TURN | Relays peer traffic when NAT blocks a direct link |

**Why**: no servers to run, global by default, costs nothing at low traffic, WebSockets scale
through Durable Objects, and TURN relays are a managed service.

**The alternative**: an `axum` server in a container (on Fly.io or Hetzner) behind Cloudflare,
with Postgres and our own `coturn` relay. More control, long-running processes, ordinary Rust
(tokio). We'd switch if Workers' limits get in the way: CPU per request, wasm-only crates, or
wanting authoritative game servers later.

**A shared crate** (`oad-protocol`) defines every message, save format and API type. It builds
for the game (wasm and native) and for the server, so client and server never disagree.

## 3. Domains

| Address | Serves |
|---|---|
| `obliterhex.com` | The game itself (the main address for players) and its share and join links |
| `oneanddone.games` | The portal of all games; `/obliterhex` serves the same build |
| `api.oneanddone.games` | The shared API: accounts, saves, leaderboards, rooms |

- Both domains are on Lars's Cloudflare account, so one Worker deployment can serve both.
- **Passkeys are tied to one domain.** The account's passkeys belong to `oneanddone.games`, and
  `oneanddone.games/.well-known/webauthn` lists `obliterhex.com` as a related origin, so the same
  passkey signs you in on either address (supported in current Chrome and Safari; the email link
  is the fallback where it isn't).
- Saves made while playing at either address are the same account's saves, because both talk to
  `api.oneanddone.games`.

## 4. Accounts

- **Play first, sign in later.** A new player gets a guest identity on their device and plays
  at once. Signing in later keeps that guest's progress.
- **Sign-in**: passkeys (WebAuthn: Face ID, fingerprint) as the main way, with email magic links
  as the fallback. Sign in with Apple and Google can come later.
- **Sessions**: a short-lived signed token (JWT) plus a refresh token in an HttpOnly cookie.

## 5. Cloud saves

- The game is **offline-first**: it always saves locally (IndexedDB in the browser) and syncs
  when it can.
- Each save has a revision number. The server accepts a write only on top of the revision it
  has; on conflict, the game keeps the further-progressed save (by a progress score) and
  keeps the other as a backup, so nothing is lost silently.
- Saves are versioned formats from `oad-protocol`, with upgrades for old versions.
- **Cheating**: single-player saves are trusted (it's your own game). Leaderboard entries carry
  their command log; because the simulation is deterministic, the server (or a nightly job) can
  replay the top entries to verify them.

## 6. Matchmaking by QR code

1. A host taps **Play with a friend**. The game asks the API for a room; a Durable Object is
   created and returns a short code, for example `HEX-7K2Q`.
2. The game shows a QR code for `https://obliterhex.com/j/HEX-7K2Q` and the code in text.
3. The friend scans it with their phone camera (no app needed: it opens the game in the
   browser) or types the code into the game.
4. Both connect to the room's Durable Object by WebSocket, which passes WebRTC offers, answers
   and network candidates between them.
5. They connect peer to peer over a **WebRTC data channel**. If that fails, the traffic goes
   through a TURN relay. The room stays open for reconnects and closes when empty.

Public matchmaking (find strangers) can use the same rooms with a queue in a Durable Object.

## 7. Peer-to-peer play

- **Netcode**: deterministic lockstep with rollback. Each peer sends only its inputs for each
  tick; every peer simulates the same world. Late inputs are predicted and corrected by rolling
  back and replaying, so the game feels instant on your own device. XRPG's deterministic fixed
  ticks and `Command`s are what make this possible.
- **Co-op first**: 2 to 4 players in the host's world. Each player keeps what they earn in their
  own save.
- **Host leaving**: the session can move to another peer, since every peer has the whole world.
- **Browser**: WebRTC through `web-sys`. **Native**: the `webrtc` Rust crate (or `str0m`).

## 8. Order of work

1. Static hosting: the M0 web build at obliterhex.com, and the portal page at oneanddone.games. (M0)
2. Guest identities and cloud saves. (M4)
3. Passkey sign-in and account linking. (M4)
4. Leaderboards. (M4)
5. Rooms, QR codes, signalling, TURN, and P2P co-op. (M5)

## 9. Decisions for Lars

1. **Workers (recommended) or an axum server** for the backend?
2. **Repo**: a separate `Platform` repo (recommended: it serves every game) or inside ObliterHex?
3. **Which sign-in methods** at launch?
4. **Privacy and age**: do we collect only what we need (recommended: no email for guests,
   passkeys need none), and is the audience under 13 (that changes the legal requirements)?
