# Staff portal

The staff portal has an address of its own,
[admin.snooklegend.app](https://admin.snooklegend.app/): Next.js, React and
TypeScript, in the website's repository
([snooklegend.app](https://github.com/allansomensi/snooklegend.app), `src/app/admin`
and `src/admin`), published by Vercel with the site (the same project, a
domain of its own; the website has no `/admin`). It calls the server's staff API (`/admin/api`,
`crates/server/src/admin.rs`), which answers browsers only from the portal's
origin (`SNOOK_LEGEND_ADMIN_ORIGIN`, CORS without credentials); `/admin` on
the server leads to the portal. The portal has a strict Content Security
Policy (a nonce per page; the only server it talks to is the API).
Staff sign in with their game account and a code from an authenticator
app (two-step verification, required: see below); the portal's session is
separate from the game's, is sent as a bearer token (never a cookie, so
there is no CSRF surface), is kept for the browser tab only, and lasts 8
hours. A device can be kept signed in for 30 days without use.

The server keeps what needs the live lounge (who's online, games in
progress, the chat, the replays rebuilt with the physics) behind the API;
everything on screen is the portal's.

## Signing in: two-step verification (0.12.3)

Every moderator and administrator signs in with their password **and** a
six-digit code from an authenticator app (Google Authenticator, Microsoft
Authenticator, 1Password, Authy…).

- **The first time**, after the password, the portal shows a QR code to
  scan (on the phone itself, "Open in the app" adds it, or the key can be
  typed), asks for the code the app shows, and then shows **ten recovery
  codes**: each signs in once instead of a code, for a lost phone. They are
  shown once; "I saved my recovery codes" comes before the portal.
- **Then**, every sign-in asks for the code (or a recovery code). A code is
  used once, and a wrong one counts against the account (ten in fifteen
  minutes stop it for a while; thirty in a day stop it until the next day,
  write it in the audit log and tell the account's e-mail: someone has its
  password. Resetting the password lifts it).
- **Keep me signed in on this device** (ticked by default in the installed
  app): the device stays signed in without the password or the code until
  it goes 30 days unused. A new 8-hour session is made from it whenever the
  tab's ends.
- **Your account** (the account menu, top right): when two-step verification
  was turned on, the recovery codes left and "Make new codes" (with a code
  of the app), the devices kept signed in (which one is this; sign one out),
  and "Sign out everywhere". Signing out from the menu signs this device out
  too.
- **In the game**, an account of the staff with two-step verification on is
  asked for the code too when it signs in with the password (a saved
  session doesn't ask).
- **A lost phone and no codes left:** an administrator opens the player's
  page → More → *Turn two-step verification off…*; that staff member is
  signed out of the portal everywhere and sets it up again at their next
  sign-in. The player's page says whether it is on. (The only
  administrator: see `DEPLOY.pt-BR.md`, step 3.)
- A new password (in the game or by e-mail), a ban, or a role taken away
  signs every portal session and device out.

## Using it

- **Languages:** Português (Brasil), English and Español — picked from the
  browser, changed on the sign-in page, in the top bar or the account menu,
  and remembered. Dates, numbers, money and country names follow the
  language. The server's own messages (errors) are translated too.
- **Themes:** dark (default) and light, from the top bar; remembered.
- **Search** (top bar, or press `/`): players by name (for administrators,
  a recovery e-mail, whole, finds its account too); `#123` opens game 123
  in the replay viewer.
- **Links:** every page and filter has its own address
  (`/players/ana/moderation/`, `/reports/?status=open`…): bookmark it, send
  it to another staff member, use the browser's back button.
- **Keyboard:** `?` lists the shortcuts; `g` then a letter goes to a page
  (`g d` dashboard, `g p` players, `g r` reports, `g l` live, `g c` chat…);
  `Esc` closes a dialog or the replay viewer.
- **Phones:** the sidebar folds into a menu; tables scroll sideways.
- Destructive actions always ask first, and say what the player will see.

## Pages

