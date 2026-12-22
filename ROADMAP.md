# Roadmap

Ideas and plans, not promises. What ships depends on time, on a clear problem to solve, and on whether it
fits an app that stays small. Last updated: 22 December 2026.

## Now: 5.0

5.0 is in beta. It brings weather, meetings, reminders and countdowns to the menu bar, automation rules,
webhooks, energy profiles and a plugin store. The [changelog](CHANGELOG.md) has every
change, the [releases page](https://github.com/top-frame/top-frame/releases) has the beta. The stable
version is 2.9.

Before 5.0 becomes the stable version:

- No known bug that loses settings, blocks sleep or hides icons for good.
- Every setting does what it says, on a clean Mac and after an update from 2.9.
- Idle memory and processor use measured and published in [docs/RAM.md](docs/RAM.md).

## Next

- **Sign and notarize the app** ([#262](https://github.com/top-frame/top-frame/issues/262)). No more "damaged"
  message. This needs a paid Apple developer account. It also lets macOS manage the power helper without a
  password dialog ([#263](https://github.com/top-frame/top-frame/issues/263)); the code for that is in place.
- **Hidden icons per display** ([#265](https://github.com/top-frame/top-frame/issues/265)). Readings per display
  are in 5.0.
- **Hide icons while the screen is shared** ([#511](https://github.com/top-frame/top-frame/issues/511)).
- **Accessibility** ([#264](https://github.com/top-frame/top-frame/issues/264)). Finish the VoiceOver and keyboard
  pass.
- **Try the Windows and Linux builds by hand.** So far only automated checks run them. Screenshots from real
  desktops are welcome ([#632](https://github.com/top-frame/top-frame/issues/632)).

## Later: Top Frame 2

A set of [concept drawings](docs/TOP-FRAME-2.md) shows where the app could go: questions in plain words,
replaying what happened, automations written as a sentence. Four of them are
[playable on the website](https://top-frame.github.io/top-frame/top-frame-2/) with made-up data. None of it is built
into the app.

## Not planned

Fan control · accounts, cloud, subscriptions, telemetry · remote dashboard · kernel extensions or more
background services · a Mac App Store version (it does not allow the private interface that hides icons).

## How we decide

- One small process at idle, no browser until a window is open.
- Works offline, data stays on the Mac, off until you turn it on.
- One clear switch rather than a page of options.

## Suggest something

- A clear idea: [open a feature request](https://github.com/top-frame/top-frame/issues/new?template=feature_request.yml).
  The form asks for the problem first, which matters most.
- Thinking aloud: [start a discussion](https://github.com/top-frame/top-frame/discussions).
- Already listed in the [issues](https://github.com/top-frame/top-frame/issues)? A 👍 there helps us choose.
- Want to build it? See [CONTRIBUTING.md](CONTRIBUTING.md).
