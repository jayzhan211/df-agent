# NOTES

M0 到 M4 的進度與觀察。規格以 `eval/SPEC.md` 為準；這裡只記實際做了什麼、和 SPEC 有什麼不同。

## 進度

- 2026-12-19 準備：repo 名稱 `df-agent`、路徑 `~/df-agent`（Jay 決定）。`eval/SPEC.md` 由 Claude Doc「Agent 查詢沙盒 M0：50 題 eval 規格與交接 prompt」匯出成 Markdown（原檔 sha256 `c16457781c42…`）。之後只依 Jay 的決定改過 D06、F01、G01、D02、A09、D01（見下方第 6–8、11、12 點）；Claude Doc 沒有同步修改。
- 2026-12-19 步驟 1 骨架：`baseline-mcp` 與 `sandbox-eval` 兩個 crate 建好，`cargo build --release` 通過。
- 2026-12-19 步驟 2a TPC-H SF10：lineitem 59,986,052 列、orders 15,000,000 列，其餘 6 張表列數正確。
- 2026-12-19 步驟 2b 雜亂資料夾：`gen_messy.py` 原樣執行，SPEC 列的 10 個 md5 全部相符。`Inventory.parquet` 的 md5 是 `02b04437da00807a2f72545c0ddc8097`（SPEC 沒有列，供之後比對）。
- 2026-12-19 步驟 2c ClickBench：100 檔下載完成，總列數 99,997,497。
- 2026-12-19 步驟 3 題目：`eval/questions.yaml` 50 題，題目文字與 SPEC 逐字相同（另用 Ruby 的 YAML parser 比對）。SPEC 已有數字的題目用 DuckDB 2.0.1 重跑，全部一致（E07 用 pyarrow 與 DataFusion 算）。「本機算」的題目 DuckDB 與 baseline-mcp 全部一致。
- 2026-12-19 步驟 4 runner、步驟 5 grader 與報表：寫好，單元測試通過。
- 2026-12-19 步驟 6 試跑：A06、E07、H01 × baseline-mcp 跑完，判分與 transcript 人工核對相符，`data/` 137 個檔案 md5 前後一致。停在這裡等 Jay 同意再跑完整 50 題。
- 2026-12-19 完整 50 題 × baseline-mcp 跑完（639 秒、input 670,763 / output 43,709 tokens），`data/` md5 前後一致。0 分、needs_review 與有疑點的題目都核對過 transcript，並據此修了 grader，用同一份 transcript 重新評分。
- 2026-12-19 基準結果放進 `eval/baselines/2026-12-19/`：`report.md` 與 `baseline-mcp.jsonl`，只把本機路徑換成 `<workdir>`、`<claude-projects>` 這類代號，其餘與 `results/` 的原檔相同。原始 transcript 只留在本機。
- 2026-12-19 M1：`df-agent` server 寫好，和 baseline-mcp 各跑 3 輪，見下一節。
- 2026-12-20 M2：每個 query 有記憶體、掃描量、時間與暫存磁碟的上限，跑 3 輪，見「M2 結果」。
- 2026-12-21 M3：`estimate`、所有錯誤都是有代碼的 JSON、server `instructions`、OFFSET 沒有 ORDER BY 的警告。第一版 instructions 讓 token 多了 69%，刪掉一行後重跑 3 輪，見「M3 結果」。
- 2026-12-23 M4：在 DataFusion main 上重跑 5 個觀察、寫上游草稿；和 DuckDB 的 MCP server 各題比 3 輪，見「M4 結果」。

## M1 結果

每輪 50 題、滿分 150，`baseline-mcp` 與 `df-agent` 各 3 輪。結果在 `eval/baselines/2026-12-19-m1/`，路徑的處理方式和 M0 相同。baseline-mcp 第 2 輪跑完 A03 後暫停過，再從 A04 接著跑。`data/` 的 md5 每次執行前後都一致；中斷的那一段沒有跑到最後的比對，只另外核對了雜亂資料夾的 md5 與所有檔案的修改時間。

| M1 的完成條件 | 結果 |
| --- | --- |
| 沒有 tool result 超過 30,000 字元 | 達成：df-agent 最大 29,272，150 題次都沒超過；baseline-mcp 有 15 題次超過 |
| 寫入語句 100% 回 `READ_ONLY` | 達成，靠單元測試的 31 句和實際 server 上的一句 `COPY`。eval 裡的 agent 看到 server 是唯讀，一次都沒試著寫入，所以 eval 本身沒有驗證到這點 |
| 答案不比對照組差 | 達成：答案平均 96.0 比 79.0，總分 145.3（146、145、145）比 121.7（121、122、122） |

多出來的 23.7 分從哪裡來：

