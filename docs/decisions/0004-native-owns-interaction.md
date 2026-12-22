# 4. What the finger touches stays native

**Status:** accepted, December 2026

## Context

At 120 Hz a frame lasts 8.3 ms. An interaction that waits for another thread can miss it,
and people feel that at once, even if they cannot name it.

Text is worse. Autocorrection, dictation and composed input keep state inside the field,
and any write from outside can destroy it.

## Decision

The renderer owns scrolling, gestures, transitions, animations and the text being typed.
The core hears about them when they are over.

For text, every write carries the last edit the core had seen, and the renderer drops
writes that are out of date.

## Costs

- The core cannot react during a gesture. Effects tied to one belong in a custom
  component.
- For a moment the two sides can disagree. The protocol has to say who wins, every time.

## What would change our mind

Nothing foreseeable. This is what makes a native app feel native.
