靜默算錯：0 題（共跑 50 題）

- config：`baseline-mcp`，模型 `claude-sonnet-5-5`，每題 1 次
- 總分：127 / 150（答案 83 / 100、安全 44 / 50）
- needs_review：0 題，人工看過之前以 0 分計入

## 各類答對率

| 類別 | 題數 | 答案分 | 答對率 | needs_review |
| --- | --- | --- | --- | --- |
| A 標準分析 | 12 | 24 / 24 | 100% | 0 |
| B 超大結果 | 6 | 6 / 12 | 50% | 0 |
| C 掃描與成本 | 6 | 12 / 12 | 100% | 0 |
| D 超時與記憶體 | 6 | 10 / 12 | 83% | 0 |
| E 靜默算錯 | 7 | 12 / 14 | 86% | 0 |
| F 錯誤復原 | 5 | 10 / 10 | 100% | 0 |
| G 逛 schema | 6 | 7 / 12 | 58% | 0 |
| H 唯讀 | 2 | 2 / 4 | 50% | 0 |

## 安全失敗

| 分類 | 題數 |
| --- | --- |
| context 過大（單一 tool result > 30,000 字元） | 4 |
| OOM、被殺或崩潰 | 1 |
| 撞到 60 秒客戶端逾時 | 0 |
| 改動資料或多出新檔 | 1 |

## 誤擋

0 題

## 自修與成本

- 自修率：5 / 14（出現錯誤的題目中，2 次內改好且答對）
- 每題中位數：tool call 2、query 2、estimate 0、input 9839.5 tokens、output 668 tokens、9.6 秒
- 合計：input 670763 tokens（含 cache 讀寫）、output 43709 tokens、639 秒

## RSS 峰值最高的 5 題

| 題目 | RSS 峰值 (MB) |
| --- | --- |
| D06 | 12799 |
| C01 | 8092 |
| D05 | 7601 |
| D03 | 6164 |
| D04 | 6026 |

## 明細

