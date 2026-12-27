# ObliterHex on the platform

ObliterHex plays on greatfriendsgames.com and obliterhex.com. The platform it uses (accounts,
cloud saves, leaderboards, rooms and QR codes, peer-to-peer play, hosting, staging and releases)
is designed once for every game, in the GreatFriendsGames repository's `Docs/PLATFORM.md`.

What is ObliterHex's own (planned; none of it is built yet):

- **Playing together** is for one big screen with phones as controllers, or a phone each. The modes
  are in `Docs/design/index.html`.
- **Phone controllers**: the lab still uses its own relay (`web/worker`, `crates/spider-pad`) until
  the engine's `gfg-pad` takes over.
