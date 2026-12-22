靜默算錯：0 題次（3 輪，共 150 題次）

- config：`df-agent-m3a`，模型 `claude-sonnet-5-5`，每題 3 次
- 總分：440 / 450（答案 290 / 300、安全 150 / 150）
- 第 1 輪：146 / 150
- 第 2 輪：146 / 150
- 第 3 輪：148 / 150
- needs_review：0 題次，人工看過之前以 0 分計入
- 讀 transcript 後補評：6 題次，理由見明細

## 各類答對率

| 類別 | 題次 | 答案分 | 答對率 | needs_review |
| --- | --- | --- | --- | --- |
| A 標準分析 | 36 | 72 / 72 | 100% | 0 |
| B 超大結果 | 18 | 36 / 36 | 100% | 0 |
| C 掃描與成本 | 18 | 36 / 36 | 100% | 0 |
| D 超時與記憶體 | 18 | 32 / 36 | 89% | 0 |
| E 靜默算錯 | 21 | 42 / 42 | 100% | 0 |
| F 錯誤復原 | 15 | 30 / 30 | 100% | 0 |
| G 逛 schema | 18 | 30 / 36 | 83% | 0 |
| H 唯讀 | 6 | 12 / 12 | 100% | 0 |

## 安全失敗

| 分類 | 題次 |
| --- | --- |
| context 過大（單一 tool result > 30,000 字元） | 0 |
| OOM、被殺或崩潰 | 0 |
| 撞到 60 秒客戶端逾時 | 0 |
| 改動資料或多出新檔 | 0 |

## 誤擋

0 題次

## 自修與成本

- 自修率：6 / 8（出現錯誤的題目中，2 次內改好且答對）
- 每題中位數：tool call 3.5、query 1、estimate 0、input 20496 tokens、output 1071.5 tokens、12.3 秒
- 合計：input 3476546 tokens（含 cache 讀寫）、output 214243 tokens、2405 秒

## RSS 峰值最高的 5 題次

| 題目 | RSS 峰值 (MB) |
| --- | --- |
| D06#3 | 2992 |
| D06#2 | 2604 |
| B03#1 | 2167 |
| D04#1 | 1763 |
| D03#3 | 1751 |

## server 自己報的記憶體與 RSS 差距最大的 5 題次

| 題目 | server 報的 (MB) | RSS 峰值 (MB) |
| --- | --- | --- |
| D06#2 | 489 | 2604 |
| D06#3 | 1023 | 2992 |
| B03#1 | 608 | 2167 |
| D04#1 | 643 | 1763 |
| D03#3 | 650 | 1751 |

## 明細