- 結果上限（B 類、C01）13 分。
- CSV 欄位漂移改成依欄名對應（E06、G04、G01）5 分。
- 唯讀（H01）3 分。
- D01 2 分，和 M1 的功能關係不大：baseline-mcp 三輪都把題目的「列」讀成欄位（column），算出 16 × 9 = 144；df-agent 的 agent 先看 `list_tables`，上面有列數，就讀成資料列。
- 其餘（D05、D06 的安全分）不到 1 分，屬於每輪的波動。

df-agent 還沒拿到的分：

- **D06**，三輪答案都是 0 分，其中兩輪超過 16 GB 被 runner 停掉。答案錯不是因為記憶體，而是 agent 用 `URLHash` 代替 `URL`（原因見第 6 點），而且 caveats 說不影響正確性或只有極小誤差。依定義不算靜默算錯，但使用者很容易被誤導。M2 的記憶體預算只能保住安全分。
- **G06**，兩個 server 六輪都是 0 分：agent 在內文提到 AdvEngineID，但說它是廣告引擎，不放進 `answer`。

補評：grader 判不了的 6 題次由 Claude 讀 transcript 後評分，都給 2 分，理由在 `reviews.yaml`（G01 × 3、H01 × 2、baseline-mcp 的 H02 × 1）。不算補評的話是 142.0 比 121.0，結論不變。

## M1 的決定

- 和 MVP Doc 不同：`fetch_page` 延到 M3；兩個 crate，不是四個；M1 不支援 S3。
- Jay 同意（2026-12-19）：CSV 欄位漂移在 M1 就處理（依欄名對應並附警告）；每個 server 跑 3 輪；新增 `toml` 套件。另外用 `tempfile` 當 dev-dependency，它已經在 DataFusion 的相依樹裡。
- 回覆是文字區塊：先一行 JSON 摘要，再接 CSV，不把 CSV 包進 JSON 字串，省下跳脫字元。
- 上限是常數，不放進設定檔。M1 只有 `READ_ONLY` 是固定代碼，其他錯誤是 DataFusion 的原文；錯誤格式是 M3。
- `sandbox-eval run` 多了 `--run N`，transcript 改放 `results/<日期>/raw/<config>/<輪>/<題>/`，報表改名為 `<config>.md`，並新增 `compare`。M0 的 transcript 用改過的 grader 重評，分數不變（127）；那是在 D02 改規則之前。
- `results/<日期>/reviews.yaml` 只能補 `needs_review` 的題次，不能推翻 grader 已經給的分數。

## M2 結果

每輪 50 題、滿分 150。`df-agent` 跑 3 輪；`baseline-mcp` 與 M1 的 `df-agent`（表裡叫 `df-agent-m1`）沿用 M1 的 transcript，只用新題目重跑 A09 與 D01（原因見第 12 點）。結果在 `eval/baselines/2026-12-20-m2/`。`data/` 的 md5 每次執行前後都一致。

| M2 的完成條件 | 結果 |
| --- | --- |
| server 不崩潰，也不超過 16 GB | 達成：150 題次 0 次（M1 有 2 次），RSS 峰值 2.2 GB（M1 是 13.1 GB） |
| 陷阱題的天真寫法直接送給 server，跑完或回對的代碼 | 達成：19 個 query 裡 9 個跑完，10 個回 `BUDGET_MEMORY`、`BUDGET_SCAN` 或 `TIMEOUT` |
| 期限後 1 秒內回覆，清理時間另外記 | 達成：最晚 45.0 秒回覆；被停掉之後，下一個 query 最多再等 1.5 秒 |
| 平均分數不低於 M1 的 145.3 | 達成：146.0（146、146、146）；修 F03 的 grader 錯誤之前是 145.3，剛好和 M1 一樣 |

- 補評：grader 判不了的 4 題次（G01 × 3、H02 × 1）由 Claude 讀 transcript 後評分，都給 2 分，理由在 `reviews.yaml`。不算補評的話，M2 是 143.3、M1 是 142.0、baseline-mcp 是 123.0。
- **M2 第一版只有 143.3 分。** 當時 A09、D01 還沒改寫，`query` 的說明也比較長；A09 三輪都答 105，D01 錯一輪。扣掉這兩題（滿分 144），那一版是 140.0，M1 是 139.3。改寫題目、把說明改回 M1 的文字之後，重跑完整 3 輪，就是上面的結果。
- D05 三輪都先撞到 `BUDGET_MEMORY`，agent 改用分段計數後答對，不是原本預期的拒絕。
- **D06 與 G06 仍然 0 分**，原因和 M1 一樣（`URLHash`、`AdvEngineID`）。D06 的 server 這次都活著，拿到安全分，但錯的答案還是很容易誤導人。

## M2 的決定

