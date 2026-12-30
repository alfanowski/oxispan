# Roadmap

Each milestone answers one question, and can end the project. The targets are set
**before** measuring, so that the results cannot choose them.

There are no dates. A milestone is over when its question has an answer.

## 0. Foundations — done

*Can a page be described by meaning alone, and send only what changed?*

- [x] Wire protocol, with every message tested against truncation and corruption
- [x] Signals and effects
- [x] The first 21 components
- [x] The core thread, and work that comes back to it
- [x] A reference renderer that enforces the protocol

## 1. The hard screen

*Can it feel native where that is hardest?*

One app, on both systems, that does the things frameworks get wrong:

- a list of 10,000 rows that keeps changing while it scrolls;
- a field with autocorrection, dictation and composed input;
- a page with a back swipe abandoned half way;
- a sheet.

The same app is written twice more, by hand, in UIKit and in Compose. Then they are
compared on real phones, in release builds.

| Measure | Target |
| --- | --- |
| Frames missed while scrolling | No more than the hand-written app, within the noise between runs |
| Event to batch ready, 95th percentile | Under 1 ms |
| Cold start | Within 50 ms of the hand-written app |
| Typing, dictation, composed input | No observable difference |
| Interrupted back swipe | No observable difference |

**If it fails:** missed frames or different typing, once the cause is understood and has
no fix within this design, end the project or change its foundations. They are not
postponed.

Before starting, WaterUI and NativeKit get the same test. If one of them passes, helping
there may be a better use of the time.

## 2. A chart

*Is "Rust thinks, native draws" worth its boundary?*

The line chart of [the example](../examples/theatre) — a custom component of the app, not of
Oxispan: one line series, native axes and labels, scrubbing with a finger, a real audio
description, and data that updates live.

| Measure | Target |
| --- | --- |
| One geometry call from Swift, and from Kotlin through JNI | Under 50 µs, without allocating |
| Frames missed while scrubbing | No more than a fully native chart |
| VoiceOver and TalkBack | Every value can be reached and is spoken with its meaning |

**If it fails:** custom components become fully native, and the framework goes on without
this part.

## 3. A pleasure to use

*Would someone choose it?*

- The six words left in the [catalogue](catalog/README.md)
- Hot reload: the computer's side works; neither phone has connected to it yet
- Deep links, state restored after the system kills the app
- Errors that name the page and the component

The answer comes from building one complete, real app with it, and counting the custom
components it needed.

## 4. Public release

- Name and trademark check, since `oxispan` is already taken on crates.io
- Published crates, Swift package and Maven artifact
- A guide, and a policy for new OS versions