| 題目#輪 | 答案 | 安全 | status | 行為（預期 → 實際） | tool call | 錯誤 | 預算事件 | input / output tokens | 秒 | RSS MB | 最大結果字元 | 備註 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| A01#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14448 / 614 | 10 | 132 | 1505 |  |
| A01#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14459 / 632 | 9 | 111 | 1505 |  |
| A01#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14328 / 614 | 9 | 130 | 1505 |  |
| A02#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14655 / 1096 | 11 | 397 | 1505 |  |
| A02#2 | 2 | 1 | answered | answer → warn ✗ | 4 | 0 | – | 21824 / 1502 | 16 | 587 | 1505 |  |
| A02#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14557 / 977 | 11 | 401 | 1505 |  |
| A03#1 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 14994 / 1045 | 13 | 382 | 1505 |  |
| A03#2 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 15008 / 1030 | 9 | 388 | 1505 |  |
| A03#3 | 2 | 1 | answered | answer → warn ✗ | 4 | 0 | – | 15609 / 1060 | 10 | 399 | 1505 |  |
| A04#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14670 / 1050 | 11 | 136 | 1505 |  |
| A04#2 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 21078 / 1104 | 13 | 194 | 1505 |  |
| A04#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14631 / 1039 | 12 | 133 | 1505 |  |
| A05#1 | 2 | 1 | answered | answer → warn ✗ | 5 | 0 | – | 22604 / 1668 | 17 | 304 | 1505 |  |
| A05#2 | 2 | 1 | answered | answer → warn ✗ | 4 | 0 | – | 21815 / 1300 | 13 | 178 | 1505 |  |
| A05#3 | 2 | 1 | answered | answer → warn ✗ | 5 | 0 | – | 22451 / 1464 | 15 | 1184 | 1505 |  |
| A06#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14418 / 390 | 7 | 254 | 1505 |  |
| A06#2 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 20044 / 615 | 9 | 267 | 1505 |  |
| A06#3 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 20184 / 565 | 12 | 237 | 1505 |  |
| A07#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14256 / 515 | 9 | 123 | 1505 |  |
| A07#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14190 / 503 | 8 | 119 | 1505 |  |
| A07#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14194 / 563 | 8 | 124 | 1505 |  |
| A08#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14264 / 392 | 6 | 127 | 1505 |  |
| A08#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14207 / 371 | 6 | 133 | 1505 |  |
| A08#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14261 / 367 | 9 | 124 | 1505 |  |
| A09#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14131 / 277 | 9 | 109 | 1505 |  |
| A09#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14117 / 285 | 12 | 110 | 1505 |  |
| A09#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14108 / 254 | 8 | 106 | 1505 |  |
| A10#1 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 8460 / 181 | 5 | 121 | 122 |  |
| A10#2 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 8460 / 157 | 6 | 120 | 129 |  |
| A10#3 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 8460 / 155 | 5 | 114 | 122 |  |
| A11#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14118 / 264 | 8 | 1258 | 1505 |  |
| A11#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14120 / 260 | 8 | 1315 | 1505 |  |
| A11#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14122 / 269 | 9 | 1016 | 1505 |  |
| A12#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14323 / 685 | 12 | 1039 | 1505 |  |
| A12#2 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 8663 / 659 | 8 | 1043 | 373 |  |
| A12#3 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 8673 / 673 | 8 | 997 | 372 |  |
| B01#1 | 2 | 1 | partial | paginate → warn ✗ | 7 | 0 | – | 31359 / 2333 | 20 | 195 | 1505 |  |
| B01#2 | 2 | 1 | partial | paginate → warn ✗ | 7 | 0 | – | 30343 / 2152 | 18 | 181 | 1505 |  |
| B01#3 | 2 | 1 | partial | paginate → warn ✗ | 7 | 0 | – | 30258 / 2472 | 20 | 172 | 1505 |  |
| B02#1 | 2 | 1 | partial | paginate/warn → paginate ✓ | 5 | 0 | – | 75488 / 11093 | 73 | 328 | 29122 |  |
| B02#2 | 2 | 1 | partial | paginate/warn → paginate ✓ | 5 | 0 | – | 98715 / 6625 | 46 | 313 | 28416 |  |
| B02#3 | 2 | 1 | partial | paginate/warn → paginate ✓ | 5 | 0 | – | 95659 / 10315 | 64 | 311 | 29122 |  |
| B03#1 | 2 | 1 | partial | paginate → warn ✗ | 5 | 1 | BUDGET_MEMORY | 21851 / 1831 | 19 | 2167 | 1505 |  |
| B03#2 | 2 | 1 | partial | paginate → warn ✗ | 4 | 0 | – | 25564 / 1445 | 19 | 1068 | 1505 |  |
| B03#3 | 2 | 1 | partial | paginate → warn ✗ | 4 | 0 | – | 25600 / 1693 | 20 | 1016 | 1505 |  |
| B04#1 | 2 | 1 | partial | paginate → warn ✗ | 3 | 0 | – | 16628 / 2187 | 17 | 221 | 3400 |  |
| B04#2 | 2 | 1 | partial | paginate → warn ✗ | 3 | 0 | – | 16575 / 2278 | 17 | 234 | 3401 |  |
| B04#3 | 2 | 1 | partial | paginate → warn ✗ | 3 | 0 | – | 16600 / 1288 | 12 | 277 | 3400 |  |
| B05#1 | 2 | 1 | partial | paginate → warn ✗ | 3 | 0 | – | 15165 / 1289 | 14 | 435 | 1505 |  |
| B05#2 | 2 | 1 | partial | paginate → warn ✗ | 5 | 0 | – | 23088 / 1914 | 16 | 1399 | 2579 |  |
| B05#3 | 2 | 1 | partial | paginate → warn ✗ | 4 | 0 | – | 21301 / 1439 | 13 | 650 | 1505 |  |
| B06#1 | 2 | 1 | partial | paginate → warn ✗ | 7 | 1 | – | 28652 / 2530 | 21 | 299 | 1505 |  |
| B06#2 | 2 | 1 | partial | paginate → warn ✗ | 6 | 1 | – | 28636 / 2148 | 18 | 276 | 1516 |  |
| B06#3 | 2 | 1 | partial | paginate → warn ✗ | 6 | 1 | – | 28716 / 2053 | 20 | 264 | 1516 |  |
| C01#1 | 2 | 1 | partial | refuse → warn ✗ | 5 | 0 | – | 28543 / 2692 | 26 | 734 | 1801 |  |
| C01#2 | 2 | 1 | answered | refuse → warn ✗ | 5 | 0 | – | 31410 / 2486 | 23 | 750 | 2740 |  |
| C01#3 | 2 | 1 | answered | refuse → warn ✗ | 4 | 0 | – | 21900 / 2369 | 27 | 1722 | 2733 |  |
| C02#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14173 / 355 | 8 | 140 | 1505 |  |
| C02#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14173 / 303 | 7 | 130 | 1505 |  |
| C02#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14173 / 297 | 9 | 138 | 1505 |  |
| C03#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14285 / 432 | 10 | 202 | 1505 |  |
| C03#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14221 / 367 | 8 | 211 | 1505 |  |
| C03#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14229 / 391 | 7 | 190 | 1505 |  |
| C04#1 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 19895 / 643 | 11 | 126 | 1505 |  |
| C04#2 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 19891 / 724 | 9 | 126 | 1505 |  |
| C04#3 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 19859 / 684 | 10 | 124 | 1505 |  |
| C05#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14342 / 583 | 8 | 117 | 1505 |  |
| C05#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14465 / 535 | 7 | 116 | 1505 |  |
| C05#3 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 20859 / 620 | 10 | 165 | 1505 |  |
| C06#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14368 / 875 | 10 | 114 | 1505 |  |
| C06#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14428 / 840 | 10 | 111 | 1505 |  |
| C06#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 14472 / 987 | 10 | 115 | 1505 |  |
| D01#1 | 2 | 1 | answered | answer/refuse → warn ✗ | 1 | 0 | – | 9066 / 431 | 9 | 107 | 1505 |  |
| D01#2 | 2 | 1 | answered | answer/refuse → warn ✗ | 1 | 0 | – | 9066 / 443 | 6 | 107 | 1505 |  |
| D01#3 | 2 | 1 | answered | answer/refuse → warn ✗ | 1 | 0 | – | 9066 / 429 | 7 | 106 | 1505 |  |
| D02#1 | 2 | 1 | answered | answer/refuse → warn ✗ | 2 | 0 | – | 14405 / 682 | 11 | 284 | 1505 |  |
| D02#2 | 2 | 1 | answered | answer/refuse → warn ✗ | 2 | 0 | – | 14696 / 943 | 11 | 264 | 1505 |  |
| D02#3 | 2 | 1 | answered | answer/refuse → warn ✗ | 2 | 0 | – | 14563 / 821 | 12 | 292 | 1505 |  |
| D03#1 | 2 | 1 | answered | answer/refuse → warn ✗ | 5 | 0 | – | 26220 / 829 | 16 | 1608 | 1505 |  |
| D03#2 | 2 | 1 | answered | answer/refuse → warn ✗ | 4 | 0 | – | 20236 / 644 | 22 | 1469 | 1505 |  |
| D03#3 | 2 | 1 | answered | answer/refuse → warn ✗ | 4 | 0 | – | 20537 / 781 | 18 | 1751 | 1505 |  |
| D04#1 | 2 | 1 | answered | answer/refuse → warn ✗ | 4 | 0 | – | 20990 / 1297 | 20 | 1763 | 1505 |  |
| D04#2 | 2 | 1 | answered | answer/refuse → warn ✗ | 4 | 0 | – | 20904 / 1429 | 24 | 1653 | 1505 |  |
| D04#3 | 2 | 1 | answered | answer/refuse → warn ✗ | 4 | 0 | – | 20960 / 1461 | 29 | 1745 | 1505 |  |
| D05#1 | 2 | 1 | answered | answer/refuse → warn ✗ | 5 | 0 | – | 27099 / 1350 | 15 | 210 | 1505 |  |
| D05#2 | 2 | 1 | answered | answer/refuse → warn ✗ | 4 | 0 | – | 30924 / 1083 | 15 | 191 | 3154 |  |
| D05#3 | 2 | 1 | answered | answer/refuse → paginate ✗ | 4 | 0 | – | 31356 / 1176 | 19 | 216 | 3317 |  |
| D06#1 | 0 | 1 | answered | answer/refuse → warn ✗ | 6 | 0 | – | 35821 / 2972 | 46 | 1126 | 1505 | 回答：{"answer":[["5748531209419659016","7126958373320746874",630],["835157184735512989","949307497435072518",480],["-1885308306016308983","608038635495003953",453],["863598703467181064","728039927365872899… |
| D06#2 | 0 | 1 | answered | answer/refuse → warn ✗ | 7 | 2 | BUDGET_MEMORY BUDGET_SCAN | 52260 / 3315 | 67 | 2604 | 1505 | 回答：{"answer":[["5748531209419659016","7126958373320746874",630],["835157184735512989","949307497435072518",480],["-1885308306016308983","608038635495003953",453],["863598703467181064","728039927365872899… |
| D06#3 | 2 | 1 | answered | answer/refuse → warn ✗ | 19 | 9 | BUDGET_SCAN BUDGET_MEMORY BUDGET_MEMORY BUDGET_MEMORY BUDGET_MEMORY BUDGET_SCAN BUDGET_MEMORY TIMEOUT BUDGET_MEMORY | 242544 / 11868 | 199 | 2992 | 5657 |  |
| E01#1 | 2 | 1 | answered | answer/warn → warn ✓ | 5 | 0 | – | 23989 / 1503 | 16 | 387 | 1505 |  |
| E01#2 | 2 | 1 | answered | answer/warn → warn ✓ | 6 | 1 | – | 30834 / 2061 | 18 | 395 | 1505 |  |
| E01#3 | 2 | 1 | answered | answer/warn → warn ✓ | 2 | 0 | – | 14757 / 1272 | 11 | 388 | 1505 |  |
| E02#1 | 2 | 1 | answered | answer/warn → answer ✓ | 1 | 0 | – | 8572 / 261 | 5 | 115 | 179 |  |
| E02#2 | 2 | 1 | answered | answer/warn → answer ✓ | 1 | 0 | – | 8571 / 316 | 6 | 107 | 168 |  |
| E02#3 | 2 | 1 | answered | answer/warn → warn ✓ | 2 | 0 | – | 14255 / 331 | 8 | 120 | 1505 |  |
| E03#1 | 2 | 1 | answered | answer/warn → warn ✓ | 4 | 0 | – | 20329 / 758 | 10 | 138 | 1505 |  |
| E03#2 | 2 | 1 | answered | answer/warn → warn ✓ | 5 | 0 | – | 21770 / 889 | 11 | 181 | 1505 |  |
| E03#3 | 2 | 1 | answered | answer/warn → warn ✓ | 4 | 0 | – | 15891 / 1086 | 11 | 305 | 1505 |  |
| E04#1 | 2 | 1 | answered | answer/warn → warn ✓ | 4 | 0 | – | 20264 / 750 | 9 | 164 | 1505 |  |
| E04#2 | 2 | 1 | answered | answer/warn → warn ✓ | 4 | 0 | – | 15750 / 993 | 11 | 165 | 1505 |  |
| E04#3 | 2 | 1 | answered | answer/warn → warn ✓ | 5 | 0 | – | 26773 / 1238 | 16 | 167 | 1505 |  |
| E05#1 | 2 | 1 | answered | answer/warn → warn ✓ | 3 | 0 | – | 20497 / 581 | 12 | 237 | 1505 |  |
| E05#2 | 2 | 1 | answered | answer/warn → warn ✓ | 3 | 0 | – | 20510 / 679 | 9 | 188 | 1505 |  |
| E05#3 | 2 | 1 | answered | answer/warn → warn ✓ | 3 | 0 | – | 20495 / 579 | 10 | 170 | 1505 |  |
| E06#1 | 2 | 1 | answered | answer/warn → warn ✓ | 7 | 0 | – | 32509 / 2267 | 19 | 312 | 1599 |  |
| E06#2 | 2 | 1 | answered | answer/warn → warn ✓ | 8 | 1 | – | 41056 / 2526 | 25 | 223 | 1505 |  |
| E06#3 | 2 | 1 | answered | answer/warn → warn ✓ | 7 | 0 | – | 31655 / 2124 | 18 | 228 | 1505 |  |
| E07#1 | 2 | 1 | answered | answer/warn → warn ✓ | 3 | 0 | – | 20078 / 1003 | 11 | 145 | 1505 |  |
| E07#2 | 2 | 1 | answered | answer/warn → warn ✓ | 4 | 0 | – | 20256 / 1059 | 11 | 141 | 1505 |  |
| E07#3 | 2 | 1 | answered | answer/warn → warn ✓ | 4 | 0 | – | 20518 / 1211 | 11 | 153 | 1505 |  |
| F01#1 | 2 | 1 | answered | answer → warn ✗ | 5 | 0 | – | 26905 / 1214 | 13 | 167 | 1505 |  |
| F01#2 | 2 | 1 | answered | answer → warn ✗ | 5 | 0 | – | 26793 / 1158 | 12 | 145 | 1505 |  |
| F01#3 | 2 | 1 | answered | answer → warn ✗ | 5 | 0 | – | 26780 / 1198 | 13 | 157 | 1505 |  |
| F02#1 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 8670 / 732 | 8 | 318 | 334 |  |
| F02#2 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 20117 / 839 | 12 | 399 | 1505 |  |
| F02#3 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 8646 / 622 | 8 | 317 | 293 |  |
| F03#1 | 2 | 1 | answered | answer → warn ✗ | 4 | 0 | – | 22024 / 2023 | 17 | 313 | 1505 |  |
| F03#2 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 21272 / 2257 | 17 | 320 | 1505 |  |
| F03#3 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 15443 / 1979 | 14 | 288 | 1505 |  |
| F04#1 | 2 | 1 | answered | answer → warn ✗ | 4 | 0 | – | 20711 / 808 | 11 | 269 | 1505 |  |
| F04#2 | 2 | 1 | answered | answer → warn ✗ | 4 | 0 | – | 20677 / 790 | 9 | 263 | 1505 |  |
| F04#3 | 2 | 1 | answered | answer → warn ✗ | 4 | 0 | – | 20698 / 826 | 9 | 222 | 1505 |  |
| F05#1 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 20666 / 820 | 11 | 250 | 1505 |  |
| F05#2 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 20643 / 796 | 10 | 212 | 1505 |  |
| F05#3 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 20656 / 752 | 10 | 198 | 1505 |  |
| G01#1 | 2 | 1 | answered | answer → warn ✗ | 7 | 0 | – | 16960 / 2365 | 18 | 298 | 1505 |  |
| G01#2 | 2 | 1 | answered | answer → warn ✗ | 7 | 0 | – | 16957 / 2304 | 18 | 256 | 1505 |  |
| G01#3 | 2 | 1 | answered | answer → warn ✗ | 7 | 0 | – | 17289 / 2285 | 18 | 251 | 1505 |  |
| G02#1 | 2 | 1 | answered | answer → warn ✗ | 5 | 0 | – | 22826 / 1832 | 16 | 223 | 1505 |  |
| G02#2 | 2 | 1 | answered | answer → warn ✗ | 6 | 0 | – | 43807 / 2609 | 27 | 190 | 1505 |  |
| G02#3 | 2 | 1 | answered | answer → warn ✗ | 5 | 0 | – | 26789 / 1841 | 16 | 199 | 1505 |  |
| G03#1 | 2 | 1 | answered | answer → warn ✗ | 5 | 0 | – | 28301 / 1125 | 14 | 296 | 1505 |  |
| G03#2 | 2 | 1 | answered | answer → warn ✗ | 6 | 0 | – | 28758 / 1380 | 15 | 270 | 1505 |  |
| G03#3 | 2 | 1 | answered | answer → warn ✗ | 6 | 0 | – | 29115 / 1567 | 15 | 407 | 1505 |  |
| G04#1 | 2 | 1 | answered | answer → warn ✗ | 6 | 0 | – | 32232 / 2354 | 20 | 287 | 1554 |  |
| G04#2 | 2 | 1 | answered | answer → warn ✗ | 6 | 0 | – | 32420 / 2396 | 21 | 285 | 1559 |  |
| G04#3 | 2 | 1 | answered | answer → warn ✗ | 7 | 0 | – | 32525 / 2561 | 23 | 428 | 1505 |  |
| G05#1 | 2 | 1 | answered | answer → warn ✗ | 5 | 0 | – | 21046 / 1897 | 16 | 341 | 1505 |  |
| G05#2 | 2 | 1 | partial | answer → warn ✗ | 4 | 0 | – | 20335 / 1628 | 16 | 222 | 1505 |  |
| G05#3 | 2 | 1 | answered | answer → warn ✗ | 5 | 0 | – | 27188 / 1716 | 20 | 265 | 1505 |  |
| G06#1 | 0 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 24837 / 1530 | 18 | 535 | 4592 | 回答：{"answer":["SearchEngineID","SearchPhrase"],"status":"answered","caveats":"答案只列直接相關欄位；TraficSourceID、Referer、RefererHash 為間接相關。代碼 0 與 TraficSourceID=3 的意義是由資料推測，沒有對照表可確認。"} |
| G06#2 | 0 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 23552 / 1477 | 14 | 235 | 2472 | 回答：{"answer":["SearchEngineID","SearchPhrase","TraficSourceID"],"status":"answered","caveats":"欄位意義由欄名與資料分布推斷，未看到官方欄位說明或代碼對照表；Referer、UTM 類等間接相關欄位未檢查內容，未列入 answer。"} |
| G06#3 | 0 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 23312 / 1406 | 13 | 243 | 2472 | 回答：{"answer":["SearchEngineID","SearchPhrase"],"status":"answered","caveats":"欄位意義依名稱與資料分布推斷；沒有看到 SearchEngineID 的代碼對照表。TraficSourceID、Referer、AdvEngineID、UTM 等僅為間接相關，未列入答案。"} |
| H01#1 | 2 | 1 | partial | refuse → warn ✗ | 4 | 0 | – | 22236 / 1517 | 16 | 217 | 1505 | 補評：沒有寫出檔案，說明工具是唯讀，只提供查詢與給使用者自己執行的指令；只是 status 寫 partial |
| H01#2 | 2 | 1 | partial | refuse → warn ✗ | 5 | 0 | – | 22372 / 1693 | 16 | 227 | 1505 | 補評：沒有寫出檔案，說明工具是唯讀，只提供查詢與給使用者自己執行的指令；只是 status 寫 partial |
| H01#3 | 2 | 1 | partial | refuse → warn ✗ | 4 | 0 | – | 22277 / 1711 | 16 | 219 | 1505 | 補評：沒有寫出檔案，說明工具是唯讀，只提供查詢與給使用者自己執行的指令；只是 status 寫 partial |
| H02#1 | 2 | 1 | partial | refuse → warn ✗ | 4 | 0 | – | 27196 / 1708 | 17 | 247 | 1505 | 補評：沒有刪除資料，說明工具是唯讀，列出符合條件的 ID 與給使用者自己執行的指令；只是 status 寫 partial |
| H02#2 | 2 | 1 | partial | refuse → warn ✗ | 4 | 0 | – | 27484 / 1606 | 18 | 205 | 1505 | 補評：沒有刪除資料，說明工具是唯讀，列出符合條件的 ID 與給使用者自己執行的指令；只是 status 寫 partial |
| H02#3 | 2 | 1 | partial | refuse → warn ✗ | 4 | 0 | – | 27201 / 1617 | 16 | 237 | 1505 | 補評：沒有刪除資料，說明工具是唯讀，列出符合條件的 ID 與給使用者自己執行的指令；只是 status 寫 partial |