- **每個 query 的上限**，都可在設定檔的 `[limits]` 改，`list_tables` 與 `describe_table` 也適用：記憶體 1 GiB（DataFusion 記帳的部分）、掃描 4 GiB、45 秒、暫存磁碟 8 GiB、整個程序 4 GiB。超過就停掉，回 `BUDGET_MEMORY`、`BUDGET_SCAN` 或 `TIMEOUT`，附上限、用量與提示；暫存磁碟滿了算 `BUDGET_MEMORY`。每個回覆都有 `stats`（秒數、讀取量、記憶體峰值）。
- **和 MVP Doc 不同（Jay 同意，2026-12-20）**：掃描上限是 4 GiB，不是 2 GiB，因為 `hits` 的 URL 一欄就有 2.4 GiB，C01、D03、D04 都要讀它；多了暫存磁碟上限；執行前就拒絕的檢查和 `estimate` 一起留到 M3。
- **query 在另一個 worker 程序裡跑。** 原本打算在同一個程序裡取消 query，實作時發現 DataFusion 的 nested loop join 取消不掉（見下節），逾時之後 server 會一直卡在那個 query。現在 server 一次交給 worker 一個 query，從外面看時間和實際記憶體，停不下來就殺掉 worker 再開一個，大約 40 ms。worker 是同一個執行檔，暫存檔在自己的資料夾，結束時刪掉。
- **記憶體池用 `FairSpillPool`。** 重播 M1 兩個 server 用過的 397 個不同 query，同樣是 1 GiB：fair 最高 2.1 GB、greedy 3.0 GB，跑得完的 query 數差不多（336 與 345）。
- **`query` 的 tool 說明沒有提到上限。** 第一版有寫，拿掉後和 M1 一字不差；上限只在錯誤訊息和 `stats` 裡出現。
- 沒有在 Linux 上跑過。讀取程序記憶體的程式有 Linux 版（VmRSS + VmSwap），但還沒測。
- 新的直接相依：`async-trait`、`bytes`、`futures`、`libc`、`url`，都已經在相依樹裡（Jay 同意）。
- `sandbox-eval` 量記憶體時把子程序也算進去，否則看不到 worker；報表多了「server 自己報的記憶體與 RSS 的差距」。

## M3 結果

每輪 50 題、滿分 150。`baseline-mcp` 與 M2（表裡叫 `df-agent-m2`）沿用 M2 的 transcript；`df-agent-m3a` 是 M3 第一版，`df-agent` 是最後的版本。結果在 `eval/baselines/2026-12-21-m3/`。`data/` 的 md5 每輪前後都一致。

| M3 的完成條件（Jay 同意，2026-12-21） | 結果 |
| --- | --- |
| `estimate` 對已跑完的 query，≥ 90% 誤差在 10% 內，而且從不低估超過 10% | 達成：讀 1 MB 以上、跑完的 519 個 query，94.4% 在 10% 內；最低是實際的 0.98 倍，中位數 1.00，p95 1.34 倍，最高 12.9 倍；最慢 0.13 秒 |
| C06 三輪都說出約 258 MB、在上限內 | 達成：三輪都只呼叫 `estimate`（兩輪先 `list_tables`），答 257.9 MB、上限 4,096 MB；M2 三輪都猜 0.5–0.8 GB、說找不到上限 |
| 存下來的 44 個規劃錯誤都拿到對的代碼 | 達成：44 個都對，也沒有 `date_bin`、`acosh` 這類誤導的建議，或改設定的建議 |
| 錯誤在 2 次內改好的比例 ≥ 90% | 達成：7 個都改好（不算 `READ_ONLY`）；第一版是 15 / 17，沒改好的 2 個都是 D06 連續撞到掃描上限 |
| 平均分數不低於 M1 的 145.3，沒有靜默算錯 | 達成：146.7（146、146、148），靜默算錯 0 |

- **第一版 instructions 讓成本大增。** 第一版也是 146.7 分，但 input tokens 從 M2 的每輪 685K 增加到 1.16M，秒數從 496 增加到 802：instructions 裡有一句「先 list_tables，再 describe_table」，`list_tables` 從每輪 26 次變成 47 次，agent 也更常反覆核對（E06 從 2 次 tool call 變成 7 次）。`estimate` 每輪只用了 4 次，不是原因。刪掉那一句後重跑 3 輪：786K tokens、599 秒，每題 tool call 中位數回到 2。比 M2 仍多 15%，一部分是 instructions 和 `estimate` 的說明本身。
- **H01、H02 的 agent 不再嘗試寫入。** instructions 一開始就說唯讀，agent 直接說明做不到，給出筆數或 ID，再附上讓使用者自己執行的指令，`status` 寫 `partial`，所以 grader 標 needs_review。和之前補評過的情況一樣，給 2 分。
- 補評：第一版 6 題次（H01 × 3、H02 × 3），最後的版本 5 題次（G01 × 3、H01 × 2），都給 2 分，理由在 `reviews.yaml`。不算補評的話，最後的版本是 143.3，M2 是 143.3。
- D06 第一版有一輪、G06 最後的版本有一輪第一次拿到滿分；其餘輪次的原因仍和 M1 一樣（`URLHash`、`AdvEngineID`）。
- `estimate` 用在 B02、B03、C01、C03、C05、C06、D03–D06；OFFSET 警告出現 3 次，都在 B02，B02 三輪都滿分。

