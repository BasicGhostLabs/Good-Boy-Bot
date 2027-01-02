# Good Boy changes

## 4.6.0
<!-- name: The New Year's Update -->
<!-- tagline: Server setup in the dashboard, Twitch alerts with no keys, better themes and safer server moves. -->
<!-- members -->
Happy New Year! This update is mostly for server staff, with a few fixes for everyone.

### FIXES
- Discord no longer says "This command is outdated" after Good Boy updates.
- Music bots added to Good Boy no longer show their own leftover commands.
- Music bots now wear Good Boy's profile picture, not just its name.
- A new look for Good Boy's messages: its own icons, a drawn banner for `/balance`, level-ups and giveaways, and a simpler music player.
- Songs start faster and no longer get stuck loading.
- Counting keeps going when Good Boy is offline. When it comes back, it picks up from the last right number you counted. A wrong number from that time doesn't reset the count; whoever sent it gets a DM saying it didn't count.
<!-- /members -->

### SERVER SETUP IN THE DASHBOARD
- More setup that used to need a Discord command now has a place in the dashboard. The commands still work, and both change the same settings.
- New **Social alerts** page for YouTube, Twitch, TikTok, Instagram, X, Kick, Bluesky, Reddit, RSS and free game alerts.
  - Add an alert, change its channel or message, and pick a role to ping with each post.
  - Pause an alert and turn it back on, or press **Test** to post its newest item right away.
  - Each alert shows whether it's working, paused or not answering, and when it last posted.
- New **Roles and counters** page with four lists:
  - **Roles on join**: up to 10 roles for new members and 10 for new bots.
  - **Level rewards**: a role for reaching a level from 1 to 200.
  - **Reaction roles**: paste a message's link, pick an emoji and a role, and Good Boy adds the reaction for you.
  - **Counters**: channels whose names show a live number, like members, people online or boosts.
- The same safety checks as the commands apply. Good Boy won't hand out roles with powerful permissions or roles above its own.

### FOR WHEN GOOD BOY IS OFFLINE
- Staff can add records by hand on the dashboard, for things that happened while Good Boy was off. This works with the bot off.
  - **Add a case by hand** on the Moderation page: a warning, timeout, kick, ban or note, with the member (picked, or a pasted user ID for someone who left), the reason and when it happened.
  - A hand-added case is only written down. Nothing is done to the member and no one is messaged. It is marked as added by hand, and a hand-added warning counts toward the strike ladder.
  - **Add a ticket by hand** on the Tickets page: who opened it, what kind, who it was about, what happened, how it was resolved, when it was opened and closed, and up to 10 pictures or files.
  - A hand-added ticket shows in the list as closed, with a number of its own, and its pictures are in the dashboard and in its saved transcript.
- Counting and word chains carry on from what members posted while Good Boy was off.
  - When it comes back, Good Boy reads up to 500 messages posted since the last move it counted and follows the game by the usual rules.
  - Wrong moves from that time are skipped instead of breaking the game, since nobody was there to say so. Each person who made one gets one DM listing theirs.
  - Moves that counted earn their XP and count toward saves, as if Good Boy had been there.
  - A math round that was going on is left alone.

### NEW LOOK IN DISCORD
- Good Boy's messages use its own icons instead of standard emoji. Messages your server writes itself (`/say`, tags, welcomes, role menus and automations) keep their own emoji.
- Each server can pick one color for Good Boy's messages, next to the language on Server setup. Moderation messages stay red.
- The music player shows a small album cover, five buttons, and everything else in one menu. Up next shows each song's length.
- `/balance`, level-ups and giveaways get drawn banners.
- Giveaways have a **Who entered** button.
- Ticket panels let members pick the kind of ticket from a menu, with a line about each.
- Added `/server language`.

### OTHER NEW STUFF
- Twitch alerts work without your own Twitch keys. Good Boy asks Basic Ghost Labs whether a channel is live, so bot owners no longer need to make a Twitch app.
  - Your own keys still work as a backup if you already set them up.
- The Modules page is grouped by category again (Safety & support, Welcome & members, Levels & stats, Money and more), with a bar to jump between them. Prefer it the old way? Switch to **One list**.
- Themes were redone:
  - 10 new ready-made themes: Good Boy, Bubblegum, Ocean, Forest, Sunset, Arcade, Midnight, Cherry Blossom, Lemonade and Paper.
  - More to make your own: a second color, a backdrop (glow, paws, dots or plain), corners (soft, sharp or round), a font (standard, rounded or typewriter) and a button style (pop or flat).

### CHANGES
- Moving a server to another bot with `/server move` is safer. The old bot only deletes its copy once the new bot says everything is saved, so a move that fails halfway can simply be tried again.
  - Pictures, songs, rank backgrounds and greeting images now come across too.
  - The old bot keeps a copy for 30 days. Changed your mind? Use `/server move` with the code `undo` on the old bot.
  - **Move to another bot** in the app brings the files across and keeps the same 30-day copy.
  - Both bots need 4.6.0.
- Songs are got ready further ahead. With **Download each song before it plays** on (the default):
  - Songs downloaded ahead: 1 -> 3 (the next song and the two after it, one at a time so the next song comes first)
  - A song asked to play that is still downloading starts by streaming after 5 seconds, instead of waiting for the whole download (up to 4 minutes, tried twice)
  - Songs with a sound filter still wait for their download, so the filter is never skipped.
- Windows and Linux bots now get each update at the same time. Both are built and tested first, then released together.
- Starting colors of your own theme: pink on gray -> Bubblegum.
- Settings named "every N minutes" now have plain names, like "Minutes between feed checks" and "Minutes of quiet before leaving".
- Removed copying data from Good Boy version 3: the From version 3 page, the Settings button that copied it again, and the first-run step that offered it.

### FIXES
- Pictures members send in tickets, like screenshots for a report, can be seen on the dashboard. The ticket view used to list only the file names.
  - Pictures show in the ticket's conversation. Press one to see it bigger. Other files have a **Save** button.
  - Saved HTML transcripts have the pictures inside them, so they still show after the ticket closes and Discord's links expire (up to 20 MB of pictures).
  - Transcripts Good Boy sends when a ticket closes have the pictures inside too (up to 7 MB).
  - Files each server keeps for its tickets are now in a folder of their own, so two servers can't mix up ticket numbers. Files kept before this update are still found.
- Every text box, menu and switch is readable in every theme. Light themes used to make some boxes unreadable.
- Discord no longer says "This command is outdated". Good Boy only sends its commands to Discord when they change, instead of on every start.
- Music bots added to Good Boy have their own old commands cleared, in every server, so only Good Boy's commands show.
- Songs no longer get stuck loading. A song asked to play while it was still being got ready next was downloaded a second time from the start, so it could load for minutes. Now it waits for the download already going.
  - A song that still can't play after 90 seconds is skipped, so the queue moves on.
- The player bar on the dashboard's Music page no longer disappears. A click on the volume or song slider that didn't move it used to leave the bar blank until the app restarted.
- The sound filter menu on the Music page shows its whole name.
- Long command descriptions no longer run out of their card on the Commands page. The same fix covers the Moderation log and Economy on smaller windows.
- Commands that are always on are listed under **Always on** on the Commands page, instead of "core".
- Automatic updates reach Windows bots again.
- Music bots now take the main bot's profile picture as well as its name. It's set once for each new picture, and a new picture reaches them the next time the bot starts.

## 4.5.0
<!-- name: The Christmas Update -->
<!-- tagline: Safer servers, smoother music, an easier dashboard and a lot more to play with. -->
<!-- members -->
Merry Christmas! This is Good Boy's biggest update yet. Here's what's new for everyone.

### MUSIC
- Music now plays on Good Boy's own sound engine, with no gaps between songs, a real shuffle and album covers.
- Make your own playlists right in Discord with `/music playlist new`, and add songs with `/music playlist add`.
- Upload your own songs again (MP3, OGG, WAV, FLAC or M4A, up to 25 MB) with `/music play` or the player's **Add** button.
- Lyrics are found for more songs, and BandLab links play again.

### NEW STUFF
- Poker: start a Texas Hold'em table for 2 to 8 people with `/poker` (play money only).
- Married members share a family wallet, and three or more people can now marry each other.
- Fishing has an aquarium for the fish you want to keep, junk you can turn into Trash Bait, and luck that lasts forever.
- Counting sometimes turns into a 2-minute math round worth double XP, and people who keep breaking the count on purpose are timed out.
- Dead chat pings have over 11,000 new questions to get people talking.
- Pictures can be uploaded straight from your phone or computer, and plural systems can switch who's talking from a pop-up.
- Good Boy can now speak Polish, Spanish, Brazilian Portuguese, French and German.

### BALANCING
- Trivia, Memory and Balloon Rescue pay less, so coins keep their value for everyone.
  - Trivia: up to 2.1x -> up to 1.35x
  - Memory: up to 2.5x -> up to 1.4x
  - Balloon Rescue: up to 2.7x -> up to 1.34x
- One of these games can win at most 500 coins, and you can win at most 2,500 a day from them.
<!-- /members -->