| Page | What it is for |
|---|---|
| **Dashboard** | Who is online and the games of the last 24 hours (each split by rules), games now, the queue, open reports, accounts, revenue; activity in the last 48 hours; the latest staff actions; the server's health; warnings (nothing saved, restarting, every player behind one address). |
| **Live** | Games in progress with their rules (watch any of them as it is played), the players online with what they are doing (looking for a game, against the computer, away…), their rules and their rating under them, what each plays on, tournaments with their rules and brackets or arena standings; players online from one address are marked (a game between two of them too), and administrators see each player's address. Refreshes every 10 s. |
| **Players** | Every account with its rating under each of the rules (league and rated games): search, filter (online, staff, banned, muted, deleted), sort (newest, seen most recently, highest rating under the Brazilian or the official rules, name), pages of 50. Administrators can search by an IP address (the accounts made from it and those connected from it now). |
| **A player** | Tabs: *Overview* (a card for each of the rules: rating, league (kept for good, by the peak; marked while the first ten games are provisional), peak, record; numbers, account, standing, what they play on, and every platform and way of installing the account has signed in with, with the version, the first and the latest time and how many times; the addresses the account was made from and is connected from, for administrators, and the other accounts made from the same address, for every staff member), *Moderation* (reports about them, staff notes and warnings, the history of every staff action on the account), *Games* (the rules of each, filtered by rules; watch or download each replay), *Economy* (coins, VIP, items, payments, Microsoft Store purchases, the coin history), *Achievements*. Actions in the header. |
| **Reports** | Open / action taken / dismissed / all, by reason, by player. Each report shows the game it is about (watch it), the chat before it, and how many reports there are about the same player. Warn, mute or ban from the report: it is then closed with what was done. |
| **Lounge chat** | The latest lines, newest first, with deleted ones (and who deleted them). Delete a line, remove it without a trace (administrators), warn or mute its author, clear the chat (administrators). Refreshes every 10 s. |
| **Fair play** | Players whose potting on hard shots is far above their league's, by the higher of their two ratings (a list to look at with the replays; nobody is punished by it). |
| **Board & announcements** | An announcement to the lounge now; the lounge's board (notice, event or rule, a button, pinned, for some days) with a live preview; the welcome message; players' "looking for a game" notes. |
| **Events** | Boosts and themed tournaments with a start and an end (see below): running now, coming up, past; how much experience and coins from games count right now. |
| **Economy** | Coins in wallets, VIP members, coins given and spent in 30 days by reason, the largest balances, revenue; the latest payments of everyone (mark test payments); the shop's catalogue. |
| **Metrics** | Players and games by day and by hour, retention by week of sign-up, from account to player, where players come from (country), revenue by day, the "Play now" waits (who waits, by rules). |
| **Audit log** | Every staff action: search by words, filter by action or player, load more, export as CSV. |
| **Server** | Version and protocol, uptime, memory, connections (by rules), writes waiting; health (database, restarts, addresses, Stripe, Microsoft Store); this server's settings; the weekly cup and its rules; the staff. |

## Roles