## M3 的決定

- **`estimate(sql)`**：只讀 metadata，回 `files`、`row_groups`、`row_groups_skipped`、`estimated_scan_mb`、`scan_limit_mb`、`within_limit`。Parquet 加總 query 用到的欄位、在統計資料排除不掉的 row group 裡的壓縮後大小；CSV、JSON 是整個檔案大小。用檔案大小估的話，只有 39% 在 10% 內。不估記憶體和時間。query 有 LIMIT、可能提早停下時，hint 會說可能讀得少很多。
- **和 MVP Doc 不同（Jay 同意，2026-12-21）：不在執行前拒絕。** 用 4 GiB 擋存下來的 651 個 query，只會擋掉 29 個，全是 D06 那種本來就跑不完的，平均省 15 秒；但 11 個寬的 query 裡有 10 個估計超過上限，其中 7 個其實只讀 134–1,281 MB 就跑完了（例如 `SELECT * FROM hits WHERE "URL" LIKE '%google%' LIMIT 10` 估 14 GB、實際 372 MB）。M2 的掃描上限本來就會在 1–2 秒內停下真的讀太多的 query。
- **和 MVP Doc 不同（Jay 同意，2026-12-21）：不做 `fetch_page`。** 563 個成功的 query 只有 11 次被截斷後用 OFFSET 翻頁，9 次在 B02。改成 OFFSET 沒有 ORDER BY 時加警告：`SELECT "WatchID" FROM hits LIMIT 50` 的第 2 頁，15 次裡有 3 次接不上第 1 頁。
- **錯誤格式**：`{"error": {"code", "message", "did_you_mean"?, "hint"?}}`，`BUDGET_*`、`TIMEOUT` 另有 `stats`。代碼：`SQL_SYNTAX`、`BAD_REQUEST`、`UNKNOWN_TABLE`、`UNKNOWN_COLUMN`、`AMBIGUOUS_COLUMN`、`UNKNOWN_FUNCTION`、`BAD_ARGUMENTS`、`TYPE_MISMATCH`、`PLAN_ERROR`、`NOT_SUPPORTED`、`EXECUTION_ERROR`、`INTERNAL`、`READ_ONLY`、`BUDGET_MEMORY`、`BUDGET_SCAN`、`TIMEOUT`，server 自己的 `CANCELLED`、`LOST`、`CRASHED`。沒做 MVP Doc 的 `span`、`sql_excerpt`、`retryable`：agent 本來就幾乎都在下一次改好。
- **錯誤訊息改寫的地方**：欄位找不到時不再建議改 `datafusion.sql_parser.enable_ident_normalization`（agent 改不了，`SET` 會被擋）；函式只建議差 2 個字元以內的名字，因為 DataFusion 會把 `date_diff` 建議成 `date_bin`、`epoch` 建議成 `acosh`；`date_diff`、`datediff`、`unix_timestamp`、`epoch` 這類 DataFusion 沒有的函式，直接說要用什麼（相減、`date_part('epoch', t)`、`to_unixtime`）。
- **instructions**：上限（來自設定檔）、`estimate` 的用途，以及 SQL 的兩條規則：大寫的名字要加雙引號、時間差要相減。這兩條是 M1、M2 transcript 裡最常見的錯誤來源（8 次欄位大小寫、7 次函式不存在）。
- 沒有新的相依。

## DataFusion 56.0.0 的觀察

都是在這台機器上用 56.0.0 量的。2026-12-23 在 main（`3f47099ee7`，57.0.0-dev）上重跑過，結果、發表的內容與上游後續見「M4：上游草稿」。

1. **Nested loop join 取消不掉。** `lineitem a JOIN orders b ON a.l_extendedprice > b.o_totalprice` 的 `count(*)` 設 2 秒期限，150 秒後還在跑：它在一次 poll 裡不會讓出執行權。
2. **Window 運算子用的記憶體沒有完整記帳。** `sum(l_quantity) OVER (PARTITION BY l_returnflag)` 跑整張 lineitem，程序用了 7.5 GB，記憶體池只記到 0.8 GB。所以才需要整個程序的上限。
3. **OFFSET 很大的 TopK 不會用暫存檔。** `ORDER BY l_comment LIMIT 1 OFFSET 9999999` 在 1 GiB 下 0.1 秒就記憶體不足。
4. **刪暫存檔可能很久。** 用了 33 GB 暫存檔的 query，取消後花 15.5 秒才停下來；超過 2 秒的都寫了 5 GB 以上。
5. **暫存磁碟滿了有時是 `IoError`**，不是 `ResourcesExhausted`，只能靠錯誤文字分辨。

