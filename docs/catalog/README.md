# Catalogue

The goal is every component a phone already has. Not from memory: the names come from the
SDKs, and `tools/catalog` fails when one has no place here.

| | Native components | |
| --- | --- | --- |
| iOS | 124 | [Where each one goes](ios.md) |
| Android | 219 | [Where each one goes](android.md) |

They become **73 words**, because many are one meaning in several looks: Material 3 alone has
over twenty buttons, and all of them are an `Action`. The renderer picks the look from the role
and the place.

| | Words | |
| --- | --- | --- |
| In the core | 39 | Implemented and tested in Rust. See the [vocabulary](../spec/vocabulary.md) |
| To write, on both systems | 14 | Badge, editor, grid, map, pages, pay, progress, refresh, search, split, swipe actions, tip, video, web |
| To write, mostly iOS | 13 | Calendar, collaboration, color picker, drawing, font picker, games, identity, link preview, location button, music subscription, paste, shared album, stepper |
| To write, mostly Android | 7 | Carousel, date range, filters, notice, range slider, toggle action, tokens |

"In the core" does not mean on a phone: no renderer exists yet. A word that only one system has
follows [decision 7](../decisions/0007-every-native-component.md).
