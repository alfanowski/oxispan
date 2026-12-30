# 7. Every native component

**Status:** accepted, December 2026. Replaces the admission rule of
[decision 1](0001-semantic-vocabulary.md).

## Context

A component was admitted only if iOS and Android each had their own. That kept the vocabulary
small, and left out much of what makes a phone app feel complete: a colour well, a carousel, a
document scanner. An app that needs one would leave Oxispan for it.

## Decision

The vocabulary covers every component either system offers to an app's pages. The
[catalogue](../catalog/README.md) gives each native name a place, and is checked against the
SDKs.

- Native components that mean the same share one word.
- When only one system has a component, its word asks what to show on the other. Leaving that
  out does not compile. The answer may be another component, or nothing, said on purpose.

The vocabulary stays closed, and [decision 2](0002-no-graphic-parameters.md) stands: more words,
still no graphic parameters.

## Costs

- Three times the vocabulary, twice in each renderer, and more at every OS release.
- "One description, two systems" is no longer true of every word. Those that differ say so.
- Finding the right word takes longer.

## What would change our mind

Words that no app uses. After the first real apps, a word nobody needed goes back to being a
custom component.
