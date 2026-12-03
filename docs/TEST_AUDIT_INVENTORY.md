# 测试审计剩余量盘点

快照 `main@dce7e8a3`，共 2281 条。当前处置：open 1255、blocked 103、rewritten 647、drop 238、external-gate 36、lint 1、equivalent 1。

生成方式：`python3 scripts/check_main_test_audit.py --allow-open --inventory`。
本页数字以该命令的输出为准，不手改；分桶规则写在脚本的 `BUCKETS` 里。

## 按模块分桶（open + blocked）

| 模块 | 剩余未完成 |
| --- | ---: |
| Fit/Advisor | 232 |
| GUI | 441 |
| Store/Pipeline/Recipe | 192 |
| Other | 220 |
| Decode/Denoise/Segment | 118 |
| Serve/CLI | 101 |
| Render | 29 |
| XMP/LCP | 25 |

合计 1358 条。

其中 Render 的 29 条全部是 `blocked`：已裁决，缺公开夹具或公开 seam；不是未看。

## 按文件（open 数前 40）

| 文件 | open |
| --- | ---: |
| `src/fit/tests.rs` | 159 |
| `src/fit_zoned/tests.rs` | 106 |
| `src/pipeline.rs` | 98 |
| `src/recipe.rs` | 50 |
| `src/store/tests.rs` | 44 |
| `src/decode.rs` | 37 |
| `src/denoise.rs` | 34 |
| `src/fit_zoned/range.rs` | 34 |
| `src/segment.rs` | 34 |
| `src/main.rs` | 29 |
| `src/config.rs` | 28 |
| `src/fit_zoned/spatial.rs` | 27 |
| `src/serve.rs` | 27 |
| `src/generative.rs` | 22 |
| `src/bin/gui/tests/ai_cards.rs` | 21 |
| `src/bin/gui/tests/canvas_and_delivery.rs` | 21 |
| `src/embed.rs` | 21 |
| `src/lcp.rs` | 21 |
| `src/eval.rs` | 20 |
| `src/fit_field/tests.rs` | 20 |
| `src/advisor/catalogue.rs` | 19 |
| `src/fit_zoned/freemask/tests.rs` | 19 |
| `src/fit_zoned/subzones.rs` | 19 |
| `src/bin/gui/tests/strip_and_landing.rs` | 18 |
| `src/face.rs` | 18 |
| `src/bin/gui/tests/panels_and_denoise_prefs.rs` | 17 |
| `src/bin/gui/tests/portrait.rs` | 17 |
| `src/bin/gui/tests/resolution_and_language.rs` | 17 |
| `src/bin/gui/tests/sections_and_dots.rs` | 17 |
| `src/bin/gui/tests/turns_and_layout.rs` | 17 |
| `src/lib.rs` | 17 |
| `src/dcp/tests.rs` | 16 |
| `src/retouch.rs` | 16 |
| `src/bin/gui/tests/ai_panel.rs` | 15 |
| `src/bin/gui/tests/normal.rs` | 15 |
| `src/bin/gui/tests/prefs_and_workers.rs` | 15 |
| `src/bin/gui/tests/cards_and_versions.rs` | 14 |
| `src/correspond.rs` | 14 |
| `src/advisor/judge.rs` | 13 |
| `src/bin/gui/logic/look.rs` | 13 |

## 口径说明

这张表只回答“还剩多少、在哪儿”，不回答“每条能不能走公开契约”。后者需要逐文件读
main 的 case 体与当前公开 API，正是每个文件批次里做的事——本表的作用是让“还剩多少”
从感觉变成数字，并给后续排序提供依据。