| | Moderator | Administrator |
|---|---|---|
| Every page above | ✓ | ✓ |
| Players' e-mails, payments and Microsoft Store purchases; where the staff sign in from | | ✓ |
| Players' addresses (IP): where an account was made from and is connected from, a search by address (0.14.3) | | ✓ |
| Which accounts share an address (made from it, or online from it now), without the address | ✓ | ✓ |
| Warn, mute / unmute, disconnect, ban / lift a ban, sign out everywhere, clear a status message | ✓ (not on staff) | ✓ |
| Staff notes (remove one's own) | ✓ | ✓ (remove any) |
| Answer reports (moderators: not about themselves nor about staff; an administrator also those about themselves, logged), delete a chat line, announcements, the board, "looking for a game" notes | ✓ | ✓ |
| Remove a chat line without a trace, clear the chat, the welcome message | | ✓ |
| Rename, change a role, set a new password | | ✓ |
| Give or take coins, give items or VIP days, take an item back, mark payments as test | | ✓ |
| Call off a tournament, send a stuck Microsoft Store purchase again | | ✓ |
| Schedule and call off events | | ✓ (moderators see them) |

The first administrators come from `SNOOK_LEGEND_ADMINS`; they can then
promote others from the portal. Nobody acts on their own account, except
signing out everywhere, notes and, for administrators, their own wallet —
all in the audit log like any other change.

## What each action does

- **Warn** (a text): the player sees it at once if online, else when they
  next sign in (in their game, in a notice that stays up longer than
  others). The player's page shows whether it was seen.
- **Staff note**: kept among the staff on the player's page; the player
  never sees it.
- **Mute** (15 minutes … 30 days, with a reason): the player can play but
  not chat or post on the board.
- **Ban** (1 day … for good, with a reason, previewed as the player reads
  it): the player is disconnected, every session is revoked and signing in
  shows the reason and how long. Banned players leave the leaderboard.
- **Disconnect**: closes the connection; a game in progress waits for them.
- **Sign out everywhere**: revokes every saved session.
- **Rename** (administrators): for a name that breaks the rules. It doesn't
  use one of the player's own three changes; they are signed out and sign
  in again under the new name. Not while they are in a game, at a table,
  in the queue or in a tournament (whoever took the name freed could take
  their seat): rename them once they are out.
- **New password** (administrators): for account recovery, after
  confirming who they are by their recovery e-mail (the server sends no
  e-mail); signs the player out everywhere.
- **Coins, items, VIP; take an item back** (administrators, always with a
  reason).
- **Delete a chat line**: players see it was deleted by the staff;
  **remove without a trace** (administrators): it disappears.
- **Call off a tournament** (administrators, before it starts): every
  entry fee goes back and the players are told. A weekly cup called off
  stays off; the next week's opens as usual.
- **Board**: notes pinned for everyone in the lounge's *Board* tab (rules,
  events, the next cup), for some days or until taken down. Each note is a
  notice (gold), an event (green) or a rule (blue), may be pinned above the
  others and may carry a button (to the tournaments, the shop, VIP or the
  missions). Players see a new note at once.
- **Test payments**: payments made with Stripe's test keys are marked
  *test* and left out of the revenue; others can be marked by hand. Coins
  they brought stay in the wallet: take them back with *Give coins* and a
  negative amount.

## Events

Scheduled on the *Events* page (administrators), with a title players see
as written, a start and an end in the staff member's time zone, and quick
picks (now for 24 hours, this weekend, the next 7 days; tonight or
Saturday at 8 pm for a tournament).

- **Experience ×2 or ×3**: every bit of experience counts that many times
  while it runs (games, the daily challenge, drills). Up to two weeks.
- **Coins from games ×2 or ×3**: the coins for finishing a rated game, and
  the day's cap with them. Purchases, prizes and the daily bonus are as
  usual. Up to two weeks.
