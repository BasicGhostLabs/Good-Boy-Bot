// What each setting does, in a sentence or two: shown when the ? beside a setting is pressed. Keyed "module.key", the same
// names the bot uses. A setting with no entry here still gets a ? that says what kind of answer it takes (see app.js).
'use strict';
window.GBHelp = {
  // achievements
  'achievements.announce':
    'Where the bot tells a member they unlocked an achievement: in a channel, in a private message, both, or not at all.',
  'achievements.announceChannel':
    'The channel unlock messages go to when announcements are set to a channel. Leave it empty to post where the member was chatting.',
  'achievements.timezoneOffset':
    "Your server's time zone compared to UTC, in hours (New York is -5, London 0, Berlin 1). Daily streaks reset at midnight in this time zone.",
  // alt detection
  'altwatch.enabled':
    'Compares each new member with people banned before (profile picture, name, account age) and warns staff when someone looks like a returning account.',
  'altwatch.channel': 'The staff channel that gets the "this might be an alt" warnings. Pick one members cannot see.',
  'altwatch.threshold':
    'How sure the bot must be before it warns staff. Lower catches more but warns about innocent people more often; 60 means a matching profile picture alone is enough.',
  'altwatch.includeKicks':
    'Also compares new members with people who were kicked, not only banned. Useful if you kick more than you ban.',
  'altwatch.action':
    'What happens to a likely alt besides the staff warning: nothing else (alert), a timeout so staff can check, or a kick.',
  'altwatch.youngDays':
    'Brand-new Discord accounts are a common sign of an alt. An account younger than this adds to the score.',
  // backups
  'backup.weekly':
    "Saves a copy of this server's settings, levels and coins once a week on the computer running the bot, so you can roll back if something goes wrong.",
  // bot news
  'botnews.adminChannel':
    'A staff channel where Good Boy posts its update notes and tells you when modules are turned on or off.',
  'botnews.announceChannel':
    'A channel your members read, where Good Boy shares only the updates that change something for them.',
  'botnews.pingRole':
    'A role to mention with member news, for example a "News" role people opt into. Leave empty to post without a ping.',
  'botnews.adminUpdates': 'Posts the full notes for every Good Boy update in the admin channel.',
  'botnews.adminModules': 'Posts in the admin channel when a module is added, turned on or turned off.',
  'botnews.communityUpdates':
    'Shares what is new for members in the announcements channel. Updates with nothing new for members are never announced.',
  'botnews.reviewAnnouncements':
    'Sends each member announcement to the admin channel first, so staff can read it, reword it or skip it before it goes out.',
  'botnews.announceStyle':
    'How member news looks: a gold box with a title and a short list (the default), or a plain message with the title as a heading.',
  'botnews.communityModules':
    'When a module members can use is turned on for the first time, posts a short introduction to it in the announcements channel.',
  // games
  'core.messageColor':
    'The color down the side of every message Good Boy posts in this server. Good Boy gold until you pick your own. Warnings and other moderation messages stay red, so they still stand out.',
  'core.language':
    "The language Good Boy writes in on this server: English, Polski (Polish), Español (Spanish), Português (Brasil) (Brazilian Portuguese), Français (French) or Deutsch (German). It switches replies, buttons, pop-ups and menus. \"Each member's Discord language\" (auto) answers each member in the language their Discord is set to, and English for anyone whose language isn't one of these. Text that isn't translated yet stays in English.",
  'games.slotsEnabled': 'Turns the slots game on or off for this server.',
  'games.blackjackEnabled': 'Turns blackjack on or off for this server.',
  'games.coinflipEnabled': 'Turns coin flip on or off for this server.',
  'games.pokerEnabled':
    "Turns poker on or off for this server. Members open a Texas Hold'em table with /poker, and up to 8 can sit down. It uses economy coins as play money, and Good Boy takes no cut of the pot.",
  'games.pokerTurnSeconds':
    "How long each player has to act before Good Boy acts for them. They check when they can, and fold when they can't.",
  'games.towerEnabled':
    'Treasure Climb: members climb a tower and cash out before they hit a trap. Turns it on or off.',
  'games.wiresEnabled': 'Bomb Squad: members cut wires and try not to pick the wrong one. Turns it on or off.',
  'games.bingoEnabled': 'Turns bingo on or off for this server.',
  'games.memoryEnabled': 'Turns the memory card game on or off for this server.',
  'games.hangmanEnabled': 'Balloon Rescue is hangman with balloons. Turns it on or off.',
  'games.triviaEnabled': 'Turns trivia questions on or off for this server.',
  'games.pongEnabled': 'Paddle Duel is pong for two members. Turns it on or off.',
  'games.fishingEnabled': 'Turns fishing on or off for this server.',
  'games.fishChallenges': 'Gives fishers three daily goals and one weekly goal that pay coins and XP.',
  'games.announceBigWins':
    'Posts a short message when someone wins big, without pinging anyone. Each member is announced at most once every 10 minutes.',
  'games.bigWinLevel': 'Which wins count as big: only jackpots, mythical wins and up, or rare wins and up.',
  'games.bigWinChannel': 'Where big wins are announced. Leave empty to post in the channel where they played.',
  'games.minBet': 'The smallest number of coins a member can bet on a game.',
  'games.maxBet':
    'The largest number of coins a member can bet on one game. Keeps one lucky streak from breaking your economy.',
  'games.skillWinCap':
    'The most coins one game of trivia, Memory or Balloon Rescue can win, on top of the bet coming back. Good players win these games often, so a limit keeps coins worth something. Set it to 0 for no limit.',
  'games.skillDayCap':
    'The most coins one member can win from trivia, Memory and Balloon Rescue in a day (the day starts at midnight UTC). After that, their bets still come back but they win nothing more until tomorrow. Set it to 0 for no limit.',
  'games.gamePictures': 'Shows the games as pictures. Turn it off for plain text, which is faster on slow connections.',
  'games.gameAnimations': 'Animates the game pictures (spinning reels, dealt cards). Turn it off if they feel slow.',
  'games.privateGames': 'Only the player sees their game, so the channel is not filled with game windows.',
  'games.jackpotSeed': 'The coins the slots jackpot starts with, and goes back to after someone wins it.',
  'games.jackpotLossPercent':
    'Part of every lost bet, in any game, that is added to the jackpot. 100 means all losses grow it.',
  'games.allowAllIn': 'Lets players bet everything they hold at once, even above the biggest bet.',
  'games.jackpotPercent': 'Part of each slots bet that is added to the jackpot.',
  // clips
  'clips.clipsChannel': 'The channel where members and apps like Medal post game clips. The bot watches it for votes.',
  'clips.bestChannel': "Clips that get enough votes, and each week's winner, are reposted here.",
  'clips.voteEmoji': 'The reaction members use to vote for a clip. Type or paste one emoji.',
  'clips.bestVotes': 'How many votes a clip needs before it is reposted to the best clips channel.',
  'clips.coinsPerClip': 'Coins a member earns for posting a clip. Needs the economy module. Set 0 to give none.',
  'clips.rewardedClipsPerDay':
    'Only this many clips per member each day earn coins, so nobody farms coins by spamming clips.',
  'clips.weeklyPrize': 'Coins for the member whose clip wins clip of the week. Set 0 to give none.',
  'clips.pingWinner': 'Mentions the clip of the week winner when it is announced.',
  // counting
  'counting.oneAtATime': 'The same member cannot count twice in a row, so it stays a group game.',
  'counting.reactions': 'Adds a check mark to every correct number so people can see it counted.',
  // critters
  'critters.spawns': 'Wild critters show up in chat now and then for members to catch.',
  'critters.spawnEvery': 'Roughly how many messages pass between critters. Lower means more critters.',
  'critters.buddyXp': "A member's chosen buddy critter levels up as they chat.",
  // dead chat
  'deadchat.enabled':
    'When a channel has been quiet for a while, the bot pings a role with a conversation starter to get things going again.',
  'deadchat.channel': 'The channel the bot watches for silence.',
  'deadchat.role': 'The role that gets pinged. Members join it with a button, so only people who want the ping get it.',
  'deadchat.quietMinutes': 'How long the channel must be silent before the ping.',
  'deadchat.cooldownMinutes': 'The shortest time between two pings, so the role is never spammed.',
  'deadchat.starters':
    'Your own questions or prompts. When you add some, they take every other ping and the built-in questions fill the rest.',
  'deadchat.topics':
    'Good Boy has over 11,000 built-in questions. Tick the topics you want, or leave them all unticked for every topic. Each question is asked once before any comes back.',
  // eclipse id
  'eclipseid.autoDetect':
    'Fills in the games members play from their Discord status. Each member can turn this off for themselves.',
  'eclipseid.robloxLookup':
    'When a member adds a Roblox name, checks with Roblox that it exists. This contacts Roblox.',
  // engagement
  'engagement.starEnabled':
    'Messages that get enough star reactions are copied to a "starboard" channel, a hall of fame for great messages.',
  'engagement.starboardChannel': 'The channel starred messages are copied to.',
  'engagement.starThreshold': 'How many stars a message needs to reach the starboard.',
  'engagement.starEmoji': 'The reaction that counts as a star. Type or paste one emoji.',
  'engagement.starSelf': 'Counts a star the author gives their own message.',
  'engagement.starIgnoreBots': 'Messages from bots never reach the starboard.',
  'engagement.starRemoveBelow':
    'Takes a message off the starboard if stars are removed and it drops below the number needed.',
  'engagement.starAllowNsfw':
    'Lets messages from age-restricted channels reach the starboard. Leave off unless the starboard is age-restricted too.',
  'engagement.starIgnoreChannels': 'Channels or categories whose messages never reach the starboard.',
  'engagement.suggestionChannel': "Where /suggest posts members' ideas for others to vote on.",
  'engagement.suggestionCooldownSeconds': 'How long a member waits between suggestions.',
  'engagement.suggestionThreads': 'Opens a thread under each suggestion so people can discuss it.',
  'engagement.suggestionAllowAnonymous':
    'Lets members post a suggestion without their name on it. Staff can still see who sent it.',
  'engagement.timezoneOffset': "Your server's time zone compared to UTC, in hours, used for scheduled dates.",
  // family
  'family.maxPartners': 'How many people one member can be married to at once.',
  'family.maxChildren': 'How many members one person can adopt.',
  'family.pictures': 'Shows family trees as a picture instead of text.',
  'family.pixelPictures': 'Draws profile pictures in family trees as pixel art.',
  // feeds
  'integrations.mcChatChannel':
    "Pick a channel to link with your Minecraft server. Messages sent here show up in the game, and the game's chat shows up here. Leave it empty to turn the bridge off.",
  'integrations.mcRcon':
    'Where the bot sends Discord messages into the game. In server.properties set enable-rcon=true; the port is rcon.port (25575 unless you changed it).',
  'integrations.mcRconPassword':
    'The rcon.password from server.properties. It stays on this computer and is left out of settings files.',
  'integrations.mcLogFile':
    "To bring the game's chat into Discord, the bot reads the server's logs/latest.log. This only works when the bot runs on the same computer as the server (our hosting does this for you).",
  'integrations.mcShowJoins':
    'Also post when players join or leave the server. Chat and advancements are always shown.',
  'integrations.pollMinutes': 'How often the bot checks your feeds (YouTube, Twitch, RSS) for something new.',
  // invites
  'invites.logChannel': 'Posts who invited each new member here. Leave empty to only track it without posting.',
  'invites.newAccountDays':
    'Accounts younger than this are marked as new in invite stats, so fake invites are easy to spot.',
  // levels
  'community.xpMin': 'The least XP a message can earn. Each message earns a random amount between this and the most.',
  'community.xpMax': 'The most XP one message can earn.',
  'community.xpCooldownSeconds':
    'After earning XP, a member earns none for this long, so spamming does not level anyone up.',
  'community.noXpChannels': 'Channels or categories where messages never earn XP, such as spam or bot channels.',
  'community.levelUpEnabled': 'Tells members when they reach a new level.',
  'community.levelUpStyle':
    'How level-ups are shown: a message that pings them, the same message with no ping, or their rank card.',
  'community.levelUpChannel': 'Where level-ups are posted. Leave empty to post where the member was chatting.',
  'community.levelUpMessage': 'The words of the level-up message. {user} is the member and {level} is their new level.',
  'community.rankCards': '/rank shows a picture card. Turn off for a text answer.',
  'community.pixelPictures': 'Draws profile pictures on rank cards as pixel art.',
  'community.cardDefaultBackground':
    'The picture behind rank cards for members who have not picked their own. Choose one on the Images page.',
  'community.cardBackgrounds': 'Lets members set their own picture behind their rank card.',
  'community.stackRewards': 'On: members keep every level reward role they earned. Off: they only keep the newest one.',
  'community.reactionXp': "Members earn a little XP for reacting to other people's messages.",
  'community.reactionXpAmount': 'XP for each reaction.',
  'community.reactionXpCooldownSeconds': 'The wait between two reactions that earn XP.',
  'community.voiceXp': 'Members earn XP while they talk in voice channels.',
  'community.voiceXpPerMinute': 'XP for each minute in voice.',
  'community.voiceXpDailyMinutes': 'The most voice minutes per member per day that earn XP. Set 0 for no limit.',
  'community.voiceXpCountMuted': 'Members who are muted in voice still earn voice XP.',
  'community.repEnabled': 'Lets members give each other reputation points with /rep to say thanks.',
  'community.repAllowNegative': 'Lets members also take reputation away.',
  'community.repCooldownHours': 'How long a member waits between giving reputation.',
  'community.repDailyLimit': 'The most reputation points one member can give in a day.',
  'community.repPairCooldownHours': 'How long before a member can rate the same person again.',
  'community.repNegativeDailyPerTarget':
    'The most negative votes one member can receive in a day, so nobody gets piled on.',
  'community.repMinMemberDays': 'New members must be in the server this many days before they can give reputation.',
  'community.repLogChannel': 'A staff channel that records every reputation change.',
  'community.liveBoardChannel': 'A channel where the bot keeps a leaderboard message up to date. Leave empty for none.',
  'community.liveBoardType': 'What the live leaderboard ranks: XP, reputation or messages sent.',
  'community.liveBoardSize': 'How many members the live leaderboard shows.',
  'community.liveBoardMinutes': 'How often the live leaderboard is refreshed.',
  'community.statsChannel': 'A voice channel whose name shows your member count. Members see it in the channel list.',
  'community.prestigeLevel':
    "At this level a Prestige button shows on a member's /rank card. Pressing it starts them over at level 0 with a prestige star. 0 turns prestige off.",
  'community.seasonEvery':
    "Starts a new season on the 1st of each month or quarter: the top members are announced and everyone's XP goes back to 0. Their old XP is kept as all-time XP. Staff can also end a season with /xp season end.",
  'community.seasonWinners': 'How many of the top members are announced (and get the season role) when a season ends.',
  'community.seasonRole': "Given to the winners when a season ends, and taken from last season's winners.",
  'community.seasonChannel': 'Where the season results are posted. Empty uses the level-up channel.',
  'community.statsFormat': 'The name of that channel. {count} is everyone, {humans} people only, {bots} bots only.',
  // sticky messages
  'messages.stickyDelaySeconds':
    'After a message in a channel with a sticky, the bot waits this long for quiet before reposting the sticky at the bottom.',
  'messages.stickyCooldownSeconds': 'The shortest time between two reposts of a sticky.',
  // moderation
  'moderation.reasonPresets':
    'The reasons staff pick from a dropdown when they warn, time out, kick or ban. They can still add details or pick Something else and type one. Empty uses Spam, Harassment, NSFW and the other usual ones.',
  'moderation.quarantineRole':
    'Given to a member put in quarantine with /mod quarantine; their other roles are taken and kept to give back. Make this role see only one channel, so they can talk to staff there.',
  'moderation.logChannel':
    'The staff channel where every warning, timeout, kick and ban is recorded. Other logs go here too unless you pick their own channel.',
  'moderation.raidProtection': 'Watches for many accounts joining at once (a raid) and acts on them.',
  'moderation.raidJoinThreshold':
    'How many joins count as a raid. Works with the next setting: this many joins within that many seconds.',
  'moderation.raidWindowSeconds': 'The time window for the raid count above.',
  'moderation.raidAction': 'What happens to raiders: staff are alerted, raiders are timed out, or raiders are kicked.',
  'moderation.minAccountAgeDays': 'Flags new members whose Discord account is younger than this. Set 0 to turn off.',
  'moderation.newAccountAction': 'What happens to a flagged young account: staff are alerted, or it is kicked.',
  'moderation.keepMessages':
    "Good Boy keeps a copy of the newest messages in each channel (on this computer), so chat can be put back if channels are deleted or emptied. A lockdown also saves older ones from each channel's history and makes a server backup. 0 keeps none.",
  'moderation.hackedAction':
    'Stolen accounts post the same scam link or picture in channel after channel. Good Boy removes those posts, warns the channel and tells staff (in the raid and anti-nuke log). Locking also times the account out and takes its roles with dangerous permissions until staff press "It\'s safe". The server owner and roles above Good Boy can\'t be locked; their posts are still removed.',
  'moderation.hackedChannels':
    'How many channels the same post has to appear in (within about a minute and a half) to count. Plain chat never counts, only links, files and @everyone. Staff accounts need a scam link or twice as many channels.',
  'moderation.permAlerts':
    'Tells staff (in the raid and anti-nuke log) when someone gives a role or a member dangerous permissions, such as Administrator, or adds a bot. Staff can undo it with one button. "Undo it at once" puts it back straight away unless the owner or a trusted role did it.',
  'moderation.autoLockdown':
    "Locks every text and voice channel by itself when raid protection or anti-nuke goes off, and saves a backup with every channel's messages. Staff are told and can open it early with /lockdown off.",
  'moderation.autoLockdownMinutes':
    'How long an automatic lockdown lasts before every channel opens again by itself. 0 keeps it locked until staff open it.',
  'moderation.antiNuke':
    'Stops a staff account (or a hacked one) that suddenly deletes channels, roles or bans many people.',
  'moderation.nukeThreshold': 'How many destructive actions count as an attack. Works with the next setting.',
  'moderation.nukeWindowSeconds': 'The time window for the anti-nuke count above.',
  'moderation.nukeAction': 'What happens to the account: its roles are removed, it is banned, or staff are alerted.',
  'moderation.leaveRecords':
    'Keeps a short record of each member who leaves (name, when, whether they were kicked or banned), shown on the Leavers page.',
  'moderation.leaveRecordDays': 'How long leave records are kept before they are deleted.',
  'moderation.leaveAlerts':
    'Tells staff when someone leaves who stood out, for example right after a timeout or within a day of joining.',
  'moderation.dmOnAction':
    'Sends members a private message saying what happened and why when they are warned, timed out, kicked or banned.',
  'moderation.logMessages': 'Records edited and deleted messages so staff can see what was said.',
  'moderation.serverLogChannel':
    'Where joins, role changes, nicknames and voice moves are logged. Leave empty to use the mod log.',
  'moderation.logToWarns': 'A separate channel for warnings. Leave empty to use the mod log.',
  'moderation.logToTimeouts': 'A separate channel for timeouts. Leave empty to use the mod log.',
  'moderation.logToKicks': 'A separate channel for kicks. Leave empty to use the mod log.',
  'moderation.logToBans': 'A separate channel for bans and unbans. Leave empty to use the mod log.',
  'moderation.logToAutomod': 'A separate channel for messages AutoMod caught. Leave empty to use the mod log.',
  'moderation.logToDeletes': 'A separate channel for deleted messages. Leave empty to use the mod log.',
  'moderation.logToEdits': 'A separate channel for edited messages. Leave empty to use the mod log.',
  'moderation.logToPurges': 'A separate channel for bulk deletes. Leave empty to use the mod log.',
  'moderation.logToAlerts':
    'A separate channel for staff alerts (watch list, ban evasion, approvals, leavers). Leave empty to use the mod log.',
  'moderation.logToLockdown': 'A separate channel for lockdowns. Leave empty to use the mod log.',
  'moderation.logToShield': 'A separate channel for raid and anti-nuke alerts. Leave empty to use the mod log.',
  'moderation.logToEconomy': 'A separate channel for economy resets. Leave empty to use the mod log.',
  'moderation.logToJoins': 'A separate channel for joins and leaves. Leave empty to use the server log.',
  'moderation.logToRoles': 'A separate channel for role changes. Leave empty to use the server log.',
  'moderation.logToNicknames': 'A separate channel for nickname changes. Leave empty to use the server log.',
  'moderation.logToVoice': 'A separate channel for voice joins, leaves and moves. Leave empty to use the server log.',
  'moderation.logJoins': 'Records every member who joins or leaves.',
  'moderation.logRoles': 'Records when a member gets or loses a role.',
  'moderation.logNicknames': 'Records nickname changes.',
  'moderation.logVoice': 'Records when members join, leave or move between voice channels.',
  'moderation.warnTimeoutThreshold':
    'Times a member out automatically every time they reach this many warnings (3, 6, 9...). Set 0 to turn off.',
  'moderation.warnTimeoutMinutes': 'How long that automatic timeout lasts, in minutes (60 is an hour, 1440 a day).',
  'moderation.warnKickAt': 'Kicks a member automatically at this many warnings. Set 0 to turn off.',
  'moderation.warnBanAt': 'Bans a member automatically at this many warnings. Set 0 to turn off.',
  'moderation.warnExpireDays':
    'Old warnings stop counting toward automatic actions after this many days. They stay in the history. Set 0 to count them forever.',
  'moderation.appealChannel':
    "Where members' appeals against a warning or ban are sent for staff to review. Leave empty to use the mod log.",
  'moderation.appealVotes': 'How many staff must agree before an appeal is accepted and the warning is taken back.',
  'moderation.reportChannel': 'Where messages members report are sent. Leave empty to use the mod log.',
  'moderation.needApproval':
    'Requires a second staff member to approve bans (or kicks and bans) before they happen. Helps against mistakes and rogue staff.',
  'moderation.banEvasionAlerts': 'Warns staff when someone joins with the same name as a banned member.',
  'moderation.strikeLadder':
    'Your own punishment steps, one per line: the number of warnings, then what happens. "2 timeout 1d" times out for a day at 2 warnings; "6 ban 30d" bans for 30 days at 6. Leave empty to use the three numbers above instead.',
  'moderation.strikeResetTo':
    'After the ladder bans someone, their warnings count starts again from this number. Set 0 to keep counting up.',
  'moderation.automodAction':
    'What AutoMod does when a rule has no action of its own: delete the message, delete and warn, or delete and time out.',
  'moderation.automodTimeoutMinutes': 'How long AutoMod timeouts last.',
  'moderation.automodSkipStaff':
    "Off by default: moderators are checked and punished by AutoMod like everyone else. Turn it on to let anyone with moderator permissions skip AutoMod. Roles given the Skips AutoMod permission always skip it. Discord never lets a bot time out the owner, administrators or anyone above Good Boy's role, so for them AutoMod only removes the message and says so in the log.",
  'moderation.automodScams': 'Removes known scam, phishing and fake-giveaway links.',
  'moderation.automodSpam': 'Catches members who send many messages very fast.',
  'moderation.spamMaxMessages':
    'How many messages are allowed. Works with the next setting: more than this many within that many seconds is spam.',
  'moderation.spamWindowSeconds': 'The time window for the spam count above.',
  'moderation.automodWords': 'Removes messages that contain a word from your banned words list.',
  'moderation.bannedWords': 'Words AutoMod removes. Type a word and press Enter to add it.',
  'moderation.automodLinks': 'Removes links, except websites on your allowed list.',
  'moderation.automodInvites': 'Removes invites to other Discord servers. Other links are fine.',
  'moderation.ownInvites': 'Invites to this server are never removed.',
  'moderation.allowedInvites': 'Invites that are always allowed, such as partner servers. Paste the link or code.',
  'moderation.allowedDomains': 'Websites that are always allowed when the link filter is on, such as youtube.com.',
  'moderation.maxMentions': 'Removes messages that mention more people than this. Set 0 to turn off.',
  'moderation.automodRepeat': 'Catches members sending the same message over and over.',
  'moderation.repeatMax': 'How many identical messages are allowed. Works with the next setting.',
  'moderation.repeatWindowSeconds': 'The time window for the repeat count above.',
  'moderation.automodCaps': 'Catches messages written mostly in capital letters.',
  'moderation.capsPercent': 'How much of a message must be capitals before it counts.',
  'moderation.capsMinLetters': 'Short messages are ignored, so "OK" or "LOL" is fine.',
  'moderation.automodEmoji': 'Catches messages with too many emoji.',
  'moderation.emojiMax': 'The most emoji allowed in one message.',
  'moderation.scamsAction': 'What happens when a scam link is caught. "Default" uses the usual response above.',
  'moderation.spamAction': 'What happens when spam is caught. "Default" uses the usual response above.',
  'moderation.wordsAction': 'What happens when a banned word is caught. "Default" uses the usual response above.',
  'moderation.linksAction': 'What happens when a link is caught. "Default" uses the usual response above.',
  'moderation.invitesAction': 'What happens when a server invite is caught. "Default" uses the usual response above.',
  'moderation.mentionsAction': 'What happens when mass mentions are caught. "Default" uses the usual response above.',
  'moderation.repeatAction': 'What happens when repeated messages are caught. "Default" uses the usual response above.',
  'moderation.capsAction': 'What happens when too many capitals are caught. "Default" uses the usual response above.',
  'moderation.emojiAction': 'What happens when too many emoji are caught. "Default" uses the usual response above.',
  'moderation.automodKeepSnippets':
    'Keeps a short preview of each removed message in the AutoMod list, so staff can check it was right.',
  // modmail
  'modmail.channel':
    'Members message the bot privately and staff answer here, each conversation in its own thread. Pick a channel only staff can see.',
  'modmail.pingRole': 'A staff role to mention when a new conversation starts.',
  'modmail.showStaffNames': 'Shows which staff member replied. Off: replies just say "Staff".',
  'modmail.greeting':
    'The first reply members get when they open a conversation, such as "Thanks, staff will answer soon".',
  // economy
  'economy.privateReplies': 'Only the member sees their /daily, /balance and /top answers, so the channel stays quiet.',
  'economy.currencyName': 'What your coins are called, such as "coins", "bones" or "credits".',
  'economy.currencyEmoji': 'The emoji shown next to amounts. Type or paste one emoji.',
  'economy.startingCoins': 'Coins every new member starts with.',
  'economy.dailyBase': 'Coins from /daily before the streak bonus. Members who claim every day earn more.',
  'economy.maxPay': 'The most coins a member can send in one /pay.',
  'economy.workMin': 'The least /work pays.',
  'economy.workMax': 'The most /work pays.',
  'economy.workCooldownMinutes': 'How long a member waits between /work.',
  'economy.bankInterest': 'Coins in the bank grow by this much each day.',
  'economy.bankInterestCap':
    'The most interest one member can earn in a day, so the richest do not run away with it. Set 0 for no limit.',
  'economy.lotteryChannel': 'Where the weekly lottery winner is announced.',
  'economy.robbing': "Lets members try to steal coins from each other's wallets. Coins in the bank are safe.",
  'economy.robMax': 'The most coins one robbery can take.',
  'economy.events': 'Now and then a coin bag or treasure chest appears in chat for members to grab.',
  'economy.eventEvery': 'Roughly how many messages pass between coin events.',
  'economy.taxPay': 'A cut of every /pay that goes to the server treasury.',
  'economy.taxIncome': 'A cut of /daily and /work that goes to the server treasury.',
  'economy.taxWithdraw': 'A fee for taking coins out of the bank, paid to the server treasury.',
  'economy.taxWinnings': 'A cut of game profits that goes to the server treasury.',
  'economy.shopToTreasury': 'Coins spent in the shop go to the server treasury instead of disappearing.',
  'economy.gemsEnabled': 'Adds a second, rarer currency members can buy with coins using /exchange.',
  'economy.gemName': 'What the second currency is called.',
  'economy.gemEmoji': 'The emoji for the second currency.',
  'economy.exchangeRate': 'How many coins one of the second currency costs.',
  'economy.exchangeFee': 'A fee on every exchange, either way, paid to the server treasury.',
  'counting.saveEvery':
    'Every time a member counts this many right numbers they earn a save. A save stops them breaking the count once: the wrong number is ignored and the count carries on. 0 turns saves off.',
  'counting.maxSaves': 'The most saves one member can hold at a time, so nobody stockpiles them.',
  'counting.mathMode':
    'When a counting channel is busy (three or more people counting within a couple of minutes), a 2-minute math round can start at random. Counting pauses, the bot asks math problems, and the first right answer earns double XP. Harder and science problems are worth more, and wrong answers never break the count.',
  'counting.mathEveryMinutes': 'The shortest wait between two math rounds in the same channel.',
  'counting.ruinTimeout':
    "Members who break the count or word chain again and again within 10 minutes get a warning, then a Discord timeout. While it lasts, their numbers are removed. Two people sending the same number at once, and wrong answers in math mode, never count. Admins can't be timed out by any bot, so they're only kept out of the game.",
  'counting.ruinLimit': 'How many breaks within 10 minutes lead to a timeout. The warning comes one break before.',
  'counting.ruinMinutes':
    'How long the first timeout lasts. Each one after it on the same day is twice as long, up to a day.',
  'engagement.suggestionDoneChannel':
    'When staff approve, finish or deny a suggestion, a copy is posted here so members can see what was decided. Leave empty to skip.',
  'tempvoice.rememberRooms':
    'When a member renames their room, sets a limit, changes privacy or invites friends, Good Boy remembers it and their next room starts the same way. Members can clear it with /room forget.',
  'invites.rewardRole':
    'Thank members who grow the server: once this many people they invited are still in the server, they get this role.',
  'invites.rewardInvites': 'How many invited people must still be in the server before the reward role is given.',
  'invites.rewardCoins':
    'Coins paid to the inviter for each new person who joins with their invite (needs Money on). Brand-new accounts and people rejoining do not count, so fake invites earn nothing.',
  'confessions.channel': 'Members post here anonymously with /confess. Each confession has a Reply anonymously button.',
  'confessions.staffChannel':
    'Staff see each confession here with who sent it, so rule-breakers can be blocked. Members are told staff can see who sent it. Leave empty to keep everyone anonymous, even to staff.',
  'confessions.approveFirst':
    'Confessions wait in the staff channel until staff press Approve. Needs the staff channel.',
  'confessions.cooldownMinutes': 'How long a member waits between confessions, to stop spam.',
  'events.channel': 'New events from /events create are posted here. Leave empty to post where the command is used.',
  'events.remindMinutes':
    'Everyone who pressed Going gets a message this many minutes before the event starts. Everyone going is also pinged when it starts.',
  'giveaways.bonusRole':
    'Members with this role get extra entries in every giveaway, so they are more likely to win. Pick your Server Booster role to thank boosters.',
  'giveaways.bonusEntries': 'How many entries a member with the bonus role gets. Everyone else gets one.',
  'economy.questReward':
    'Every member gets three small quests a day (send messages, play games, go fishing...). This is what one quest pays; finishing all three pays a bonus of twice this. 0 turns quests off.',
  'economy.goalName':
    'A goal the whole server saves up for, like "Movie night". Members chip in from the treasury card. Leave empty for no goal.',
  'economy.goalCoins': 'How many coins the goal needs in total.',
  'economy.goalRole': 'Everyone who chipped in gets this role when the goal is reached.',
  'economy.goalChannel': 'Where the "goal reached" message is posted. Empty posts it where the last coins were put in.',
  'economy.globalBoard': 'Shows your members on the leaderboard across every server running this bot.',
  // music
  'music.volume': 'How loud the bot plays.',
  'music.djRole': "Members with this role can skip or stop anyone's song. Everyone else can only skip their own.",
  'music.maxQueue': 'The most songs waiting in line at once.',
  'music.maxPerMember': 'The most songs one member can have in the queue, so one person does not take over.',
  'music.autoplay': 'When the queue ends, keeps playing songs similar to ones played before.',
  'music.idleMinutes': 'The bot leaves voice after this long with nothing playing.',
  'music.smooth':
    'Downloads each song before it plays for steadier sound. The first song takes a few seconds longer to start.',
  'music.stations':
    'Internet radio stations members can play, one per line as "Name | stream link". Only add stations that allow it.',
  'music.filter': 'A sound effect on downloaded songs: bass boost, nightcore (faster and higher) or slowed.',
  'music.eq':
    'How the music is shaped: flat (as it was made), bass (more low end), vocal (clearer voices), treble (brighter), party (more bass and sparkle) or night (softer highs and lows, easy on the ears late at night). Starts with the next song.',
  'music.crossfade':
    'Each song fades into the next over this many seconds, like a DJ mix. 0 plays them back to back with no gap.',
  'music.evenLoudness':
    "Quiet songs are turned up and loud ones down, so you don't have to keep changing the volume between songs.",
  'music.stay': 'The bot stays in voice even when nothing plays (24/7).',
  'music.voteSkip': 'Listeners can vote to skip a song someone else added.',
  'music.voteSkipPercent': 'How many of the people in voice must vote before the song is skipped.',
  'music.allowUploads':
    'Members can upload their own songs (MP3, OGG, WAV, FLAC or M4A, up to 25 MB) with `/music play` or the Add button, and keep them in playlists. Each server can keep up to 50 uploaded songs in its playlists.',
  'music.requestChannel':
    'Anything typed in this channel is treated as a song request and added to the queue. Good for a #song-requests channel.',
  'music.resumeAfterRestart':
    'If the bot restarts or updates while music is playing, it rejoins and carries on from the same spot.',
  // party finder
  'partyfinder.partyChannel':
    'Where party posts (looking for group) go. Leave empty to post where /party create was used.',
  'partyfinder.pingRole': 'A role to mention when a party is posted.',
  'partyfinder.allowVoice': 'Hosts can ask for a temporary voice channel for their party.',
  'partyfinder.voiceCategory': 'The category those party voice channels are made in.',
  'partyfinder.expireMinutes': 'A party with no start time closes by itself after this long.',
  'partyfinder.maxOpenPerUser': 'How many open parties one member can host at once.',
  'partyfinder.maxOpen': 'How many open parties the whole server can have at once.',
  'partyfinder.timezoneOffset':
    "Your server's time zone compared to UTC, in hours, for members who have not set their own.",
  // plural
  'plural.channels': 'Only show proxied messages in these channels. Leave empty to allow everywhere.',
  'plural.deleteOriginal':
    "Deletes the member's original message once the proxied one is posted, so it does not show twice.",
  'plural.maxMembers': 'The most members one system can add.',
  // quotes
  'quotes.motionQuotes': 'Makes every image quote a short animation with a slow zoom and a shine.',
  'quotes.animatedQuotes': 'Members with an animated profile picture get an animated quote.',
  'quotes.quoteStyle':
    'The look of image quotes. Custom lets you pick your own colors and font below (needs a license).',
  'quotes.pixelPictures': 'Draws profile pictures as pixel art on rank cards, family trees and pixel quotes.',
  'quotes.quoteColourBg': 'Background color for the custom quote style.',
  'quotes.quoteColourText': 'Text color for the custom quote style.',
  'quotes.quoteColourAccent': 'Accent color (lines and highlights) for the custom quote style.',
  'quotes.quoteFont': 'Font for the custom quote style.',
  'quotes.selfQuotes': "Lets members quote their own messages. Off: only other people's.",
  'quotes.quoteChannel': 'Where image quotes are posted.',
  // reminders
  'reminders.timezoneOffset':
    "Your server's time zone compared to UTC, in hours, so a reminder for 18:30 happens at 18:30 your time.",
  'reminders.maxPersonal': 'How many reminders each member can have waiting.',
  'reminders.maxTeam': 'How many team reminders (that ping roles) the server can have waiting.',
  // roleplay
  'roleplay.pictures': 'Shows a GIF with roleplay actions such as /hug.',
  'roleplay.useTenor': 'Uses GIFs from Tenor when the person running the bot has set Tenor up.',
  'roleplay.gifStyle': 'The kind of GIFs shown. Anime, animals and cartoon need a supporter license.',
  'roleplay.pingTarget': 'Mentions the member who receives the action.',
  // roles
  'roles.gameRoleRemove': 'Takes a game role away when the member stops playing that game.',
  // stats and inactive members
  'stats.trackVoice': 'Counts time spent in voice channels in activity stats.',
  'stats.ignoredChannels': 'Channels or categories left out of activity stats.',
  'stats.recapChannel': 'Where the weekly activity recap is posted. Leave empty for none.',
  'stats.inactiveDays': 'Members with no messages or voice time for this long are listed as inactive.',
  'stats.inactiveExemptRoles': 'Members with these roles are never listed as inactive (staff, supporters).',
  'stats.inactiveGhostDays':
    'Members who never sent a single message are listed after this many days. Set 0 to use the number above.',
  'stats.inactiveProtectMessages':
    'Members who have sent at least this many messages in total get twice as long before they are listed. Set 0 to turn off.',
  'stats.inactiveUnverifiedDays':
    'Members who still have not verified this many days after joining are listed. Set 0 to turn off.',
  'stats.inactiveAuto':
    'Once a month, removes quiet members by itself. It only removes people who already got the "we miss you" message, never staff or kept members.',
  'stats.inactiveAutoMax': 'The most members the monthly review can remove by itself, as a safety limit.',
  'stats.inactiveGrace': 'How many days after the "we miss you" message someone gets before they can be removed.',
  'stats.inactiveWarn': 'Sends quiet members a friendly "we miss you" message a week before the monthly review.',
  'stats.inactiveWarnText': 'The words of that message. {server} is the server name and {days} the number of days.',
  'stats.reviewChannel': 'A staff channel where the monthly review is posted for staff to check.',
  'stats.inactiveDm': 'Sends a message to members before they are removed for being inactive.',
  'stats.inactiveDmText': 'The words of that message. {server} is the server name and {days} the number of days.',
  'stats.timezoneOffset':
    "Your server's time zone compared to UTC, in hours. Decides when a day and a week start in stats.",
  // custom commands
  'tags.prefixes': 'Characters that start a custom command, such as ? for ?rules. Add one at a time.',
  // temporary voice
  'tempvoice.nameTemplate': 'The name of new rooms. {user} is the member who made it, {n} a number.',
  'tempvoice.defaultLimit': 'How many people can join a new room. Set 0 for no limit.',
  'tempvoice.maxRooms': 'The most temporary rooms at once.',
  'tempvoice.emptyDelaySeconds': 'An empty room is deleted after this many seconds.',
  'tempvoice.eventGraceSeconds':
    'For event hubs: how long a new team room waits for its team to arrive before it is removed.',
  'tempvoice.ownerLeaves':
    'When the owner leaves: hand the room to whoever has been there longest, or wait for someone to use /room claim.',
  // tickets
  'support.ticketCategory': 'The category new ticket channels are made in.',
  'support.staffRole': 'The role that can see and answer tickets.',
  'support.logChannel':
    'Where transcripts and close notes go. Keep it staff-only: transcripts can hold private details.',
  'support.watchChannel': 'A staff-only channel for watch-log flags. Leave empty to use the ticket log.',
  'support.maxOpenPerUser': 'How many tickets one member can have open at once.',
  'support.autoCloseHours': 'Closes a ticket by itself after this long with no messages. Set 0 to never auto-close.',
  'support.hiddenCategories':
    'Tick the kinds of ticket members should not see on the ticket panel. Staff can also do this with /staff ticket buttons.',
  'support.reportReasons': 'The reasons members pick from when they report someone. Leave empty for the usual list.',
  'support.panelStyle': 'One "Make a ticket" button with a menu, or a separate button for each kind of ticket.',
  'support.hiddenStaffButtons': 'Tick the buttons to leave out inside open tickets. The Close button always stays.',
  'support.watchRetentionDays': 'How long watch-log entries are kept. Set 0 to keep them forever.',
  'support.unfoundedRetentionDays':
    'Entries staff marked unfounded are deleted after this many days. Set 0 to use the number above.',
  'support.transcriptFormat': 'Transcripts as a plain text file or a web page that looks like the chat.',
  'support.dmTranscript': 'Sends the member a copy of their ticket when it closes.',
  'support.askRating': 'Asks the member to rate the help they got, 1 to 5 stars, when staff close their ticket.',
  'support.deleteDelaySeconds': 'A deleted ticket channel disappears after this many seconds.',
  'support.savedReplies':
    'Answers staff send often, one per line as Name | message. Staff pick them from the Reply button in tickets or Saved reply in modmail. {user} becomes a mention of the member.',
  'support.replyShowsName': 'Replies sent with the Reply button show who sent them. Off, they are signed Staff.',
  'support.staffPingMinutes':
    'When a member has waited this long for a staff answer in a ticket, the staff role is pinged once. 0 never pings.',
  'support.archiveTickets': 'Keeps every ticket message and file in an archive on the computer running the bot.',
  // time zones
  'timezones.showInProfile': "Shows each member's local time in /time lists.",
  // text to speech
  'voice.ttsProvider':
    "Which voices read messages aloud. Natural voices sound like a real person and run on the bot's computer. Auto uses natural voices, with Windows or Google voices as a backup.",
  'voice.ttsVoice':
    'The Windows voice to use. Run /tts voices in Discord to see the names. Leave empty for the default.',
  'voice.ttsLanguage': 'The language Google voices speak.',
  'voice.ttsRate': 'How fast Windows voices speak, from -10 (slow) to 10 (fast).',
  'voice.ttsVolume': 'How loud speech is.',
  'voice.naturalVoice':
    'The voice used for members who have not picked their own with /tts voice. Natural voices download once, the first time they are used.',
  'voice.readVoiceChat': 'Messages typed in the text chat of the voice channel the bot is in are read aloud.',
  'voice.announceJoins': 'The bot says the name of anyone who joins or leaves its voice channel.',
  'voice.pronounce': 'Teach the bot how to say words, one per line, like: gg = good game.',
  'voice.blockedWords': 'Words the bot skips instead of saying out loud.',
  'voice.ttsSlow': 'Google voices speak slowly.',
  'voice.ttsEcho': 'Posts what is being read aloud in chat as well.',
  'voice.noMicChannel':
    'Messages typed in this channel are read aloud in voice, for members without a microphone. Leave empty to turn off.',
  'voice.noMicAnnounceName': 'Says who wrote each message before reading it.',
  'voice.noMicRequireVoice': "Only reads messages from members who are in the bot's voice channel.",
  'voice.noMicSkipPrefixes':
    'Messages that start with one of these are not read, so bot commands stay silent. Separate them with spaces.',
  'voice.maxChars': 'Longer messages are cut off after this many characters.',
  'voice.userCooldownSeconds': 'How long a member waits between messages read aloud.',
  'voice.autoLeaveMinutes': 'The bot leaves voice after this long with nothing to say.',
  // highlights
  'utility.highlights': 'Members can pick words, and get a private message when someone says one of them.',
  // welcome
  'member-management.welcomeExtra':
    "Extra welcome messages, one per line. Each new member gets one of these or the main message, picked at random, so it doesn't feel copy-pasted.",
  'member-management.welcomeDm':
    'A private message every new member gets from the bot. Good for rules, links and how to get started. Leave empty for no DM.',
  'member-management.checklistRole':
    'Turns on a getting-started list in the welcome DM: verify, pick roles from a role menu and introduce yourself (only the ones this server has set up). Members who finish all of them get this role.',
  'member-management.welcomeEnabled': 'Posts a message when someone joins the server.',
  'member-management.welcomeChannel': 'Where welcome messages are posted.',
  'member-management.welcomeMessage':
    'The welcome words. {user} mentions the member, {username} is their name, {server} the server, {count} the member count.',
  'member-management.restoreRoles':
    'Gives members their roles back if they leave and rejoin. Staff roles are never given back this way.',
  'member-management.restoreRolesDays': 'How long the bot remembers roles for members who left.',
  'member-management.goodbyeEnabled': 'Posts a message when someone leaves.',
  'member-management.goodbyeChannel': 'Where goodbye messages are posted.',
  'member-management.goodbyeMessage':
    'The goodbye words. {username} is their name, {server} the server, {count} the member count.',
  'member-management.welcomeLook':
    "Plain words (with your picture if you added one), or a card: one picture with the member's name on it.",
  'member-management.welcomeCardTitle': 'The big words on the welcome card.',
  'member-management.welcomeCardLine': 'The smaller line under them.',
  'member-management.welcomeCardAccent': 'The color of the ring around the profile picture and the bar on the card.',
  'member-management.welcomeCardTheme':
    'The colors behind the profile picture when you have not added your own picture.',
  'member-management.goodbyeLook': "Plain words, or a card with the member's name on it.",
  'member-management.goodbyeCardTitle': 'The big words on the goodbye card.',
  'member-management.goodbyeCardLine': 'The smaller line under them.',
  'member-management.goodbyeCardAccent': 'The color of the ring and bar on the goodbye card.',
  'member-management.goodbyeCardTheme': 'The colors behind the profile picture on the goodbye card.',
  'member-management.welcomeImage':
    'The picture used with welcome messages. Set it on the Images page or with /greeting image.',
  'member-management.goodbyeImage':
    'The picture used with goodbye messages. Set it on the Images page or with /greeting image.',
  'member-management.welcomeMorePictures':
    'Gallery pictures to pick from at random for each welcome, along with the main picture. Pick them in the welcome designer.',
  'member-management.goodbyeMorePictures':
    'Gallery pictures to pick from at random for each goodbye, along with the main picture. Pick them in the welcome designer.',
  'member-management.verificationRole':
    'The role members get after they verify. Give this role access to your channels.',
  'member-management.unverifiedRole':
    'A role new members hold until they verify, for example to only see the rules channel.',
  'member-management.verifyCaptcha': 'Members type a code from a picture to verify. Stops most bot accounts.',
  'member-management.verifyMessage': 'The words on the verification panel above the button.',
  'member-management.verifyChannel': 'The channel that holds the verification panel.',
  'member-management.profilesEnabled': 'Lets members make their own role with a custom name and color.',
  'member-management.profileAllowName': 'Members may choose the name of their profile role.',
  'member-management.profileAllowColor': 'Members may choose the color of their profile role.',
  'member-management.profileHoist': 'Shows members with a profile role in their own group in the member list.',
  'member-management.profileAllowedColors':
    'Colors members may pick from, as codes like #ff7a59. Leave empty to allow any color.',
  'member-management.profileAnchorRole':
    'Profile roles are placed just below this role, so they never sit above staff.',
  'member-management.introChannel': 'A channel where members post introductions.',
  'member-management.birthdayChannel': 'Where birthday messages are posted.',
  'member-management.birthdayRole': 'A role the birthday person holds for their birthday.',
  'member-management.birthdayMessage': 'The birthday words. {user} mentions the member.',
  'member-management.timezoneOffset':
    "Your server's time zone compared to UTC, in hours, so birthdays start at your midnight.",
  'member-management.afkEnabled': 'Members can set an away message that is shown when someone mentions them.',
  'member-management.afkVoice':
    "What happens when someone uses /afk while in a voice channel. Moving uses the server's AFK channel, or makes a short-lived one and removes it after. They come back as soon as they send a message.",
};
