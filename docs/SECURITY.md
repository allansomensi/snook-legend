# Security review (v0.1.0)

A review of the server, the protocol and the game before the first public
release: what was found, what changed, and what remains.

## Threat model

Anyone can run a modified game (the protocol is public), open many
connections, script messages, and read the network traffic of their own
machine. Goals: nobody can cheat the rules or the ratings, harass people
without consequence, take over accounts, or take the server down cheaply.

## Findings and fixes

| # | Finding | Severity | Fix |
|---|---|---|---|
| 1 | Session tokens stored in plain text: a leaked database would sign anyone in. | High | Tokens are 256-bit random values stored as SHA-256 hashes; sessions renew after a day of use and expire after 30 days; staff sessions are separate and last 8 hours. |
| 2 | Password guessing limited only per connection (reconnect to reset). | High | Failures are counted per account (8 / 15 min) and per address (20 / 15 min) across connections; unknown usernames still run Argon2 (no timing difference). |
| 3 | Unlimited account creation. | Medium | 5 new accounts per address per hour; reserved names (`admin`, the game's name, `moderator`…). |
| 4 | Outgoing queues unbounded: a client that stops reading made the server buffer every broadcast forever (memory exhaustion). | High | Bounded queues (512 messages); a client that can't keep up is disconnected. |
| 5 | No message rate limit per connection. | Medium | 40 messages/s sustained, bursts of 120; 128 KiB per message (room for a whole game sent to claim the ladder's reward); 12 connections per address. |
| 6 | Shot simulation ran inside the lounge lock: every shot froze the whole server for its duration (×10 on a small shared CPU). | High | Simulation runs on a blocking worker; the lounge only validates and commits. Password hashing is limited to two at a time. |
| 7 | Infinite or NaN stroke values were not rejected before reaching the physics. | Medium | Every float in `shoot`, `aim` and `place_cue_ball` must be finite; shots carry the turn number (`turn`) so stale or repeated shots are refused. |
| 8 | Chat accepted bidirectional overrides and zero-width characters (impersonation, hidden text). | Low | Control and invisible formatting characters are removed, spaces collapsed, length capped. Repeating the same line is refused. |
| 9 | The shot clock stopped while either player was disconnected: a losing player could stall by dropping the connection. | Medium | The clock keeps running; the reconnection grace only decides when the game is lost. |
| 10 | "Signed in elsewhere" was recognised by matching an English error string. | Low | A typed `kicked` message; the game doesn't reconnect after it. |
| 11 | The settings file (with the session token) was world-readable and written in place. | Low | Written to a temporary file and renamed; `0600` on Unix. |
| 12 | Minimum password length 6. | Low | 8–72 characters, not only digits, not one repeated character. |
| 13 | The client trusted the address of the proxy as the player's address. | Medium (on hosts behind a proxy) | `SNOOK_LEGEND_CLIENT_IP_HEADER` with a list of headers; the staff panel warns when every player shares one address. |
| 14 | Lounge actions that are announced to everyone (opening and closing tables, tournaments, the queue) had no limit of their own: one connection could make the server send thousands of messages a second to the whole lounge. | Medium | Their own limit per player (12 at once, then one a second); leaving a tournament one is not in says nothing to anyone. |
| 15 | Requests answered from the database (profiles, friends, blocks, reports, watching) were limited only by the general message limit, also before signing in. | Medium | Their own limit per connection (30 at once, then two a second). |
| 16 | Only text frames counted towards the flood limit (pings and binary frames were free). | Low | Every frame counts. |
| 17 | Signing in from a second place left the first connection's open table and place in the queue behind: a "ghost" table anyone could join, or a game starting for a player who never asked. | Low | The old connection's table, queue place, invitations and spectating end with it (a match in progress still carries over). |
| 18 | A tournament whose host left before it started stayed open for ever, holding one of the 20 tournament slots. | Low | Removed five minutes after the host goes away. |
| 19 | A refunded VIP month was looked up by the payment id only (VIP months are recorded by invoice): VIP and its coins stayed after the refund. A refund interrupted half-way could leave the coins behind. | Medium | Found by payment or invoice; the coins are taken back exactly once, keyed by the payment; partial refunds leave the purchase alone. |
| 20 | The first invoice of a subscription can arrive before the checkout that links the customer to the player: the paid month was dropped. | Medium | The checkout grants the first month as well (once per invoice), and the invoice finds the player through the subscription's metadata. |

## Later reviews

| # | Finding | Severity | Fix |
|---|---|---|---|
| 21 | The saved session was sent to whatever server the game was pointed at: with a third-party address typed under Settings → Game server, the game signed in there with the token of the official server, which whoever runs that server could then use on the official one. | Medium | The settings keep which server gave the session (`token_server`); it is only ever sent to that one, and signing in on another server starts from the form. |
| 22 | Limits "per address" (connections, new accounts, wrong passwords) were kept by the full IPv6 address. One home or phone is given a /64 and picks its addresses freely, so those limits limited nothing for IPv6 clients. | Medium | An IPv6 address is counted as its /64 (an IPv4 one as it is, also when written as IPv6). |
| 23 | A connection replaced by a new sign-in was told so and closed, but a message it had already sent could still be read first, and acted in the name of the account's new session (the lounge knows sessions by name). | Low | The notice to go is checked before anything is read, and every message of a signed-in connection is checked against the session that owns the account: an account is live in one place at a time. |
| 24 | Anyone could become an administrator: `SNOOK_LEGEND_ADMINS` makes whoever signs in with a listed name one, and once a listed administrator changed their username (or deleted the account) the name was free to register. | High | A listed name can't be registered (its account is made before the name is listed), and staff can't change their usernames. |
| 25 | The limits on wrong passwords kept every name tried, whatever it was (up to 128 KiB in the game, 2 MB in the panel), for a quarter of an hour: memory grew with each guess. | High | A name no account can have, or a password longer than any can be, is refused at once without being kept; the panel reads bodies of 16 KiB at most; the limits keep at most 50 000 keys (the oldest make room). |
| 26 | Limits were checked before the attempt and counted after it: attempts made at the same moment (new accounts, passwords) all got under them. | Low | Every attempt is counted as it starts and taken back if it didn't count. |
| 27 | The current password asked to change the password or delete the account could be guessed without limit; password hashing waited in an endless queue. | Medium | Wrong ones count with the wrong passwords of signing in; a hash waits 15 s at most, then the server says it is busy. |
| 28 | Signing in (each time on a new connection) had no limit of its own: a script could make the database work for each sign-in, again and again. | Medium | 120 sign-ins a minute per address (many players can share one) and 12 per account; a saved session over the limit is closed without an answer (the game keeps it and tries later). |
| 29 | A player made moderator or demoted kept the powers of their old role until their next sign-in. | Low | Changing a role signs the player out at once. |
| 30 | Reserved names were English only and matched exactly: `Admin_1`, `moderador` or `suporte` were free. | Low | The staff words in the game's three languages, also with digits or underscores around them. |
| 31 | Every running knockout was sent to the whole lounge four times a second, changed or not. | High | A tournament is sent when what players see of it changes. |
| 32 | A tournament's entry fee was paid under the same ledger reference at every try: once a player had left (or failed to join), the database refused their next payment for good, and the memory store took it twice and gave one back. Coins were taken before the checks that could refuse the player. | Medium | Each payment has a reference of its own, which its refund names; everything that can refuse a player is checked before the coins are taken; the memory store refuses a reference used before, as the database does. |
| 33 | Joining or creating a tournament through the connection skipped the limit on lounge actions: a private tournament's password could be guessed some forty times a second. | Medium | The lounge actions' limit, and five wrong passwords for one private table or tournament lock it for that player for ten minutes. |
| 34 | Tournaments live in the server's memory: a restart lost them with every entry fee paid. | Medium | A stopping server calls its tournaments off, gives every fee back and waits for its queue of payments to be written. |
| 35 | Every shot waited in one queue behind the database's writes (results, saved games, payments): a slow database held every game up. The ten-minute clean-ups stopped the shot clocks while they ran. | Medium | Shots have a queue of their own; the clean-ups run on their own task. |
| 36 | A connection's writer was left running when the connection ended, and a client that stopped reading held it (and its socket) for as long as it liked: the limit of connections per address no longer counted them. | Medium | A message the client doesn't take in 15 s ends the connection; the writer is stopped with it. |
| 37 | A prize, a refund or a match result the database refused for a moment was lost (only written to the log). | Medium | They are tried again a few times (payments stay single by their ledger reference). |
| 38 | Casual games earned experience and cue progress without the limit rated games have: two accounts could farm each other. | Medium | Casual games between the same two players count too: past five in a day, nothing is earned. |
| 39 | A payment of a pack the server doesn't sell (another product of the same Stripe account) was refused, so Stripe sent it again and again until it gave up on the endpoint. A refunded welcome pack kept its items. | Low | Such events are answered and logged; a refunded welcome pack takes its items back. |
| 40 | Any game in the lounge could be watched by its number, private tables' and private tournaments' included, and a spectator could follow a player into a game where someone had blocked them. | Medium | Only the game on the lounge's TV (public games only) can be watched that way; following stays in public games and never into a game where a player blocked the spectator. |
| 41 | A resignation sent while a shot was being played was stored before the shot: the recorded game didn't match the result, and a losing player could resign to deny the shooter a feat. | Low | The shot settles first, then the resignation. |
| 42 | The ladder's reward was granted for any genuine-looking win against the last opponent, from any rack and with either player breaking: a rack could be searched for at home, and one recorded win shared between accounts. | Medium | The server deals the final (its rack, the computer breaking) to the account; only that game, under today's rules, earns the reward. |
| 43 | A drill's tries all began from the same position: a stroke found once could be sent for every try, and for every session. | Low | The server starts each session and moves each try's cue ball a little, differently per session; a submission needs its session, once. |
| 44 | A session alone (a stolen one) could set the account's recovery e-mail, and so where the account is recovered from. | Medium | The password is needed, always (the e-mail of a payment included: someone at an unlocked computer could read it on the screen). |
| 45 | Deleting an account left its VIP subscription billing, with no page left to cancel it from; a dispute of a VIP month (which names the payment only) wasn't matched to its invoice, so VIP and its coins stayed after a chargeback. | Medium | The subscription ends before the account is deleted (or the account stays); the payment's invoice is asked from Stripe when nothing is recorded under the payment. |
| 46 | The addresses in proxy headers were believed from anyone: a client connecting straight to the server could send a different `x-forwarded-for` with every connection and escape every limit per address. | Medium | Headers are believed only from the proxies (`SNOOK_LEGEND_TRUSTED_PROXIES`, by default private networks); anyone else is counted by the address they connect from. |
| 47 | Eight wrong passwords for an account, from anywhere, locked it for 15 minutes: anyone could keep a player out of their account by trying eight now and then. | Medium | Wrong passwords are counted per account and address (8), per address (20) and per account from everywhere (60): a stranger elsewhere doesn't lock the owner out, and guessing from many addresses stays slow. |
| 48 | Moderators saw players' recovery e-mails, payments and Microsoft Store purchases, and the addresses the staff signed in from; they could find whose an e-mail is by searching for it. | Medium | Those are for administrators; a moderator's search by e-mail finds nothing. |
| 49 | A staff member could close reports about themselves, and a moderator reports about an administrator; a moderator could remove an administrator's notes. | Low | A moderator's reports about themselves are for an administrator (from 0.7.1 an administrator answers those about themselves, in the audit log: with one administrator nobody else could); a moderator acts on players only. |
| 50 | The staff could rename or delete an account in the middle of a game, a table, the queue or a tournament (whoever then took the freed name took the seat); a player could delete their account from a tournament. | Low | Refused until they are out. |
| 51 | The house's prize of a themed tournament went to the champion whatever happened: two accounts of one person could meet in a final by walkover. | Low | It needs four players or more, and wins at the table (points in games played, in an arena). |
| 52 | A finished game whose saved state couldn't be deleted (the database busy for a moment) came back when one of its players signed in; a server going away rebuilt games it had just handed over. | Low | The delete is tried again; a server going away rebuilds none. |
| 53 | Coins bought and spent on a present for another account stayed with that account after the purchase was refunded or disputed (the buyer's balance went negative, the item stayed given). | Medium | A refund or dispute takes back presents the buyer sent since that purchase, paid with coins, newest first, crediting their price against what is owed (0.14.4). |
| 54 | The staff's code step allowed ten wrong codes every quarter hour without end: a password that leaked could be followed by guessing codes for days. | Medium | Thirty wrong codes in a day shut the step until the next day; the first refusal is written in the audit log and told to the account's confirmed e-mail (0.14.4). |
| 55 | Anyone on a local network could join a game hosted there: watch, chat and play under any free name; a web page open on a guest's computer could connect to the host's server too. | Medium | A four-digit code on the host's screen is needed to join (wrong codes counted like wrong passwords); sockets from web pages (which say their origin) are refused; one machine shows at most two games in the list (0.14.4). |
| 56 | A player losing a game could drop the connection at their turn, come back and drop again, for as long as they liked: the shot clock waited each time and every return gave fifteen seconds more. | High | The clock waits the reconnection grace (60 s) in all, every absence of the match together, and the extra time to shoot is given twice at most; past that it runs as if they were there, in doubles too (0.14.9). |
| 57 | Deleting an account left its inbox, the names and countries it had, its line in the credits and its messages in the lounge's chat; the coin history of a friend given a month of VIP kept the giver's name. | Medium | They go with the account; a daily pass takes away what accounts deleted earlier left (0.14.9). |
| 58 | The address an account was recovered through heard nothing when it was replaced or removed: whoever knew the password could cut the owner off in silence. | Medium | The old address, if it was confirmed, gets an e-mail (0.14.9). |
| 59 | An account leading an auction could be deleted: the item went to no one, and the player outbid lost it. | Low | Refused until the auction ends (0.14.9). |
| 60 | Passwords such as `password123` or `senha123` were taken. | Low | The first ones anyone would guess are refused where a password is chosen (0.14.9). |
| 61 | A link to choose a new password was used up before the server hashed the password: a busy server wasted it. | Low | The link is looked at first and used once the hash is ready (0.14.9). |
| 62 | A payment dispute won didn't give back the coins, VIP time and items it had taken. | Low | `charge.dispute.closed` with the status `won` gives them back, once (0.14.9). |
| 63 | A request's body could come a byte now and then for ever (only the headers had a time limit). | Low | A body has 30 s to arrive (0.14.9). |

Open, for the operator to decide:

- **Administrators are made by name.** `SNOOK_LEGEND_ADMINS` makes whoever
  signs in with a listed name an administrator. A listed name can't be
  registered and staff can't change their usernames, so the name stays
  with the account that has it: create the account first and list the
  name after (a listed name with no account can't be taken by anyone,
  also after its account is deleted).
- **Updates are checked against a SHA-256 published with the release**: it
  proves the download is whole, not who made it. Whoever can publish a
  release on the repository (the account, or a workflow action that was
  tampered with: actions are pinned by tag, not by commit) can ship a
  game. Signing releases with a key kept off GitHub (minisign) and pinning
  actions by commit would close it.

## Built in from the start

- The server is authoritative: clients send strokes only; the server checks
  the turn, the cue-ball placement and the 8-ball call, simulates and decides.
- Ratings change only on the server.
- Rated games show only the short aiming line in the official game.
- All SQL uses bound parameters; `LIKE` patterns are escaped.
- Passwords: Argon2id (default parameters).
- TLS: `wss://` with rustls and the webpki roots (no system certificate store).
- Every HTTP answer of the server carries HSTS (`max-age=31536000`): browsers
  that reached it by HTTPS never try it by plain HTTP for a year.
- Players can block (no chat, no invitations, friendship removed) and report;
  staff can mute, ban (with duration and reason), disconnect and revoke
  sessions; every staff action is audited.
- Staff panel: bearer tokens (no cookies, so no CSRF), strict CSP
  (`default-src 'self'`, no inline scripts), `X-Frame-Options: DENY`,
  `nosniff`, `no-referrer`, `no-store`, HSTS; every value is rendered with
  `textContent`.
- Container: distroless image, unprivileged user, no shell.
- CI: `cargo audit` checks dependencies against the RustSec advisories.
- Microsoft Store purchases (`crates/server/src/msstore.rs`): the game never
  says what was bought. The server checks the player's Microsoft Store ID key
  (a collections key, not expired, made for this player's anonymous id, an
  HMAC of the account id), asks Microsoft for the purchases, saves each
  consume request (with its tracking id) before sending it, and credits only
  on Microsoft's confirmation of that very request, in the transaction that
  closes it (the ledger reference keeps it single). Lost answers are sent
  again with the same tracking id (Microsoft answers it the same way every
  time), by one server at a time (a lease in the database); a refusal (4xx)
  of the first request consumed nothing and credits nothing, while a
  refusal of a resend proves nothing and the request keeps going out. A
  confirmation that arrives after a request was closed still credits it,
  once; stuck requests keep their key so the staff can send them again. The Entra
  token that calls the API never leaves the server; the game only gets the
  one that lets the Store make a key. Tested against a stand-in for
  Microsoft that loses answers on purpose, and with two servers at once.

## Remaining risks

- **Aim assistance in a modified game.** (Mitigated: the server keeps each
  player's potting by difficulty band; the staff panel lists outliers of
  their tier for review, with replays. Nobody is banned automatically.)
  Original note: The server can't see what a client
  draws, so a modified game could show the full guide in rated games.
  Mitigation: reports, history review in the panel; a future option is
  server-side statistics on shot accuracy.
- **E-mail (addressed in 0.12.3).** A forgotten password is chosen again
  by a link e-mailed (through Resend) to the account's recovery e-mail,
  which must have been confirmed by a link first (addresses set before were
  typed with the password and count as confirmed). Links are 32 random
  bytes kept as hashes, last an hour (a confirmation 7 days), work once and
  only the latest; asking never tells whether an account exists; requests
  are limited per address, per name and per account; a new password ends
  every session and tells the address. An account without a confirmed
  e-mail still needs the staff (who verify the player some other way).
- **Staff accounts (addressed in 0.12.3).** The portal used to open on the
  game password alone. Moderators and administrators now also give a TOTP
  code (RFC 6238, each step once, ten wrong codes per account per quarter
  hour; since 0.14.4, 30 wrong codes in a day shut the code step until the
  next day, in the audit log and told to the account's confirmed e-mail
  once), set up on their first sign-in, with ten single-use recovery codes
  (kept as hashes). The TOTP secret itself is kept in the database as it is
  (it has to be read to check a code): someone who read the database and
  cracked a staff password could make codes. A device kept signed in holds
  a 32-byte token (hashed on the server) in the browser's localStorage,
  where a script running in the portal could read it; the portal runs only
  its own scripts (a nonce-based CSP), and the device ends after 30 days
  unused, from the account's page, or with a new password.
- **One instance (deploys addressed).** Games are saved after every stroke
  and handed to the next server on SIGTERM. Original note: The lounge is in memory: a restart ends games in progress
  (accounts and results are safe). Fine for this size; scaling out would need
  a shared message bus.
- **macroquad soundness advisory (RUSTSEC-2025-0035).** The game's engine
  has known unsound internal APIs; they affect memory safety in edge cases of
  its own code, not network input. The server doesn't use it. Track upstream.
- **Microsoft Store refunds.** Microsoft doesn't tell the server about
  refunds or chargebacks the way Stripe's webhook does, so coins from a
  refunded Store purchase stay until the staff remove them (each purchase
  keeps Microsoft's order ids to match the Partner Center reports). The
  Clawback API could automate it.
- **Unsigned Windows executable.** SmartScreen warns on first run until the
  game is code-signed or distributed through the Microsoft Store.
