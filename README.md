# df-agent

An MCP server that lets AI agents run SQL on local Parquet, CSV and JSON files without being able to
change them or flood their own context. Rust, built on
[Apache DataFusion](https://datafusion.apache.org/).

Early work: there is no limit on memory, scanned bytes or time yet, so a heavy query can still use
all the memory of your machine.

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

| Tool | Returns |
| --- | --- |
| `list_tables` | every table with its format, path, files, bytes and rows |
| `describe_table(table, columns?)` | columns as they must be written in SQL, types, size, 3 sample rows |
| `query(sql)` | a JSON summary, then the rows as CSV |

- **Read-only.** `SELECT`, `SHOW`, `DESCRIBE` and `EXPLAIN` run. Everything else (`COPY`, `INSERT`,
  `CREATE`, `DROP`, `SET`, ...) returns `READ_ONLY`. The check looks at the parsed statement and its
  plan, not at the text.
- **Small replies.** At most 200 rows, 200 characters per cell and 30,000 characters in total. The
  summary says what was left out. The row limit is part of the query plan, so DataFusion can stop
  early.
- **CSV folders with changing columns.** If the files of a folder do not all have the same columns,
  they are matched by name, and every result from that table carries a warning that says which files
  lack which columns.

## Eval

`eval/` has 50 questions with known answers, a runner that asks them through headless Claude Code,
and a grader that does not use an LLM. `baseline-mcp` is the control group: DataFusion behind a
single tool with no limits at all. The rules are in [eval/SPEC.md](eval/SPEC.md) (Chinese), results
in [eval/baselines](eval/baselines).

Three runs of each server on 2026-12-19 with `claude-sonnet-5-5`, average score out of 150:

| | `baseline-mcp` | `df-agent` |
| --- | --- | --- |
| Total | 121.7 | 145.3 |
| Replies over 30,000 characters | 15 of 150 | 0 of 150 |
| Server used over 16 GB or crashed | 3 of 150 | 2 of 150 |

[compare.md](eval/baselines/2026-12-19-m1/compare.md) has every question that lost points, and
[eval/NOTES.md](eval/NOTES.md) explains them (both Chinese).

```sh
# From the repo root, with the data sets from eval/SPEC.md in data/
cargo build --release
target/release/sandbox-eval run --config df-agent --run 1 -- target/release/df-agent --config eval/df-agent.toml
target/release/sandbox-eval run --config baseline-mcp --run 1 -- target/release/baseline-mcp --data-dir data
target/release/sandbox-eval compare --config baseline-mcp,df-agent
```

## License

Apache-2.0
