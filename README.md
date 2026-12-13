<div align="center">

<img src="src/dashboard/public/good-boy-logo.png" alt="Good Boy logo" width="120">

# Good Boy

A Discord bot that does the jobs most servers use five or six bots for.

[Download](https://basicghostlabs.com/goodboy/download) · [Website](https://basicghostlabs.com) · [Support](https://basicghostlabs.com/contact#ticket)

</div>

Good Boy covers moderation, tickets, roles, levels, games, music, feeds and more. You turn on the modules you want,
per server, and manage them from Discord or from the dashboard that comes with the app. It runs on your own Windows PC
or Linux server, or we can host it for you.

The core bot is free. Supporter plans add extra perks, and hosting plans run the bot for you. Prices are on
[the website](https://basicghostlabs.com/goodboy/pricing).

## What it does

| Area | Includes |
|---|---|
| Moderation | Warn, timeout, kick and ban, case history, AutoMod filters (spam, scam links, invites, mass mentions), raid protection, logs |
| Members | Verification panels with an optional picture captcha, welcome and goodbye messages, profiles, birthdays, automatic roles |
| Tickets | Support panels, ticket types and forms, staff assignment, priorities, staff notes, transcripts, modmail |
| Roles | Role menus, reaction roles, timed roles, game roles, dashboard access for staff |
| Levels | Text, voice and reaction XP, level rewards, ranks, leaderboards, weekly recaps |
| Economy and games | Currency, daily rewards, shops, pets, fishing, arcade games, trivia, blackjack, slots |
| Critters and social | Collecting, trading and battling critters, family trees, marriage, roleplay actions, counting, word chain |
| Engagement | Giveaways, polls, suggestions, starboard, scheduled announcements, conversation prompts |
| Music and voice | Shared player and queue, radio, media links, text-to-speech, join-to-create voice rooms |
| Feeds | YouTube, Twitch, Kick, Reddit, RSS, GitHub and more |
| Utilities | Server stats, invite tracking, achievements, reminders, custom commands, sticky messages, highlights |
| Backups | Scheduled snapshots of your server setup, and restoring anything that went missing |

You can add your own art to the roleplay and critter features. See [docs/CUSTOM-ART.md](docs/CUSTOM-ART.md).

**Moving from another bot?** Good Boy can scan your server for settings left by bots like Carl-bot, YAGPDB, Statbot and
TTS Bot and help you set the same things up. See [docs/REPLACING-OTHER-BOTS.md](docs/REPLACING-OTHER-BOTS.md).

## Getting started

1. Download the Windows installer from [basicghostlabs.com/goodboy/download](https://basicghostlabs.com/goodboy/download).
2. Run it. The setup walks you through making a Discord application, adding the bot token and inviting the bot.
3. In Discord, run `/modules` to pick which features each server uses.
4. Open the dashboard from the app. You can also set up a secure link to use it from your phone or another computer.

## Where it runs

Good Boy is online only while the machine running it is on.

- **Windows:** the desktop app installs, starts and updates the bot.
- **Linux:** it also runs on Ubuntu, Debian and Raspberry Pi OS. See [docs/ALWAYS-ONLINE.md](docs/ALWAYS-ONLINE.md)
  and [docs/HOSTING.md](docs/HOSTING.md).
- **Hosted by us:** see [hosting](https://basicghostlabs.com/goodboy/hosting) for plans.

## Good to know

- The bot's role has to sit above any role you want it to manage, and it needs the permissions for the modules you
  turn on.
- Some features need Discord's privileged intents, which you switch on in the Discord Developer Portal.
- Some music and media sources need the bot owner to turn them on, and they depend on the provider.
- Discord asks bots in 100 or more servers to be verified.
- Keep the bot token secret. Anyone who has it controls your bot.
- Modules run with full access to the bot, so only install ones from people you trust.

## Your data

Each bot keeps its data on the machine it runs on. There is no shared Good Boy database. Features like ticket
transcripts, suggestions and moderation logs keep what they need to work, so tell your members what your server keeps.

## Building from source

Most people should use the installer from the website. If you want to build it yourself:

- The current app is the Rust code in [`v4/`](v4/). The older Node.js version is still in the repository root.
- [Releases](https://github.com/jamiechastain10-blip/Good-Boy-Bot/releases) also has the Windows installers.
- [docs/MODULES.md](docs/MODULES.md) explains how to write a module, and
  [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) how the pieces fit together.
- Changes for each version are in [v4/CHANGELOG.md](v4/CHANGELOG.md).

---

Good Boy is made by [Basic Ghost Labs](https://basicghostlabs.com). © 2026 Basic Ghost Labs. All rights reserved.
