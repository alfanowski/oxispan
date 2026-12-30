# 10. Oxispan draws nothing

**Status:** accepted, December 2026. Replaces the chart clause of
[decision 9](0009-one-declaration.md).

## Context

Oxispan is a bridge to the components that iOS and Android already draw, scroll and animate. A
chart is not one of them: neither UIKit nor Compose has one, and shipping a chart of our own
meant the framework owned pixels, touches and a drawing, which is what it is not for. An app
that needs one can write it as a [custom component](../spec/custom-components.md), where
[decision 5](0005-custom-components.md) keeps the mathematics in Rust and the drawing native.
The chart of [`examples/theatre`](../../examples/theatre) does that.

## Decision

Every pixel, touch and movement comes from a component whose look and behaviour Apple or Google decided. Oxispan chooses it, fills it, listens to it and places it.

The chart leaves the framework and becomes a custom component of the example, beside the
seating plan. The renderer keeps only the general host for an app's components, including the
stage that holds one and the system surfaces some use, such as PencilKit. `tools/check`
refuses the names that draw or own a touch in the renderers' sources.

## Costs

- An app that wants a chart writes one in Rust, Swift and Kotlin, or takes one from an example.
- The renderer still hosts custom components, so their stage and their accessibility stay part
  of Oxispan even though none of its own components need them.
- A list of forbidden names checks spelling, not intent: a drawing under another name is
  caught in review, not by the script.

## What would change our mind

If both systems offer a chart as a component of their own pages, charts become a word of the
vocabulary like any other system component. If apps cannot express their components through the
contract, the contract changes; Oxispan still draws nothing.
