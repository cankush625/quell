# quell

**A probe-based L7 load balancer that balances latency, not load.**

Most load balancers pick backends using round-robin, least-connections or
EWMA. Google's [Prequal (NSDI '24)](https://research.google/pubs/load-is-not-what-you-should-balance-introducing-prequal/)
showed that you get much better tail latency by *asynchronously probing*
backends for **requests-in-flight** and **latency**, then choosing with a
hot/cold lexicographic rule. Prequal lives inside Google's internal RPC stack.
quell brings it to an open-source HTTP/gRPC proxy, and ships the
**simulator and benchmark harness** to show when it wins and when it doesn't.

> Status: early development. See the [roadmap project](https://github.com/users/cankush625/projects/9).

## Layout

| Crate | Purpose |
|---|---|
| `crates/quell-core` | Backends, in-flight tracking, the `Picker` trait and policies |
| `crates/quell` | The proxy binary |

## Roadmap

1. **Basic proxy:** HTTP reverse proxy, round-robin and power-of-two-choices pickers
2. **Testbed:** configurable fake backends, load generator, HDR latency reports
3. **Prequal:** async probing, probe pool, hot/cold selection
4. **Showdown:** p50/p99/p99.9 comparison of all policies across regimes
5. **Extras:** retry budgets, probe-aware hedging, gRPC

## Development

```sh
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
```

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
