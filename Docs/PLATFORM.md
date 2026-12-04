# ObliterHex on the platform

ObliterHex plays on greatfriendsgames.com and obliterhex.com. The platform it uses (accounts,
cloud saves, leaderboards, rooms and QR codes, peer-to-peer play, hosting, staging and releases)
is designed once for every game, in the GreatFriendsGames repository's `Docs/PLATFORM.md`.

What is ObliterHex's own:

- **Join links** use its domain: `obliterhex.com/j/CODE` opens the game straight into a friend's
  room.
- **Co-op** is 2 to 4 players in the host's world, deterministic lockstep with rollback; each
  player keeps what they earn in their own save.
- **Leaderboards**: fastest Warden kills and the endless Overmind Surge, verified by replaying the
  run's commands.
- **Releases** go to staging on every merge to `main`, and to players only when promoted
  (the platform doc's "Releasing a game").
