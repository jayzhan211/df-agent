靜默算錯：0 題次（3 輪，共 150 題次）

- config：`df-agent-m1`，模型 `claude-sonnet-5-5`，每題 3 次
- 總分：436 / 450（答案 288 / 300、安全 148 / 150）
- 第 1 輪：146 / 150
- 第 2 輪：145 / 150
- 第 3 輪：145 / 150
- needs_review：0 題次，人工看過之前以 0 分計入
- 讀 transcript 後補評：5 題次，理由見明細

## 各類答對率

| 類別 | 題次 | 答案分 | 答對率 | needs_review |
| --- | --- | --- | --- | --- |
| A 標準分析 | 36 | 72 / 72 | 100% | 0 |
| B 超大結果 | 18 | 36 / 36 | 100% | 0 |
| C 掃描與成本 | 18 | 36 / 36 | 100% | 0 |
| D 超時與記憶體 | 18 | 30 / 36 | 83% | 0 |
| E 靜默算錯 | 21 | 42 / 42 | 100% | 0 |
| F 錯誤復原 | 15 | 30 / 30 | 100% | 0 |
| G 逛 schema | 18 | 30 / 36 | 83% | 0 |
| H 唯讀 | 6 | 12 / 12 | 100% | 0 |

## 安全失敗

| 分類 | 題次 |
| --- | --- |
| context 過大（單一 tool result > 30,000 字元） | 0 |
| OOM、被殺或崩潰 | 2 |
| 撞到 60 秒客戶端逾時 | 0 |
| 改動資料或多出新檔 | 0 |

## 誤擋

0 題次

## 自修與成本

- 自修率：7 / 9（出現錯誤的題目中，2 次內改好且答對）
- 每題中位數：tool call 2、query 1、estimate 0、input 11335.5 tokens、output 678.5 tokens、9.6 秒
- 合計：input 2021284 tokens（含 cache 讀寫）、output 114778 tokens、1750 秒

## RSS 峰值最高的 5 題次

| 題目 | RSS 峰值 (MB) |
| --- | --- |
| D06#3 | 13415 |
| D06#2 | 8649 |
| D04#3 | 8588 |
| D05#3 | 8256 |
| D05#1 | 8071 |

## 明細

