# 1. Describe meaning, with a closed vocabulary

**Status:** accepted, December 2026

## Context

A cross-platform framework can share rectangles or it can share meanings.

Sharing rectangles gives freedom, and asks for a layout engine, a text engine, and an
imitation of every system component, chased again at every OS release. Flutter does this
with a large team.

Sharing meanings gives up that freedom. In return, the system does most of the work, and
a new OS design arrives by itself.

## Decision

Pages are described with a small, closed set of components. One is admitted only if iOS
and Android each already have their own.

Every pixel, touch and movement comes from a component whose look and behaviour Apple or Google decided. Oxispan chooses it, fills it, listens to it and places it.

## Costs

- Interfaces built around custom layouts do not fit, and are told so.
- An app does not look identical on the two systems. That is the point, but some teams
  want the opposite.
- UIKit is imperative and Compose declarative, so the two renderers share a protocol and
  nothing else.

## What would change our mind

If a realistic app needs custom components for a large part of its ordinary screens, the
vocabulary is the wrong size.
