// obliterhex.com, the game's address until December 2026, when it became Critter Crash and moved to
// greatfriendsgames.com. Every address here leads there: the ones that played it to the game, the
// rest to its page.
const SITE = 'https://greatfriendsgames.com';

export default {
  fetch(request) {
    const { pathname } = new URL(request.url);
    const played = /^\/(lab|play)(\/|$)/.test(pathname);
    return Response.redirect(SITE + (played ? '/play/critter-crash/' : '/critter-crash'), 301);
  },
};
