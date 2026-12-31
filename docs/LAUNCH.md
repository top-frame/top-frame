# Launch kit

Top Frame is free and open source, so a launch post is a project update, not an ad. This file
holds the facts, the channel rules we could verify, and copy that is ready to paste.

**Who may post.** Only an account the project owns and has authorized. If a channel has no
official account, the draft stays here and the owner posts it. Never post from a personal
account, a newly created duplicate, or an agency account. Some channels only have individual
accounts; in that case the owner decides and posts, and an agent does not.

**Affiliation.** Every post says who is posting. Use this line or a close variant:

> Disclosure: I maintain Top Frame. It is free and open source (GPL-3.0), with no account and no telemetry.

**Last verified:** 2026-12-22, against `v2.9.1` and the 5.0 beta. **5.0 release:** 24 December 2026. Re-check the facts before every
launch; the numbers and OS requirements move.

---

## 1. Verified facts

| Fact | Value | Source |
| --- | --- | --- |
| What it is | A free, open-source macOS menu bar app: hide menu bar icons, monitor CPU, GPU, memory, disk, network, Wi-Fi, battery and temperatures, ping and DNS, keep the Mac awake, limit the charge and shut down when you close the lid | README |
| License | GPL-3.0-or-later | `LICENSE`, README badge |
| Current version | [Latest stable](https://github.com/top-frame/top-frame/releases/latest) | GitHub releases |
| Memory | As low as 12 MB RAM at idle for the macOS menu bar process with just the CPU item and the dashboard closed | `docs/RAM.md` |
| CPU | About 0.35% of one core over 12 hours of everyday use (5.0 beta, one Mac) | `docs/RAM.md` |
| macOS | Monitoring on macOS 12 and later; icon hiding on macOS 27, experimental, uses a private API | README, FAQ |
| Build | Universal (arm64 and x86_64); release builds tested on arm64 only | README FAQ |
| Signing | Ad-hoc signed, not notarized. Homebrew and the install script clear the quarantine; a raw DMG needs one `xattr` command | README, Install |
| Privacy | No account, no telemetry. Outbound requests are listed in the README | README |
| Platforms | macOS first; Windows and Linux preview builds with a smaller feature set | `docs/PLATFORMS.md` |
| Links | Repo: https://github.com/top-frame/top-frame · Site: https://top-frame.github.io/top-frame/ · Releases: https://github.com/top-frame/top-frame/releases | README |

**What is new in 5.0.** Weather, meetings, reminders and countdowns in the menu bar, automation rules, webhooks,
energy profiles and 35 plugins with a store.

**Positioning line, short:**

> Top Frame is a free, open-source macOS menu bar app: hide icons (macOS 27), see every stat, ping
> and DNS, keep the Mac awake. No account, no telemetry.

**Positioning line, long:**

> Top Frame is a free, open-source macOS menu bar app that hides menu bar icons on macOS 27
> (experimental), monitors CPU, GPU, memory, disk, network, Wi-Fi, battery and temperatures, pings
> hosts and measures DNS, keeps the Mac awake, limits the charge and can shut down when you close the lid. It is
> GPL-3.0 and needs no account or telemetry.

---

## 2. Channel rules and requirements

| Channel | Posting URL | Rule status | What we know | Account | Who posts |
| --- | --- | --- | --- | --- | --- |
| Hacker News, Show HN | https://news.ycombinator.com/submit | Verified 2026-12-16, guidelines re-read 2026-12-25 | **The guidelines now say not to put generated text in HN posts, and not to post generated or AI-edited comments. The owner writes the text and every reply in their own words.** "Show HN is for something you've made that other people can play with." The project must be yours, you must be around to discuss it, it must be tryable without signups, and you must not ask for upvotes or comments. | HN account | Owner |
| Product Hunt | https://www.producthunt.com/launch | Not verified here | Read the current launch rules and maker guidance before scheduling. Scheduling, hunter and gallery rules change. | Product Hunt account | Owner |
| Reddit | The subreddit's own submit page | Not verified here | Rules vary by subreddit and change. Read the sidebar, wiki and pinned thread first. If the sub requires account age, karma, flair or a monthly thread, meet it or skip the sub. Some subs ban app promotion entirely. | Reddit account that meets the sub's rules | Owner |
| r/opensource | Skip | Reported 2026-10-24 by [PPC Land](https://ppc.land/r-opensource-bans-ai-built-projects-for-its-98-000-weekly-visitors/) | Bans projects that use AI or are made with it, and asks for a year of maintenance. Top Frame is younger than that and has commits by a coding agent. | None | Nobody |
| X | https://x.com/compose/post | Platform rules apply | One post from the project account. No automated cross-posting, no tagging media accounts to borrow reach. | Project X account | Owner |
| Bluesky | https://bsky.app/ | Platform rules apply | Same as X: one post, no tag spam. | Project Bluesky account | Owner |
| Newsletters | The publication's published tips address | Publication-specific | Only where the publication publishes a tips address and says it accepts pitches. One email, no list, no follow-up unless they reply. | Project email | Owner |

**Start with Show HN.** It is the only community in this table whose rules expressly welcome a
project launch, and the audience fits a Rust and Tauri developer tool. The other channels are
useful only after the owner has confirmed the account and the current rules.

If a channel has no official project account, stop. Do not create one to get around a limit, and
do not hand the copy to a personal account. The owner-only steps are in section 7.

---

## 3. Before you post

- [ ] Confirm the version, memory numbers and macOS requirements against the latest release. Update the copy if they moved.
- [ ] Check the repo description, topics, homepage and social preview are current before you send traffic to it.
- [ ] Have current screenshots ready. Run `node web/shots.cjs` and use the images in `web/static/shots`, not old exports.
- [ ] Run the install path on a clean Mac: Homebrew first, then the curl script. Check the DMG note only if you link the DMG.
- [ ] Read the channel's current rules and pinned thread. Note the date you checked.
- [ ] Use the official account. Do not create a new account to get around age or karma limits.
- [ ] One post per channel, one link to GitHub, no tracking parameters or shorteners.
- [ ] Do not ask for stars, upvotes or comments. Do not tag media accounts, influencers or large accounts.
- [ ] Be present for at least three hours after posting. Answer questions with numbers and links.
- [ ] If a moderator removes the post, ask once why. Do not repost it.

---

## 4. Ready-to-paste copy (5.0 launch, 24 December 2026)

Post only after 5.0 is the latest release on GitHub. Every post says who is posting.

### Show HN

**Where:** https://news.ycombinator.com/submit
**Do not paste the text below.** Hacker News does not accept generated text. Use it as a list of facts and write the post yourself.
**Title:**

```
Show HN: Top Frame 5.0, a free open-source macOS menu bar app in Rust
```

**URL:** `https://github.com/top-frame/top-frame`

**Text:**

```
I maintain Top Frame. It is a free, open-source (GPL-3.0) macOS menu bar app. 5.0 came out on 24 December 2026.

The problem: a crowded menu bar, and several apps just to see CPU, memory and network, ping a host, keep the Mac awake and limit the charge. Top Frame does those jobs in one small app.

What is new in 5.0: weather, meetings and reminders in the menu bar, automation rules, webhooks, energy profiles and 35 plugins. Everything is opt-in: nothing starts sampling, notifying or sending until you switch it on.

The technical part: two processes. The menu bar process is Rust with native AppKit status items, and it never creates a web view. The dashboard is a Tauri window in a second process that exits when you close it. On one Mac (M3 Max, macOS 27.3), the 5.1.14 menu bar process used as little as 12 MB of RAM at idle with just the CPU item and the dashboard closed. docs/RAM.md has the method and the commands, so you can check it.

Two limits. Hiding icons needs macOS 27 and uses a private Apple interface, so it is experimental and a macOS update can break it. The app is ad-hoc signed, not notarized, so Homebrew or the install script clears the quarantine. Monitoring works on macOS 12 and later.

Disclosure: I maintain it. No account, no telemetry. I would like feedback on the memory numbers, the private interface, and anything that breaks on your Mac.
```

**Notes:** Show HN asks for something people can try, so the repository is the link. Be around for at least three hours. Do not ask for upvotes. Do not post on the same day as Product Hunt.

### Product Hunt

**Where:** https://www.producthunt.com/launch. Read the current launch rules before you book a date.
**Tagline (40 characters):**

```
The free, open-source macOS menu bar app
```

**Description:**

```
Top Frame 5.0 adds weather, meetings and reminders to the Mac menu bar, automation rules and 35 plugins. It also does icon hiding (macOS 27, experimental), CPU, GPU, memory, network, ping, keep-awake and a charge limit. GPL-3.0, no account, no telemetry.
```

**First comment, post right after launch:**

```
Hi Product Hunt. I maintain Top Frame. 5.0 is the big update: weather, meetings and reminders in the menu bar, automation rules, and 35 plugins with a store.

It is free and open source (GPL-3.0). No account, no telemetry, no subscription. The menu bar part is native Rust and AppKit with no web view, so it stays small. Ask me anything about it, and I will answer every comment.
```

**Notes:** Do not run Product Hunt and Show HN on the same day. Do not ask for upvotes. Reply to every comment.

### r/macapps

Read the subreddit's current rules and its pinned thread first. If the rules do not allow app promotion, or they need account age, karma or a monthly thread you do not meet, skip it. Attach a current 5.0 screenshot.

```
Title: Top Frame 5.0: free, open-source menu bar app for stats, icons, keep-awake and charge limit

Body:
Disclosure: I maintain Top Frame.

Problem: a crowded menu bar, and several apps just to see stats, ping, keep the Mac awake and limit charging.

What it does: hides icons on macOS 27 (experimental), shows CPU, GPU, memory, disk, network, battery and temperatures, ping and DNS, keeps the Mac awake, and caps the battery charge. 5.0 adds weather, meetings and reminders in the menu bar, automation rules and 35 plugins.

Price: free. GPL-3.0, no account, no telemetry.

Link: https://github.com/top-frame/top-frame
```

### Four-post thread: X, Bluesky and Mastodon

**Where:** https://x.com/compose/post, https://bsky.app/, or the project's Mastodon account. Use the project account only.
**Use:** post the four posts as one thread. The first post leads with the problem and includes the disclosure. Post 5.0 copy on 24 December, after the release is live.

**Post 1 of 4**

```
A crowded Mac menu bar often means several apps: one for stats, one for ping, one to keep the Mac awake, one for the battery. I maintain Top Frame, which does those jobs in one small app. Free, open source, no account, no telemetry. https://github.com/top-frame/top-frame
```

**Post 2 of 4**

```
5.0 is the big update, out since 24 December 2026. It adds weather, meetings and reminders in the menu bar, automation rules, webhooks, energy profiles and 35 plugins.
```

**Post 3 of 4**

```
The menu bar process has no web view. The dashboard is a second process that exits when you close it. With a minimal layout and the dashboard closed, the menu bar process can use as little as 12 MB of RAM at idle. docs/RAM.md has the method and the commands.
```

**Post 4 of 4**

```
Hiding icons needs macOS 27 and uses a private Apple interface, so it is experimental. Quitting Top Frame brings every icon back. A short film about 5.0 is on the release page: https://top-frame.github.io/top-frame/whats-new-5/#watch
```

**Notes:** One thread, one account. No tags of media accounts, influencers or large accounts. No automatic cross-posting.

### Newsletter pitch

**Where:** the publication's published tips address only. One email, no list, no follow-up unless they reply.

```
Subject: Top Frame 5.0, a free open-source macOS menu bar app

Hi [name],

I maintain Top Frame, a free and open-source macOS menu bar app. 5.0 came out on 24 December 2026. It adds weather, meetings and reminders in the menu bar, automation rules and 35 plugins, on top of icon hiding (macOS 27, experimental), monitoring, ping and DNS, keep-awake and a charge limit. GPL-3.0, no account, no telemetry.

The technical angle, if it fits: the menu bar process is Rust with native AppKit and no web view, and the dashboard is a second process that exits when closed. The memory numbers and the method are in the repository.

Repo: https://github.com/top-frame/top-frame
Site: https://top-frame.github.io/top-frame/

If it fits a piece you are working on, I can send screenshots or a short demo. No obligation.

[Your name]
Maintainer, Top Frame
```

---

## 5. Evergreen listings

These are slower than a launch post and must follow each site's own rules. One entry per site, no
duplicate submissions, no paid placement.

- **Awesome lists** (`awesome-mac`, `awesome-macOS`, `awesome-rust`, `awesome-open-source`): open a
  pull request that follows the list's contribution guide. One line, factual description, no
  marketing paragraph.
- **AlternativeTo**: create the product page only if the site's rules allow it. List it as a free
  alternative to Bartender and iStat Menus, with the license and platform in the description.
- **MacUpdate**: same rules as AlternativeTo. Do not pay for a featured slot.
- **The website**: keep the existing pages current. Do not create duplicate landing pages for
  launch keywords.

### Submitted (2026-12-17, version 2.7.1)

| List | Status | Link |
| --- | --- | --- |
| awesome-mac | Already open since 2026-12-12; links updated to `top-frame/top-frame` | https://github.com/jaywcjlove/awesome-mac/pull/5856 |
| open-source-mac-os-apps | URL correction opened | https://github.com/serhii-londar/open-source-mac-os-apps/pull/3080 |
| awesome-macOS | Not opened: GitHub refused the pull request (the list currently accepts pull requests from collaborators only). The entry below is ready if that changes. | — |

Also open from earlier, links updated to `top-frame/top-frame` on 2026-12-17:
https://github.com/guyzyl/awesome-macos-apps/pull/78 and https://github.com/gendotnew/macos-apps/pull/363.

### Ready entries (prepared 2026-12-17)

Checked 2026-12-17 against each list's README and contribution guide. Star count at check time:
12. See the table above for what was submitted. Any PR opened from these entries uses the
project's authorized account, as stated at the top of this file.

**awesome-mac** (`jaywcjlove/awesome-mac`): ready

- Repo: https://github.com/jaywcjlove/awesome-mac
- Section: `### Menu Bar Tools`. Insert between `Today` and `Topnotchers`.
- Rules (`docs/CONTRIBUTING.md`): one PR per suggestion, title case, one-sentence description,
  alphabetical order within the section. Badges: `[![][OSS]]` links to the repo, `![][FREE]` for free.
- Uncertain: `![][NAT]` assumes the menu bar UI counts as a native app. The dashboard is a Tauri web
  view. Drop `![][NAT]` if the maintainers read it differently.
- PR title: `Add Top Frame to Menu Bar Tools`

```markdown
* [Top Frame](https://github.com/top-frame/top-frame) - Free menu bar app that hides menu bar icons (macOS 27, experimental), monitors CPU, GPU, memory, disk, network, Wi-Fi, battery and temperatures, pings hosts, checks DNS, and keeps the Mac awake. [![][OSS]](https://github.com/top-frame/top-frame) ![][FREE] ![][NAT]
```

**iCHAIT/awesome-macOS**: ready, but PRs need endorsement

- Repo: https://github.com/iCHAIT/awesome-macOS
- Section: `### Utilities`. Insert between `TextBar` and `Typeeto`.
- Rules (`.github/contributing.md`): capitalized titles, alphabetical order within the category,
  short descriptions ending with a full stop, primary link to the website and the OSS symbol
  linking to the source. The list has no Electron apps (Top Frame is Tauri, not Electron).
- The README says PRs are included only after they collect endorsement votes. Expect the PR to wait.
- PR title: `Add Top Frame to Utilities`

```markdown
- [Top Frame](https://top-frame.github.io/top-frame/) - Free menu bar app that hides icons on macOS 27 (experimental), monitors system stats, pings hosts, and keeps the Mac awake. [![Open-Source Software][OSS Icon]](https://github.com/top-frame/top-frame) ![Freeware][Freeware Icon]
```

**serhii-londar/open-source-mac-os-apps**: already listed, URL needs correcting

- Repo: https://github.com/serhii-londar/open-source-mac-os-apps
- Status: Top Frame is listed three times in `README.md` (Menubar, System and Utilities), pointing
  at `https://github.com/OLLAMA123/top-frame` and the `ollama123.github.io` site. The GitHub API
  resolves that repo to `top-frame/top-frame`, so the link works through a redirect, but it is
  not the canonical URL. No new entry.
- Rules (`CONTRIBUTING.md`): edit `applications.json`, not `README.md`. One app per PR. Keep the
  alphabetical order by `title`. Descriptions end with a full stop.
- Correction PR, if the owner wants it: change `repo_url` to `https://github.com/top-frame/top-frame`
  and `official_site` to `https://top-frame.github.io/top-frame/`.
- PR title: `Update Top Frame repository URL`

**rust-unofficial/awesome-rust**: blocked by rule

- Repo: https://github.com/rust-unofficial/awesome-rust
- Rule (`CONTRIBUTING.md`): accepted when `(stars > 50 | downloads > 2000)`. Top Frame has 12
  stars. A crates.io search for `top-frame` found no matching crate. No entry. Re-check when the
  repo passes 50 stars.

**tauri-apps/awesome-tauri**: no matching section

- Repo: https://github.com/tauri-apps/awesome-tauri
- The list has Guides and Tutorials, Articles, Templates, Plugins and Integrations. It has no app
  showcase. Top Frame is an app, not a template or plugin. No entry.

---

## 6. Do not

- Do not post from a personal account or create a duplicate account.
- Do not ask for upvotes, stars or comments.
- Do not tag media accounts, influencers or large accounts to borrow reach.
- Do not post the same text to several subreddits on the same day.
- Do not send DMs to strangers.
- Do not buy ads or engagement.
- Do not use link shorteners or tracking parameters.
- Do not launch before the install path works on a clean Mac.
- Do not argue with critics. Give the number and the link.

---

## 7. Owner-only steps

These need the owner's login, identity or judgement. An agent can prepare the copy and the URL;
it cannot complete these.

| Step | Why it is owner-only | Where |
| --- | --- | --- |
| Sign in to the authorized HN account and submit the Show HN | HN account, captcha and account standing | https://news.ycombinator.com/submit |
| Sign in to the authorized Reddit account and post | Account age, karma, flair and subreddit rules | The subreddit's submit page |
| Schedule a Product Hunt launch | Product Hunt account and launch date | https://www.producthunt.com/launch |
| Post from X or Bluesky | Project account and 2FA | https://x.com/compose/post, https://bsky.app/ |
| Send newsletter pitches | Project email address and the decision to pitch | The publication's tips address |

**Status, 2026-12-16:** no authorized project account has been confirmed for Show HN, Reddit,
Product Hunt, X or Bluesky. Nothing has been posted from this kit. The owner completes the steps
above, then updates this line.

Record the date, channel, URL and the version you posted. Do not put account details, tokens or
private analytics in this repo.

---

## 8. Measure

- Downloads: `curl -s https://api.github.com/repos/top-frame/top-frame/releases/latest` and read
  each asset's `download_count`.
- Stars, forks and watchers: the same API, or GitHub Insights.
- Referrers: GitHub Insights, Traffic. Owner-only.
- Keep a private log: date, channel, URL, version, downloads before and after, what you would do
  again. Do not commit the log.

---

## 9. Re-verify

Facts checked on 2026-12-22 against `v2.9.1` and the 5.0 beta. Before the next launch, check:

1. The latest release tag and `package.json` version.
2. `docs/RAM.md` for the current memory and CPU numbers.
3. The README install section for the current Homebrew and curl commands.
4. The macOS requirement for icon hiding and the private API note.
5. The channel's current rules and pinned thread.

If a number changed, change the copy before you post. If a channel's rules no longer allow the
post, skip the channel.

---

## Style rules

- No em dashes. The project style avoids them.
- Disclose that you maintain the project, every time.
- One link per post, to GitHub.
- Answer questions with facts: memory, macOS versions, the private API.
- Never spam the same text into several subs on the same day.
- Never ask for upvotes, stars or comments.
