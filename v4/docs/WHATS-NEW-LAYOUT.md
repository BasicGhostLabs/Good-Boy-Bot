# What's new: the layout every update follows

The app's What's new page and the GitHub release notes both come from `v4/CHANGELOG.md`. Write each update in the layout below, and the page shows it as a colorful banner, one card for each new feature, and a folded list of smaller fixes.

## The layout

```md
## 4.6.0
<!-- name: The Spring Update -->
<!-- tagline: One sentence on what this update is about. -->
<!-- color: #f5b83d -->
<!-- members -->
A short, friendly opening line for members. Here's what's new:

- **Feature:** one line on what members can do now.
<!-- /members -->

**🚨 Feature name.** One plain sentence on what it does for people, and where to find it.
![What it looks like](whatsnew/feature-name.png)

**🎵 Another feature.** One plain sentence.

### A topic (optional)

**🔍 A feature in that topic.** One plain sentence.

### Smaller fixes

- One line for each fix.
```

## The rules

1. **The heading is the version number alone**, such as `## 4.6.0`. The update's name goes in the `name` line instead, so the version tools keep working.
2. **The name and tagline are optional, but big updates should have them.** The name is the banner's title (for example "The New Year's Update"). The tagline is one sentence under it. Without a name, the banner says "Good Boy 4.6.0".
3. **One card for each new feature.** A card is a paragraph that starts with a bold title ending in a period. Put one emoji at the start of the title; it becomes the card's icon. If you leave it out, the page picks one from the words in the title.
4. **Keep each card to one or two plain sentences.** Say what people can do now, not how it was built. Use words people know ("time out", "role", "channel"), and put commands in backticks, like `/security check`.
5. **A picture is optional.** Put `![description](path)` on the line straight after the card it belongs to. Use a screenshot or a short animated picture, about 1200 pixels wide.
6. **Topics are optional.** A `### Topic` line starts a new row of cards with that heading, such as "The dashboard" or "Music". Use them when an update has more than about six cards.
7. **Small fixes go last, folded away**, under `### Smaller fixes` as a list with one line each.
8. **The `color` line is optional.** It changes the banner's glow color. Leave it out to use Good Boy gold.
9. **The members part is the Discord post for members.** It sits between the members markers and isn't shown on the What's new page. Write a friendly opening line, then a short list of what members can do now. Leave out staff-only things (security, settings, the dashboard): the admin channel gets every feature card on its own. Bot news posts carry no emoji, so don't rely on them.
10. **Write properly.** Use full sentences, capital letters, correct punctuation and American spelling everywhere, the members post included.

## Example

```md
## 4.5.0
<!-- name: The New Year's Update -->
<!-- tagline: Safer servers, an easier dashboard and a lot more to play with. -->

**🚨 Hacked accounts are stopped.** When an account starts posting the same scam everywhere, Good Boy removes the posts and locks it until staff check.

**🛡️ Security check-up.** `/security check` scores your server out of 100 and fixes most problems with one button.

### The dashboard

**🧭 Easy setup for every module.** Each module shows only the few settings it needs, as steps that tick off. Everything else is under Advanced settings.

### Smaller fixes

- Light colors no longer leave the side menu dark.
```