- **Themed tournament**: under the Brazilian or the official rules (a rated
  one counts for the rating under them), a knockout (4, 8 or 16 seats) or an arena (10
  minutes to 3 hours, from the start to the end) that the server organises
  like the weekly cup: it opens for sign-up two hours before it starts,
  starts by itself, and is called off (fees back) if fewer than two
  signed up. It may be rated, take an entry fee and carry a **prize from
  the house** (paid 70% to the champion and 30% to the runner-up, on top of
  the entry fees' prizes). The house's prize needs four players or more,
  and is paid only to a player who won a game at the table (a knockout) or
  scored in games played (an arena): two accounts of one person meeting by
  walkover earn nothing from it.

Boosts of the same kind don't add up: the largest one running counts.
Players see the events running and those starting within two days on the
main menu and in the lounge, with what each does and when it starts or
ends, and an experience or coin notice says "(×2)" while a boost runs.
Calling an event off stops a boost at once; a tournament that is open for
sign-up is called off with every fee back (one that started plays on).

## Collection and items only won

Every item a player has keeps how and when they got it (bought for so many
coins, a friend's present, the welcome pack, an achievement, a tournament,
an event, VIP's item of the month, from the staff with the reason given).
The player sees it in the game's *Collection*; the portal shows it on the
player's page (`GET /admin/api/users/{name}/collection`, see
[ADMIN-API.md](ADMIN-API.md#collection-and-content)).

- **Items only won** (the catalogue's `earned`: the seasonal and event
  cues, tables and ball sets, the season champion's set, the pro arena,
  VIP's items of the month) are never sold. Administrators award them with
  **Give an item** on the player's page: the reason they write ("Christmas
  2026 winner") is what the player reads under the item.
- **Rarity** (common, rare, epic, legendary) is shown in the shop, the
  collection and the portal's catalogue. Items only won are at least epic.
- **Bound items** (`bound`: those of achievements, those only won, VIP's
  and the free ones) stay with whoever got them: they can't be given to a
  friend nor put up for auction.
- **Secret achievements** are shown as "???" in the game until won; the
  server sees them in each rated game's replay (three balls with one shot,
  a comeback from six balls behind, the 8 on an official break…).

Every staff action is written to the audit log with who, what, whom and
when, and shows on the player's *Moderation* tab.

## Inbox & moderation (0.12)

Every player has an **inbox** in the game (main menu and lounge, with the
count of what isn't read): what the staff and the game told them, kept
until read and after (the latest 200; pinned and unread ones stay). The
game words each notification in the player's language; what a staff
member writes comes through as written. *Important* ones ask the player to
confirm ("I read it") and pop up until they do; the portal shows when each
notification was read (or taken out of the inbox). Games older than 0.12
are told as before (a notice in English).

What each action tells the player, and what's new:

- **Message from the staff** (*A player*, staff): a text, optionally
  important and pinned for some days. Its read receipt is on the player's
  page.
- **Warn**: now also in the inbox, important and pinned for a week.
- **Mute** (minutes and a reason): in the inbox, pinned until it ends;
  while muted, the game says why and for how long whenever the player tries
  to write (lounge, table, status, "looking for a game" note, a present's
  message). **Unmute** tells them too.
- **Coins, items, VIP** from the staff: a present in the inbox ("Equip
  now" for an item).
- **Preview** ("Relatório da punição"): every action that notifies a
  player can be previewed first: the exact notification and how it reads
  in English, Portuguese and Spanish. Nothing is done.
- **Report answered with an action**: everyone who reported that player
  (this report, and the open ones about them) gets "thank you, the staff
  took action", never what action. A dismissal tells nobody.
- **Adjust a rating** (administrators): the rules, points to add or take
  (or the rating to put), a reason and optionally the game it is about.
  The peak follows (down by as much when points are taken, never under
  the rating); the player's rating chart shows the change; the player is
  told, with a button to watch the game.
- **Presents to many** (administrators): paste up to 500 usernames; coins,
  an item (also items only won) and/or VIP days, a reason and a message. A
  dry run first lists unknown names and who has the item already (they get
  the rest). One audit entry per player and a summary.
- **End a stuck game** (*Live*, administrators): give it to one player (the
  other resigns it; the rating changes as for a resignation; a tournament
  goes on) or end it without a result (nothing recorded; the players are
  sent back to sign in; not for a tournament's game). Both are told.
- **Annul a game** (*A player → Games*, administrators): a rated game's
  rating changes are given back to both players (shown in their charts),
  it leaves their rated games and wins, and a peak it made is worked out
  again. Both are told, with the game to watch. Once only.
- **A game shot by shot** (staff): every stroke with the player, power,
  spin, aim, the cue ball's placement, what it potted, fouls and how long
  it was thought over (games played from 0.12 on).
- **Timeline** (*A player*, staff): the account and others made from its
  address, games, purchases (payments for administrators), reports sent and
  received, staff actions, changes of name and country, notifications —
  newest first, paged.
- **Name and country history**: kept from 0.12 on; on the player's page
  and on their profile in the game ("Names and countries").
- **Banned words** (*Moderation → Words*, staff): per language (or `*`);
  the starting list has insults and slurs in Portuguese, English and
  Spanish. A line, a status, a note, a present's message or a new username
  with one is refused, and the player is told which word. Matching is by
  whole words (no false alarms inside innocent words), and sees through
  case, accents, repeated letters, spaced or dotted letters ("p.u.t.a") and
  leetspeak; words glued together get through (list those forms). Every
  list applies to everyone (the server doesn't know a line's language).
  The preview tells whether a text would be refused, and by which word.
- **Pin a chat line** (staff, from the portal or in the game: the star by
  a line): one line at the top of the lounge's chat for everyone, until
  unpinned or the line is deleted.
- **Mentions**: `@name` of a real player in the lounge chat
  and announcements is lit and opens their profile; the player mentioned
  hears a soft sound and sees a notice.
- **Links** (0.14.3): the game's own site (snooklegend.app) may be
  linked anywhere, and is lit and opens with a click (a player's page
  opens their profile in the game). Other sites only in private messages
  between friends who are both of age, and in the staff's own lines
  (chat, announcements, polls); anywhere else the line is refused and the
  player told which site. Shortened links (bit.ly, t.co…) are refused for
  everyone but the staff. A link to another site never opens at once: the
  game shows the site and the whole address first. The rules are in
  `crates/proto/src/links.rs`.
- The portal's own account and the lists of players carry their
  **avatar**.

## Operations & economy

Pages added in 0.12 (the endpoints are in [ADMIN-API.md](ADMIN-API.md),
"Operations & economy"). Moderators see them all except VIP members and the
exports; administrators change them. Every change is in the audit log.

| Page | What it is for |
|---|---|
| **Settings** | The server's settings, changed live without a restart: the shot clock, the lounge's message, connection limits, tournaments (how many at once, the house's cut of entry fees), the weekly cup (on or off, day, time, time zone, rules, arena or knockout, length, seats, fee, house prize), the username change's price, the daily bonus's streak, VIP's item of the month. Each shows its value, its default, where that comes from (built in, the environment, the portal), what it does and its range; reset one to its default. |
| **Promotions** | Sales (1–90 % off items or whole categories) and showcases (items shown first, highlighted) with a start and an end (up to a month): scheduled, running, ended, called off. Players see them at once; purchases and gifts charge the sale's price. |
| **Official tournaments** | The weekly cup's next and the staff's tournaments (knockouts of 4 to 32 seats or arenas): scheduled, open with their prize pool now, finished with champion and prizes. Schedule one with an entry fee, a prize from the house, the champion's share and an item for the champion. |
| **Maintenance** | Plan a stop (time, expected length, a message): players get a countdown banner and lounge notices at 60, 30, 15, 5 and 1 minutes; at the time no new games start, games in progress finish, and the server restarts. Call it off before it starts. |
| **Auctions** | Put a rare item up (start, end, least bid, least raise), follow the bids, call one off (the leader's coins go back). |
| **Analytics** | Coins created and spent per day by source and by sink, coins in wallets over time and the economy's health; best and worst sellers (7 days, 30 days, all time, never sold); players by the country of their profile (accounts, new this week, seen in 7 and 30 days, online now, the platforms of each country's players, on a map of the world); players by platform and by how the game was installed (online now, over 7 and 30 days, ever), and who plays where: every account with the platforms and ways of installing it has signed in with, how many play on more than one platform or installed the game more than one way, and which platforms are played together (search by name, filter by platform and by way of installing, sort, pages of 50); the most active players of the last 7, 30 or 90 days (games against other players, those rated, the share won, the days they signed in, the hours of the clock they were online in — kept for 7 days, so only over 7 —, the last game and the platforms they signed in with; sort by any, each opens the player's page); players online by weekday and hour in a chosen time zone; VIP members (active, renewed, new, lapsed, by how they pay — administrators). |
| **Exports** | CSV of players, games, purchases, the coin ledger or the daily numbers for a date range (administrators). |
| **Calendar** | Everything scheduled in one place — events, tournaments, the weekly cup, promotions, maintenance, auctions and VIP's items of the month — to avoid clashes. |

- **The house's cut** of entry fees leaves the economy (a coin sink); the
  rest are the prizes (70 % to the champion and 20 % to the runner-up with
  the usual 10 % cut, or the champion's share set on an official
  tournament). The game shows the **current prize** of each tournament as
  players join.
- **Auctions**: a bid holds the coins; whoever is outbid gets them back at
  once and a notice in their inbox; a bid in the last two minutes adds two
  minutes; the winner gets the item for good and the coins are gone.
- **Paid username changes**: after the three free ones, a change costs the
  set price (0: no more changes).
- **The daily bonus's streak**: day 1 brings the base, each day in a row the
  step more, up to the set day; a day missed starts again.
- **VIP's item of the month**: every member VIP during the month gets it on
  signing in (or renewing) and keeps it after cancelling.
