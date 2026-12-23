# Exceeding `max_temp_directory_size` returns `IoError` since 55.0.0, so callers cannot tell it from a disk failure

### Describe the bug

When a query spills more than `datafusion.runtime.max_temp_directory_size`, it fails with `DataFusionError::IoError`. Up to 54.1.0 it was `ResourcesExhausted`. An application that embeds DataFusion can now tell "this query hit the limit I set" from "the disk is failing" only by matching the message text.

@alamb @pantShrey: should this be `ResourcesExhausted` again? #21882 changed it knowingly, because no operator in DataFusion depends on it. This issue is about callers outside DataFusion, which that review did not cover.

### To Reproduce

```rust
let env = RuntimeEnvBuilder::new()
    .with_memory_limit(64 << 20, 1.0)
    .with_max_temp_directory_size(50 << 20)
    .build_arc()?;
let config = SessionConfig::new().with_target_partitions(1);
let ctx = SessionContext::new_with_config_rt(config, env);
let err = ctx
    .sql("SELECT * FROM generate_series(1, 100000000) t(v) ORDER BY v DESC")
    .await?
    .collect()
    .await
    .unwrap_err();
assert!(matches!(err.find_root(), DataFusionError::ResourcesExhausted(_))); // fails
```

On `main` (3f47099ee7) `err.find_root()` is `IoError`:

```
IO error: The used disk space during the spilling process has exceeded the allowable limit of 50.0 MB. Please try increasing the config: `datafusion.runtime.max_temp_directory_size`.
```

### Expected behavior

`ResourcesExhausted`, the same as for the memory limit. Both are limits the user configured, and the message already says which setting to raise.

### Additional context

I found this in a SQL server for AI agents. It reports "over budget, change the query" and "internal error" differently, and has to search the message for "used disk space during the spilling process".

The error is created in [`DiskReservation::try_grow`](https://github.com/apache/datafusion/blob/3f47099ee7622cd6286b5f02af20e02a31ec5882/datafusion/execution/src/disk_manager.rs#L507) as `std::io::Error::other(message)`, because `SpillWriter` extends `std::io::Write`. One option that keeps the trait: put a `DataFusionError::ResourcesExhausted` inside that `io::Error`, and unwrap it in `From<io::Error> for DataFusionError`. I have not tried it. It needs a check that operators which spill on `ResourcesExhausted`, such as `NestedLoopJoinExec`, do not take a full disk as a reason to spill again.

<details>
<summary>Which operators are affected, and the 54.1.0 code</summary>

Every spilling operator I tried returns `IoError`, on both 56.0.0 and `main`, with a 50 MB disk limit on TPC-H SF10 `orders`:

| Query | Memory limit | Root error |
|---|---|---|
| `ORDER BY o_comment` | 512 MB | `IoError` |
| `GROUP BY o_comment` | 64 MB | `IoError` |
| sort-merge join on `o_orderkey` | 512 MB | `IoError` |
| nested loop join on `>` | 64 MB | `IoError` |

54.1.0 used `resources_err!` in `RefCountedTempFile::update_disk_usage`. I read that code but did not run 54.1.0; the output in #24230 shows `Resources exhausted: ...` from it.

</details>