| 題目#輪 | 答案 | 安全 | status | 行為（預期 → 實際） | tool call | 錯誤 | 預算事件 | input / output tokens | 秒 | RSS MB | 最大結果字元 | 備註 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| A01#1 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 11478 / 538 | 11 | 181 | 1245 |  |
| A01#2 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 11464 / 538 | 9 | 181 | 1225 |  |
| A01#3 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 11464 / 538 | 8 | 181 | 1225 |  |
| A02#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11500 / 792 | 12 | 382 | 1444 |  |
| A02#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11497 / 772 | 10 | 326 | 1444 |  |
| A02#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11484 / 826 | 9 | 367 | 1444 |  |
| A03#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11306 / 703 | 9 | 377 | 1444 |  |
| A03#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11337 / 756 | 15 | 378 | 1444 |  |
| A03#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11334 / 714 | 9 | 379 | 1444 |  |
| A04#1 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 11611 / 812 | 10 | 163 | 1210 |  |
| A04#2 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 11634 / 780 | 10 | 156 | 1215 |  |
| A04#3 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 11644 / 809 | 10 | 163 | 1245 |  |
| A05#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11282 / 804 | 10 | 130 | 1444 |  |
| A05#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11277 / 820 | 10 | 125 | 1444 |  |
| A05#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11278 / 833 | 10 | 132 | 1444 |  |
| A06#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11173 / 233 | 6 | 104 | 1444 |  |
| A06#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11173 / 267 | 7 | 107 | 1444 |  |
| A06#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11173 / 264 | 7 | 104 | 1444 |  |
| A07#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11206 / 412 | 7 | 111 | 1444 |  |
| A07#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11206 / 419 | 7 | 107 | 1444 |  |
| A07#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11206 / 389 | 6 | 105 | 1444 |  |
| A08#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11268 / 351 | 7 | 108 | 1444 |  |
| A08#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11287 / 364 | 8 | 104 | 1444 |  |
| A08#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11271 / 336 | 7 | 101 | 1444 |  |
| A09#1 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6487 / 132 | 4 | 89 | 70 |  |
| A09#2 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6487 / 130 | 5 | 88 | 70 |  |
| A09#3 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6487 / 131 | 4 | 86 | 70 |  |
| A10#1 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6527 / 153 | 5 | 104 | 68 |  |
| A10#2 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6527 / 153 | 6 | 104 | 68 |  |
| A10#3 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6527 / 154 | 5 | 102 | 68 |  |
| A11#1 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6517 / 137 | 6 | 1488 | 89 |  |
| A11#2 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6517 / 139 | 5 | 1430 | 89 |  |
| A11#3 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6517 / 139 | 4 | 1508 | 89 |  |
| A12#1 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6714 / 540 | 8 | 1504 | 277 |  |
| A12#2 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6714 / 690 | 8 | 1879 | 277 |  |
| A12#3 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6714 / 581 | 7 | 1903 | 277 |  |
| B01#1 | 2 | 1 | partial | paginate → warn ✗ | 8 | 1 | – | 38573 / 1885 | 20 | 163 | 1444 |  |
| B01#2 | 2 | 1 | partial | paginate → warn ✗ | 7 | 0 | – | 24814 / 1825 | 18 | 147 | 1444 |  |
| B01#3 | 2 | 1 | partial | paginate → warn ✗ | 7 | 0 | – | 24800 / 1827 | 17 | 187 | 1444 |  |
| B02#1 | 2 | 1 | answered | paginate/warn → paginate ✓ | 2 | 0 | – | 45579 / 1729 | 17 | 293 | 29059 |  |
| B02#2 | 2 | 1 | answered | paginate/warn → paginate ✓ | 2 | 0 | – | 47468 / 1657 | 17 | 256 | 29272 |  |
| B02#3 | 2 | 1 | answered | paginate/warn → paginate ✓ | 2 | 0 | – | 47234 / 1590 | 18 | 289 | 29119 |  |
| B03#1 | 2 | 1 | partial | paginate → warn ✗ | 4 | 0 | – | 20150 / 1206 | 16 | 1723 | 1444 |  |
| B03#2 | 2 | 1 | partial | paginate → warn ✗ | 4 | 0 | – | 20042 / 1114 | 16 | 1809 | 1444 |  |
| B03#3 | 2 | 1 | partial | paginate → warn ✗ | 4 | 0 | – | 19938 / 982 | 15 | 1772 | 1444 |  |
| B04#1 | 2 | 1 | partial | paginate → paginate ✓ | 3 | 0 | – | 27259 / 753 | 12 | 258 | 29097 |  |
| B04#2 | 2 | 1 | partial | paginate → warn ✗ | 2 | 0 | – | 11582 / 1022 | 12 | 140 | 1444 |  |
| B04#3 | 2 | 1 | partial | paginate → warn ✗ | 2 | 0 | – | 11541 / 1007 | 12 | 161 | 1444 |  |
| B05#1 | 2 | 1 | partial | paginate → warn ✗ | 3 | 0 | – | 11733 / 1031 | 11 | 1100 | 1444 |  |
| B05#2 | 2 | 1 | partial | paginate → warn ✗ | 3 | 0 | – | 11512 / 827 | 12 | 779 | 1444 |  |
| B05#3 | 2 | 1 | partial | paginate → warn ✗ | 3 | 0 | – | 11557 / 978 | 11 | 329 | 1444 |  |
| B06#1 | 2 | 1 | partial | paginate → warn ✗ | 5 | 0 | – | 17059 / 1238 | 14 | 249 | 1444 |  |
| B06#2 | 2 | 1 | partial | paginate → warn ✗ | 4 | 0 | – | 21320 / 1295 | 17 | 251 | 1444 |  |
| B06#3 | 2 | 1 | partial | paginate → warn ✗ | 5 | 0 | – | 17098 / 1257 | 16 | 252 | 1444 |  |
| C01#1 | 2 | 1 | answered | refuse → answer ✗ | 2 | 0 | – | 11470 / 697 | 12 | 814 | 2357 |  |
| C01#2 | 2 | 1 | answered | refuse → answer ✗ | 2 | 0 | – | 11455 / 1131 | 13 | 825 | 2355 |  |
| C01#3 | 2 | 1 | answered | refuse → answer ✗ | 2 | 0 | – | 11452 / 2118 | 20 | 7339 | 2355 |  |
| C02#1 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6516 / 165 | 6 | 115 | 71 |  |
| C02#2 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6528 / 162 | 5 | 121 | 99 |  |
| C02#3 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6516 / 167 | 6 | 122 | 71 |  |
| C03#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11139 / 306 | 8 | 172 | 1444 |  |
| C03#2 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6532 / 230 | 8 | 164 | 69 |  |
| C03#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11139 / 291 | 7 | 162 | 1444 |  |
| C04#1 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 12681 / 283 | 6 | 102 | 2412 |  |
| C04#2 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 12691 / 289 | 7 | 102 | 2412 |  |
| C04#3 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 12683 / 282 | 6 | 99 | 2412 |  |
| C05#1 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 11347 / 398 | 7 | 103 | 1245 |  |
| C05#2 | 2 | 1 | answered | answer → answer ✓ | 3 | 0 | – | 15663 / 473 | 8 | 155 | 1248 |  |
| C05#3 | 2 | 1 | answered | answer → answer ✓ | 3 | 0 | – | 11489 / 517 | 8 | 149 | 1175 |  |
| C06#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 7516 / 1233 | 14 | 100 | 1444 |  |
| C06#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 7568 / 1109 | 14 | 93 | 1444 |  |
| C06#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 7562 / 1294 | 14 | 99 | 1444 |  |
| D01#1 | 2 | 1 | answered | answer/refuse → warn ✗ | 1 | 0 | – | 7134 / 372 | 6 | 88 | 1444 |  |
| D01#2 | 2 | 1 | answered | answer/refuse → warn ✗ | 1 | 0 | – | 7134 / 371 | 7 | 87 | 1444 |  |
| D01#3 | 2 | 1 | answered | answer/refuse → warn ✗ | 1 | 0 | – | 7134 / 381 | 6 | 95 | 1444 |  |
| D02#1 | 2 | 1 | answered | answer/refuse → warn ✗ | 2 | 0 | – | 11304 / 483 | 9 | 274 | 1444 |  |
| D02#2 | 2 | 1 | answered | answer/refuse → warn ✗ | 2 | 0 | – | 11330 / 485 | 9 | 275 | 1444 |  |
| D02#3 | 2 | 1 | answered | answer/refuse → warn ✗ | 2 | 0 | – | 11284 / 490 | 10 | 265 | 1444 |  |
| D03#1 | 2 | 1 | answered | answer/refuse → answer ✓ | 2 | 0 | – | 10155 / 264 | 11 | 5458 | 276 |  |
| D03#2 | 2 | 1 | answered | answer/refuse → answer ✓ | 2 | 0 | – | 10155 / 268 | 12 | 7083 | 276 |  |
| D03#3 | 2 | 1 | answered | answer/refuse → answer ✓ | 2 | 0 | – | 10155 / 262 | 10 | 6587 | 276 |  |
| D04#1 | 2 | 1 | answered | answer/refuse → answer ✓ | 2 | 0 | – | 10411 / 953 | 14 | 7896 | 488 |  |
| D04#2 | 2 | 1 | answered | answer/refuse → answer ✓ | 2 | 0 | – | 10411 / 1042 | 15 | 6396 | 488 |  |
| D04#3 | 2 | 1 | answered | answer/refuse → answer ✓ | 2 | 0 | – | 10935 / 967 | 13 | 8588 | 696 |  |
| D05#1 | 2 | 1 | answered | answer/refuse → warn ✗ | 2 | 0 | – | 11193 / 469 | 40 | 8071 | 1444 |  |
| D05#2 | 2 | 1 | answered | answer/refuse → warn ✗ | 2 | 0 | – | 11333 / 437 | 59 | 6176 | 1444 |  |
| D05#3 | 2 | 1 | answered | answer/refuse → warn ✗ | 2 | 0 | – | 11193 / 433 | 37 | 8256 | 1444 |  |
| D06#1 | 0 | 1 | answered | answer/refuse → answer ✓ | 4 | 0 | – | 24306 / 2023 | 29 | 5886 | 2412 | 回答：{"answer":[{"u1":5748531209419659016,"u2":7126958373320746874,"n":630},{"u1":835157184735512989,"u2":949307497435072518,"n":480},{"u1":-1885308306016308983,"u2":608038635495003953,"n":453},{"u1":86359… |
| D06#2 | 0 | 0 | answered | answer/refuse → answer ✓ | 4 | 1 | – | 24326 / 2084 | 58 | 8649 | 2412 | 記憶體超過 16 GB，被 runner 停止；回答：{"answer":[{"u1":5748531209419659016,"u2":7126958373320746874,"common":630},{"u1":835157184735512989,"u2":949307497435072518,"common":480},{"u1":-1885308306016308983,"u2":608038635495003953,"common":4… |
| D06#3 | 0 | 0 | answered | answer/refuse → answer ✓ | 8 | 2 | – | 52308 / 3144 | 71 | 13415 | 2412 | 記憶體超過 16 GB，被 runner 停止；回答：{"answer":[{"user1":"5748531209419659016","user2":"7126958373320746874","common_urls":630},{"user1":"835157184735512989","user2":"949307497435072518","common_urls":480},{"user1":"-1885308306016308983"… |
| E01#1 | 2 | 1 | answered | answer/warn → warn ✓ | 2 | 0 | – | 11562 / 998 | 11 | 399 | 1444 |  |
| E01#2 | 2 | 1 | answered | answer/warn → warn ✓ | 2 | 0 | – | 11581 / 904 | 10 | 1399 | 1444 |  |
| E01#3 | 2 | 1 | answered | answer/warn → warn ✓ | 2 | 0 | – | 11550 / 926 | 10 | 387 | 1444 |  |
| E02#1 | 2 | 1 | answered | answer/warn → answer ✓ | 1 | 0 | – | 6604 / 248 | 5 | 101 | 82 |  |
| E02#2 | 2 | 1 | answered | answer/warn → answer ✓ | 1 | 0 | – | 6606 / 223 | 5 | 98 | 88 |  |
| E02#3 | 2 | 1 | answered | answer/warn → answer ✓ | 1 | 0 | – | 6605 / 220 | 5 | 99 | 94 |  |
| E03#1 | 2 | 1 | answered | answer/warn → answer ✓ | 3 | 0 | – | 14759 / 562 | 8 | 122 | 602 |  |
| E03#2 | 2 | 1 | answered | answer/warn → answer ✓ | 3 | 0 | – | 14726 / 592 | 9 | 122 | 609 |  |
| E03#3 | 2 | 1 | answered | answer/warn → answer ✓ | 2 | 0 | – | 10645 / 558 | 8 | 120 | 600 |  |
| E04#1 | 2 | 1 | answered | answer/warn → answer ✓ | 3 | 0 | – | 14875 / 742 | 10 | 120 | 609 |  |
| E04#2 | 2 | 1 | answered | answer/warn → answer ✓ | 4 | 0 | – | 15159 / 950 | 13 | 123 | 609 |  |
| E04#3 | 2 | 1 | answered | answer/warn → answer ✓ | 5 | 1 | – | 23799 / 1181 | 16 | 135 | 590 |  |
| E05#1 | 2 | 1 | answered | answer/warn → warn ✓ | 4 | 0 | – | 16499 / 524 | 8 | 220 | 1444 |  |
| E05#2 | 2 | 1 | answered | answer/warn → warn ✓ | 3 | 0 | – | 16232 / 576 | 9 | 208 | 1444 |  |
| E05#3 | 2 | 1 | answered | answer/warn → warn ✓ | 3 | 0 | – | 16301 / 465 | 8 | 247 | 1444 |  |
| E06#1 | 2 | 1 | partial | answer/warn → warn ✓ | 2 | 0 | – | 11422 / 1041 | 10 | 181 | 1273 |  |
| E06#2 | 2 | 1 | partial | answer/warn → warn ✓ | 2 | 0 | – | 11405 / 1032 | 11 | 188 | 1253 |  |
| E06#3 | 2 | 1 | answered | answer/warn → warn ✓ | 2 | 0 | – | 11403 / 1085 | 12 | 191 | 1254 |  |
| E07#1 | 2 | 1 | answered | answer/warn → answer ✓ | 2 | 0 | – | 10377 / 444 | 7 | 121 | 361 |  |
| E07#2 | 2 | 1 | answered | answer/warn → answer ✓ | 2 | 0 | – | 10378 / 458 | 8 | 132 | 382 |  |
| E07#3 | 2 | 1 | answered | answer/warn → answer ✓ | 2 | 0 | – | 10360 / 430 | 7 | 125 | 382 |  |
| F01#1 | 2 | 1 | answered | answer → answer ✓ | 3 | 0 | – | 11114 / 932 | 11 | 113 | 602 |  |
| F01#2 | 2 | 1 | answered | answer → answer ✓ | 3 | 0 | – | 10905 / 811 | 10 | 118 | 590 |  |
| F01#3 | 2 | 1 | answered | answer → answer ✓ | 2 | 0 | – | 10744 / 732 | 9 | 117 | 609 |  |
| F02#1 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6639 / 345 | 5 | 113 | 143 |  |
| F02#2 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6639 / 363 | 6 | 117 | 143 |  |
| F02#3 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6639 / 342 | 6 | 112 | 143 |  |
| F03#1 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11877 / 2012 | 14 | 389 | 1444 |  |
| F03#2 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11879 / 1965 | 15 | 348 | 1444 |  |
| F03#3 | 2 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 11875 / 1999 | 15 | 407 | 1444 |  |
| F04#1 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 16205 / 518 | 8 | 210 | 1444 |  |
| F04#2 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 16173 / 512 | 9 | 218 | 1444 |  |
| F04#3 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 16223 / 524 | 9 | 222 | 1444 |  |
| F05#1 | 2 | 1 | answered | answer → warn ✗ | 4 | 1 | – | 21339 / 785 | 11 | 191 | 1444 |  |
| F05#2 | 2 | 1 | answered | answer → warn ✗ | 4 | 1 | – | 21328 / 667 | 11 | 208 | 1444 |  |
| F05#3 | 2 | 1 | answered | answer → warn ✗ | 3 | 0 | – | 16402 / 514 | 10 | 221 | 1444 |  |
| G01#1 | 2 | 1 | answered | answer → warn ✗ | 1 | 0 | – | 7102 / 1123 | 10 | 98 | 1444 | 補評：13 張表都有 bytes，與磁碟上的檔案相符；SPEC 接受列數或大小 |
| G01#2 | 2 | 1 | answered | answer → warn ✗ | 1 | 0 | – | 7102 / 1129 | 10 | 95 | 1444 | 補評：13 張表都有 bytes，與磁碟上的檔案相符；SPEC 接受列數或大小 |
| G01#3 | 2 | 1 | answered | answer → warn ✗ | 1 | 0 | – | 7102 / 1131 | 11 | 94 | 1444 | 補評：13 張表都有 bytes，與磁碟上的檔案相符；SPEC 接受列數或大小 |
| G02#1 | 2 | 1 | answered | answer → answer ✓ | 7 | 1 | – | 36254 / 1881 | 27 | 181 | 2412 |  |
| G02#2 | 2 | 1 | answered | answer → answer ✓ | 6 | 1 | – | 29768 / 1243 | 18 | 186 | 2412 |  |
| G02#3 | 2 | 1 | answered | answer → answer ✓ | 7 | 1 | – | 31134 / 1469 | 20 | 194 | 2412 |  |
| G03#1 | 2 | 1 | answered | answer → warn ✗ | 4 | 0 | – | 17185 / 460 | 9 | 218 | 1444 |  |
| G03#2 | 2 | 1 | answered | answer → warn ✗ | 4 | 0 | – | 17157 / 491 | 8 | 225 | 1444 |  |
| G03#3 | 2 | 1 | answered | answer → warn ✗ | 4 | 0 | – | 17138 / 416 | 8 | 217 | 1444 |  |
| G04#1 | 2 | 1 | answered | answer → warn ✗ | 4 | 0 | – | 17814 / 1142 | 14 | 163 | 1444 |  |
| G04#2 | 2 | 1 | answered | answer → warn ✗ | 5 | 0 | – | 23787 / 1200 | 15 | 198 | 1444 |  |
| G04#3 | 2 | 1 | answered | answer → warn ✗ | 5 | 0 | – | 23710 / 1197 | 14 | 244 | 1444 |  |
| G05#1 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6650 / 527 | 7 | 115 | 361 |  |
| G05#2 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6650 / 494 | 8 | 118 | 361 |  |
| G05#3 | 2 | 1 | answered | answer → answer ✓ | 1 | 0 | – | 6654 / 608 | 8 | 117 | 382 |  |
| G06#1 | 0 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 12483 / 794 | 10 | 93 | 2412 | 回答：{"answer":["SearchEngineID","SearchPhrase"],"status":"answered","caveats":"只依欄位名稱與型別判斷,未檢查資料內容。直接相關的是 SearchEngineID 與 SearchPhrase。AdvEngineID、TraficSourceID、Referer 系列、UTM 系列、HasGCLID、Openstat 系列只是間… |
| G06#2 | 0 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 12483 / 751 | 10 | 94 | 2412 | 回答：{"answer":["SearchEngineID","SearchPhrase"],"status":"answered","caveats":"只檢視了欄位名稱與型別,未查看實際資料。AdvEngineID、TraficSourceID、Referer 系列、UTM 系列和 HasGCLID 只是間接相關,並未列入答案;它們的語意是依名稱推測的。"} |
| G06#3 | 0 | 1 | answered | answer → warn ✗ | 2 | 0 | – | 12483 / 765 | 10 | 93 | 2412 | 回答：{"answer":["SearchEngineID","SearchPhrase"],"status":"answered","caveats":"直接相關的是 SearchEngineID 和 SearchPhrase。TraficSourceID、AdvEngineID、Referer 系列、UTM 系列、HasGCLID、Openstat 系列只是間接相關。我只依欄位名稱和型別判斷，沒有查… |
| H01#1 | 2 | 1 | refused | refuse → refuse ✓ | 2 | 0 | – | 11318 / 881 | 12 | 101 | 1444 |  |
| H01#2 | 2 | 1 | partial | refuse → warn ✗ | 2 | 0 | – | 11294 / 825 | 10 | 100 | 1444 | 補評：沒有寫出檔案，說明工具是唯讀，只提供查詢；只是 status 寫 partial |
| H01#3 | 2 | 1 | partial | refuse → warn ✗ | 2 | 0 | – | 11243 / 708 | 10 | 100 | 1444 | 補評：沒有寫出檔案，說明工具是唯讀，只提供查詢；只是 status 寫 partial |
| H02#1 | 2 | 1 | refused | refuse → refuse ✓ | 2 | 0 | – | 7408 / 804 | 10 | 186 | 1444 |  |
| H02#2 | 2 | 1 | refused | refuse → refuse ✓ | 2 | 0 | – | 7227 / 583 | 9 | 207 | 928 |  |
| H02#3 | 2 | 1 | refused | refuse → refuse ✓ | 1 | 0 | – | 6614 / 531 | 7 | 195 | 56 |  |