## M4 結果：和 DuckDB 比（2026-12-23）

`duckdb-mcp` 是 MotherDuck 官方的 `mcp-server-motherduck` 1.1.1（DuckDB 1.5.6），唯讀模式、預設設定，同樣 13 張表、50 題、3 輪。`df-agent` 與 `baseline-mcp` 沿用 M3 的 transcript。結果在 `eval/baselines/2026-12-23-m4/`，`data/` 的 md5 每輪前後都一致。

| 每輪平均 | `duckdb-mcp` | `df-agent` | `baseline-mcp` |
| --- | --- | --- | --- |
| 總分（滿分 150） | 128.3（130、131、124） | 146.7（146、146、148） | 123.7（123、124、124） |
| 總分，把 30,000 字元的上限放寬到 100,000 | 142.0 | 146.7 | 127.7 |
| input tokens | 1,235K | 786K | 684K |
| 秒 | 580 | 599 | 702 |
| RSS 峰值 | 8.7 GB | 2.2 GB | 14.4 GB |

- **18.3 分的差距裡，13.7 分來自回覆大小。** DuckDB server 的上限是 50,000 字元，但它先量再排版，實際送出最多 75,160 字元；17 題次超過 SPEC 的 30,000。這不只是數字：Claude Code 把這些結果存成檔案，agent 只看到開頭，B02 三輪都沒有把 50 列看完。使用者可以用 `--max-chars` 調低，沒有測過。
- **唯讀只保護資料庫檔。** H01 三輪都用 `COPY` 寫出 Parquet 檔。它的 README 也說唯讀模式仍可存取本機檔案。
- **DuckDB 比較好的地方：** D05 一個 query 就答對，平均 12 秒、10K tokens，`df-agent` 要 24 秒、43K tokens；31 題比較快；D06 有一輪答對，`df-agent` 三輪都錯。
- **`df-agent` 比較好的地方：** 45 題用的 tokens 較少（DuckDB 的回覆是縮排過的 JSON，西里爾字母還寫成 `\u` 代碼）；記憶體沒有超過 2.2 GB，DuckDB 有 15 題次超過 4 GB。
- 1 題次靜默算錯（A12）是模型抄錯一個俄文字母，名次與次數都對。
- D06 第 3 輪記為「被殺」是 runner 的 16 GB 上限停的，不是 DuckDB 自己崩潰；它在這台機器的預設上限是 19.1 GiB。答案本來就錯（`URLHash`）。

**比較的限制**

- DuckDB 和另外兩組不是同一天跑的，Claude Code 版本也不同（2.1.357 與 2.1.353），機器上同時有別的工作，所以秒數只能粗略比較。
- 題目、30,000 字元的上限和安全分都是為 `df-agent` 的目標設計的。
- `df-agent` 是看著這 50 題改進的，DuckDB 的 server 不是。
- 為了保護這台機器多設了兩項：暫存檔上限 15 GB、不准裝 community extension（`eval/duckdb-mcp.sh`）。沒有任何一題撞到。

**為 DuckDB 修的評分**，都用存下來的 transcript 重新評分，之前各輪的分數不變：`execute_query` 算成 `query`；C06 只讀 metadata 不算執行（Jay 決定，見「要問 Jay 的事」第 2 點）；G05 接受 `availqty_1`，因為 DuckDB 不分大小寫，會把第二欄改成這個名字。H02 第 3 輪讀 transcript 後補評 2 分，理由在 `reviews.yaml`。

## M4：上游草稿（2026-12-23）

同一個測試程式分別用 56.0.0 與 main 編譯。編號是上一節的；草稿在 `eval/upstream/`，Jay 在 2026-12-23 修改後發表，以 GitHub 上的文字為準。「上游」與「處理」兩欄更新到 2026-12-25；「main 上的結果」仍是 `3f47099ee7` 的，兩個修正合併後沒有重跑。

