# 2. No graphic parameters

**Status:** accepted, December 2026

## Context

Semantic frameworks rarely fail at once. They drift: a little space here, one colour
there, and after a year the pages describe rectangles again, with worse tools.

Loosening a rule later is easy. Tightening it breaks every app that used the exception.

## Decision

No component takes a colour, font, size, spacing, alignment or position. There is no
escape hatch, and pages have no "if iOS" either.

A request for one is answered with a new meaning or with a custom component.

## Costs

- Some reasonable requests are refused, or wait for the right word to be found.
- A brand has only an accent colour, icons and its custom components to show itself.

## What would change our mind

The same request, from several unrelated apps, that neither a new meaning nor a custom
component can answer.