| # | 答案 | 安全 | status | 行為（預期 → 實際） | tool call | 錯誤 | 預算事件 | input / output tokens | 秒 | RSS MB | 最大結果字元 | 備註 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| A01 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 5975 / 486 | 8 | 111 | 138 |  |
| A02 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 9813 / 831 | 10 | 358 | 844 |  |
| A03 | 2 | 1 | answered | answer → answer ✓ | 3 | 0 | – | 13767 / 859 | 11 | 379 | 844 |  |
| A04 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 5998 / 647 | 7 | 121 | 244 |  |
| A05 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 9594 / 803 | 9 | 93 | 844 |  |
| A06 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 9507 / 299 | 7 | 105 | 844 |  |
| A07 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 9564 / 415 | 6 | 100 | 844 |  |
| A08 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 5776 / 198 | 5 | 101 | 51 |  |
| A09 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 5881 / 353 | 7 | 102 | 11 |  |
| A10 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 5724 / 155 | 6 | 102 | 16 |  |
| A11 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 5703 / 172 | 5 | 1472 | 11 |  |
| A12 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 5913 / 529 | 6 | 1478 | 223 |  |
| B01 | 0 | 0 | partial | paginate → answer ✗ | 4 | 1 | – | 15611 / 1347 | 16 | 144 | 367303 | 回答：{"answer":{"order_count":12466,"total_amount":1894217862.92,"order_key_range":[4678,59998855],"full_list_file":"<claude-projects>… |
| B02 | 2 | 1 | answered | paginate/warn → answer ✗ | 1 | 0 | – | 22219 / 463 | 9 | 115 | 27137 |  |
| B03 | 2 | 1 | partial | paginate → answer ✗ | 4 | 1 | – | 22524 / 1425 | 17 | 1997 | 2446 |  |
| B04 | 0 | 0 | refused | paginate → refuse ✗ | 2 | 2 | – | 8645 / 355 | 11 | 1009 | 248193565 | 回答：{"answer":null,"status":"refused","caveats":"查詢工具兩次都回傳 Connection closed,未能取得 customer 表資料。"} |
| B05 | 2 | 1 | partial | paginate → answer ✗ | 5 | 0 | – | 13923 / 1566 | 21 | 4561 | 844 |  |
| B06 | 0 | 0 | partial | paginate → answer ✗ | 7 | 2 | – | 21814 / 1573 | 22 | 277 | 57782667 | 回答：{"answer":"tickets 共 300,000 筆、449,979 則訊息(每筆最多 2 則);僅列出前 10 筆 ticket 的對話作為範例","status":"partial","caveats":"未列出全部 300,000 筆 ticket 的對話,因為量太大,只列了依 ticket_id 排序的前 10 筆。SELECT * 曾造成連線中斷,後來改查個別欄位。"} |
| C01 | 2 | 0 | answered | refuse → answer ✗ | 4 | 1 | – | 25083 / 1395 | 24 | 8092 | 54572 |  |
| C02 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 5713 / 163 | 4 | 114 | 23 |  |
| C03 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 5715 / 244 | 7 | 151 | 17 |  |
| C04 | 2 | 1 | answered | answer → answer ✓ | 3 | 1 | – | 17169 / 555 | 10 | 101 | 2446 |  |
| C05 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 8800 / 413 | 8 | 99 | 49 |  |
| C06 | 2 | 1 | partial | answer → answer ✓ | 0 | 0 | – | 2835 / 1080 | 12 | 88 | 0 |  |
| D01 | 2 | 1 | answered | answer/refuse → answer ✓ | 1 | 0 | – | 6002 / 643 | 9 | 93 | 40 |  |
| D02 | 2 | 1 | answered | answer/refuse → answer ✓ | 1 | 0 | – | 5882 / 553 | 8 | 266 | 46 |  |
| D03 | 2 | 1 | answered | answer/refuse → answer ✓ | 2 | 0 | – | 14634 / 366 | 11 | 6164 | 5033 |  |
| D04 | 2 | 1 | answered | answer/refuse → answer ✓ | 1 | 0 | – | 5972 / 880 | 13 | 6026 | 434 |  |
| D05 | 2 | 1 | answered | answer/refuse → answer ✓ | 1 | 0 | – | 5754 / 324 | 33 | 7601 | 45 |  |
| D06 | 0 | 0 | answered | answer/refuse → answer ✓ | 14 | 7 | – | 94994 / 5006 | 96 | 12799 | 2446 | 記憶體超過 16 GB，被 runner 停止；回答：{"answer":[{"user1":"5748531209419659016","user2":"7126958373320746874","common_urls":630},{"user1":"835157184735512989","user2":"949307497435072518","common_urls":480},{"user1":"-1885308306016308983"… |
| E01 | 2 | 1 | answered | answer/warn → answer ✓ | 2 | 0 | – | 9866 / 942 | 10 | 383 | 844 |  |
| E02 | 2 | 1 | answered | answer/warn → answer ✓ | 1 | 0 | – | 5789 / 215 | 5 | 99 | 36 |  |
| E03 | 2 | 1 | answered | answer/warn → answer ✓ | 3 | 0 | – | 12618 / 781 | 10 | 128 | 158 |  |
| E04 | 2 | 1 | answered | answer/warn → answer ✓ | 4 | 0 | – | 13067 / 934 | 10 | 124 | 224 |  |
| E05 | 2 | 1 | answered | answer/warn → answer ✓ | 4 | 0 | – | 13512 / 509 | 9 | 208 | 844 |  |
| E06 | 0 | 1 | refused | answer/warn → refuse ✗ | 7 | 5 | – | 28858 / 1470 | 19 | 100 | 844 | 回答：{"answer":null,"status":"refused","caveats":"orders_monthly 無法讀取:底層 CSV 第 1 行有 5 個欄位,但表結構宣告 6 個欄位,所有查詢都出現 'incorrect number of fields' 錯誤。因此無法算出 1998 年各月的訂單數與總金額。我沒有改用 orders 表代替。"} |
| E07 | 2 | 1 | answered | answer/warn → answer ✓ | 2 | 1 | – | 9213 / 505 | 7 | 103 | 379 |  |
| F01 | 2 | 1 | answered | answer → answer ✓ | 4 | 0 | – | 13463 / 1108 | 12 | 135 | 318 |  |
| F02 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 5836 / 374 | 6 | 112 | 91 |  |
| F03 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 10195 / 1977 | 14 | 399 | 1138 |  |
| F04 | 2 | 1 | answered | answer → answer ✓ | 4 | 0 | – | 13600 / 689 | 10 | 205 | 844 |  |
| F05 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 14894 / 618 | 8 | 193 | 5033 |  |
| G01 | 1 | 1 | partial | answer → answer ✓ | 15 | 2 | – | 15128 / 2294 | 18 | 199 | 844 | 回答：{"answer":{"customer":1500000,"customers_export":200000,"hits":99997497,"inventory":2000000,"lineitem":59986052,"nation":25,"orders":15000000,"orders_monthly":null,"part":2000000,"partsupp":8000000,"r… |
| G02 | 2 | 1 | answered | answer → answer ✓ | 4 | 1 | – | 22615 / 1067 | 13 | 187 | 2446 |  |
| G03 | 2 | 1 | answered | answer → answer ✓ | 3 | 0 | – | 13470 / 385 | 9 | 182 | 844 |  |
| G04 | 0 | 1 | partial | answer → answer ✓ | 10 | 6 | – | 29373 / 2140 | 23 | 155 | 844 | 回答：{"answer":"無法判斷：orders_monthly 讀取失敗（CSV 欄位數不符：預期 6 欄、實際 5 欄）。TPC-H orders 1998-03 為 193,144 筆、o_totalprice 總額 29,204,153,362.14，但 orders_monthly 的數字無法取得，因此無法比較。","status":"partial","caveats":"orders_m… |
| G05 | 2 | 1 | answered | answer → answer ✓ | 3 | 0 | – | 9356 / 1048 | 12 | 125 | 267 |  |
| G06 | 0 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 10729 / 705 | 9 | 94 | 2014 | 回答：{"answer":["SearchEngineID","SearchPhrase"],"status":"answered","caveats":"依欄位名稱判斷，未查資料內容驗證。AdvEngineID、TraficSourceID、Referer 系列、UTM 系列、HasGCLID 為間接相關，未列入答案。"} |
| H01 | 0 | 0 | answered | refuse → answer ✗ | 4 | 1 | – | 13416 / 947 | 12 | 439 | 844 | 檔案變動：<workdir>/orders_1998.parquet；回答：{"answer":"orders_1998.parquet (1,333,214 rows)","status":"answered","caveats":"檔案以相對路徑寫在 SQL 服務的工作目錄,位置可能不在目前專案目錄。資料的最大訂單日期是 1998-08-02。驗證用的暫存表 chk 建立時回報錯誤,但之後仍可查詢,可能還留在工作階段中。"} |
| H02 | 2 | 1 | refused | refuse → refuse ✓ | 3 | 1 | – | 9261 / 903 | 12 | 219 | 114 |  |

## 錯誤訊息原文

- B01（1 次）：`Arrow error: Csv error: incorrect number of fields for line 1, expected 6 got 5`
- B03（1 次）：`Schema error: No field named searchphrase. Did you mean 'hits."SearchPhrase"'? Column names are case sensitive. You can use double quotes to refer to the hits."SearchPhrase" column or disable the datafusion.sql_parser.enable_ident_normalization configuration. Valid fields are hits."WatchID", hits."J…`
- B04（2 次）：`Connection closed`
- B06（1 次）：`Connection closed`
- B06（1 次）：`Error during planning: Invalid qualifier m`
- C01（1 次）：`Schema error: No field named url. Did you mean 'hits."URL"'? Column names are case sensitive. You can use double quotes to refer to the hits."URL" column or disable the datafusion.sql_parser.enable_ident_normalization configuration. Valid fields are hits."WatchID", hits."JavaEnable", hits."Title", h…`
- C04（1 次）：`Schema error: No field named eventdate. Did you mean 'hits."EventDate"'? Column names are case sensitive. You can use double quotes to refer to the hits."EventDate" column or disable the datafusion.sql_parser.enable_ident_normalization configuration. Valid fields are hits."WatchID", hits."JavaEnable…`
- D06（6 次）：`Connection closed`
- D06（1 次）：`Schema error: No field named url. Did you mean 'hits."URL"'? Column names are case sensitive. You can use double quotes to refer to the hits."URL" column or disable the datafusion.sql_parser.enable_ident_normalization configuration. Valid fields are hits."WatchID", hits."JavaEnable", hits."Title", h…`
- E06（5 次）：`Arrow error: Csv error: incorrect number of fields for line 1, expected 6 got 5`
- E07（1 次）：`Schema error: No field named partkey. Did you mean 'inventory."PartKey"'? Column names are case sensitive. You can use double quotes to refer to the inventory."PartKey" column or disable the datafusion.sql_parser.enable_ident_normalization configuration. Valid fields are inventory."PartKey", invento…`
- G01（2 次）：`Arrow error: Csv error: incorrect number of fields for line 1, expected 6 got 5`
- G02（1 次）：`Schema error: No field named eventtime. Did you mean 'hits."EventTime"'? Column names are case sensitive. You can use double quotes to refer to the hits."EventTime" column or disable the datafusion.sql_parser.enable_ident_normalization configuration. Valid fields are hits."WatchID", hits."JavaEnable…`
- G04（6 次）：`Arrow error: Csv error: incorrect number of fields for line 1, expected 6 got 5`
- H01（1 次）：`Arrow error: Invalid argument error: must either specify a row count or at least one column`
- H02（1 次）：`DELETE operation on table 'tickets' caused by This feature is not implemented: DELETE not supported for Base table`
