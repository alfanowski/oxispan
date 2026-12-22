# 8. Asking the system for something

**Status:** accepted, December 2026

## Context

About twenty catalogue words are the same interaction: an action asks the system for something,
the system shows its own screen, and one answer comes back. Without a shared shape each would
add its own state, its own event and its own way of carrying files, and each would find its own
way to leak a file or crash on a missing usage description.

Linking PassKit, Contacts, EventKit and the rest also costs an app in App Store review even
when no page uses them. Most apps need only a few of those frameworks.

## Decision

One shape, `ask`, builds an ordinary `Action` with a child `Ask` node carrying a small typed
request. The request is a sealed `Request` trait with an associated `Answer` type; the outcome
is `Done`, `Cancelled` or `Refused(Denied | Unavailable | Failed)`. The renderer handles the
system screen completely and answers once with an `Answered` event; the app keeps no state
while it is open. The wire tags are `Kind::Ask = 60`, `PropKey::Request = 50` and event tag 30,
with closed, bounded request and answer payloads.

Files are copied by the renderer into a Ferrux directory inside the temporary directory and
arrive as paths with content type and original name, never as bytes in an event. The app owns a
file from the moment it receives it. The core deletes files of answers it cannot deliver (wrong
shape, removed page, gone runtime), and the renderer clears the directory at the next start.
The full rules are in [the system specification](../spec/system.md).

Before presenting, the renderer checks the needed usage description in `Info.plist`; a missing
one answers `Refused(Unavailable)` and logs the exact key instead of crashing. Requests that only
iOS has return `OnlyOn<Action>` so the page says what the other system shows. Collaboration,
shared albums, games, identity and music subscription are left out because they need objects of
the app's own.

The Swift package keeps the shape and registry in its core target. Each framework family is an
optional product that registers its presenters; without the product, its requests answer
`Refused(Unavailable)`, and its framework is never linked.

## Costs

- One more child node and event to decode, with bounds on every list and string.
- A renderer that wants an optional family must ship its product and call `install()`.
- Copying picked files costs disk and a cleanup pass at every launch.
- A wrong-shaped success payload becomes `Refused(Failed)` rather than a renderer bug the core
  can point at.

## What would change our mind

If apps mostly link most families anyway, the package split stops paying for itself. If system
screens start returning structured data beyond the five answer payloads, those payloads grow
instead of being smuggled through files.