### SECURITY
- Hacked accounts are stopped. When an account posts the same message with a link, file, @everyone or scam in 3 channels within 90 seconds, Good Boy removes the posts, locks the account for 24 hours until staff check it, and DMs the member how to secure it.
  - Locking means a timeout plus taking away roles with dangerous permissions (only roles below Good Boy's).
  - Staff get **Safe**, **Kick** and **Ban** buttons on the alert.
  - Choose what happens under Moderation, **When an account looks hacked**: lock (default), only remove the posts, or off.
- Help when the owner's account is stolen. Discord doesn't let any bot lock the server owner, so Good Boy removes their scam posts for a day and tells staff what to do. With anti-nuke on, staff are also warned when the owner's account starts deleting channels or roles fast.
- Added `/security check`, which scores your server's protection out of 100 and lists what to fix, from risky @everyone permissions to staff roles above Good Boy's.
  - Most problems have a button that fixes them on the spot.
- Staff are told when a role gets dangerous permissions such as Administrator, when someone is given such a role, or when a bot is added, with an **Undo it** button.
  - The person who made the change can't approve it themselves.
- The server locks itself during an attack. When anti-nuke goes off, every channel is locked, a backup is saved and staff are told.
  - It opens again by itself after 30 minutes (change this under Moderation, or set it to 0 to wait for staff), or sooner with `/lockdown off`.
- Added a panic button. `/security panic` locks every text and voice channel, moves everyone who isn't staff out of voice, and pauses invites and DMs between members for a day. `/security calm` undoes all of it.
- `/lockdown on` now locks voice and stage channels too, and the **empty_voice** option moves everyone who isn't staff out of them. `/lockdown off` puts every channel back exactly as it was.
- Chat can be put back after a wipe. Good Boy keeps a copy of the newest 200 messages in each channel (change this under Moderation, 0 to 1,000), and a lockdown saves more.
  - If channels are deleted, `/backup restore` makes them again and posts their messages back under each person's name and picture.
  - `/backup messages` refills one channel.
- Added `/server why`, which checks a command or feature step by step and leads with the most likely cause, such as a feature that's off, a missing permission or a deleted channel.

### MUSIC
- Music now plays through AudioHowl, a sound engine we built for Good Boy.
  - Each song is prepared up to 15 seconds ahead, so a slow download, a short drop in your internet or a busy PC can't break up the sound, even after the bot has run for days.
  - A dropped connection to the song's site is picked up again where it left off.
  - In testing it played 24 hours nonstop with no breaks and no growth in memory use.
- No gaps between songs. The next song is ready before the current one ends, and **Skip** starts the next song straight away.
- New Music settings:
  - **Sound style**: flat, bass, vocal, treble, party or night
  - **Blend each song into the next**: fade songs together like a DJ, for as many seconds as you pick
  - **Even out loud and quiet songs**: keeps every song at the same volume (on by default)
- Shuffle is now a real shuffle. It stays on until you turn it off, spreads each artist's songs out instead of bunching them, and mixes in songs added later.
- The player's **Queue** button now shows pages of songs, and you can pick songs to take out.
  - Everyone can take out their own songs. DJs can take out any song or clear the queue.
- Playlists in Discord. Members can make their own playlists without the dashboard.
  - `/music playlist new` makes one, and `/music playlist add` adds a song by name, by link or straight from what's playing.
  - `/music playlist list` plays one, and lets you take songs out, rename it or delete it.
  - Only the person who made a playlist, the DJ role and staff can change it. Each member can make up to 10.
  - `/music playlists` and `/music save` are now `/music playlist list` and `/music playlist save`.
- Uploading your own songs is back. `/music play` and the player's **Add** button take an MP3, OGG, WAV, FLAC or M4A file of up to 25 MB.
  - Uploaded songs can go in playlists too. Good Boy keeps them for good, up to 50 per server.
  - Staff can turn uploads off under Music.
- Extra music bots are renamed after your bot, such as "Good Boy Music", or "Good Boy Music 1" and "Good Boy Music 2" when there are more. Bots with a custom name use that name.

### LANGUAGES
- Good Boy now speaks Polish, Spanish, Brazilian Portuguese, French and German.
  - Pick one under the server's **Language** setting, and Good Boy's replies, buttons, pop-ups and menus switch to it.
  - Numbers are written the local way, with the right word endings for each number.
  - Or pick **Each member's Discord language**, and every member gets Good Boy in the language their Discord is set to.
  - Members whose Discord is in one of these languages also see the command list in it, on any server.

### BUILD YOUR OWN MODULES
- The new **Build your own** page makes modules with no code, as rules that read like a sentence.
  - **When**: a message, someone joining or leaving, a reaction, someone joining or leaving voice, or every few hours
  - **Only if**: they have a role, the message has certain words, their account is new, a random chance, or not too often
  - **Then**: send a message, send them a private message, give or take a role, react, delete the message, time them out, or give or take coins
- Rules can only do what's on these lists, can't hand out roles with powerful permissions, never react to bots, and run at most 20 times a minute.
- Turn rules on and off from the page or with `/automation`.

### SOCIAL ALERTS
- `/feed add` can now follow a TikTok account, posting each new video and each time they go live.
- `/feed add` can now follow an Instagram account, posting each new post and reel.
  - For both, type the name, the @name or a link to the profile.
  - Neither site has an open feed, so Good Boy reads the same public pages a browser sees. If one of them changes its pages or slows Good Boy down, the check is tried again later, and nothing is posted twice.
- `/feed add` can now follow an X (Twitter) account, posting each of its own new posts. Replies to other people and reposts are left out.
  - Posts with a GIF or a video link through vxtwitter.com, so they play right in Discord.
  - X charges for its own way of reading posts, so Good Boy reads them for free through FxTwitter's public service, with no X account or key needed. Because that service is run by other people, it may stop working at times.

### OTHER NEW STUFF
- Poker. `/poker` opens a Texas Hold'em table in the channel for 2 to 8 players.
  - Press **Join** to sit down with the buy-in, then **Deal**. Your two cards stay private under **My cards**, which also tells you your best hand so far.
  - Fold, check, call, raise or go all in, with side pots handled for you.
  - It's play money only, and Good Boy takes no cut of the pot.
  - A player who runs out of time checks if they can and folds if they can't. **Cash out** puts your chips back in your wallet, and a table left quiet for 30 minutes closes and pays everyone back.
- Family wallet. Married members now share a wallet, opened from `/bank`. Put coins in or take them out, and see who moved what.
  - When marriages join, their wallets add together. When someone divorces, they take their fair share with them.
- Three or more people married together are now a harem. `/family info` shows everyone in it, and the family wallet becomes the harem wallet.
- Counting math mode. When a counting channel gets busy, a 2-minute math round can start at random.
  - Counting pauses and Good Boy asks math problems, from quick sums to algebra and science.
  - The first right answer earns double XP, and harder problems are worth more.
  - Wrong answers never break the count.
  - Turn it off or space rounds out in the Counting settings (at least 30 minutes apart by default).
- Counting now times out people who keep breaking the count or word chain on purpose.
  - 3 breaks within 10 minutes gives a 10-minute timeout, with a warning one break before. Each timeout that day doubles the last one (up to a day).
  - While it lasts, their numbers are removed and break nothing.
  - Two people sending the same number at once, and wrong answers in math mode, never count as a break.
  - Discord doesn't let any bot time out an administrator, so admins are only kept out of the game for that time.
  - Change the numbers or turn it off under Counting.
- The dead chat ping now has 11,386 built-in questions across 20 topics, from gaming, furry and food to cars, anime, travel and "would you rather".
  - Each server gets its own order, and no question repeats until every one has been asked.
  - Pick the topics you want in the settings. Your own starters take every other turn.
  - An **Another question** button under each ping gives a fresh one.
- Fishing:
  - Aquarium: move the fish you want to keep from your bag into your aquarium, and the sell buttons leave them alone. It holds 10 fish at first and grows as you level up.
  - Junk: now and then you reel up junk along with your fish, like an old boot or a tin can. Turn it into Trash Bait in the shop. It costs 25% luck, but the fish you catch with it weigh 25% more.
  - Lasting luck: finish a place's whole collection for +0.2% luck forever. Big catch counts and finding more kinds of fish add a little more, from +0.02%. See yours in your collection.
- Anywhere Good Boy asks for a picture, you can now upload one from your phone or computer: plural system members, polls, `/say` messages and custom commands. Pasting a link still works, and uploaded pictures keep showing months later.
- Plural systems can use `/plural switch` (or the button under `/plural list`) to pick who is talking from a pop-up. The pick holds across the whole server until you switch again, and tags still work for a single message.

### THE DASHBOARD
- Each module shows only the few settings it needs, as steps that tick off. Everything else is under **Advanced settings**.
- Press Ctrl+K to find any module or setting and jump straight to it.
- New member list: see everyone in the server with staff first, and change nicknames and roles, time out, kick or ban, with the same rights you have in Discord. Each action is logged as a case.
- Make a role menu on the Panels page or the Role menus page, see exactly how it will look, and post it. Change its roles, emojis or limits later, or pick another channel to move it.
- New Commands page: every command, grouped by module, with new ones marked, plus your server's own custom commands and what they reply.
- Modules that need setup come first, and you can sort them or pin favorites to the top.
- Custom colors now reach the side menu, so light themes stay readable. The old Classic look is gone.

### BALANCING
- Skill game payouts were lowered, since good players doubled their bet almost every game.
  - Trivia: up to 2.1x -> up to 1.35x (the fast-answer bonus needs an answer within 15 seconds)
  - Memory: up to 2.5x -> up to 1.4x
  - Balloon Rescue: up to 2.7x -> up to 1.34x
- New win limits for trivia, Memory and Balloon Rescue: at most 500 coins from one game and 2,500 a day per member.
  - Change both under Games, or set them to 0 for no limit. The bet itself always comes back.
- Balloon Rescue words: 97 in 9 groups -> 329 in 11 groups, including games and sports.

### CHANGES
- AutoMod now punishes moderators like everyone else. Before, anyone with moderator permissions was never checked.
  - Turn on **Moderators skip AutoMod** under Moderation to go back to the old way. Roles given the "Skips AutoMod" permission still skip it.
  - Discord doesn't let any bot time out, kick or ban the server owner, an administrator or someone whose highest role is above Good Boy's. Their message is still removed, and the AutoMod log says why it stopped there.
  - Messages in log channels are never checked, so staff can quote a bad message there.
- Trivia no longer asks a member questions they were asked lately, so answers can't be learned by heart.
- Commands that could only say "pick something" when run on their own now open a pop-up instead: `/ticket watch add`, `/verify reset`, `/profile edit`, `/tts voice`, `/starboard options`, `/xp boost remove` and `/report`. Quick commands like `/lockdown on` still run straight away.
- Poll pop-ups ask "more than one?" from a list and take a picture.
- Feeds that stop working are no longer removed quietly.
  - Before: a feed that failed for about 12 hours was removed without a word.
  - Now: after about 5 hours, staff get one note in the staff alerts log (or the bot news admin channel, or else the feed's own channel). Good Boy keeps trying and says so when it works again.
- Short notes that only you can see, such as "Added to the queue", now go away by themselves after 10 seconds. Anything with buttons, menus, lists or steps stays.
- When a feature is off, or switched off in a channel, Good Boy now says who can change it and where.
- Update posts in Discord now use this layout, with members' and admins' notes kept apart and no emoji.

### FIXES
- Updates install by themselves again. If you're on 4.4.0 or 4.4.1, install this version once by hand. From then on, updates come by themselves.
- Fixed music cutting out more and more the longer the bot ran (see AudioHowl under MUSIC).
- Fixed album covers missing on the bot's player. YouTube songs now use a cover that always exists, and songs found by name get their cover once they're found.
- Fixed BandLab songs not playing. Links are read from BandLab itself again, and a song that waited in the queue or a playlist gets a fresh link when it plays.
- Fixed song uploads doing nothing even when **Members can upload songs to play** was on.
- Fixed lyrics not being found for many YouTube songs. Titles are now cleaned up first (dropping things like "ft. someone" and "(Official Music Video)"), and the artist in the title is tried before the channel that uploaded the video.
- Fixed the dead chat ping asking the same question several times in a row.

## 4.4.2

**Automatic updates work again.** Versions 4.4.0 and 4.4.1 were built without the key that lets Good Boy trust new versions, so they never offered an update. Install 4.4.2 once by hand; from then on, updates come by themselves again.

## 4.4.1

**Update notes are easy to read.** The notes of a waiting update on the Updates page are shown with headings, bold words and lists, and wrap to fit the screen, the same way as What's new.

## 4.4.0
<!-- members -->
The biggest Good Boy update yet 🎉 Natural text-to-speech voices, one music player for every music bot, confessions, events, board games, item trading, a Minecraft chat bridge and new features in almost every module
<!-- /members -->

**Text-to-speech sounds like a person.** Natural voices now read the chat aloud. They download once, the first time they are used, and run on the bot's computer. Members pick their own voice and a nickname to be read as with `/tts voice` and `/tts nickname`. On the dashboard, **Hear it** plays the chosen voice before you save it.

**One music player for all your music bots.** With several music bots, there is one set of buttons. Whoever presses play gets a free music bot sent to their voice channel, and the buttons always control the bot in that person's call. A music request channel turns any message there into a song request, and music picks up where it stopped after a restart. Settings shows how to make another music bot in about two minutes.

**Levels.** `/xp import` brings levels over from MEE6 (its public leaderboard) or from a file. Seasons reset the board on a schedule and keep last season's winners. Prestige lets members start again at level 1 with a badge. Rank cards have four new looks, and leaderboards have page buttons.

**Tickets, moderation and welcome.** Staff keep saved replies for tickets. Moderation has reason presets, quarantine (one button takes every role away and puts them back later) and a careful mass ban. Welcome messages gained more choices.

**Money and games.** Members can give items or sell them to each other for coins from their inventory; nothing moves until the buyer accepts. Daily quests and server goals give coins something to work toward. New games: tic-tac-toe and Connect Four (against a friend or the bot), a daily word puzzle, would you rather, truth or dare and never have I ever. Counting earns saves that forgive a wrong number.

**Giveaways.** Drops (the first person to press wins), giveaways scheduled for later, and a role that earns extra entries.

**Reminders.** Times can be typed in plain words ("tomorrow 8pm", "friday", "in 2 hours"), and a reminder can be snoozed from its message. Right-click any message, then **Apps** and **Save message**, to get a copy in your DMs and a reminder about it later.

**New: confessions and events.** `/confess` posts anonymously, with optional staff approval first. `/events` plans game nights and meetups, with Going, Maybe and No buttons and a reminder before it starts.

**Community.** Suggestions get a review button and a channel for decided ones. Polls can have a picture. `/stats server` shows charts. Temporary voice rooms remember each owner's settings. Free game alerts (Epic, Steam, GOG) can post in a channel. Invite rewards give a role or coins for bringing friends. Custom commands can have buttons and random replies. `/say build` makes a message with a preview before posting.

**Minecraft chat bridge.** Messages in a chosen channel show up in the game, and the game's chat, joins and advancements show up in Discord. Integrations has the settings: the server's RCON address and password, and its log file when the bot runs on the same computer as the server.

**Settings are safer to change.** Every change is kept in a history with an Undo button (`/backup history`), and a server's settings can be saved to a file and loaded into another server (`/backup settings`). Passwords are left out of the file.

**Updates you never have to think about.** Updates are signed by Basic Ghost Labs and only the parts that changed are downloaded, usually a few MB. The new version is set up beside the one you have, so the bot is only off for the few seconds it takes to switch. If a new version doesn't start properly, the one before it opens by itself and you're told once. The Updates page has a **Go back** button for the version before. Linux servers now update too: at night, and they watch the bots for a few minutes afterward and go back if one stops.

**Music, more.** Picking a saved playlist shows its songs: choose one or several, or play or shuffle them all. Albums and playlists from Spotify, Deezer, Apple Music and other services keep their album covers, on the dashboard and big on the player in Discord. A song that won't download is tried again and then streamed instead, and "Couldn't play" notices remove themselves after half a minute.

**AFK in voice.** Using `/afk` in a voice channel moves you to the AFK channel (the server's own, or a short-lived one the bot makes) and brings you back as soon as you send a message. Servers can choose deafening instead. The bot now asks for Move Members and Deafen Members when it's invited.

**Welcome.** `{server}` shows the real server name in the dashboard preview, and names with symbols like `*` or `_` no longer change how the message looks. Pick several pictures and each new member gets one at random, like the random messages.

**A cleaner look.** The bot's messages are split into parts with thin lines between them, and small print sits at the bottom like a footer.

**Smaller things.** When a feature is off, admins get a **Turn on** button right in the answer. When Discord refuses something, **Check what's wrong** runs the check-up. If the bot can't DM someone, it tells them once how to open their DMs. Critters is retired; its data is kept.

**Why the version jumped from 4.1 to 4.4.** Versions 4.2.0 and 4.3.0 were finished but never released on their own. They were held back so everything could come out together, so 4.4.0 also includes automatic update installs (4.2.0) and running more than one bot from one app (4.3.0). Their full notes are listed under 4.2.0 and 4.3.0 below.

## 4.3.0
<!-- members -->
one Good Boy app can now run several bots, each with its own name and picture, and a server can move between them with one button
<!-- /members -->

**Run more than one bot from one app.** Settings has a new **Your bots** list. Press **Add a bot**, paste the new bot's token, and it runs alongside the first one with its own name, picture, servers, data, licence and phone link. Use it to give each server or community a bot of its own. A **Bot** menu at the top of the sidebar switches which bot the app shows. With only one bot, nothing changes and the menu stays hidden. Each bot needs its own application on Discord's developer page.

**Move a server to another bot with one button.** On the Modules page, **Move to another bot** sends everything the bot keeps for that server (settings, levels, coins, warnings, tickets and the rest) to another bot in the same app. Nothing goes over the internet and no code is needed. If the other bot isn't in the server yet, **Add it to** opens Discord's invite with the server already picked. Ticket panels are posted again from the new bot, and the old bot deletes its copy and leaves the server. The button only shows when the app runs more than one bot. Moving to a bot on another computer still works with `/server move` and a code.

## 4.2.0
<!-- members -->
good boy keeps itself up to date now, new versions install on their own within half an hour of coming out
<!-- /members -->

**Updates install by themselves.** Good Boy now looks for a new version every 30 minutes instead of every six hours, and installs it straight away. Before, it only showed that an update was ready and waited for someone to press **Update now**. The bot goes offline for a few seconds while the new version starts, and your settings, data and token stay as they are. To go back to installing updates yourself, turn off **Install updates by themselves** on the Updates page.

## 4.1.11
<!-- members -->
the dashboard works on phones without any setup now 📱 open it from the Good Boy hub with Manage and you're in, no Tailscale needed
<!-- /members -->

**The phone dashboard needs no setup.** Under Settings, Phone and web, the new choice **Through Basic Ghost Labs** gives your bot its own link that works on any phone. No Tailscale, no port forwarding, no Discord redirect and no client secret: this computer calls out to Basic Ghost Labs, which passes the dashboard along and keeps nothing. Signing in goes through the Good Boy hub, so people press **Manage** on their server and are in. It is the default for anyone who has not set up their own link; your own link (such as Tailscale Funnel) keeps working under **My own link**.

**The dashboard rests when nobody is looking.** A phone in a pocket or a tab in the background stops asking the bot for updates, and catches up the moment it is opened again.

## 4.1.10
<!-- members -->
servers can now move from a shared Good Boy to a bot of their own with one code, and the newest Good Boy picture and banner are one button away
<!-- /members -->

**Move a server to its own bot.** An admin runs `/server move` on the shared Good Boy and gets a one-time code. They add their own Good Boy (hosting, or the app on their PC) and run `/server move` there with the code. Everything comes across: settings, features, levels, coins, warnings, tickets, backups and the rest, for that server only. The data is locked with the code before it leaves, so the website that passes it along can't read it, and the code works once, for an hour. Ticket panels are posted again from the new bot, and the admin is told which other buttons to post again. Once the new bot has the data, the old one deletes its copy and leaves the server.

**A shorter dashboard menu.** The Arcade and Fishing pages only repeated a few Games settings, so they are gone from the menu; Music now sits under People.

**Newest Good Boy art on any bot.** Settings, How your bot looks, now has **Use the newest Good Boy picture and banner**. It puts the current Good Boy profile picture, banner and app icon on the bot, and works on licensed bots with their own look too (their name and description stay). Bots without a licence still get new art by themselves after an update.

## 4.1.9

**Press any number to see more.** On Home, every number, weekly fact and chart opens a details panel with a bigger chart, more facts, links to the pages that hold the rest, and the settings that change it, right there.

**Every feature has its own icon.** The module tiles and module pages use drawn badges in each group's color instead of emoji.

**One Members page.** Members, Inactive and Leavers were three menus that showed much of the same thing. They are now one Members page with three tabs: Overview, Quiet members and Who left. Quiet members also shows how long people have been quiet, their share of the server, how many the bot can remove, and how many were removed so far.

**A new Panels page.** Every panel is in one picker, with plain words for what each one does. Panels that are off say what to turn on. The arcade panel can now be posted from the dashboard too.

**Set up your own kinds of ticket.** Under the ticket panel, each server picks what members can open a ticket about: turn built-in kinds off, add up to 10 of your own with a name, emoji, button color and up to 4 questions, put them in order, choose a menu or buttons, and edit the report reasons. Panels already posted update by themselves.

**109 server layouts.** Server setup now offers 35 kinds of server (Minecraft, shooter squads, MMO guilds, streamers, artists, study groups, small businesses and more), each in three sizes, next to the four classic layouts. Search or filter by group, pick a size, and see exactly what it adds before building.

## 4.1.8

**Sign in to the phone and web dashboard once.** Opening the dashboard now takes you straight to Discord's sign-in page, and after you approve you land back where you were. You no longer press Sign in twice. A sign-in that takes longer than 15 minutes, or that was started before Good Boy restarted, starts again by itself instead of showing an error.

**Fixed "Discord refused the sign-in (invalid_client)".** Good Boy now asks Discord for the bot's real application ID instead of guessing it from the bot's user ID, which differs on older bots. The client secret is checked with Discord when you save it, and a wrong one is refused with a clear message. Settings, Phone and web, has a new sign-in check that lists anything that would stop the sign-in, including the exact redirect address to add in the Discord Developer Portal.

**The Good Boy look.** The app and the dashboard have a new default look that matches the website: deep indigo, yellow buttons and blue highlights, with a short paw-print entrance when the app opens and between pages. It covers every menu, dropdown, box, toggle, popup and the right-click menu. Pixel and Classic are still in Settings, Appearance, and Animations can be set to Less.

**A question mark next to every setting.** Every setting in the app and on the dashboard has a ? that explains what it does.

**Friendlier boxes to type in.** Text boxes show how many characters are left, long ones grow as you type, Enter saves and Escape puts the old text back. Message boxes have buttons for placeholders such as {user} and {server}. Number boxes say what is wrong before saving instead of saving a bad value.

**Professional update posts.** Bot news posts in Discord no longer use emojis, for staff and for members. A version with nothing new for members is only posted to the staff channel.
## 4.1.7
<!-- members -->
music sounds a lot better now 🐾 no more choppy or laggy songs when the app is minimized or you're gaming, and YouTube songs play in full quality again
<!-- /members -->

**Music no longer breaks up.** Windows slows a program down when its window is minimized, sitting in the tray or behind a game, and that made songs choppy and laggy. Good Boy now asks Windows to keep its timing exact while it plays music.

**Full-quality YouTube sound.** YouTube now needs a small JavaScript program before it hands out its best audio, so songs were coming from its low-quality copies. Good Boy uses Deno, Node or Bun if your computer has one, and otherwise downloads Deno once (about 45 MB) into its tools folder. It also asks for the same kind of audio Discord uses, so nothing has to be converted on the way.

**yt-dlp keeps itself up to date.** The copy of yt-dlp Good Boy downloads now updates itself once a day, so YouTube changes stop breaking songs.

## 4.1.6

**The app works again.** After 4.1.5, Home, Members, Moderation, Tickets, Economy and other pages with charts showed "color is not defined" instead of the page. Fixed. Supporters' own colors and the right-click **Change my colors** entry work again too.

**Deleted servers leave the server list.** A server the bot is removed from, or one that is deleted, now leaves the list in the app and dashboard straight away. One that went while the bot was off leaves the next time it starts. Its settings and data are kept, so adding the bot back picks up where it was.

## 4.1.5
<!-- members -->
commands are way easier to find now 🐾 type `/mod ban`, `/money pay` or `/games slots` straight from the command bar (or just type "ban" and Discord finds it). no more menus inside menus. `/rank`, `/help` and `/leaderboard` answer right away instead of opening a form, and `/help` only shows what is turned on in your server. tickets now start from one **Make a ticket** button with a menu, and if you get banned you can appeal right from the DM. AutoMod can now block just invites to other servers (self-promo) while normal links stay fine
<!-- /members -->

**Commands are one pick away.** Groups are now real Discord commands with their parts listed under them: `/mod ban`, `/money pay`, `/games slots`, `/me birthday`, `/staff ticket close`, `/server features`. Typing any word in Discord's command bar (such as "ban" or "birthday") finds the part inside its group. Before, a group opened a dropdown, then the command opened a form, so most things took three steps. Old dropdowns already posted in channels still work.

**Commands with only optional boxes run straight away.** `/rank` shows your own level, `/leaderboard` the top members and `/help` the help, with the optional boxes right in the command bar (pick a member in `/rank` to see theirs). Commands that need details, like `/mod ban`, still open their short form.

**Groups that make sense.** Everyday commands stand on their own (`/rank`, `/leaderboard`, `/daily`, `/balance`, `/music`, `/remind`, `/poll`, `/suggest`, `/help`, `/whatsnew`). The rest sit in `/money` (wallet and bank), `/games`, `/me` (profile, birthday, time zone, pings, Eclipse ID), `/social`, `/community`, `/voice`, and for staff `/mod` (dealing with members), `/staff` (giveaways, tickets, announcements, custom commands, backups), `/roles` and `/server` (setup and settings). Every setting can still be changed in Discord as well as on the dashboard.

**Fewer repeats.** `/server features` lists every feature and turns one on or off (it replaces `/modules` and `/module`). The coin, streak and fishing boards are in `/leaderboard`. `/community stats server` replaces `/serverstats`. Reporting is right-click a message, Apps, Report message. A warning, timeout or kick sent by DM now has an **Appeal** button, so members no longer need `/appeal`.

**Appeal a ban too.** The **Appeal** button now comes with a ban DM as well. If staff take the member back, Good Boy unbans them and tells them they can join again with an invite.

**One "Make a ticket" button.** The ticket panel now has a single **Make a ticket** button. Pressing it shows a private menu of the kinds of ticket, and picking one opens its short form. Reports still let you search the member list, or type a name or user ID for someone who left the server, and now ask for a reason from a dropdown. Servers that liked a button for each kind can switch back.

**Each server picks its own tickets.** `/staff ticket buttons` lets staff turn kinds of ticket off, rename them, change their emoji and color, put them in any order, write their own questions, add their own, set their own report reasons, and choose which buttons show inside tickets (Claim, Priority, Transcript). Panels already posted update by themselves. `/staff ticket type add` stays for application tickets.

**Block self-promo without blocking links.** A new AutoMod rule, **Server invites only**, removes invites to other Discord servers and leaves ordinary links alone. Like every rule it can delete, delete and warn, or delete and time out, and staff or channels can be exempt (`/mod automod rule` or the dashboard's AutoMod page). Your server's own invites and vanity link always get through, on the full link filter too, and you can list partner servers' invites that are always allowed.

**A friendlier `/help`.** It shows only what is turned on in your server, staff tools only to staff, and a menu that opens any section with what each command does.

**Image quotes are always in color.** The black and white quote is gone: right-click a message, Apps, **Quote Image** makes the color one, and so does `/quote`.

**Color, not colour.** Good Boy now uses American spelling everywhere you read it. The boxes that let you pick a color from a list are called **Pick color**.

**The dashboard names commands the way you type them.** A module's Commands tab and the Commands guide say `/mod ban` instead of `/ban`.

**A clearer message on the phone dashboard.** When the computer running Good Boy does not answer (asleep, or its Tailscale or tunnel link stopped), the phone and web dashboard now says that, instead of telling you to check your own connection.

## 4.1.4
<!-- members -->
Dashboard sign-in works again, and the migration scan can fix what it finds by itself.
<!-- /members -->

**Dashboard sign-in.** Sign-in uses `/auth/callback` everywhere. The old `/callback` address still works.

**Migration scan.** Fixes the scan can make are made for you. Finding other bots now checks the server's members and says when it couldn't see all of them. Medal is no longer listed as a bot to replace.

**Role order.** Checks for which role sits above another use Discord.js's own comparison, so they're no longer wrong in some servers.

**Sign-in errors.** When sign-in fails, the message now says why (with nothing secret in it).

## 4.1.3
<!-- members -->
The button that posts the verification panel is now on its own Panels tab in the dashboard.
<!-- /members -->

**Panels tab.** Modules that post a panel, like verification, have their button on a new Panels tab instead of inside Setup.

**Welcome and goodbye come back on their own.** If Discord only allows a limited connection, Good Boy tries the full one again every minute, so join and leave messages start working as soon as Server Members Intent is turned on, without a restart. When Discord refuses an action, the log now names the server.

The product is **Good Boy**; each heading below is a version of it. "Version 3" means the older 3.x app.

## 4.1.2
<!-- members -->
Discord command registration is fixed. Good Boy now checks every slash-command and sub-command description before sending it to Discord, fills in missing descriptions, and keeps descriptions within Discord's 100-character limit.
<!-- /members -->

**Fix: slash commands register successfully.** Discord rejects a command list if even one command or sub-command has an empty or overlong description. Good Boy now supplies a safe fallback when a description is missing, trims whitespace and limits descriptions to 100 characters. A regression test checks every registered command, sub-command and nested group.

## 4.1.1
<!-- members -->
a few fixes 🛠️ /rank shows your level card again, /whatsnew and /about work again, and the old copies of commands that did nothing are gone from the command list. on your phone the dashboard uses the whole screen again
<!-- /members -->

**A new Discord banner, and Good Boy's pictures stay current by themselves.** Bots that wear the Good Boy look get the new banner with the Good Boy logo. From now on, when an update brings a new Good Boy picture, banner or app icon, a bot still wearing the Good Boy look puts the new one on by itself, a little after Good Boy opens. Bots with their own name and pictures (a licence with your own branding) are never touched.

**Bot news posts updates again.** Bot news only looks for a new version when the bot starts. If it was set up while the bot was running (turned on, or its channel picked), the next start had no version on record, so it noted the new version quietly and posted nothing. That is why 4.1.0 did not show up in admin channels. Now, when a bot news channel is set and no version is on record, the version that is starting is posted. Picking a bot news channel on the dashboard is also enough to get news, unless the module was switched off on purpose.

**Send each kind of log to its own channel.** `/logs send` picks a channel for one kind of log: warnings, timeouts, kicks, bans, AutoMod, deleted messages, edited messages, purges, staff alerts, lockdowns, raid and anti-nuke alerts, economy resets, joins and leaves, role changes, nickname changes and voice. A log with no channel of its own goes to the mod log (or the server log for joins, roles, nicknames and voice), as before. `/logs setup` shows where each one goes, and the dashboard has them under Moderation → **Where each log goes**.

**Less noise in the message log.** Messages Good Boy removes itself are no longer logged as deleted: sticky messages being moved down, wrong numbers in counting, short notices and purges (a purge has its own log card). Messages other bots delete are left out too. When someone deletes one of Good Boy's own messages, such as an announcement or something sent with `/say`, it is still logged, now with what it said.

**An exact copy of every warning.** The log card for a warning, timeout, kick or ban now shows word for word what the member was sent by DM, or says it was not sent when DMs to members are off. The copy is also kept with the case, so the app's Cases page shows it, finds it in a search and includes it in the spreadsheet export.

**The phone and web dashboard use the whole screen again.** On a phone, opening a section of the menu made it stand up as a column inside the bottom bar, which pushed every page into the top half of the screen. The menu now stays one row along the bottom and pages use the full height. The computer layout is unchanged.

**`/migrate` is back: move from other bots without setting everything up again.** `/migrate scan` (admins) reads what Carl-bot, MEE6, Dyno, YAGPDB, Statbot, TTS Bot, Lawliet, Arcane, Tatsu or ProBot left in the server (up to 1,000 messages per channel) and lists what it can bring over: reaction-role messages (Good Boy answers the same reactions), button and dropdown role menus (replaced by a Good Boy menu in the same place), log channels, the starboard, welcome and goodbye messages, roles given on join, counter channels, custom commands members used, the ban list (copied into the moderation history) and MEE6 levels from its public leaderboard (nobody goes down). It also shows which commands members used and what to use in Good Boy instead. Nothing changes until you pick what to bring over or press **Bring everything over**. `/migrate tags` takes custom commands pasted in: a name on the first line, the reply under it, and `---` between them.

**The server tools from version 3 are back in `/server`.** `/server` → **modules** lists every feature and whether it is on, **module** turns one on or off, **config** shows a feature's settings and changes one (on/off, a number, a channel, a role or text), **channel** makes a feature quiet in one channel, and **health** shows the version, uptime, licence and which Discord intents are missing.

**`/whatsnew` and `/about` work again, and leftover commands from version 3 are cleared.** Version 3 added its commands to each server, and they stayed in Discord's list after the move, so some of them (like `/whatsnew`) did nothing. Good Boy now clears those old copies when it starts. `/whatsnew` shows this version's notes with a menu for older ones, and `/about` shows the version and how many features are on.

**What's new shows every version's notes again.** The 4.1.0, 4.0.1 and 4.0.0 cards opened empty, because the page only showed lines that start with a dash. Each version now has one card with all its notes, and the topic notes that came with 4.0.0 sit inside the 4.0.0 card.

**`/rank` works again.** It stopped with "something went wrong" because it read the server's settings while still holding the database, which the bot refuses. It now lets go first.

**Just Good Boy.** The app, its guide and its notes no longer talk about "Good Boy 3" and "Good Boy 4" as if they were different products. It is one bot with one version number, and older releases are simply version 3, version 2 and so on.

## 4.1.0
**Copying your version 3 data again now really uses the new copy.** "Copy my version 3 data again" (From version 3, and Settings > Your data) kept the old database open: on Windows the copy failed with a "being used by another process" message, and elsewhere the bot went on reading the copy that had just been set aside, so old levels and coins stayed. The open database is now let go first, and the next screen and the bot read the fresh copy. What was there before is still kept in a dated folder, never deleted.

**One name.** The app, its messages and its guide now just say Good Boy; the version number is shown on its own. Program and folder names (Good-Boy-4-Setup.exe, the data folder) are unchanged so installed copies, updates and the move from version 3 keep working.

**A right-click menu of its own.** Right-clicking anywhere in the app or the phone and web dashboard now opens Good Boy's own menu instead of the plain Windows one. It is drawn in the look you are using (pixel, classic dark, classic light, or your own colors) and changes the moment you switch. In a text box it has Undo, Redo, Cut, Copy, Paste, Delete and Select all; on selected words, Copy; on a link, Open and Copy link. Everywhere else it jumps to Home, Modules, Settings or Help, refreshes the page (F5 does the same), starts, restarts or stops the bot, and switches between the pixel and classic looks and light and dark colors. Right-click a page in the left menu to open it. The menu works with the keyboard too: the menu key or Shift+F10 opens it, the arrows move, Enter picks and Escape closes.

**Much more to read on Home, Members, Tickets and Economy.** **Home** adds a "This week" panel: messages next to the week before, the average and best day, how many members joined or left on balance, the most people in voice and when, the busiest hour and day of the week, moderation today and this week, the oldest waiting ticket and how long the bot has been online. Under it, a bar chart of messages each day for two weeks and one of when people talk, hour by hour. **Members** shows how many have XP, the average and middle level, all the XP ever earned, a chart of members each day, how members spread across levels, the top 10 on levels and coins (was 5), and who left in the last 30 days (by themselves, kicked, banned, stood out, came back). **Tickets** opens with open and unclaimed tickets, opened and closed this week, the typical first reply and time to close, how many open ones have no reply, a 30-day chart, what tickets are about, how urgent they are, how they ended, a staff table (claimed, closed, still open, their typical first reply), who opens the most and what time tickets come in. **Economy** adds all the money members hold (wallets and banks), what the typical member has, how much the richest 10 hold, everything ever earned, the richest 10, how much members have in bands, and the treasury's net in and out for 7 and 30 days.

**A much fuller moderation log.** The Moderation page now opens with the numbers: cases today and this week, the last 30 days, warnings, timeouts, kicks and bans (each with an all-time count), what AutoMod did, and how many members have a case. A chart shows every day of the last month, colored by kind (hover a day for what happened). **Who moderates** lists each moderator (and AutoMod) with how many cases, what kinds and when they last acted, and **Members with the most cases** shows repeat members with their standing warnings. The log is laid out like version 3's history table again: when, case number, what (in color), member, reason with the timeout length, and who did it. Search it by member, reason, moderator or case number, and filter it by kind, moderator and the last day, week, month or all time. Click a case for everything about it: the full reason and notes, the exact time, the member's whole record and their first case, with buttons to show all their cases, warn, time out, kick, ban or copy their ID (the same is on the right-click menu). **Save as spreadsheet** saves what is shown as a CSV file. The cases on the Members page now also say who acted and how long a timeout was.

**Your own colors, for supporters.** A new **Your own colors** card in Settings lets anyone with a paid licence (Supporter, or a licence with your own branding) give the dashboard their own accent, background, card and text colors, or start from six ready-made sets (Bubblegum, Ocean, Forest, Sunset, Grape and Paper). The rest of the look is worked out from those four colors, they go over whichever look you picked, and they show on the phone and web dashboard too. Without a paid licence the card shows what it does and a **Become a supporter** button, and the bot itself refuses the change, so it cannot be switched on another way. If a licence ends, the regular colors come back and your choices are kept for when it is renewed.

**The regular look now matches Licence Studio.** Settings > Appearance > Classic look wears the Basic Ghost Labs look: charcoal surfaces, hot pink and cyan from the logo, Figtree text, Bowlby One titles with the navy shadow, pink buttons with a hard shadow, and a pink bar beside the page you are on. The pixel look and the light theme are unchanged.

**Server setup: Good Boy can build a new server, and tidy one that exists.** `/setup start` (admins) offers four layouts: Community, Gaming, Support and product, and Small group of friends. Pick one and you see exactly which roles, categories and channels it would add, then press Build. Only what is missing is made, nothing you already have is changed or deleted. It then connects the bot to what it made: the welcome, introductions, moderation log, server log, ticket log and suggestions channels, the ticket category and staff role. It turns on the modules the layout needs, posts the server rules, and posts the ticket buttons. Staff areas are hidden from everyone, and info channels are read only. `/setup scan` (or **Check my server** on the new Server setup page of the app and dashboard) looks at a server that is already set up and reports: powers @everyone should not have, too many Administrator roles, empty categories, channels with no messages for three months, channels and roles with the same name, channels the bot is not using yet (a channel called #welcome or #mod-logs is found and can be connected in one press), a missing moderation log, and basic features that are off. Each finding that can be fixed has its own Fix button, and nothing changes until it is pressed.

**Eclipse ID picks up what you play, moves with a code, and finds players.** Good Boy now reads the game a member is playing from their Discord status and shows it on their card as *picked up automatically*, with the kind of device (PC or phone). It is off by switch at two levels: the server owner's **Pick up what members play** on the Eclipse ID page, and each member's own `/id auto` (on, off, or forget: off also erases what was picked up). Members can also hide it with `/id privacy`. `/id export` gives a code (with a check so a bad copy is refused) that carries the whole card to another Good Boy, and `/id import` brings one in, keeping a code of the old card so nothing is lost. `/id find game:Minecraft` lists members of this server who play it, only counting people who use Eclipse ID here, share their card, and let games be seen. The module page in the app and dashboard now has its own Eclipse ID card with the switches, numbers and a list of what members can do. Picking up games needs the Presence Intent turned on for the bot on Discord's developer page.

**Casino: losses feed the jackpot, and you can go all in.** Every lost bet in the games (blackjack, coin flip and the arcade games, and slots when a spin loses more than the usual cut) now puts a share into the slots jackpot. The share is a setting, **Share of every lost bet that goes into the jackpot**, and starts at 100%. **All in** bets everything you have, even above the biggest bet: type `all in` (or `all`) as the bet, or press the new **All in** button under slots, coin flip and blackjack. Servers can turn it off with **Let players go all in**.

**Coins can be added to the treasury.** The dashboard's Economy page has a new **Add coins to the treasury** card (with a note that is kept in the record), and admins can use the **Add coins** button on `/money` → treasury in Discord, not only the server owner. Members can still give coins from their own wallet.

**Modules are sorted into 10 categories.** The Modules page groups all 35 modules under Safety & support, Welcome & members, Levels & stats, Money, Games & fun, Social & profiles, Roles & messages, Music & voice, Connections and Tools & backup. A row of category buttons above the list shows just one category, and it works together with the search and the On/Off/Needs setup filters.

**A real command guide, and a much more detailed /help.** `/help command:` takes a command, a group or a module (for example `/help command:images`, `/help command:mod` or `/help command:music`) and explains it: how to reach it, who can use it, what each part does and what every box takes, with a few written lines for the commands that need more than a summary. If you type a word that is not exact it shows the closest matches. The same guide is in the app and the dashboard: **Help → Commands** lists all 100 commands by module, searchable, written from the bot's own command list so it can never fall behind.

**The menu on the left folds into sections.** People, Safety, Money, Fun, Tools and Bot open and close, remember what you chose, and the section you are in stays open.

**Welcome and goodbye designer.** The Welcome module page now has a designer with a live preview of exactly what a new member will see. Pick **Words** (as before, with your picture if you added one) or **Picture card**: one picture with the member's profile picture, their name, a big line and a smaller line, in a color theme or on your own background picture. Change the words (`{user}`, `{username}`, `{server}`, `{count}`), the ring and bar color, or the theme, and the preview redraws. Nothing changes for members until you press Save. Goodbye has its own look. The upload button is at the top of the designer.

**Images gallery.** Every picture you upload for the bot is now kept in a gallery for the server, so it is saved and can be used again. The new **Images** page in the app and the dashboard shows them as thumbnails: add many at once, rename, delete, and **Use for…** the welcome message, the goodbye message or the **rank card background for everyone** who has not picked their own. The tags on each picture show where it is in use. In Discord, staff get `/images list`, `/images add` (a form that takes up to 10 pictures), `/images use`, `/images stop` and `/images remove`, so everything can be uploaded from either side. A server keeps up to 60 pictures. Using a picture copies it, so deleting it from the gallery never breaks a welcome picture already in use.

**Level-ups can be quiet, or show the member's rank card.** Levels has a new setting, **Level-up style**: `ping` (the message that pings the member, as before and still the default), `quiet` (the same message with no ping, so it says someone levelled up without a notification) or `card` (the member's own rank card, drawn as a picture with their theme, colors and background and moving if their profile picture moves, posted in the channel with a View rank button and no ping). If the picture cannot be drawn the text version is posted instead. With server rank pictures switched off, `card` falls back to the text version. Turning level-up announcements off still works as before.

**Music: a second queue for a second call.** Every player now has a **Start mine** button. Press it while you are in a voice channel with no music bot and Good Boy finds a free music bot, joins your call and opens the Add popup, so you get your own queue without touching anyone else's. Controls (Pause, Skip, Back, Stop) now belong to the people in that player's call: someone listening in a different call is told the player is not theirs and to press Start mine, instead of being able to stop another call's music. (A music bot can only be in one voice channel at a time, so two calls at once needs a second music bot: the bot's owner adds one under Music bots. With none free, Start mine says so.)

**Eclipse ID is now one card per person.** Your card (about me, favourite games, platforms, availability, region and linked game names) is no longer kept separately in each server: edit it once and it goes with you to every server this bot is in. A new card is shown in every server until you choose otherwise, and `/id share` lets you show or hide it in this server or in every server (you always see your own). Cards made in the old per-server version are combined into one (the newest wins) and keep showing only in the servers they were made in; nothing from the old version is deleted. Your Eclipse ID is now made from your Discord user ID, so it is the same on every server (it looks like EID-7K3Q9-ZMD4X). `/id delete` now erases your card everywhere.

**Fix: the menu was cut off on tall and wide screens.** In the pixel look the menu on the left is taller than many windows, and it did not scroll, so Settings, Help, the mascot and the status line ran off the bottom of the screen (every page, worst on an ultrawide monitor). The menu now scrolls when the window is shorter than it, and gets tighter as the window gets shorter, so on a tall screen it fits whole. On very wide screens the page also uses more of the width instead of sitting in a narrow strip in the middle.

## 4.0.1
**The version is shown on the bot's profile again.** The bot's description on Discord ends with "Good Boy v4.0.1 · Basic Ghost Labs" (as in version 3), and the number is refreshed after each update. Bots with a licence keep their own words; only the credit line at the end is brought up to date (a minute after Good Boy starts, and again after each update).

**Good Boy has an installer.** Download Good-Boy-4-Setup.exe from the releases page and run it. It installs for you only (no administrator password), adds a Start menu entry and an optional desktop shortcut, shows up in Windows' installed apps, and uninstalls cleanly, keeping your data unless you choose to delete it. Running it over an older copy updates that copy in place, even while Good Boy is open. It installs in a folder the program can write to, so self-updates keep working, and Windows' installed-apps list stays on the right version. The same installer script will package the recording software and the Minecraft launcher later, side by side with Good Boy. The plain Good-Boy-4.exe and the no-window program for web hosts are still published.

**Good Boy now updates itself.** It checks for a newer version a little after it opens and every six hours. Home shows a card when one is ready, and the new Updates page has an Update now button. The file is downloaded, checked against its sha256 checksum and size (a mismatch is refused and nothing changes), the bot is stopped, the program is swapped for the new one and reopened. If the new one cannot start, the old one is put back. Settings, data and the token are never touched. Only releases of this project are accepted, test builds are skipped, and a bot on a web host with the window-less program gets the window-less update. **Anyone on 4.0.0 has to install 4.0.1 by hand once** (download Good-Boy-4.exe from the releases page); from then on updates come by themselves.

**Fix: moving from version 3 now always brings the version 3 data.** If an earlier test build had left its own data on the computer (old levels and coins), the move used to keep that instead of copying the version 3 data. Now the version 3 data wins, and what was there is kept in a dated `before-the-move` folder inside the data folder, never deleted. If you were affected, open Settings, Your data, and press "Copy the version 3 data again".

## 4.0.0
**Good Boy, rebuilt.** Version 4 is the same bot, written again from scratch for speed and for running on your own computer or a host: one program, one window that is also the dashboard, a phone web app, and the same data. Your settings, levels, coins, tickets, licence and bot token came with you from version 3 (it was a one-time move, because the whole bot was rebuilt). Everything version 3 did is here, plus what is listed below.

<!-- members -->
Good Boy got rebuilt from the ground up, so it should be quicker and steadier. Everything you had (levels, coins, tickets) is still here, and there are some new things to try: a /help command, better image quotes with different looks, and a party finder that pings roles and joins your voice call 🎉
<!-- /members -->


## Guide and setup wording
- The "What is in this test build" page is now "What is in this version" and says what this version really does. Setup and the guide no longer tell you to use a separate test bot or say that phone sign-in, games and the shop are still to come.

## Music: it joins the call you are in
- The Music page now knows which voice call you are in (the person who runs the bot in the app, or whoever is signed in on the web). Press play and Good Boy joins that call; no channel to pick. If you choose another channel yourself the page keeps your choice. If the bot is playing somewhere else, **Move to my call** brings it to you.

## Friendlier AutoMod, word lists you type, and pick where it works
- **AutoMod** is now one card per rule in plain words (scam links, spam, banned words, links and invites, mass mentions, repeated messages, shouting, emoji): what it does, a switch, what happens when someone breaks it, and the numbers under **Fine-tune** with sentences instead of setting names. The usual response is at the top.
- **Word lists** (banned words, allowed websites, the strike ladder) are chips: type a word and press Enter, click × to remove one. Pasting a list splits it into separate entries: commas, new lines, bullets and numbering are understood, a pasted line of plain words becomes one entry per word, and a long run of letters with no space is refused instead of kept as one big word. Typing a phrase and pressing Enter keeps it whole. Websites are tidied (`https://www.YouTube.com/x` becomes `youtube.com`).
- **Where it works** now asks where a module *does* work: Every channel, or Only channels I pick, with the channels listed under their categories, with All / None for each category.
- Pages that had no icon (Arcade, Fishing, What's new) have one, and a missing icon no longer prints an error.

## Your bot's name, picture and banner
- As in version 3: without a licence, the bot wears the Good Boy name, picture, banner, app icon and description, and any part that is missing or was changed is put back in the background (a little after start, then every six hours). With a `whitelabel` licence the owner sets their own name, picture, banner and description in Settings, Good Boy never touches them, and the description keeps a short "Good Boy · Basic Ghost Labs" credit line. Each part is tried on its own, so Discord's two-name-changes-an-hour limit never blocks the rest.

## Transcripts, Logs and What's new
- **Save transcript** on a ticket saves the same styled page version 3's transcripts used (or plain text with **As text**).
- The **Logs** page starts with whether anything went wrong in the last 10 minutes and what the last problem was.
- New **What's new** page lists what changed in each update.
- Test and debug builds keep line numbers but not full debug information, so the build folder is several times smaller.

## Restarts: open windows are warned, and servers can be told first
- When the bot stops or restarts, every private window still open (a game, a form) is changed to "Good Boy is restarting, this window is closing", then taken down a few seconds later, instead of being left with buttons that no longer work.
- New **Warn servers** button on the Home page (next to Restart): posts a heads-up ("restarting in 5 minutes, private windows will close") in each server's announcements channel from Bot news. Servers without one are skipped.

## Ticket search and transcripts
- The Tickets page has a search box: it finds tickets by any words said in the conversation (from the ticket archive), by ticket number (`#8`), or by who opened it, who it is about, or its category.
- **Save transcript** on an open ticket saves the whole conversation as a text file.

## Color pickers
- **Dashboard:** every color setting (the custom quote colors for now) has a real color picker next to its code. Any common spelling of a code works (`#5865F2`, `5865f2`, `#58f`) and is saved as `#rrggbb`.
- **Discord:** popups cannot have a picker, so colors are chosen from a dropdown of 24 named swatches, each with a colored square. This is now how the rank card colors (main and second, with "keep my current color" and "default"), and the announcement box color work. `/say send`, `/say edit`, `/sticky set` and `/profile setup|edit` keep their typed code and gain a **color** option to pick from the same list (a typed code wins).
- Colors typed in the rank card popup are gone; an exact code saved earlier still works and is offered as "Keep my current color".

## Image quotes: the classic look is back, with styles to pick from
- Quotes go back to version 3's look (the speaker's picture fading into the dark, their words beside it) by default. The pixel quote is still there as one of the choices.
- New setting **Look of image quotes** (Quotes module in the dashboard): Classic, Midnight blue, Paper, Sunset, Forest, Pixel, or Custom.
- **Custom** (servers with a licence): pick your own background, text and accent colors (`#rrggbb`) and a font (sans, serif, mono). Without a licence, or with a color that is not `#rrggbb`, quotes use the classic look.
- The "pixel pictures" switch now only affects rank cards and family trees (and the pixel quote).

## Pages keep their place; Arcade and Fishing pages
- The page no longer jumps back to the top while you use it, most of all on Music. Rebuilding the music player used to read its scroll position from the empty new copy; now the page, the sidebar, the music library and its list all keep their place. The Music page is also no longer rebuilt every few seconds by the status check.
- New **Arcade** and **Fishing** pages (under Fun), like version 3's: the games module's settings split in two, with a link to the full Games page.

## Panels from version 3 keep working
- The arcade panel version 3 posted (`gm:ar:<game>` buttons) now opens the same games here, so nobody has to repost it after the move. Other old buttons (a finished blackjack hand, say) still say they are from an older message.

## Parties and the treasury
- A party's start time is read in the host's own time zone (`/me` → Time zone): `8pm`, `tomorrow 8pm`, `2026-12-31 18:30`, or a delay like `2h`. With no zone saved, a clock time asks the host to set it first.
- New 📣 **Ping** button on a party: the host picks a role and an optional note, and Good Boy pings just that role. Only roles Discord lets anyone mention (or the server's party role) work; `@everyone` and other roles are for admins; once every 10 minutes per party.
- If the host is in a voice channel when they start a party, the party uses it: it is shown on the post, and members who join while in voice are moved there (Good Boy needs Move Members). Good Boy never deletes the host's own channel.
- The server owner (only) gets an **Add coins** button on `/treasury` to put new coins into the treasury.

## Rank cards: View rank fixed, and backgrounds are uploaded in the popup
- **View rank** on a level-up message showed a raw `<@1234…>` as the name and no profile picture when the member had not spoken since the bot started. It now uses the name and picture the bot already remembers for that member.
- **Background pictures are uploaded in the Customise popup** (a file box, from a phone or a computer), instead of pasting a link. The picture is copied onto the bot's computer when it is sent, because Discord's own picture links stop working after about a day. The popup shows a "Keep it / Remove it" choice once there is a picture. Backgrounds set by link before keep working.

## The phone web app
- The word **"null"** is gone from the top of every page for people with a single server (the server picker was empty and printed as text). Any empty value given to a page is now dropped instead of printed.
- **Permissions**: the description no longer runs one letter per line; the role picker sits under it.
- **Shop, Role menus, Leavers, Lists, Settings**: nothing runs off the right edge any more. Buttons wrap under an item's name instead of squeezing it.
- "How to set it up" in Settings is a normal numbered list (it was laid out as a row).
- The pixel look keeps the space under the iPhone's status bar, and the menu labels at the bottom no longer overlap.

## /help is back, and a plural proxy that cannot send says why
- **`/help`** was never brought over from version 3 and did nothing. It is back: a private list of what is switched on in the server, named the way members reach it (`/mod`, `/money`, `/me`... and the commands that stand alone).
- **Plural proxy.** When a proxied message cannot be sent (the bot lacks Manage Webhooks in that channel, a picture link Discord refuses, and so on), the channel now gets a short note saying why, at most once in five minutes, and the member's own message is left alone. Before, the reason only went to the Logs page and nothing visibly happened.

## Games: no more "didn't respond in time", and windows that go away
- Button presses are now worked out on a separate thread, so one slow game (drawing its picture) no longer holds up every other button. If a press does take longer than two seconds, Discord is told "one moment" straight away and the answer follows as an edit, so it is not refused after three seconds. A popup that cannot open after that comes as a "Continue" button instead.
- **Private game windows now go away.** Private messages were already taken down after a while with nobody pressing anything, but only if they had no file attached, and game windows carry their picture as a file, so they never went. Pictures no longer count; exports and transcripts still stay. The wait is now 5 minutes by default (Settings > Private messages go away) and each press starts it again.
- Private game windows have a **Close** button that takes them down at once.

## Licences carry over, and the move from version 3 happens by itself
- **Licences.** Version 4 reads the same licence keys as version 3 (same public key, same rules: one bot, can be cancelled, can end). A key in version 3's settings is taken over once; Settings > Licence shows who it is for and what it unlocks, and lets you paste or remove one and check the cancelled list. Your bot's own name, picture and banner live on Discord and stay as they are because the bot and token stay the same.
- **The move.** The last 3.x release shows a card saying version 4 is here, with what it is, a 5-minute countdown and a button to start sooner. Then it backs up your data, downloads version 4 and checks its checksum, stops the bot (only one program may use a token at a time), hands over the token and licence in a file that version 4 reads once and deletes, starts version 4, waits for it to say it is running, and removes version 3. If version 4 does not come up, it is stopped, the handover is deleted and version 3 starts again as it was, then tries again the next day. The backup is kept for 14 days.
- The "From version 3" page is gone from the menu; the move no longer needs anyone to open it.

## Pixel pictures and new image quotes
- **Image quotes were redrawn in the pixel look**: a pixel frame, the speaker's picture as pixel art fading into the dark, the words in a pixel font with a text cursor, and the name, handle and date. Still, "motion" (a light band steps across the picture) and animated-profile-picture quotes all keep working.
- **Every character shows.** The pixel fonts are used wherever they have the character; anything else (fancy-letter names like 𝓚𝓪𝓲, other scripts such as Chinese, Japanese, Korean, Cyrillic and Arabic, symbols and emoji) is drawn in the computer's own fonts, one run at a time, so one emoji never changes the font of the whole line. Custom server emoji read as `:name:`.
- **Pictures in quotes.** If the quoted message has a picture, it is shown as pixel art under the words.
- **No quoting yourself.** `/quote` and the right-click commands tell people to ask someone else. Settings > Quotes > "Let members quote their own messages" turns that around.
- **Pixel profile pictures everywhere the bot draws them**: rank cards (animated ones keep one set of colors so they do not shimmer) and family trees, as well as quotes. Colors are picked from each picture, so people stay recognisable. Each has a switch (Community > "Draw profile pictures as pixel art", Family, Quotes) so a server can keep its original pictures.

## The dashboard on phones
- A web version of the dashboard that also installs as an app on iPhone and Android (Settings > Phone and web). People sign in with Discord: the person who runs the bot, and anyone with Manage Server (their own servers only). Tokens and the move from version 3 stay on the computer. On a web host, set GOODBOY_WEB_ADDRESS (and GOODBOY_WEB_PORT).
- New pages: Permissions (who may use each command, by role) and Lists (giveaways, custom commands, top inviters, counting games, backups), plus Role menus, Check-up and From version 3.

## Tickets on the dashboard
- Each ticket shows who opened it, who it is about (for reports), how urgent it is (urgent, high, normal, low) and which moderator has it. Open one to read the conversation and answer from the page.
- A moderator who signs in with Discord can claim a ticket and reply from the dashboard. The ticket channel says who claimed it and that it was from the dashboard, and replies are sent under their name (Staff reply from Maya) and ping the person who opened it. The first reply counts for "first reply after".
- People who hold a server's ticket staff role can sign in with Discord even without Manage Server. They see only the Tickets page, for their own server.

## Set up from the dashboard
- New **Commands** page: every command, with the same boxes as its popup in Discord, filled in on the page (members searched by name, channels and roles picked from lists). What the command says comes back on the page. Anything that is set up with a command in Discord can be set up here too.

## A short command list
- Discord's command list went from 99 commands to about 22. Commands in the same area are now behind one command that opens a private menu: `/money`, `/games`, `/mod`, `/community`, `/roles`, `/me`, `/social`, `/voice` and `/server`. Pick what you want (Ban, Daily, Backup...) and its popup opens, or a second menu for commands with several parts. Nothing was removed: every command works exactly as before, with the same popups and permissions. `/rank`, `/leaderboard`, `/music`, `/ticket`, `/remind`, `/giveaway`, `/poll`, `/suggest`, `/time`, `/xp`, `/levels`, `/starboard` and `/achievements` stay on their own.
- The bot's help text and the in-app guide name commands the new way (`/mod` → ban).

## Bots your server runs next to Good Boy, now built in
- **Time zones** (Friend Time): `/timezone set`, `/time @member`, and `/time at:8pm` turns a time for them into a time everyone sees in their own zone.
- **Alt detector** (Alt Detect): on join, compares with banned members (profile picture, near-identical name, brand new account) and tells staff what matched; `/altcheck`. It only guesses, and by default only tells staff.
- **Plural proxy** (PluralKit): members with names, pictures and proxy tags; autoproxy; `/plural who`. Needs Manage Webhooks and Message Content.
- Birthdays (`/birthday`, with an upcoming list), polls, suggestions, the starboard, sticky messages, counters and tickets were already covered. A test keeps the command list inside Discord's limits.

## A new look
- The program, the phone web app and the website now wear a pixel look (chunky borders, hard shadows, pixel fonts, a mascot that barks when something is saved) with the mascot banner on Home. Every page, menu and tab is the same as before. Settings > Look switches back to the classic look.

## Set up from the dashboard
- Welcome and goodbye pictures, and every critter character's picture, can be added, changed and removed on the Welcome and Critters setup pages (from a file on your computer, or a link for critters), with a preview of the message. A moving GIF stays moving.
- Rank cards: the level-up "show rank" picture now waits for the member's profile picture instead of showing initials, and members with an animated profile picture get an animated card.
- The prototype notices and the "Project Patina" name are gone from the program, the window, the installer names and the bot's Discord status.

## More from version 3 (music, suggestions, giveaways)
- Music links from Spotify, Apple Music, Deezer, Pandora, Tidal, Amazon Music, Napster, Qobuz, Shazam and others now work, as songs, albums, playlists (and artists' top songs on Spotify/Deezer). Each song is found on YouTube when it plays. Share links (spotify.link, link.deezer.com, ...) are followed. Any other page that names a song is read too. YouTube, SoundCloud, Bandcamp and the rest still go through yt-dlp. Pandora pages are only readable from the words in the link, so Pandora playlists and stations are not supported.
- The launcher's Music page has a switch for music sites (the same setting as the 🔗 button in Discord). It is per server.
- Fixed: Add music in Discord ("the bot couldn't respond": a popup label over Discord's 45-character limit, now fitted everywhere) and adding a found song to a playlist in the launcher.
- Music sound filters (bass boost, nightcore, slowed) and radio reconnect. `/music volume` moved to `/music sound volume` next to `/music sound filter`.
- Suggestions open a discussion thread; announcements and parties warn when their role cannot be pinged; giveaways skip people who left.

## Moving over from version 3, safely
- New launcher page **From version 3**: copy your version 3 data (again any time; what Good Boy had is set aside in `before-recopy`, never deleted), check the copy table by table, then switch over with two safety ticks. Going back is stopping Good Boy and opening version 3 again.

## Launcher and tools (since 4.0.0-dev.7)

- **Launcher pages:** Members, Inactive, Moderation (with warn, time out, kick and ban), Tickets, AutoMod, Logs, Music, Modules, Settings and Help, in the same order and names as the version 3 dashboard.
- **Music** is the Spotify-style page from version 3.1: library, search, playlists, queue and player bar. It plays through the running bot, searches music sites and imports playlists with yt-dlp, and keeps the saved version 3 playlists.
- **Inactive members:** members who never spoke can be listed sooner, veterans wait twice as long, people stuck behind verification are caught, `/stats keep` protects someone, the list can be filtered and exported, and the monthly review can remove people by itself (off by default; only members already sent the "we miss you" message, never staff or kept members, never more than a set number). A record of who was removed is kept.
- **Trivia:** about 2,580 questions in 14 categories.
- Team reminders warn when a role cannot be pinged.
- **Private messages clean up after themselves:** replies only the member can see (balance, forms, lists, confirmations) are taken down after 3 minutes of nobody touching them (change it in Settings: never, 1, 2, 3, 5 or 10 minutes). Pressing a button on one starts the wait again. Files such as exports and transcripts stay. Discord only lets a bot take a private message down for 15 minutes after it was sent, so 10 minutes is the longest wait.
- **More from v3:** role menus show how many members hold each role (and refresh after every press), a reaction role on a message Discord can't find is refused and not saved, `/verify status` checks the bot may post the panel, a personal reminder goes to the channel when the member switched DMs off, music can autoplay earlier songs when the queue runs out, and the launcher has a Shop page and Claim, Reply and Close on open tickets.
- **Names, not numbers:** the launcher shows people by name everywhere. Where it asks for a member (take an action, pay out from the treasury, keep someone from the inactive list) you type part of their name and pick them; the number never shows.
- **Leavers:** the bot keeps a record of who leaves for 60 days (7 to 365, or switch it off): name, when they joined and left, their roles, how they went (left, kicked or banned, and who and why), whether they came back, and anything that stood out (left while timed out, with warnings, within a day of joining, or while on the staff watch list). The mod log is told when something stands out. A Leavers page in the launcher lists them, and one person can be forgotten completely. Nothing they wrote is kept.
- **Economy redo:** taxes (on payments, /daily and /work, bank withdrawals and game winnings; all off until a server sets them), a server treasury that collects them (members can give, admins pay out, every move is recorded), shop sales that can go to the treasury, and a second currency with `/exchange` (name, emoji, rate and fee are the server's). New `/treasury` and `/exchange` commands, an Economy page in the launcher, and gems in `/balance`.

Prototype, not for distribution. Bot news reads this file: the part between the members markers is posted for
members, the rest goes to the admin channel.

## 4.0.0-dev.7

**Good Boy, rebuilt to be faster**

<!-- members -->
the bot got a big under-the-hood upgrade. everything you know works the same, just quicker
<!-- /members -->

- Every version 3 module is being carried over one to one, with the same commands, wording and saved data.