Here is a real case for spilling in `TopK`: a deep `OFFSET`. With a memory limit, adding `LIMIT 100 OFFSET 10000000` makes a sort fail that succeeds without it, because the full sort can spill and `TopK` cannot.

On `main` (3f47099ee7) with `with_memory_limit(256 << 20, 1.0)`, two runs each:

| Query | Result |
|---|---|
| `SELECT v FROM generate_series(1, 60000000) t(v) ORDER BY v DESC` | 60,000,000 rows |
| the same with `LIMIT 100 OFFSET 10000000` | `ResourcesExhausted`: `TopK[0]` holds 228 MB and asks for 160 MB more |

It came up in an eval of AI agents that write SQL under a 1 GiB limit. One question asks for the 10,000,000th `l_comment` of TPC-H `lineitem` in sorted order. Agents write `ORDER BY l_comment LIMIT 1 OFFSET 9999999`, which returns one row but makes every partition's `TopK` keep up to 10 million.

@alamb, is this enough of a use case to go ahead? If so, I'd suggest the second approach in this issue (fall back to an external sort when `TopK` cannot reserve memory). It needs no new setting, and small limits keep today's path.

<details>
<summary>The same on TPC-H SF10 lineitem (60M rows), 1 GiB, 12 partitions, main</summary>

| Query | Runs | Result |
|---|---|---|
| `SELECT l_extendedprice FROM lineitem ORDER BY l_extendedprice` | 3 | all succeed, 7 to 9 s |
| the same with `LIMIT 1 OFFSET 9999999` | 3 | all fail with `ResourcesExhausted` within 0.4 s |
| `SELECT l_comment FROM lineitem ORDER BY l_comment` | 1 | succeeds, 43 s |
| the same with `LIMIT 1 OFFSET 9999999` | 1 | fails with `ResourcesExhausted` after 0.3 s |

`l_extendedprice` is a decimal, so this is not the `Utf8View` buffer retention of #28623.

The limit here is a `FairSpillPool` inside a `TrackConsumersPool`.

</details>