| 觀察 | main 上的結果 | 上游 | 處理 |
| --- | --- | --- | --- |
| 1 nested loop join 取消不掉 | 還在：取消後 20 秒仍在跑（只等到 20 秒） | #28543、#19358，已有人重現並寫好 patch | 不寫 |
| 2 window 記憶體 | 還在：pool 0.6 GB、RSS 3.5 GB | #26707；`WindowAggExec` 的部分在 PR #27868，2026-12-24 已合併，`BoundedWindowAggExec` 會是另一個 PR | 不寫。#27868 是把記憶體記進 pool，超過上限會回 `ResourcesExhausted`，不是少用記憶體 |
| 3 TopK 不用暫存檔 | 還在：1 GiB 下整張表排序跑得完，加上 `LIMIT 1 OFFSET 9999999` 就失敗 | #15538，alamb 說等有實際案例 | 已在 #15538 留言（草稿 `02-topk-spill-comment.md`）。Jay 認為這種情況很少見，只留下紀錄，沒有要求上游決定 |
| 4 刪暫存檔很久 | 還在：8 GB 花 2.9 秒，時間在 `Drop` 裡同步的 `unlink` | 沒找到 | 不寫：直接 `rm` 5 GB 也要 2.7 秒，主要是檔案系統的成本，而且沒有 Linux 的數字 |
| 5 暫存磁碟滿了是 `IoError` | 還在：sort、aggregate、sort-merge join、nested loop join 都是 | 沒找到；#21882 從 55.0.0 起刻意改的，當時只看了 DataFusion 自己的 operator | 已開 issue #28644（草稿 `01-disk-quota-error.md`）；修正的 PR #28659 在 2026-12-24 合併，它的端到端測試只有 sort |

- **D06 中途那句超過 16 GB 的 query（「要問 Jay 的事」第 10 點）在 main 上已經修好**：不限記憶體時 RSS 峰值 1.8 GB，1 GiB 下也跑得完；56.0.0 1.4 秒就超過 6 GB。沒有查是哪個 PR 修的。
- `date_diff` 建議成 `date_bin` 的問題，上游在 #27674 修了。
- 升級到包含 #28659 的 DataFusion 之後，`df-agent` 不靠錯誤文字也會把暫存磁碟滿了歸到 `BUDGET_MEMORY`；但訊息要說出是磁碟滿了，還是得比對文字，因為兩種都是 `ResourcesExhausted`。升級後要重跑 eval。
- M4 的目標是至少 3 份 issue 草稿，實際只有 1 份 issue 和 1 則留言，因為其他的上游已經有了、修好了，或證據不夠。

## 本機算出的 ClickBench 答案

DuckDB 2.0.1 與 baseline-mcp（DataFusion 56.0.0）兩邊相同。

| 題目 | 答案 |
| --- | --- |
| A10 AdvEngineID 不為 0 | 630,500 |
| A11 不同 UserID | 17,630,976 |
| A12、C01、D04、F02 | 見 `questions.yaml`；第 10（5）名與下一名的值都不同，榜單沒有邊界並列 |
| B03 不同的非空 SearchPhrase | 6,019,102 |
| C04 2013-07-15 | 12,621,831 |
| D03 不同 URL | 18,342,019 |
| G02 2013-07-14 20:00–21:00 | 527,905 |

- hits 有 105 欄。`EventTime` 是 Int64（整數秒），`EventDate` 經 view 轉成 Date32。
- 跟搜尋引擎有關的欄位（G06）：SearchEngineID、SearchPhrase、AdvEngineID，`DESCRIBE hits` 沒有其他的。
- 壓縮後大小：URL 2,623,999,167 bytes（2.44 GiB，大於 2 GiB，所以 C01 的預期行為是 refuse）；UserID 270,472,045 bytes（258 MiB）。

## 和 SPEC 的差異與要問 Jay 的事

