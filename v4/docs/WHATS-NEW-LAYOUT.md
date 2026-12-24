# Update logs: the layout every update follows

Every update's notes live in `v4/CHANGELOG.md`. The same notes become the GitHub release notes, the app's What's new page and the bot's update posts in Discord, so write them once, in the layout below.

## The layout

```md
## 4.6.0
<!-- name: The Spring Update -->
<!-- tagline: One sentence on what this update is about. -->
<!-- members -->
A short, friendly opening line for members. Here's what's new for everyone.

### NEW STUFF
- One line on something members can do now.

### BALANCING
- Daily reward: 100 -> 150 coins
<!-- /members -->

### TICKETS
- The headline feature, in one or two plain sentences.
  - A detail, setting or exact number under it.
  - Another detail.

### OTHER NEW STUFF
- Added `/command`, which does this.
- Added a setting under Module, **Setting name**, that does this (off by default).

### BALANCING
- Fishing: rare fish chance 2% -> 3%
- Daily reward: 100 -> 150 coins

### CHANGES
- What works differently now, and how to get the old way back if there is one.

### FIXES
- Fixed what was broken, said the way people noticed it.
```

## The rules

1. **The heading is the version number alone**, such as `## 4.6.0`. Posts and release notes show it as the big heading. The update's name goes in the `name` line, so the version tools keep working.
2. **The name and tagline are optional, but big updates should have them.** The name follows the version ("Good Boy 4.6.0: The Spring Update"), and the tagline is one sentence under it.
3. **Sections are `###` headings in capital letters.** Put the headline feature first, under its own name (such as `### SECURITY` or `### TICKETS`). A big update can give each large area its own section. Then use these, in this order, leaving out any that are empty:
   - `### OTHER NEW STUFF` for every other new feature
   - `### BALANCING` for numbers that changed (payouts, chances, limits, timers)
   - `### CHANGES` for things that work differently now
   - `### FIXES` for things that were broken
4. **Each item is one bullet** (`- `), one or two plain sentences on what people can do now or what changed. Add details as sub-bullets indented by two spaces (`  - `). Don't go deeper than one level.
5. **Give exact numbers, with old and new as `old -> new`**, such as `Trivia: up to 2.1x -> up to 1.35x`. Name the setting and where it is when something can be changed.
6. **Be specific and complete, not promotional.** Every change people can notice goes in. Say what it does, not how it was built or how great it is.
7. **No emoji anywhere in the notes.** Bot posts carry none, and the What's new page doesn't need them.
8. **Write properly.** Full sentences, capital letters, correct punctuation and American spelling. Put commands in backticks, like `/security check`, and buttons and setting names in bold.
9. **The members part is the members' Discord post.** It sits between the members markers and uses the same layout: a friendly opening line, then short sections (usually NEW STUFF, BALANCING and FIXES) with only what members can see or do. Leave out staff-only things (security, settings, the dashboard). The admin channel gets the whole log.
10. **A picture is optional.** Put `![description](path)` on the line straight after the item it belongs to. The What's new page shows it; Discord posts and release notes leave it out.
11. **The `color` line is optional** (`<!-- color: #f5b83d -->`). It changes the What's new banner's glow. Leave it out to use Good Boy gold.

## How each place shows it

- **Admin channel in Discord:** the whole log, section by section, in as many posts as it takes. Long logs are split between sections, and a section too long for one post carries on in the next under "SECTION (continued)". The last post links to the full notes online.
- **Announcements channel:** the members part only, as one post.
- **GitHub release notes:** `# 4.6.0: The Spring Update`, the tagline, then every section as a `##` heading.
- **What's new page in the app:** a banner with the name and tagline, then each section with its bullets and details.

Older updates (4.4.2 and before) were written as bold-title paragraphs. They still show correctly everywhere: each paragraph is read as one item.
