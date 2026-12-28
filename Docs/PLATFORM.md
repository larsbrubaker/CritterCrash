# Critter Crash on the platform

Critter Crash plays on greatfriendsgames.com, at `/play/critter-crash/`. The platform it uses
(accounts, cloud saves, leaderboards, rooms and QR codes, peer-to-peer play, hosting, staging and
releases) is designed once for every game, in the GreatFriendsGames repository's `Docs/PLATFORM.md`.

- **Phone controllers** go through the site's relay, with the engine's `gfg-pad`
  (`critter-crash-web/src/link.rs`). `crates/critter-pad` is what the messages say, and the desktop
  window's own link over the home network.
- **Playing together** (planned) is for one big screen with phones as controllers, or a phone each.
  The modes are in `Docs/design/index.html`.
