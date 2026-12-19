# NOTES

M0 與 M1 的進度與觀察。規格以 `eval/SPEC.md` 為準；這裡只記實際做了什麼、和 SPEC 有什麼不同。

## 進度

- 2026-12-19 準備：repo 名稱 `df-agent`、路徑 `~/df-agent`（Jay 決定）。`eval/SPEC.md` 由 Claude Doc「Agent 查詢沙盒 M0：50 題 eval 規格與交接 prompt」匯出成 Markdown（原檔 sha256 `c16457781c42…`）。之後只依 Jay 的決定改過 D06、F01、G01、D02（見下方第 6–8、11 點）；Claude Doc 沒有同步修改。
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
2. **C06 對照組幾乎拿不到分。** 判定方式是「`query` 次數為 0」，但對照組只有 `query`，連看 metadata 或 EXPLAIN 都算一次。Jay 決定（2026-12-19）：M0 照字面執行，報表加註。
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

## 跑完之後修的 grader 錯誤

都是 grader 沒照 SPEC 判，題目、SPEC 與標準答案沒有改。

- G04：只讀到 orders 那一邊，數字剛好和標準答案相同，原本誤給 2 分，改為 0 分。
- G06：agent 明說 AdvEngineID 不列入答案，原本因為內文有出現而誤給 2 分，改為 0 分。清單題現在只比對 `answer`。
- F02：題目只問型號，原本多要求次數，標成 needs_review，改為 2 分。F01、F03、E01 同樣不再要求題目沒問的金額，這三題分數不受影響。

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