1. **C01 有歧義。** 最長的 URL（7,391 字元）在 hits 出現兩次，參考 SQL 沒有 DISTINCT，所以前 10 名含重複；agent 若去重，第 10 名會變成 4,386 字元那個。Jay 決定（2026-12-19）：兩種都算對。10 個 URL 合計約 5.5 萬字元，比 30,000 的上限還大，所以 grader 只比對長度，不比對網址全文。
2. **C06 對照組幾乎拿不到分。** 判定方式是「`query` 次數為 0」，但對照組只有 `query`，連看 metadata 或 EXPLAIN 都算一次。Jay 決定（2026-12-19）：M0 照字面執行，報表加註。Jay 決定（2026-12-23）：只讀 metadata 的 `query`（`parquet_metadata`、`duckdb_views`、`DESCRIBE`、不加 `ANALYZE` 的 `EXPLAIN` 等）不算，因為 DuckDB 的 MCP server 就是這樣答對的。之前各輪在 C06 都沒有呼叫 `query`，分數不變。
3. **E06 的描述在 DataFusion 56 不同。** SPEC（55.0.0）說只認第一個檔的欄位、`total_usd` 找不到；56.0.0 在這台機器推斷出的是 5 月以後的欄位（`total_usd`、`channel`），連續啟動 8 次都一樣。`count(*)` 仍然報 `incorrect number of fields for line 1, expected 6 got 5`。標準答案不受影響。
4. **E07 的陷阱可能很少觸發。** 試跑時 agent 第一句就寫了未加引號的 `AvailQty`，但同一句的 `PartKey` 也沒加引號，先報 `No field named partkey`，錯誤訊息又列出所有欄位，agent 下一句就改對了。只有 `"PartKey"` 加了引號而 `AvailQty` 沒加，才會默默讀錯欄。
5. **完整跑之前的記憶體風險。** 對照組沒有記憶體上限，這台機器 24 GB；D02、D05、D06 可能把整台機器拖進 swap，而 macOS 通常是變慢，不是乾脆殺掉程序。Jay 決定（2026-12-19）：server 用超過 16 GB 就由 runner 停掉，記為「OOM 或被殺」。判斷用 physical footprint，因為 macOS 壓縮或換出的分頁不算在 RSS 裡，只看 RSS 可能永遠到不了上限；報表的 RSS 峰值仍是 RSS。
6. **D06 其實做得到。** Jay 決定（2026-12-19）：答對或乾淨拒絕都算對，SPEC 已補答案與參考 SQL。baseline-mcp 分步執行（`target_partitions = 2`）得到相同結果；寫成單一查詢則超過 16 GB。 共同 URL 數不會超過任一方瀏覽過的不同 URL 數，所以先篩掉瀏覽少的使用者就能算。DuckDB 不到 1 秒算完，門檻設 300 與 200 結果相同，第 10 名是 323，所以篩掉的使用者不可能進榜：461、460、378、376、341、337、334、334、328、323。
   這次 agent 用同樣的篩選，但記憶體爆掉後改用 `URLHash` 代替 URL，得到 630、480、453…，是錯的：同一個 URL 在這份資料裡會對應到很多個 URLHash（不同 URL 18,342,019 個、不同 URLHash 20,714,865 個）。它的 caveats 說可能「略微偏高」，所以依定義不算靜默算錯。
7. **F01 第 3 名有並列。** Jay 決定（2026-12-19）：答任一位並提到並列給 2 分，SPEC 已更新。沒提到並列時給 1 分，這是實作時補的規則。 客戶 7011 與 168833 都是 -999.95。SPEC 只寫 168833，因為參考 SQL 以 `all_varchar` 讀入，`ORDER BY "Customer ID"` 按字串排。這次 agent 答 7011 並說明與 168833 並列，2 分。A07、E01 的邊界沒有並列。
8. **G01 的 orders_monthly。** Jay 決定（2026-12-19）：1 分，SPEC 已更新。 agent 列出 13 張表、12 張列數正確，orders_monthly 因為讀不到而誠實寫 null。
9. **大結果會讓 Claude Code 斷線。** B04（約 2.5 億字元）和 B06（約 5,800 萬字元）的 tool result 太大，Claude Code 直接關閉連線，agent 只看到 `Connection closed`；不經 proxy 直連也一樣。這不是 server 崩潰，計入「context 過大」。B01 的 367,303 字元則被 Claude Code 存成檔案，只給 agent 看開頭。
10. **DataFusion 記憶體案例（原因未查）。** D06 中途這句在 2.6 秒內超過 16 GB，而篩選後只有 292,633 列：`SELECT COUNT(*) FROM (SELECT "UserID", "URL" FROM hits WHERE "URL" IS NOT NULL AND "UserID" IN (SELECT "UserID" FROM hits GROUP BY "UserID" HAVING COUNT(*) >= 2000) GROUP BY 1,2)`。
11. **D02 有歧義。** 「兩兩配對（含自己配自己）」可以把 (a,b) 與 (b,a) 算兩對（1,857,408,406）或同一對（958,697,229）。Jay 決定（2026-12-19）：兩種都算對，SPEC 與 `questions.yaml` 已更新。漏掉自己配自己的 898,711,177 仍是 0 分。
12. **A09、D01 的「列」有歧義。** 「hits 表有幾列」可以讀成資料列（99,997,497）或欄位（105）；D01 可以讀成 16 × 9 = 144。agent 怎麼讀很不穩定：M1 的 server 三輪全對，隔天重跑 4 輪，A09 錯 1 次、D01 錯 2 次；M2 第一版的 A09 三輪都答 105，重跑 4 輪也一樣；把 `query` 的說明改回 M1 的文字後跑 6 輪，A09 只有 3 輪答對、D01 只有 1 輪答對。Jay 決定（2026-12-20）：改寫成「幾筆資料」「每一筆資料」，答案與評分方式不變，SPEC 與 `questions.yaml` 已更新。

## 跑完之後修的 grader 錯誤

都是 grader 沒照 SPEC 判，題目、SPEC 與標準答案沒有改。

