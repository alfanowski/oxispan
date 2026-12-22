# Catalogue

The goal is every component a phone already has. Not from memory: the names come from the
SDKs, and `tools/catalog` fails when one has no place here.

| | Native components | |
| --- | --- | --- |
| iOS | 120 | [Where each one goes](ios.md) |
| Android | 219 | [Where each one goes](android.md) |

They become **73 words**, because many are one meaning in several looks: Material 3 alone has
over twenty buttons, and all of them are an `Action`. The renderer picks the look from the role
and the place.

| | Words | |
| --- | --- | --- |
| In the core | 21 | Implemented and tested in Rust. See the [vocabulary](../spec/vocabulary.md) |
| To write, on both systems | 27 | Badge, browser, camera, compose mail, compose message, contact, contact picker, editor, event, file picker, grid, map, media picker, pages, pay, progress, refresh, scanner, search, share, sign in, split, swipe actions, tip, video, wallet, web |
| To write, mostly iOS | 18 | Calendar, collaboration, color picker, dictionary, drawing, font picker, games, identity, link preview, location button, music subscription, paste, place, preview, shared album, stepper, street view, video editor |
| To write, mostly Android | 7 | Carousel, date range, filters, notice, range slider, toggle action, tokens |

"In the core" does not mean on a phone: no renderer exists yet. A word that only one system has
follows [decision 7](../decisions/0007-every-native-component.md).
