# ferrux-chart

A line chart, and the first [custom component](../../docs/spec/custom-components.md): Rust knows
where things go, Swift and Kotlin draw.

```rust
section().item(chart("Words a day", words))
```

`words` gives a `Line`: its points, and what they mean. `by_day`, `of("words")`, `over("Day")` and
`from_zero` are all there is to say. There is no colour and no number of ticks.