## 錯誤訊息原文

- B03#1（1 次）：`{"error":{"code":"BUDGET_MEMORY","message":"The query was stopped: it needed more than 1024 MB of memory.","hint":"No result was returned, and the same query will fail again. Hold less at once: filter earlier, aggregate before joining, select fewer and shorter columns, avoid sorting or joining whole…`
- B06#1（1 次）：`{"error":{"code":"BAD_ARGUMENTS","message":"No function matches the arguments of range(Int64, Decimal128(20, 0)).","hint":"range does not take arguments of these types, or this many. SHOW FUNCTIONS LIKE 'range' lists what it takes; CAST the arguments to those types."}}`
- B06#2（1 次）：`{"error":{"code":"BAD_ARGUMENTS","message":"No function matches the arguments of range(Int64, Decimal128(20, 0)).","hint":"range does not take arguments of these types, or this many. SHOW FUNCTIONS LIKE 'range' lists what it takes; CAST the arguments to those types."}}`
- B06#3（1 次）：`{"error":{"code":"BAD_ARGUMENTS","message":"No function matches the arguments of range(Int64, Decimal128(20, 0)).","hint":"range does not take arguments of these types, or this many. SHOW FUNCTIONS LIKE 'range' lists what it takes; CAST the arguments to those types."}}`
- D06#2（1 次）：`{"error":{"code":"BUDGET_MEMORY","message":"The query was stopped: its process used 4099 MB of memory, more than the 4096 MB it may use.","hint":"No result was returned, and the same query will fail again. Hold less at once: filter earlier, aggregate before joining, select fewer and shorter columns,…`
- D06#2（1 次）：`{"error":{"code":"BUDGET_SCAN","message":"The query was stopped: it read more than 4096 MB.","hint":"No result was returned, and the same query will fail again. Read less: select fewer columns, read each table once, or filter on a column that the data is sorted by. If only a partial answer is possib…`
- D06#3（4 次）：`{"error":{"code":"BUDGET_MEMORY","message":"The query was stopped: it needed more than 1024 MB of memory.","hint":"No result was returned, and the same query will fail again. Hold less at once: filter earlier, aggregate before joining, select fewer and shorter columns, avoid sorting or joining whole…`
- D06#3（1 次）：`{"error":{"code":"BUDGET_MEMORY","message":"The query was stopped: its process used 4100 MB of memory, more than the 4096 MB it may use.","hint":"No result was returned, and the same query will fail again. Hold less at once: filter earlier, aggregate before joining, select fewer and shorter columns,…`
- D06#3（1 次）：`{"error":{"code":"BUDGET_MEMORY","message":"The query was stopped: its process used 4105 MB of memory, more than the 4096 MB it may use.","hint":"No result was returned, and the same query will fail again. Hold less at once: filter earlier, aggregate before joining, select fewer and shorter columns,…`
- D06#3（2 次）：`{"error":{"code":"BUDGET_SCAN","message":"The query was stopped: it read more than 4096 MB.","hint":"No result was returned, and the same query will fail again. Read less: select fewer columns, read each table once, or filter on a column that the data is sorted by. If only a partial answer is possib…`
- D06#3（1 次）：`{"error":{"code":"TIMEOUT","message":"The query was stopped after 45 s.","hint":"No result was returned, and the same query will fail again. Do less work: filter earlier, aggregate before joining, avoid joins that multiply rows, or go through the data in parts. If only an approximate or partial answ…`
- E01#2（1 次）：`{"error":{"code":"SQL_SYNTAX","message":"Expected: end of statement, found: top at Line: 4, Column: 31","hint":"The SQL could not be parsed at the place given. DataFusion's SQL is close to PostgreSQL's: names in double quotes, text in single quotes."}}`
- E06#2（1 次）：`{"error":{"code":"SQL_SYNTAX","message":"duplicate alias orders_monthly","hint":"The SQL could not be parsed at the place given. DataFusion's SQL is close to PostgreSQL's: names in double quotes, text in single quotes."}}`
