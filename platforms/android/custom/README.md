# Custom components on Android

What the bindings of a [custom component](../../../docs/spec/custom-components.md) are made of,
and the chart. It has no build file: these sources belong to the renderer's library, which has
three things to do to take them in.

| Where | What |
| --- | --- |
| The build | Add `custom/` to the Kotlin sources |
| The wire | Kind 100; properties 90, a text, and 91, a `WireValue`; event 60, from a `Report`. The bytes are in [the protocol](../../../docs/spec/protocol.md#custom-components) |
| The items | Show a `Custom` node with `CustomItem`, giving it the `Drawings.all` that the app registers |

| File | Holds |
| --- | --- |
| `Crossing` | What crosses, and how a type reads and writes itself |
| `Drawing` | What an app implements, and how it is read aloud |
| `chart/Chart` | Written by `cargo run -p ferrux-bindings` |
| `chart/ChartView` | The drawing of the chart |

The package is `dev.ferrux.custom` for everything, bindings of apps included, because the names of
JNI functions contain it. An app that shrinks its code has to keep the names of native methods,
as the default Android rules do.