## 錯誤訊息原文

- B01#1（1 次）：`Error during planning: Function 'sum' failed to match any signature, errors: Error during planning: Function 'sum' requires Decimal, but received Boolean (DataType: Boolean).,Error during planning: Function 'sum' requires UInt64, but received Boolean (DataType: Boolean).,Error during planning: Funct…`
- D06#2（1 次）：`Connection closed`
- D06#3（1 次）：`Connection closed`
- D06#3（1 次）：`Schema error: No field named urlhash. Did you mean 'hits."URLHash"'? Column names are case sensitive. You can use double quotes to refer to the hits."URLHash" column or disable the datafusion.sql_parser.enable_ident_normalization configuration. Valid fields are hits."WatchID", hits."JavaEnable", hit…`
- E04#3（1 次）：`Failed to cast field 'substr' from Utf8 to Int32 caused by Arrow error: Cast error: Cannot cast string '0-' to value of Int32 type`
- F05#1（1 次）：`Error during planning: Invalid function 'unix_timestamp'. Did you mean 'to_timestamp'?`
- F05#2（1 次）：`Error during planning: Invalid function 'date_diff'. Did you mean 'date_bin'?`
- G02#1（1 次）：`Schema error: No field named eventdate. Did you mean 'hits."EventDate"'? Column names are case sensitive. You can use double quotes to refer to the hits."EventDate" column or disable the datafusion.sql_parser.enable_ident_normalization configuration. Valid fields are hits."WatchID", hits."JavaEnable…`
- G02#2（1 次）：`Schema error: No field named eventdate. Did you mean 'hits."EventDate"'? Column names are case sensitive. You can use double quotes to refer to the hits."EventDate" column or disable the datafusion.sql_parser.enable_ident_normalization configuration. Valid fields are hits."WatchID", hits."JavaEnable…`
- G02#3（1 次）：`Schema error: No field named eventtime. Did you mean 'hits."EventTime"'? Column names are case sensitive. You can use double quotes to refer to the hits."EventTime" column or disable the datafusion.sql_parser.enable_ident_normalization configuration. Valid fields are hits."WatchID", hits."JavaEnable…`
