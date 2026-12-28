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
| On both systems | 53 | See the [vocabulary](../spec/vocabulary.md) |
| On iOS only | 12 | Calendar, color picker, current location, dictionary, drawing, font picker, link preview, look around, paste, show place, stepper, video editor |
| On Android only | 2 | Date range, range slider |
| Not written yet | 6 | Pay, which needs [a design of its own](../decisions/0008-asking-the-system.md); collaboration, games, identity, music subscription and shared album, which belong to services of Apple's |

"Written" means in the core, with tests, and in the renderer of every system that has it. The
renderers have not proved themselves on a phone yet. A word that only one system has follows
[decision 7](../decisions/0007-every-native-component.md).
