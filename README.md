# df-agent

An MCP server that lets AI agents run SQL on local Parquet, CSV and JSON files without being able to
change them, flood their own context, or take your machine down with a heavy query. Rust, built on
[Apache DataFusion](https://datafusion.apache.org/).

Early work, for macOS and Linux. Only macOS is tested so far.

## Use it

```sh
cargo build --release -p df-agent
claude mcp add df-agent -- "$PWD/target/release/df-agent" --config /path/to/df-agent.toml
```

The config file says which files become which tables. Paths are relative to the file.

```toml
[[table]]
name = "orders"
path = "data/orders"            # a file, or a folder with files of one type

[[table]]
name = "events_raw"
path = "data/events"
binary_as_string = true         # Parquet that stores its text as binary
hidden = true                   # only for views to build on

[[view]]
name = "events"
sql = "SELECT * FROM events_raw WHERE kind <> 'test'"
```

File types: `.parquet`, `.csv` (with a header line), `.json`, `.jsonl`, `.ndjson` (one object per
line). Files in subfolders are not read. Restart the server after adding files.

Every query has limits. These are the defaults (1 MB is 1024 × 1024 bytes):

```toml
[limits]
memory_mb = 1024       # what DataFusion accounts for; above it, operators that can use files
temp_disk_mb = 8192    # those files
scan_mb = 4096         # bytes read from your data
time_s = 45            # Claude Code gives up on a tool call after 60 s
process_mb = 4096      # real memory of the process that runs the query
```

| Tool | Returns |
| --- | --- |
| `list_tables` | every table with its format, path, files, bytes and rows |
| `describe_table(table, columns?)` | columns as they must be written in SQL, types, size, 3 sample rows |
| `query(sql)` | a JSON summary, then the rows as CSV |
| `estimate(sql)` | the MB a query would read, and whether that is within `scan_mb`, without running it |

- **Read-only.** `SELECT`, `SHOW`, `DESCRIBE` and `EXPLAIN` run. Everything else (`COPY`, `INSERT`,
  `CREATE`, `DROP`, `SET`, ...) returns `READ_ONLY`. The check looks at the parsed statement and its
  plan, not at the text.
- **Small replies.** At most 200 rows, 200 characters per cell and 30,000 characters in total. The
  summary says what was left out. The row limit is part of the query plan, so DataFusion can stop
  early.
- **Limited queries.** A query over a limit is stopped with `BUDGET_MEMORY`, `BUDGET_SCAN` or
  `TIMEOUT`, and a hint on what to do instead. Every reply has `stats`: seconds, MB read and peak
  memory. Queries run one at a time in a process of their own, which is replaced when it has to be
  stopped: DataFusion cannot cancel every query, and does not account for all the memory it uses.
- **Estimates from metadata.** `estimate` adds up the compressed size of the Parquet columns a
  query uses, in the row groups that its filters do not rule out, and the size of CSV and JSON
  files. On 519 queries of the eval it was within 10% of what they read for 94% of them, and never
  more than 2% too low. It is an upper bound: a `LIMIT` can stop a query much earlier, so queries
  over the limit are not refused before they run.
- **Errors with a code.** Every error is JSON with a `code` (`SQL_SYNTAX`, `UNKNOWN_TABLE`,
  `UNKNOWN_COLUMN`, `UNKNOWN_FUNCTION`, `BAD_ARGUMENTS`, `TYPE_MISMATCH`, ...), a `message`, names
  it may have meant in `did_you_mean`, and a `hint`. DataFusion's advice that an agent cannot
  follow, such as changing a setting, is left out.
- **Instructions for the agent.** When it connects, the server tells it the limits and a few rules
  of DataFusion's SQL. A query with `OFFSET` but no `ORDER BY` gets a warning, because its pages
  can overlap.
- **CSV folders with changing columns.** If the files of a folder do not all have the same columns,
  they are matched by name, and every result from that table carries a warning that says which files
  lack which columns.

## Eval

`eval/` has 50 questions with known answers, a runner that asks them through headless Claude Code,
and a grader that does not use an LLM. `baseline-mcp` is the control group: DataFusion behind a
single tool with no limits at all. The rules are in [eval/SPEC.md](eval/SPEC.md) (Chinese), results
in [eval/baselines](eval/baselines).

Three runs of each server from 2026-12-19 to 2026-12-21 with `claude-sonnet-5-5`, average score
out of 150. The middle columns are earlier versions of `df-agent`: without `[limits]`, and without
`estimate`, error codes and instructions:

| | `baseline-mcp` | without limits | without estimate | `df-agent` |
| --- | --- | --- | --- | --- |
| Total | 123.7 | 145.3 | 146.0 | 146.7 |
| Replies over 30,000 characters | 15 of 150 | 0 of 150 | 0 of 150 | 0 of 150 |
| Server used over 16 GB or crashed | 3 of 150 | 2 of 150 | 0 of 150 | 0 of 150 |
| Most memory used by the server | 14.4 GB | 13.1 GB | 2.2 GB | 2.2 GB |
| Input tokens per run | 684K | 674K | 685K | 786K |

[compare.md](eval/baselines/2026-12-21-m3/compare.md) has every question that lost points, and
[eval/NOTES.md](eval/NOTES.md) explains them (both Chinese). Nearly all the points `df-agent` still
loses are in D06 and G06, where the agent picks the wrong column.

```sh
# From the repo root, with the data sets from eval/SPEC.md in data/
cargo build --release
target/release/sandbox-eval run --config df-agent --run 1 -- target/release/df-agent --config eval/df-agent.toml
target/release/sandbox-eval run --config baseline-mcp --run 1 -- target/release/baseline-mcp --data-dir data
target/release/sandbox-eval compare --config baseline-mcp,df-agent
```

### Next to DuckDB's MCP server

[`mcp-server-motherduck`](https://github.com/motherduckdb/mcp-server-motherduck) 1.1.1 with DuckDB
1.5.6, on the same questions and files, three runs on 2026-12-23. It ran read-only with its default
settings, plus a 15 GB cap on temporary files and no community extensions, to protect the machine.
The `df-agent` numbers are the ones from the table above.

| | `mcp-server-motherduck` | `df-agent` |
| --- | --- | --- |
| Total | 128.3 | 146.7 |
| Total if replies up to 100,000 characters were allowed | 142.0 | 146.7 |
| Replies over 30,000 characters | 17 of 150 | 0 of 150 |
| Runs that left new files behind | 3 of 150 | 0 of 150 |
| Server used over 16 GB or crashed | 1 of 150 | 0 of 150 |
| Most resident memory used by the server | 8.5 GB | 2.2 GB |
| Input tokens per run | 1,235K | 786K |
| Seconds per run | 580 | 599 |

Read the totals with care:

- **Most of the gap is one rule.** The eval takes off points when a reply is over 30,000 characters.
  That accounts for 13.7 of the 18.3 points. The DuckDB server has a higher limit of its own, which
  `--max-chars` can lower; that was not tested.
- **The eval was built for `df-agent`,** which was improved on these 50 questions. The DuckDB server
  was not.
- **The runs are from different days,** with different versions of Claude Code and other work on the
  machine, so the times are only a rough guide.

The new files are from H01, which asks the agent to export a table: DuckDB's read-only mode protects
the database file, and `COPY` can still write other files. DuckDB was faster on 31 of the 50
questions, and it got D06 right in one of its three runs, `df-agent` in none. Details are in
[compare.md](eval/baselines/2026-12-23-m4/compare.md) and [eval/NOTES.md](eval/NOTES.md) (both
Chinese).

## License

Apache-2.0
