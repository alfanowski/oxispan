# 3. Send changes, not trees

**Status:** accepted, December 2026

## Context

The core has to tell the renderer what changed. It can describe the whole page again and
let someone compare, or know what changed in the first place.

Comparing is simpler to write, but costs in proportion to the page, not to the change,
and a page crosses the boundary whole every time.

## Decision

State is made of signals, and each property follows the signals it reads. A turn of the
core produces one batch with only what changed.

Lists are the exception. Their items are plain values, so they are matched by key and
compared. Rows are flat, which keeps that comparison trivial.

## Costs

- Order now matters: a lost batch corrupts the screen. Batches are numbered so that it is
  noticed.
- Reading a signal in the wrong place follows too much or too little. The API keeps rows
  as plain values to avoid the most common case.
- Changing a list still walks all of it. See [Lists](../spec/state-and-threads.md#lists).

## What would change our mind

Measurements on a device where describing a whole page again is as fast in practice.