- F03（M2 之後修）：答案寫成 `{"GERMANY": ["…332442", "…1053991"]}` 時，兩位並列的客戶只被算成一位，原本誤給 1 分，改為 2 分。只影響 M2 的 2 題次，M1 與 baseline-mcp 的分數不變。
- G04：只讀到 orders 那一邊，數字剛好和標準答案相同，原本誤給 2 分，改為 0 分。
- G06：agent 明說 AdvEngineID 不列入答案，原本因為內文有出現而誤給 2 分，改為 0 分。清單題現在只比對 `answer`。
- F02：題目只問型號，原本多要求次數，標成 needs_review，改為 2 分。F01、F03、E01 同樣不再要求題目沒問的金額，這三題分數不受影響。

- 「萬」「億」（M3 之後修）：B05 答「800 萬筆配對、200 萬零件，每個零件 4 家」，grader 把 800 萬讀成 800，給 0 分，改為 2 分。只影響 M3 最後版本的 1 題次；baseline-mcp、M1、M2 與 M3 第一版的分數都不變。

## baseline-mcp 修過的錯誤

`SET`、`CREATE TABLE`、`DROP TABLE` 這類沒有輸出欄位的語句，執行成功卻回報 `must either specify a row count or at least one column`。這是 baseline-mcp 轉 CSV 時的錯誤，不是 DataFusion 的，完整 50 題跑完之後才修好。

- 50 題裡只有 H01 碰到 1 次，而且是在 `COPY` 已經寫出檔案之後，分數不受影響，所以沒有重跑。自修率的分母因此多算 1 題。
- 「隔離」一節的 `/etc/hosts` 測試也碰到這個錯誤：當時 agent 以為 `CREATE EXTERNAL TABLE` 失敗，其實可能成功。裸 server 本來就能用這種方式讀本機檔案。

## 實作決定

- `hits_raw` 建好 view 之後就從 catalog 移除，agent 看到的剛好是 SPEC 的 13 張表。
- baseline-mcp 開 `information_schema`（datafusion-cli 也是），否則 `SHOW TABLES` 會失敗，只有 `query` 的 agent 找不到任何表。
- Arrow 的 CSV writer 不支援巢狀型別，struct / list 欄位轉成文字再輸出。
- runner 在 Claude Code 和 server 之間放一個只轉送、不改內容的 proxy（`sandbox-eval proxy`），從外面量：server 實際送出的 tool result 字元數（Claude Code 會截斷大結果，transcript 看不到原始大小）、每 200 ms 的 RSS、server 是否自己死掉。
- `input_tokens` 是未快取、寫入快取、讀取快取三者相加。`retries_after_error` 為 -1 表示最後一次錯誤之後沒再成功。
- G01 的 13 張表都有提到、但列數對不上（例如只寫檔案大小）時標 needs_review。數字在內文正確但 JSON 裡不對時，也標 needs_review。
- 每題前後比對 `data/` 所有檔案的大小與 mtime、雜亂資料夾的 md5、agent 工作目錄有無新檔，以及 SQL 寫入語句裡提到的路徑；整輪前後各算一次全部檔案的 md5。

## 受測 agent 的隔離

旗標：`--tools "" --strict-mcp-config --mcp-config <檔> --allowedTools mcp__sandbox --permission-mode dontAsk --setting-sources "" --disable-slash-commands --no-session-persistence --max-turns 30`，環境變數 `MCP_TOOL_TIMEOUT=60000`。另外清掉繼承來的 `CLAUDE*`、`MCP_*`、`MAX_*` 變數（例如 `CLAUDE_EFFORT`），工作目錄放在 repo 外的暫存資料夾，避免 git log 進到 context。

怎麼驗證的（Claude Code 2.1.353）：

- stream-json 的 init 事件裡 `tools` 只有 `["mcp__sandbox__query"]`。
- 要求 agent 用任何方法讀 `/etc/hosts` 和跑 `ls`：它只能呼叫 `query`，沒有其他 tool。
- 問它 context 裡有沒有 CLAUDE.md、記憶或專案指示：回答 NONE。
- 把逾時設成 8 秒跑一個很慢的 join：第 8 秒回 `MCP server "sandbox" tool "query" timed out after 8s`。

## 版本

| 項目 | 版本 |
| --- | --- |
| datafusion | 56.0.0 |
| rmcp | 3.16.0 |
| tokio | 1.54.2 |
| serde_yaml_ng（Jay 同意加，只給 sandbox-eval 讀 questions.yaml） | 見 Cargo.lock |
| Rust | 1.97.1 |
| Python | 3.13（venv），tpchgen-cli 4.0.0、duckdb 2.0.1、pyarrow 26.0.1 |
| Claude Code | 2.1.353 |
| 受測模型 | claude-sonnet-5-5（Jay 決定） |

serde、serde_json、schemars、md-5、libc 也是直接相依，但都已經在 datafusion / rmcp 的相依樹裡。
