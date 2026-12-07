# Main 分支测试保护审计

审计基线：

- 来源：`main@dce7e8a3594850bdaf6d05b2f50eb60dc6804414`
- 当前工作树：`refactor/typed-routing`；逐 case 状态以
  `docs/main_test_case_audit.tsv` 为准
- 日期：2026-12-03

本审计把 `main` 当作行为事实来源，不把旧测试代码当作可直接复制的资产。每个旧
case 最终必须归入以下一种状态：

- `equivalent`：当前已有公开行为测试逐条执行了旧断言所表达的产品契约。
- `rewritten`：旧行为有价值，但已改写为公开 API、文件结果、错误或可见 UI 测试。
- `lint`：旧断言只约束依赖、模块边界或禁用 API，并已有编译器、类型、可见性或
  Clippy 执行者。
- `drop`：旧断言只锁定私有字段、helper、调用顺序、源码文本或重构中间态，没有
  独立产品故障语义。
- `external-gate`：行为有价值，但依赖付费、真实语料、平台或长时间资源，保留明确
  启用方式。
- `blocked`：已经逐条裁决，但缺公开夹具、公开 seam 或需要生产决定；它不是“还没
  看”，也不是完成，默认门禁仍然失败。

`equivalent` 不能只靠相似的测试名认定。旧 case 中每条断言必须能指出当前执行者；
任一断言没有执行者时，只能标为 `rewritten` 待完成或 `drop` 并说明为什么不是产品
契约。

## Inventory

解析全部 Rust `#[test]` 后：

- `main`：2,281 cases，约 11,399 个断言宏，445 个显式或 feature-gated case。
- 当前工作树：1,149 个 `#[test]`，59 个显式 ignore；逐 case 状态以 TSV 为准。
- 名称完全相同的 case 只有 1 个；不能按名称自动宣称其余 case 已覆盖。

完整逐 case 数据位于 `docs/main_test_case_audit.tsv`。默认运行
`python3 scripts/check_main_test_audit.py` 会拒绝漏项、重复项、无证据裁决和任何
`open`；目标推进期间可用 `--allow-open` 查看真实剩余量，但该模式不能作为完成门。
新增测试的 mutation 证据在 `docs/main_test_mutation_evidence.tsv`；
`python3 scripts/check_main_test_audit.py --base <rev>` 会拒绝没有 `caught` 证据的
新测试，以及指向已不存在测试的旧证据。每条证据还必须带 `find` / `replace` 两列：
生产文件里要替换的原文，和替换成的文本。`python3 scripts/replay_mutation_evidence.py`
会逐行应用、要求测试变红、还原、再要求变绿，所以证据不再是一次性文字。

147 条 `blocked` 按决定分布：`needs-harness` 74、`needs-public-door` 65、
`mixed-source-scan` 4、`internal-layout` 3、`needs-platform-lane` 1。集中处：
`src/store/tests.rs` 29、`src/fit_zoned/tests.rs` 23、`src/fit/tests.rs` 20、
`src/pipeline.rs` 13、`src/render/tests/geometry_and_lens.rs` 10、
`src/advisor/judge.rs` 9。`needs-public-door` 的每一行都是一个待做的接口决定：
要么在公开面开这个观察点，要么确认这个行为只属于内部。

`blocked` 行必须带 `decision`，取值 `needs-public-door`（观察点本身是私有）、
`needs-harness`（公开面够，但缺夹具或假模型）、`internal-layout`（行为只关于内部
磁盘布局）、`needs-platform-lane`、`mixed-source-scan`。没有决定就不算裁决过。

当前校验结果：2,281 行与 main snapshot 精确一致，819 条 `rewritten`、1 条
`equivalent`、1 条 `lint`、270 条 `drop`、38 条 `external-gate`、1,005 条 `open`、
147 条 `blocked`；证据 191 条，其中 13 条可自动重放。
`rewritten` 与 `equivalent` 的 `current_evidence` 必须解析到当前树里真实的
`#[test]`；指向审计文档本身或已改名测试会直接校验失败。

| 家族 | main cases | main 断言宏 | gated | 状态 |
| --- | ---: | ---: | ---: | --- |
| GUI | 444 | 2,538 | 1 | 审计中 |
| Render | 350 | 1,403 | 1 | 审计中 |
| XMP | 242 | 1,479 | 0 | 待审计 |
| Fit Zoned | 241 | 1,168 | 240 | 审计中 |
| Fit | 169 | 845 | 169 | 审计中 |
| Store | 103 | 545 | 0 | 待审计 |
| Pipeline | 98 | 532 | 0 | 待审计 |
| Recipe | 50 | 322 | 0 | 待审计 |
| Denoise | 48 | 167 | 0 | 待审计 |
| Advisor | 39 | 222 | 0 | 待审计 |
| Decode | 37 | 163 | 0 | 待审计 |
| Segment | 34 | 150 | 34 | 待审计 |
| Config | 32 | 157 | 0 | 待审计 |
| CLI main | 29 | 146 | 0 | 待审计 |
| Serve | 27 | 162 | 0 | 待审计 |
| Generative | 22 | 93 | 0 | 待审计 |
| Stack | 22 | 72 | 0 | 待审计 |
| Embed | 21 | 99 | 0 | 待审计 |
| LCP | 21 | 73 | 0 | 待审计 |
| Eval | 20 | 123 | 0 | 待审计 |
| Fit Field | 20 | 79 | 0 | 待审计 |
| 其余 27 个小家族 | 182 | 766 | 0 | 待审计 |

这里的数量仅用于证明 inventory 完整，不是质量指标，也不是迁移目标。

### 架构断言的当前归属

当前只有 `the_logic_layer_is_headless` 归为 `lint`：执行者是社区 Clippy 的
`disallowed-types` / `disallowed-methods`，并由 `src/bin/gui/main.rs` 对 `logic` module
scoped deny。此前依赖自建源码正则脚本的 12 条 main cases 已全部重新标为 `open`；
调用顺序、函数名、邻近行和文件位置扫描不能证明 Rust 架构，也不能替代资源、刷新、
并发或文件结果的公开行为。

`src/bin/gui/tests/architecture.rs::the_migrated_panels_stay_behind_the_seam` 没有被伪标
完成：当前 `panels/` 仍存在直接写 dirty/toast/store 和 `start_*` 的生产路径。它是
架构事实而非行为测试，但新增等价 lint 会在当前代码上失败；修复需要生产重构，与
本 goal 的“不得为测试修改生产代码”冲突，因此保持 `open`，而不是复制源码扫描或
静默删除。

## 已裁决

### Fit：identity pair

- Main case：`src/fit/tests.rs::identity_fit_is_near_neutral`
- 当前 case：`tests/fit_workflow.rs::an_identity_pair_delivers_a_neutral_fit_without_a_terminal_reset`
- 状态：`rewritten`
- Gate：`scripts/fit_battery.sh`

逐断言映射：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| rationale 不含 `do-no-harm terminal case` | 同一公开 rationale 断言 | 保留；防止坏解被终端重置伪装成成功 |
| exposure 接近 0 | 实际交付预览与输入的平均绝对像素差 `< 0.5` | 改写；不锁具体 slider 分解 |
| contrast/highlights/shadows/whites/blacks/saturation 各自接近 0 | 同一最终像素断言 | 改写；用户契约是 identity look 不变，不是 solver 必须选择某组内部参数 |
| `err_after < 0.02` | 实际调用 `render::develop_preview` 后比较交付像素 | 改写；真实交付优先于 solver 自报指标 |

Mutation 证据：临时让公开 `fit_recipe` 返回前强制 `exposure_ev = 1.0`，当前 case 在
“identity fit changed the delivered pixels”断言处失败；恢复后通过。最终生产 Rust 无
该 mutation。

### Fit：engine-render round trip

- Main case：`src/fit/tests.rs::roundtrip_recovers_tone_and_saturation`
- 当前 case：`tests/fit_workflow.rs::fitting_an_engine_render_reproduces_its_delivered_look`
- 状态：`rewritten`
- Gate：`scripts/fit_battery.sh`

逐断言映射：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| exposure 接近 `0.35` | 无直接 slider 断言 | 删除实现绑定；多个等价 recipe 可以交付相同 look |
| contrast 位于 `3..45` | 无直接 slider 断言 | 同上 |
| highlights 位于 `-50..-8` | 无直接 slider 断言 | 同上 |
| saturation 位于 `5..30` | 无直接 slider 断言 | 同上 |
| `err_after` 至少减半 | 对真实 fitted preview 与 target 的平均绝对像素误差至少减半 | 改写为实际交付结果 |

Mutation 证据：临时让公开 `fit_recipe` 丢弃求解结果并返回 `EditRecipe::default()`，
当前 case 在 `before=8.799 after=8.799` 的交付像素断言处失败；恢复后通过。最终生产
Rust 无该 mutation。

### Fit：haze 可见结果

- Main case：`src/fit/tests.rs::the_haze_pairs_broken_identification_falls_back_and_still_fits`
- 当前 case：`tests/fit_workflow.rs::fitting_a_hazy_render_removes_most_of_the_visible_gap`
- 状态：`rewritten`
- Gate：`scripts/fit_battery.sh`

逐断言映射：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| 私有 `neutral_gate_misprediction` 超过内部阈值 | 无直接断言 | `drop`；它只指定当前识别算法，不能独立说明产品坏了 |
| `report.err_after < 0.35 * report.err_before` | 对真实 fitted preview 与 clean target 的平均绝对像素差 `< 0.35 * before` | 改写；验收真实交付而非 solver 自报指标 |

Mutation 证据：临时让公开 `fit_recipe` 丢弃求解 recipe，当前 case 在
`before=25.248 after=25.248` 的交付断言处失败；恢复后通过。

`src/fit/tests.rs::hazy_to_clean_fit_stays_sane` 尚未完全裁决：其“拟合不得恶化”的断言
已由当前 case 执行；具体 slider 不得接近极值和逐 hue-band 的最终颜色约束仍需分别
判断是公开可编辑性契约还是内部参数偏好，不能用本 case 提前勾销。

### Fit：局部暖化不得污染未变天空

- Main case：`src/fit/tests.rs::warm_rock_cast_must_not_violet_the_pale_sky`
- 当前 case：`tests/fit_workflow.rs::fitting_warm_rocks_does_not_turn_the_unchanged_sky_purple`
- 状态：`rewritten`
- Gate：`scripts/fit_battery.sh`

逐断言映射：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| 天空区域必须含可测色像素 | 测试 oracle `mean_hue` 明确拒绝无色 premise | 保留 premise |
| 交付天空平均 hue 与目标天空相差 `< 30°` | 同一最终像素 hue 断言 | 保留产品行为，不调用私有 hue/veto helper |
| Fit 不得使整幅结果更差 | 实际交付与 target 的像素误差不超过未编辑 source | 保留 |

Mutation 证据：临时向公开 `fit_recipe` 的返回 recipe 注入强红曲线，交付天空从
`213.9°` 移到 `348.7°`，当前 case 在 hue 断言处失败；恢复后通过。

`src/fit/tests.rs::foreign_hue_veto_measures_real_canyon_reconstruction` 中关于私有
`foreign_share`、`evidence_model` 和 veto helper 的断言归为 `drop`；其产品结果分别
由 haze 可见改进和 unchanged-sky case 执行。它关于 unsupported pixels 是否参与
内部 veto 的单独算法事实，仍需从公开 Fit 结果构造反例后才能认定已覆盖。

### Fit：光源变化使用可编辑 White Balance

- Main case：`src/fit/tests.rs::a_full_mode_pair_whose_light_changed_colour_gets_a_white_balance`
- 当前 case：`tests/fit_workflow.rs::fitting_an_illuminant_change_uses_white_balance_and_improves_the_delivery`
- 状态：`rewritten`
- Gate：`scripts/fit_battery.sh`

逐断言映射：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| 同帧光源变化处于 Full mode / pixel pairing | 无直接 mode/pairing 断言 | `drop`；这是当前求解路线，不是用户结果 |
| 暖化目标得到 `temperature_k > 5500` | 同一公开 recipe 字段断言 | 保留；White Balance 是用户可编辑契约 |
| report 含 WB cells-vouched、且不含 cells-refused | 实际 fitted preview 必须比中性 preview 更接近目标 | 改写；先验 helper verdict 不替代交付结果 |

Mutation 证据：临时清空公开 `fit_recipe` 返回 recipe 的 `temperature_k`，当前 case
在“warmer illuminant change was not represented as editable white balance”断言处失败；
恢复后通过。

`a_full_mode_white_balance_ships_only_where_the_target_cells_vouch_it` 中 identity 不得
发明 illuminant 的公开语义尚未由本 case 勾销；其私有 cell-vouch 方向断言不直接
迁移。

### Fit：结构变化必须诚实披露

- Main cases：
  - `src/fit/tests.rs::content_divergence_fires_on_flat_sky_to_cloud_deck`
  - `src/fit/tests.rs::atmosphere_rationale_names_unrecoverable_structure_and_discloses_d`
- 当前 case：`tests/fit_workflow.rs::a_changed_sky_structure_is_disclosed_as_unrecoverable`
- 状态：`rewritten`
- Gate：`scripts/fit_battery.sh`

逐断言映射：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| 私有 divergence reading 超过内部阈值 | `FitReport.mode == Atmosphere` | 改写为公开选择结果 |
| rationale 明说 structure cannot be reconstructed | 同一公开 rationale 断言 | 保留 |
| rationale 中内部 `D={value}` 与私有 reading 完全一致 | 无直接数值断言 | `drop`；内部诊断数值可重标定，诚实披露仍受保护 |
| Atmosphere confidence note 存在 | 暂无执行者 | 保留为后续 disclosure 审计，不能由当前 case 勾销 |

Mutation 证据：临时把公开 `fit_recipe` 返回的 mode 强制为 `Full`，当前 case 在
`Full != Atmosphere` 处失败；恢复后通过。

### Fit：不同画幅的参考图

- Main case：`src/fit/tests.rs::a_differently_shaped_reference_is_warned_about_not_refused`
- 当前 cases：
  - `tests/fit_workflow.rs::a_differently_shaped_reference_has_a_typed_disclosure`
  - `tests/fit_workflow.rs::a_differently_shaped_reference_returns_a_bounded_fit`
- 状态：`rewritten`
- Gate：`scripts/fit_battery.sh`

原 case 有“披露”和“仍返回结果但限制 confidence”两个主张，按一 case 一主张拆开。

逐断言映射：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| 私有 `same_frame_plausible` 对 crop/resize 的真假 | 无直接 helper 断言 | `drop`；公开 Fit 结果决定用户行为 |
| typed `FIT_NOTE_NOT_SAME_FRAME` 存在 | `...has_a_typed_disclosure` | 保留；本地化视图读取 typed note |
| `err_after` 有限、仍返回 recipe | `...returns_a_bounded_fit` | 保留 |
| mismatched frame confidence 不超过 0.5 | `...returns_a_bounded_fit` | 保留公开可信度契约 |
| same-frame fixture 可高于 0.5 | 尚无执行者 | 不能由 mismatch case 勾销；留给 confidence 对照审计 |
| confidence 不低于内部 floor | 无直接断言 | `drop`；内部标定可调整，只保留“不伪报高置信且不拒绝” |

Mutation 证据：

- 删除返回 report 的 `FIT_NOTE_NOT_SAME_FRAME` typed note 时，disclosure case 失败。
- 强制把返回 confidence 写成 `0.9` 时，bounded-fit case 在高置信断言处失败。
- 两次 mutation 均已恢复，生产 Rust 无残留 diff。

### Fit：相反颜色族由分色控件交付

- Main case：`src/fit/tests.rs::per_band_colour_is_solved_from_two_sided_population_evidence`
- 当前 case：`tests/fit_workflow.rs::opposite_colour_family_changes_are_delivered_as_editable_band_controls`
- 状态：`rewritten`
- Gate：`scripts/fit_battery.sh`

逐断言映射：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| fixture 走 Full mode | 无直接 mode 断言 | `drop`；用户契约是交付的 editable look |
| Green saturation 恢复负向、Blue 恢复正向且达到主要幅度 | 同一公开 HSL recipe 方向/幅度断言 | 保留 |
| global saturation 接近 0 | 无直接断言 | `drop`；若最终 look 和分色可编辑性正确，不限制等价的全局补偿 |
| report 自报 error 下降 | 对真实 delivered preview 与 target 的像素误差下降 | 改写 |
| typed note 枚举 Green/Blue 移动 | 暂无执行者 | 保留为后续 disclosure 审计，不能由当前 case 勾销 |

Mutation 证据：临时把公开 `fit_recipe` 返回 recipe 的 HSL 全部清零，当前 case 在
Green/Blue 分色断言处失败；恢复后通过。

下列 main case 与它有关但尚未被提前勾销：

- `a_one_sided_band_is_refused_by_name_never_read_as_equal`：需要公开的单边 band 拒绝与
  typed disclosure。
- `a_band_rotated_a_few_degrees_is_solved_back_to_that_band_and_no_other`：Hue 轴的独立
  inverse problem。
- `a_band_whose_ranges_ask_opposite_rotations_ships_nothing`：同一 band 内相反请求的拒绝。
- `hsl_band_budget_is_monotone_across_the_three_strength_stops`：强度 dial 对交付幅度的
  实际影响，不能只测 `FitBudget` 数值。

### Fit Zoned / XMP：zone 跨 sidecar 的交付一致性

- Main case：`src/fit_zoned/tests.rs::a_zone_survives_the_sidecar_round_trip_byte_for_byte`
- 当前 case：`tests/fit_workflow.rs::a_fitted_zone_survives_xmp_as_the_same_delivered_pixels`
- 状态：`rewritten`
- Gate：`scripts/fit_battery.sh`（Unix）

当前 case 通过公开 `fit_recipe_zoned → recipe_to_xmp → xmp_to_recipe →
develop_preview`。测试只补回产品契约明确要求本机重新生成的 AI raster；不调用
main 的私有 `attach_zones`、`ai_mask_xml` 或 `mask_weight` helper。

逐断言映射：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| zoned fit 确实产生 Select Sky carrier | 从公开 report 选取 `ZoneSky` AI mask | 保留 premise |
| 反转 Land zone 的标准 XMP bit 写为 net inversion | 公开 XMP 文本含 `Mask/Image` 与 `crs:MaskInverted="true"` | 保留 Lightroom 互操作文件契约 |
| AI raster 在自家读取后需要重新生成/补回 | 读取后显式补回同一 raster | 保留公开设计，不把缺失 raster 当失败 |
| sidecar 前后 render 字节一致 | `delivered == expected` | 保留最终产品结果 |
| main 中关于具体内部 geometry/adjustment 两位各放在哪里的断言 | 无直接私有字段断言 | 由公开 XMP spelling 与最终像素共同替代 |

Mutation 过程也验证了 fixture：

1. 初版 fixture 没有固定 geometry-owned bit，同一 writer mutation 仍通过，因此不计
   保护。
2. 将 carrier 归一为 geometry 不反转、adjustment 反转后，基线通过。
3. 临时把 `lr_net_inverted` 改成只写 geometry bit 时，case 在公开 XMP
   `MaskInverted` 断言处失败；恢复后通过。

## Render 已裁决

以下 case 全部从公开 `render::develop_preview` 进入，不复制 main 的
`apply_develop_anon`、`apply_dehaze`、`apply_hsl`、LUT 或 mask-weight helper。

### Neutral develop

- Main case：`src/render/tests/dehaze_texture_clarity.rs::neutral_recipe_is_near_identity`
- 当前 case：`tests/render_behavior.rs::a_neutral_recipe_preserves_the_delivered_pixels`
- 状态：`rewritten`
- 映射：main 对两个 float 像素逐通道容差 `< 0.02`；当前改为合成 32×24 RGB
  图像，公开预览交付逐通道最大偏移不超过一个 8-bit code。
- Mutation：公开 preview 入口额外加 `+1 EV` 时，当前 case 以最大偏移 78 codes
  失败；恢复后通过。

### Global Dehaze

- Main case：`src/render/tests/dehaze_texture_clarity.rs::dehaze_positive_recovers_a_hazy_ramp`
- 当前 case：`tests/render_behavior.rs::positive_dehaze_restores_tonal_span_and_colour`
- 状态：`rewritten`
- 映射：保留线性光散射 fixture，以及“q90-q10 明暗跨度至少提高 15%”和“平均
  chroma 至少提高 10%”两个共同描述 haze recovery 的结果；不调用私有 dehaze
  算子。
- Fixture 纠正：初版在 gamma 空间混合 haze，premise 不成立并红灯；改为
  `I = J*t + A*(1-t)` 的线性光 fixture 后基线通过，没有放宽阈值。

### Local Dehaze

- Main case：`src/render/tests/local_effects_and_hsl.rs::mask_dehaze_renders_only_inside_the_mask`
- 当前 case：`tests/render_behavior.rs::local_dehaze_leaves_uncovered_pixels_unchanged`
- 状态：`rewritten`
- 映射：保留“全覆盖区域确实改变”和“零覆盖半幅逐像素不变”；删除对内部
  smoothstep 的具体列号解释。

### HSL routing

- Main case：`src/render/tests/local_effects_and_hsl.rs::hsl_adjusts_only_the_targeted_colour_band`
- 当前 case：`tests/render_behavior.rs::hsl_saturation_changes_only_the_target_colour_family`
- 状态：`rewritten`
- 映射：Red band 去饱和后 channel spread `< 16` codes；Blue family 三通道相对
  neutral render 偏移均不超过 2 codes。main 对 Yellow/Green/Aqua/Purple 的扩展
  census 尚未由此 case 勾销，留给色族矩阵审计。

### Local Temperature

- Main case：`src/render/tests/local_wb_and_colour_management.rs::local_temperature_warms_the_masked_region_only`
- 当前 case：`tests/render_behavior.rs::local_temperature_warms_only_the_covered_region`
- 状态：`rewritten`
- 映射：gradient 零端等于 neutral render；全覆盖端 red 上升且 blue 下降。main
  对四行精确 coverage 权重的断言归入 linear-mask coverage 审计，不混入 WB case。

### Sharpening

- Main case：`src/render/tests/dehaze_texture_clarity.rs::sharpening_raises_local_contrast_at_an_edge`
- 当前 case：`tests/render_behavior.rs::sharpening_strengthens_an_edge_without_moving_far_flat_pixels`
- 状态：`rewritten`
- 映射：真实预览的边缘 step 必须变强，Gaussian 支持范围外的平坦像素逐字节不变。
  main 的 float 通道灰度相等断言尚未由此 case 勾销，留给 detail colour-neutral
  审计。

### RGB curves

- Main case：`src/render/tests/local_effects_and_hsl.rs::rgb_curves_shape_each_channel_independently`
- 当前 case：`tests/render_behavior.rs::each_rgb_curve_controls_only_its_own_channel`
- 状态：`rewritten`
- 映射：Red/Green/Blue 三条公开 recipe 曲线逐一运行；目标通道从黑场提升超过 38
  codes，其余通道保持低于 5 codes。

共同 mutation 证据：临时让公开 `develop_preview` 原样返回输入后，上述六个非中性
case 分别在自身的 Dehaze、局部覆盖、HSL、Temperature、Sharpening 和 RGB curve
断言处失败；neutral case 按 premise 继续通过。结合 neutral 的 `+1 EV` mutation，
七个新增不变量都有对应红灯。生产 `src/render/develop.rs` 已恢复、无最终 diff。

### Tone ramp safety

- Main cases：
  - `src/render/tests/tone_and_colour.rs::region_tones_pin_endpoints_and_stay_monotonic`
  - `src/render/tests/tone_and_colour.rs::no_slider_setting_collapses_a_tonal_band`
  - `src/render/tests/tone_and_colour.rs::no_slider_collapses_an_interior_band_at_any_exposure`
- 当前 case：`tests/render_behavior.rs::extreme_tone_controls_keep_a_monotonic_tonal_ramp`
- 状态：`rewritten`（当前覆盖 tone region controls；不同 exposure 的额外抽样仍待审）

逐断言映射：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| extreme tone controls 下 LUT 不下降 | 256-code 灰阶通过公开 preview 后逐像素不下降 | 改写为交付像素 |
| 黑白端点与各 region 内部细分 | 至少保留 32 个交付灰阶 | 合并为“不能折叠 tonal ramp”的公开结果 |
| 任意 exposure 下的内部 band 分离 | 暂无完整矩阵 | 不能由当前 case 勾销 |

Mutation 证据：把 tone LUT 的单个中点清零没有稳定到达 8-bit 交付，不能计为保护；
改为将整条 tone LUT 反向后，当前 case 在第一个倒序像素处失败。生产
`src/render/tone.rs` 已恢复。

### Shadow Color Grade

- Main case：`src/render/tests/local_effects_and_hsl.rs::color_grade_tints_the_targeted_tonal_region`
- 当前 case：`tests/render_behavior.rs::shadow_colour_grading_leaves_highlights_neutral`
- 状态：`rewritten`
- 映射：Shadow wheel 使暗灰 blue 通道占优；亮灰相对 neutral render 每通道偏移
  不超过 2 codes。main 的 neutral grade no-op 已由全入口 bypass 对照和 neutral
  render case共同覆盖。

### Point Color

- Main case：`src/render/tests/tone_and_colour.rs::a_point_color_moves_its_own_colour_and_nothing_else`
- 当前 case：`tests/render_behavior.rs::point_colour_moves_its_sampled_colour_without_moving_a_distant_hue`
- 状态：`rewritten`
- 映射：使用公开 `point_color_at` 建 swatch；采样 Red 的 chroma spread 降到
  32 codes 以下，远端 Blue 三通道相对 neutral render 均不超过 2 codes。

### Local Point Curve

- Main case：`src/render/tests/local_effects_and_hsl.rs::a_local_point_curve_darkens_only_inside_the_mask`
- 当前 case：`tests/render_behavior.rs::a_local_point_curve_leaves_uncovered_pixels_unchanged`
- 状态：`rewritten`
- 映射：公开 recipe 的 covered edge 至少降低 10 codes；零覆盖半幅逐像素等于
  neutral render。main 的 local Red/Green/Blue curve 三通道路由仍由全局 RGB curve
  case 部分覆盖，局部 per-channel 路由尚未单独勾销。

共同 mutation 证据：公开 preview 入口原样返回输入时，Color Grade、Point Color 和
Local Point Curve 三个 case 各自在自己的可见像素断言处失败；恢复后通过。

### Linear mask transition

- Main cases：
  - `src/render/tests/local_wb_and_colour_management.rs::linear_mask_affects_only_the_full_end`
  - `src/render/tests/coverage_and_ramps.rs::axis_aligned_linear_coverage_is_byte_stable`
- 当前 case：`tests/render_behavior.rs::a_linear_mask_delivers_a_smooth_monotonic_transition`
- 状态：`rewritten`
- 映射：8 行灰阶经公开 preview 后必须逐行严格变暗，证明 linear mask 是连续过渡而
  不是“任意正权重即全覆盖”的硬 step。main 对每个内部 coverage 数值的精确钉值归入
  Lightroom parity / profile 审计，不由当前 case 勾销。

### Bitmap alpha

- Main case：`src/render/tests/tone_and_colour.rs::bitmap_mask_sampling_matches_the_producers_convention`
- 当前 case：`tests/render_behavior.rs::a_bitmap_mask_scales_the_effect_with_its_stored_alpha`
- 状态：`rewritten`
- 映射：真实 8-bit mask 文件从 0 到 255，公开 preview 的曝光增益从 0 开始并逐像素
  严格增加；不直接调用私有 bitmap sampler。

Linear 与 Bitmap 的 mutation 证据：公开 preview 入口原样返回输入时，两条 case
分别得到常量 153 和全零 gain，并在自己的渐变断言处失败。

### Missing inverted bitmap

- Main case：`src/render/tests/radial_and_bitmap_masks.rs::missing_bitmap_raster_is_inert_even_when_inverted`
- 当前 case：`tests/render_behavior.rs::a_missing_inverted_bitmap_mask_is_inert`
- 状态：`rewritten`
- 映射：不存在的 bitmap path、adjustment inverted、`+2 EV`；公开交付必须逐像素
  等于 neutral render，不能把“无 alpha”反成整幅覆盖。
- Mutation：临时删除 `Cover::new` 对缺失 raster 的提前拒绝，交付从 128 变为整幅
  238，case 失败；恢复后通过。

### Radial feather

- Main cases：
  - `src/render/tests/radial_and_bitmap_masks.rs::radial_feather_zero_stays_finite_on_the_boundary`
  - `src/render/tests/coverage_and_ramps.rs` 的 radial falloff 系列
- 当前 case：`tests/render_behavior.rs::radial_feather_produces_intermediate_coverage`
- 状态：`rewritten`（feather=75 的公开行为；main 的 Lightroom 全标定矩阵仍待外部
  parity gate 裁决）
- 映射：公开 `mask_coverage` 必须同时包含 0、255 和至少一个 1..254 中间值。
- Mutation：强制调用 `radial_falloff(0, d)` 后 coverage 只有硬边，case 在中间覆盖
  断言处失败；恢复后通过。

### Export 遇到丢失的活动蒙版

- Main case：`src/render/tests/geometry_and_lens.rs::export_refuses_a_recipe_whose_mask_raster_is_unreadable`
- 当前 case：`tests/render_behavior.rs::export_with_an_unreadable_active_mask_writes_nothing_and_names_the_mask`
- 状态：`rewritten`
- 映射：真实 source PNG、活动 `sky` bitmap adjustment、缺失 raster；公开
  `render_to_file` 必须返回包含 mask 名称的错误，且目标文件不存在。main 的 amount=0
  和 parked-mask 对照尚未由此 case 勾销。
- Mutation：把 baked export 的严格 `load_mask_raster_snapshot` 换成 best-effort
  loader 后，API 错误变为 `Ok((16, 12))`，case 在 `unwrap_err` 处失败；恢复后通过。

### Profile vignetting

- Main case：`src/render/tests/geometry_and_lens.rs::lens_profile_vignette_lifts_corners_only_and_geometry_roundtrips`
- 当前 case：`tests/render_behavior.rs::profile_vignetting_lifts_corners_without_moving_the_center`
- 状态：`rewritten`（vignetting arm）
- 映射：真实公开 preview 上中心保持 code 100、角落提升到大于 110；main 同 case 的
  distortion/CA roundtrip 部分由现有 geometry properties 与下方 manual CA case分别
  执行。
- Mutation：preview 入口原样返回输入时，角落仍为 100，case 失败。

### Manual chromatic aberration

- Main case：`src/render/tests/raw_matrix_and_ca.rs::manual_ca_shifts_the_red_channel_radius`
- 当前 case：`tests/render_behavior.rs::manual_chromatic_aberration_moves_only_the_red_channel`
- 状态：`rewritten`
- 映射：公开 `geometry_profile + apply_lens_geometry` 处理同通道同心环；Red 必须有像素
  变化，Green/Blue 必须逐像素不变。main 的具体 sub-pixel 坐标和内部常量不迁移。
- Mutation：强制关闭 `apply_lens_geometry` 的 CA arm 后，case 在“manual CA did not
  move red”处失败；恢复后通过。

### Straighten direction

- Main case：`src/render/tests/geometry_and_lens.rs::straighten_rotation_geometry_and_direction`
- 当前 case：`tests/render_behavior.rs::positive_straighten_rotates_the_frame_clockwise`
- 状态：`rewritten`（方向主张）
- 映射：Red/Blue 垂直分割图经过公开 `rotate_straighten(+10°)`，顶部中心右侧必须落在
  Red；main 同 case 的 0° identity、inscribed dimensions 和无黑角断言由后续几何
  审计分别归属，不能由方向 case 一并勾销。
- Mutation：把传入角度乘 0 后，探针保持 Blue，方向 case 失败；恢复后通过。

## Store 已裁决

### Lightroom newest intent

- Main case：`src/store/tests.rs::lightroom_sidecar_newest_intent_wins`
- 当前 case：`tests/store_behavior.rs::the_newest_lightroom_sidecar_intent_wins_over_the_store`
- 状态：`rewritten`
- 映射：显式设置文件 mtime，不使用 sleep；较旧 Lightroom sidecar 返回
  `OlderThanStore`，较新 sidecar 返回 `NewerThanStore` 且携带实际读取文本。main 的
  “无 sidecar / sidecar-only / 与自家 projection 字节相同”三个独立分支仍由后续
  ranking 审计分别归属。
- Mutation：反转 sidecar/store 的 mtime 比较后，older 对照先错误返回 newer，case
  失败；恢复后通过。

### Settings lock

- Main case：`src/store/tests.rs::a_settings_lock_serializes_writers_and_reenters_on_its_thread`
- 当前 cases：
  - `tests/store_behavior.rs::the_settings_lock_reenters_on_its_own_thread`
  - `tests/store_behavior.rs::the_settings_lock_refuses_other_threads_until_the_owner_releases_it`
- 状态：`rewritten`

原 case 的两个主张按一 case 一主张拆开：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| 同线程复合 load/write 可重入 | reentrant case 返回嵌套值 7 | 保留 |
| 其他线程 NoWait 得到 `WouldBlock` | contention case | 保留 |
| owner drop 后可再次获得锁 | contention case 最后一次公开调用 | 保留 |

Mutation 证据：

- 让公开 `with_settings_lock` 直接执行闭包时，other-thread case 在 `WouldBlock`
  断言处失败。
- 关闭 `with_path_lock` 的同线程 held-set 检查时，nested NoWait 返回
  `WouldBlock`，reentrant case 失败。
- 两次 mutation 均已恢复。

### 暂不按旧 fixture 迁移的崩溃恢复

以下 main case 直接写内部事务 marker；按新原则不能复制：

- `a_killed_version_delete_resumes_and_its_number_stays_burned`
- `a_pending_clear_completes_on_the_next_touch`

两项行为仍有产品价值，状态为 `rewritten` 待完成。验收必须通过真实子进程在公开
`delete_version` / `clear_develop` 中途被终止，再从公开 list/read/claim 入口验证
恢复；不能直接创建 `.deleting.vN`、`clear.pending` 或断言内部 registry 文件布局。

## XMP 已裁决

### Fresh document carries the complete develop

- Main case：`src/xmp/payload_tests.rs::a_fresh_document_carries_the_whole_develop_and_reads_it_back_exactly`
- 当前 case：`tests/xmp_behavior.rs::a_fresh_xmp_document_round_trips_the_complete_develop`
- 状态：`rewritten`
- 映射：公开 recipe 同时带 global controls、as-shot anchor、colour field、disabled
  Zone mask、Intersect component、color gains、rationale/confidence；`recipe_to_xmp →
  xmp_to_recipe` 后完整 `EditRecipe` 相等。当前 fixture 不带 raster 文件；main 关于
  raster embedding/relocation 的断言仍单独审计。
- Mutation：关闭 fresh writer 的 payload embedding 后，CRS-only 读回丢失
  as-shot anchor、colour field、mask 私有状态且 exposure 被量化，完整相等断言失败；
  恢复后通过。

### Corrupt payload falls back with disclosure

- Main case：`src/xmp/payload_tests.rs::a_payload_this_build_cannot_trust_is_disclosed_and_the_crs_reading_stands`
- 当前 case：`tests/xmp_behavior.rs::a_corrupt_payload_is_disclosed_and_the_crs_projection_still_opens`
- 状态：`rewritten`
- 映射：从公开 writer 生成 document 后篡改 payload；公开 diagnostic reader 必须
  保留 CRS exposure、拒绝 payload-only colour field，并向注入 `Collector` 发出
  payload/checksum 披露。
- Mutation：让 `xmp_to_recipe_with_diag` 改走 silent reader 后，recipe fallback 仍
  正确但 diagnostics 为空，case 在披露断言处失败；恢复后通过。

### Merge around a foreign namespace prefix

- Main case：`src/xmp/payload_tests.rs::a_merge_replaces_the_previous_payload_and_steps_around_a_foreign_prefix`
- 当前 case：`tests/xmp_behavior.rs::merging_around_a_foreign_prefix_preserves_both_namespaces`
- 状态：`rewritten`（foreign-prefix arm）
- 映射：输入文档已把 `asr` 绑定给外部 URI；公开 merge 必须保留外来绑定和属性，
  以 `asr1` 写入 AutoShade payload，读回完整 recipe。main 的“再次 merge 替换旧
  asr1 payload”仍待幂等 merge 审计。
- Mutation：让公开 merge wrapper 直接返回 `None`，case 在合法文档被拒绝处失败；
  恢复后通过。

### Zone role name fallback and intent precedence

- Main case：`src/xmp/payload_tests.rs::a_zone_role_comes_back_from_the_name_when_no_intent_survives`
- 当前 cases：
  `tests/xmp_behavior.rs::zone_roles_fall_back_from_measured_names_only_without_intent` 与
  `explicit_role_intent_overrides_zone_name_fallback`
- 状态：`rewritten`
- Gate：默认

逐断言映射：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| payload 不存在 | no-intent case 直接构造不含 payload/intent 的 Lightroom-shaped XMP | fixture premise；不调用私有 `payload::find` |
| `sky · band 2/3` 为 `ZoneSky` | no-intent case 的公开 `xmp_to_recipe` 结果 | 保留 |
| `grad` 为 `Custom` 且名称仍在 | no-intent case 的 role/name 断言 | 保留 |
| `Sky 1` 为 `Custom` 且名称仍在 | no-intent case 的 role/name 断言 | 保留；Lightroom 默认名不是 AutoShade zone |
| 两个 `sky` 都变为空名 `ZoneSky` | no-intent case 的单个 `sky` 同时断言空名和 `ZoneSky` | 保留转换；删除同一规则在 fixture 中重复两次的 cardinality |
| intent 存在时四个 Custom 仍为 Custom | intent case 用会被名称误判的 `sky + Custom` | 保留冲突方向；删除无冲突成员的聚合计数 |
| intent 存在时两个 ZoneSky 仍为 ZoneSky | intent case 用名称本会判 Custom 的 `Sky 1 + ZoneSky` | 保留反向冲突；删除重复数量 |

Mutation 证据：

- 禁用裸 `sky` 的名称回退时，no-intent case 得到 `Custom` 而非 `ZoneSky`。
- 把所有未知名称清空时，no-intent case 在 `grad` 的公开 name 断言处失败。
- reader 忽略 `ash:Role`、只采用名称推断时，intent case 首先把明确的 `Custom`
  错读为 `ZoneSky`；反向 fixture 同时保护明确 `ZoneSky` 不被名称降级。

三次 mutation 均已恢复，`src/xmp/payload.rs` 与
`src/xmp/read_corrections.rs` 无 diff。

### Payload inversion reconciliation

- Main case：
  `src/xmp/payload_tests.rs::an_inversion_keeps_its_authored_home_through_a_rewrite_and_follows_a_lightroom_flip`
- 当前 cases：
  `tests/xmp_behavior.rs::an_untouched_external_rewrite_preserves_the_authored_inversion_home`
  与 `an_external_inversion_edit_overrides_the_payload_in_the_native_home`
- 状态：`rewritten`
- Gate：默认

逐断言映射：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| untouched rewrite 仍有两个 masks | untouched case 分别用单 AI、单 Radial，均精确断言一个结果 | 保留“不丢、不复制”；删除 fixture 聚合数量 |
| 两种 geometry 都保留 authored `(whole=true, own=false)` | untouched case 遍历公开 AI/Radial recipe pair | 保留 |
| untouched mask 整体等于 payload | inversion/exposure 由本组执行；role/name 由 role fallback/intent cases；其余 payload/geometry 由 complete-develop 与 native composition cases | 拆分，避免一个无边界 struct 断言锁住无关字段 |
| Lightroom 把 net 从 true 改 false 后两种 mask 均不再 inverted | external-edit case 的 `net_inverted()` | 保留 |
| 上述 flip 不改变各自 exposure | external-edit case 的公开局部曝光断言 | 保留 |
| 从 false 改 true 后两种 mask 均 net-inverted | external-edit case 的两个 expected native pairs | 保留 |
| AI 的外部 true 落在 `(whole=false, own=true)` | external-edit case 的 AI arm | 保留公开可编辑状态 |
| Radial 的外部 true 落在 `(whole=true, own=false)` | external-edit case 的 Radial arm | 保留公开可编辑状态 |

Mutation 证据：

- reconciliation 对未改写文档强制采用 native pair 时，AI 从 `(true,false)` 漂成
  `(false,true)`，untouched case 红。
- reconciliation 对所有文档强制采用 payload pair 时，外部移除 inversion 后仍
  net-inverted，external-edit case 红。
- reconciliation 复制输出 mask 列表时，untouched case 在公开数量 `2 != 1` 处红。
- inversion reconciliation 顺带把局部曝光清零时，external-edit case 在
  `0.0 != -0.5` 处红。

四次 mutation 均已恢复，`src/xmp/payload.rs` 无 diff。

### Additional raster paths in XMP payloads

- Main case：
  `src/xmp/payload_tests.rs::the_payload_carries_depth_protect_and_layer_paths_bare_and_refuses_a_share`
- 当前执行者：
  `tests/xmp_behavior.rs::xmp_payload_carries_additional_rasters_by_filename_only`、
  `tests/store_behavior.rs::unsafe_raster_references_are_disabled_across_every_recipe_raster_kind`
  与
  `tests/xmp_behavior.rs::a_photo_less_xmp_read_disables_every_unanchored_raster_reference`
- 状态：`rewritten`
- Gate：默认

逐断言映射：

| main 断言 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| depth/protect/layer 在 payload 中都只有 bare filename | 新 XMP case 解码公开 sidecar 的 `asr:Recipe` artifact，比较三条公开 recipe path | sidecar 泄露本机目录且无法在另一台机器重锚 |
| network depth path 恢复为 inert sentinel | unsafe store case + photo-less XMP case | 导入共享路径后访问任意网络文件 |
| device protect path 恢复为 inert sentinel | 同上 | 导入 sidecar 后打开设备路径 |
| escaping pixel-layer path 恢复为 inert sentinel | 同上 | `..` 引用逃出 develop 目录 |

Mutation 证据：

- payload portability 退回只遍历 mask raster 时，新 XMP case 解出的三个路径全部为
  临时目录绝对路径，filename tuple 断言红。
- 既有 store mutation 中，`raster_paths_mut` 退回只遍历 mask 时 additional raster
  refusal case 红；containment 无条件 join 时 `../../outside.png` layer 不再落
  sentinel；这些证据同时执行恢复侧三条拒绝断言。

mutation 已恢复，`src/xmp/payload.rs` 无 diff。

### Merged Lightroom base and Written record

- Main cases：
  `our_own_sidecar_over_a_lightroom_base_reads_back_as_the_develop_it_carries`、
  `a_lightroom_edit_to_a_key_the_base_carried_still_wins` 与
  `a_written_record_that_does_not_verify_is_disclosed_and_dropped`
- 当前 cases：
  `tests/xmp_behavior.rs::a_merged_lightroom_base_reopens_as_the_develop_autoshade_wrote`、
  `external_profile_and_lens_switch_edits_override_the_written_payload` 与
  `a_corrupt_written_record_is_disclosed_while_the_payload_recipe_still_opens`
- 状态：3 条 `rewritten`
- Gate：默认

逐断言映射：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| merge 保留 CameraProfile、Look、LensProfileEnable | merged-base case 直接检查公开 XMP artifact | 保留 |
| XMP 精确含 `asr:Written` | merged-base 的重开结果和 `written_lens_profile` | 改写为该记录必须实现的公开行为，不锁 attribute 布局 |
| payload notes 为空 | merged-base 的公开 `Collector` 为空 | 保留“合法 sidecar 不误报” |
| 私有 `Payload.written` 存在且不递归含 payload | 无 | 删除内部表示；成功重开与文件大小上限由公开行为验收 |
| base profile/Look 不成为 edit，完整 develop 相等 | merged-base 的公开 `EditRecipe` 相等 | 保留 |
| `written_lens_profile` 返回 develop 的 profile | merged-base 的公开查询 | 保留 |
| write-read-render 像素相等 | 无独立 case | 删除冗余：一次针对同一故障的合成 preview mutation 仍绿；recipe 已精确相等时同一确定 renderer 的自比较不增加保护 |
| Lightroom 改 CameraProfile 后新值胜出 | external-edit case | 保留 |
| Lightroom 改 lens switch 后 payload profile 不再适用 | external-edit case 的 `None` | 保留 |
| checksum 错误令私有 `written` 为 None | corrupt-record case 的公开 warning + recipe 仍打开 | 改写；不断言私有状态 |
| checksum 错误进入 notes | corrupt-record case 的公开 diagnostic 文案 | 保留 |

Mutation 证据：

- `written_document` 忽略真实 merge 记录、退回 bare projection 时，base 的 Adobe
  profile/Look 被误导入，merged-base case 的完整 recipe 断言红。
- 同一 mutation 下曾尝试的像素 parity case仍绿，因此该新 case被删除，没有拿
  vacuous 绿灯计作保护。
- reconciliation 对 `camera_profile` 永远采用 payload 时，Adobe Portrait 外部编辑
  被读回空 profile，external-edit case 红。
- `written_lens_profile` 无条件返回 payload profile 时，外部 switch edit 得到
  `Some(...)` 而非 `None`，external-edit case 红。
- reader 接受任意已声明 Written CRC 时，corrupt-record case 缺少 checksum
  disclosure 并红。
- reader 把每个合法 Written 都判为 checksum error 时，merged-base case 的
  `Collector::is_empty` 断言红。

全部 mutation 均已恢复，`src/xmp/payload.rs` 无 diff。

### Real Lightroom rewrite fixtures

- Main case：`src/xmp/payload_tests.rs::the_real_lightroom_rewrites_read_as_measured`
- 当前默认 case：
  `tests/xmp_behavior.rs::an_unsupported_payload_format_is_disclosed_while_the_crs_projection_opens`
- 当前外部 gates：
  `real_lightroom_probe_preserves_payload_and_raster_bytes`、
  `real_lightroom_v130_rewrite_recovers_zone_roles_from_band_names` 与
  `real_lightroom_v131_rewrite_restores_the_payload_develop`
- 状态：`external-gate`
- 启用：
  `AUTOSHADE_LR_PAYLOAD_FIXTURES=/path/to/lr-payload-2026-09 cargo test --release --test xmp_behavior real_lightroom_ -- --ignored`

三个 gate 都用 `#[ignore]` 明确隔离外部私有 fixture。启用后环境变量缺失或任一文件
缺失会失败，不再像 main case 一样 `return` 成静默绿灯。当前机器没有该环境变量，
Spotlight 也找不到三组 fixture，因此本轮只验证它们可编译，没有宣称外部 gate 已跑。

逐断言映射：

| main 断言族 | 当前执行者 | 裁决 |
| --- | --- | --- |
| probe 原件确被 Lightroom 改写，namespace/payload/SHA/5 个 raster bytes 均保留 | real probe gate 比较两份公开 XMP artifact 的 Recipe、RecipeSha256 与 Name/Sha256/Data 序列 | 外部事实，保留在显式 gate |
| probe payload 不是当前格式且必须拒绝 | 默认 unsupported-format case 的公开 diagnostic + CRS exposure | 默认保护，不再调用私有 `payload::find` |
| v1.3.0 原件有 intent、rewrite 无 intent/payload | v130 gate 的 artifact premise | 外部事实 |
| v1.3.0 两个 band 的 name/ZoneSky 恢复 | v130 gate；默认 name fallback case 同时保护合成路径 | 外部兼容 + 默认行为 |
| Lightroom materialise `ColorNoiseReduction=25`，原件仍为 0 | v130 gate 的公开 recipe 字段 | 外部事实 |
| v1.3.1 Recipe/raster bytes 经 rewrite 保留 | v131 gate 比较公开 artifact 属性 | 外部事实 |
| v1.3.1 rewrite 无假 warning，colour field、6 masks、name/role/enabled/inverted、zone count、exposure/WB 与 color NR 恢复 | v131 gate 的公开 reader/collector | 外部兼容 |
| 私有 payload decode、notes、rasters 结构 | 上述公开 artifact 与 reader 结果 | 改写，不断言私有 `Payload` |
| 完整 JSON leaf diff 必须恰为 15 个内部路径 | 无 | 删除精确内部布局锁；有产品语义的 mask identity、global fields 与外部 edit precedence 已逐项执行 |

Mutation 证据：decoder 错误接受任意非空 future format 时，默认 case 的 CRS exposure
仍正确，但 format disclosure 消失，case 在公开错误断言处红；mutation 已恢复。

### External rewrite reconciliation

- Main cases：
  `a_lightroom_rewrite_keeps_what_it_did_not_touch_and_yields_what_it_did`、
  `an_edited_recolour_carrier_is_lightrooms_and_the_gains_go` 与
  `an_explicit_companion_zero_survives_a_rewrite_and_yields_to_an_edit`
- 当前 cases：
  `an_external_rewrite_keeps_untouched_payload_state_and_applies_its_edits`、
  `an_external_recolour_edit_replaces_the_payload_gains` 与
  `an_explicit_companion_zero_survives_until_an_external_edit_replaces_it`
- 状态：3 条 `rewritten`
- Gate：默认

测试用公开 writer 分别生成 original payload 与 edited CRS artifact，再只替换公开
`asr:Recipe`/CRC 属性，模拟 Lightroom 保留 payload、改写 CRS 且剥离 mask intent。
它不调用 main 的 `lightroom_like`、`payload::find` 或 `loaded`。

逐断言映射：

| main 断言族 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| 外部 exposure/amount、删除 mask、新增 mask 与顺序胜出 | external-rewrite case | 用户在 Lightroom 的编辑被旧 payload 覆盖，或 mask 消失/复活 |
| edited mask 的 untouched contrast/geometry保持 | external-rewrite case | 改一个 slider 顺带重置同 mask 其他设置 |
| untouched zone、role、Intersect、colour field、WB anchor、rationale/confidence 保持 | external-rewrite case；完整 payload/role/composition cases共同执行 | Lightroom 重序列化造成 AutoShade-only intent 丢失 |
| Lightroom materialise detail/smooth=50 不算编辑 | external-rewrite case | 打开一次 Lightroom 就凭空改变降噪 detail |
| recolour carrier 编辑后 gains 删除，Temp/Exposure取外部值 | recolour case | 新颜色与旧 gains 叠加两次 |
| explicit zero 写为 `SharpenDetail=0`，untouched保留，非零编辑清标记并胜出 | explicit-zero case | 真 0 变 Lightroom default，或 40 仍被错误解释为 explicit zero |

Mutation 证据：

- `choose` 对 exposure 永远采用 payload 时，外部 `-0.5` 读成 `0.35`。
- colour field 强制采用 CRS 时，AutoShade-only field 变 `None`。
- 丢弃未配对的 current mask 时，`LR added` 从公开 names 列表消失。
- 删除 Lightroom materialised-default 规则时，detail 读成 50 而非 payload 的 0。
- 绕过 `recolour_carrier` 时，外部 Temp edit 仍带旧 gains。
- writer 的 `states` 忽略 `explicit_zero` 时，公开 XMP 不再含
  `SharpenDetail="0"`。
- 只破坏 explicit-zero reconciliation 或只破坏 clamp 过滤时 case仍绿，证明两层
  可独立兜底；同时破坏两层后，非零 edit 仍带旧 marker，case 红。

全部 mutation 均已恢复，`src/xmp/payload.rs`、`src/xmp/write.rs` 与
`src/recipe.rs` 无 diff。

### Raster materialization and claim cleanup

- Main cases：
  `rasters_are_placed_beside_the_develop_on_a_disclosing_read_and_never_on_a_silent_one`
  与 `a_claimed_name_whose_write_fails_is_released_not_left_half_written`
- 当前 cases：
  `disclosing_xmp_reads_place_rasters_without_overwriting_existing_files` 与
  `a_failed_raster_claim_releases_the_half_written_name`
- 状态：2 条 `rewritten`
- Gate：默认；claim failure 的一次性 fixture 仅在 Unix 编译运行

逐断言映射：

| main 断言族 | 当前执行者 | 裁决 |
| --- | --- | --- |
| silent read 不写 raster | public silent reader 后两个目标都不存在 | 保留 |
| 私有 silent restore 返回尚不存在的 anchored path | public silent reader 返回 develop sentinel | 改写为当前公开安全契约，不暴露不可读路径 |
| disclosing read 写出两份精确 bytes、recipe 指向它们、无 warning | public diagnostic reader + 实际文件/recipe/collector | 保留 |
| 相同文件再次读取幂等且安静 | 第二次 public diagnostic read | 保留 |
| 同名异内容时旧文件不变、新文件为 `-2`、bytes/recipe/warning一致 | public collision path | 保留 |
| claimed handle 正常写入 | 上述首次写与 collision 写的真实文件结果 | 改写，不直接调用 private helper |
| claimed handle 写失败后名称释放 | Unix 子进程用 `RLIMIT_FSIZE=0` 让 public collision 的 `create_new` 成功、write失败 | 保留真实错误路径；资源限制不污染父进程 |

Mutation 证据：

- public reader错误把 silent read也设为 materialize时，目标文件提前出现。
- collision 分支错误复用原名时，recipe仍指向 `tile-r3c3.png` 而非 `-2`。
- 删除写失败后的 `remove_file` 时，子进程留下零字节
  `tile-r3c3-2.png`，fixture与父 case依次红。

全部 mutation 均已恢复，`src/xmp/read.rs` 与 `src/xmp/payload.rs` 无 diff。

### XMP round trips and attribute forms

- Main file：`src/xmp/tests/round_trips_and_attribute_forms.rs`，19 条 cases
- 当前执行者：`tests/xmp_external_contract_behavior.rs` 的 15 条公开 cases，加上
  `tests/xmp_behavior.rs` 的 payload/composition/bitmap cases
- 状态：19 条 `rewritten`
- Gate：默认

逐 case 归属：

| main case | 当前行为执行者 |
| --- | --- |
| globals round trip / own As Shot tint | full global round-trip + foreign-WB case |
| parametric mask geometry/local controls/inversion | full local round-trip + native composition/inversion cases |
| bitmap only through payload | bitmap disclosure/payload case + photo-less inert-path case |
| foreign As Shot / identity curve | foreign-WB case |
| hostile XML values | hostile-text artifact/round-trip case |
| comments and whitespace | comment/attribute-whitespace import+merge case |
| readable corrections / preserve block | named mask import-loss case |
| recipe masks outrank foreign block | foreign-block preserve/replace case |
| attribute curve read/replace | attribute-form curve case |
| attribute mask group | same foreign-block case using `rdf:parseType` spelling |
| whitespace close tag | trailing-space public reader case |
| unreadable attribute curve | malformed-curve disclosure case |
| foreign camera-raw prefixes | public namespace refusal/diagnostic case |
| ancestor namespace | ancestor element-form merge case |
| ratings-only insert | same case's ratings arm |
| bounded XMP/numeric groups | scalar/group/resource-boundary case |
| named profile strength / unnamed foreign strength | two lens-profile strength cases |

关键断言映射：

- global fixture 精确覆盖 HSL、Color Grade、detail、crop、composite/channel curves、
  rationale/confidence；local fixture精确覆盖 range、amount、inversion和全部local sliders。
- foreign As Shot不导入相机 WB，Custom导入；identity master curve归空。
- XML attribute/text escaping、comment skipping、attribute whitespace、ancestor namespace、
  property-element close whitespace都通过公开 reader/merge验收。
- attribute-form曲线可读且只替换一次；越界或未闭合曲线不部分导入并具名披露。
- foreign mask block在recipe未改时逐字保留，recipe带新mask时替换且产生一条可见note。
- alias/rebind namespace拒绝merge并命名错误；ratings-only sidecar走insert且保留rating。
- 16 MiB+ 输入在 reader/merge/diagnostic 三门一致拒绝；标量clamp，compound group整组拒绝。
- lens strength只有在setup+name同时存在时按文件值生效；writer只有能命名真实profile时
  才把非100 strength交给Lightroom，否则具名loss。

Mutation 证据：

- foreign As Shot强制按Custom读取时，5150/+10错误成为用户编辑。
- master curve reader强制返回空时，attribute-form curve case越界失败。
- merge强制不preserve mask block时，无mask recipe删除用户Brush。
- namespace conflict merge gate旁路时，foreign alias被错误接受。
- oversize diagnostic gate旁路时，16 MiB+ 文档不再报告资源上限。
- reader无条件信任lens strength时，缺setup/name的50不再按Lightroom绘制为100。
- comment scanner不跳过 `<!--...-->` 时，伪Description劫持merge。
- attribute quote不escape时，公开 XMP不再含 `&quot;sky&quot;`。
- writer从不命名Adobe profile时，非100 strength没有LensDefaults/name。
- refusal counter强制为0时，公开 unsupported count与loss workflow红。
- close-tag matcher退回精确字符串时，`</crs:Exposure2012 >`读成0。

上述 mutation 均已恢复，`src/xmp/read.rs`、`src/xmp/merge.rs`、
`src/xmp/crs_source.rs`、`src/xmp/scan.rs`、`src/xmp/xml.rs`、
`src/xmp/read_masks.rs` 与 `src/recipe.rs` 无 diff。

### AI mask import and write-back

- Main cases：`ai_masks_and_frame_scope.rs` 前五条 AI import/base/gesture/write-back/zone
- 当前新增：
  `tests/xmp_external_contract_behavior.rs::external_ai_component_imports_beside_its_parametric_base`
  与 `external_ai_mask_rewrites_its_intent_with_fresh_identity_and_disclosure`
- 复用：
  `tests/domain_behavior.rs::an_external_ai_mask_preserves_its_reference_provenance_and_gesture`、
  XMP role/inversion cases，以及显式慢 gate
  `fit_workflow::a_fitted_zone_survives_xmp_as_the_same_delivered_pixels`
- 状态：5 条 `rewritten`

逐断言归属：

- Linear + AI 的外部 correction 保留Linear base，AI按Add component进入，subtype、
  reference point、provenance与`raster=None`精确可见，并产生`AiMaskRecomputed`。
- AI-only correction由现有payload-disabled public case验收为base；gesture count/dabs、
  model/origin provenance均由同一case执行。
- external AI重写重新发出Mask/Image、subtype/reference/version和provenance，不复用
  foreign SyncID，并通过公开loss channel披露alpha re-derivation。
- Select Sky zone的role、whole/geometry inversion home与net inversion由默认XMP cases
  执行；zone的真实像素交付由fit battery执行，不把内部fit attachment当测试入口。

Mutation 证据：

- classifier把`Mask/Image`重新标成geometry unusable时，Linear correction整体消失，
  component case在`0 != 1`处红。
- writer取消AI base routing时，rewritten artifact不再含`Mask/Image`，write-back
  case红。
- role name fallback、payload inversion home、native composition和fit delivered-pixel
  的既有mutation证据见前述对应段落。

mutation 已恢复，`src/xmp/read_corrections.rs`与`src/xmp/write.rs`无diff。

### AI mask vocabulary and scope

- Main cases：`ai_masks_and_frame_scope.rs` 的 unknown attribute、subtract pair、
  nested slider、range ownership、single-quoted attributes 五条
- 当前新增：`xmp_external_contract_behavior.rs` 的四条 parser cases
- 复用：`xmp_behavior.rs::edited_ai_component_modes_override_carried_blend_and_keep_plain_add_zero`
- 状态：5 条 `rewritten`

逐断言归属：

- AI mask只有在subtype属于0/1/2且属性名属于closed vocabulary时导入；未知名称和
  subtype 7都产生drop loss。
- native AI composition三态矩阵执行Subtract的`blend=1,value=0`以及round-trip。
- component上的`LocalExposure2012=9`既不能给correction赋值，也不能使它out-of-model；
  correction自己的contrast仍导入。
- 相同RangeMask在CorrectionMasks外为None，在component list内为Luminance。
- single-quotedAI attributes携带provenance并以canonical double quotes重写；single-quoted
  unknown attr仍拒绝。

Mutation 证据：

- unknown-attribute arm从`Err`改为忽略时，invalid AI correction错误导入。
- `correction_own_scope(seg)`退回whole-segment Scope时，nested slider令correction被拒绝，
  mask count从1变0。仅在parser内部改一个Scope仍绿，不计为证据。
- range parser追加whole-segment fallback时，component list外的RangeMask被错误附着。
- attribute lexer退回只认double quote时，single-quoted correction整体消失。
- Subtract matrix的既有native spelling mutation见Native XMP composition段落。

mutation 已恢复，`src/xmp/read_corrections.rs`、`src/xmp/read_masks.rs`与
`src/xmp/scan.rs`无diff。

### Declared frame scope through public geometry

- Main cases收敛：split two-Description fallback、mixed attribute/element spelling、
  split three-Description fallback
- 当前 cases：
  `rotated_mask_frame_fields_come_from_one_complete_description_in_both_spellings`
  与 `rotated_mask_frame_falls_back_across_incomplete_descriptions`
- 状态：3 条 `rewritten`
- `the_declared_frame_comes_from_one_description` 的完整Description断言由公开geometry
  case执行；同case附带的bare-fragment断言不保留。
- `the_frame_scope_falls_back_to_a_bare_fragment`标为`drop`：它的两条断言只直测私有
  `FrameAspect::from_xmp`。实际尝试把相同tiff fragments与真实mask block交给公共
  `xmp_to_recipe`，结果为0 masks，证明它不是公开输入契约；没有为测试开放API。

测试不公开或直调私有 frame parser。它由 public writer生成24° radial + 9504×6336
artifact、去除payload，再通过 public reader比较最终`MaskGeometry::Radial`：

- 6000 width decoy不能污染后一个完整Description；
- width attribute + length property element属于同一个frame；
- 没有完整pair时，width/length或width/length/orientation分散在多个Descriptions仍走
  documented fallback并保持同一geometry。

Mutation 证据：resolver无条件退回whole document时decoy改变radial bounds/angle；
resolver删除whole-document fallback时split artifact把24°读成0°并改变bounds。两条
均在公开geometry相等断言处红；mutation已恢复，`src/xmp/frame.rs`无diff。

### MaskBrushTable discovery refusals

- Main cases本批：fixed-point mapping、missing companion、malformed container、absent key
- 当前新增：
  `missing_mask_brush_companion_is_disclosed_as_unavailable`、
  `malformed_mask_brush_companion_is_disclosed_as_container_invalid`、
  `absent_mask_brush_key_is_disclosed_as_reference_mismatch`
- 复用：`domain_behavior::an_aggregate_brush_table_imports_its_compressed_strokes`
- 状态：4 条 `rewritten`；multi-table owner/order case仍`open`

所有错误都通过public photo-aware XMP reader和`Diag::Collector`验收：recipe不制造空
brush mask，用户可见line分别含`MaskBrushTableUnavailable`、`ContainerInvalid`、
`ReferenceMismatch`。合法synthetic ACR由现有case执行r/f/d token以及value/radius/
flow/center-weight映射。

Mutation 证据：

- sibling open failure误分类为ReferenceMismatch时missing case红；对“无photo path”
  分支的错误mutation仍绿，不计证据。
- established header shape误分类为Corrupt时malformed case红。
- directory miss误分类为Unavailable时absent-key case红。

mutation 已恢复，`src/xmp/brush_table.rs`无diff。

### Inline Lightroom brush groups import and round-trip publicly

- Main cases：
  `a_lightroom_brush_group_imports_beside_the_shapes_it_used_to_take_down`、
  `a_brush_only_correction_takes_its_first_group_as_the_base`、
  `a_brush_group_round_trips_back_into_the_sidecar`、
  `nested_paint_strokes_are_not_siblings_of_their_group`
- 当前执行者：
  `inline_brush_component_imports_beside_its_parametric_base_with_disclosure`、
  `inline_brush_only_correction_uses_its_group_as_the_base`、
  `inline_brush_group_is_a_payload_free_crs_fixed_point_in_both_slots`、
  `inline_brush_nested_paints_are_owned_once_and_unknown_nesting_is_refused`
- 状态：4 条均为 `rewritten`

中性Lightroom-shaped fixture保留实测Aggregate属性、0.439815 value、0.582157 radius、
两条stroke及r/f/h/d token。公开reader验证linear base旁的Add component与brush-only
base两种slot；import/export disclosure命名BrushRendered且无drop/flatten；公开writer后
移除私有payload，CRS再读再写为fixed point。

原main比较整份带payload文档，并把Lightroom原sync ID的生命周期作为例外。新case只比较
payload-free CRS projection：私有payload CRC与incoming sync identity不是外部文件行为，
不锁定。截断base后的components、移除Aggregate base候选、禁用brush XML时三条case各自
红。nested ownership case还证明两个Paint只归Aggregate一次，而Decoy中夹带Gradient会
拒绝；mutation改成只收集已知Paint、静默忽略其他nested shape时错误导入并红。所有
mutation均已恢复，`src/`无diff。

### Brush correction scope and measured-encoding refusals

- Main cases：
  `a_shape_nested_beside_the_component_list_is_never_the_corrections_base`、
  `a_shape_nested_inside_a_brush_group_is_refused_not_promoted`、
  `a_later_components_attribute_cannot_answer_for_the_base_shape`、
  `a_brush_group_outside_the_measured_encoding_is_refused_not_guessed`
- 当前执行者：
  `inline_brush_correction_ignores_shapes_outside_its_component_list`、
  `inline_brush_nested_paints_are_owned_once_and_unknown_nesting_is_refused`、
  `inline_brush_component_attributes_cannot_invert_the_base_shape`、
  `inline_brush_unknown_encoding_is_refused_and_named`
- 状态：4 条均为 `rewritten`

公开reader只从CorrectionMasks选择base：profile Look中的default Gradient不能取代真实
subtract Radial；Aggregate内未知nested Gradient必须拒绝。linear base缺失inversion时，
后置Aggregate的true bit只属于component。八种超出实测Paint/Aggregate encoding的输入
均不制造mask，unsupported=1并具名OutOfModel。

whole-correction base scan选中Look shape并使公开reader发生offset underflow；恢复unbounded
base slice让后置inversion污染linear；接受未知`q` token让非法group导入。三条case分别
红；nested-shape refusal沿用上一批已证明的mutation。所有修改均恢复，`src/`无diff。

### BrushRendered names the real coverage AutoShade draws

- Main cases：
  `a_rendered_brush_is_named_in_both_channels_and_is_not_a_drop`、
  `a_carried_brush_group_draws_its_dabs`
- 当前执行者：
  `inline_brush_component_imports_beside_its_parametric_base_with_disclosure`、
  `every_import_loss_reason_reaches_grouped_public_disclosure`、
  `every_mask_export_reason_reaches_grouped_public_disclosure`、
  `brush_mask_paints_its_dabs_without_covering_far_corners`
- 状态：两条均为 `rewritten`

真实inline brush的公开import loss为BrushRendered且不是drop；两条公开prose分别包含
“drawn”、“measured model”和“not Adobe's own rasteriser”，由既有ALL/same-kind mutation
保护。Render半边不再直调私有brush_raster/mask_weight：公开`mask_coverage`在两处实测
dab像素coverage>0.3，在两个远角<0.02。移除runtime brush raster时dab断言红；替换为
full-frame alpha时远角断言红。mutation均已恢复，`src/`无diff。

### Oversized brush streams remain disclosed and token-safe

- Main case：`an_oversized_dab_stream_is_disclosed_and_republished_whole_token_only`
- 当前执行者：
  `oversized_inline_brush_dabs_are_disclosed_and_republished_on_token_boundaries`
- 状态：`rewritten`

3,000个约100-byte合法token使一个stroke越过256 KiB recipe cap；公开clamped reader仍
导入一个mask并披露>50 KiB截断，writer保留>2,000个完整token，payload-free projection
再次导入一个mask。单个300 KiB但可解析为finite f32的fractional token在reader边界整组
拒绝并具名OutOfModel。该fixture把原65,536个短token缩成相同行为的长token，默认行为
耗时由16.6秒降至约1秒。

把token-aware cap退化为普通字符cap后，republished CRS重读为0 masks；移除256-byte
single-token bound后，300 KiB token错误导入。两条mutation分别红且已恢复，`src/`无diff。

### Real Lightroom brush corpus gates

- Main cases：
  `real_lightroom_sidecars_import_their_parametric_masks`、
  `real_lightroom_radials_carry_one_inversion_bit_spelled_twice`、
  `real_lightroom_sidecars_import_their_global_effects`、
  `real_lightroom_sidecars_survive_a_v0_30_recipe`、
  `real_lightroom_sidecars_pass_their_transform_blocks_through`
- 当前执行者：
  `real_lightroom_corpus_accounts_for_every_mask_correction`、
  `real_lightroom_corpus_radials_keep_one_inversion_bit`、
  `real_lightroom_corpus_global_effects_survive_merge`、
  `real_lightroom_corpus_survives_a_legacy_recipe_merge`、
  `real_lightroom_corpus_transform_blocks_round_trip`
- 状态：5 条均为 `external-gate`

五条显式ignored gate共享严格`AUTOSHADE_MB_FIXTURES` loader：变量缺失、目录不可读、
非UTF-8 sidecar或空目录均失败。默认运行明确显示五条ignored；未设置变量时显式运行
第一条确定失败，不再沿用main的silent return。

每条真实语料主张均有默认合成执行者：inline brush/radial/local curves，inversion bit
matrix，Texture/post-crop/detail/defringe，legacy era ownership与foreign mask保留，以及
Upright/Perspective passthrough。external gates只证明批准语料仍包含并满足这些witness：

```bash
AUTOSHADE_MB_FIXTURES=/approved/sidecars \
  cargo test --test xmp_external_contract_behavior \
  real_lightroom_corpus_ -- --ignored
```

当前机器没有授权语料，因此不宣称五条gate已绿。

### Range masks, global CRS and pre-rename sidecars

- Main cases：
  `renders_range_masks_as_intersected_components`、
  `renders_expected_crs_keys`、
  `tint_only_edit_on_a_stamped_photo_pins_custom_at_as_shot`、
  `a_pre_rename_sidecar_keeps_its_era_and_its_provenance`、
  `a_pre_rename_era_marker_upgrades_when_the_merge_makes_it_absolute`、
  `a_pre_rename_rationale_comment_is_still_refreshed`
- 当前执行者：
  `range_masks_export_as_intersections_and_round_trip_publicly`、
  `global_crs_projection_uses_lightrooms_public_spellings`、
  `tint_only_projection_uses_custom_at_the_stamped_kelvin`、
  `pre_rename_toolkit_names_keep_their_kelvin_era`、
  `pre_rename_merge_upgrades_absolute_kelvin_to_the_current_era`、
  `pre_rename_rationale_comment_is_refreshed_by_public_merge`
- 状态：6 条均为 `rewritten`

payload-free artifacts验收range intersection、全局CRS key/version/curve/rationale spelling和
tint-only stamped Custom WB；公开reader验收对应range、controls与anchor semantics。
AutoShade/Autoshop两代toolkit names分别保持relative/absolute Kelvin，merge把两种era1
marker统一升级为当前AutoShade 2，旧rationale comment刷新且不保留stale duplicate。

Range改写为Add、ProcessVersion改成15.0、tint writer忽略as-shot stamp、reader忽略
Autoshop 2、merge不升级Autoshop、rationale scanner不识别旧mark时，六条case分别红。
所有mutation均已恢复，`src/`无diff。

`import_bands_are_the_registry_bands`仍保持`open`：它的大部分断言直测私有registry派生
关系，当前没有lint/编译器执行者；公开Contrast越界披露已由
`passthrough_and_string_profile_values_are_never_numeric_parse_errors`保护，但不能借此勾销
其余architecture assertions。

### Hostile global values and colour blocks

- Main cases：
  `legacy_autoshade_sidecar_kelvin_stays_relative_via_the_anchor_pin`、
  `non_finite_numbers_import_neutral_and_are_disclosed`、
  `out_of_domain_curve_points_drop_the_curve_and_are_disclosed`、
  `an_unreadable_wheel_hue_zeroes_its_paired_saturation`、
  `renders_hsl_bands_only_when_set`、
  `renders_color_grade_with_verified_split_toning_mapping`、
  `renders_per_channel_rgb_curves`
- 当前执行者：
  `pre_rename_toolkit_names_keep_their_kelvin_era`、
  `pre_rename_merge_upgrades_absolute_kelvin_to_the_current_era`、
  `non_finite_global_numbers_import_neutral_and_are_disclosed`、
  `out_of_domain_global_curve_is_dropped_and_disclosed`、
  `unreadable_color_grade_hue_clears_only_its_paired_saturation`、
  `hsl_edits_export_the_complete_lightroom_band_block_and_round_trip`、
  `color_grade_exports_lightrooms_split_toning_mapping_and_round_trips`、
  既有global/channel curve cases
- 状态：7 条均为 `rewritten`

公开错误路径证明NaN/inf中性化且具名、999/-5 curve整块拒绝、坏wheel hue连带清空自身
saturation而不伤健康wheel。文件结果证明HSL非中性时写完整24-key block，ColorGrade按
SplitToning/ColorGrade实测映射，per-channel curves保持稀疏并payload-free round-trip。
legacy综合case由pre-rename era/merge、nonfinite disclosure和当前writer clean projection
共同覆盖。

静默抑制nonfinite diagnostics、clamp越界curve、无条件读取wheel saturation、只写非零
HSL bands、把shadow hue写到错误ColorGrade key时，五条case分别红；mutation均已恢复，
`src/`无diff。

### Public merge preserves foreign data and strips only owned top-level state

- Main cases：
  `merge_preserves_lightroom_only_properties`、
  `merge_strips_owned_element_form_properties`、
  `merge_strips_only_top_level_owned_elements`、
  `merge_survives_a_cdata_section`、
  `merge_replaces_masks_without_shredding_nested_descriptions`
- 当前执行者：
  `merge_preserves_foreign_wrappers_properties_and_children_across_remerge`、
  `merge_replaces_owned_property_elements_once_and_preserves_unowned_elements`、
  `merge_strips_only_top_level_owned_elements_inside_a_creative_look`、
  `text_constructs_cannot_truncate_the_description_during_merge`、
  `merge_replaces_nested_mask_block_without_damaging_following_look`
- 状态：5 条均为 `rewritten`

公开merge/remerge保留xpacket、foreign namespace、PointColor、camera/lens profile与Look，
同时让owned attributes/curve唯一且可清除。property-element Exposure/Contrast被新attribute
替换，unowned element保留；strip只作用于top level，不进入creative Look。comment/
CDATA/PI中的close literal不截断Description。nested旧mask block整块替换，后继Look与
PointColor存活。

强制fresh regeneration首先丢xpacket；禁用owned-element strip留下冲突旧值；去掉depth
guard使合法nested Look merge返回None；outer close改成第一个nested close使mask merge
返回None。四条case分别红；CDATA复用既有construct mutation。所有修改均恢复，
`src/`无diff。

### Baked master geometry markers and double-correction refusal

- Main cases：
  `a_master_carries_its_lens_geometry_in_png_tiff_and_jpeg`、
  `an_unmarked_master_is_corrected_in_the_tail_and_a_marked_one_is_refused`
- 当前执行者：
  `saved_masters_carry_replace_and_omit_baked_geometry_markers`、
  `unmarked_master_is_corrected_once_and_marked_master_is_refused`、
  既有`a_delivered_tiff_carries_the_selected_icc_profile`
- 状态：两条均为 `rewritten`

公开`pipeline::save_master`在PNG/TIFF/JPEG staged publish前写入相同BakedGeometry；
`read_baked_geometry`与SourceFrame读回corrected frame，restamp替换marker且不改pixels，
bare save无marker。TIFF ICC由既有delivery case保护。

unmarked ring master经`render_to_file`得到与公开in-memory lens-corrected result相同的
pixels；marked master在SourceFrame::check、export与master_pixels_for三扇门均拒绝，
无论recipe是否仍携带lens。跳过staged stamp、无条件放行check、禁用tail lens resample
时，对应case分别红；mutation均已恢复，`src/`无diff。

### Pixel layers composite, switch and persist through public surfaces

- Main cases：
  `a_layer_replaces_where_it_is_opaque_and_leaves_the_rest`、
  `the_develop_draws_its_layers_and_an_export_refuses_a_missing_one`、
  `layers_round_trip_through_the_recipe_and_refuse_unknown_keys`
- 当前执行者：
  `pixel_layer_alpha_opacity_and_resampling_are_visible_in_public_preview`、
  `pixel_layer_switch_and_missing_file_have_preview_and_export_contracts`、
  `pixel_layers_round_trip_in_recipe_json_and_clamp_opacity`
- 状态：3 条均为 `rewritten`

不直调私有composite/load snapshot。公开preview验收opaque/transparent texels、opacity=0.5
blend与跨尺寸同frame fraction；enabled=false和missing layer均不改变preview，而公开
`render_to_file`对missing layer严格拒绝并命名。recipe JSON保留path/enabled/opacity，
future key拒绝，NaN/3/-1 clamp为1/1/0。

composite忽略opacity、draws忽略enabled、clamp把所有opacity改成0.5时三条case分别红；
mutation均已恢复，`src/`无diff。

### Canvas BasePart and float thumbnail start

- Main cases：
  `the_base_part_is_the_profile_stage_and_nothing_after_it`、
  `a_float_base_thumbnails_without_the_half_unit_bias`
- 当前执行者：
  `base_part_contains_only_the_named_profile_stage`、
  `a_float_thumbnail_does_not_gain_half_a_code`
- 状态：两条均为 `rewritten`

公开BasePart保留camera profile与Look identity/amount/base/table，排除Look/camera tone work及
无关slider/base curve；没有named profile时neutral，base recipe显式关闭RAW default
capture sharpening，避免base和最终display/export各锐化一次。完整Look、取消profile-name
gate、丢explicit-zero sharpening时同一case在对应公开recipe结果处红。

float thumbnail在downscale/identity/fractional upscale多尺寸上与等价16-bit frame误差小于
一code；2×2 over-range/negative fixture输出plain mean `[0.375,1.5,-0.25]`。退回
`image::thumbnail_exact`时恢复约+0.5 bias并红。mutation均已恢复，`src/`无diff。

`an_old_recipe_with_a_stamped_base_curve_renders_as_it_did`与
`every_surface_shows_a_profile_naming_develop_as_the_export_renders_it`已改为两个显式
`external-gate`：

- `real_p39_old_recipe_keeps_its_historical_render_digest`通过公开16-bit render固定历史
  recipe的1000 px FNV-1a digest；
- `real_p39_profile_named_develop_matches_export_on_every_surface`通过公开calibration/start、
  base/master/fit-source与export入口，要求三种surface平均RGB code差≤1。

两者都要求`AUTOSHADE_FIT_CALIBRATION_DIR/p39.arw`；未配置时显式运行确定失败，默认明确
ignored。当前机器无授权RAW，因此不宣称gate已绿。

### Sony as-shot public corpus gate

- Main cases：
  `the_as_shot_reading_is_camera_raws_on_every_corpus_frame`、
  `the_sr2_reader_finds_the_daylight_preset_in_an_encrypted_block`、
  `the_corpus_files_read_camera_raws_as_shot`、
  `the_camera_calibration_is_the_bodys_reference_over_the_files_daylight_preset`
- 当前执行者：
  `real_sony_corpus_as_shot_wb_matches_camera_raws_grid`、
  默认`as_shot_wb_reads_finite_temperature_and_tint_from_dng_metadata`
- 状态：4 条均为 `external-gate`

显式ignored gate要求`AUTOSHADE_FIT_CALIBRATION_DIR`下p36–p42七个ARW，并通过唯一公开
`as_shot_wb(path)`固定Camera Raw的七组50 K/整数Tint结果；变量缺失或任一文件缺失均
失败。该入口实际穿过SR2 Daylight读取、body calibration与temperature/tint求解；main
对私有cipher self-inverse、IFD offset和diagonal helper的直接断言不复制。默认synthetic
DNG case保护AsShotNeutral/colour-matrix有界finite结果。当前无授权corpus，不宣称gate绿。

`the_daylight_preset_and_only_a_listed_body_move_the_reading`保持`open`：它要求altered-preset
与unlisted-model对照，但main只直调私有`camera_raw_as_shot`；尚无公开fixture或API执行者。

### Mask raster frame persistence, refusal and sampling

- Main cases：`mask_raster_frame.rs`全5条
- 当前执行者：
  `mask_raster_marker_names_its_frame_without_changing_pixels`、
  `mask_raster_mismatched_frame_is_refused_but_sensor_frame_is_portable`、
  `corrected_mask_raster_covers_the_same_pixels_as_its_sensor_twin`、
  `corrected_mask_raster_reads_back_into_the_sensor_frame`、
  `sensor_and_corrected_mask_rasters_export_the_same_public_mask_xml`
- 状态：5 条均为 `rewritten`

公开save/open保留PNG marker与mask pixels，unmarked raster是sensor frame，CA/vignette不
改变frame identity。marker/recipe mismatch在直接check与strict export中拒绝并命名双方，
sensor raster可跨recipe。corrected raster在Corrected/WarpedDownstream coverage中与
sensor twin误差<0.6 codes，错误按sensor读取显著更差；公开sensor readback同样恢复twin。
sensor/corrected同一Select Sky raster输出byte-identical CRS mask block。

跳过marker stamp、无条件放行frame check、禁用corrected sampling、跳过sensor inverse、
让XMP读取marker并改变mask block时，五条case分别红；mutation均已恢复，`src/`无diff。

下一小批继续使用真实public reader + synthetic ACR objects：

| 故障 premise | 公开分类 |
| --- | --- |
| blob bytes与directory/XMP digest不一致 | `DigestMismatch` |
| envelope version从4改成5 | `EncodingUnsupported` |
| digest-valid envelope内Brotli无效 | `Corrupt` |
| 实际解压101 bytes、XMP声明102 | `LengthMismatch` |

四条case都同时断言recipe不制造brush mask。把这四个refusal的public `name()`统一错误
改成`WrongClass`时，四条case全部在各自分类断言处红，另三类不受影响；mutation已恢复，
`src/xmp/read_masks.rs`无diff。

payload token层的下一对synthetic fixture分别携带unknown binary `h` opcode和完整record
后的trailing bytes；public reader不制造mask，并分别披露`PayloadUnsupported`与
`PayloadInvalid`。把两者的public分类名统一改成`WrongClass`时恰好两条case红，其他七类
保持绿；mutation已恢复。

资源边界批继续固定四个公开拒绝：

- table word必须为1，否则`PayloadUnsupported`且detail命名table word；
- record count在分配前受256上限；
- d-count在token walk前受65,536上限；
- state token同样计入65,536总token上限，即使没有新增dab。

同时把三个数量上限放宽到1,000,000时，三条case分别失去自己的早拒绝detail，其中
token fixture甚至错误生成mask；移除table-word检查时对应detail消失。四条case均红，
mutation已恢复，`src/xmp/brush_table.rs`无diff。

独立表隔离case使用同一个synthetic ACR的good object与unknown-opcode object。公开读取
保留good table mask，也保留bad correction的inline Paint，bad table不贡献partial
record并单独披露`PayloadUnsupported`。把table error改成整个Aggregate直接失败时，
bad correction消失、mask count从2变1，case红；mutation已恢复，
`src/xmp/read_corrections.rs`无diff。

正向顺序与merge批固定：

- two-object ACR按XMP owner顺序产生First/Second masks，First内部A/B、Second内部C；
- unchanged table mask做无关exposure merge后，token与uncompressed byte count各保留一次，
  不把binary records再合成Mask/Paint。

parser返回前反转records时A/B次序case红；merge强制不preserve等价mask block时table attr
消失、merge case红。mutation已恢复，`src/xmp/brush_table.rs`与
`src/xmp/merge.rs`无diff。

residual/gesture批把binary table与inline Aggregate放在同一correction，并用另一条
AI correction携带`h` state token与`BrushGestureInterpretation=0`。公开reader保留
inline component和gesture，preserving merge保留解释属性。强制清空base之外components
时inline Aggregate丢失；跳过AI Gesture body时gesture丢失；两条mutation分别红并已
恢复。

真实P04 sample改为显式external gate：
`AUTOSHADE_MB_SAMPLE_ROOT=/path cargo test --release --test xmp_external_contract_behavior real_mask_brush_sample_matches_stage_three_ground_truth -- --ignored --exact`。
缺环境变量或fixture文件会失败，不再silent return。当前机器未提供fixture，因此只
验证该gate编译，未宣称54/4/18、3043 dab ground truth已在本轮运行。

### Global XMP representation and disclosure

- Main cases本批：representable atmosphere projection、global export losses、
  unmodelled imported globals（attribute/property forms）、XML equals whitespace
- 当前执行者：`xmp_external_contract_behavior.rs` 的5条global cases
- 状态：5 条 `rewritten`

产品断言：

- payload-free artifact明确写Exposure/WB/Tint/Saturation/master curve，不写RGB curves
  或bitmap mask；两个不同loss分别说明native Bitmap omission与payload raster missing。
- neutral/representable edits无global export loss，base curve与active lens profile具名。
- unmodelled disclosure只命名foreign globals，不把owned/pass-through/modelled key、
  attribute value中的`crs:`文本、nested Look参数或local mask keys误报。
- attribute、property-element与mixed spelling结果一致；tab/CR/LF围绕`=`仍保留完整key。

旧case对内部`RECIPE_CONTROLS` tier完整列表的精确断言不迁移；新增/重排registry row是
架构/data-shape，不是用户行为，public loss结果才是执行者。

Mutation 证据：

- writer漏写Saturation时artifact case红。
- global loss derivation过滤掉lens_profile时loss list case红。
- property-element walk关闭、attribute whitespace退回space-only时对应两条unmodelled
  cases各自红。

mutation已恢复，`src/xmp/write.rs`与`src/xmp/losses.rs`无diff。

### Camera-raw namespace scope

- Main cases本批：conflicting binding import/secondary channels、default namespace、
  unused/used nested rebind、foreign alias、closed-scope release
- 当前执行者：`xmp_external_contract_behavior.rs` 的4条namespace cases
- 状态：7 条 `rewritten`

同一冲突必须让public reader neutral、merge refuse，并让unsupported/import-loss/
unmodelled-global三个secondary channels保持empty，只由`unparsable_crs_numbers`给出
一次not-imported原因。scope规则另外验收：

- default-bound camera-raw namespace拒绝并命名DEFAULT；
- nested foreign rebind未使用时harmless，使用crs name时拒绝；
- island关闭后canonical ancestor重新生效；
- foreign `zzz` alias声明本身harmless，实际使用时拒绝并命名prefix。

Mutation 证据：

- reader单独绕过conflict gate时Exposure 2.5错误导入。
- 三个secondary channels同时绕过gate时drop count先从0变1，case红。
- scope退回flat declaration scan时unused island也拒绝，outer exposure从0.5变0。
- default/foreign-alias arms错误放行时对应两个public cases分别红。

mutation已恢复，`src/xmp/read.rs`、`src/xmp/read_masks.rs`、`src/xmp/losses.rs`与
`src/xmp/scan.rs`无diff。

namespace hardening批把另外4条私有scanner断言改写成公开后果：

- unused foreign Description被原样保留，merge另插canonical settings而不污染foreign scope；
- 1025层live namespace与单tag 257 declarations均拒绝merge并命名budget；
- misnamed close不能提前释放foreign binding，reader neutral、merge refuse、diagnostic
  命名`urn:foreign`。

Merge finder错误按`xmlns:crs`属性名采用foreign Description时canonical binding消失；
声明budget放宽到2000时deep/flat两case都失去拒绝diagnostic；close pop忽略tag name时
Exposure 2.0错误导入。三组mutation均红并已恢复，`src/xmp/scan.rs`无diff。

### XML item spelling and crop integrity

- Main cases本批：whitespace-spelled curve item、inconsistent crop disclosure、
  rotated left-over-right crop、attribute control characters
- 当前执行者：`xmp_external_contract_behavior.rs` 的4条公开读写cases
- 状态：4 条 `rewritten`

产品断言：

- 合法的`<rdf:li >... </rdf:li >`空白拼写仍公开为完整curve points。
- 缺坐标或不可能的crop不产生partial import，并明确命名`Crop`诊断；完整crop正常导入且
  无误报。
- writer产生的rotated crop即使编码后`CropLeft > CropRight`，reader仍恢复crop与angle，
  且不误报；把同一坐标的angle改为0后才拒绝并披露。
- mask name中的tab/newline/CR以XML character references写入，公开round-trip恢复原值。

Mutation 证据：

- close-tag匹配临时退回精确`</name>`时，合法空白curve由两个点变成空。
- 临时绕过structural crop disclosure时，invalid crop仍被拒绝但原因消失。
- 临时把所有`CropLeft > CropRight`判为invalid时，writer-produced rotated crop被误报。
- 临时把attribute控制字符原样写入时，character references消失且round-trip不再守约。

四组mutation均红并已恢复，`src/`无diff。

### Pathological XML partial audit

两条 main case 仍为 `open`，没有因为私有 `find_matching_close` 通过就宣称产品已保护。
当前新增的公开执行者只完成以下断言：

- comment、CDATA和processing instruction中的`</rdf:Description>`是文本；preserving
  merge保留construct及其后的foreign property，并写入新Exposure。
- 未终止comment拒绝preserving merge，不猜测文档边界。
- 80,000个连续comments或processing instructions的公开merge在5秒资源预算内完成并
  保留foreign property。

Mutation 证据：

- matching-close忽略construct边界时，合法文档被错误拒绝，公开construct case红。
- matching-close与span scanner同时吞掉未终止comment时，公开merge panic，refusal
  case红。
- construct landmark在每步重新扫描时，640,129字节comments从约40 ms退化到34.63 s，
  资源case红。

未完成的具体断言是deep nesting：把main的20,000层shape送入真实
`merge_recipe_into_xmp`后超过60秒；80,000层资源case也无法完成。它们仍是产品性能
缺口，不能由私有helper测试、较小fixture或当前三个cases勾销。所有临时mutation均已
恢复，`src/`无diff。

### Creative Look and scope fallback

- Main cases本批：nested creative Look isolation、owned-child scope fallback
- 当前执行者：`xmp_external_contract_behavior.rs` 的3条新增cases，加上既有global/local
  round-trip cases
- 状态：2 条 `rewritten`

逐断言结果：

- outer Description的Exposure正常导入；creative Look内部的Clarity、Vibrance和curve不
  变成global user edits，内部坏数字也不产生将被误导为用户设置的loss disclosure。
- 同名Clarity放在top-level attribute或property element时都导入为12；隔离只排除nested
  profile参数，不吞真正的用户编辑。
- 既有global/local round trips执行owned curve和named mask的公开保存结果。
- 不完整Description仍从whole-document fallback恢复top-level Exposure。main对私有
  `crs_scope_inner(...).is_none()`的中间态断言不迁移。

Mutation 证据：

- 关闭own-scope隔离时，global Clarity/Vibrance从`(0,0)`污染为`(50,35)`。
- reader忽略top-level Clarity时，attribute/element两种输入都从12退化为0。
- 关闭malformed-document fallback时，公开Exposure从0.5退化为0。

三组mutation均红并已恢复，`src/`无diff。

### Straighten carrier and XML controls

- Main case：`straighten_only_activates_crop_and_round_trips_to_no_crop`
- 当前执行者：
  `straighten_without_crop_uses_a_full_frame_carrier_and_round_trips_without_crop`、
  `forbidden_xml_controls_are_removed_from_public_mask_names`
- 状态：`rewritten`

原case的两个主张已经拆开。CRS-only straighten artifact写出`HasCrop=True`和
`CropAngle=-2.500000`，reader恢复2.5°但不把full-frame carrier变成真实crop。独立的
mask-name case证明NUL/BEL既不进入公开XMP，payload-free reader得到的名称也是`sky`。

临时让`engine_to_lr_crop`拒绝所有`crop=None`输入时，artifact首先丢失
`HasCrop=True`；临时允许任意control character进入XML时，NUL/BEL直接出现在document。
两条case分别红，mutation均已恢复，`src/`无diff。

### Real Lightroom radial probe gate

- Main case：`the_probe_sidecars_decode_to_their_measured_ellipses`
- 当前执行者：`real_lightroom_radials_round_trip_declared_geometry`
- 状态：`external-gate`

main case的真实价值是验证受控Lightroom exports与合成几何模型一致，不是默认套件里
无语料时silent return。当前gate显式`#[ignore]`，递归读取
`AUTOSHADE_LR_PROBE_FIXTURES`，并对每个radial sidecar验收：

- 声明frame有效且radial通过公开reader导入；
- Top/Left/Bottom/Right byte-identical round-trip，Angle误差小于`1e-4`；
- crop字段不被发明或改变，tiff frame声明数值保持一致；
- 配置缺失、目录/文件不可读、frame无效或0个radial均失败。

当前机器未提供真实probe目录，因此只确认该gate编译，并实测未设置环境变量时红灯；
不宣称真实fixtures已通过。显式启用方式：

```bash
AUTOSHADE_LR_PROBE_FIXTURES=/path/to/lr-experiment \
  cargo test --release --test xmp_external_contract_behavior \
  real_lightroom_radials_round_trip_declared_geometry -- --ignored --exact
```

默认mutation保护由现有radial geometry/frame/crop public cases执行；external gate只验证
这些合成前提对真实Lightroom artifacts的转录。

### Rotation loss angle payloads

- Main case：`the_rotation_loss_names_the_angle`
- 当前执行者：
  `export_rotation_loss_carries_a_signed_rounded_angle_or_plain_fallback`、
  `import_rotation_loss_carries_a_signed_angle_and_distinguishes_unrotated`
- 状态：`rewritten`

export typed loss分别验收`37.412506 -> Rotation(37)`、`-12 -> Rotation(-12)`与
`0.4 -> Rotation(0)`；import typed loss分别验收可读负角`-43.945287 -> -44`、不可读
angle的plain fallback `0`，以及literal zero不产生rotation loss。

临时把export显示舍入改为`ceil`时第一条结果变成38；临时抹掉import可读angle时
`-44`变成0。两个cases分别红，mutation均已恢复，`src/`无diff。

### Lightroom radial inversion pair

- Main case：`lightroom_spells_one_inversion_bit_twice`
- 当前执行者：`lightroom_radial_inversion_uses_one_bit_and_rewrites_its_complement`
- 状态：`rewritten`

公开case遍历Lightroom实际出现与冲突输入的四种`(Flipped, MaskInverted)`组合。reader
不把`Flipped`写入engine geometry flag，只以`MaskInverted`作为净反转；writer把净值
写入`MaskInverted`并把其补值写入`Flipped`，再次公开读取后净效果不变。

临时重新读取`Flipped`时，observed pair `(true,false)`从净false变成净true；临时让
writer写matching pair时，artifact从`(false,true)`退化为`(false,false)`。两组mutation
均红并已恢复，`src/`无diff。

### Engine radial inversion export

- Main case：`our_own_flip_leaves_as_lightrooms_own_inversion`
- 当前执行者：`engine_radial_flip_and_inversion_export_as_one_lightroom_net_bit`
- 状态：`rewritten`

公开case遍历engine的四种`(flipped, inverted)`组合，把XOR净值写入
`MaskInverted`、补值写入`Flipped`，并从payload-free artifact重新读取相同净效果。
临时让`lr_net_inverted`忽略engine flip时，`(true,false)`输出从`(true,false)`反转成
`(false,true)`；case红，mutation已恢复，`src/`无diff。

### Lightroom gradient blend disclosure

- Main case：`a_lightroom_gradient_with_blend_mode_zero_imports_losslessly`
- 当前执行者：`plain_lightroom_gradient_imports_without_false_loss`、
  `base_only_nondefault_gradient_imports_shape_with_a_blend_mode_note`
- 状态：`rewritten`

Adobe-authored默认gradient通过公开reader导入一个mask，unsupported count为0，且不产生
import loss。临时把默认`MaskBlendMode=0`也分类成`BlendMode`时，geometry仍导入但
disclosure出现假警报，case红；mutation已恢复。

nondefault `mode=1,value=1`被迫作为唯一base时，shape仍导入且unsupported count保持0，
同时公开loss精确命名`BlendMode`。临时取消base-only disclosure时loss列表变空，第二条
case红。真实Lightroom `mode=1,value=0` subtract pair由下一条main case单独审计。

### Lightroom subtract value boundaries

- Main case：`a_real_lightroom_subtract_component_keeps_its_geometry`
- 当前执行者：
  `lightroom_subtract_pair_keeps_radial_geometry_with_a_typed_note`、
  `subtract_mask_value_zero_does_not_mute_the_adjustment`、
  `default_zero_mask_value_refuses_a_muted_component`、
  `partial_mask_value_refuses_default_and_subtract_components`
- 状态：`rewritten`

四条公开cases分别验收：

- `mode=1,value=0`保留radial coordinates，unsupported count为0，并给出唯一
  `BlendMode` typed note；
- value 0是subtract encoding，不把CorrectionAmount 1或Contrast 43清零；
- 同一个value 0在默认mode下仍代表muted component并拒绝；
- partial value `0.662178`在mode 0/1下都拒绝，不猜测opacity。

对应mutation依次删除subtract pair guard、把amount强制为0、把默认zero也当subtract、
放行partial value；四条cases分别红。所有mutation均已恢复，`src/`无diff。

### Lightroom roundness carry

- Main case：`a_lightroom_roundness_slider_is_carried_not_refused`
- 当前执行者：`lightroom_roundness_values_are_carried_without_rescaling`、
  `roundness_past_lightroom_range_refuses_the_radial`
- 状态：`rewritten`

`-30`、`+45`、`1`和legacy `0.25`都通过公开reader导入，无loss，并经过writer/read
保持相同数值；`101`越过Lightroom slider边界，mask拒绝且unsupported count为1。

临时把准入收窄到`[-1,1]`时范围内真实值被拒；放宽到`[-101,101]`时101错误导入。
两条cases分别红，mutation均已恢复，`src/`无diff。

### Nonzero inert local disclosure

- Main case：`a_nonzero_inert_local_no_longer_drops_the_whole_correction`
- 当前执行者：`nonzero_inert_local_keeps_the_mask_and_names_the_unmodelled_slider`
- 状态：`rewritten`

nonzero `LocalDefringe`保留radial与已建模Contrast 43，公开loss以correction name给出
`InertLocal("LocalDefringe")`，unsupported count保持0。临时把该note退回
`OutOfModel` refusal时mask数从1变0，case红；mutation已恢复，`src/`无diff。

### Stacked local-loss names

- Main case：`unknown_local_key_names_itself`
- 当前执行者：`unknown_local_and_curve_refine_losses_stack_and_name_the_correction`
- 状态：`rewritten`

带`LocalWhatsit=0.5`与非默认`LocalCurveRefineSaturation=80`的Sky correction仍导入；
公开loss列表同时包含`UnknownLocalKey`与`CurveRefineSaturation`，两条都带correction
name。分别关闭unknown-key scan和CurveRefine note时loss数都从2变1，case红。两组
mutation均已恢复，`src/`无diff。

### Lightroom bookkeeping keys

- Main case：`lightroom_bookkeeping_keys_are_known_not_unmodelled_sliders`
- 当前执行者：`lightroom_digest_ledger_is_not_reported_as_an_unmodelled_slider`、
  `nonzero_corrected_depth_is_named_without_dropping_the_mask`
- 状态：`rewritten`

neutral `LocalCorrectedDepth=0`、InputDigest和InputDigestVersion ledger保留mask且不产生
slider loss；digest version变化仍是ledger。只有numeric CorrectedDepth偏离观测值0时，
产生correction-named `InertLocal("LocalCorrectedDepth")`，mask继续导入。

临时把InputDigest移出known keys时neutral ledger被误报；把CorrectedDepth移出inert keys
时nonzero flag无声消失。两条cases分别红，mutation均已恢复，`src/`无diff。

### Untouched lossy mask preservation

- Main case：`preserve_masks_survives_a_lossy_import_the_user_did_not_touch`
- 当前执行者：`untouched_lossy_mask_block_survives_recipe_persistence_and_merge`
- 状态：`rewritten`

带rotation loss的Lightroom radial通过公开reader导入后，经过真实serde JSON
serialize/deserialize；用户未改mask时，preserving merge保留原
`MaskGroupBasedCorrections` block与Angle/Midpoint bytes，notes为空且输出只有一个mask
group。

临时把preserve条件退回旧的“recipe masks为空”判断时，原始block被近似投影替换，
case在verbatim block断言处红。mutation已恢复，`src/`无diff。

### Clean mask block with legacy recipe

- Main case：`a_clean_lightroom_mask_block_survives_a_recipe_that_never_saw_it`
- 当前执行者：`clean_lightroom_mask_block_survives_a_legacy_maskless_recipe`
- 状态：`rewritten`

clean Lightroom radial无import loss；通过真实serde JSON删除`schema_era`和`masks`构造
legacy recipe后，merge仍byte-preserve原mask block，输出只有一个mask group且无
replacement note。

临时把preserve条件重新绑到旧的`summary.defects > 0`时，clean block被删除，case红。
mutation已恢复，`src/`无diff。

### Clean mask replacement disclosure

- Main case：`replacing_a_clean_mask_block_names_what_it_replaced`
- 当前执行者：`edited_clean_mask_replacement_names_the_corrections_it_replaced`
- 状态：`rewritten`

用户修改clean imported radial后，merge产生一条note，命名1个被替换correction和1个edited
mask，不出现误导性的`0 thing(s)`。临时把note重新绑到`summary.defects > 0`时clean
replacement notes从1变0，case红；mutation已恢复，`src/`无diff。

### Legacy recipe global preservation

- Main case：`a_v0_30_recipe_does_not_strip_the_keys_it_never_had`
- 当前执行者：`legacy_recipe_missing_modern_fields_preserves_lightroom_globals`
- 状态：`rewritten`

最小legacy JSON只声明旧Exposure，没有`schema_era`或现代controls。merge保留Lightroom
原有Texture、全部Detail、manual CA、auto CA、PostCrop、Grain与Defringe共27个R25
attributes，不把serde defaults解释成用户清零。临时停止生成era-derived unspoken
keys时，首先删除`Texture=-20`，case红；mutation已恢复，`src/`无diff。

### R25 era membership through public merge behavior

- Main case：`the_era_gate_is_the_twenty_seven_keys_r25_added`
- 当前执行者：`legacy_recipe_missing_modern_fields_preserves_lightroom_globals`
- 状态：`rewritten`

main原case固定私有`era_attr_keys`、`owned_attr_keys`与helper返回数量；这些实现形状不再
断言。公开merge case改为逐项保留R25全部27个非默认XMP attributes。临时用旧控制
`contrast`等长替换`auto_lateral_ca`后固定数组仍通过编译，但merge无声删除
`crs:AutoLateralCA="1"`，case红；mutation已恢复，`src/`无diff。空profile与lens
identity的条件行为由公开profile merge/strength cases验收，不再借私有集合间接证明。

### Current-era global ownership

- Main case：`a_current_era_recipe_still_owns_every_key_it_states`
- 当前执行者：`current_recipe_owns_modern_globals_it_explicitly_clears`
- 状态：`rewritten`

current-era import明确把Texture与Grain清零时，merge发布`Texture=0`、移除zero Grain
block，并公开读回neutral Texture。临时把current recipe也当成未见过R25 controls时，
旧base被错误保留，case红；mutation已恢复，`src/`无diff。

### Per-key legacy era release

- Main case：`an_edited_key_leaves_the_era_gate_even_on_a_legacy_recipe`
- 当前执行者：`edited_legacy_key_leaves_the_era_gate_without_releasing_its_neighbors`
- 状态：`rewritten`

legacy recipe明确设置Texture=20时，merge写出唯一`Texture=+20`；未触碰Grain仍保留base
的30。临时把era gate改成whole-recipe untouched时Texture edit被吞掉，case红；
mutation已恢复，`src/`无diff。

### Legacy de-fringe block atomicity

- Main case：`the_era_gate_releases_the_de_fringe_block_whole`
- 当前执行者：`edited_legacy_defringe_rewrites_the_whole_block_once`
- 状态：`rewritten`

legacy recipe只编辑Purple amount时，公开XMP仍恰好包含一次六个de-fringe keys，并写出
新amount。临时把era gate改成per-key但保持artifact等价时case继续绿；临时让writer漏写
`DefringeGreenHueHi`时case红。测试因此不锁实现路径，只验收完整block结果；mutation
已恢复，`src/`无diff。

### v1.5 era boundary through public merge behavior

- Main case：`the_era_gate_names_the_keys_v1_5_0_added`
- 当前执行者：`v1_4_recipe_only_replaces_globals_from_its_own_era`
- 状态：`rewritten`

era-1 recipe保存到包含v1.5设置的Lightroom sidecar时，仍能把自己已知的旧`Texture`
清零，同时原样保留后来新增的44个attributes和它没有命名的lens profile identity。
main原case固定私有key list、owned集合、helper返回数量与越界helper输入；当前case只验收
公开文件结果。临时用旧控制`contrast`等长替换`hdr_edit`后编译仍通过，但merge无声
删除`crs:HDREditMode="1"`，case红；mutation已恢复，`src/`无diff。

### Mask Color tint public round-trip and refusal

- Main case：`the_mask_colour_tint_imports_exports_and_round_trips`
- 当前执行者：`supported_mask_tint_imports_exports_and_round_trips_without_loss`、
  `mask_tint_strength_outside_the_swatch_range_is_refused`
- 状态：`rewritten`

合法的231°、73% Lightroom mask Color swatch公开导入为同值且无loss，导出为
`LocalToningHue=231` / `LocalToningSaturation=0.73`并再次读回同值。临时让writer
省略百分比除100后，导出拼写错误，round-trip case红。错误路径单独验收150% swatch
不产生mask、计为一个unsupported correction并给出`OutOfModel`；临时把reader上限
放宽到150后该case红。两次mutation均已恢复，`src/`无diff。

### Parametric curve public contract

- Main case：`the_parametric_curve_round_trips_as_lightroom_writes_it`
- 当前执行者：`lightroom_parametric_curve_merges_once_and_reopens_unchanged`、
  `moving_only_a_parametric_split_exports_the_whole_curve_block`、
  `neutral_recipe_does_not_invent_a_parametric_curve`
- 状态：`rewritten`

main混合的三个产品主张拆开验收：Lightroom七字段曲线merge后各出现一次并读回同值；
只移动一个split也写完整block；neutral recipe不新增Parametric属性。临时错读
`ParametricDarks`、忽略split movement、无条件写block时，三个case分别红；mutation
均已恢复，`src/`无diff。

### Parametric curve era ownership

- Main case：`a_v1_4_recipe_keeps_the_parametric_curve_it_never_had`
- 当前执行者：`v1_4_recipe_only_replaces_globals_from_its_own_era`、
  `edited_v1_4_parametric_region_rewrites_the_whole_curve_once`
- 状态：`rewritten`

未编辑的era-1 recipe保留它从未表达的Lightroom curve，同时仍能清除自己已知的
Texture；编辑一个Parametric region后，七字段整块各写一次且新值到达文件。临时从
whole-block era规则移除`param_`后，`ParametricLights=+30`被吞掉，case红；mutation
已恢复，`src/`无diff。

### Calibration and black-and-white public contract

- Main case：`calibration_and_black_and_white_round_trip_as_lightroom_writes_them`
- 当前执行者：`lightroom_calibration_and_black_and_white_merge_once_and_reopen_unchanged`、
  `one_calibration_edit_exports_the_whole_block_without_black_and_white`、
  `black_and_white_switch_exports_the_whole_neutral_mixer_without_calibration`、
  `neutral_recipe_does_not_invent_calibration_or_black_and_white`、
  `false_black_and_white_switch_imports_as_color`
- 状态：`rewritten`

Lightroom Calibration七字段与B&W八段mixer公开导入、各写一次并读回同值；单个
Calibration edit与B&W switch各自写完整block且不带另一块；neutral recipe不新增任一
block；显式`False`保持彩色。临时错接BlueHue、漏写ShadowTint、只写非零mixer、
无条件写两个block、把False读作True时，各自case分别红。嵌套Look中的B&W/BlueHue
也已纳入既有own-scope case；全部mutation已恢复，`src/`无diff。

### Point Colors Lightroom compatibility

- Main case：`point_colors_round_trip_and_leave_the_placeholder_alone`
- 当前执行者：`lightroom_no_swatch_placeholder_stays_one_untouched_element`、
  `lightroom_point_color_merges_once_and_reopens_number_for_number`、
  `point_colors_export_between_global_curves_and_mask_corrections`、
  `current_recipe_can_clear_lightroom_point_colors`、
  `v1_4_recipe_preserves_point_colors_it_never_represented`、
  `real_point_color_replaces_the_lightroom_placeholder_once`
- 状态：`rewritten`

六个case分别验收Lightroom十九个`-1` placeholder原样保留、真实十九数swatch逐数往返且
只出现一次、curve/PointColors/masks元素顺序、current-era清除、era-1保留、真实swatch
替换placeholder且不产生误导note。临时破坏placeholder识别、交换前两个数字、交换元素
顺序、收窄current ownership、删除era gate、取消recipe-owned元素时，六个case分别红；
mutation均已恢复，`src/`无diff。

### Unreadable Point Colors preservation and disclosure

- Main case：`an_unreadable_point_color_block_is_named_kept_and_replaced_out_loud`
- 当前执行者：`unreadable_point_color_records_are_refused_and_named`、
  `unreadable_point_color_block_is_preserved_without_a_replacement`、
  `unreadable_point_color_block_is_replaced_with_disclosure`
- 状态：`rewritten`

六类不可读records（18/20个数字、越界sample、倒序window、混合坏item、超过swatch上限）
均通过公开诊断命名为`PointColors`且不产生修复后的swatch；无replacement时原元素逐字保留
且无note；有真实replacement时只剩一个新元素并产生一条明确披露。临时接受尾随数字、
让空recipe拥有不可读block、抑制replacement note时，三个case分别红；mutation均已
恢复，`src/`无diff。

### Crossed Look close stays outside user edits

- Main case：`a_crossed_name_look_is_dropped_from_the_scope_not_promoted_by_it`
- 当前执行者：`crossed_look_close_does_not_promote_nested_edits_or_block_merge`
- 状态：`rewritten`

交叉`<crs:Look>…</crs:Foo>`下，公开reader仍读取顶层Exposure，不把嵌套Clarity提升为
用户slider，公开merge仍成功。临时忽略close-name但保留等价nested-scope过滤时case继续
绿；改回历史的scope失败→整文档fallback后Clarity变成50，case红。测试因此验收产品
结果而非scanner分支；mutation已恢复，`src/`无diff。

### Edited lossy mask publishes the newest intent

- Main case：`an_edited_mask_overwrites_and_says_so`
- 当前执行者：`edited_lossy_mask_replaces_the_original_block_with_disclosure`
- 状态：`rewritten`

用户把有rotation loss的imported radial Exposure改为1.25后，merge移除原
`Angle=37.412506` block，产生一条同时命名1个unsupported thing与1个edited mask的
note，公开读回Exposure 1.25。临时把任何defective base重新设为无条件preserve时旧angle
仍在文件中，case红；mutation已恢复，`src/`无diff。

### Lightroom component stack base selection

- Main case：`a_multi_component_correction_imports_its_base_and_every_ordered_shape`
- 当前执行者：`lightroom_component_stack_uses_the_first_add_as_base_and_keeps_every_shape`
- 状态：`rewritten`

五种公开Lightroom component stacks验收：一个correction只导入一个composed mask；base是
文件顺序中的第一个add component，若全为subtract则退回第一个shape；其余components
全部按数量保留，不再产生过时的`MultiComponent` loss。临时永远取last时trailing linear
抢走leading radial；永远取first时subtract抢走后续add base；两次case均红且mutation
均已恢复，`src/`无diff。

### Rotation disclosure across composed components

- Main case：`every_imported_radials_withheld_rotation_is_disclosed_and_composition_is_preserved`
- 当前执行者：`stacked_radial_rotation_is_disclosed_without_false_composition_losses`
- 状态：`rewritten`

rotated radial无论是base还是保留的component，都通过公开loss API披露`Rotation(37)`，
同时不产生已过时的`MultiComponent`；受支持的subtract component也不误报`BlendMode`。
临时只收集base reasons时component rotation消失；临时把mode 1重新判成unsupported时
subtract出现BlendMode loss；两次case均红，mutation已恢复，`src/`无diff。

### Import losses reach grouped public prose

- Main case：`import_loss_reasons_all_reach_the_prose`
- 当前执行者：`every_import_loss_reason_reaches_grouped_public_disclosure`，以及真实
  `Unrepresentable` / `OutOfModel`导入cases
- 状态：`rewritten`

公开`describe_import_losses`对每个当前reason都输出非空用户文案和correction name，
包含imported mask计数；不同角度的Rotation与不同slider的InertLocal各合并为一行。真实
导入fixtures分别证明只有`Unrepresentable`与`OutOfModel`进入unsupported count。临时
用重复variant等长替换`ALL`中的UnknownLocalKey时该文案消失；把same-kind改成完整值
相等时Rotation/InertLocal payload不能分组；两次case均红。main的私有rank与固定顺序
不再断言；mutation已恢复，`src/`无diff。

### Local curve public file behavior

- Main cases：`local_curves_round_trip`、
  `local_curve_serialization_has_no_space_after_the_comma`、
  `sparse_curves_stay_sparse`、
  `a_correction_with_curves_no_longer_reports_a_local_curve_loss`、
  `an_unreadable_local_curve_is_named_not_swallowed`
- 当前执行者：五个对应的`tests/xmp_external_contract_behavior.rs`公开cases
- 状态：`rewritten`

Lightroom Red+Green稀疏local curves逐值导入并再次读回，Main/Blue不被发明；local点使用
`x,y`、global点使用`x, y`，bare MainCurve位于CorrectionMasks前；red-only与plain
mask保持稀疏；可读curve无假loss；不可读BlueCurve不丢mask、不被修复，并产生唯一
`LocalCurve` loss。临时错接Green key、统一comma拼写、为空curve写元素、把成功parse
判成loss、要求四curve全坏才披露时，五个case分别红；mutation均已恢复，`src/`无diff。

### Lens profile switch spellings and exact key

- Main case：`the_sidecar_lens_profile_switch_is_read_in_both_spellings`
- 当前执行者：两个新XMP contract cases与两个既有domain behavior cases
- 状态：`rewritten`

公开reader接受Adobe的`0/1`与布尔`true/False`拼写；key缺失或值非法时返回no opinion；
相似的`LensProfileName="1"`不能回答`LensProfileEnable`。临时把lowercase true读为false、
或改读LensProfileName时，两个新case分别红；既有cases继续验收False与非法值；
mutation已恢复，`src/`无diff。

### Render-time mask warp stops at the XMP boundary

- Main case：`the_mask_warp_never_reaches_the_xmp_boundary`
- 当前执行者：`render_time_mask_warp_never_changes_the_xmp_boundary`
- 状态：`rewritten`

同一个公开correction同时携带linear base、radial component与brush dab stream；给recipe
加入明显non-identity的render-time mask warp后，payload-free Lightroom mask block逐字
不变，重新打开仍得到相同base/component geometry、dab bytes与radius/flow/center
weight。构造过程中剔除了whole-document disclosure差异和无frame/非法dab等无关变量；
临时把warp状态泄漏进mask element时case红；mutation已恢复，`src/`无diff。

### Channel curves carry an identity composite

- Main case：`channel_curves_always_travel_with_a_composite_curve`
- 当前执行者：`channel_curve_without_composite_exports_identity_and_round_trips`
- 状态：`rewritten`

只有BlueCurve且无用户composite时，公开XMP先写identity ToneCurvePV2012再写Blue；
reader把identity还原为空logical composite并保留Blue；完全无curve的recipe仍不写
composite。临时删除identity fallback后公开composite元素消失，case红；mutation已
恢复，`src/`无diff。

### Local scales, Feather compatibility and manual lens keys

- Main cases：`renders_local_masks_with_correct_scale`、
  `radial_feather_converts_both_ways_and_keeps_legacy_own_scale`、
  `renders_manual_vignette_only_when_set`、
  `renders_manual_distortion_only_when_set`
- 当前执行者：四个对应的XMP external contract cases
- 状态：`rewritten`

公开XMP逐项验收linear/radial geometry、local EV ÷4、普通local sliders ÷100、inversion、
handles、Feather×100与empty-mask omission；reader同时接受Lightroom Feather=72→0.72及
legacy 0.4→0.4。manual vignette只在set时写amount/midpoint，manual distortion保留正负
号且zero省略。临时改错EV scale、Feather write/read scale、无条件写vignette、丢负号时
四个cases分别红；mutation均已恢复，`src/`无diff。

### Texture fresh, foreign and merge behavior

- Main cases：`texture_round_trips_through_xmp`、
  `a_cleared_texture_disappears_from_a_merged_document`
- 当前执行者：`texture_positive_negative_and_zero_values_round_trip_through_xmp`、
  `texture_merge_replaces_one_owned_key_and_preserves_foreign_globals`
- 状态：`rewritten`

fresh +26/-40/0三值按Lightroom signed spelling写出并公开读回；foreign +26可导入。merge
把旧+20唯一替换为-8或显式0，保留未建模PointColor，clear后公开读回neutral。临时省略
zero、丢negative sign、从owned keys删除Texture时，两个cases分别红；mutation均已恢复，
`src/`无diff。

### Detail companions and manual CA ownership

- Main case：`detail_subcontrols_round_trip`
- 当前执行者：`detail_and_manual_ca_controls_use_lightroom_spellings_and_round_trip`、
  `neutral_detail_controls_stay_absent_except_engine_color_nr_zero`、
  `clearing_detail_controls_removes_stale_lightroom_values`
- 状态：`rewritten`

非默认Sharpen radius/detail/mask、luma/chroma NR companions、manual CA pair与auto-CA按
Lightroom拼写输出并逐字段读回；neutral companion keys保持缺失，唯一例外是engine值
`ColorNoiseReduction=0`；clear merge移除旧radius/auto-CA并唯一替换旧ColorNR 25为0。
临时去掉radius正号、发明neutral radius、从owned keys删除ColorNR时，三个case分别红；
mutation均已恢复，`src/`无diff。

### Absent and explicit-zero companion semantics

- Main cases：`an_absent_sharpening_amount_leaves_the_sidecar_to_lightroom_and_a_real_zero_is_stated`、
  `a_companion_stated_at_zero_is_a_value_and_an_absent_one_is_lightrooms_default`
- 当前执行者：`absent_explicit_zero_and_nonzero_sharpening_keep_distinct_meanings`、
  `companion_explicit_zero_round_trips_without_inventing_absent_defaults`
- 状态：`rewritten`

absent Sharpening不写key并按RAW/JPEG解析为40/0；明确0写`Sharpness=0`、读回
explicit-zero且两类source都为0；非零40两类都为40。Lightroom明确Detail/GrainSize 0
导入精确metadata、区别于absent defaults、只写真实zero，era-0仍可发布真实zero。
临时让writer忽略metadata、reader清空metadata、era gate忽略metadata时，两个cases
分别红；mutation均已恢复，`src/`无diff。

### Sharpening amount is 1:1 through 150

- Main case：`a_full_lightroom_sharpening_amount_imports_as_itself`
- 当前执行者：`lightroom_sharpening_amount_is_one_to_one_through_the_150_boundary`
- 状态：`rewritten`

真实40与maximum 150按1:1导入；rendered 60与150按1:1写出且150完整往返；150不是
unparsable，151明确披露Sharpness越界。临时恢复旧reader×1.5、writer×⅔、或把catalogue
ceiling放宽到151时，case分别红；mutation均已恢复，`src/`无diff。

### De-fringe representation, bounds and neutral block

- Main cases：`defringe_round_trips_both_serialization_forms`、
  `nondefault_hue_bounds_survive`、
  `a_real_defringe_block_imports_as_a_noop`
- 当前执行者：三个对应的XMP external contract cases
- 状态：`rewritten`

attribute form用unsigned amount并逐值往返；element form读取同一契约，缺失purple window
回到Adobe 30/70。真实39/79 window保存后不被default吞掉，缺失green window写40/60。
neutral recipe总写完整六字段；真实default block与silent document都是no-op，amount 3不是。
临时改signed拼写、错接element key、强制default window、漏GreenHueHi、缺失fallback到0时，
三个cases分别红；mutation均已恢复，`src/`无diff。

### Modelled Detail keys leave unknown disclosure

- Main case：`unmodelled_list_no_longer_names_the_detail_block`
- 当前执行者：`modelled_detail_and_defringe_keys_leave_unknown_global_disclosure`
- 状态：`rewritten`

公开unknown-global disclosure不再命名任何Detail/manual-CA/de-fringe key，同时仍命名
真实未知`PointColor`，且代表值确实进入recipe而非被扫描器忽略。临时从owned universe
移除`DefringeGreenHueHi`后它重新出现，case红；mutation已恢复，`src/`无diff。

### Upright bookkeeping pass-through is verbatim

- Main case：`passthrough_round_trips_verbatim`
- 当前执行者：`upright_passthrough_values_round_trip_verbatim_in_adobe_order`
- 状态：`rewritten`

六个指定Upright bookkeeping values按原始字符串导入、输出、读回，并保持Adobe block顺序；
owned Perspective与CameraProfile走各自字段，CameraProfileDigest继续作为unknown披露；
profile identifier XML escape后可读回原值。临时等长遗漏FocalLength或交换Version/
FocalLength顺序时case分别红；mutation均已恢复，`src/`无diff。相邻empty/legacy/
regenerate/scope cases未由此提前关闭。

### Pass-through absence, merge ownership and scope

- Main cases：`an_empty_passthrough_map_leaves_the_sidecar_bytes_unchanged`、
  `a_recipe_that_never_saw_a_transform_block_does_not_delete_one`、
  `passthrough_survives_a_regenerate`、
  `passthrough_reads_the_element_form_and_never_the_nested_look`
- 当前执行者：三个新增公开cases；regenerate由上一条fresh writer case等价执行
- 状态：三条`rewritten`、一条`equivalent`

empty map不发明Upright keys，legacy JSON缺字段时仍解析为空。merge区分blind current
recipe（保留Upright/Profile、清除owned Perspective）、era-1（保留后来字段）、seen
recipe（各写一次）、edited profile（唯一替换）、silent profile name（保留Lightroom值）。
element form只读top-level Description，nested Look decoys与nested-only文档都不提升。
临时发明UprightVersion、对blind recipe剥离pass-through、平扫passthrough/profile时，
三个cases分别红；mutation均已恢复，`src/`无diff。

### Creative Look baked half and render gates

- Main cases：`a_creative_look_is_read_for_its_baked_half_and_nothing_else`、
  `a_look_with_nothing_baked_is_neutral_and_no_look_at_all_is_none`、
  `a_monochrome_look_renders_black_and_white`
- 当前执行者：三个对应的creative Look公开cases
- 状态：`rewritten`

Look的name/amount/base profile/table、baked sliders与curve进入CreativeLook，但不污染
photographer sliders；LookTable被披露。table-only Look存在但neutral并被render过滤；
缺失Amount默认1，无Look为None。Look自带monochrome switch与用户switch都能独立触发
灰度。临时错接baked Clarity、把缺失Amount设0、移除neutrality filter、忽略Look灰度
switch时，三个cases分别红；mutation均已恢复，`src/`无diff。

### Pass-through diagnostics and Look publication

- Main cases：`a_passthrough_value_is_never_called_unparsable`、
  `a_creative_look_reaches_lightroom_from_a_fresh_document_and_a_lookless_merge`
- 当前执行者：`passthrough_and_string_profile_values_are_never_numeric_parse_errors`、
  `creative_look_writes_fresh_adds_to_lookless_merge_and_preserves_existing_base`
- 状态：`rewritten`

Profile/Upright字符串永不进入numeric diagnostics，同文档越界Contrast仍被命名且原始
passthrough可导入。fresh recipe写一个完整Look并读回；lookless base获得一个；已有Look
的base保留自己的一个，payload仍恢复recipe状态；无Look不发明元素。临时取消diagnostic
exemption、删除fresh Look、对已有base无条件追加Look时，两个cases分别红；mutation均已
恢复，`src/`无diff。

### Post-crop and grain now render

- Main case：`carried_effects_round_trip_and_render_nothing`
- 当前执行者：`post_crop_and_grain_controls_round_trip_with_sparse_neutral_keys`、
  `post_crop_vignette_and_grain_each_change_finished_pixels`
- 状态：`rewritten`（旧render-nothing断言由当前产品行为替换）

post-crop/grain字段保持Lightroom拼写、sparse neutral keys与完整读回。main旧断言要求
两类效果“不改变像素”，但当前registry与`render/finish.rs`均已把它们实现为Rendered；
公开`frame_and_finish`现在分别证明vignette与grain都会改变finished pixels。临时漏写
GrainFrequency、禁用Vignette、禁用Grain时两个cases分别红；mutation均已恢复，
`src/`无diff。

### Current rendered controls produce no render-gap warning

- Main case：`the_render_gaps_name_what_lightroom_renders_and_this_engine_does_not`
- 当前执行者：`tests/domain_behavior.rs::a_fully_rendered_global_recipe_has_no_render_gap_disclosures`
- 状态：`rewritten`

default recipe、真实neutral de-fringe block、非默认exposure/Texture/post-crop/grain以及
非空pass-through均不产生公开render-gap warning。临时把真实grain或pass-through错标为
`CarriedOnly`时case分别红。main的私有synthetic `Control`和精确registry tier枚举属于
实现/架构形状，不再复制；mutation均已恢复，`src/`无diff。

### Bitmap masks stay out of classic XMP

- Main case：`bitmap_masks_are_skipped_by_the_xmp_writer`
- 当前执行者：`bitmap_masks_are_omitted_without_hiding_native_masks_or_leaving_empty_shells`
- 状态：`rewritten`

payload-free mixed XMP保留唯一native Gradient correction，省略bitmap correction与路径，
重新打开只得到native mask；all-bitmap recipe不留下空MaskGroup shell。临时把Bitmap
伪装成Gradient时correction数量从1变2，case红；mutation已恢复，`src/`无diff。

### Mask export losses match the projection

- Main case：`the_writer_names_bitmap_components_and_exports_native_components`
- 当前执行者：`mask_export_loss_matrix_names_each_omission_and_matches_the_projection`
- 状态：`rewritten`

公开loss set与prose逐名覆盖whole Bitmap、Disabled、omitted Bitmap component、带符号
Rotation、Recolour和未命名mask；输出correction数量与无path泄漏一致，faithful/no-mask
保持无披露。临时抑制component或recolour loss时case分别红；whole Bitmap/Disabled/
native arms同时由既有`xmp_export_preserves_spellable_masks_and_names_each_omitted_bitmap`
保护；mutation均已恢复，`src/`无diff。

### Every mask export reason reaches public prose

- Main case：`mask_loss_reason_all_covers_every_variant`
- 当前执行者：`every_mask_export_reason_reaches_grouped_public_disclosure`
- 状态：`rewritten`

公开`describe_mask_losses`命名每个当前export reason与mask；不同角度的Rotation payload
合并为一行。临时等长遗漏RasterNotEmbedded或把same-kind改为完整值相等时case分别红；
真实writer fixtures继续负责触发每种category。main的私有rank与固定顺序不再复制；
mutation均已恢复，`src/`无diff。

### Frameless rotated Lightroom radial still imports

- Main case：`a_lightroom_radial_with_angle_imports`
- 当前执行者：`frameless_rotated_lightroom_radial_imports_geometry_and_names_only_rotation`
- 状态：`rewritten`

无frame声明的37.412506° radial仍导入一个mask；angle按契约置0并披露，原top/feather/
inversion/local EV保留，unsupported count为0且唯一loss是`Rotation(37)`。临时恢复旧
Angle-present refusal后mask数量变0，case红；mutation已恢复，`src/`无diff。

### Radial Midpoint and Version stay component-local

- Main case：`radial_midpoint_and_version_round_trip`
- 当前执行者：`radial_midpoint_and_version_round_trip_without_range_component_collision`
- 状态：`rewritten`

非默认Midpoint 37/Version 3无loss导入、相邻写出并读回同一geometry；radial Version 2
与后续RangeMask Version 3同处correction时仍保持2。初版range arm被payload直接恢复
recipe而vacuous，改为payload-free公开读回后，强制Version=3 mutation在2→3处红；
默认Midpoint与漏写Version mutations也分别红；mutation均已恢复，`src/`无diff。

### Out-of-frame radial corners stay raw

- Main case：`out_of_frame_radial_corners_survive_a_round_trip`
- 当前执行者：`out_of_frame_radial_corners_import_and_export_without_clamping`
- 状态：`rewritten`

Lightroom `Top=-0.153271`与`Bottom=1.802847`逐值导入，payload-free XMP按原拼写输出，
并读回同一mask。临时在reader或writer clamp到0..1时case分别红；mutation均已恢复，
`src/`无diff。

### Radial corner encoding keeps both Lightroom arrangements

- Main case：`the_radial_corner_encoding_round_trips_both_lightroom_arrangements`
- 当前执行者：`radial_corner_encoding_round_trips_both_lightroom_arrangements`
- 状态：`rewritten`

四组声明frame的Lightroom radial覆盖Left<Right、Left>Right与unrotated；四corners逐字
回写，angle误差小于1e-4。临时在writer对Left/Right做min/max排序时反向arrangement
case红；mutation已恢复，`src/`无diff。

### Radial decode refuses only degenerate folds

- Main case：`a_radial_whose_corners_do_not_decode_is_refused_and_named`
- 当前执行者：`radial_decode_refuses_only_degenerate_folds_and_names_the_drop`
- 状态：`rewritten`

zero-area与zero-width@0° radial被拒、计数并具名`OutOfModel`；同样zero-width在tilt下
与反向corner pair的正负tilt都导入为非hairline shape。临时删除zero guard或恢复旧
positive-fold guard时case分别红；mutation均已恢复，`src/`无diff。

### Unreadable radial angle is disclosed with a known frame

- Main case：`an_unreadable_angle_is_disclosed_even_when_the_frame_is_known`
- 当前执行者：`unreadable_radial_angle_is_disclosed_even_with_a_known_frame`
- 状态：`rewritten`

声明frame的radial即使Angle文本不可解析，geometry仍以angle0导入，并产生唯一具名
`Rotation(0)`。临时只在frame缺失时披露后loss列表为空，case红；mutation已恢复，
`src/`无diff。

### Rotated radial matches measured pixel ellipse

- Main case：`a_rotated_lightroom_radial_decodes_to_the_measured_ellipse`
- 当前执行者：`rotated_lightroom_radials_decode_to_measured_pixel_ellipses`
- 状态：`rewritten`

两个声明frame的Lightroom probes通过测试侧独立2×2矩阵解析，得到实测major/minor axes、
区分性ratio与screen tilt。临时对signed half-axes取abs时probe #8 major axis偏离并红；
测试不调用生产私有SVD helper，mutation已恢复，`src/`无diff。

### Measured Lightroom crops reproduce delivered dimensions

- Main case：`the_seven_measured_lightroom_crops_reproduce_their_exported_dimensions`
- 当前执行者：`measured_lightroom_crops_produce_their_exported_dimensions`
- 状态：`rewritten`

七组实测Lightroom crop block通过公开XMP reader进入recipe，再由公开render geometry计算
其可交付尺寸；均匹配对应的实际导出尺寸。旧case中“naive/opposite-sign公式不匹配”的
实现对照不复制；符号方向由相邻精度round-trip case独立保护。临时把rotated-corner
decode退化为axis-aligned extents后，P11从实测8302×6277漂到8316.49×6258.26，
case红；mutation已恢复，`src/`无diff。

### Measured Lightroom crop corners survive public round-trip

- Main case：`the_crop_corner_encoding_round_trips_what_lightroom_wrote`
- 当前执行者：`measured_lightroom_crop_corners_survive_import_and_export`
- 状态：`rewritten`

同七组crop block经公开reader与framed writer后，四个corners只允许落在各样本已测得的
clamp loss内，`CropAngle`保持原精度。临时把writer的`p*cos-q*sin`改成加号后，P11
`CropLeft`从0.119389漂到0.120917，case红；mutation已恢复，`src/`无diff。

### Inverted crop corners remain legal under tilt

- Main case：`an_inverted_crop_arrangement_is_read_rather_than_discarded`
- 当前执行者：`rotated_left_over_right_crop_is_imported_without_false_disclosure`
- 状态：`rewritten`

构造的Left>Right tilted crop逐边读回原crop、保留-35°且无diagnostic；同一corners把angle
压成0后被拒并披露。临时恢复pre-R27全局ordering guard后合法crop被丢弃，case红；
mutation已恢复，`src/`无diff。

### Tilted crop keeps precise signed angle

- Main case：`a_tilted_crop_survives_a_whole_document_round_trip`
- 当前执行者：`tilted_crop_keeps_six_decimal_angle_and_edges_through_document_round_trip`
- 状态：`rewritten`

P08式crop导入engine straighten +3.27438，writer输出`CropAngle=-3.274380`，payload-free
读回四edges误差<1e-5。临时把writer降为一位小数或移除engine→Lightroom符号反转时
case分别红；mutation均已恢复，`src/`无diff。

### Frameless tilted crop respects document provenance

- Main case：`a_frameless_tilted_crop_is_dropped_for_a_foreign_document_and_kept_for_ours`
- 当前执行者：`frameless_tilted_crop_is_disclosed_for_foreign_xmp_and_lossless_for_ours`
- 状态：`rewritten`

外部无frame声明的倾斜crop保留1.5° straighten，但不生成crop，并通过
`crop_import_note`披露无法放置；AutoShade自己写出的同类文档去掉私有payload后仍精确
读回crop且没有loss note。临时让两种provenance都走`verbatim()`后，外部文档静默获得
crop，case在公开`crop.is_none()`断言处红；mutation已恢复，`src/`无diff。

### Crop overshoot disclosure uses the straightened axis

- Main case：`the_crop_overshoot_note_counts_pixels_of_the_straightened_frame`
- 当前执行者：`crop_overshoot_is_trimmed_and_disclosed_in_straightened_axis_pixels`
- 状态：`rewritten`

公开framed writer构造的crop越过straighten后底边10%；payload-free reader把bottom裁到
1.0，公开note报告176 px。临时把overshoot fraction乘以源宽后，文案变成264 px并使
case红；mutation已恢复，`src/`无diff。

### Retouch areas remain outside local-adjustment accounting

- Main case：`a_retouch_area_is_not_counted_as_a_local_adjustment`
- 当前执行者：`lightroom_retouch_areas_stay_out_of_local_adjustment_counts`
- 状态：`rewritten`

真实形状的RetouchAreas ellipse在一个local correction旁导入为一个retouch；公开recipe仍
只有一个mask，unsupported correction与import loss均为0。临时让公开reader不接入
RetouchAreas后retouch静默消失，case红；mutation已恢复，`src/`无diff。

### Lightroom spot removal keeps fill, geometry and execution

- Main case：`lightrooms_spot_removal_reads_back_with_its_fill_and_its_shape`
- 当前执行者：
  `lightroom_retouch_fill_modes_keep_their_known_origins`、
  `lightroom_retouch_donors_require_both_coordinates`、
  `lightroom_retouch_ellipse_becomes_a_scaled_heal_spot`、
  `lightroom_retouch_missing_feather_uses_a_safe_default`、
  `lightroom_retouch_brush_becomes_an_executable_heal_plan`
- 状态：`rewritten`

原14断言按公开产品主张拆为五条：三种实测fill保留origin且未知fill不冒充已知语义；
donor必须两坐标齐全并转换为heal-plan offset；ellipse在300×200 frame成为半径0.075的
spot；缺失feather使用0.4安全默认；brush保留实测dab并生成非空generative heal plan。
分别误分类firefly、接受半个donor、漏掉短边尺度、把默认feather清零、跳过brush执行时，
对应case各自变红；mutation均已恢复，`src/`无diff。

### HDR attributes use Lightroom's public wire contract

- Main case：`hdr_edit_mode_and_its_sdr_rendition_round_trip_in_lightrooms_spellings`
- 当前执行者：
  `hdr_mode_uses_lightrooms_numeric_switch_and_strict_reader`、
  `hdr_headroom_round_trips_as_a_signed_two_place_decimal`、
  `hdr_sdr_rendition_controls_round_trip_as_signed_integers`
- 状态：`rewritten`

三个payload-free case分别验收numeric-only mode（仅`"1"`开启）、signed two-place
headroom和七个signed-integer SDR controls。writer改写为`True`、headroom降为整数、漏写
`SDRContrast`时对应case独立红；reader把“非0”都当开启时，absent mode也错误开启并红。
mutation均已恢复，`src/`无diff。

### Lightroom's measured HDR sidecar imports without our payload

- Main case：`lightrooms_own_hdr_sidecar_reads_as_the_mode_and_headroom_it_states`
- 当前执行者：
  `lightrooms_hdr_sidecar_imports_its_mode_headroom_and_neutral_sdr_controls`
- 状态：`rewritten`

仓库内8,165-byte Lightroom 9.4 XMP fixture不含AutoShade payload，经公开reader得到HDR
mode on、+2.30 headroom和七个0 SDR controls。临时让headroom reader返回0后，真实bytes
case红；mutation已恢复，`src/`无diff。

### Detail companions follow their amount without inventing nonzero defaults

- Main case：`the_detail_companions_ride_on_their_amount_the_way_lightroom_writes_them`
- 当前执行者：
  `noise_reduction_amount_carries_its_zero_contrast_companion`、
  `sharpening_amount_carries_only_its_zero_default_mask_companion`、
  `detail_and_manual_ca_controls_use_lightroom_spellings_and_round_trip`、
  `neutral_detail_controls_stay_absent_except_engine_color_nr_zero`
- 状态：`rewritten`

Luminance amount 50携带Contrast=0；Sharpening amount 45携带Masking=0，但不发明
Detail=0或Radius=0。已有公开case覆盖非零companions的Lightroom拼写/round-trip与全中性
absence。移除NR carry时zero contrast缺失；把SharpenDetail也加入amount carry时错误的
Detail=0出现；两条case分别红。mutation均已恢复，`src/`无diff。

### Portrait radial uses the sensor declaration and display geometry

- Main case：`a_portrait_captures_mask_is_decoded_in_the_sensor_frame`
- 当前执行者：
  `portrait_radial_imports_in_display_frame_and_roundtrips_sensor_corners`
- 状态：`rewritten`

合成Lightroom portrait radial经公开reader进入6336×9504 display frame，中心y=4748、
半径4182 px，另一轴保持跨frame band；framed writer恢复四个sensor corners。临时把
reader坐标转向强制为Normal后中心断言红；mutation已恢复，`src/`无diff。

### Portrait brush turns in and returns to sensor coordinates

- Main case：`a_portrait_captures_brush_turns_on_the_way_in_and_comes_home_on_the_way_out`
- 当前执行者：
  `portrait_brush_imports_in_display_frame_and_roundtrips_sensor_dabs`
- 状态：`rewritten`

sensor dabs/radius公开导入为display-frame `r 0.300000`、`d 0.800000 0.900000`和
0.873236，framed writer恢复原dabs与0.582157。关闭reader转向时dabs原样滞留；writer
使用source aspect而非displayed aspect时回写不再恢复。两次mutation分别红且已恢复，
`src/`无diff。

### Fresh framed document is independently readable without payload

- Main case：`a_fresh_document_declares_its_frame_and_can_be_read_back`
- 当前执行者：
  `portrait_framed_document_declares_and_roundtrips_visible_geometry`
- 状态：`rewritten`

Normal与Rotate270 writer均声明source 9504×6336和正确orientation；移除私有recipe
payload后，公开reader仍保留radial的实际pixel ellipse、crop和straighten。与原case相比，
这明确排除了“JSON payload幸存”的假阳性。强制reader不转向时portrait ellipse红；把
声明宽度改成0时frame contract红。mutation均已恢复，`src/`无diff。

### Sidecar orientation is accepted through public photo-aware readers

- Main case：`a_sidecars_declared_orientation_becomes_the_photographers_quarter_turns`
- 当前执行者：
  `orientation_contract_missing_declaration_keeps_zero_user_turn`、
  `orientation_contract_declared_frame_composes_against_photo_exif`、
  `orientation_contract_handedness_change_is_refused_and_disclosed`、
  `orientation_contract_matching_mirrors_use_two_quarter_turns`、
  `orientation_contract_orientation_only_sidecar_places_and_roundtrips_mask`
- 状态：`rewritten`

main的私有`honour_declared_orientation`断言不复制。公开synthetic-DNG/XMP工作流分别证明：
缺省声明不新增user turn；声明与EXIF组合且一致时为0；handedness变化被拒并通过诊断
披露；同handedness的mirror由两次quarter-turn抵达；无照片矩形时声明仍直接转geometry。
临时忽略EXIF后组合/refusal/mirror三条红；缺省声明强制turn=1时对应case红。mutation均
已恢复，`src/`无diff。

### Orientation-only sidecar places and returns mask geometry

- Main case：`an_orientation_declared_without_a_rectangle_still_places_the_mask`
- 当前执行者：
  `orientation_contract_orientation_only_sidecar_places_and_roundtrips_mask`
- 状态：`rewritten`

只有Orientation=8、没有宽高的sidecar把sensor box 0.2..0.6×0.1..0.3转为display
0.1..0.3×0.4..0.8；framed merge保留唯一Orientation=8并恢复sensor坐标，再读回可见
mask不变。临时把坐标转向gate在完整FrameAspect之后时，mask停在错误轴并红；mutation
已恢复，`src/`无diff。

### Photo-aware reader restores orientation-only geometry and clears false losses

- Main case：`an_orientation_only_sidecar_is_read_in_the_photographs_frame`
- 当前执行者：
  `orientation_contract_photo_frame_restores_geometry_and_clears_false_losses`
- 状态：`rewritten`

16×8 Rotate270 synthetic DNG替代不可用的p36 RAW。Adobe-provenance sidecar只声明
Orientation、没有宽高；document-only reader保留可读radial但披露Rotation与unplaced
crop，photo-aware reader恢复与原recipe等价的实际pixel ellipse和crop，并从structured
loss及用户文案中清除两类假损失。main锁定`angle≈37`的carrier表示被有意改为可见ellipse
等价。分别移除recipe、import-loss、crop-note三处photo-frame fallback时，对应几何或
披露断言独立红；mutation均已恢复，`src/`无diff。

### Real orientation census gate

- Main case：`the_census_has_no_false_rotation_loss_beside_a_readable_raw`
- 当前执行者：
  `real_orientation_census_has_no_photo_aware_rotation_or_crop_losses`
- 状态：`external-gate`

显式ignored gate递归要求`AUTOSHADE_CENSUS_ROOT`、至少一个orientation-only XMP和至少
一个可读ARW/DNG配对，再逐文件拒绝photo-aware Rotation loss与unplaced-crop文案。
未配置变量时显式运行会失败，不再像main一样return通过：

```bash
AUTOSHADE_CENSUS_ROOT=/approved/corpus \
  cargo test --test xmp_external_contract_behavior \
  real_orientation_census_has_no_photo_aware_rotation_or_crop_losses -- --ignored --exact
```

当前机器没有授权corpus，因此不宣称该gate已绿；同一fallback行为已由synthetic-DNG
默认case及三个独立mutation保护。

### Orientation merge updates exactly when the turn moves

- Main case：`a_merge_corrects_the_declared_orientation_only_when_the_turn_moved`
- 当前执行者：`orientation_merge_updates_only_when_the_turn_changes`
- 状态：`rewritten`

公开merge在turn未动时保留唯一Orientation=8，移动后替换为唯一Orientation=1且保留
9504×6336 source rectangle；blind merge没有photo frame可组合，仍保留8。临时让
disagreement arm返回Keep后，changed输出仍为8并红；mutation已恢复，`src/`无diff。

### Orientation merge writes only reader-visible, namespace-valid state

- Main case：`a_corrected_orientation_lands_where_the_reader_looks_and_arrives_bound`
- 当前执行者：
  `orientation_merge_discloses_an_unobservable_frame_change`、
  `orientation_merge_updates_reader_visible_frames_without_changing_visible_geometry`
- 状态：`rewritten`

frame位于另一个Description时，merge不写reader看不到的orientation，保留property
dimensions并披露“cannot rewrite”；frame在crs reader scope时，ancestor-bound与
locally-bound两种文件都更新为唯一Orientation=6，保持namespace有效，payload-free
读回同一实际radial ellipse。强制忽略scope或写Orientation=1时对应case红。

main还要求ancestor已绑定`tiff:`时在crs tag重复一份local binding。临时删除这份冗余
binding后，公开文件/geometry case仍绿，因为ancestor binding已使XML有效；该断言锁定
当前tag布局而不改变产品行为，故不迁移。所有mutation均已恢复，`src/`无diff。

### Local Hue uses the measured 180 wire scale

- Main case：`local_hue_rides_the_measured_180_scale`
- 当前执行者：`local_hue_uses_lightrooms_measured_180_wire_scale`
- 状态：`rewritten`

Lightroom 0.277778→UI 50，±0.555556→±100，±1→±180；1.01被拒并具名。
writer 50→0.2777778且payload-free读回50。临时reader q100、旧±100 gate、writer÷100时
case分别红；mutation均已恢复，`src/`无diff。

### Radial frame affine remains identity

- Main case：`the_frame_affine_is_the_identity_since_the_lens_warp_ruling`
- 当前执行者：`radial_frame_affine_keeps_the_stored_center_and_exposes_warp_residual`
- 状态：`rewritten`

声明frame的无旋转radial保留stored pixel centre到0.01px内，并与已知lens-warp rendered
centre保持超过80px residual。临时把`LR_MASK_FRAME_SCALE`恢复为1.032后centre偏移，
case红；mutation已恢复，`src/`无diff。

### One mask gets one missing-raster verdict

- Main case：`a_mask_naming_one_missing_raster_twice_loses_it_once`
- 当前执行者：`one_mask_naming_the_same_missing_raster_twice_reports_one_loss`
- 状态：`rewritten`

同一mask的base与component重复引用同一缺失raster时，只产生一条具名
`RasterNotEmbedded`。临时关闭per-mask dedup guard后count从1变2，case红；mutation已
恢复，`src/`无diff。

### XMP environment race repaired

`tests/xmp_behavior.rs::a_photo_less_merge_preserves_an_untouched_bare_raster_import`曾在完整
XMP gate中两次失败、单独运行通过。证据定位到并行case设置全局`AUTOSHADE_DATA_DIR`时，
该case未持有`tests/support::ScopedEnv`锁；同一XMP的两次photo-less读取可能跨越环境
设置/恢复，raster path不同，merge因而误判mask已编辑。case现在持有同一环境锁；
16-thread完整`xmp_behavior`通过。只修测试隔离，生产Rust无变更。

## GUI 已裁决

### 拖放照片进入编辑画布

- Main 保护形态：`src/bin/gui/tests.rs::app_frame/click_at` 与大量直接构造
  `AutoShadeApp` 的 open/landing case。
- 当前 case：`src/bin/gui/tests.rs::dropping_a_photo_opens_the_editing_canvas`
- 状态：`rewritten`

当前 case 不构造或读取任何 App 私有状态：

1. 合成真实 PNG。
2. 通过 `egui_kittest::Harness` 的 `RawInput.dropped_files` 注入用户拖放。
3. 有界 realtime frame 等待真实 decode worker。
4. 从 AccessKit 可见树验收 `No photo open.` 消失且 `Before (source)` 出现。

测试构造修正记录：

- kittest 的 value 查询可能同时命中 Label 与 TextRun，因此使用集合查询，不把节点
  数量当产品契约。
- 初版猜测旧注释文案 `Before · source`，基线红；改为资源表真实公开文案
  `Before (source)`，没有修改产品。

Mutation 证据：临时让 `upd_dropped_and_title` 丢弃全部 dropped files，case 在空状态
仍存在的断言处失败；恢复后通过，`app.rs` 无最终 diff。

该 case 只勾销“公开拖放能打开并显示画布”。它不勾销 main 对失败打开、过期 worker
结果、saved develop 恢复、mask resolve、编辑/保存/导出等后续行为的断言。

### 可见编辑后保存

- Main 相关 cases：
  - `src/bin/gui/tests/normal.rs::the_workspace_save_keys_save_the_develop_and_export`
  - `src/bin/gui/tests/turns_and_layout.rs::the_toolbar_turn_moves_the_recipe_and_the_plate_together`
- 当前 case：`src/bin/gui/tests.rs::rotating_and_saving_persists_the_develop_without_changing_the_photo`
- 状态：`rewritten`（旋转 + Ctrl+S 保存 arm）

公开旅程：

1. 拖放真实 PNG 并等待打开。
2. 通过 AccessKit Button `⭮ Turn right` 点击一次。
3. 注入 Command+S。
4. 通过公开 Store API 定位保存 recipe，断言 `quarter_turns == 1`。
5. 断言源 PNG 字节完全不变。

Mutation 证据：临时让 `rotate_photo` 立即返回，按钮点击不产生编辑，Ctrl+S 不发布
recipe，case 在“develop recipe 必须存在”处失败；恢复后通过。

测试构造边界：曾尝试通过 AccessKit 编辑 `Exposure`，但当前自定义 slider 只暴露
文本 Label，没有关联 numeric control；按 label 查询得到 `numeric_value=None`。该路径
已撤回，没有改读 App 私有字段或按 rect 猜滑块坐标。Exposure 等 slider 的公开
accessibility/交互保护仍是明确 GUI 缺口。

## Config、Library、Session、Denoise 与退化 Fit 已裁决

### DeepSeek key 只在安全边界内共享

- Main cases：
  - `src/config.rs::one_key_fills_the_other_deepseek_role`
  - `src/config.rs::a_role_with_its_own_key_is_never_overwritten`
  - `src/config.rs::one_non_deepseek_endpoint_blocks_the_copy`
  - `src/config.rs::nothing_typed_copies_nothing`
- 当前入口：公开 `config::fill_deepseek_key`
- 状态：四条均为 `rewritten`
- Gate：默认 `tests/domain_behavior.rs`

逐断言映射：

| main 断言 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| 两个 DeepSeek role、目标无 key 时复制刚输入的 key 与 base | `a_deepseek_key_is_shared_with_the_other_deepseek_role_when_it_has_no_key` | 用户必须重复配置同一 provider，或一个角色无凭据 |
| 目标已有 key 时返回 `None` | `a_deepseek_key_is_not_shared_when_the_other_role_already_has_one` | 已保存凭据被另一角色的新输入静默覆盖 |
| 任一 role 不是 DeepSeek 时返回 `None` | `a_deepseek_key_is_not_shared_with_a_non_deepseek_role` | 凭据跨 provider 误传 |
| 输入 key 为空时返回 `None` | `an_empty_deepseek_key_is_not_shared` | 空凭据被保存为另一角色的配置 |

Mutation 证据：临时反转四个公开返回分支，让合法共享返回 `None`，并让已有 key、
跨 provider、空 key 返回 `Some`；四个当前 case 分别在自己的公开结果断言处失败。
恢复后 `src/config.rs` 无 diff。

### Look summary 只来自真实 reference phrases

- Main case：`src/library/tests.rs::the_look_summary_is_the_first_reference_that_has_phrases`
- 当前 cases：
  - `a_look_summary_uses_the_first_reference_with_phrases`
  - `references_without_phrases_have_no_look_summary`
- 状态：`rewritten`
- Gate：默认 `tests/domain_behavior.rs`

逐断言映射：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| 跳过无 phrases 的首个 hit，使用首个有效 phrases，并折叠行内空白 | `a_look_summary_uses_the_first_reference_with_phrases` | 保留公开 reviewer intent |
| 所有 reference 都无 phrases 时返回 `None` | `references_without_phrases_have_no_look_summary` | 独立边界 case；禁止伪造用户未提供的 look |

Mutation 证据：让公开 `look_summary` 一律返回 `None` 时，正常路径 case 在
`None != Some("cool quiet")` 处失败；让无 phrases 输入返回合成字符串时，边界 case
在 `Some("synthetic look") != None` 处失败。两次均已恢复。

### Session usage 只累计 assistant，空 transcript 为零

- Main case：`src/session.rs::usage_sums_only_assistant_turns`
- 当前 cases：
  - `session_usage_sums_only_assistant_messages`
  - `a_transcript_without_messages_has_zero_usage`
- 状态：`rewritten`
- Gate：默认 `tests/domain_behavior.rs`

逐断言映射：

| main 断言 | 当前执行者 | 裁决 |
| --- | --- | --- |
| `input`、`output`、`cache_read`、`total_tokens`、`cost_usd` 只累计 assistant rows | `session_usage_sums_only_assistant_messages` | 保留公开账单/会话汇总行为 |
| 缺少 `messages` 的 transcript 返回全零 `Usage` | `a_transcript_without_messages_has_zero_usage` | 拆成独立错误边界 |

Mutation 证据：让非空 transcript 直接返回零值时，正常路径在 `input: 0 != 12` 处
失败；让空 transcript 返回 `input=1` 时，边界 case 在完整 `Usage` 等值断言处失败。
两次均已恢复。

### Session 公开 reader 的其余结果

- Main cases：
  - `src/session.rs::tool_loop_counts_calls_and_results`
  - `src/session.rs::verdicts_keep_critic_order_and_score`
  - `src/session.rs::commit_accepts_object_and_legacy_string_forms`
  - `src/session.rs::resolve_session_accepts_an_id_a_filename_or_a_path`
  - `src/session.rs::failure_kind_reads_the_record_and_derives_from_legacy_errors`
  - `src/session.rs::budget_exhaustion_is_a_failure_class_not_an_empty_run`
- 状态：六条均为 `rewritten`
- Gate：默认 `tests/domain_behavior.rs`

逐断言映射：

| main 断言 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| assistant turns、tool calls、tool results 分别为 `2/2/1` | `session_turn_and_tool_counts_ignore_non_assistant_rows` | CLI 会话摘要把非 assistant 内容算入或漏算真实 tool loop |
| 缺少 messages 时三个计数均为 0 | `a_transcript_without_messages_has_no_turns_or_tools` | 空 transcript 伪造活动 |
| verdicts 保持 critic 顺序、decision 与 score | `session_verdict_lines_keep_decision_and_score_together` | 用户看到的评审历史乱序或分值错配 |
| 无 verdicts 与失败但无 verdicts 都返回空 | `a_transcript_without_verdicts_has_no_verdict_lines`；`a_failed_transcript_without_verdicts_does_not_invent_one` | 失败会话伪造评审结论 |
| object commit 读出 develop/xmp/note | `a_commit_object_exposes_its_develop_xmp_and_note_paths` | 当前格式的持久化结果在 show/replay 中丢失 |
| legacy JSON-string commit 读出同三项 | `a_legacy_commit_string_exposes_the_same_three_paths` | 旧 transcript 无法 replay |
| 无 commit 返回三个空字符串 | `a_transcript_without_a_commit_has_no_commit_paths` | 未提交会话伪造文件结果 |
| session id 与显式现存路径解析到真实文件 | `a_session_id_resolves_to_its_json_file`；`session_resolution_prefers_an_existing_direct_path` | `session show/replay` 找不到用户指定记录 |
| 缺失 session 返回含查找目录的错误 | `a_missing_session_reports_where_resolution_was_attempted` | 用户无法判断在哪里查找失败 |
| bare filename 在 sessions 目录解析 | `a_session_filename_resolves_inside_the_sessions_directory` | 补充公开文档已承诺但 main 未单独断言的第三种输入 |
| structured failure 原样保留 | `a_structured_session_failure_keeps_its_failure_class` | 当前 transcript 的失败类型丢失 |
| legacy budget/generic error 分别映射为 `budget_exhausted`/`error` | `a_legacy_budget_error_is_reported_as_budget_exhaustion`；`an_unclassified_legacy_session_error_uses_the_generic_failure_class` | 旧记录被错误归因 |
| 无 error 时 failure 为 `None` | `a_session_without_an_error_has_no_failure_class` | 成功会话被标成失败 |
| 显式 true 与 legacy budget error 都是 budget exhausted | `an_explicit_budget_exhaustion_flag_is_reported`；`a_legacy_budget_error_is_reported_as_budget_exhaustion` | 新旧格式漏报预算耗尽 |
| 显式 false 与 model error 都不是 budget exhausted | `a_false_budget_exhaustion_flag_is_not_reported`；`a_model_error_is_not_reported_as_budget_exhaustion` | 普通失败被错误归为预算耗尽 |

Mutation 证据：

- 让五个公开 reader 对有效输入统一返回空/零/错误时，正常计数、verdict、两种
  commit、三种解析与三类 failure 共 10 个 case 变红；缺失输入 case 仍绿。
- 恢复正常输入后，让缺失输入统一伪造活动/verdict/commit/session/failure，6 个负向
  case 变红；正常输入 case 仍绿。
- 单独忽略结构化 budget flag 时，显式 true case 变红；让 budget reader 一律返回
  true 时，false flag 与 model error 两个 case 分别变红。

所有 mutation 均已恢复，`src/session.rs` 无 diff。

### Model picker 分类、资源边界与 capabilities

- Main cases：
  - `src/openai_models.rs::classifies_real_account_ids`
  - `src/openai_models.rs::model_catalogues_bound_items_and_identifiers_before_sorting`
  - `src/openai_models.rs::the_listing_says_which_tiers_and_images_a_model_takes_when_it_says_anything`
- 当前入口：公开 `is_image_model`、`is_chat_model`、`list_models`
- 状态：三条均为 `rewritten`
- Gate：默认 `tests/openai_models_behavior.rs`，并复用
  `tests/domain_behavior.rs` 的 Qwen/DeepSeek 样本

逐断言映射：

| main 断言组 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| `gpt-image-*`/`chatgpt-image-*`/case-folded Qwen 是 image 且不进 chat | `known_image_generation_ids_are_recognized_and_not_offered_as_chat`；`image_generation_models_are_not_offered_as_chat_models` | 设置页把图像模型送进 chat endpoint，或不再提供真实图像模型 |
| `gpt-*`、`o3/o4` 与五个第三方 vendor ID 进入 chat | `known_openai_chat_ids_are_offered_as_chat`；`third_party_chat_ids_are_offered_as_chat`；`vendor_prefixed_chat_models_are_offered_by_the_chat_filter` | 可配置 endpoint 的真实模型从 picker 消失 |
| audio/embed/rerank/guard/DALL-E/Sora 等非 chat modality 均被排除，且大小写折叠 | `non_chat_modalities_are_not_offered_as_chat` | 选择后必然被 chat endpoint 拒绝的模型进入 picker |
| `babbage-002`/`davinci-002` 与空 ID 被排除 | `completion_only_models_are_not_offered_as_chat`；`an_empty_model_id_is_not_offered_as_chat` | completion-only 或空模型被作为 chat 提交 |
| 普通 chat ID 不被误判为 image | `a_non_image_chat_id_is_not_classified_as_an_image_model` | chat 模型跑到生成图角色 |
| 超过 4096 items 的 listing 被拒绝 | `a_model_listing_over_the_item_limit_is_refused` | 不受信响应制造无界 picker/内存开销 |
| 超长 ID 与含控制字符 ID 被拒绝 | `an_oversized_model_id_is_refused`；`a_model_id_with_control_characters_is_refused` | 不受信 ID 污染 UI 或诊断 |
| plain listing 保持 capabilities `None` | `a_plain_model_listing_keeps_capabilities_unknown` | “未知”被误当成“不支持”，固定建议消失 |
| Venice reasoning/vision 声明过滤坏 tier 并保留真假 | `a_venice_reasoner_listing_exposes_sanitized_tiers_and_vision`；`a_venice_non_reasoner_listing_exposes_no_tiers_and_no_vision` | 设置页发送非法 effort 或错误展示 vision |
| OpenRouter modalities/parameters 映射到三档 reasoning 与 vision | `an_openrouter_vision_listing_exposes_reasoning_tiers_and_vision`；`an_openrouter_text_listing_exposes_no_tiers_and_no_vision` | provider capability 在 UI 中被误读 |

资源与 capability cases 各自启动随机 localhost 端口的一次性 HTTP server，stub 只替代
外部服务；API key 校验、HTTP 请求、有界响应读取和 `list_models` 公开返回均走真实
产品路径。

Mutation 证据：

- 让 image/chat 分类器统一返回 false，3 个正向 classifier case 变红；统一返回 true，
  5 个负向 classifier case 变红。
- 让合法 `/models` 响应统一解析为空列表，三个资源拒绝与五个 capability case 共
  8 个红灯；分类器 cases 不受影响。

所有 mutation 均已恢复，`src/openai_models.rs` 无 diff。

### SHA-256 持久键匹配 FIPS 向量

- Main case：`src/sha256.rs::sha256_matches_the_fips_180_4_vectors`
- 当前 cases：
  - `the_sha256_known_answer_matches_the_standard_vector`
  - `the_sha256_empty_input_matches_the_standard_vector`
  - `the_sha256_multi_block_input_matches_the_standard_vector`
  - `the_sha256_million_byte_input_matches_the_standard_vector`
- 状态：`rewritten`
- Gate：默认 `tests/product_behavior.rs`

四个 case 通过公开 `sha256_hex` 分别保护 `abc`、空输入、跨 block padding 与百万字节
长度字段；故障会重新命名持久缓存/sidecar drift key，而不是只改变内部实现。

Mutation 证据：让所有输入固定返回 `abc` 摘要时，空、多块、百万字节三个 case
同时变红而 `abc` 保持绿色；改为固定返回空输入摘要时，`abc` case 变红。实现已恢复，
`src/sha256.rs` 无 diff。

### Recipe library 公开文件生命周期与 portability

- Main cases：`src/recipe_library.rs` 中全部 8 条 case
- 当前入口：公开 `create_in`、`list_in`、`read_in`、`replace_in`、`rename_in`、
  `delete_in`、`check_name`、`portable`、`read_file`
- 状态：8 条均为 `rewritten`
- Gate：默认 `tests/recipe_library_behavior.rs`，并复用
  `tests/product_behavior.rs` / `tests/domain_behavior.rs` 的现有公开行为

逐断言映射：

| main 断言组 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| create 写出普通 recipe JSON，list/read 返回同名同 look | `creating_a_recipe_library_entry_writes_a_plain_recipe_file`；`listing_and_reading_a_recipe_library_entry_returns_its_name_and_look` | 保存后 CLI 不能读取，或 GUI 列表/打开丢失内容 |
| replace 只改变同名 look | `replacing_a_recipe_library_entry_changes_its_saved_look` | 替换未落盘或名字漂移 |
| rename 移走旧名、保留 recipe；delete 只删指定项 | `renaming_a_recipe_library_entry_moves_its_file_and_preserves_the_recipe`；`deleting_a_recipe_library_entry_removes_only_the_named_entry` | 改名/删除误伤或内容丢失 |
| create/rename 遇到 taken name 均拒绝且双方内容保留 | `creating_a_recipe_library_entry_refuses_to_replace_an_existing_name`；`renaming_to_a_taken_recipe_name_preserves_both_entries` | 用户不可恢复的 recipe 被静默覆盖 |
| malformed entry 仍作为 error row，且 valid row 不消失 | `listing_a_malformed_recipe_library_entry_reports_its_error`；`a_malformed_recipe_entry_does_not_hide_a_valid_entry` | 损坏文件被静默隐藏，用户误以为从未保存 |
| missing library 列表为空；missing name 不存在 | `a_missing_recipe_library_lists_as_empty`；`a_missing_recipe_name_is_reported_as_absent` | 首次使用被当成错误或伪报已占名 |
| 名称 trim；path/reserved ending/empty/oversized 分别拒绝 | `surrounding_whitespace_is_removed_from_a_recipe_name`；`a_recipe_library_name_with_a_path_separator_is_refused`；`filesystem_reserved_recipe_name_endings_are_refused`；`an_empty_recipe_name_is_refused`；`an_oversized_recipe_name_is_refused` | 名称逃逸目录、跨平台撞名或无法持久化 |
| geometry 与 bitmap mask 被丢弃并计数，global look 与 parametric mask 保留 | `portable_recipe_drops_photo_bound_masks_and_geometry_but_keeps_the_look`；`portable_recipe_keeps_a_parametric_mask_and_the_global_look` | recipe 把源照片坐标带到另一张，或丢掉可迁移 look |
| colour field / pixel layers / lens blur 被丢弃并分别披露 | `portable_recipe_drops_advanced_photo_specific_state_and_counts_each_loss` | 每照片像素/深度状态静默污染另一张照片 |
| plain recipe 无损；intent-only zone 保留，带 raster zone 丢弃并计数 | `a_plain_portable_recipe_loses_nothing`；`an_intent_only_zone_mask_travels_to_another_photo`；`a_zone_mask_with_a_photo_raster_does_not_travel` | 可重建意图被误删，或源照片 raster 被错误复用 |
| `.xmp` 经公开 `read_file` 导入 Exposure | `importing_an_xmp_recipe_uses_the_public_xmp_reader` | 用户选择的 Lightroom sidecar 被当成中性/普通 JSON |

`a_missing_recipe_name_is_reported_as_absent` 在独立 integration binary 中用
`ScopedEnv` 隔离 `AUTOSHADE_DATA_DIR`；其余文件 case 均使用每 case 独立临时目录，可
并行运行。

Mutation 证据：

- 保持 create 正常、让 list/read/rename/delete 返回空或 no-op 时，domain 2 个、新
  suite 3 个、product 3 个相关 case 变红；missing/name/portable/XMP cases 仍绿。
- 让 durable writer no-op 时，“新建即普通 recipe 文件”与 taken-name create 两个
  case 分别变红。
- missing library 伪造一行、`exists` 永真、名称校验无条件接受时，missing/name 的
  7 个负向 case 变红，正常 CRUD 仍绿。
- portability 原样返回时，应丢弃的 geometry/advanced state/raster zone 三类 case
  变红；统一返回默认 recipe 时，应保留的 global look/parametric mask/plain
  recipe/intent zone cases 变红。
- XMP arm 返回中性 recipe 时，公开 import case 的 Exposure 断言变红。

所有 mutation 均已恢复，`src/recipe_library.rs` 无 diff。

### Adobe resource discovery

- Main cases：
  - `src/adobe/tests.rs::the_override_comes_first_and_only_real_directories_survive`
  - `src/adobe/tests.rs::the_walk_is_recursive_case_insensitive_and_bounded`
- 当前入口：公开 `adobe::camera_raw_roots`、`adobe::walk_extension`
- 状态：两条均为 `rewritten`
- Gate：默认 `tests/adobe_behavior.rs`

逐断言映射：

| main 断言 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| 现存 override 是第一 root，所有返回项都是真实目录 | `an_existing_adobe_override_is_the_first_resource_root` | 用户指定 profile 不优先，或 phantom root 延迟到更难懂的读取错误 |
| missing override 不进入 roots | `a_missing_adobe_override_is_not_a_resource_root` | 不存在路径伪装成 Camera Raw install |
| empty override 不变成 cwd | `an_empty_adobe_override_does_not_make_the_working_directory_a_resource_root` | 仓库/工作目录被误扫为 Adobe profiles |
| walk 递归且 extension 大小写不敏感 | `an_adobe_resource_walk_is_recursive_and_extension_case_insensitive` | vendor 子目录或 Adobe 的大写扩展资源消失 |
| extension 是调用参数而非硬编码 | `an_adobe_resource_walk_uses_the_requested_extension` | LCP/DCP 两个 caller 只能有一个工作 |
| budget 0 不读取 entry | `a_zero_adobe_walk_budget_reads_no_entries` | symlink/大目录预算失效 |
| missing root 安静返回空 | `a_missing_adobe_resource_root_is_a_quiet_empty_result` | 未安装 Camera Raw 导致 panic/伪结果 |

全部 filesystem fixture 使用独立 `TempTree`；三个 override cases 通过 `ScopedEnv` 串行
修改并恢复唯一测试变量。

Mutation 证据：

- roots 统一返回空时，现存 override case 变红；去掉 empty guard 和 `is_dir` filter
  时，现存/missing/empty 三个 guard case 变红。
- walk 同时停止递归、写死大小写敏感 `lcp`、忽略 budget 时，recursive/case、
  extension 参数、zero-budget 三个 case 各自变红。
- missing `read_dir` 伪造一个 path 时，missing-root case 变红。

所有 mutation 均已恢复，`src/adobe.rs` 无 diff。

### Recoverable panic scope

- Main case：`src/panic_guard.rs::the_scope_nests_and_a_caught_panic_still_restores_it`
- 当前 cases：
  - `a_recoverable_scope_marks_only_its_own_lifetime`
  - `a_nested_recoverable_scope_does_not_clear_its_outer_scope`
  - `a_caught_panic_restores_the_thread_to_fatal_ground`
- 状态：`rewritten`
- Gate：默认 `tests/panic_guard_behavior.rs`

逐断言映射：

| main 断言组 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| bare false、entered true、scope exit false | `a_recoverable_scope_marks_only_its_own_lifetime` | 可恢复 parser/worker panic 被误报 fatal，或普通 panic 被吞成可恢复 |
| inner enter/exit 不清除 outer | `a_nested_recoverable_scope_does_not_clear_its_outer_scope` | worker 内 parser guard 结束后，外层剩余工作被误报 fatal |
| intentional panic 被 catch，且 unwind 后恢复 false | `a_caught_panic_restores_the_thread_to_fatal_ground` | 一次可恢复 panic 污染线程后续 panic 分类 |

测试构造修正：最初把 `panic_is_recoverable()` 的 premise 写在 `catch_unwind` 内；
premise 自己失败也会被 catch，可能造成假绿。最终 case 先把观察写入外部 `Cell`，再在
catch 之后独立断言 premise、panic 被捕获和 Drop 恢复三个结果。

Mutation 证据：状态查询永假时三个 case 均红；Drop 把 depth 清零时 nested case 红；
Drop no-op 时普通 scope exit 与 panic unwind 两个 case 红。实现已恢复，
`src/panic_guard.rs` 无 diff。

### XMP composed mask 的公开 coverage

- Main case：`src/render.rs::xmp_component_round_trip_preserves_unquantized_composed_weights`
- 当前 case：`tests/xmp_behavior.rs::composed_mask_coverage_is_unchanged_by_an_xmp_round_trip`
- 状态：`rewritten`
- Gate：默认 `tests/xmp_behavior.rs`

main 直接调用私有 `combined_mask_weight` 比较未量化浮点值，锁定 render helper。当前
case 改走公开 `recipe_to_xmp` / `xmp_to_recipe` 与 `mask_coverage`，在 127×73 合成
frame 上逐像素比较 Add/Subtract/Intersect × component inversion 的完整 8-bit
coverage。它保留“用户存取 XMP 后蒙版画面不变”的产品契约，不要求未来 renderer
继续使用同一个私有 helper 或浮点中间表示。

Mutation 证据：临时把 XMP 读回的第一个 component mode 强制为 Add，Add 对照仍通过，
Subtract 在整张 coverage 比较处变红。reader 已恢复，`src/xmp/read.rs` 无 diff。

### Jobs 并发顺序与资源计划

- Main cases：`src/jobs.rs` 中除 Windows peak probe 外的 8 条默认 case
- 当前入口：公开 `Sequencer::release`、`for_each_indexed`、`plan_with_peak`、
  `survey_peak_mb`
- 状态：8 条 `rewritten`；`probe_per_photo_peak_commit` 仍 `open`
- Gate：默认 `tests/jobs_behavior.rs`；两个 subprocess worker 自身明确 ignore

逐断言映射：

| main 断言组 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| completion 按 3/1/2/0 到达，stdout 仍按 0/1/2/3 | `sequencer_releases_completed_blocks_in_index_order` | 并行 batch 报告按完成顺序乱序，照片与诊断错位 |
| index 7 在 0..6 前到达时不输出 | `sequencer_holds_a_block_until_every_earlier_index_arrives` | 后续照片越过未完成照片提前发布 |
| 50% headroom / per-photo peak 得到 4/2/1 workers，未测机器不造 cap，较大 file peak 收紧 | `memory_budget_uses_half_the_headroom_and_the_declared_peak`；`an_unmeasurable_machine_does_not_invent_a_memory_cap`；`worker_plan_stays_within_the_requested_and_work_limits` | 并发 commit 超过机器预算，或测不到内存时被静默串行化 |
| request/work/memory 三者取最小；0 request/work 仍为 1 | `worker_plan_takes_the_smallest_of_request_work_and_memory`；`zero_request_and_zero_work_still_plan_one_worker` | 请求无 worker、空列表生成无效 pool，或 workers 超过照片数 |
| 内存真正降低 worker 时 note 同时命名 ask/headroom/peak；未降低时无 note | `a_memory_downgrade_names_the_request_headroom_and_peak`；`worker_plan_discloses_a_memory_limit_when_it_reduces_the_worker_count` | `--jobs` 看似失效却无解释，或无降级时产生虚假警告 |
| `u64::MAX` 邻域不 overflow 且至少一个 worker | `an_absurd_memory_reading_plans_without_overflowing` | 注入/异常内存读数导致 debug panic 或计划 0 |
| survey 从真实 baked headers 选择最大 peak 并命名文件；small/RAW/empty 保持 corpus default | `survey_uses_the_largest_baked_header_and_names_it`；`survey_keeps_the_corpus_default_when_no_header_exceeds_it` | 大 TIFF/PNG 被按平均/默认值低估，普通 run 又被噪声 note 污染 |
| parallel pool 结果按输入位置返回，每个 index 恰执行一次 | `parallel_pool_returns_results_at_their_input_indices`；`parallel_pool_visits_every_index_exactly_once` | 汇总值对应错照片、漏处理或重复付费调用 |
| one-worker 路径严格升序 | `one_worker_visits_indices_in_strict_order` | serial mode 不再等价于普通 for-loop |

Sequencer 的公开 stdout 通过当前 test binary 的 subprocess fixture 捕获：parent cases
默认执行，两个 worker cases 本身明确 ignore，避免默认套件把 fixture 当产品 case。
Pool tests 使用 atomics/Mutex，不用 sleep。Survey fixture 是带合法 IHDR/IDAT/IEND 的
header-only PNG，真实进入 `cheap_develop_peak_mb`，不分配声明尺寸对应的像素。

Mutation 证据：

- Sequencer 改成 arrival 即打印时，out-of-order 与 held-block 两个 parent case 均红。
- 内存预算比例改成 100%、0 request/work 不再 floor 1、cap note 被删除、饱和乘法改为
  普通乘法时，四个 planner case 分别在 worker 数、披露和 overflow 处变红。
- Survey 固定返回 corpus default 时 largest-header case 红；对所有输入伪报 oversized
  时 default/RAW/empty case 红。
- Pool 把结果写到下一个 slot、每个 body 调两次、单 worker 反转 index 时，
  positional、exactly-once、strict-order 三个 case 分别变红。

所有 mutation 均已恢复，`src/jobs.rs` 无 diff。

`src/jobs.rs::probe_per_photo_peak_commit` 保持 `open`。main probe 只验证探针 API 成功并
打印峰值，没有“峰值不得超过预算”的断言；按新原则它不是性能保护。后续必须把它
改成 Windows + 指定真实 RAW 的 external gate，并声明可执行的峰值阈值，才能标为
`external-gate`；不能因它是 slow/平台 case 就直接删除或宣称已保护。

### Stack alignment 的公开 affine / warp / merge 结果

- Main cases：`src/stack/align.rs` 中全部 8 条 case
- 当前入口：公开 `solve`、`Warp::apply`、`warp_rgb`、`coverage`
- 状态：8 条均为 `rewritten`
- Gate：默认 `tests/stack_align_behavior.rs`

逐断言映射：

| main 断言组 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| 两档曝光差下恢复 6/−4 px inverse translation，scale 仍约 1 | `a_two_stop_bracket_recovers_its_translation_without_inventing_scale` | bracket 因亮度差无法对齐，或为亮度差发明缩放 |
| 恢复 roll、1.2% breathing scale 与 translation | `affine_alignment_recovers_roll_scale_and_translation` | solver 退化成只能平移，focus/bracket 边缘重影 |
| covered pixels warp 回原 frame | `warping_back_reproduces_every_covered_pixel` | 解出的 warp 方向/采样错误 |
| coverage 标出真实 wedge，且大半 frame 仍 covered | `coverage_names_the_wedge_a_shift_pushes_outside_the_source` | merge 信任无来源像素或丢掉有效主体 |
| uncovered pixels 保持 moving frame 原值 | `an_uncovered_warp_pixel_keeps_the_value_it_had` | 边缘被填黑并污染 merge |
| split dx/dy residual planes 与独立 bilinear 采样 bit-for-bit 一致 | `a_split_residual_field_is_sampled_from_its_matching_planes` | residual 分量互换或 block-centre 坐标漂移 |
| 48/−32 px shift 在约五分之一 frame 越界时仍恢复 | `a_large_shift_is_recovered_even_with_a_fifth_of_the_frame_uncovered` | 大 wedge 的 clamp 内容把解拉回零 |
| registered burst 的 aligned merge 不劣于 unaligned noise reduction | `aligning_registered_frames_preserves_the_noise_stacks_improvement` | local aligner 从 grain 发明 motion，抵消 stack 降噪 |
| registered frames 的 uncovered <2%，每个 global warp corner travel <1 px | `registered_frames_stay_inside_their_view_and_near_identity` | 已对齐照片被推出自身视野或产生幽灵 global transform |
| aligned noise stack 仍移除 transient ghost | `registered_alignment_still_removes_the_transient_ghost` | 为求稳定而退化成直接保留异常 frame |
| local subject 相对 ground 移动 >8 px，flat blocks 全零 | `local_alignment_finds_a_moving_subject_and_refuses_flat_ground` | local pass 丢失 parallax 或从无纹理 sky 发明位移 |
| 192×144 frame 保留 9×6 grid，所有 subject blocks 可测，flat blocks 全零 | `a_small_frame_keeps_every_moving_subject_block_measurable` | coarse-level sample floor 永久杀死 finer-level 可测 block |

合成 scene 复用 main 的多尺度可辨识纹理公式，但所有采样、sRGB exposure 与 bilinear
oracle 均在 integration test 中独立实现；被测侧只调用公开 API。最初自造的单尺度
scene 无法恢复大位移，case 在 premise 上红；没有放宽阈值，而是回到 main 已证明可
辨识的 fixture 公式。

Mutation 证据：

- `solve` 固定返回 identity 时，两档 bracket、roll+scale、大位移三个 case 均红。
- `warp_rgb` 原样返回输入时 covered reconstruction 红；coverage 永真时 wedge case
  红；越界采样填黑时 keep-original case 红。
- `Warp::apply` 交换 dx/dy planes 时 split-field case 在首个坐标 bit 比较处红。
- `BLOCK_MARGIN` 设为 0 时 registered merge parity case 红；Noise merge 直接发布 ghost
  frame 时 ghost-removal case 红。
- 禁用 local pass 时 local-subject 与 small-grid cases 均红；把 coarse sample floor 从
  “跳过 level”改成“永久杀死 block”时 small-grid case 在 subject-block 断言处红。

所有 mutation 均已恢复，`src/stack/align.rs` 无 diff。

Surviving mutation 记录：只删除 Shi–Tomasi texture gate 时，flat-region 公开结果仍为
零；即使同时放宽 field-agreement，singular/后续拒绝仍维持产品行为。因此当前 case
保护“flat ground 不产生 residual”，不声称某一个内部 gate 必须存在。若未来删除这些
等价后备也让 flat residual 泄漏，本 case 会红。

### Stack merge 的公开成片结果

- Main cases：Composite 5 条与 Radiance 全部 5 条
- 当前入口：公开 `stack::merge::merge`
- 状态：10 条 `rewritten`；uncovered injection 仍 `open`
- Gate：默认 `tests/stack_merge_behavior.rs`

逐断言映射：

| main 断言组 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| 两个 frame 各自一半 sharp；Focus 输出两半 detail >99% sharp truth，seam 外像素误差 <0.02 | `a_focus_stack_reproduces_the_sharp_frame_on_both_sides` | Focus stack 退化成某一帧，或锐/虚混合导致两边都软 |
| 普通 exposure 的 shadow premise、+4 EV 的 highlight premise均成立；Fuse 输出两半 contrast >0.12 | `exposure_fusion_recovers_contrast_in_both_halves_of_a_bracket` | Fusion 只保住 bracket 的一半动态范围 |
| equal-detail 彩色/灰色对照保留至少 70% saturation | `exposure_fusion_prefers_colour_when_detail_is_equal` | Fusion 只看 detail/well-exposedness，洗掉颜色 |
| equal-detail midtone/pale 对照输出平均 level <0.6 | `exposure_fusion_prefers_midtones_when_detail_is_equal` | Fusion 不看 well-exposedness，漂向近白 frame |
| 单帧 grain premise成立，六帧 Noise merge 的 RMS 至少减半 | `a_noise_stack_halves_the_grain` | Noise stack 退化成 median/单帧，没有真实降噪 |
| transient ghost 区域最大误差 <0.03 | `a_noise_stack_removes_a_transient_ghost` | 普通平均把行人/物体残影留进成片 |
| Hdr/Fuse/Focus/Noise 均返回完整 frame 与每输入一项 exposure | `every_stack_kind_returns_a_full_frame_and_one_exposure_per_input` | enum kind 接到错误/缺失 arm 或丢失输入元数据 |
| 单帧与 ragged frame 被拒绝；store spelling round-trip | `a_stack_refuses_one_frame_and_mismatched_frame_sizes`；`stack_kind_store_spellings_round_trip` | 非 stack 输入被接受，或持久化 kind 无法恢复 |
| Reference window 已平白 clip；HDR 恢复 >0.05 structure、>1.5 EV headroom，同时 room 误差 <0.02 | `hdr_merge_restores_structure_above_white_and_preserves_the_room` | HDR 仅整体压暗，未恢复真实高光信息，或 shoulder 污染 midtones |
| Bright frame 只 clip red 的 premise；merged warm highlight 保持 0.30/0.15 线性色比 | `hdr_merge_preserves_the_colour_of_a_partly_clipped_highlight` | 各 channel 独立选 frame，把高光 hue 推偏 |
| Dark reading 除 exposure 后误差 >3× bright；merged RMS <1.4× bright | `hdr_merge_gives_more_weight_to_the_frame_that_collected_more_light` | 等权 bracket 把低光子数 frame 的放大噪声带入 midtones |
| 0→4 linear HDR ramp：headroom≈2 EV、knee 下 identity、top→white、单调、reference white<0.97 | `hdr_shoulder_preserves_low_values_reaches_white_and_stays_monotonic` | shoulder 硬 clip、压暗 midtones、折叠高光或把恢复藏在顶部极窄区间 |
| 0/−2/−4 EV bracket 恢复 bulk 1.9 与单个 8.0 glint，headroom 仍≈log2(1.9) | `one_hot_pixel_does_not_set_the_hdr_headroom` | 单个 hot/specular pixel 压低整张 HDR 成片 |

Mutation 证据：

- Focus sharpness decisiveness 从 cube 改成 linear 时，双侧 detail-energy case 红。
- Fuse arm 直接返回第一帧时 shadow-half contrast 断言红。
- 删除 saturation 权重时 colour case 从期望 0.122 降至 0.044 并红；删除
  well-exposedness 时 midtone case 升至 0.690 并红。
- Noise arm 返回第一帧时 RMS reduction 红；`GHOST_SPREADS=∞` 时独立 ghost case 在
  0.0848 最大误差处红。
- Focus arm 被临时拒绝时 every-kind case 红；移除 one-frame guard 时 invalid-input
  case 红。
- HDR arm 直接返回 reference 时 clipped-window structure case 红；trustworthiness 只读
  green channel 时 warm highlight 色比变成 0.402/0.201 并红；confidence 不随 exposure
  时 bright-frame noise case 红。
- Shoulder `stops` 退化为 identity 时 reference-white room 断言红；headroom percentile
  改为 maximum 时单 glint 把公开 headroom 从约 0.926 推到 3.000 EV并红。

所有 mutation 均已恢复，`src/stack/merge.rs` 与
`src/stack/merge/composite.rs` 无 diff。

`a_frame_the_warp_could_not_cover_is_not_averaged_in` 保持 `open`：公开 merge 不接收调用者
构造的 coverage，必须由真实 alignment 产生确定 wedge，不能复制 private cover 参数。

### Stack pyramid 的公开成片执行者

- Main cases：`src/stack/pyramid.rs` 全部 3 条
- 当前执行者：`tests/stack_merge_behavior.rs` 的 Focus/Fusion 成片 cases
- 状态：3 条均为 `rewritten`
- Gate：默认

main 直接断言 private `gaussian/laplacian/collapse/expand/blend_rgb`。当前审计不复制这些
helper；它用公开成片接管其产品后果：

| main 私有主张 | 当前公开执行者 | 产品故障 |
| --- | --- | --- |
| 分 band 后重建原 plane，coarsest brightness 不丢 | Focus 双侧 sharp-frame 像素 fidelity；Fusion colour delivery | merge 即使不改权重也变暗/失色 |
| expand 的 half-pixel grid 不让 ramp 滑动 | Focus seam 外最大像素误差 `<0.015` | pyramid level 错半个 coarse pixel，产生软 double edge |
| hard weight edge 按两边选择且无 step，任意权重先 normalize | Focus detail/fidelity；Fusion colour 与 bracket contrast | 单层 blend露 seam，或未归一权重造成亮度 stain |

Mutation 证据：

- 丢掉 Laplacian coarsest level 时 Focus seam 外误差升至 0.481，Fusion colour近乎归零。
- 去掉 expand 的 `−0.5` 时，公开 Focus seam 外 worst 从正确实现的 `0.01093` 升至
  `0.01952`；当前 `0.015` 成片阈值红。该阈值位于两者之间并保留约 0.004 平台余量。
- `depth` 固定为 1 时同一 Focus case 以 `0.01639` 红；跳过 weight normalization 时
  Focus detail、Fusion colour、bracket shadow contrast 三个公开结果均红。

所有 mutation 均已恢复，`src/stack/pyramid.rs` 无 diff。

### Store key 的 volume case 规则与 raster ownership

- Main cases：`src/store.rs` 的 5 条 case
- 当前入口：公开 `photo_key`、`volume_folds_case`、`OwnedRaster::claim` 与 zoned
  fallback workflow
- 状态：5 条均为 `rewritten`
- Gate：默认 `tests/store_behavior.rs`；Unicode key branch 仅在 Windows 编译执行；
  owned removal 由显式慢 Fit battery执行

逐断言映射：

| main 断言组 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| 两个 case spelling 若在该 volume 指向同一对象就有同一 `photo_key`，否则不同 | `photo_keys_follow_the_volume_when_two_case_spellings_name_one_object` | 同一照片产生两个 develop/lock，或两个不同照片共享一个 |
| Windows non-ASCII stem 只折 ASCII 字母且字符数不扩张 | `a_windows_photo_key_folds_only_ascii_letters_in_a_non_ascii_stem`（`cfg(windows)`） | key 前缀变成 NTFS不能解析回原对象的 Unicode spelling |
| existing leaf 与 missing leaf 都按 volume truth回答 | `volume_case_detection_matches_the_filesystem_and_a_missing_leaf` | 输出覆盖/路径比较按 OS猜测而非实际 volume |
| 无可探测 entry 时回到 Windows/macOS fold、普通 Linux sensitive | `an_unprobeable_empty_directory_uses_the_platform_case_default` | 空目录首次写入使用不稳定 case规则 |
| 能创建两个 case spelling时 volume sensitive；第二个 collision时 folds | `two_case_spellings_fold_only_when_they_cannot_be_separate_files` | “存在另一个名字”被误当成“同一对象”，造成数据覆盖 |
| corpus photo 的 raster claim 只拥有 store placeholder，不拥有 corpus path | `claiming_a_raster_for_a_corpus_photo_owns_only_a_store_path` | fallback/reject清理删除校准语料 |
| owned placeholder 确实被 fallback remove | `an_unavailable_segmentation_sidecar_delivers_a_global_fit_and_releases_its_claimed_mask` | claimed临时 raster泄漏，或 ownership清理失效 |

Mutation 证据：

- `photo_key` 退回 lexical spelling时，当前 case-insensitive volume上的同一对象得到两个
  key，public case红。
- `volume_folds_case` 固定返回平台默认的反值时，live-volume、missing-leaf、
  empty-fallback、same-object四个 public对照中的三个直接红。
- `OwnedRaster::claim` 临时直接包装 source path时，corpus ownership case在
  `starts_with(corpus)` 断言处红。
- owned removal 的既有 mutation删除释放调用后，slow zoned fallback在真实 placeholder
  仍存在处红；证据登记于 `docs/BEHAVIOR_PROTECTION.md`。

所有 mutation 均已恢复，`src/store/key.rs` 与 `src/store/paths.rs` 无 diff。
Windows Unicode case已迁入但本轮 macOS未执行；最终跨平台 gate前不得把它表述成本地
验证结果。

#### Store 子模块的已闭合文件结果

`src/store/tests.rs` 截至本批有 51 条 `rewritten`、2 条 `lint`、1 条 `drop`：

| main case | 当前执行者 | 保留的产品契约 |
| --- | --- | --- |
| `one_file_spelled_two_ways_is_one_develop_key` | live-volume key case + Windows alias case | trailing dot/case/dotdot aliases共用 develop，不同照片不共用 |
| `a_staged_member_above_the_recovery_cap_refuses_the_save_whole` | `a_commit_with_an_oversized_member_leaves_no_partial_generation` | 错误命名 store limit，live members与 `.commit` stage均不留下 |
| `a_recipe_revision_names_the_bytes_and_absence_is_a_real_tag` | `a_recipe_revision_changes_when_the_saved_bytes_change` | absence可比较、同 bytes同 tag、不同 bytes不同 tag |
| `a_develop_snapshot_recovers_the_bak_before_choosing_a_recipe` | `a_develop_snapshot_recovers_an_orphan_recipe_before_reading_it` | snapshot先恢复 bak，再返回 central recipe与一致 pixel absence |
| `a_live_file_survives_recovery_and_keeps_its_retired_bak` | `a_live_recipe_is_not_replaced_by_an_orphan_backup` | newest live bytes胜出，retired bak不被误消费 |
| `photo_key_disambiguates_same_stem_different_folder` | `same_named_photos_in_different_folders_get_distinct_store_keys` | 平台 prefix正确、folder hash不同、重复调用稳定 |
| `a_nonblocking_develop_lock_reports_contention_and_recovers_after_drop` | thread + subprocess lock cases | held时 WouldBlock，释放后可重新取得 |
| `unknown_store_kinds_are_refused_without_rewriting_the_newer_record` | unknown pixel/variant cases | 两类 future kind均 unresolved且原 bytes不重写 |
| `a_develop_commit_lands_all_four_or_nothing` | first-generation / member-actions / unresolved-variant cases | 四成员同代落盘、下一代 write/clear/keep、stage清理、拒绝时全不落 |
| `read_text_capped_enforces_its_limit` | `a_store_read_past_its_byte_cap_is_refused` | at-cap通过，over-cap InvalidData命名limit，NotFound透传，坏UTF-8拒绝 |
| `an_empty_master_claim_is_refused_not_restored` | `an_empty_recorded_master_is_refused_without_falling_back_to_the_source` | 空 master不可读但 record仍存在，render-source公开入口拒绝静默回退 |
| `detach_rasters_frees_a_loaded_version_from_its_snapshot` | `a_detached_snapshot_raster_survives_deleting_its_source` | recipe改指独立同字节 raster，删除原 snapshot后仍可读 |
| `a_gallery_import_leaves_a_cleared_develop_alone` | `a_gallery_import_leaves_an_explicitly_cleared_develop_absent` | clear后的批量导入为0，central recipe不复活，legacy输入不被消费 |
| `orphan_bak_is_restored_on_read` | orphan restore + live-wins + unusable-record cases | orphan恢复、live owner胜出、absent与recorded-but-unusable可区分 |
| `a_cleared_develop_outranks_the_stale_copied_projection` | `a_clear_outranks_an_older_lightroom_sidecar_but_not_a_later_edit` | 旧sidecar不复活，clear之后的新Lightroom编辑仍胜出 |
| `clear_develop_leaves_no_resurrection_route` | clear live/backups + recovery + legacy suppression + idempotence cases | 当前develop与恢复路线清除、版本保留、legacy按照片抑制、重复clear无删除 |
| `an_unresolved_strip_refuses_save_and_clear_but_not_reads` | unresolved read/write/commit/clear cases | 读时区分Unresolved/Absent；所有破坏性保存拒绝且bytes不变，显式删除后恢复正常 |
| `clear_pixel_source_detaches_the_retired_bak_too` | `clearing_a_pixel_source_cannot_resurrect_the_previous_master` | 两代linkage公开写入后clear，recovery也不复活旧master，用户raster不删除 |
| `migrate_gate_treats_a_nondirectory_as_empty_not_failure` | `a_nondirectory_legacy_gallery_input_migrates_nothing` | 非目录输入公开返回迁移0且原bytes不变 |
| `has_develop_or_sidecar_counts_a_lightroom_sidecar_beside_the_raw` | RAW/baked badge + failed-clear cases | sidecar-only RAW可见，baked相邻XMP不算，clear进行中隐藏badge |
| `a_develop_snapshot_carries_the_xmp_layers_the_open_path_reads` | store/newer-LR/unreadable snapshot cases | store projection、新LR意图和unreadable披露均进入同一次公开snapshot |
| `variants_record_round_trips_relocatable_and_recovers_its_bak` | relocate + clear/recovery + future-format cases | 整个store搬迁后raster重锚；clear后不复活；future strip保持Unresolved |
| `variant_ids_and_names_are_additive_in_both_directions` | metadata preserve + Unicode cap + legacy None cases | 新旧metadata兼容、名称安全限长、旧记录不伪造id/name |
| `backup_snapshot_is_a_copy_and_freezes_rasters` | identical + frozen-raster + deleted-fingerprint cases | 相同写不增版本；快照独立；删除按内容与raster bytes判定且版本号烧掉 |
| `clearing_one_same_stem_photo_suppresses_but_never_unlinks_legacy_bytes` | same-stem clear/migrate case | A的clear只抑制A；B仍可见并迁移原bytes；A不复活 |
| `resolve_and_relativize_round_trip` | mask path round-trip case | bare路径锚定、缺失legacy引用不猜、in-store绝对路径重新变bare |
| `a_network_or_device_mask_reference_is_refused_on_every_platform` | unsafe + ordinary raster path cases | network/device引用禁用，普通本地store引用仍可搬迁 |
| `very_long_source_names_produce_portable_but_distinct_develop_keys` | long-key case | UTF-8/UTF-16组件均有界，截断前缀后仍靠16-hex身份区分 |
| `parsed_relative_store_paths_cannot_escape_the_develop_directory` | unsafe + ordinary raster path cases | `..`逃逸落到store sentinel，合法bare/legacy路径保留正常语义 |
| `depth_protect_and_layer_paths_are_refused_at_load_like_a_mask_path` | unsafe raster case | mask/depth/protect/layer走同一公开拒绝结果 |
| `depth_protect_and_layer_paths_round_trip_relative_like_a_mask_path` | additional raster round-trip case | 三类路径bare存储并重锚到原store |
| `a_version_snapshot_freezes_depth_protect_and_layer_rasters` | additional raster snapshot case | live改写后三类版本引用仍读取旧bytes |
| `a_rasters_family_is_its_name_without_the_claim_counter` | raster-family case | 扩展名、claim计数与版本前缀剥离，非计数后缀保留 |
| `move_no_clobber_adopts_owner_and_keeps_the_source` | central-owner legacy migration case | 已有central owner胜出且bytes不变，ambiguous legacy source保留 |
| `a_directory_junction_and_its_target_share_one_develop` | real directory-alias case | Unix symlink/Windows junction两种spelling共用公开key与develop |
| `the_verbatim_local_spelling_is_local_on_windows_and_refused_elsewhere` | cross-platform public resolver case | Windows保留verbatim local，其他平台禁用同一spelling |
| `the_develop_revision_folds_in_a_ranked_sidecar` | sidecar/store/unreadable revision cases | 胜出sidecar内容参与tag；旧sidecar不参与；不可读sidecar不可签名 |
| `a_pending_clear_completes_on_the_next_touch` | failed-clear recovery + later Lightroom case | 中途失败的clear在recovery完成，后续新Lightroom意图重新可见 |
| `a_zero_byte_live_claim_yields_to_the_surviving_bak` | zero-byte claim recovery case | 空claim不算save，survivor恢复并被公开snapshot读取 |
| `a_read_modify_write_of_the_strip_keeps_fields_this_build_never_heard_of` | active-kind read-modify-write case | 只改active kind，known identity/name与record/entry unknown fields全保留 |
| `list_edits_joins_the_strip_with_the_version_history` | public edit-state join case | active位置、background顺序、真实version、名称与provenance一次返回，phantom不出现 |
| `a_foreign_develop_write_restates_the_strips_active_card` | public commit restatement case | 只改active kind，active与background card其余字段保留；重复kind为Keep |
| `the_strip_member_keeps_its_hands_off_what_it_must` | four member-decision cases | Absent/Unresolved/Unknown为Keep；owner为exact Write或Clear |
| `a_pending_clear_outranks_the_sidecar_beside_the_photo` | public failed-clear badge/ranking case | pending intent同时压住badge与旧Lightroom sidecar排序 |
| `lightroom_sidecar_unreadable_is_disclosed_not_absent` | unreadable public reader/snapshot case | 返回Unreadable并命名UTF-8原因，不提供可用XMP文本 |
| `the_lightroom_hand_off_lands_beside_the_photo_and_never_clobbers_in_silence` | missing/first/refuse-overwrite handoff cases | 缺失时拒绝、首次精确交付、已有文件不静默覆盖、显式overwrite生效 |
| `a_pristine_card_without_a_pixel_record_hands_its_identity_to_the_fresh_master_card` | no-pixel-record generated-card case | edited active无继承身份，generated master card接过原id/name/origin |
| `migrate_legacy_moves_recipe_xmp_versions_and_rasters` | full bundle + deleted-version migration cases | recipe/XMP/version/raster迁入且legacy保留；幂等；deleted version不复活 |
| `fnv1a64_is_the_reference_function` | public photo-key suffix case | 三个canonical identity的16-hex suffix匹配独立FNV-1a reference |
| `deleting_a_version_that_does_not_exist_leaves_no_marker_and_burns_nothing` | missing-version delete/claim case | NotFound保持，列表为空，后续claim仍从v1开始 |
| `a_killed_version_delete_resumes_and_its_number_stays_burned` | public delete-fault/recovery case | 半删除version立即隐藏，recovery扫完，后续claim从v2且文件存在 |

重新打开的 Store 架构断言：

| main case | 当前状态 | 尚缺执行者 |
| --- | --- | --- |
| `the_version_meta_sidecar_keeps_the_non_generational_discipline` | `open` | adoption、recovery、clear、commit 的公开文件结果逐断言映射，或不可绕过的类型设计 |
| `the_store_directory_name_and_the_rename_adoption_agree_per_platform` | `open` | macOS / non-macOS 的公开 root 与 adoption 行为；不能靠常量/路径源码匹配 |

删除归属：

| main case | 删除原因 |
| --- | --- |
| `the_tombstone_fixture_cleans_up_through_a_panic` | 只验证 main 测试自己定义的 `LegacyTombstoneFixture::Drop` 能清理合成残留；没有生产入口、产品状态或用户可见故障语义 |

这不是因为 case 慢或难迁移；它的唯一 mutation 是删掉测试夹具的清理代码，产品二进制
完全不变。测试政策本身禁止用这种“测试保护测试辅助实现”的 case 充当行为保护。

`clear_develop_leaves_no_resurrection_route` 有一组 main 断言不能原样保留：
旧 case 要求物理删除 stem-only legacy recipe/XMP；当前产品契约改为写入按照片
tombstone、让这些共享 bytes 对该照片不可见但不删除。直接删除可能同时删除另一目录中
同 stem 照片仍需迁移的唯一旧数据。因此这两条断言归为“已被当前公开行为取代”，不是
缺失测试；当前 case 同时断言 `has_develop == false` 与 legacy bytes 原样保留。

本批新增 case 的逐断言组映射：

| main 断言组 | 当前执行者 | 失败所代表的产品故障 |
| --- | --- | --- |
| 空 master读取为None，但record仍计为存在 | empty recorded-master case | 导出接受空文件，或把已损坏retouch误当成从未保存而静默回退 |
| detach后路径不同、bytes相同、源删后副本仍在 | detached snapshot-raster case | 加载版本仍引用快照所有物，删版本后当前编辑丢mask |
| clear后gallery import为0、central缺失、legacy输入仍在 | cleared gallery-import case | 用户明确清除后，批量导入把旧编辑复活或消费旧证据 |
| orphan恢复并消费；live不被旧copy覆盖；unusable record不等于absent | orphan/live/unknown-pixel/empty-snapshot cases | 崩溃后的最新保存丢失、并发新保存被覆盖，或坏master静默降级 |
| 旧Lightroom sidecar输给clear，后写sidecar胜出 | clear/Lightroom ordering case | Reset+Save立即复活旧编辑，或之后的真实Lightroom编辑永远无法恢复 |
| live成员消失、version保留、恢复后仍为空、重复clear报告no-op | clear result/recovery/idempotence cases | 清除半成品复活、误删历史版本，或UI谎报删除了不存在的develop |
| legacy文件对该照片不可见但原bytes保留 | legacy suppression case | 同stem照片共享的旧数据被误删，或被清除照片仍读取旧数据 |
| unresolved strip可读为Unresolved，但write/commit/clear均拒绝且bytes不变 | unresolved variant cases | 普通保存或清除销毁当前版本无法理解的背景卡 |
| public pixel clear后再recovery仍无linkage，两份master原文件保留 | pixel-source clear case | 旧retouch在下次打开复活，或detach误删用户raster |
| 非目录legacy gallery输入返回0并保持原文件 | nondirectory migration case | UI虚报迁移，或把普通文件当目录改写 |
| RAW相邻sidecar计入badge；baked不计；失败clear进行中仍压住badge | sidecar badge cases | 对Lightroom-only RAW重复付费分析，或给PNG错误badge，或clear中途复活旧意图 |
| store XMP、新er Lightroom XMP、unreadable sidecar分别进入snapshot对应字段 | snapshot XMP cases | batch和open对同一照片选择不同develop，或把不可读工作静默当无编辑 |
| 搬迁data root后origin与mask路径指向新store，clear后recovery仍Absent | relocated/cleared variant cases | store迁移后背景卡丢raster，或明确清除的旧strip复活 |
| unknown字段与已知id/name保留；长Unicode名按公开字节上限截断；旧记录仍None | variant metadata cases | 新版读取旧strip伪造身份，旧版字段在修改时丢失，或恶意名称撑爆UI/store |
| 相同raster recipe不增版本；快照复制并冻结bytes；删除指纹区分新旧bytes且烧号 | snapshot/fingerprint cases | 自动版本膨胀、live改写污染历史、删除后错误复活或编号复用 |
| 同stem照片A clear后A不可见、B仍可见并迁移、共享legacy bytes未被提前删除 | same-stem clear/migrate case | 清除一张照片误删或全局屏蔽另一张同名照片的唯一旧编辑 |
| raster路径相对化/重锚、unsafe引用统一禁用、版本冻结bytes独立 | six path behavior cases | store搬迁丢raster、打开恶意store访问外部路径、历史版本随live改变 |
| 超长key有界且不同源仍不同；family只忽略真实计数 | long-key / raster-family cases | 文件系统拒绝过长develop目录、两个源静默共用key、rerun追加重复mask |
| central owner存在时migration报告未迁移、owner与legacy source bytes都不变 | central-owner migration case | 旧legacy bytes覆盖新保存，或migration误删无法证明归属的共享源 |
| 真实目录alias与target的 `photo_key`、`develop_dir`分别相同 | directory-alias case | 同一照片经不同spelling生成两个develop与两把锁，后续保存分叉 |
| verbatim local raster path在Windows保留、其他平台落到store sentinel | cross-platform resolver case | Windows误禁真实本地raster，或其他平台把无效spelling当成本地路径 |
| sidecar-only内容变化重签；store胜出时保持recipe tag；unreadable返回None | develop-revision cases | stale If-Match覆盖Lightroom新编辑，或不可读工作被当成可安全覆盖 |
| clear中途失败后recovery清空develop，之后的新Lightroom sidecar重新计入badge | pending-clear recovery case | pending intent永久遮住后续编辑，或半清除文件继续被读取 |
| 0-byte live claim + survivor恢复成真实bytes并进入snapshot | zero-byte recovery case | 双崩溃窗口把空claim当成最新保存，唯一可恢复recipe永久隐藏 |
| active kind改写后两层unknown fields与known identity/name均原样保留 | variant read-modify-write case | 旧版CLI保存静默截断新版GUI写入的strip metadata |
| edit-state列表按记录位置排列cards，随后只列真实version并携带metadata | edit-state join case | GUI错选active卡、显示已删除phantom版本、版本名称/来源丢失 |
| foreign commit后active kind更新，card/background完整，重复同kind不重写 | variant restatement case | CLI写入新develop后strip仍描述旧卡，或重写时丢背景卡/身份 |
| 四类caller分别得到Keep、exact Write或Clear | variant member decision cases | 无记录被凭空制造、陌生数据被清除、owner交付被忽略、未知caller误改strip |
| clear中途失败时badge为false且`lightroom_sidecar`为None | pending-clear ordering case | 清除尚未完成时旧sidecar立即复活为最新编辑 |
| 非UTF-8 sidecar返回Unreadable原因，snapshot披露且无lr_xmp | unreadable sidecar case | 损坏或陌生编码被静默折成“没有编辑” |
| missing projection无文件且命名remedy；首次交付bytes/path/RAW；拒绝与overwrite | Lightroom handoff cases | 空claim冒充交付、覆盖用户sidecar、错误路径或改坏源照片 |
| 无pixel record的generated active被编辑时，身份移到fresh master card | generated-card identity case | 版本指向的card身份与用户命名在web/batch编辑后消失 |
| legacy完整bundle迁入central且源bytes保留，删除version后不从retained legacy复活 | legacy migration cases | 迁移丢mask/version、破坏旧数据，或用户删除的历史版本再次出现 |
| 三个真实photo key suffix匹配published FNV-1a identity | public key compatibility case | hash漂移导致所有既有develop目录、版本与锁对用户“消失” |
| 删除不存在v7返回NotFound，后续claim仍为v1 | missing-version delete case | stale UI操作留下事务残留并烧掉从未存在的版本号 |
| version delete因frozen-raster目录中断后隐藏；recovery删除recipe；claim为v2 | interrupted version-delete case | 半删版本残留可加载文件，或已删编号被重新发放 |

两条 Lightroom version case 仍是具体 `open`，不是泛化缺口：

| main case | 已执行公开行为 | 尚无执行者的断言 |
| --- | --- | --- |
| `a_newer_lightroom_sidecar_is_snapshotted_before_a_programmatic_write` | store先成为v1、newer Lightroom使返回/列表到v2、重复不增、源sidecar未改 | v2保存的lossless XMP bytes与原sidecar逐字节相同 |
| `a_sidecar_only_develop_is_snapshotted_instead_of_reported_as_nothing` | 非中性sidecar-only得到v1；中性sidecar无版本 | v1保存的lossless XMP bytes与原sidecar逐字节相同 |

原因不是“不想测文件”：`version_target`公开recipe版本，但没有公开入口读取版本携带的
lossless XMP witness；直接拼 `v<n>.<stem>.xmp` 会把测试锁到私有布局。直到真实
Load Version工作流或公开版本读取入口能观察这份bytes，两条 case必须保持 `open`。

新增 mutation 证据：

- 取消 staged-member cap时 oversized commit错误变为 `Ok`，case在 `unwrap_err` 处红。
- revision固定为一个 tag时 changed-bytes 断言红；snapshot跳过 bak recovery时 recipe
  变 `None` 并红。
- `photo_key` 只用 stem、不含folder identity时 same-stem case红。
- unknown pixel kind按 `inplace` 接受、unknown variant kind无条件认作 known时，两条
  refusal cases分别红。
- recovery删除非零 live再恢复 bak时，live-wins case读到 older backup并红。
- XMP write no-op、member Clear no-op、绕过 unresolved-strip gate时，commit cases分别在
  XMP缺失、pixels仍存在、错误变 `Ok` 处红。
- capped reader把 `>` 改成 `>=` 时，正好8-byte输入被错误拒绝并红。
- detach成功后不更新recipe path时，case在“仍指向snapshot”处红。
- 跳过0-byte master gate时，empty-master case在公开读取返回Some处红；把
  `has_pixel_source`错误收窄成“必须可读”时，unknown-kind case在record存在断言处红。
- gallery import忽略clear tombstone时，迁移数由0变1并红。
- Lightroom排序忽略clear时间时旧sidecar复活并红；反过来让clear永远胜出时，
  post-clear新编辑无法恢复并红。
- clear不删除retired variants成员时，下一次公开recovery恢复strip并红。
- clear漏写legacy抑制时 `has_develop`仍为true；改回物理删除legacy bytes时，
  保留共享旧数据的断言红。
- `ClearOutcome.removed`无条件报true时，空develop幂等case红。
- 绕过 `clear_variants` 的 unresolved gate时，foreign strip被删除，clear-refusal case红。
- `clear_pixel_source`只删live linkage时，公开recovery复活前一代master并红。
- 非目录gallery输入错误返回 `photos.len()` 时，迁移数由0变1并红。
- 去掉 badge 的 RAW类型门时PNG错误计为develop；去掉 pending-clear门时失败clear后的RAW
  badge复活，两条case分别红。
- snapshot不填 `store_xmp`、不填 newer `lr_xmp`、不填 `lr_unreadable` 时，三条对应
  case分别在公开字段上红。
- 关闭variant origin/mask相对化后，真实data-root搬迁返回旧路径并红。
- `clear_variants`不删除retired generation时，公开recovery恢复旧strip并红。
- `capped_name`原样返回超长Unicode名称时，公开字节上限断言红。
- 写variant时给None字段伪造id/name，legacy round-trip在四个None断言中的第一个红。
- 完全忽略 Lightroom intent时，newer-sidecar case只返回v1、sidecar-only case返回None。
- 移除neutral sidecar gate时，中性sidecar错误创建v1并红；移除XMP版本去重时重复backup
  创建v3并红。
- snapshot不改写到frozen raster时，live raster改写后历史版本读到new bytes并红。
- 删除指纹只比较recipe结构、不比较raster bytes时，改变过raster的保存被错误抑制；
  忽略deleted registry high-water mark时，v1编号被复用。两次分别红。
- legacy tombstone错误按stem全局共享时，清除A后B的 `has_develop` 变false并红。
- key组件上限取消时long-key超240 bytes并红；相对化变no-op时mask与
  depth/protect/layer两个round-trip case均红。
- `raster_paths_mut`退回只遍历mask时，additional raster拒绝、round-trip与snapshot
  case分别红；`snapshot_rasters`只改引用不复制bytes时snapshot case也单独红。
- network/device lexical gate旁路时UNC mask不再落sentinel；containment无条件join时
  `../../outside.png` layer不再落sentinel。两次分别红。
- `mask_family`不剥claim/version计数时family case红。
- 仅移除migration早期owner检查仍绿、仅改坏未走到的non-recipe move也仍绿，证明两层
  防线各自冗余；同时移除owner检查并把实际recipe publish改成replace时，公开case在
  “未迁移”断言处红。该故障反例对应真实产品覆盖，不锁调用顺序。
- `photo_key`跳过canonical identity、直接hash调用者spelling时，alias与target得到不同
  key，directory-alias case在第一个公开相等断言处红。
- 非Windows旁路network/device spelling gate时，verbatim path被拼到develop目录而非
  sentinel，cross-platform case红；Windows arm随平台gate编译执行。
- 胜出sidecar不参与revision、旧sidecar错误参与revision、Unreadable返回base tag三种
  mutation分别让三条develop-revision case在各自公开结果处红。
- pending clear recovery直接返回不执行sweep时，后来Lightroom sidecar仍不计入badge并红。
- recovery把0-byte live当有效save时，survivor不恢复，zero-byte case在bytes断言处红。
- `variants_record_bytes`丢弃record/entry capture-all map时，read-modify-write case在
  record-level unknown field断言处红。
- `list_edits`把active card固定追加到末尾时，edit-state case在首项身份处红；不join
  version metadata时，同一case在版本名称断言处红。
- restatement时清空active id/background，case在identity断言处红；移除already-true
  的Keep快捷路时，case在最后的幂等断言处红。
- 将Absent改Write、Unresolved改Clear、owner改Keep、Unknown改Clear时，四条独立case
  分别在自己的member断言处红。
- newest-intent排序只看completed clear、不看pending clear时，badge断言仍绿但
  `lightroom_sidecar == None`断言红，证明两层各自执行。
- sidecar reader把Unreadable折成None时，snapshot disclosure断言红。
- missing projection错误丢掉workflow remedy时missing case红；首次handoff在claim后不发布
  bytes却返回成功时，first-handoff case在完整bytes断言处红。
- fresh generated master card重新使用`id: None, name: None`时，identity case在原id断言处红。
- raster prefix永不匹配时bundle case无法读取central raster并红；忽略deleted-version
  registry时第二次gallery migration返回1并复活v2，deletion case红。
- 生产FNV offset改变1时，首个public photo-key suffix断言红。
- 删除missing-version existence probe时，NotFound虽仍返回，但后续claim变v8，case红。
- orphan recovery跳过pending version deletes时，列表仍隐藏但v1 recipe未删除，interrupted
  delete case在文件结果处红。
- lock bypass的 thread/process mutation证据已登记于
  `docs/BEHAVIOR_PROTECTION.md`。

以下相邻 main cases继续 `open`，因为仍有断言未执行：组合式
`a_half_applied_commit_finishes_instead_of_tearing`、
`a_pending_clear_outranks_the_sidecar_beside_the_photo`，以及需要真实 crash
marker/subprocess fault injection 的 version-delete恢复。不能用本批的局部相似行为
提前勾销。

### 零强度 developed denoise 是无损 no-op

- Main case：`src/denoise.rs::zero_strength_denoise_is_the_identity`
- 当前 case：`tests/denoise_behavior.rs::a_zero_strength_developed_frame_is_the_identity_without_a_sidecar`
- 状态：`rewritten`
- Gate：默认 `tests/denoise_behavior.rs`

当前 case 通过公开 `denoise_buffer` 输入超出 `[0,1]` 的像素，并给出不存在的
sidecar。成功返回且像素逐值相同同时证明：零强度不 clamp、不量化，也不启动外部
进程。

Mutation 证据：把零强度快捷返回从 `<= 0.0` 改成 `< 0.0` 后，case 因尝试进入
sidecar 路径而返回“denoise sidecar not found”，未到达像素等值断言；恢复后通过。

### 退化 pair 保持中性并披露拒绝

- Main case：`src/fit/tests.rs::a_degenerate_pair_refuses_to_fit_and_says_why`
- 当前 case：`tests/fit_behavior.rs::a_degenerate_pair_refuses_to_fit_and_discloses_the_refusal`
- 状态：`rewritten`
- Gate：`cargo test --test fit_behavior -- --ignored`

逐断言映射：

| main 断言 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| `exposure_ev == 0` | 同名当前 case 的公开 `FitReport.recipe` | 无证据的黑帧得到可见曝光编辑 |
| `tone_curve` 为空 | 同一公开 recipe | 退化 CDF 产生常量 tone map |
| notes 含 typed `FIT_DEGENERATE` | 同一公开 `FitReport.notes` | 用户拿到中性结果却不知道为何拒绝拟合 |

Mutation 证据：在退化公开返回分支分别注入 `exposure_ev=1`、单点 tone curve、清空
typed notes；当前 case 依次在三条对应断言处失败。三次均已恢复，`src/fit/solve.rs`
无 diff。

### XMP sidecar pairing

- Main cases：`src/xmp_pair.rs` 的 extension、mirror、flat、sibling、priority、absence
  与 missing-directory 7 条
- 当前执行者：`tests/xmp_pair_behavior.rs`
- 状态：7 条 `rewritten`
- Gate：默认

测试建立真实 library/sidecar 目录树，逐项断言公开 `XmpPairing::find` 返回的路径或
`None`。Mirror > flat > sibling 的优先级在同一 case 中通过依次移除上一级候选验证，
不是读取实现列表。Extension matcher改成严格小写时 mixed-case case红；搜索目录顺序
反转时 priority case返回sibling并红。两次mutation均已恢复。

`the_exact_lowercase_spelling_outranks_every_other_casing` 仍为具体 `open`：当前卷不能同时
创建 `shot.xmp` 与 `shot.XMP` 两个文件，无法建立竞争 premise；在没有大小写敏感卷
gate前不能用单一现存文件冒充该优先级已执行。

### Native XMP composition

- Main cases：`combine_spelling_matches_all_census_rows_and_both_inversions`、
  `mixed_component_order_and_whole_inversion_survive_native_export`、
  `component_inversion_is_sparse_and_legacy_components_keep_their_bytes`、
  `stale_radial_inversion_metadata_cannot_reverse_a_linear_feather` 与
  `component_radial_rotation_uses_the_base_projection_and_loss_gate`、完整composition矩阵、
  census-shaped外部Intersect导入、
  AI/Brush/complement三条，以及 namespace/portrait role 两条
- 当前 cases：`tests/xmp_behavior.rs::native_xmp_spells_every_combine_mode_and_component_inversion`
  与 `native_xmp_preserves_mixed_component_order_in_both_whole_inversions`
- 状态：12 条 `rewritten`
- Gate：默认

第一条对三种 mode × 两种 component inversion 逐一读取交付 XML 最后一个 mask 的
BlendMode/Inverted/Value，并验证 public import 还原 editor intent。第二条导出 mixed
Subtract/Add/Intersect components 后删除所有 `ash:*` editor
metadata，再从纯 CRS 文档读取；两种 whole inversion 下分别断言组件顺序/模式与最终
coverage。额外对非 whole-inverted 文件断言两个 `MaskBlendMode="1"`，固定 Lightroom
对 Subtract 和 Intersect 的公开拼写。

最初只做 round-trip 时，把 Subtract writer/reader 一起改成 Add 后测试仍绿，证明同源
读写会共漂。加入交付 XML 断言后同一 mutant 在 mode-1 count 处红；恢复后通过。
另一个 case 直接验收 `MaskComponent` 的公开 JSON：false 不新增 key、true 明确写出；
移除 sparse serde gate时 legacy JSON 断言红。
Stale radial metadata被无条件应用到linear时，公开 inversion断言红；component radial
忽略可用frame时，framed export错误产生Rotation loss并红。
Root namespace declaration被忽略时ZoneSky读成Custom；未知role错误降级为Face时
portrait case红。
取消plain Add zero保留时AI与Brush case的value均变1；whole complement不把Subtract
投影为Add时，Add-one case读回 `(blend=1,value=0)` 并红。
Composition矩阵覆盖8组Linear/Radial/AI组合；破坏whole-inverted Intersect的
De Morgan投影时，带intent读取仍可能正确，但CRS-only逐像素coverage断言红。
Photo-less public read携带6个mask/depth/protect/layer引用，全部变成绝对inert sentinel；
跳过统一disable入口时该case红。
把同一photo-less develop merge回base时，两边按相同禁用规则比较，原mask block保留且
无替换note；把base比较错误改成空masks时该case红。
7 MiB raster超过payload预算时不嵌入、loss命名mask、XMP保持小且recipe仍完整；把预算
提高到8 MiB时raster被嵌入、loss消失，资源case红。
17 MiB高压缩recipe带正确CRC时披露too large并保留CRS fallback；解压读取只取到
ceiling、不读取额外一字节时错误变checksum mismatch，case红。
两个mask共享同一不可嵌入raster时，每个用户可见mask各得一条具名loss；改成全局只报
第一条RasterNotEmbedded时第二个名称消失，case红。
纯Lightroom-shaped fixture把`blend=1,inverted=true`读为Intersect；改成Subtract时
外部导入case直接红。
其余 composition cases 继续逐项审计，不由这一条自动勾销。

`r35_export_truth_for_a_scratch_recipe_names_every_remaining_loss` 不再保留为依赖工作树
路径的 ignored lane。默认 case
`xmp_export_preserves_spellable_masks_and_names_each_omitted_bitmap` 用合成 recipe 验收：

- spellable mask 的 role、whole inversion、component order/mode/inversion 精确读回；
- payload 仍恢复三条完整 masks，不再复刻 main 时代“只返回 CRS mask”的中间态；
- enabled bitmap 得到唯一具名 `Bitmap` loss，disabled bitmap只得到 `Disabled`；
- native mask 不被误报 Bitmap/flatten/rotation。

删除 enabled bitmap 的 loss emission 时，recipe 因 payload 仍完整，但 `tile` disclosure
消失，case 在具名 loss 断言处红；mutation 已恢复，`src/xmp/write.rs` 无 diff。

## Render：预算、入口 clamp 与 guided refine guard

### 极端有限蒙版几何在公开 render 入口 clamp

- Main case：`render_to_file_clamps_extreme_finite_mask_geometry_before_pixel_work`
- 当前 case：`render_to_file_clamps_extreme_finite_mask_geometry_before_work`
- 状态：`rewritten`
- Gate：默认

| main 断言 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| hostile recipe 与显式 clamp recipe 的 16-bit 输出逐像素相同 | 同一公开 `render_to_file` 双输出比较 | 未 clamp 的有限大坐标改变交付像素 |
| hostile recipe 输出没有黑色 channel | 交付 PNG 的全部 channel 非零 | 坐标计算把正常灰图错误清黑 |

只绕过 `render_baked_to_image` 的校验时 case 仍绿，因为更外层公开入口仍执行 clamp，不能
算 mutation 证据。同时绕过 `render_to_file_marked` 与 `render_baked_to_image` 的入口
clamp 后 hostile 输出变黑，case 红；两处临时修改均已恢复。

### 蒙版栅格写入按全部启用栅格验收总预算

- Main case：`a_second_full_resolution_refine_is_refused_by_the_aggregate_budget`
- 当前 case：`mask_raster_write_budget_counts_existing_active_rasters`
- 状态：`rewritten`
- Gate：默认

| main 断言 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| 一张 61 MP incoming raster 加一张启用的小 raster 可写 | companion + replacing fixture 的公开 admission 为 true | 合法第一次 refine 被错误拒绝 |
| 已有一张 61 MP active raster 时拒绝第二张 | existing + incoming 的公开 admission 为 false | 发布后总解码预算超限，后续蒙版无法可靠渲染 |
| 单独一张 61 MP raster 可写 | 空 recipe admission 为 true | 把单文件上限误当成总预算拒绝 |
| disabled raster 不计费 | 禁用 existing mask 后 admission 为 true | 用户关闭的蒙版仍占用活动预算 |

临时让公开 admission 忽略 recipe 中的 active raster 后，第二张 61 MP raster 被错误接受，
对应 false 断言红；恢复后通过。

### 公开 render 在像素工作前拒绝 loader 总峰值超限

- Main case：`an_active_raster_set_over_its_budget_is_refused_before_pixel_work`
- 当前 case：`render_refuses_active_mask_rasters_over_the_aggregate_budget`
- 状态：`rewritten`
- Gate：默认

当前 case 使用两个真实可解码 9504×6336 灰度 PNG：单个 incoming 的 RGBA 解码峰值低于
256 MiB；第一张已持有的 1 byte/px 灰度与第二张 4 bytes/px 解码峰值合计约 287 MiB。
公开 `render_to_file` 必须返回具名 aggregate-budget 错误，且不能创建交付文件。临时
绕过 header-only aggregate guard 后 render 成功返回 `(8, 4)`，case 红；恢复后通过。

### 失败发布保持旧交付并清理 staging

- Main case：`a_failed_staged_encode_leaves_the_existing_target_intact`
- 当前 case：`a_failed_staged_export_publish_leaves_the_existing_delivery_untouched`
- 状态：`rewritten`
- Gate：默认

main 的三条断言分别由当前公开 staged publish 的错误文案、旧 target bytes 和目录只剩
原 target 执行。临时跳过失败分支的 staging cleanup 后目录数量断言红；恢复后通过。

### Guided refine 的 hostile eps 与空 guide

- Main case：`the_public_guided_refine_floors_a_hostile_eps`
- 当前 cases：`guided_refine_floors_hostile_eps`、
  `guided_refine_with_an_empty_guide_keeps_the_input_mask`
- 状态：`rewritten`
- Gate：默认

main 的非黑 premise 与 NaN/负数/零 `eps` 等价断言由第一个单主张 case 执行；空 guide
原样返回输入像素由第二个 case 单独执行。临时取消 `eps` 下限时 NaN 输出全黑，第一个
case 红；临时把空 guide 结果改成同尺寸黑图时第二个 case 红。两处均已恢复。

### Guided refine 不在公开结果中留下 tile seam

- Main case：`the_public_guided_refine_crosses_its_production_tile_seams_cleanly`
- 当前 case：`guided_refine_keeps_a_smooth_mask_free_of_visible_seams`
- 状态：`rewritten`
- Gate：默认

恒定 guide 和 `[0, 255]` 线性 mask 经过公开 refine 后，整行必须单调且任意相邻像素
变化不超过一个 code。该断言不读取私有 tile edge，也不调用私有 tiled helper。临时把
halo 设为 0 后，平滑 mask 出现可见跳变或回退，case 红；恢复后通过。

`tiled_guided_refine_matches_the_whole_frame_result_across_every_seam` 只把同一个私有 helper
在两个私有 tile size 下互相比较，锁定当前实现路径；其唯一产品主张已经由上述公开 case
执行，因此归为 `drop`，不迁移私有 oracle。

`preview_mask_perf_probe` 只有 machine-relative 时间与 checksum 输出，没有阈值、断言或
支持硬件预算，任何性能退化都不会让它红；它不是测试保护，归为 `drop`。未来若登记明确
性能预算，应新建有阈值和显式硬件 gate 的行为 case，而不是复活 print-only probe。

### 已加载 mask 不受随后文件删除影响

- Main case：`deleting_a_raster_after_snapshot_construction_does_not_change_the_render`
- 当前 case：`preview_uses_a_loaded_mask_after_its_file_is_deleted`
- 状态：`rewritten`
- Gate：默认

recipe 先列出有效白 mask，再列出缺失 mask。公开 best-effort preview loader 持有第一张
像素后，为第二张发出公开 diagnostics 事件；测试 sink 在该事件回调内同步删除第一张
文件，因此删除确定发生在 snapshot load 之后、像素应用之前，无 sleep、无线程竞速、
无 TestSeam。case 断言事件已发生、文件已删除且白 mask 的曝光仍让 preview 变亮。
临时让 snapshot lookup 重新检查源文件存在性后 mask 变 inert，亮度断言红；恢复后通过。

至此 `src/render/tests/budgets_and_refine.rs` 的 9 个 main cases 均已逐项裁决：7 条
`rewritten`，2 条 `drop`，0 条 `open`。

## Render：source dispatch 与 baked working cap

### `source_pixels` 按源类型分流并只向下缩放 baked 文件

- Main case：`the_source_dispatch_sends_each_kind_down_its_own_arm`
- 当前 cases：`source_pixels_routes_raw_extensions_to_the_raw_decoder`、
  `source_pixels_downscales_a_large_baked_file_to_the_requested_edge`、
  `source_pixels_does_not_enlarge_a_baked_file_below_the_requested_edge`
- 状态：`rewritten`
- Gate：默认

| main 断言 | 当前执行者 | 产品故障 |
| --- | --- | --- |
| `.arw` 错误不是 finished-image decoder 的拒绝 | RAW dispatch case 的否定错误断言 | camera RAW 被当成 PNG/TIFF/JPEG 读取 |
| `.arw` 错误来自 RAW decoder | RAW dispatch case 的 decoder 错误断言 | RAW 分支没有实际执行 |
| baked 无 cap 保持 400×200 | large baked case 的 full-resolution 断言 | 未请求 cap 仍丢失源像素 |
| baked cap 100 得到 100×50 | large baked case 的 capped 断言 | preview/refine 为大图支付完整工作分辨率 |
| 64×48 在 cap 2048 下仍是 64×48 | small baked case | 系统发明不存在的源像素并放大工作量 |

临时禁用 RAW branch 后，公开错误变成“camera RAW … reads finished images”，RAW case 红。
临时禁用 baked cap 后大图保持 400×200；把 `Some(edge)` 改成无条件 thumbnail 后小图
放大到 2048×1536。三个 mutation 均已恢复。

### baked develop 的 cap 在 develop 与 crop 前执行

- Main case：`the_baked_develop_caps_its_working_resolution_downward_only`
- 当前 cases：`baked_render_downscales_to_the_requested_edge`、
  `baked_render_does_not_enlarge_pixels_below_the_requested_edge`、
  `baked_render_applies_the_working_cap_before_crop`
- 状态：`rewritten`
- Gate：默认

前两个 case 分别执行 main 的无 cap/full-size、large cap 和 small/no-upscale 断言。第三个
case 对 400×200 输入先请求 long-edge 100，再取半宽 crop；正确交付为 50×50。临时把
cap 移到最终 crop 后，普通 100×50 cap 仍成立，但 crop 交付变成 100×100，顺序 case
单独变红。禁用 cap 与无条件放大 mutation 也分别使前两个 case 变红；均已恢复。

### 不迁移 `load_image` 源码 patrol

Main case `every_baked_decode_line_says_why_it_is_allowed` 遍历 `src/**/*.rs`，匹配
`load_image` 字符串及相邻 `baked-by-construction` 注释。注释可错、等价重构会改变文本，
且扫描通过不能证明 RAW 没进入 baked decoder，因此按规则归为 `drop`。其产品故障由
上述公开 RAW dispatch case 执行；本轮不新建源码扫描器，也不把该规则伪称为 Clippy
已经执行的架构约束。

## Render：vignette composition 与 base curve

### 逆向 vignette stages 在一次 clamp 前合成

- Main case：`opposing_vignette_stages_compose_into_one_clamped_pass`
- 当前 case：`opposing_vignette_stages_cancel_before_highlights_are_clamped`
- 状态：`rewritten`
- Gate：默认

9×9 的 230-code 灰图先证明 profile vignette gain 2.0 会抬亮角落；再加入 corner gain
0.5 的 manual stage 后，公开交付角落必须回到 neutral 一个 code 内。临时恢复
profile-pass/clamp 再 manual-pass/clamp 的旧执行，角落从 230 降到 188，case 红；恢复
后通过。main 的 LUT-product 数值、cancelled gain 和单/双 pass 像素四条断言由这一公开
结果及其非 vacuous premise 接管，不保留私有 LUT 断言。

### Base curve 是用户 tone 的起点

- Main case：`base_curve_composes_under_user_tone_and_is_not_skipped`
- 当前 cases：`a_base_curve_changes_pixels_without_user_tone_controls`、
  `user_exposure_composes_after_the_base_curve`、`a_base_curve_keeps_black_pinned`
- 状态：`rewritten`
- Gate：默认

第一条以公开像素证明中性用户控件不会让 base curve 被 short-circuit；第二条把公开
base-only 交付再送入 exposure-only develop，与一次性 base+exposure 交付比较，允许最多
2 codes 的 8-bit 中间量化，从产品结果验收 `user(base(x))`；第三条验收黑点固定。
临时让 `has_tone_work` 忽略 base curve 时 lift 消失；交换组合顺序时最大偏差 31 codes；
把 base 黑端点抬到 0.1 时黑图变成 26。三个 mutation 均已恢复。

## Render：Creative Look 不重复 baked tone

- Main case：`a_creative_profiles_baked_half_does_not_reach_the_pixels`
- 当前 cases：`a_creative_looks_baked_tone_controls_do_not_reapply_to_pixels`、
  `a_monochrome_creative_look_delivers_greyscale_pixels`
- 状态：`rewritten`
- Gate：默认

第一条在同一 Look 中同时放入 baked master curve、red curve、Shadows 与 Highlights，
再比较“用户自身 Shadows/Contrast + Look”和“仅用户 edits”的公开交付 pixels；两者必须
逐像素相同，避免 camera/profile 已烘焙 tone 被重复应用。临时让 tone LUT 读取 Look
master curve、RGB pass 读取 Look channel curves、或把 Look Shadows 加进用户 slider，
case 分别红；三处均已恢复。

第二条明确验证 `convert_to_grayscale == false` 的前提，再从红色输入验收 monochrome
Look 的实际交付 channel 差不超过一个 code。临时让 `renders_grayscale` 忽略 profile
switch 后交付保持 `[200, 60, 40]`，case 红；恢复后通过。main 的 baked-half pixel 等价、
用户开关 premise 与 profile grayscale 三条断言均有公开执行者。

## Render：Lightroom retouch 的成片与单位

### Ellipse 与 brush 都从公开成片中移除对象

- Main case：`a_lightroom_retouch_area_takes_the_object_off_the_photograph`
- 当前 cases：`an_elliptical_retouch_area_removes_a_dark_object`、
  `a_brush_retouch_area_removes_a_dark_object`
- 状态：`rewritten`
- Gate：默认

合成 160×120 灰图在 `(40,60)` 放置半径 8 的黑物体；每条 case 都先证明空 recipe
保留物体，再通过自己的公开 retouch geometry 验收最暗像素恢复到背景 20 codes 内。
临时跳过真实 `heal_planar` stage 后 ellipse 与 brush 两条 case 同时红；恢复后通过。

### Lightroom retouch 元数据成为可执行 plan

- Main case：`a_retouch_areas_units_become_this_engines_at_exactly_one_place`
- 当前执行者：
  `lightroom_retouch_ellipse_becomes_a_scaled_heal_spot`、
  `lightroom_retouch_donors_require_both_coordinates`、
  `lightroom_retouch_fill_modes_keep_their_known_origins`、
  `a_brush_retouch_plan_keeps_its_area_metadata_and_exact_shape`
- 状态：`rewritten`
- Gate：默认

逐断言映射：

| main 主张 | 当前公开执行者 |
| --- | --- |
| ellipse 与 brush 两条道路都产生 executable spot | scaled ellipse case + brush metadata case |
| brush 保留 Generative origin、0.25 feather 与 exact coverage | brush metadata case |
| width-unit radius 按短边换算 | scaled ellipse case 的 300×200→0.075 |
| absolute donor `[0.6,0.4]` 变成相对 `[0.35,-0.10]` | donor case |
| ellipse feather 与 LightroomHeal origin 保留 | scaled ellipse + fill-mode cases |

临时把 `to_short` 固定为 1.0 时 radius case 红；不减 spot centre 时 donor case 红；用
`HealSpot::default()` 丢失 area metadata 或清空 planner coverage 时 brush metadata case
分别红。所有 mutation 已恢复。

### Retouch geometry 随公开 frame turn 并可逆

- Main case：`a_retouch_area_turns_with_the_frame_and_comes_home`
- 当前 cases：`retouch_geometry_moves_with_a_quarter_turn`、
  `retouch_geometry_returns_after_the_inverse_turn`
- 状态：`rewritten`
- Gate：默认

第一条通过公开 `orient_recipe_coords` 对 3:2 frame 做 90° turn，分别验收 ellipse
centre/width-unit extent、brush dabs/radius 与 absolute donor 都发生变化。第二条用交换后的
2:3 frame 做 270° inverse turn，按百万分之一容差恢复 ellipse 四个数值、brush dabs/
radius 和 donor；不读取 `CoordFrame` 私有 aspect。

临时跳过全部 retouch loop、只取消 extent scale、只取消 brush rewrite、或只取消 donor
turn 时，move case 分别红；临时让 Rotate270 不应用交换后 frame 的 reciprocal radius
scale 时，inverse case 红。所有 mutation 已恢复。

## Render：HDR mode 与 SDR rendition

### SDR controls 只在 HDR mode 中生效

- Main case：`hdr_edit_mode_gates_the_sdr_rendition_and_the_rendition_renders`
- 当前 cases：`sdr_controls_are_inert_outside_hdr_edit_mode`、
  `sdr_brightness_lifts_midtones_inside_hdr_edit_mode`
- 状态：`rewritten`
- Gate：默认

第一条在 HDR mode 关闭时同时设置六个非中性 SDR controls，公开交付必须逐像素等于
bare；第二条只开启 HDR mode 与 Brightness +40，mid-ramp pixel 必须上升。临时删除
`hdr_edit` gate 或把 Brightness EV 清零时，两条 case 分别红；恢复后通过。

### Headroom 是可由 SDRBlend 调节的 highlight shoulder

- Main case：`the_hdr_headroom_reaches_the_picture_as_a_shoulder`
- 当前执行者：`an_hdr_rendition_compresses_a_highlight_without_lifting_black`、
  `sdr_blend_scales_the_hdr_highlight_shoulder`
- 状态：`rewritten`
- Gate：默认

已有 domain case 验收黑点保持 0、plain highlight premise 和 HDR highlight 至少压低
0.2；新 case 验收一档 headroom 压低 230-code highlight、Blend −100 回到 identity、
Blend +100 比 0 更深。已有“headroom 清零”mutation 让基础 case 红；本轮忽略 Blend
factor 时 off 不再 identity，blend case 红。mutation 均已恢复。

### Headroom 不受 slider limiter 截断

- Main case：`the_headroom_keeps_reaching_past_where_a_slider_would_saturate`
- 当前 case：`hdr_headroom_keeps_growing_past_slider_limits`
- 状态：`rewritten`
- Gate：默认

公开 ramp 在 1/2/4 EV 的 highlight depth 必须严格增加，并在 Lightroom fixture 声明的
+2.30 EV 处达到至少 40 codes。临时把 stops clamp 到 1 EV 后增长断言红；恢复后通过。

### SDR Clarity 与 Basic Clarity 是同一像素行为

- Main case：`the_sdr_renditions_clarity_is_the_basic_panels_clarity`
- 当前 case：`sdr_clarity_matches_basic_clarity_pixels`
- 状态：`rewritten`
- Gate：默认

512×512 checker 使 radius floor 不再掩盖差异；Basic +60 必须非 identity，HDR mode 下
SDR Clarity +60 必须交付逐像素相同结果。临时把 SDR radius 增加 5px 后 parity case 红；
恢复后通过。

## Render：camera base knots

### Known curve、identity 与 inability 是三种公开结果

- Main case：`camera_base_knots_recovers_the_map_and_identity_is_empty`
- 当前执行者：`camera_base_knots_fit_a_known_tone_curve`、
  `camera_base_knots_return_an_empty_curve_for_an_identity_pair`、
  `camera_base_knots_refuse_a_frame_smaller_than_the_grid`
- 状态：`rewritten`
- Gate：默认

512×64 neutral gradient 对 `sqrt(x)` camera rendition 产生非空 knots，固定 `[0,0]`/
`[1,1]` 端点且 interior 误差 `<0.04`；同图 pair 返回 `Some(empty)`；小于 block grid
返回 `None`。临时取消 identity guard、把 inability 折叠成 empty verdict、或把黑端点改为
`[0.1,0.1]` 时三条 case 分别红；恢复后通过。

### 稀疏直方图不让交付 ramp 平台化或锁白

- Main case：`base_curve_bridges_histogram_gaps_without_plateaus_or_white_pinning`
- 当前 case：`a_sparse_camera_base_curve_keeps_the_delivered_ramp_rising_below_white`
- 状态：`rewritten`
- Gate：默认

公开 estimator 从双 luma-band pair 生成 curve，再通过公开 develop 应用于完整 8-bit
ramp；最长平台不超过 12、输入 0.9 不到 250、tail 继续上升。临时把所有 interior knot
输出锁到 1.0 后平台断言红；恢复后通过。

### Camera texture 在 CDF 前按 block mean 消化

- Main case：`camera_base_knots_merges_same_bin_quantiles_with_a_mean`
- 当前 case：`camera_base_knots_average_camera_texture_within_each_block`
- 状态：`rewritten`
- Gate：默认

main 名称把结果解释成“same-bin quantile merge”，但它的 camera fixture 是逐像素
128/179 交替；在 512px/64-column grid 中，每个 8px block 先平均成约 153，再进入 CDF。
断言实际保护的是：constant neutral 0.302 对高频 camera texture 产生三个 knots，中点
`x≈.302`、`y∈(.52,.68)`。把 fixture 改成整 block 分裂会得到 upper median 0.702，
证明旧标题不是当前算法事实；该无效尝试未登记为证据。临时让 `block_lumas` 每块只读
第一个 pixel 后当前 case 红；恢复后通过。

## Render：camera frame 与 corner-lift base selection

### Base look 按 camera 显示的居中 frame 配对

- Main cases：`the_base_look_is_estimated_on_the_frame_the_camera_shows`、
  `the_three_open_paths_share_one_base_look_entry`
- 当前 case：`camera_base_look_pairs_a_center_crop_with_the_frame_the_camera_shows`
- 状态：两条 `rewritten`
- Gate：默认

300×200 neutral 带暗侧条，camera 是其 267×200 居中 crop。whole-frame 直接配对会产生
伪 curve；公开 `camera_frame_of` 返回 267×200，公开 `camera_base_look` 对相同 crop
返回 empty identity；same-frame thumbnail 不裁 neutral。临时让 frame pairing 总返回完整
neutral 后尺寸断言红；恢复后通过。

`the_three_open_paths...` 中扫描 pipeline/serve/GUI Rust 源码、查找 helper 名和调用点的
两类断言按规则删除；它们不能证明三个工作流交付相同结果，也不迁移为新 scanner。该
main case 唯一的产品断言是 centered-crop identity，已由上述公开 case 执行。

### Corner lift 是否进入 estimator 由 camera pixels 决定

- Main cases：`the_estimation_base_is_the_picture_the_camera_drew`、
  `a_corner_lift_the_camera_never_made_does_not_become_tone`
- 当前 cases：`camera_base_look_does_not_turn_an_unseen_corner_lift_into_tone`、
  `camera_base_look_uses_a_corner_lift_the_camera_drew`
- 状态：两条 `rewritten`
- Gate：默认

合成 600×400 sensor scene 与 1.0→1.8 corner lift，camera 分别绘制
`0.85×sensor` 和 `0.85×lifted`。两条公开 `camera_base_look` 都必须恢复已知 0.85 tone，
interior knot 最大误差 `<0.01`；相反 base 的 direct control 误差 `>0.03` 或无法形成
有效 curve。临时无条件选择 lifted 时 unseen case 红；无条件选择 plain 时 drew-lifted
case 红；恢复后通过。

### Profile lift 先作用于 sensor frame，再裁 camera frame

- Main case：`the_lift_is_made_on_the_sensor_frame_and_cut_to_the_cameras_afterwards`
- 当前 case：`camera_base_look_applies_the_lift_before_the_camera_crop`
- 状态：`rewritten`
- Gate：默认

camera 使用 lifted sensor 的居中 4:3 crop 并施加 0.85 tone。正确 public curve 的 tone
误差为 `0.00119`；临时先 crop 再按 crop radius lift，误差变为 `0.00585`。验收阈值
`<0.003` 位于两者之间，并对 baseline/mutant 各保留至少约 `0.0018` 余量。

### Corner evidence 不可判时保留 sensor base

- Main case：`a_pair_that_cannot_say_keeps_the_picture_the_sensor_saw`
- 当前 case：`camera_base_look_keeps_the_sensor_base_when_corner_evidence_is_unjudgeable`
- 状态：`rewritten`
- Gate：默认

全白 clipped camera 不能提供 corner 证据；公开 `camera_base_look` 必须等于从公开
sensor frame 直接求得的 knots。临时让不可判分支默认选 lifted 后两组公开 knots 不同，
case 红；恢复后通过。tiny-grid inability 已由独立 `camera_base_knots...smaller...` case
验收，不在这里重复。

### Profile 名称不替换 recipe 的 base curve

- Main case：`the_base_curve_is_the_start_whatever_profile_the_recipe_names`
- 当前 case：`naming_a_camera_profile_does_not_replace_the_recipe_base_curve`
- 状态：`rewritten`
- Gate：默认

同一 gradient 通过 base-curve+Contrast recipe，在 camera profile 为空或命名
`Adobe Standard` 时必须交付相同 pixels；命名 profile 但移除 base curve 必须交付不同
pixels。临时让 tone builder 在 `names_profile()` 时跳过 base curve 后 profiled 输出退化，
case 红；恢复后通过。这把 main 的私有 `build_tone_lut`/`has_tone_work` 断言改写为公开
交付结果。

### 真实 RAW base-look gate

- Main case：`probe_real_raw_base_look`
- 当前 case：`real_raw_base_look_moves_the_render_toward_the_camera_preview`
- 状态：`external-gate`
- 启用：`AUTOSHADE_PROBE_RAW=/path/to/photo.arw cargo test --test product_behavior real_raw_base_look_moves_the_render_toward_the_camera_preview -- --ignored --exact`

gate 要求真实 RAW 文件、RAW extension、可读 embedded preview、公开
`photo_base_knots_checked_in` 的非空结果；base-curved render 的 luma median 必须比 neutral
更接近 camera preview，且最终差 `<0.06`。当前机器未配置 fixture，显式运行得到
“set AUTOSHADE_PROBE_RAW…”失败，证明缺 fixture 不会静默空测；因此不宣称 gate 已绿，
也不伪造 mutation 证据。

至此 `src/render/tests/sources_and_base_look.rs` 的 24 个 main cases 全部逐项裁决：
22 条 `rewritten`、1 条 `drop`、1 条 `external-gate`、0 条 `open`。其中
`the_three_open_paths...` 是 mixed case：以 `rewritten` 保留产品断言，并明确删除其
源码扫描断言。

## Render：as-shot WB 剩余边界

- Main case：`the_daylight_preset_and_only_a_listed_body_move_the_reading`
- 当前执行者：`real_sony_corpus_as_shot_wb_matches_camera_raws_grid`、
  `as_shot_wb_reads_finite_temperature_and_tint_from_dng_metadata`、
  `as_shot_wb_returns_none_for_a_zero_camera_neutral`、
  `as_shot_wb_returns_none_when_the_dng_has_no_colour_matrix`
- 状态：`external-gate`

p36–p42 真实 Sony gate 通过 public `as_shot_wb` 验收 listed ILCE-7RM4A body 在三种
lens Daylight presets 下仍逐帧匹配 Camera Raw；Synthetic/NoPreview DNG 走 unlisted、
无 Sony preset 的直接 reading，并独立验收 finite/nondefault、zero neutral 返回 None、
缺 colour matrix 返回 None。main 直接向私有 helper 传 NaN 的实现级断言不复制；真实
corpus 未在当前机器执行，因此整行保持 `external-gate`，不伪称默认全绿。

临时删除早期 zero guard 后公开结果仍为 None，说明下游 chromaticity 求解也能等价拒绝，
该尝试不算 mutation 证据；随后让 public `as_shot_wb` 把 invalid result 伪造成
5500K/0，zero-neutral case 红。生产修改已恢复。

至此 `src/render/tests/as_shot.rs` 的 5 个 main cases 全部为 `external-gate`，0 条
`open`；默认 synthetic error/metadata arms 仍由上列 case 执行。

## Render：lens blur 核心像素与 depth 文件

### Blur 随 focus 两向作用，inactive 配置保持 inert

- Main case：`the_blur_follows_distance_from_the_focus`
- 当前 cases：`lens_blur_follows_depth_distance_on_both_sides_of_focus`、
  `disabled_zero_or_unresolved_lens_blur_is_inert`
- 状态：`rewritten`
- Gate：默认

公开 develop 读取 split 16-bit depth PNG：focus near 时 near checker texture 保持、far
低于 sharp 的 20%；focus far 时反向成立。disabled、amount 0、empty depth 三种 recipe
逐像素等于 neutral。临时把 focus nearness 固定为 0.5 或忽略 enabled 开关时，两条
case 分别红；恢复后通过。

### Focused subject 不向 blurred background 渗出 halo

- Main case：`an_in_focus_subject_leaves_no_halo_in_the_blurred_background`
- 当前 case：`focused_subject_does_not_bleed_into_the_blurred_background`
- 状态：`rewritten`
- Gate：默认

公开交付中，白色 in-focus subject 的边缘保持 `>=250`，相邻 blurred 黑背景保持 `<13`。
临时让所有 source pixels 以 full weight 进入 blur level 后背景被抬亮，case 红；恢复后通过。

### Blur radius 随输出 frame 缩放

- Main case：`a_larger_render_blurs_the_same_picture`
- 当前 case：`lens_blur_scales_with_the_rendered_frame`
- 状态：`rewritten`
- Gate：默认

同一 normalized stripe scene 分别以 512×256 和 1024×512 公开 develop，再把大图缩回；
baseline mean channel error `0.463` codes。临时把 radius 固定到 512px frame 后误差
`4.537`；验收阈值 `<2.0` 位于两者之间并保留至少 1.5 codes 余量。

### Depth map 的 preview/export 错误契约

- Main case：`the_develop_blurs_by_its_depth_map_and_an_export_refuses_a_missing_one`
- 当前 case：`develop_loads_depth_and_missing_depth_refuses_export_without_blurring_preview`
- 状态：`rewritten`
- Gate：默认

有效 16-bit depth PNG 通过公开 preview 保持 focus side、改变 far side。missing depth
使 preview 等于 plain；公开 `render_to_file` 返回具名 depth-map 错误且不创建输出。
临时把 strict loader 强制为 non-strict 后 export 错误成功 `(64,32)`，case 红；恢复后通过。

### LensBlur recipe 与 protect wire contract

- Main cases：`the_lens_blur_round_trips_and_its_absence_costs_no_bytes`、
  `the_protect_field_is_absent_unless_used_and_round_trips`
- 当前 cases：`lens_blur_json_is_sparse_round_trippable_and_refuses_future_fields`、
  `lens_blur_values_clamp_to_their_public_ranges`、
  `lens_blur_protect_is_absent_until_used_and_empty_paths_are_dropped`
- 状态：两条 `rewritten`
- Gate：默认

默认 JSON 不写 `lens_blur`；present blur 精确 round-trip；future `bokeh` key 被拒；wild
focus/amount/range clamp 到 `[0.5,1.0]/100/0`；protect 在 absent/legacy JSON 中为 None，
present path round-trip，empty protect 清为 None，empty depth 删除整个 blur。移除
`deny_unknown_fields`、把 amount ceiling 放宽到 400、保留 empty protect 或 empty depth
时对应 case 分别红；恢复后通过。

### Black/white/soft protect 的公开像素行为

- Main cases：`a_blur_without_protection_draws_the_pixels_it_drew_before_protection_existed`、
  `a_protect_mask_keeps_its_white_sharp_and_leaves_the_rest_as_it_was`
- 当前 cases：`a_black_lens_blur_protect_mask_matches_unprotected_delivery`、
  `white_and_half_lens_blur_protection_control_sharpness`
- 状态：两条 `rewritten`
- Gate：默认

512px fixture 确认 blur 非 identity，black protect 与 unprotected 逐像素相同；far-side
white protect texture 与 sharp 相差 `<1` code，half-grey texture 严格落在 full blur 与
sharp 之间。最初 48px fixture 下把 radius 乘 0.9/0.5 都因 `<1px` level 量化而存活，
未登记为证据；放大 fixture 后把 black 错读成 50% protect 使 equality 红。完全忽略
protect alpha 也使 white/half case 红；恢复后通过。main 的私有 Windows-only f32 hash
不复制，跨平台产品主张由公开像素 identity/non-identity 承担。

### Protect 文件的 preview/export 错误契约

- Main case：`the_develop_reads_the_protect_mask_and_never_blurs_past_a_missing_one`
- 当前 case：`develop_loads_lens_blur_protect_and_missing_protect_refuses_export`
- 状态：`rewritten`
- Gate：默认

有效 protect PNG 使远端 subject pixel 等于 plain，mask 外像素等于 unprotected blur；
missing protect 使 preview 完全 plain，export 返回具名 protect-mask 错误且不创建输出。
临时把 strict protect loader 强制为 non-strict 后 export 错误成功 `(64,32)`，case 红；
恢复后通过。

至此 `src/render/tests/lens_blur.rs` 的 9 个 main cases 全部为 `rewritten`，0 条 `open`。

## Render：local activity、HSL grey gate 与 curve endpoints

### Activity rule 与实际 render controls 一致

- Main cases：`engine_active_counts_local_clarity_dehaze_texture`、
  `engine_active_reads_the_renders_own_noise_gate`、
  `engine_active_counts_local_point_curves`
- 当前 cases：`local_effect_activity_tracks_controls_that_render_pixels`、
  `local_noise_reduction_is_active_only_above_its_render_gate`、
  `local_point_curves_make_a_mask_active_without_gating_other_edits`
- 状态：三条 `rewritten`
- Gate：默认

Public `engine_active` 对 bare adjustment 为 false，对 clarity/dehaze/texture/hue/sharpness
one-hot 为 true；local NR 在 .05 与 .10 gate 为 false、.15 为 true；main/red/green/blue
point curve one-hot 均为 true，清 curve 后 exposure 仍保持 active。临时删除两个 control
families或把 NR gate 改成“非零”时三条 case 分别红；恢复后通过。

### HSL 对 grey/near-grey 的 chroma gate

- Main cases：`hsl_neutral_is_identity_and_grey_is_untouched`、
  `hsl_does_not_blotch_a_near_grey_sky`
- 当前执行者：`a_neutral_recipe_preserves_the_delivered_pixels`、
  `strong_hsl_band_controls_leave_grey_pixels_unchanged`、
  `hsl_band_controls_do_not_blotch_a_near_grey_sky`
- 状态：两条 `rewritten`
- Gate：默认

neutral develop 的全图 channel delta `<=1`；全8-band Saturation/Luminance +100 对 exact grey
仍 `<=1` code；相反 Blue/Aqua luminance 对交替 faint-blue/faint-aqua sky 的 luma spread
`<10.2` codes。临时把 HSL chroma fade 固定为1后 grey 移动64 codes、sky spread升到
84.1，两个 case 均红；恢复后通过。

### Curve LUT 补缺省端点但保留显式端点

- Main case：`curve_lut_pins_missing_endpoints_but_keeps_explicit_ones`
- 当前 case：`a_single_midpoint_curve_keeps_the_neutral_endpoints_and_hits_its_point`
- 状态：`rewritten`
- Gate：默认

public LUT 对 single midpoint 固定0/1 endpoints并命中 click，64/224仍是 ramp；two inner
points 的32/224向端点继续上升；显式 `(0,40)` 保持 lifted black。临时禁用 endpoint
insertion 后首个 black pin 断言红；恢复后通过。

### Local hue 与 signed sharpness 的公开成片

- Main case：`local_hue_rotates_and_local_sharpness_signs_both_ways_inside_the_mask`
- 当前 cases：`local_hue_rotates_both_directions_without_leaking_outside_the_mask`、
  `local_sharpness_strengthens_and_softens_only_inside_the_mask`
- 状态：`rewritten`
- Gate：默认

公开 red frame 的 covered half 在 Hue +100 时 green 至少增加10 codes，−100时 blue至少
增加5，uncovered half逐像素不变。结构 fixture 的 covered edge energy 在 Sharpness
+100时增加>1%、−100时减少>1%，uncovered energy差<1。临时禁用 hue rotation 或把
sharpness取绝对值时两条 case 分别红；恢复后通过。

### Mask tint 的 activity、coverage 与公开 Oklab 模型

- Main cases：`a_mask_tint_is_inert_at_amount_zero_and_moves_only_what_the_mask_covers`、
  `the_mask_tint_is_an_oklab_chroma_shift_under_a_lightness_window`
- 当前 cases：`mask_tint_is_inert_at_zero_and_moves_only_covered_pixels`、
  `mask_tint_preserves_oklab_lightness_and_uses_a_midlight_window`、
  `mask_tint_follows_the_public_oklab_wheel`
- 状态：两条 `rewritten`
- Gate：默认

amount 0 的 adjustment public activity为false且 pixels逐位不变；amount 50为active，
covered grey向blue移动至少7 codes，zero-coverage side不变。只删除 `a*wgt` 后 case
仍绿，因为更早的 zero-coverage gate仍诚实执行；该存活尝试不算证据。再同时绕过
zero-coverage early-return后右侧变为 `[140,154,177]`，case 红；两处恢复。

测试侧使用公开标准 Oklab 公式读取公开交付 pixels，不调用 crate-private tint helpers：
三档 grey 的 L 变化 `<0.01`，midlight chroma shift 是 dark/highlight 的两倍以上；六个
measured hue nodes 的 shift angle 在目标6°内。临时把 lightness window 固定为1、额外
移动 Oklab L、或把 wheel旋转90°时三个断言族分别红；恢复后通过。

### Lightroom / Camera Raw tint external gate

- Main case：`the_mask_tint_reproduces_lightroom_s_own_tint_exports`
- 当前 case：`real_mask_tint_matches_lightroom_and_camera_raw_exports`
- 状态：`external-gate`
- 启用：`AUTOSHADE_FIT_CALIBRATION_DIR=/path/to/corpus cargo test --test render_behavior real_mask_tint_matches_lightroom_and_camera_raw_exports -- --ignored --exact`

gate 要求 `tint/` 下 flat、两档 Lightroom amount、Camera Raw none、六个 hue 与两档 amount
全部存在；每张图通过公开 develop 重渲染，保留 main 的 CIELAB ΔE floors/ceilings。缺
配置或任一文件直接失败。当前机器未配置 corpus，因此不宣称 gate 或 mutation 已绿。

至此 `src/render/tests/local_effects_and_hsl.rs` 的 15 个 main cases 已全部裁决：
14 条 `rewritten`、1 条 `external-gate`、0 条 `open`。

## Render：RAW 校准拒绝、CA 逐通道与共享映射

### 校准元数据在像素工作前被拒绝

- Main cases：`a_raw_without_a_colour_matrix_names_the_missing_matrix`、
  `singular_camera_matrix_is_refused_not_rendered_black`、
  `degenerate_matrix_row_is_disclosed_not_silently_unnormalised`、
  `zero_as_shot_neutral_becomes_an_infinite_coefficient_and_is_refused`
- 当前 cases（`tests/decode_behavior.rs`）：
  `a_wide_gamut_render_of_a_matrix_less_raw_refuses_and_names_the_matrix`、
  `a_singular_camera_matrix_is_refused_before_any_output_is_written`、
  `a_degenerate_camera_matrix_row_is_refused_by_name`、
  `a_zero_or_negative_as_shot_neutral_is_refused_by_name`、
  `a_corrupt_fourth_wb_coefficient_is_refused_and_a_valid_one_renders`、
  `a_raw_without_as_shot_neutral_renders_with_the_unknown_convention`
- 状态：四条 `rewritten`
- Gate：默认

`tests/support::synthetic_dng_with` 让 case 指定 D65 colour matrix、黑电平和 mosaic，
全部走真实 DNG 文件与公开 `render_to_file`/`render_to_image_in`。无矩阵 RAW 在 wide-gamut
下被拒并命名 matrix；两行相同的矩阵被拒并命名 determinant 与文件名，且不写输出；行和
为零的矩阵被拒并命名 degenerate row；零或负 AsShotNeutral 分量被拒并命名 AsShotNeutral；
零第四系数被拒并命名 fourth WB coefficient，合法第四系数与无 tag 的 unknown 约定都
正常渲染。分别让空矩阵回退 identity、移除 determinant / degenerate-row / AsShotNeutral /
第四系数检查时，五条 case 各自红（错误路径都渲染成功 `(16,8)`）；均已恢复。

main 直接向私有 helper 传 NaN 矩阵项或 `wb[1]` NaN 的断言无法通过 SRational 编码进
文件，不迁移；white-orthogonal 行的子断言依赖运行时 primaries 的精确 f32 值，经有理数
编码后不可复现，也不迁移。

### `to_u16` 饱和不是产品契约

Main case `nan_calibration_never_reaches_the_packer` 只断言私有 `to_u16` 把 NaN 量化为
黑、inf 饱和为白，作为“拒绝必须存在”的理由。该饱和行为本身不是任何用户可见契约；
真正的契约（校准损坏时在 packer 前拒绝）已由上列公开拒绝 case 执行。归为 `drop`。

### CA 逐通道移动，green 不动

- Main cases：`ca_moves_each_channel_by_its_own_knots_only`、
  `ca_never_moves_green_even_when_a_channel_overshoots`、`ca_zero_is_bit_identical_to_no_ca`
- 当前 cases：`profile_ca_moves_each_channel_by_its_own_knots_only`、
  `ca_never_moves_green_even_when_a_channel_overshoots`、
  `a_rest_manual_ca_pair_renders_the_profile_byte_for_byte`，加上已有
  `chromatic_aberration_alone_does_not_move_the_shared_mask_frame` 与
  `manual_ca_alone_marks_the_profile_ca_active`
- 状态：三条 `rewritten`
- Gate：默认

公开 `apply_lens_geometry` + `geometry_profile`：CA-only profile 下 green 逐字节不变，
red 在自身放大半径上采样（误差 ≤1 code），白帧边缘不出现未填充像素；distortion 开启时
带/不带 overshooting CA 的 green 逐字节相同而 red 移动；manual pair 为 0 时渲染与直接
使用 profile 逐字节相同。让三个通道都用 red 的 LUT 时前两条 case 的 green 断言红；强制
组合并给 fold 加 `1e-4` 偏移时第三条红。均已恢复。main 的 `Cow::Borrowed` 断言锁定
分配实现，归为不迁移；可观测契约是渲染逐字节相同。

### 非渲染 tier 不动任何像素

- Main case：`a_tier_that_renders_nothing_renders_nothing`
- 当前 case：`every_control_whose_tier_renders_nothing_moves_no_pixel`（`tests/properties.rs`）
- 状态：`rewritten`
- Gate：默认

从公开 `RECIPE_CONTROLS` 派生：每个 `!tier.renders()` 的控制经 serde 注入 probe 值后，
`develop_preview`、`geometry_profile` 与 `frame_and_finish` 三处都逐像素等于 neutral。
让 `passthrough` 进入 develop 时 sieve 报“moved a develop pixel”；把 `PassThrough.renders()`
改为 true 时 premise `probed >= 1` 红。均已恢复。main 的 `probed == 1` 放宽为 `>= 1`：
精确计数锁定注册表组成，非空才是 sieve 的前提。

### 共享坐标映射往返且不受 CA 影响

- Main case：`the_gui_map_is_the_renders_green_map`
- 当前 case：`the_shared_coordinate_map_round_trips_and_ignores_ca`（`tests/domain_behavior.rs`）
- 状态：`rewritten`
- Gate：默认

公开 `lens_geom_norm`/`lens_ungeom_norm` 在 distortion+CA 下往返误差 `<2e-3`；CA-only
profile 的正反映射都是 identity；distortion 下 CA 开/关的共享映射相同。把 CA 折进共享
映射后第三条断言红；已恢复。main 用私有 `profile_fill_scale`/`lens_geom_factor` 比较
GUI 因子与渲染 green 因子的断言，由上述公开的 CA 开/关等价替代。

### Sub-black 噪声进入 demosaic

- Main case：`the_black_is_subtracted_signed_through_the_demosaic`
- 当前 case：`sub_black_noise_reaches_the_demosaic_instead_of_being_clamped`
- 状态：`rewritten`
- Gate：默认

真实 DNG（黑电平 512）的 mosaic 在黑电平上下 ±40 交替，与“低于黑电平的 site 被 clamp
到黑电平”的同一 mosaic 通过公开 `render_to_image` 渲染，两者均值相差 >5%。把减法 clip
到 0 后两次渲染完全相等（4207.4 vs 4207.4），case 红；已恢复。

main 在私有线性 buffer 上断言“均值为零”。该量在 sRGB 编码后的公开输出上不可观测：
baseline 下 straddling 均值（4816）反而高于 clamped（4207），方向由 demosaic 与编码
决定。因此本 case 只断言“sub-black 数据进入 demosaic 而非被 clamp”这一敏感性，不断言
方向。首个 fixture 把 clamped 写成 +80 而非 +40，mutant 存活，已修正并记录。

至此 `src/render/tests/raw_matrix_and_ca.rs` 的 12 个 main cases 全部裁决：10 条
`rewritten`、1 条 `drop`、1 条此前已 `rewritten`，0 条 `open`。

## Render：brush group 的 turn、kernel、flow 与累积

### Turn 重写 dab stream 并按轴交换缩放半径

- Main cases：`a_quarter_turn_rewrites_the_dab_stream_and_rescales_its_radii`、
  `an_unturned_photo_keeps_every_dab_byte`、
  `a_turned_dab_lands_where_the_turned_radial_beside_it_does`、
  `a_turned_dab_is_still_a_circle_in_pixels`
- 当前 cases（`tests/render_behavior.rs`，同名）
- 状态：四条 `rewritten`
- Gate：默认

前三条只读公开 recipe 状态：Rotate90/180/270 重写 dab stream 并只在轴交换的 turn 上
缩放 `crs:Radius`，四次 turn 回到原值；Normal/Unknown 报告无移动且不动一个字节，无
frame 时 stream 不动而 crop 仍转；turned dab 在五种 orientation 下落在旁边 turned radial
的中心。第四条通过公开 `mask_coverage` 在 480×320 与转后的 320×480 上读 ±40px，dab
保持圆形且尺寸不变。把半径 scale 固定为 1 时第一、四条红；交换 dab 坐标轴时第一、三条
红；移除 identity early return 时第二条红。均已恢复。

### Develop 与 overlay 拿到同一张 raster

- Main case：`the_develop_hands_the_brush_arm_its_raster`
- 当前 case：同名
- 状态：`rewritten`
- Gate：默认

公开 `develop_preview` 让 dab 中心变暗、远角不动；`mask_coverage` 在中心显示覆盖、在
远角为 0。让 `apply_masks` 不给 brush arm 传 raster 时中心不再变暗，case 红；已恢复。

### Kernel 复现九档实测表

- Main case：`brush_kernel_reproduces_the_measured_nine_rungs`
- 当前 case：同名
- 状态：`rewritten`
- Gate：默认

公开 `mask_coverage` 在 240×160 的 1:1 raster 上逐 texel 读 99 格（9 hardness × 11 ρ），
每行用自己的 dab 半径让 texel 精确落在该 ρ 上（h=1 边缘斜率约 -10/unit ρ，半 texel 偏差
就会读成 0.03）。容差是报告自己的：单格 0.035、pooled rms 0.012；另验 core=1、ρ≥1 为 0、
在 h 上单调。翻转一个 cubic 系数时 case 红；已恢复。main 对私有 exponent 表的断言不复制。
首个 fixture 用固定半径，texel ρ 与表行差 0.003 导致 h=1 边缘格误判，已修正。

### Flow 律复现实测 deposit

- Main case：`brush_flow_law_matches_the_measured_deposit`
- 当前 case：同名
- 状态：`rewritten`
- Gate：默认

公开 `mask_coverage` 在 dab core（kernel=1）读出四点 deposit ladder，容差 0.0025 加
8-bit 半个量化步；D(1)=1、D(0)=0、越界 clamp；线性 rival 的 rms 至少是 odds 律的 10 倍。
把 odds 律换成线性时 case 红；已恢复。首个容差未包量化步，D(0.1) 差 0.0026 误判，已修正。

### Dabs 按 screen 累积

- Main case：`brush_dabs_accumulate_by_screen_not_sum_or_max`
- 当前 case：同名
- 状态：`rewritten`
- Gate：默认

两个重叠 dab 的中心 alpha 等于单 dab alpha 的 screen，与 sum-clamp 差 ≥0.05、与 max 差
≥0.15。把 screen 换成 max 时 case 红；已恢复。

### Support 边缘、像素圆形与 density

- Main case：`brush_raster_stamps_the_closed_form`
- 当前 case：`a_brush_dab_has_a_hard_support_edge_and_is_round_in_pixels`
- 状态：`rewritten`
- Gate：默认

公开 `mask_coverage`：texel 359 亮、360 为 0（support 恰在 ρ=1 结束）；交换偏移的两个
texel 相等（像素圆形）；density 0.7 把 alpha 缩到 0.7。texel 等于 closed form 的检查由
九档表 case 执行。

support 由四层共同执行：kernel 的 early return、kernel 的 `.max(0)`、raster 循环的
`rho2 >= 1` continue、行级 chord `half`。单层或三层放宽都不改输出（mutant 存活，已
记录）；只有四层一致延伸才让 texel 360 变为 33 并红。已全部恢复。

### 空组 inert，组自身 inversion 渲染

- Main cases：`a_brush_group_with_no_drawable_dab_is_inert`、
  `a_brush_groups_own_inversion_is_rendered`
- 当前 cases：同名
- 状态：两条 `rewritten`
- Gate：默认

state-only、零半径、零 flow、garbage、空 strokes 五种组的 `mask_coverage` 全 0，且 inverted
空组不让 `develop_preview` 改变远角；plain 与组 inverted 的覆盖在三点地和为 1。让 inverted
空组覆盖整帧时第一条红；忽略组 inversion 时第二条红。均已恢复。

### Raster 尺寸策略不在公开输出上

Main case `the_brush_raster_size_policy_is_bounded_three_ways` 断言私有纯函数的三个数值
上界（2048 edge、24M work、32 floor）。`mask_coverage` 返回参考图尺寸，raster cap 在公开
输出上不可观测；timing 或 memory gate 依赖机器且不确定。归为 `drop`。

至此 `src/render/tests/brush.rs` 的 12 个 main cases 全部裁决：11 条 `rewritten`、1 条
`drop`，0 条 `open`。

## Render：AI 蒙版、导出位深与 X-Trans 去马赛克

### 导出位深由选项决定

- Main case：`export_depth_follows_the_option_not_the_extension`
- 当前 case：`tests/render_behavior.rs`，同名
- 状态：`rewritten`
- Gate：默认

公开 `render_to_file` 对同一张 PNG 源，`.png` 与 `.tif` 各自的 8/16 位只跟随
`ExportOpts::eight_bit`。让两个编码器忽略该选项时 `d8.png` 读回 Rgb16，case 红；已恢复。

### 未解析的 AI 蒙版不覆盖整帧

- Main case：`an_unresolved_ai_mask_skips_its_adjustment_instead_of_covering_the_frame`
- 当前 case：`tests/render_behavior.rs`，同名
- 状态：`rewritten`
- Gate：默认

没有 alpha 的 AI 蒙版在两种 inversion 下 `mask_coverage` 全 0，渲染与中性帧逐字节相同；
补上 alpha 后覆盖整帧。把 `mask_weight` 的 `None => 0.0` 改成 `1.0` 时 case 仍绿，因为
`apply_masks` 与 `mask_coverage` 的 dead-raster 守卫先一步拦下；关掉这两道守卫时 case 在
`inverted=true` 处红。守卫才是这条行为的执行者，已恢复。

### Zone 的 Select Sky 载体与它替换的 Bitmap 渲染一致

- Main case：`a_zone_ai_mask_renders_exactly_like_the_bitmap_it_replaced`
- 当前 case：`tests/render_behavior.rs`，同名
- 状态：`rewritten`
- Gate：默认

sky 与 land 两个 zone、inverted 与否四种组合下，Select Sky 载体的渲染与同一张 alpha 的
`Bitmap` 逐字节相同，且与无蒙版渲染不同；arm 自身的 inversion 到达像素。让
`geometry_raster_path` 对 AiMask 返回 `None` 时 case 红；已恢复。

### 导入保留 authored inversion，原生编辑优先

- Main case：`ai_mask_import_preserves_authored_inversion_and_native_edits_win`
- 当前 case：`tests/render_behavior.rs`，同名
- 状态：`rewritten`
- Gate：默认

去掉 recipe payload 的 XMP 往返写出 `crs:MaskInverted`；原生改写该位后 `net_inverted`
跟随原生值，`mask_coverage` 恰在 net 为 inverted 时给出 alpha 的补集。让
`LocalAdjustment::net_inverted` 忽略几何自带的位时在 net 断言处红；让渲染器的 AI arm
不应用自身 inversion 时在 coverage 断言处红。均已恢复。

### 旋转移动 AI 点击并丢弃旧 alpha

- Main case：`turning_the_frame_moves_the_ai_click_and_invalidates_its_cached_alpha`
- 当前 case：`tests/render_behavior.rs`，同名
- 状态：`rewritten`
- Gate：默认

`orient_recipe_coords` Rotate90 后点击坐标移动，旧帧分割的 alpha 被清空。旋转时保留旧
alpha 时 case 红；已恢复。

### 旋转保留 zone 自有 alpha 并转动它

- Main case：`turning_the_frame_keeps_a_zone_masks_own_alpha_and_turns_it`
- 当前 case：`tests/render_behavior.rs`，同名
- 状态：`rewritten`
- Gate：默认

zone 蒙版在 `turnable_raster_paths_mut` 中列出自己的 alpha，转过四分之一圈后 alpha 仍在、
点击已移动。旋转时一律丢弃 alpha 时 case 红；已恢复。

### X-Trans tile 与 Bayer chroma 公理是依赖事实

`the_x_trans_tile_is_four_green_blocks_and_four_isolated_greens` 的每条断言都是 rawler
`CFA::new` 对 X-S10 pattern 字符串的解析结果（6×6 周期、8/20/8 颜色计数、四个 2×2 绿块）；
`the_bayer_chroma_axiom_fails_sixteen_times_per_x_trans_tile` 数的是 pattern 上的绿绿相邻对，
用来解释 rawler PPG 在 X-Trans 上丢色度。两条都不断言 AutoShade 的输出，归为 `drop`。
它们解释的产品后果由下面的公开渲染执行：把 X-Trans 路由回 rawler 去马赛克时，flat、
gradient、edge 三条渲染全红，并复现 R、B 通道整片为 0 的原始缺陷。

### 平坦、渐变与边缘的公开渲染

- Main cases：`the_cfa_geometry_demosaic_is_exact_on_flat_colour_at_every_phase`、
  `the_cfa_geometry_demosaic_is_exact_on_a_linear_gradient`、
  `out_of_frame_taps_fold_by_whole_cfa_repeats`、
  `only_a_non_two_by_two_rgb_cfa_takes_the_geometry_path`
- 当前 cases：`tests/decode_behavior.rs` 的
  `a_flat_x_trans_mosaic_renders_flat_at_every_cfa_phase`、
  `a_linear_gradient_on_x_trans_renders_without_tile_period_chroma`、
  `an_x_trans_edge_does_not_ring`、
  `a_four_colour_sensor_is_refused_by_name_and_renders_nothing`
- 状态：gradient、fold、dispatch 三条 `rewritten`；flat 一条 `open`
- Gate：默认

合成 X-Trans DNG 走公开 `render_to_image`。70×70（不是 6 的整数倍）的平坦图每个像素与
首像素相差不超过 2 码；线性渐变的每个内部像素与 sRGB 编码的真值相差不超过 60 码（实测
12）；硬边缘没有振铃。四色 DNG 被具名拒绝且不写输出。

逐条 mutation：平面拟合退化为均值时 gradient 在 121 码处红；边界折叠改为镜像时 edge 与
flat 红；按帧宽而非最大整周期折叠时 flat 在 10073 码处红；R/B tap 集对调时三条全红；
关闭分发时三条全红；四色分支不可达时拒绝文案变成通用句、case 红。均已恢复。

`every_cfa_tap_set_is_a_normalised_convex_combination` 归为 `drop`：tap 数量与 fallback
半径是私有布局；权重和不为 1 会缩放平坦色并由 flat 渲染执行，负 tap 会振铃并由 edge
渲染执行。

**未关闭的断言，以及它暴露的两个产品缺陷。** main 的 flat case 用私有调用传入自定义
ROI，保护“ROI 原点不在 tile 边界时保持真实相位”（X-S10 的 active area 从 y=5 开始）。
上一轮的结论是“公开路径无法构造这个状态”；这个结论是错的。造不出来的只是 rawler
writer 的默认约定，而现有 `synthetic_dng_with` 的 `active_area` 参数本来就能表达偏移
有效区。构造出来之后，测到两个真实缺陷：

1. **奇数高度帧的最后一行未归一化。** `develop_cfa_signed` 按两行一组
   （`par_chunks_exact_mut(width * 2)`）做黑/白电平归一化，奇数高度的最后一行留在原始
   counts，渲染成白行。72×77 的 X-Trans 平坦场实测：除最后一行外每行都在 2 码内，最后
   一行是 65535（33781 码偏差）；同一内容 72×78 完全平坦。
2. **非零 ActiveArea 原点让 CFA 相位被平移两次。** rawler 的 DNG reader 读到 ActiveArea
   时已经按原点平移过一次 CFAPattern（`decoders/dng.rs` 的 `get_cfa`），
   `demosaic_over_cfa_geometry` 又平移一次，相位因此差一个原点，画面呈 6 行周期的通道
   轮换。72×78、ActiveArea 从第 5 行开始的 X-Trans 平坦场实测 16443 码偏差；把第二次
   平移取消后为 0。两种 CFAPattern 约定（相对有效区、相对传感器原点）都错，所以这与
   规范细节无关：无论文件用哪一种，当前都渲染错。

两条都以显式 gate 落盘：`an_odd_height_cfa_frame_does_not_render_its_last_row_as_white`
和 `an_offset_active_area_does_not_shift_the_cfa_phase_twice`。它们在缺陷存在时红（实测
33781 / 16443 码），修好后去掉 `ignore` 就是回归。flat 这一行保持 `open`，理由从
“无法构造”改成“缺陷未修”。

`only_a_non_two_by_two_rgb_cfa_takes_the_geometry_path` 中“2×2 Bayer 留在 rawler 自己的
develop 上”不可公开观测（几何路径对 Bayer 的渲染结果相同），不迁移。

至此 `src/render/tests/ai_masks_and_cfa.rs` 的 13 个 main cases 裁决为：9 条 `rewritten`、
3 条 `drop`、1 条 `open`。

## Render：方向群与坐标孪生

`src/render/tests/orientation_and_shift.rs` 的前七条是方向代数：八种 EXIF 状态如何转动
像素、坐标如何跟随、群运算如何合成。main 里它们大多直接调用 `orient_f32`、`oriented`
（`pub(super)` / `pub(crate)`），这里全部改走公开入口：合成 DNG 带上 EXIF orientation，
经 `render_to_image` 出图，再用公开的 `orient_point`、`compose_orientation`、
`quarter_turns_between`、`orient_vector` 断言。

- `orient_f32_matches_the_display_orientation_semantics` → `rewritten`：
  `every_exif_orientation_lands_each_corner_where_its_definition_says`。四个角用四种
  相距很远的颜色，按 EXIF 定义手推落点表；`oriented` 的 Rotate90/Rotate270 对调即红。
- `orient_point_is_the_coordinate_twin_of_the_pixel_transform` → `rewritten`：
  `a_saved_point_lands_on_the_pixel_the_render_put_it_on`。16×12 的每个像素中心经
  `orient_point` 必须落在公开渲染把它放到的那个像素上；对调 `oriented` 或
  `orient_point` 的 Rotate90 臂即红。
- `compose_orientation_is_the_composition_of_the_two_coordinate_maps` → `rewritten`：
  `a_user_turn_composes_after_the_exif_state_on_the_same_points`。9 状态 × 4 个
  四分之一圈 × 4 个探针点（含画外点）上的合成律；`compose_two` 的交叉臂对调即红。
- `quarter_turns_between_is_the_inverse_of_compose_orientation` → `rewritten`：
  `quarter_turns_between_answers_exactly_when_a_turn_can_reach_the_target`。8×8 表上
  “有解”当且仅当某个四分之一圈能到达，32 条可达，EXIF 8 对声明 1 是一圈；搜索范围
  改成 `0..3` 即红。
- `a_quarter_turn_on_any_exif_state_transposes_the_dims_iff_it_transposes_the_pixels`
  → `rewritten`：`a_transposing_exif_state_swaps_the_rendered_dimensions` 加角点测试。
  把 Rotate180 改成 rotate90 时两条都红。
- `orient_point_round_trips_through_its_inverse` → `rewritten`：
  `every_orientation_is_undone_by_its_inverse_point_map`。
- `orient_vector_is_the_linear_part_of_orient_point` → `rewritten`：
  `orient_vector_is_the_displacement_orient_point_produces`。把 Transpose 的向量答案
  改成 `(dx, dy)` 即红。

七条 mutation 全部实测后恢复，`src/` 无 diff。

余下九条是配方迁移与位移，同样只走公开入口：

- `rotated_radial_mask_covers_the_rotated_pixels` → `rewritten`：
  `a_turned_radial_mask_covers_exactly_the_turned_pixels`。201×201 上比较公开
  `mask_coverage`：转动后的径向在 `orient_point(o, p)` 处的覆盖等于原径向在 p 处的覆盖。
  去掉镜像的角符号反转即红。
- `the_engine_renders_the_colour_field_after_the_masks_it_reads` → `rewritten`：
  `a_colour_field_reads_the_luma_the_masks_produced`。遮罩把右半压进暗 bin，双 bin 场在
  暗 bin 上 +1 EV，因此右半必须比“只有遮罩”更亮；把场挪到 `apply_masks` 之前即红。
  私有 `apply_colour_field` 不作为 oracle 复制。
- `a_quarter_turn_transposes_the_colour_field_and_comes_back` → `rewritten`：
  `a_turned_colour_field_transposes_its_cells_and_comes_back`。不交换轴长即红。
- `orient_recipe_coords_moves_geometry_and_round_trips` → `rewritten`：拆成三条——
  `a_normal_photo_keeps_every_recipe_coordinate`（删掉 Normal 早退即红）、
  `a_quarter_turn_moves_the_crop_to_the_hand_derived_rectangle`（crop 的 min/max 对调
  即红）、`a_quarter_turn_and_its_inverse_restore_the_recipe`（Linear 臂强制 Rotate90
  即红）。
- `the_straightened_frame_turns_with_the_photo` → `rewritten`：
  `the_straightened_frame_is_symmetric_under_a_dimension_swap`。把 thin 分支收成单臂即红。
- `the_straighten_angle_reverses_only_under_a_mirror` → `rewritten`：
  `only_a_mirror_reverses_the_straighten_angle`。删掉镜像取负即红。
- `raster_masks_are_left_for_their_owner_to_rewrite` → `rewritten`：
  `a_raster_mask_path_survives_turns_and_translations`。把 Bitmap 算进可转动坐标即红。
- `shift_recipe_coords_moves_every_carrier_and_round_trips` → `rewritten`：拆成三条——
  `a_translation_moves_every_coordinate_carrier_and_keeps_every_length`（top 用 du 平移
  即红）、`a_translation_moves_brush_dabs_and_resamples_the_colour_field`（跳过 brush
  重写即红）、`a_translation_round_trips_on_lightrooms_decimal_grid`（range 点只在正向
  平移即红）。
- `a_raster_shift_reads_the_picture_where_it_came_from` → `rewritten`：
  `a_raster_shift_reads_the_picture_where_it_came_from`。整数平移、边缘延续、半像素
  混合与零平移恒等四条。

至此 `src/render/tests/orientation_and_shift.rs` 的 16 个 main cases 全部裁决：16 条
`rewritten`，0 条 `open`。`tests/orientation_behavior.rs` 共 20 条公开行为测试。

## Render：径向、位图蒙版与光栅工具

`src/render/tests/radial_and_bitmap_masks.rs` 的 18 条里，2 条此前已改写；本轮把余下 16 条
全部裁决（14 `rewritten`、2 `drop`），落到 `tests/mask_behavior.rs` 的 14 条公开测试。

- `bitmap_masks_gate_by_the_raster_and_fail_inert` → `rewritten`：白半边亮、黑半边不动；
  丢文件时预览臂保持原样（导出臂则拒绝，见下）。把 Bitmap 覆盖改成恒为 1 即红。
- `the_pure_pixel_preview_arm_states_that_it_has_no_photograph` → `rewritten`：公开
  `develop_preview_with` + `Collector`，死光栅只披露一行，subject 是 `PixelOnly`，
  渲染文本不带归属。把该臂绑到 `Subject::Run` 即红。
- `the_radial_falloff_reproduces_the_measured_alpha_table` → `rewritten`：通过公开
  `mask_coverage` 读 187 个已发表 α(ρ) 值；501×501 帧按“一个 0.05 步长 = 8 像素”对齐，
  实测最大偏差 0.0023，门限 0.003。羽化梯子整体挪一档即红。
- `the_radial_falloff_table_is_the_generated_artefact` → `drop`：对私有常量做 FNV 摘要，
  钉的是实现产物的字节，值等价的重新生成也会红；它守护的产品主张由上面那条执行。
- `the_radial_falloff_beats_the_refuted_ramp_on_every_feather` → `drop`：比较对象是已经
  不在产品里的旧定律，保留等于在测试里重写它；剩余主张由 α 剖面测试执行。
- `radial_feather_zero_is_an_exact_hard_edge` → `rewritten`：边界落在像素中心，中心满、
  边界 0，相邻极小羽化相差不超过 5 码。让 f=0 读表即红。
- `the_radial_falloff_holds_its_structural_invariants` → `rewritten`：中心恒满、支撑在
  d≈1.9 与帧边前耗尽、沿 ρ 不回升、椭圆内部羽化单调。把表索引下限改成 0.5 即红。
- `the_radial_polarity_truth_table_is_closed_on_all_four_cells` → `rewritten`：四格
  (flipped, inverted) 的明暗方向。去掉径向自身的反转即红。
- `radial_roundness_is_a_documented_no_op` → `rewritten`：六个 roundness 值下覆盖逐字节
  相同。让 roundness 缩放椭圆即红。
- `mask_components_compose_add_subtract_intersect` → `rewritten`：Add 是并集屏、
  Subtract 挖、Intersect 取交（2 码内），且分量顺序是语义。Add 换成 max 即红；三种模式
  全按 max 折叠时顺序测试红。
- `an_inverted_component_without_its_raster_covers_nothing` 与
  `a_missing_component_raster_makes_the_whole_adjustment_inert` → `rewritten`：公开路径
  上丢一个分量光栅就是“不出片”——渲染按名字拒绝、覆盖全 0、导出不写文件。关掉严格拒绝
  即红。
- `morph_mask_grows_and_shrinks_by_the_given_radius` → `rewritten`：半径固定为 1 即红。
- `refine_mask_guided_snaps_a_soft_boundary_onto_the_guide_edge` → `rewritten`：把 eps
  强制成 1e6（退化成方框模糊）即红。
- `dead_bitmap_rasters_reports_only_unloadable_geometries` → `rewritten`：把所有光栅都
  报成死即红。
- `open_mask_bounded_refuses_oversized_headers` → `rewritten`：关掉尺寸门禁即红。

至此该文件 18 个 main cases 全部裁决：16 条 `rewritten`、2 条 `drop`、0 条 `open`。

## Render：覆盖、斜坡与封顶渲染

`src/render/tests/coverage_and_ramps.rs` 的 17 条 open 全部裁决（9 `rewritten`、8 `drop`），
落到 `tests/coverage_behavior.rs` 的 7 条公开测试。

- `mask_coverage_reports_the_engine_weight` → `rewritten`：公开覆盖图钉住 0 / 122 / 254
  三行、amount 减半、反转与亮度 Range 门。把覆盖量化从 255 改成 200 即红。
- `angled_linear_mask_matches_the_pixel_metric_closed_form` → `rewritten`：公开覆盖图与
  像素度量闭式解（字面 warped smoothstep）在 2 码内一致，并断言两种度量确实在某处分歧；
  退回归一化度量即红。
- `linear_coverage_eased_is_c1_at_both_ends` 与 `shipped_linear_ramp_is_eased_end_to_end`
  → `rewritten`：`a_linear_mask_is_eased_and_monotone_from_end_to_end`。公开覆盖图单调、
  两端平坦、端点为 0/1。把 measured 斜坡换成线性即红。
- `linear_mask_renders_the_eased_ramp` 与 `shipped_linear_falloff_is_eased` 的行为半
  → `rewritten`：`a_linear_mask_follows_the_measured_ramp_code_for_code`。逐行与字面
  Hermite smoothstep 比，200 行内偏差不超过 1 码；私有常量身份断言不迁移。
- `a_shaped_gradient_reads_its_own_falloff_along_the_handles` 与
  `probe_fixture_round_trips_through_xmp` → `rewritten`：公开覆盖图读表并在样本间插值，
  几何经 XMP 往返且越界项被夹到 0..1。忽略表即红。
- `gui_coverage_overlay_matches_an_angled_linear_render_weight` → `rewritten`：
  `the_coverage_overlay_agrees_with_the_rendered_angled_weight`。97% 的“有覆盖”像素确实
  被渲染压暗，97% 的“无覆盖”像素确实没被压暗。
- `downscale_f32_is_an_unbiased_average` → `rewritten`：
  `a_capped_render_keeps_the_frames_level`。公开 `render_to_image_in(max_edge)` 的均值
  与全尺寸渲染相差不超过 1.5 码；给降采样加 0.02 偏置即红。逐点采样那一半没有公开执行者
  （u8 thumbnail 走 image crate 自己的实现，f32 降采样器是内部的），已在记录里注明。
- 八条 `drop`：61 MP 峰值探针（断言 `Vec::capacity`，非内存预算）、缩略图与方向的交换律
  （比较两段内部调用顺序）、`linear_coverage_clamped`（内部枚举对拍内联表达式）、
  `linear_coverage_profiles_agree_at_the_handles`（内部枚举在端点相等）、
  `linear_ramp_has_a_single_definition`（`include_str!` 读源码数调用点，政策明令禁止）、
  radial 与 bitmap 的“与 clamped 基线逐字节相同”（用私有 `mask_weight` 重新推导同一个
  函数，是自洽钉而非产品主张）。每一条的剩余产品主张都由上面某条公开测试执行。

至此该文件 18 个 main cases 全部裁决：9 条 `rewritten`、8 条 `drop`、0 条 `open`。

## Render：裁剪、导出原子性与色调（第一批）

`src/render/tests/tone_and_colour.rs` 共 21 条，其中 4 条此前已改写。本轮先关 7 条，
落到 `tests/tone_behavior.rs`：

- `the_crop_rectangle_is_one_rule_for_both_source_paths` → `rewritten`：公开
  `render_to_file` 走 baked 路径，100×50 的源裁出 50×40、原点 (20,5)；缺失与越界裁剪
  保持整帧。把宽高的来源对调即红。**退化裁剪那一臂是多重守卫共同决定的**（recipe 夹取、
  `apply_crop` 的零尺寸守卫、image 自身边界），单层 mutant 翻不动它，已如实记录。
- `export_publishes_atomically_and_leaves_no_staging_file` → `rewritten`：成功、重导出
  都不留 `.tmp.` 残留；未知扩展名失败时旧文件逐字节不变；目标是目录时发布失败也不留暂存。
  失败后清理那一臂在 macOS 上没被杀死（`durable_replace` 自己会删暂存），记录而非声称。
- `straighten_survives_a_zero_size_frame` 与 `develop_survives_a_zero_size_frame`
  → `rewritten`：公开 `rotate_straighten` 与 `develop_preview` 在 0×0 帧上返回 0×0。
  删掉零尺寸守卫即红。
- `grading_blending_controls_overlap_not_amplitude` → `rewritten`：blending 0 仍然上色、
  100 不碰中间调、深阴影在 0/50/100 下一致。把区域权重乘上 blending/50 即红。
- `duplicate_curve_points_do_not_cliff` → `rewritten`：256 级渐变上重复控制点保留先到者，
  下一个码值不出现断崖。改成后到者获胜即红。
- `white_point_is_invariant_to_highlights_and_bright_stays_bright` → `rewritten`：白点在
  highlights −100..100 下保持 255（2 码内）。把 tone LUT 整体乘 0.98 即红。

余下 10 条（掩膜族采样、tempered recipe、参数曲线、校准原色、黑白、点色吸管、区间绑定、
tone LUT 单调、强高光保饱和、点曲线单一法则）留待下一批。

### 第二批：过曝配方、单调性与点曲线

- `tempered_recipe_renders_foam_light_and_water_saturated` → `rewritten`：
  `a_tempered_recipe_keeps_foam_light_and_water_turquoise`。公开 `develop_preview` 上，
  泡沫保持 0.80 以上亮度、水保持绿蓝高于红。tone LUT 乘 0.7 即红。
- `tone_lut_is_monotonic_and_keeps_midtone_separation` → `rewritten`：
  `an_overcooked_tone_curve_stays_monotone_and_keeps_the_midtones_apart`。256 级斜坡上
  响应不反转、0.50 与 0.66 相隔 12 码以上、中间调不塌进阴影。同一个 LUT 乘 0.7 的
  mutant 即红。
- `aggressive_highlights_keep_saturated_water_from_greying` → `rewritten`：
  `aggressive_highlights_do_not_grey_saturated_water`。饱和青色在过曝配方下绿蓝仍高出
  红 60 码，且保留至少 60% 的未处理通道跨度。把 tone 改成逐通道应用即红（跨度 71 对
  145）。
- `a_point_curve_is_one_law_whatever_profile_the_recipe_names` → `rewritten`：
  `a_red_point_curve_moves_red_only_and_naming_a_profile_changes_nothing`。红曲线只抬红
  （绿蓝 1 码内），且命名相机 profile 不改变任何像素。把红曲线串到绿通道即红。

至此 `tone_and_colour.rs` 的 21 条中已裁决 11 条，剩 6 条待做：掩膜族采样、参数曲线、
校准原色、黑白混合、点色吸管、区间绑定。

### 第三批：采样中心、参数曲线与滑杆约束

- `every_mask_family_samples_at_pixel_centres` → `rewritten`：公开 `mask_coverage` 上
  径向只覆盖居中的 2×2 且没有半透明 texel，线性斜坡读出 0/52/178/255，2×1 位图两端对称，
  笔刷 dab 镜像且中心由两个 texel 共享。把 `MASK_SAMPLE_CENTRE` 改成 0 即红。
- `the_parametric_curve_moves_its_own_region_and_stays_monotone` → `rewritten`：公开
  `develop_preview` 的 256 级斜坡上，只动 split 不改变任何色调，每个区域滑杆只推动自己
  那段（≥5 码）且远端变化 ≤3 码，十六种正负组合下响应都不反转。把区域索引反转即红。
- `a_slider_that_binds_an_interval_no_longer_drags_the_innocent_ones` → `rewritten`：
  whites −100 时 shadows +50 仍把暗端抬高 10 码以上。把逐滑杆 λ 换成单一 λ（历史缺陷）
  即红。

至此 `tone_and_colour.rs` 的 21 条中已裁决 14 条，剩 3 条：校准原色、黑白混合、点色吸管。

### 第四批：校准、黑白与吸管

- `calibration_turns_its_own_primary_and_keeps_grey_grey` → `rewritten`：公开
  `develop_preview` 上灰阶在所有原色滑杆两端保持中性；红 + 转向黄、红 − 转向洋红、
  绿 + 转向青、蓝 + 转向洋红；红饱和度加彩度；阴影着色把暗灰染洋红而亮灰不动；
  全零时整段不跑。把色相转角取反即红。
- `black_and_white_mixes_by_band_and_still_takes_toning` → `rewritten`：每像素变灰、
  灰保持亮度、红带只提亮红像素、彩色混色器与饱和度在黑白下不动作、没有黑白开关的混色器
  不算处理，而色彩分级与红通道曲线仍能给灰上色。让混色器脱离黑白开关生效即红。
- `the_point_color_eyedropper_samples_the_frame_the_point_colours_see` → `rewritten`：
  公开 `point_color_sampling_recipe` + `point_color_at`，下游的分级/饱和/清晰度/纹理
  不改变取到的色板，上游的曝光与 HSL 会。让采样配方保留饱和度即红。

至此 `src/render/tests/tone_and_colour.rs` 的 21 个 main cases 全部裁决：17 条
`rewritten`、4 条此前已改写，0 条 `open`。

## Render：白平衡与温度（第一批）

`local_wb_and_colour_management.rs` 共 21 条，其中 2 条此前已改写。本轮先关 6 条：

- `kelvin_to_rgb_warm_is_redder_than_cool` 与 `wb_warmer_target_boosts_red_cuts_blue`
  → `rewritten`（合并为一条公开主张）：`a_warmer_temperature_target_renders_redder_than_a_cooler_one`。
  公开 `develop_preview` 上 7000 K 比 4000 K 更红更少蓝，5500 K 对中性灰是恒等。把
  `wb_gains` 的锚点与目标对调即红。
- `wb_eyedropper_neutralizes_a_synthetic_cast` → `rewritten`：
  `the_white_balance_eyedropper_neutralises_a_cast`。公开 `solve_wb_from_neutral` 解出的
  组合把错误白平衡造成的偏色拉回到 6 码内，中性解回自己的锚点。求解器退化为直接返回锚点
  即红。
- `stamped_as_shot_anchor_moves_only_kelvin_edits` → `rewritten`：
  `a_stamped_as_shot_anchor_only_moves_kelvin_edits`。只调 tint 时有无 `as_shot_k` 渲染
  相同；目标等于 as-shot 时是真恒等。让 tint 路径回落到 5500 锚点即红。
- 两条 `drop`：
  `the_6600k_branch_seam_is_continuous_and_carries_a_temperature_signal`（接缝跳变是
  绿色的 1.3%，死区里红蓝都贴 255，8 位预览分辨不出来——实测把红压过整个死区，公开渲染
  不变）；`as_shot_math_lands_on_canonical_illuminants`（规范光源映射是私有
  `wb_to_kelvin_tint`，把 McCamy 平移 800 K 或把答案乘 0.9，合成 DNG 上的公开
  `as_shot_wb` 都不变，说明它不是这条公开答案的执行者；该行为由真实语料的 as-shot gate
  与渲染层的温度测试覆盖）。

余下 15 条（局部降噪、亮度/颜色 Range、局部温度、色增益 LUT、整帧局部 WB、三种格式的
sRGB 标记、色域变换、广色域开发、Adobe TRC、广色域 profile 内嵌、暗角增益、导出缩放与
锐化、按尺寸导出、开发半径按比例）留待下一批。

### 第二批：局部处理与暗角

- `local_noise_reduction_smooths_only_inside_the_mask` → `rewritten`：公开
  `develop_preview` 上被遮罩的一半失去起伏，未遮罩的一半与无遮罩渲染逐字节相同。
  让局部降噪无视权重即红。
- `luminance_range_mask_gates_by_pixel_brightness` → `rewritten`：暗块与对照逐字节相同、
  亮块压暗 20 码以上、斜坡中点只动一部分。让 `range_weight` 恒为 1 即红。
- `color_range_mask_selects_chroma_not_brightness` → `rewritten`：橙色键控把橙去饱和，
  蓝色与灰色逐字节不动。同一个 `range_weight` mutant 即红。
- `full_frame_local_wb_matches_the_global_wb_stage` → `rewritten`：满权重局部温度/色调与
  全局绝对色温渲染相差不超过 3 码。把局部温度符号取反即红。
- `vignette_gain_is_radial_and_linear_light` → `rewritten`：正暗角不碰中心、角落亮 20 码
  以上、中间半径居中。把暗角退化成均匀增益即红。
- `colour_gain_lut_matches_the_exact_linear_light_formula` → `drop`：它拿私有色增益 LUT
  和精确传递函数比到 1.5e-5，是优化保真度；它保护的产品主张（满帧局部 WB 落在全局
  舞台上）由上面那条 3 码门限的测试执行。

至此该文件 21 条中已裁决 12 条，剩 9 条：三种格式的 sRGB 标记、色域变换、广色域开发
（四条）、导出缩放与锐化、按尺寸导出、开发半径按比例。

### 第三批：ICC 标记、色域变换与导出选项

- `exports_are_tagged_srgb_in_all_three_formats` → `rewritten`：公开 `render_to_file`
  产出的 jpg/png/tif 各自带 ICC 标记，且嵌入的确是 sRGB（PNG 解码 iCCP 后比对，JPEG/TIFF
  在原始字节里找描述串）。让 `tag_icc` 直接返回即红。
- `gamut_transform_is_colorimetric_not_a_tag_swap` → `rewritten`：公开
  `convert_export_color_space` 上灰保持中性（P3 保亮度、AdobeRGB 编码更暗）、sRGB 红落进
  P3 内部而在 AdobeRGB 里仍是缩放过的纯红、绿蓝在各空间都保持主导、sRGB 是恒等。把 P3
  的绿蓝原色对调即红。
- `export_opts_resize_sharpen_quality` → `rewritten`：公开 `render_to_file` + `ExportOpts`
  上长边 50 把 200×100 变成 50×25 且落盘一致、超过源尺寸不放大、q30 比 q95 小、输出锐化
  抬高每个通道的边缘能量。忽略 long_edge 与锐化阶段即红。

至此该文件 21 条中已裁决 15 条，剩 6 条：广色域开发（四条）、按尺寸导出、开发半径按比例。

### 第四批：广色域 profile、按尺寸导出与开发半径

- `exports_embed_the_selected_wide_gamut_profile` → `rewritten`：公开 `render_to_file`
  配 `ExportOpts.color_space`，jpg/png/tif 都带 ICC 标记，PNG 的 profile 描述在 DisplayP3
  下是 `sP3`、AdobeRGB 下是 `ADBE`。把两个广色域都写成 sRGB profile 即红。
- `export_at_size_is_exactly_a_downscale_of_the_full_render` → `rewritten`：公开
  `render_to_file` 上 800×600、锐化 60 / 清晰度 40 / 纹理 50 的夹具，长边 400 与 200 的
  输出等于全尺寸渲染的 Lanczos3 缩放（2 码内）。把导出滤波换成 Triangle 即红。
- `the_develop_radius_is_a_fraction_of_the_frame_not_a_pixel_count` → `rewritten`：
  公开 `develop_preview` 在 1600×1200 与 800×600 上，清晰度光环宽度接近 2:1，且落在
  “短边 2% 的三次盒式可达距离”的 60%–100% 区间。把半径固定成 24 px 即红。
- `adobe_trc_transcode_matches_the_conversion_path_on_neutrals` → `drop`：在灰上比较两条
  内部 Adobe 路径（矩阵在灰上是恒等，只剩 TRC）；该产品主张由
  `the_gamut_transform_is_colorimetric_not_a_tag_swap` 的灰断言执行。
- `wide_develop_calibration_agrees_with_the_export_matrix` 与
  `wide_develop_keeps_out_of_srgb_camera_colors_and_neutral_parity` → 保持 `open`：
  两条的公开执行者都需要一个“原生空间为 sRGB / P3”的合成相机 DNG。夹具能写
  ColorMatrix1，但期望值会由测试自己正在检查的那个矩阵逆生成，等于自证；执行者尚未
  建立。导出侧的颜色主张已由色域变换与广色域 profile 两条覆盖。

至此该文件 21 条中：17 条 `rewritten`（含此前 2 条）、2 条 `drop`、2 条 `open`。

## Render：去雾（第一批）

`dehaze_texture_clarity.rs` 共 22 条，其中 3 条此前已改写。本轮先关 7 条：

- `dehaze_zero_is_exact_identity` → `rewritten`：公开 `develop_preview` 下 dehaze 0 与中性
  配方逐字节相同。模型对滑杆是线性的，零处恒等是结构性的，单层 mutant 翻不动——记录为
  多重决定，而不是声称已杀。
- `dehaze_protects_bright_sky_channel_order` → `rewritten`：亮淡蓝天空在 +75 下通道顺序
  不变、不爆白、位移小于 38 码。把气光权重强制成 1 即红。
- `dehaze_negative_adds_a_veil_without_clipping` → `rewritten`：−50 下黑点抬升、斜坡单调
  且保留跨度、不裁切、彩色帧失去彩度。把强度夹到非负即红。
- `dehaze_is_gentle_on_a_clean_image` → `rewritten`：干净饱和中间调在 +50 下位移小于
  13 码。同一个气光权重 mutant 即红。
- `dehaze_airlight_does_not_phase_lock_to_any_small_period` → `rewritten`：1024×512 的
  列条纹与棋盘格上，一像素平移后同一输入映射到同一输出。恢复平坦 `step_by` 采样即红。
- 两条 `drop`：`box_blur_preserves_uniform_plane`（任何归一化模糊都满足，翻不动）；
  `dehaze_split_is_bit_identical_to_the_pre_split_golden`（f32 帧的 FNV 哈希，且按平台
  gate——实现钉，不是产品行为）。

余下 12 条（预览 WB、镜面高光诊断、S 曲线、四区色调、掩膜与全局的清晰度/纹理等价、
纹理负向锚点与高频架、纹理 sigma 随短边、掩膜曲线等价、纹理光环窄于清晰度）留待下一批。

### 第二批：掩膜与全局的等价

- `mask_clarity_at_full_coverage_equals_global_clarity` → `rewritten`：
  `a_full_coverage_mask_equals_the_global_clarity`。公开 `develop_preview` 上退化的 Linear
  掩膜（zero == full）在 amount 1 下与全局 clarity 50 逐字节相同，且全局阶段确实移动了
  画面。把局部清晰度半径翻倍即红。
- `mask_texture_at_full_coverage_equals_the_unweighted_operator` 与
  `global_texture_at_full_coverage_equals_the_masked_operator` → `rewritten`：
  `a_full_coverage_mask_equals_the_global_texture`。同一主张从两端读：满覆盖掩膜的
  texture 50 与全局 texture 50 逐字节相同。把局部纹理强度乘 0.9 即红。
- `mask_negative_texture_at_full_coverage_is_the_global_one_bit_for_bit` → `rewritten`：
  `a_full_coverage_mask_equals_the_global_negative_texture`。细条纹夹具上 texture −100
  同样逐字节相同。同一个强度 mutant 即红。

余下 8 条（预览 WB、镜面高光诊断、S 曲线、四区色调、纹理负向锚点与高频架、纹理 sigma
随短边、掩膜曲线等价、纹理光环窄于清晰度）留待下一批。

### 第三批：S 曲线、四区与光环宽度

- `scurve_contrast_pins_ends_and_steepens_midtones` → `rewritten`：
  `positive_contrast_pins_the_ends_and_steepens_the_midtones`。公开 `develop_preview` 在
  256 级斜坡、对比度 80 下：两端钉住、暗部四分之一下压 4 码以上、亮部四分之一上抬、
  曲线单调。去掉趾部瓣（不再是 S 形）即红。
- `region_tones_target_four_different_zones` → `rewritten`：
  `each_region_slider_owns_its_own_tonal_zone`。高光与阴影不碰中间调（3 码内），
  四个滑杆各自抬起自己的区间（5 码以上），且高光集中在白点之下、whites 集中在白点上。
  把高光区间下探到 0.40 即红。
- `texture_halo_is_narrower_than_clarity_halo` 与
  `mask_texture_halo_is_narrower_than_mask_clarity_halo` → `rewritten`：128×64 阶跃上
  纹理光环至少比清晰度窄一半（全局与满覆盖掩膜各一条）。把纹理半径换成清晰度半径即红。

余下 4 条：预览 WB、镜面高光诊断、纹理负向锚点与高频架、纹理 sigma 随短边。

### 第四批：预览白平衡、镜面高光与纹理半径

- `preview_wb_is_live_and_matches_the_shared_stage` → `rewritten`：
  `the_preview_runs_the_same_white_balance_stage_as_the_export`。公开 `develop_preview`
  与公开 `render_to_file` 在同一张图上逐字节相同（暖色温与只调 tint 各一次），且各自
  倾向正确。让预览跳过 WB 阶段即红。
- `specular_white_handling_diagnosis` → `rewritten`：
  `a_blue_luminance_push_leaves_near_white_foam_bright`。中性配方保住白色；蓝带亮度
  −60 下近白泡沫仍在 0.80 亮度以上，而鲜艳蓝仍被压暗到自身 90% 以下。把彩度门收成 0
  即红。原 case 的 eprintln 诊断不迁移，断言全部保留。
- `texture_sigmas_track_the_render_rasters_short_edge_and_clamp_sub_pixel_arms` →
  `rewritten`：`the_texture_radius_tracks_the_frames_short_edge`。公开
  `develop_preview` 在 3200×2400 与 1600×1200 上纹理光环宽度接近 2:1。把纹理半径固定成
  4 px 即红；子像素夹取那一臂由小夹具撞到的 2 px 下限覆盖。

余下 2 条：纹理负向的 45 个锚点、负向纹理是单调高频架。

### 第五批：负向纹理的高频架

- `texture_negative_is_a_monotone_high_shelf_not_a_notch_and_not_a_blur` → `rewritten`：
  `negative_texture_is_a_monotone_high_shelf`。公开 `develop_preview` 在 1024×1024 的
  条纹画面上、texture −100 时：传递随图案变细不回升，256 px 图案保留 0.98 以上，
  最细图案损失可见对比度但**不被抹平**（0.5–0.90）。把该分支换成粗半径的普通 unsharp
  （R28 之前的算子）即在下界处红。
- `texture_negative_hits_the_forty_five_lightroom_anchors` → `drop`：拿私有双尺度核与闭式
  解在 45 个 (周期, 强度) 锚点上比到 0.02、并要求网格紧到 0.006——这是对私有核与私有锚点
  表的测量保真度钉。产品主张（单调高频架、不抹平细节端）由上面那条执行。

至此 `src/render/tests/dehaze_texture_clarity.rs` 的 22 个 main cases 全部裁决：
19 条 `rewritten`（含此前 3 条）、3 条 `drop`、0 条 `open`。

## Render：镜头几何（第一批）

`geometry_and_lens.rs` 共 23 条，其中 3 条此前已改写。本轮先关 2 条：

- `apply_lens_distortion_fills_the_frame_and_moves_content_radially` → `rewritten`：
  `lens_distortion_fills_the_frame_and_moves_content_radially`。公开
  `apply_lens_distortion` 上：0 是恒等、尺寸不变、两个方向都不留未采样像素、正中点是
  不动点、+100 桶形把圆点推离原位。把 amount 取反即在前两组断言处红。**符号方向本身**
  在这个半径上分辨不出来（两个方向都把圆点留在左侧），已记录为未证明而非声称已杀。
- `distortion_maps_are_inverse_and_directionally_correct` → `drop`：断言的是私有
  `distort_norm`/`undistort_norm` 的往返与径向采样比。公开图像 warp 的身份、填充、
  不动点与位移由上面那条覆盖；往返恒等是那两张坐标映射的性质，不是交付图像的契约。

余下 18 条（view/original 映射、profile 强度缩放、两路蒙版 warp 一致与往返、D2 相机
模型的多条几何、掩膜坐标系与预览覆盖、几何阶段与蒙版链的顺序、暗角强度）留待下一批。

### 第二批：掩膜随几何移动

- `the_engine_evaluates_masks_before_the_geometry_stage` → `rewritten`：
  `a_mask_stays_on_the_photograph_under_lens_geometry`。公开 `render_to_file` 上，桶形
  profile 让画面里的亮标记移动一像素以上，而暗区（径向蒙版）以同一位移移动，两者相差
  3 码以内——蒙版跟着照片走。把 `lr_mask_warp_norm` 或 `MaskUnwarp::engine_at` 变成恒等
  都没能让它变红，说明 warp 不止一层在起作用；记录为多重决定，而不是声称已杀。

余下 17 条留待下一批。

### 第三批：几何下的覆盖一致与 profile 强度

- `the_gui_coverage_overlay_matches_what_the_render_applies` → `rewritten`：
  `the_coverage_overlay_matches_what_the_render_applies_under_geometry`。公开
  `mask_coverage`（`MaskFrame::downstream`）经公开 `apply_lens_geometry` 后，与同样 warp
  的公开 `develop_preview` 对比：97% 声称覆盖的像素确实被压暗，97% 声称未覆盖的确实没被
  压暗。把 unwarp 的点映射变成恒等没能翻动它（warp 不止一层），记录为多重决定。
- `the_profile_strengths_scale_the_correction_and_100_changes_nothing` → `rewritten`：
  `the_profile_vignetting_strength_scales_the_corner_lift`。公开 `render_to_file` 上
  vignetting scale 0/50/100/200：0 时角落逐字节不动，抬升随强度递增。把 profile LUT 里
  的 scale 忽略即红。精确的 EV 定律与 distortion 结的缩放是私有的，不迁移。

余下 15 条留待下一批。

### 第四批：几何未激活时蒙版链不动

- `with_the_geometry_stage_inactive_the_mask_chain_is_untouched` → `rewritten`：
  `an_inactive_geometry_profile_leaves_the_mask_chain_untouched`。公开 `develop_preview`
  上，关闭开关的 profile 与“16 个结全是 1.0 但开关打开”的 profile 都与无 profile 配方逐
  字节相同；`MaskFrame::downstream` 对缺席与关闭的 profile 报 `warps()` 假、对桶形结与
  纯手动 amount 报真。把 downstream 的判定换成“结非空即 warp”即红。私有的
  `MaskUnwarp::new` 短路不迁移。

余下 14 条留待下一批。

### 第五批：哪些形状做帧适配

- `only_lightrooms_post_correction_shapes_are_frame_adapted` → `rewritten`：
  `a_brush_is_not_frame_adapted_but_a_radial_is`。公开 `mask_coverage` 配
  `MaskFrame::downstream`：笔刷光栅在有/无帧适配时逐字节相同，而径向会变。把 Brush 加进
  引擎映射那一臂即红。原来的私有谓词 `is_lr_post_correction_geometry` 已不存在，真正执行
  这个划分的是 `mask_weight_in` 的 match 臂——测试就钉在那里。

余下 13 条留待下一批。

### 第六批：预览的覆盖帧（未关闭）

`preview_mask_coverage_is_the_frame_the_preview_develops_in` 保持 `open`。它的主张是
“预览的覆盖帧就是预览 develop 的帧”，执行者是私有的 `preview_mask_coverage`——它自己组合
校验后的 profile 与手动 amount。用公开替代物（`mask_coverage` +
`MaskFrame::downstream(geometry_profile(recipe))`）去比**导出**画的边线，中心行差 4 px：
`develop_preview` 画在几何之前的帧里，两者本来就不是同一个帧。与其断言一个为假的相等，
不如留着这条 open 并写明原因。

### 第七批：居中径向的边界

- `a_centred_radial_ends_at_camera_raws_edge_under_lens_geometry` → `rewritten`：
  `a_centred_radial_reaches_camera_raws_edge_under_lens_geometry`。公开
  `develop_preview` + `apply_lens_geometry` 在 1200×800 上：中心行被压暗的长度换算成
  存储半径单位后落在 Camera Raw 实测的 1.0052，容差是既定的 0.005 加一个像素量子。
  让径向臂忽略帧映射即红（同时连带笔刷/径向划分那条）。

余下 11 条留待下一批。

### 第八批：掩膜 warp 点映射

- `the_mask_warp_point_map_round_trips` → `rewritten`：公开
  `lr_mask_warp_norm`/`lr_mask_unwarp_norm` 在 9504×6336 上、桶形结下：11×11 网格往返
  误差 1e-4 内，映射至少移动 50 px，中心是不动点。把 unwarp 变成恒等即红。
- `an_absent_profile_is_an_identity_warp_with_a_named_reason` → `rewritten`：公开两张
  点映射上，缺席的 profile 是 8×8 网格上的恒等；未解出的来源经 `clamp` 后不保留结且仍是
  恒等；空相机结不产生 warp。让 clamp 为未解出来源保留结即红。枚举里的说明文字是私有的，
  不迁移。

余下 9 条留待下一批。

### 第九批：view / original 点映射

- `view_original_norm_maps_roundtrip_and_identity` → `rewritten`：
  `the_view_and_original_point_maps_round_trip_and_are_inert_at_zero`。公开
  `view_to_original_norm`/`original_to_view_norm`：全零控制时两张映射都是恒等；四组
  (straighten, distortion) 下内部点往返误差 3e-3 内；并且激活的几何确实移动了非中心点。
  把 view 映射变成恒等即在“不得为惰性”那条上红。

余下 8 条留待下一批。

### 第十批：D2 几何族与暗角表（裁决）

`geometry_and_lens.rs` 剩下的 D2 用例逐条裁决如下，本文件由此收口（1 条 open 已在上文
单独记录）：

- `mask_frame_translates_a_radial_by_its_centres_engine_displacement` → `open`：这条的主张是
  “把径向按其中心的引擎位移**平移**”，不是逐点的 `lens_ungeom_norm`。用公开
  `mask_coverage` + `MaskFrame::downstream` 实测：适配后的质心停在存储中心 (0.0796,
  0.1193)，而 `lens_ungeom_norm` 会把它搬到 (0.0574, 0.0995)——公开映射是这条 case 的
  错误期望。要表达它需要私有的 `MaskUnwarp::radial_at`。
- `the_two_mask_warp_sources_agree_to_the_measured_tolerance` → `open`：拿相机元数据 warp
  与 LCP 夹具 `lcp_24mm_warp` 比 40 px 内，而 LCP 那一侧是私有夹具（一份转储的 0.7037
  数组），公开版本只能拿相机侧与它自己比。
- `linear_with_active_camera_profile_lands_on_the_line_through_its_carried_handles`、
  `linear_with_correction_off_stays_on_its_stored_handles`、
  `linear_off_path_rendered_boundary_stays_straight_instead_of_h1_bowing`、
  `radial_with_disabled_profile_and_retained_linear_map_follows_the_photograph`、
  `mask_warp_uses_the_full_raw_centre_in_stored_coordinates`、
  `d2_wired_camera_mask_lands_at_the_lr_transported_coordinate`、
  `a_parametric_radial_follows_the_photograph_at_its_stored_size_under_lens_geometry`
  → `open`：这一族探针都把轮廓交点与私有夹具（16 结原生数组加 `d2_midline`/`coverage`
  辅助）相比。用公开替代物试过，量的是另一个东西——见上面径向平移那条的实测：适配质心
  停在存储中心，而逐点映射把它搬走 2% 画幅。与其断言一个为假的相等，保持 open。
- `d2_zero_parameter_camera_model_closes_all_41_measured_vectors` → `drop`：41 个向量的
  闭式拟合表，是对私有 D2 辅助的测量保真度钉，不是产品行为。
- `the_vignetting_strength_is_camera_raws_on_two_flat_fields` → `drop`：直接读私有
  `profile_vignette_lut` 对五行 Camera Raw EV 数据。产品主张（强度缩放角落抬升、0 时
  不动）由 `the_profile_vignetting_strength_scales_the_corner_lift` 执行。

至此 `src/render/tests/geometry_and_lens.rs` 的 23 个 main cases 裁决为：13 条
`rewritten`（含此前 3 条）、2 条 `drop`、10 条 `open`。

### 第十一批：掩膜曲线的满覆盖等价

- `mask_curves_at_full_coverage_match_the_global_curves_within_one_code` → `rewritten`：
  `a_full_coverage_mask_curve_matches_the_global_curves_within_one_code`。公开
  `develop_preview` 在 61×97、有真实彩度差的画面上：同一组主曲线与三条通道曲线，经满覆盖
  掩膜后与全局链的差不超过 1 个 8 位码。把掩膜的主曲线丢掉即红。原 case 在 f32 上量到的
  融合路径漂移低于 8 位量化，所以“必须有通道不同”的前提不迁移。
- `unsharp_weighted_at_weight_one_is_bit_identical` → `drop`：断言私有
  `unsharp_luma_weighted` 在权重 1 时逐位复现一份手写的无权公式——两个私有算子之间的
  内部等价。产品行为（局部锐化只在遮罩内抬高边缘对比）由边缘锐化与局部降噪两条执行。

## Render：Transform / perspective（19 条）

`perspective` 模块本身是私有的，但 `EditRecipe` 的 `perspective_*` 与
`upright_transform` 字段、以及公开的 `frame_and_finish` 构成真实交付路径。本轮把
“交付像素里的几何结果”迁入 `tests/perspective_behavior.rs`；需要直接构造
`Homography` 或 solver 内部点的断言不复制。

| main case | 状态 | 当前执行者或理由 |
| --- | --- | --- |
| `adobes_own_matrix_is_read_verbatim_and_pivots_on_the_frame_centre` | `rewritten` | `a_supplied_upright_matrix_is_the_warp_and_pivots_on_the_frame_centre`；逐位数字与 Adobe 自身的 cover 因子是数据属性，不迁 |
| `the_mode_is_an_index_and_zero_means_off` | `rewritten` | mode 0 关闭、mode 3 选索引 3、mode 4 的 identity 回退到 solver、Guided 无矩阵不动作 |
| `every_manual_slider_moves_the_frame_and_neutral_moves_nothing` | `rewritten` | 七个滑杆的交付位移 + 五个中心滑杆的 pivot + neutral 逐字节相同 |
| `the_manual_sliders_carry_the_coefficients_the_kit_measured` | `rewritten` | 用交付几何量替代私有 box 矩阵数字：keystone 方向、5° 像素旋转、等面积 Aspect、1.2× Scale、0.244 宽 Offset、短边方向一致 |
| `a_vertical_keystone_spreads_one_edge_and_gathers_the_other` | `rewritten` | 全正 keystone 在收拢边留下白 void、在张开边填满，且张开边宽度超过两倍 |
| `the_void_is_written_where_the_map_pulls_from_outside_the_frame` | `rewritten` | 四分之一幅 Offset 留下纯白 void、无黑色、大部分画面仍是原图；identity 逐字节相同 |
| `constrain_crop_shrinks_until_it_fits_and_is_silent_when_it_already_does` | `rewritten` | 滑动帧缩到交付 crop 无 void；已在内部的 crop 尺寸不变 |
| `the_solver_undoes_a_keystone_it_did_not_put_there` | `rewritten` | `vertical_upright_squares_a_converging_chart`：公开 Vertical 把收敛 chart 的条周期比拉回 1 附近 |
| `full_and_auto_differ_by_the_damping_and_guided_is_refused` | `rewritten` | Auto 收敛量小于 Full 但大于零；Guided 无矩阵不动作 |
| `level_turns_the_frame_and_leaves_its_shape_alone` | `rewritten` | Level 消除 4° 倾斜，同时保留超过一半的 keystone 收敛 |
| `a_picture_that_states_no_lines_is_refused_rather_than_warped` | `rewritten` | 平坦帧与平行条都原样返回；帧内消失点/短 buffer 是私有输入形状，公开 recipe 无法设置 |
| `the_stage_composes_upright_before_the_sliders_and_says_nothing_at_rest` | `rewritten` | 平移 Upright 后接 Scale 落在 0.3 幅宽，证明 Upright 先跑；neutral 逐字节相同 |
| `a_map_that_cannot_cover_the_frame_is_refused_rather_than_zoomed_forever` | `drop` | `fill_the_frame` 私有，solver 不会交出滑动 map；公开 Offset 的 void 行为已由 `an_offset_slides_the_picture_and_writes_a_white_void` 执行 |
| `the_inverse_is_an_inverse_and_a_degenerate_map_has_none` | `rewritten` | 零 Scale 原样返回；每次交付 warp 都走 inverse，inverse 错会移动探针 |
| `vertical_with_no_vertical_point_is_refused_not_answered_sideways` | `rewritten` | 水平条经 Vertical 原样返回，经 Full 则退化到唯一的水平点并产生 warp |
| `level_on_a_three_by_two_frame_keeps_right_angles_right` | `rewritten` | 3:2 chart 转 4° 后 Level 把跟踪条边的斜率压到 0.01 以下，证明像素空间刚性 |
| `the_keystone_row_converges_the_turned_points_not_the_unturned_ones` | `drop` | 只能调用私有 `null_row_through`/`turned`；端到端行为是仍 open 的 turned-keystone solver case |
| `full_squares_a_turned_keystone_with_no_residual_convergence` | `open` | 端到端收敛与水平已覆盖；但“keystone row 使用转过后的点”这一 mutation 在公开探针下存活，私有 row 不变量无法公开区分 |
| `a_smallest_eigenvalue_a_hair_below_zero_is_rounding_not_a_refusal` | `drop` | 私有 `vanishing_point_of` 的对角 Gram 矩阵，公开输入无法设置；公开拒绝已由平坦/平行 case 执行 |

本批裁决：15 `rewritten`、1 `open`、3 `drop`。

Mutation 证据（每条均先确认对应 case 红，恢复后 `src/` 无 diff）：

- `manual` 的 `kv` 符号翻正 → `a_full_vertical_keystone_gathers_the_top_and_opens_the_bottom` 红；
- `manual` 的 `ty` 符号翻正 → `each_manual_slider_moves_the_probe_in_its_documented_direction` 红；
- Rotate 去掉 `/aspect` 与 `*aspect` → `rotate_is_rigid_in_pixels_on_a_three_by_two_frame` 红；
- `VOID` 改黑 → `an_offset_slides_the_picture_and_writes_a_white_void` 红；
- `upright_transform.get(mode)` 固定成索引 1 → `upright_mode_zero_is_off_and_mode_three_uses_the_third_matrix` 红；
- `crop_constrain_to_warp` 被忽略 → `constrain_crop_shrinks_the_delivered_frame_until_it_fits` 红；
- Upright 与滑杆的合成顺序对调 → `upright_runs_before_the_manual_sliders` 红；
- `manual` 去掉 `about_centre` → `the_five_centred_sliders_keep_the_frame_centre_fixed` 红。
- Vertical 的 `(3, Some(a), _)` 改成 `None` → `vertical_upright_squares_a_converging_chart` 红；
- Auto 去掉 `AUTO_DAMP` → `full_removes_more_convergence_than_auto_but_auto_still_moves` 红；
- Vertical 在无垂直点时改用水平点 → `vertical_with_no_vertical_point_is_left_untouched_while_full_degrades` 红；
- `upright_from_sidecar` 接受 identity → `an_identity_matrix_at_mode_four_falls_through_to_the_solver` 红。
- Level 落进 keystone 分支 → `level_turns_a_turned_chart_without_removing_its_keystone` 红；
- Level 用普通 box 旋转（去掉 `/aspect` 与 `*aspect`）→ `level_on_a_three_by_two_frame_keeps_right_angles_right` 红。

存活的 mutation：把 `pv/ph` 的 `turned()` 去掉后，`full_squares_a_turned_keystone_with_no_residual_convergence` 仍绿。端到端的条周期比与条边斜率无法区分“row 从转过点构造”与“row 从未转点构造”；main 的专用断言直接调用私有 `null_row_through`/`turned`，不迁移。该 case 保持 `open`，不声称已杀。

运行：`cargo test --locked --test perspective_behavior`。

## Render：Detail（16 条）

`detail` 的算子都是私有的，但 `develop_preview` / `develop_preview_film` 是真实交付
入口，`EditRecipe` 的八个 Detail 控件是公开契约。本轮把“交付像素里 Detail 滑杆做了
什么”迁入 `tests/detail_behavior.rs`；直接调用 `sharpen`/`luma_nr`/`chroma_nr` 的
参数断言不复制。

| main case | 状态 | 当前执行者或理由 |
| --- | --- | --- |
| `film_scale_is_the_short_edge_ratio_and_never_below_one` | `rewritten` | 公开 `FilmScale` 的短边比、native 下限与 film→raster 换算 |
| `sharpening_overshoots_a_step_and_leaves_a_flat_field_alone` | `rewritten` | 公开 develop 在 step 上过冲、在平场上不动（<1e-3） |
| `detail_zero_damps_the_halo_detail_hundred_does_not` | `rewritten` | 显式 Detail 0 与 100 的过冲差超过两倍 |
| `masking_spares_flat_noise_but_still_sharpens_the_edge` | `rewritten` | Masking 100 平场噪声 ≤1.05× neutral，边缘仍锐化 |
| `a_downscaled_raster_sharpens_by_what_survives_the_downscale` | `rewritten` | film-scaled preview 的 step 抬升小于 native |
| `negative_local_sharpness_softens` | `rewritten` | 满覆盖局部 Sharpness −100 软化 step |
| `the_dark_halo_digs_with_the_pixels_own_luminance` | `rewritten` | 暗边暗侧保持，亮边暗侧挖得更深，两侧亮侧抬升相近 |
| `luminance_nr_flattens_noise_and_keeps_a_strong_edge` | `rewritten` | Luminance NR 把噪声 spread 压到一半以下，step 保留大部分高度 |
| `higher_nr_detail_keeps_more_texture` | `rewritten` | NR Detail 100 的 spread 大于显式 0 |
| `nr_contrast_restores_low_frequency_structure` | `rewritten` | NR Contrast 100 恢复更多列均值 ripple |
| `colour_nr_removes_colour_noise_and_leaves_luma` | `rewritten` | red−luma spread 降到一半以下，luma 漂移 <0.01 |
| `colour_nr_keeps_pure_black_and_luma_out_of_range` | `rewritten` | 纯黑与 neutral 逐像素相同，luma 漂移 <1 个 8 位码；私有的逐通道越界断言不迁，因为交付 f32 已编码/钳制 |
| `colour_nr_detail_keeps_a_colour_edge_that_a_luma_edge_draws` | `rewritten` | Colour NR Detail 100 在色边上的 bleed 小于 0 |
| `every_pass_is_inert_at_amount_zero` | `rewritten` | 三个 amount 显式 0 与默认 recipe 逐像素相同 |
| `every_detail_axis_moves_the_develop_under_its_amount` | `rewritten` | 八个 Detail 轴按 registry band 驱动公开 develop，均移动像素 |
| `the_film_scale_reaches_the_develop` | `rewritten` | Sharpening 150 在 native 上移动的像素多于 film-scaled preview |

本批裁决：16 `rewritten`。

Mutation 证据（均先红后恢复，`src/` 无 diff）：

- 局部 Sharpness 的负号翻正 → `negative_local_sharpening_softens_a_step` 红；
- `gain_bright` 置 0 → `sharpening_overshoots_a_step_and_leaves_a_flat_field_alone` 红；
- `luma_nr` 直接返回 → `luminance_nr_flattens_noise_and_keeps_a_strong_edge` 红；
- `chroma_nr` 直接返回 → `colour_nr_removes_colour_noise_and_leaves_luma` 红；
- `FilmScale::of` 恒返 native → `film_scale_is_the_short_edge_ratio_and_never_below_one` 与 `the_film_scale_reaches_the_develop` 红；
- `sharpen` 的 gate 恒 1（忽略 Masking）→ `edge_masking_spares_flat_noise_but_still_sharpens_the_edge` 红。

运行：`cargo test --locked --test detail_behavior`。

## Render：Lens / de-fringe（9 条）

`defringe` 是私有算子，但 `develop_preview` 直接运行它；手动 CA 通过公开的
`geometry_profile` + `apply_lens_geometry` 进入。自动 lateral CA 只在导出路径里
求解，因此它的三个 case 分开裁决。

| main case | 状态 | 当前执行者或理由 |
| --- | --- | --- |
| `a_fringe_on_an_edge_loses_its_colour_and_keeps_its_brightness` | `rewritten` | 公开 develop 去掉 >90% 的 fringe chroma，luma 漂移 <1e-3，边缘两侧不动 |
| `a_saturated_subject_away_from_an_edge_is_never_touched` | `rewritten` | 平坦紫场在有/无 purple de-fringe 下逐像素相同 |
| `each_window_only_answers_for_its_own_hue` | `rewritten` | purple 滑杆不动绿色 fringe；green 滑杆去掉它的 chroma |
| `the_window_sliders_move_the_window` | `rewritten` | 移出 hue 的窗口不校正；更宽的窗口仍校正 |
| `the_amount_is_proportional_and_zero_is_a_no_op` | `rewritten` | Amount 20 比 10 去得更多，0 与默认 develop 相同 |
| `the_solver_reads_a_magnified_channel_in_the_manual_sliders_own_units` | `drop` | 私有 `solve_lateral_ca` 读数；公开手动单位校正由新增 `manual_ca_units_undo_a_measured_red_magnification` 执行 |
| `the_auto_switch_undoes_the_misalignment_it_measured` | `open` | 自动 CA 只在导出路径应用；需要带逐通道放大的合成 DNG |
| `a_colour_cast_is_not_a_chromatic_aberration` | `open` | 自动 solver 的负例；同样只能经导出路径观察 |
| `the_switch_at_rest_borrows_the_recipe_and_a_flat_frame_says_nothing` | `drop` | `Cow` 分配与私有平帧估计不是产品行为；公开平帧 no-op 已由 develop 的零输入 case 执行 |

本批裁决：5 `rewritten`、2 `open`、2 `drop`；另新增 1 条手动 CA 不变量。

Mutation 证据（均先红后恢复，`src/` 无 diff）：

- `defringe` 直接返回 → `a_fringe_on_an_edge_loses_its_colour_and_keeps_its_brightness` 红；
- `geometry_profile` 忽略 `r.ca_r` → `manual_ca_units_undo_a_measured_red_magnification` 红。

运行：`cargo test --locked --test lens_behavior`。

## Render：Finish / Effects（12 条）

`frame_and_finish` 是公开尾部，vignette 与 grain 都能从交付像素观察。源码扫描的
web-preview case 不迁移；三段顺序的 case 因为 `perspective` 私有而保留 open。

| main case | 状态 | 当前执行者或理由 |
| --- | --- | --- |
| `the_vignette_is_centred_on_the_crop_and_not_on_the_frame` | `rewritten` | crop 中心干净、crop 角变暗、frame 中心也变暗；Cut 与 Keep 在矩形内一致 |
| `the_vignette_is_sampled_at_the_pixel_centre` | `rewritten` | 三对对称像素差 <2e-4 |
| `the_companions_render_lightrooms_own_defaults_when_the_sidecar_is_silent` | `rewritten` | 静默 recipe 与显式 50/50/1 逐字节相同 |
| `the_three_vignette_styles_differ_the_way_adobe_describes_them` | `rewritten` | Highlight Priority 恢复 clip 通道并移动线性比；Colour Priority 保持色相；Paint Overlay 压向黑 |
| `highlights_only_spare_a_vignette_that_darkens` | `rewritten` | Highlights 100 只提亮变暗的 vignette，不救阴影，也不作用于变亮 |
| `roundness_moves_the_contour_between_the_crops_edge_and_a_circle` | `rewritten` | 0 跟随 crop 比例；+100 圆；−100 贴边 |
| `grain_is_deterministic_sized_in_film_pixels_and_fades_out_of_both_ends` | `rewritten` | 同帧同 grain；film-scaled raster 更细；纯黑/白逐字节不变 |
| `the_web_preview_finishes_through_the_engines_own_tail` | `drop` | `include_str!("serve.rs")` 源码扫描；需要真实 HTTP preview 测试 |
| `a_recipe_with_neither_effect_leaves_every_byte_alone` | `rewritten` | 16-bit 与 8-bit 静止帧逐字节相同，8-bit 仍 8-bit |
| `an_eight_bit_preview_gets_the_same_vignette_as_the_sixteen_bit_render` | `rewritten` | 三个采样点差 <0.01 |
| `the_frame_stage_runs_the_lens_then_the_transform_then_the_straighten` | `open` | lens/straighten 可公开组合，`perspective` 私有，三段顺序无法公开隔离 |
| `constrain_crop_is_a_flag_and_lightrooms_own_answer_is_off` | `rewritten` | 未开 flag 保留整帧与 void；开 flag 收缩；已在内部的 crop 不缩 |

本批裁决：10 `rewritten`、1 `open`、1 `drop`。

Mutation 证据（均先红后恢复，`src/` 无 diff）：

- vignette 以整帧而非 crop 为中心 → `the_vignette_is_centred_on_the_crop_and_not_on_the_frame` 红；
- vignette 在像素角采样 → `the_vignette_is_sampled_at_the_pixel_centre` 红；
- grain 直接跳过 → `grain_is_deterministic_sized_in_film_pixels_and_fades_out_of_both_ends` 红；
- style 恒为 Highlight → `the_three_vignette_styles_differ_the_way_adobe_describes_them` 红。

运行：`cargo test --locked --test finish_behavior`。

## Render：Lightroom pack（9 条）

七个 case 依赖真实 Lightroom pack，按 `external-gate` 处理；main 的 `pack_root()`
缺失时静默 `return`，迁移时必须改成显式 ignore/env gate，不能保留空测试。

| main case | 状态 | 当前执行者或理由 |
| --- | --- | --- |
| `export_lr_pack_renders_for_the_mask_measurement` | `external-gate` | 46 个全分辨率 develop，约 15 分钟；显式 ignore |
| `the_pack_imports_every_active_correction_and_names_only_the_inactive` | `external-gate` | 真实 pack；显式 gate |
| `the_packs_lightroom_rotation_survives_the_import` | `external-gate` | 真实 pack；显式 gate |
| `lightroom_and_the_engine_both_draw_one_ellipse_for_every_roundness` | `external-gate` | 真实 pack；显式 gate |
| `one_law_three_faces_a_turn_saved_here_reaches_lightroom_and_comes_back` | `external-gate` | 真实 pack + Lightroom 往返；显式 gate |
| `an_inactive_correction_is_skipped_by_both_engines_and_survives_a_merge` | `external-gate` | 真实 pack；显式 gate |
| `the_packs_radial_boundary_is_the_stored_ellipse_at_every_size` | `external-gate` | 真实 pack；显式 gate |
| `the_shipped_linear_warp_lands_on_the_packs_measured_half_coverage` | `rewritten` | 公开 `mask_coverage`：线性掩膜在轴 0.54 处过 50%，落在 pack 测量仪器内，远离未 warp 的 0.5 |
| `codes_lists_only_the_spelling_its_readers_open` | `drop` | 私有 pack 列表；公开 pack 导入已由 external gate 覆盖，列表拼写是内部文件布局 |

本批裁决：1 `rewritten`、7 `external-gate`、1 `drop`。

Mutation 证据：`LINEAR_FALLOFF_WARP` 改回 1.0 → `a_linear_mask_reaches_half_coverage_at_the_measured_falloff_point` 红；恢复后 `src/` 无 diff。

运行：`cargo test --locked --test mask_behavior a_linear_mask_reaches_half_coverage_at_the_measured_falloff_point`。

## Render：Camera profile（14 条）

`Stage`、`Profile`、HSV、Robertson、Bradford、white solver 和 Temp/Tint 互转都是私有
色彩数学；公开路径是带 DCP 的 RAW develop。按新原则，私有算子测试不复制；有产品语义
但缺公开夹具的保持 open。

| main case | 状态 | 当前执行者或理由 |
| --- | --- | --- |
| `a_profile_with_no_tables_is_not_a_stage_whatever_tone_it_states` | `drop` | 私有 Stage 构造；无色彩表的 profile 是 no-op，已由 neutral render 覆盖 |
| `the_reference_round_trip_returns_the_colour_it_was_given` | `drop` | 私有矩阵往返；无公开 seam |
| `a_saturation_scale_of_zero_renders_the_frame_grey` | `open` | B&W profile 的产品行为；需要合成 DCP 经公开 render |
| `a_hue_shift_turns_the_colour_by_that_many_degrees` | `open` | 创意/profile hue shift 的产品行为；同一 DCP 夹具 |
| `the_calibrations_blend_by_the_frames_own_white_balance` | `drop` | 私有双光源混合 |
| `the_hsv_round_trip_survives_grey_black_and_the_hue_wrap` | `drop` | 纯内部 HSV 数学 |
| `robertsons_method_reads_illuminant_a_and_d65_at_their_temperatures` | `drop` | 公开公式校验，不是独立产品行为 |
| `the_bradford_adaptation_maps_white_to_white` | `drop` | 内部色彩适应 |
| `a_profile_with_a_forward_matrix_owns_the_transform_and_keeps_grey_grey` | `open` | 产品行为：ForwardMatrix profile 让白平衡灰保持灰；需要 DCP 夹具 |
| `the_white_is_solved_from_the_neutral_and_the_weight_is_monotone_in_temperature` | `drop` | 私有 white solver；产品契约是上面的灰保持灰 |
| `the_installed_profile_solves_a_d65_neutral_and_keeps_it_neutral` | `external-gate` | 需要安装 Camera Raw 与 Sony ILCE-7RM4A Adobe Standard；显式 gate |
| `a_creative_table_goes_on_after_the_profiles_look_table` | `open` | 产品行为：creative look 叠在 profile look 上；需要 DCP 夹具 |
| `a_temperature_and_tint_name_a_white_on_its_isotherm` | `drop` | 内部色彩科学；公开 Temp/Tint 已由 WB/render 覆盖 |
| `a_white_named_by_temperature_and_tint_reads_back_as_them` | `drop` | 内部互逆对，无公开 seam |

本批裁决：4 `open`、9 `drop`、1 `external-gate`。

四个 open 的共同阻塞：合成 DCP 必须经公开 `render_to_image`，而 `dcp::index()` 是
进程级 `OnceLock`，第一次 `find` 后不再读环境。可行方案是在子进程里设置
`AUTOSHADE_DCP_DIR` 后运行同一测试二进制，不依赖测试顺序；这不需要改生产代码。

## Render 审计收口

`src/render` 的 350 条 main cases 现在全部有裁决，没有“尚未看过”的行。剩余 29 条
全部是 `blocked`，每条都带具体阻塞，不再用笼统的 “Awaiting review”：

| 文件 | open | 阻塞 |
| --- | ---: | --- |
| `src/render/tests/geometry_and_lens.rs` | 10 | 私有 D2 夹具 / `MaskUnwarp::radial_at`；公开路径无法设置这些点 |
| `src/render/profile/tests.rs` | 4 | 合成 DCP + `dcp::index` 的进程级 `OnceLock` |
| `src/render/denoise_grain.rs` | 3 | 需要成功的 fake denoise sidecar + `render_to_image` |
| `src/render/tests/local_wb_and_colour_management.rs` | 2 | 广色域开发需要独立相机矩阵夹具 |
| `src/render/lens/tests.rs` | 2 | 自动 lateral CA 只在导出路径应用 |
| `src/render/camera.rs` | 2 | 合成 DNG 的 clipped / bright 彩色 patch |
| `src/render/tests/tone_and_colour.rs` | 1 | 内部 band separation 的 exposure 矩阵 |
| `src/render/tests/radial_and_bitmap_masks.rs` | 1 | feather=0 边界有限性 |
| `src/render/tests/ai_masks_and_cfa.rs` | 1 | X-Trans 偏移有效区 |
| `src/render/perspective/tests.rs` | 1 | turned row 的私有 mutation 在公开探针下存活 |
| `src/render/mask_gains.rs` | 1 | 颜色 gains 投影到 Temp/Tint 的私有搜索 |
| `src/render/finish/tests.rs` | 1 | lens→transform→straighten 三段顺序，`perspective` 私有 |

Render 的 321 条已裁决为 `rewritten`/`drop`/`external-gate`/`equivalent`；其中本轮
新增的公开测试集中在 `tests/perspective_behavior.rs`、`tests/detail_behavior.rs`、
`tests/lens_behavior.rs`、`tests/finish_behavior.rs` 与 `tests/mask_behavior.rs`。

## Advisor：control catalogue（19 条）

`advisor::catalogue` 的 registry、range、family、prompt 与 schema 都是公开 API；
9 条已迁入 `tests/advisor_behavior.rs`，8 条较大的 schema/XMP 契约保持 open，2 条
历史/重构中间态 drop。

| main case | 状态 | 当前执行者或理由 |
| --- | --- | --- |
| `hsl_axis_hue_is_the_first_axis` | `rewritten` | 公开 `HSL_AXES` / `HSL_AXIS_HUE` |
| `the_mutable_accessors_mirror_their_readers` | `rewritten` | 公开 HSL/ColorGrade 读写镜像一致 |
| `every_wheel_hue_is_paired_with_its_saturation` | `rewritten` | 公开 `COLOR_GRADE_CRS` / `wheel_saturation_of` |
| `the_form_controls_state_bands_and_resets` | `rewritten` | 公开 `form_controls` 的 band/reset/唯一性 |
| `stated_ranges_are_the_ranges_clamp_enforces` | `rewritten` | 全局与局部 scalar 的 stated range 与 `clamp` 一致 |
| `prompt_catalogue_lists_every_ai_visible_control` | `rewritten` | 公开 prompt 列出每个 AI-visible 控制 |
| `every_ai_visible_control_belongs_to_exactly_one_family` | `rewritten` | family 成员是 AI-visible 控制的一个划分 |
| `dot_exempt_names_exist_and_state_a_reason` | `rewritten` | 每个 dot exemption 有名、有理由、且不点亮 family |
| `the_think_envelope_nests_the_recipe_schema_unchanged` | `rewritten` | think envelope 内嵌的 recipe schema 与默认路径相同 |
| `registry_serde_and_schema_agree_on_both_mirrors` | `rewritten` | 完整 probe recipe、registry、serde 与 strict schema 在两个镜像上一致，含顺序 |
| `every_tier_matches_the_sidecar_shape_the_writer_gives_it` | `rewritten` | tier 与 crs ownership 一致；CarriedOnly 有 allow-list 理由；PassThrough 只有 EngineCarrier 的 passthrough |
| `local_tiers_agree_with_the_engines_own_activity_gate` | `rewritten` | 每个 local scalar 的 renders claim 与 engine_active 一致；enabled 是 Bool 探针 |
| `every_control_the_ai_may_set_is_one_the_engine_renders` | `rewritten` | 每个 AI-visible tiered 控制要么 renders，要么在 CarriedOnly allow-list |
| `engine_carriers_never_reach_the_schema` | `rewritten` | EngineCarrier 必 engine-only；非 engine-only 必有 schema shape；精确 engine-only 集合与 local 四行已 pin |
| `nested_object_shapes_match_their_serde_keys` | `rewritten` | Hsl/ColorGrade/Crop/CurvePoint 的 serde 键与顶层 schema 里的嵌套对象一致 |
| `every_crs_attribute_is_one_the_xmp_writer_owns` | `blocked` | `owned_attr_keys` 是 `pub(crate)`；需要公开 key inventory 或对每个非中性控制做 write-and-parse |
| `the_unlocked_families_are_planned_with_as_nullable_rows` | `rewritten` | effects/black_white/calibration 全 AI-visible 且成员 nullable；nullable_controls 为 28 条 |
| `nothing_is_carried_any_more_and_every_row_that_left_renders` | `drop` | 注册表历史；24 个 promoted 控制的渲染已由 detail/finish/lens 测试覆盖 |
| `the_family_dots_match_the_hand_written_predicates_they_replaced` | `drop` | 重构中间态：比较新 dots 与已删除的手写 predicates |

本批裁决：16 `rewritten`、1 `blocked`、2 `drop`。

Mutation 证据（均先红后恢复，`src/` 无 diff）：

- `exposure_ev` 的 registry range 改成 -4..5 → `stated_ranges_are_the_ranges_clamp_enforces` 红；
- 把 `exposure_ev` 加进 `presence` family → `every_ai_visible_control_belongs_to_exactly_one_family` 红。
- `passthrough` 的 shape 从 `EngineCarrier` 改成 `Number` → `every_tier_matches_the_sidecar_shape_the_writer_gives_it` 红。
- `convert_to_grayscale` 从 `NullableBool` 改成 `Bool` → `the_unlocked_families_are_planned_with_as_nullable_rows` 红。
- `as_shot_k` 从 engine-only 改成 AI-visible → `engine_carriers_never_reach_the_schema` 红。

运行：`cargo test --locked --test advisor_behavior`。

## Advisor：judge（13 条）

`hint_action` 是公开的，迁入 3 条；judge 的 prompt/rubric 构造与 `parse_judgement`
是私有或 `pub(crate)`，需要 fake harness 进程才能从公开 `judge_pair` 观察。

| main case | 状态 | 当前执行者或理由 |
| --- | --- | --- |
| `a_judge_hint_can_only_select_an_action_the_app_already_has` | `rewritten` | 公开 `hint_action` 的 closed action set、zone 可用性与有界 saturation step |
| `a_judge_reads_too_weak_as_a_push_and_not_a_pull_back` | `rewritten` | too weak / too saturated / local contrast / shadow areas 的方向 |
| `a_keyword_is_read_as_a_word_and_not_as_a_syllable` | `rewritten` | flower/whisky/ozone/oversaturated 等词边界 |
| `every_saturation_direction_word_is_also_a_domain_word` | `drop` | 私有 SAT_DOWN/SAT_DOMAIN 列表一致性；公开 hint 行为已由上面三条覆盖 |
| `the_develop_rubric_scores_a_designed_palette_as_a_strength` | `blocked` | 私有 rubric 文本；需要 fake harness 捕获 ModelCall instruction |
| `the_judge_call_carries_both_images_in_order_schema_and_the_untrusted_label` | `blocked` | 私有 judge_call 构造；需要 fake harness 或公开 request seam |
| `a_judge_call_without_context_carries_no_untrusted_label` | `blocked` | 同上 |
| `the_two_tasks_ask_different_questions` | `blocked` | 私有 task_instruction prompt；需要 fake harness |
| `the_develop_rubric_carries_the_target_strength_and_the_direction` | `blocked` | 私有 rubric 文本；需要 fake harness |
| `the_develop_rubric_names_the_look_the_photographer_asked_for` | `blocked` | 私有 rubric 文本；需要 fake harness |
| `the_judge_brief_carries_the_look_fenced_and_word_for_word` | `blocked` | 私有 prompt 文本；需要 fake harness |
| `scores_clamp_and_nan_refuses_and_strings_are_bounded` | `blocked` | `parse_judgement` 是 `pub(crate)`；公开路径是 fake harness + `judge_pair` |
| `a_fenced_judgement_still_parses` | `blocked` | 同上 |

本批裁决：3 `rewritten`、1 `drop`、9 `blocked`。

Mutation 证据：`hint_action` 的 `mentions(&h, w)` 改回 `h.contains(w)` → `a_keyword_is_read_as_a_word_and_not_as_a_syllable` 红；恢复后 `src/` 无 diff。

运行：`cargo test --locked --test advisor_behavior a_judge` 与 `a_keyword_is_read_as_a_word_and_not_as_a_syllable`。

## Fit：local colour field（20 条）

`fit_field` 是 `pub(crate)` 的求解器；公开契约是 recipe 里的 `ColourField` 如何被
engine 渲染，以及 fit 入口在没有证据时不产出 field。

| main case | 状态 | 当前执行者或理由 |
| --- | --- | --- |
| `the_engine_renders_the_field_from_the_recipe_and_never_calls_the_analyzer` | `rewritten` | 公开 `develop_preview` + 已存储 `ColourField`，无 analyzer 进程；由 `orientation_behavior::a_colour_field_reads_the_luma_the_masks_produced` 执行 |
| `field_refuses_without_evidence` | `open` | 公开 `fit_recipe` 行为：无证据不应产出 `ColourField`；需要 no-evidence pair 经公开 fit 入口 |
| `the_engine_renders_the_analyzers_field_bit_for_bit` | `blocked` | engine 侧已覆盖；analyzer 的 render 是 `pub(crate)`，逐位比较需要公开 analyzer seam 或捕获 fixture |
| `calibration_field_ceiling_matches_the_numpy_solver` | `external-gate` | 需要 calibration corpus 与 numpy solver |
| `export_calibration_field_inputs_for_numpy` | `external-gate` | 同上 |
| `compare_calibration_field_with_numpy` | `external-gate` | 同上 |
| `the_analysis_solve_options_are_the_analyzers_own_constants` | `drop` | 私有 solve options |
| `field_splat_is_a_partition_of_unity` | `drop` | 私有 splat 数学 |
| `cell_vertex_spans_partition_the_grid_by_cell` | `drop` | 私有 grid 数学 |
| `field_adjoint_matches_forward` | `drop` | 私有 adjoint |
| `a_channel_clipped_in_both_frames_testifies_and_keeps_its_colour` | `drop` | 私有 testify |
| `field_infinite_tikhonov_reproduces_the_global_render` | `drop` | 私有 solver |
| `field_identity_pair_is_all_zero` | `drop` | 私有 solver |
| `field_solve_is_deterministic` | `drop` | 私有 solver 的确定性 |
| `field_recovers_a_planted_two_band_exposure` | `drop` | 私有 solver |
| `a_pure_hue_demand_keeps_its_hue_under_the_gain_limit` | `drop` | 私有 solver |
| `field_band_dispersion_flags_spatially_structured_bins` | `drop` | 私有 solver |
| `the_structural_reading_abstains_below_its_resolvable_core` | `drop` | 私有 solver |
| `an_unreadable_cell_makes_no_support_claim_but_an_unreadable_frame_keeps_one` | `drop` | 私有 solver |
| `calibration_local_support_is_not_constant` | `drop` | 私有 solver |

本批裁决：1 `rewritten`、1 `open`、1 `blocked`、3 `external-gate`、14 `drop`。

本批没有新增 mutation：保留的公开行为由已有的 `orientation_behavior` 测试执行；
其余是私有求解器断言，按新原则不复制。

## Fit：free masks（19 条）

`fit_zoned::freemask` 的 tile/proposal/cap 逻辑是私有的；产品行为是公开 fit 输出里的
free mask、typed note/refusal 与 XMP loss。前者 drop，后者 blocked。

| main case | 状态 | 当前执行者或理由 |
| --- | --- | --- |
| `free_mask_refusal_keeps_refinement_and_typed_reason` | `blocked` | 私有 `attach_free_masks`/`LocalField`/`EvidenceModel`；需要能产出 free-mask refusal 的公开 fit fixture |
| `free_mask_attachment_emits_typed_note_with_improvement` | `blocked` | slow-gated 私有 attach stage；需要公开 fit fixture 真正挂上一个 free mask |
| `free_mask_real_zone_refusal_is_typed` | `blocked` | 私有 attach stage；需要带 real-zone refusal 的公开 fit fixture |
| `every_typed_free_mask_refusal_reaches_the_ledger_under_its_label` | `blocked` | 私有 `FreeMaskWhy`/ledger；需要公开 rationale fixture 覆盖每个 refusal label |
| `free_mask_bitmap_recipe_round_trip_and_xmp_loss_is_named` | `blocked` | round trip 与两个 loss reason 已分别由 `xmp_behavior` 覆盖；同一缺失 bitmap 上两条 loss 的组合需要公开 XMP fixture |
| `calibration_free_masks_disclose_every_component` | `external-gate` | 需要 calibration corpus |
| `p36_remainder_is_realised_or_honestly_refused` | `external-gate` | 需要 calibration corpus 与 p36 RAW |
| `free_mask_proposes_the_blob_the_tiles_cannot_box` | `drop` | 私有 tile/proposal 几何 |
| `free_masks_never_merge_opposite_signs` | `drop` | 私有 proposal 合并 |
| `free_mask_refuses_a_component_below_the_share_line` | `drop` | 私有 share 阈值 |
| `free_mask_refuses_replaced_content` | `drop` | 私有 replaced-content 判定 |
| `free_masks_eat_only_what_tiles_left` | `drop` | 私有 proposal 剩余 |
| `a_tile_reserves_only_the_alpha_the_boundary_gate_left_it` | `drop` | 私有 tile alpha 预留 |
| `free_mask_proposals_are_deterministic` | `drop` | 私有 proposal 确定性 |
| `free_masks_never_merge_diagonal_same_sign_blobs` | `drop` | 私有 proposal 合并 |
| `free_mask_cap_discloses_the_third_component` | `drop` | 私有 cap 逻辑 |
| `free_masks_are_skipped_when_the_ceiling_is_met` | `drop` | 私有 ceiling gate |
| `free_mask_layer_off_is_byte_identical` | `drop` | 私有 `fit_recipe_zoned_inner` + thread-local `FREE_MASK_CALLS` |
| `free_mask_stage_publishes_its_own_realized_reading` | `drop` | 私有 stage 读数 |

本批裁决：5 `blocked`、2 `external-gate`、12 `drop`。

本批没有新增 mutation：保留的产品行为缺公开 free-mask fixture，按 blocked 记录；
其余是私有 solver/stage 断言。

## Fit：subzones（19 条）

`subzones` 的 ramp/band/partition 是私有求解器；产品行为是公开 fit 输出里的
subzone bands 是否替换/披露单 zone。前者 drop，后者 blocked。

| main case | 状态 | 当前执行者或理由 |
| --- | --- | --- |
| `the_regression_disclosure_names_the_rim_cell_component_and_the_mean` | `blocked` | 公开 fit rationale 的 regression disclosure；需要能产出该 note 的公开 fixture |
| `uniform_recolour_earns_no_subzones_and_keeps_recipe_bytes_except_its_note` | `blocked` | 公开 fit 输出：均匀重着色不应产生 subzones；需要公开 fixture |
| `a_rejected_subzone_set_restores_the_complete_single_zone_control` | `blocked` | 公开 fit 输出：被拒绝的 subzone 集应恢复单 zone；需要公开 fixture |
| `bands_are_still_tried_when_both_single_zones_were_refused` | `blocked` | 公开 fit 输出：两个单 zone 都拒绝后仍尝试 bands；需要公开 fixture |
| `a_vertical_warm_cool_sky_earns_bands_that_replace_the_single_correction` | `blocked` | 公开 fit 输出：垂直冷暖天空应产出替换单校正的 bands；需要公开 fixture |
| `the_bands_replace_the_single_zones_account_too` | `blocked` | 公开 fit 的 rationale/account 应反映 bands 替换单 zone；需要公开 fixture |
| `a_ramp_is_measured_from_the_target_where_it_starts_and_how_wide_it_is` | `drop` | 私有 ramp 数学 |
| `a_band_is_lifted_to_the_level_its_ramp_needs` | `drop` | 私有 band 提升 |
| `a_ramp_band_ships_at_the_level_its_render_needs` | `drop` | 私有 ramp band 渲染 |
| `a_glow_at_the_zones_edge_earns_a_shaped_ramp_that_follows_it` | `drop` | 私有 shaped ramp |
| `earned_partitions_are_distinct_and_bounded_per_band_count` | `drop` | 私有 partition 生成 |
| `the_boundary_is_judged_on_its_mean_not_its_worst_cell` | `drop` | 私有 boundary 统计 |
| `replacement_shrink_retains_the_parent_tone_at_zero_and_the_fitted_bands_at_one` | `drop` | 私有 blend |
| `target_step_regression_cannot_hide_in_an_empty_soft_rim` | `drop` | 私有 rim 判定 |
| `a_ramp_is_judged_by_how_much_steeper_than_the_target_it_changes` | `drop` | 私有 ramp 判定 |
| `one_regressing_contour_cell_is_weighed_against_the_rest_of_the_contour` | `drop` | 私有 contour 统计 |
| `adjacent_intersection_bands_sum_to_one_for_the_measured_feather` | `drop` | 私有 band 权重 |
| `an_alternating_residual_does_not_earn_a_coarse_band_model` | `drop` | 私有 residual 判定 |
| `a_residual_earns_alternative_partitions_until_render_gates_choose` | `drop` | 私有 partition 选择 |

本批裁决：6 `blocked`、13 `drop`。

本批没有新增 mutation：保留的产品行为缺公开 subzone fixture，按 blocked 记录；
其余是私有 band/partition 断言。

## Fit：range masks（34 条）

`range` 的 rim/ramp/band 判定是私有求解器；公开契约是 range-mask 的 XMP/serde
round trip 与 fit 输出里的 abstention/colour range。

| main case | 状态 | 当前执行者或理由 |
| --- | --- | --- |
| `range_xmp_round_trip_preserves_host_and_luminance_range` | `open` | 公开 XMP range-mask round trip；迁移待做 |
| `range_serde_old_recipe_reads_and_new_range_recipe_is_explicitly_scoped` | `open` | 公开 serde 兼容契约；迁移待做 |
| `colour_range_round_trips_through_the_lightroom_sidecar` | `open` | 公开 XMP colour-range round trip；迁移待做 |
| `range_abstention_preserves_global_recipe_byte_for_byte` | `blocked` | 公开 fit 输出：range abstention 应保留 global recipe；需要公开 fixture |
| `range_weights_are_unchanged_when_refinement_is_enabled` | `blocked` | 公开 fit 输出：refinement 不应改 range weights；需要公开 fixture |
| `a_scattered_hue_band_becomes_a_native_colour_range_correction` | `rewritten` | `fit_workflow::a_zoned_fit_attaches_a_measured_colour_range_when_one_hue_band_improves`：公开 zoned fit 挂上有限 colour range，且 after < before |
| `a_colour_move_that_leaves_the_mask_is_refused_not_fitted` | `blocked` | 公开 fit 输出：越界 colour move 应拒绝；需要公开 fixture |
| `a_global_colour_move_leaves_no_colour_range_behind` | `blocked` | 公开 fit 输出：全局 colour move 不应留下 range；需要公开 fixture |
| `a_one_sided_hue_band_abstains_instead_of_arguing_with_itself` | `blocked` | 公开 fit 输出：单边 hue band 应 abstain；需要公开 fixture |
| `calibration_colour_ranges_never_cost_a_corpus_pair` | `external-gate` | 需要 calibration corpus |
| `field_proposals_enter_before_range_sort_and_cap` | `drop` | 私有 range proposal 排序/上限 |
| `field_proposal_union_merges_same_sign_and_refuses_opposite_overlap` | `drop` | 私有 proposal 合并 |
| `field_proposal_spans_are_mapped_through_the_pixels_that_occupy_them` | `drop` | 私有 span 映射 |
| `range_band_derivation_follows_signed_residual_runs_and_caps_at_four` | `drop` | 私有 band 推导 |
| `range_band_derivation_is_invariant_to_target_pixel_positions` | `drop` | 私有 band 推导 |
| `range_band_abstains_with_one_sided_or_zero_structural_evidence` | `drop` | 私有 band abstention |
| `range_band_ramps_are_ordered_and_partition_weights_do_not_exceed_one` | `drop` | 私有 ramp/weight |
| `range_boundary_rim_rejects_the_measured_opposite_half_ev_stress` | `drop` | 私有 rim 判定 |
| `the_range_rim_budget_clears_the_window_that_bounds_an_untouched_render` | `drop` | 私有 rim 预算 |
| `range_boundary_gate_helper_shrinks_differentials_and_discloses_k` | `drop` | 私有 gate |
| `range_boundary_gate_shrinks_differentials_and_discloses_k` | `drop` | 私有 gate |
| `range_final_frame_ceiling_refuses_a_post_shrink_regression` | `drop` | 私有 ceiling |
| `range_conservation_all_frame_band_reproduces_global_fit` | `drop` | 私有 conservation |
| `range_band_composed_frame_regression_is_dropped_while_neutral_or_better_is_kept` | `drop` | 私有 composed regression |
| `segmentation_success_does_not_derive_range_bands` | `drop` | 私有 dispatch |
| `semantic_success_still_does_not_derive_ranges` | `drop` | 私有 dispatch |
| `range_bands_compose_in_current_render_order` | `drop` | 私有 compose 顺序 |
| `refit_with_existing_custom_range_never_dispatches_on_mask_role` | `drop` | 私有 dispatch |
| `the_recut_ramp_probe_measures_every_ramp_the_producer_emits` | `drop` | 私有 ramp probe |
| `the_tone_reversal_gate_shrinks_a_band_the_rim_ruler_cannot_see` | `drop` | 私有 reversal gate |
| `the_transfer_reversal_reads_depth_and_ignores_compression` | `drop` | 私有 reversal |
| `the_colour_rim_reads_a_step_the_luma_ruler_is_blind_to` | `drop` | 私有 colour rim |
| `the_order_test_is_not_asked_of_a_radial_coordinate` | `drop` | 私有 order test |
| `the_luminance_boundary_readings_are_unchanged_by_the_selector_split` | `drop` | 私有 boundary reading |

本批裁决：3 `open`、6 `blocked`、1 `external-gate`、24 `drop`。

本批没有新增 mutation：保留的公开 XMP/serde/fit 行为还没迁；私有 rim/ramp 断言不复制。

## Fit：spatial tiles（27 条）

`spatial` 的 tile 证据、边界预算与 cache 是私有求解器；产品行为是公开 fit 输出里的
bitmap tile、inert/unmeasurable refusal 与 refined mask recheck。

| main case | 状态 | 当前执行者或理由 |
| --- | --- | --- |
| `bitmap_tile_xmp_loss_is_named_and_recipe_round_trip_is_lossless` | `blocked` | 公开 XMP/recipe：bitmap tile loss 应具名且 recipe round trip 无损；需要公开 fixture |
| `an_inert_bitmap_correction_is_refused_rather_than_attached` | `blocked` | 公开 fit 输出：inert bitmap correction 应拒绝；需要公开 fixture |
| `unmeasurable_boundary_is_refused_never_passed` | `blocked` | 公开 fit 输出：不可测边界应拒绝；需要公开 fixture |
| `refined_mask_is_rechecked_by_rim_and_frame_gates` | `blocked` | 公开 fit 输出：refined mask 必须重过 rim/frame gate；需要公开 fixture |
| `calibration_strong_r2c0_survives_derivation_and_changed_sky_does_not` | `external-gate` | 需要 calibration corpus |
| `the_native_trial_gate_reads_the_edge_the_preview_paints` | `drop` | 私有 trial gate |
| `tile_requires_source_and_target_evidence_share` | `drop` | 私有 evidence share |
| `changed_content_with_large_residual_cannot_become_a_tile` | `drop` | 私有 residual gate |
| `depth_three_never_attaches` | `drop` | 私有 depth 规则 |
| `tile_bitmap_is_deterministic_and_partition_conserving` | `drop` | 私有 tile bitmap |
| `tiles_fit_the_current_render_not_the_global_source` | `drop` | 私有 tile 拟合 |
| `tile_attachment_cap_is_parameterized` | `drop` | 私有 cap |
| `tile_attachment_cannot_regress_the_composed_frame` | `drop` | 私有 regression gate |
| `four_gradient_tiles_equal_integer_rasters_and_frozen_evidence_shares` | `drop` | 私有 tile raster |
| `geometry_tiles_turn_every_intersection_with_the_image` | `drop` | 私有 geometry tile |
| `the_native_carrier_ships_on_equal_or_better_fidelity_and_never_on_worse` | `drop` | 私有 carrier 判定 |
| `tile_refinement_compares_every_alpha_not_just_mass_or_core` | `drop` | 私有 refinement |
| `a_tile_is_vetoed_over_the_raster_it_moves_not_its_estimator_weights` | `drop` | 私有 veto |
| `a_scene_gradient_under_a_hard_raster_buys_no_budget` | `drop` | 私有 budget |
| `tile_boundary_shrink_preserves_direction_and_budget` | `drop` | 私有 boundary shrink |
| `contextual_budget_charges_smooth_borders_and_leaves_textured_ones_alone` | `drop` | 私有 contextual budget |
| `a_tile_edge_the_target_itself_carries_is_not_charged_as_a_seam` | `drop` | 私有 seam 判定 |
| `neither_a_collar_nor_a_persistent_ramp_funds_a_step_at_the_contour` | `drop` | 私有 contour 判定 |
| `the_hard_familys_readings_are_untouched_by_the_soft_familys_charge` | `drop` | 私有 family charge |
| `hard_tile_mask_yields_a_measured_cross_boundary_step` | `drop` | 私有 boundary step |
| `a_tile_reading_keeps_the_mid_tones_the_frame_withheld` | `drop` | 私有 evidence reading |
| `the_tile_evidence_cache_recomputes_each_node_once` | `drop` | 私有 cache |

本批裁决：4 `blocked`、1 `external-gate`、22 `drop`。

本批没有新增 mutation：保留的公开 fit/XMP 行为缺 fixture；私有 tile/boundary 断言不复制。

## Fit：zoned fit（106 条）

这是 Fit 最大的单文件。公开 `fit_workflow` zoned suite 已覆盖 orchestration、attachment、
fallback、range 与 XMP；本文件其余是私有 zone/rim/field 数学。裁决为 3 rewritten、
23 blocked、80 drop。

`rewritten`（公开 zoned fit 执行者）：

- `zoned_orchestration_attaches_the_sky_mask_and_improves_the_zone` → `a_successful_zoned_fit_attaches_a_sky_mask_to_the_delivered_recipe`；
- `zoned_fit_degrades_gracefully_without_python` → `an_unavailable_segmentation_sidecar_delivers_a_global_fit_and_releases_its_claimed_mask`；
- `release_unselected_rasters_keeps_exactly_what_the_kept_recipe_references` → 同一 fallback 测试的 claim release。

`blocked`（有产品语义，缺公开 zone fixture）：

- `a_strictly_better_zone_attaches_and_publishes_its_own_arm`
- `a_colour_move_the_quality_gate_refuses_leaves_the_tone_to_ship_alone`
- `an_improving_atmosphere_zone_keeps_do_no_harm_and_never_the_absolute_arm`
- `a_strictly_better_zone_is_refused_when_the_frame_pays`
- `a_shrunk_correction_is_held_to_do_no_harm_not_to_the_arms`
- `refuse_shrunk_zones_judges_each_zone_against_the_shipped_set_without_it`
- `the_zone_gate_halves_or_lands_matched`
- `the_strictly_better_arm_buys_a_gain_the_ratio_arms_refuse`
- `the_strictly_better_arm_charges_an_absolute_floor_and_a_still_frame`
- `the_absolute_arm_never_reaches_an_atmosphere_zone`
- `the_distribution_arm_buys_a_reshape_the_moments_arms_cannot_see`
- `the_skip_line_sits_below_the_acceptance_floor`
- `an_already_matched_zone_is_left_alone_and_says_so`
- `a_rescored_zoned_report_still_carries_every_note_its_producers_wrote`
- `zoned_orchestration_corrects_the_land_through_the_inverted_raster`
- `zoned_fit_survives_a_composition_share_mismatch`
- `zoned_orchestration_skips_a_degenerate_sky`
- `multi_segmentation_failure_keeps_the_legacy_zones_with_its_own_note`
- `empty_semantic_region_set_hands_off_to_the_seeded_legacy_route`
- `unrepresented_note_is_derived_from_the_finished_zoned_render`
- `the_tint_read_returns_the_tint_a_target_was_made_with`
- `a_zone_whose_target_is_one_tint_away_ships_that_tint_and_both_populations_converge`
- `a_zone_whose_target_is_a_gains_recolour_does_not_read_as_a_tint`

`drop`：其余 80 条是 joint family、zone moments/dials、zoned colour gains、atmosphere
shrink、rim/boundary readings、quality-gate 数学、field/confidence、segmentation input
prep、loopback arbitration、tint 读数与 pinned-field 的私有求解器断言；公开 zoned fit
只验收 attach/refuse 的粗结果。

## Fit：main fit suite（159 条）

`fit/tests.rs` 是 fit 的私有求解器/校准大本营。公开 `fit_workflow` 已覆盖 identity、
engine round trip、hazy、warm rocks、illuminant change、structure disclosure、bands
与 calibration base 的交付结果；本文件逐条映射尚未完成，不能按批次默认 `drop`。

已裁决 19 条 `blocked`：

- `a_full_mode_white_balance_ships_only_where_the_target_cells_vouch_it`：公开 illuminant-change 测试覆盖 WB move；cell-vouch 限制需要能区分 vouch/refuse 的公开 fixture。
- `hazy_to_clean_fit_stays_sane`：公开 hazy 测试覆盖交付改进；极值滑杆与 per-band 约束需要公开 fixture。
- `foreign_hue_veto_measures_real_canyon_reconstruction`：公开 warm-rocks + hazy 覆盖交付结果；unsupported-pixel veto 需要公开反例。
- `fit_budget_default_is_byte_identical_to_pre_f1`：默认 recipe 在 legacy/F1 路径上应一致；需要公开 fixture 驱动两条路径。
- `a_white_balance_is_vouched_along_chromaticity_not_the_full_direction`：WB 应按 chromaticity 而非 full direction 被 vouch；需要公开 fixture。
- `a_white_balance_refused_on_size_ships_at_the_share_the_cells_vouch`：尺寸拒绝时应按 cells vouch 的 share 出货；需要公开 fixture。
- `a_band_that_became_two_sided_once_the_light_was_corrected_is_admitted_by_the_cells`：修正光源后应 admit 该 band 并不再 refuse；需要公开 fixture。
- `wb_default_strength_is_byte_identical_to_head`：默认强度 recipe 应逐字节保持；需要公开默认 recipe fixture。
- `a_pair_that_changed_no_pixel_chromaticity_persists_no_cast`：无 chromaticity 变化的 pair 不应留下 cast；需要公开 fixture。
- `a_split_tone_goes_to_the_grade_wheels_and_not_to_the_white_balance`：split tone 应走 grade wheels 而非 WB；需要公开 fixture。
- `the_grade_wheels_obey_the_strength_budget`：grade-wheel saturation 应遵守 strength budget；需要公开 fixture。
- `high_strength_discloses_instead_of_withholding`：高 strength 应披露 veto 而非 withhold；需要公开 fixture。
- `frame_regression_law_holds_at_strength_one`：strength 1 不应让 frame 变差；需要公开 fixture。
- `rescoring_round_trips_fractional_strength_and_budget`：rescore 应携带 fractional strength note；需要公开 fixture。
- `rescoring_re_derives_the_high_strength_veto_disclosure_and_its_cap`：rescore 应重导 veto disclosure 与 confidence cap；需要公开 fixture。
- `cast_admission_disclosure_tracks_strength_budget`：cast admission note 应跟随 strength budget；需要公开 fixture。
- `early_exit_atmosphere_report_keeps_the_strength_cap`：atmosphere report 应保留 strength cap/note；需要公开 fixture。
- `confidence_tracks_measured_error_under_the_strength_cap`：confidence 应随 measured error 并受 cap；需要公开 fixture。
- `robust_rejection_reaches_the_disclosure`：robust rejection 应带百分比进 note；需要公开 fixture。

已裁决 50 条 `drop`：前三条是私有 budget/estimator；另加 `a_sliver_the_other_way_does_not_veto_the_white_balance`、`the_white_balance_takes_only_the_colour_change_every_tonal_region_shares`、`global_cast_is_measured_when_every_band_is_one_sided_and_consistent`、`opposed_band_rotation_is_still_withheld`、`cast_ratio_is_pinned_to_head_at_default`、`wb_rotation_budget_opens_linearly_with_strength`、`synthetic_full_region_wb_rotation_exceeds_seventy_percent_budget`、`the_joint_veto_is_wired_at_both_terminal_sites`（源码扫描）、`a_flat_side_reads_through_the_energy_term_alone`、`an_hsl_move_is_not_a_detail_only_companion`、`unsupported_knots_cannot_pull_the_solve`、`the_spline_refinement_follows_a_bend_the_knots_cannot_see`、`robust_regression_downweights_invented_target_content`、`the_fit_models_the_same_weighted_engine_it_renders_against`、`content_divergence_is_calibrated_on_every_shipped_showcase_asset`、`the_coarse_reading_is_a_second_scale_not_a_more_forgiving_one`、`same_content_evidence_diagnosis_reports_cornwall_support_and_terminal_readings`、`the_field_remap_is_identity_under_an_identity_field`、`a_confident_shift_field_recovers_the_pairs_the_shift_broke`，以及 28 条 CDF/quantile/rank/evidence-geometry/projection-search/rotation-gate/calibration-budget 私有数学（见 TSV）。

3 条 `external-gate`：`a_rescore_measures_against_the_base_the_caller_names`、`p36_fixture_recovers_the_lightroom_exposure_anchor`、`p36_full_rescore_round_trip_keeps_structural_evidence_absent`（calibration corpus）。

已迁移 6 条 `rewritten`：`evidence_gating_does_not_regress_any_shipped_showcase_pair` → `evidence_gating_does_not_regress_the_shipped_showcase_panels`；`the_provider_is_consulted_only_on_a_content_divergent_pair` → 同名公开测试；`an_atmosphere_report_states_the_population_its_white_balance_came_from` → 同名公开测试；`ordinary_same_content_roundtrip_remains_in_full_fit_mode` → `ordinary_same_content_relight_remains_in_full_fit_mode`；`the_white_balance_path_starts_at_as_shot` → 同名公开测试；`the_haze_correction_is_never_projected` → `a_haze_correction_is_admitted_and_never_projected`。Mutation：provider 门从 `mode == Atmosphere` 改成恒真 → provider 测试红；Atmosphere population note 改成 UNPAIRED → atmosphere 测试红；`fit_recipe` 的 base 预置 `temperature_k = 5500` → as-shot 测试红；`earns_projection` 强制返回 Some → haze 测试红；四次恢复后 `src/` 均无 diff。

其余 81 条保持 `open`：它们是 WB/atmosphere/cast projection/mixer/hand-off/budget/
quantile/rank 等私有求解器与校准断言。下一步按公开 fit_workflow 的 8 条交付测试逐条
映射；能映射的改 `rewritten`，纯私有数学 `drop`，只有公开测试确实没覆盖的产品行为
才留 `blocked`。不在没有逐条证据时批量删除。

## 当前公开引擎基线

以下当前测试文件已按新原则重写 main 中的一批底层事实。它们进入本审计的基线，但
本表不把整份 main 文件自动标为 `equivalent`；具体映射仍以本文件已裁决条目和
`docs/TEST_GAP_CHECKLIST.md` 的 premise/act/assert/mutation 记录为准。

| 当前文件 | cases | 主要公开行为 | 对应 main 家族 | 尚未因此勾销 |
| --- | ---: | --- | --- | --- |
| `tests/product_behavior.rs` | 114 | recipe/LensBlur clamp+JSON、local activity gates、XMP 基础 round-trip、输出拒绝/发布、RAW/baked source dispatch 与 working cap、baked/mask-raster frame marker/拒绝/采样/删除时序、mask 几何 clamp/loader+writer 总预算/guided-refine guards+seam、pixel-layer preview/export/persistence、BasePart/float-thumbnail、p39/real-base-look external gates、公开 render/decode/segment/pipeline 文件结果 | Recipe、Pipeline、Render、XMP、Decode、Segment、Jobs | main 的私有 solver/parser helper、平台路径矩阵 |
| `tests/render_behavior.rs` | 67 | 中性像素、dehaze/HSL target+grey gate、局部 Hue/Sharpness/Temp/point colour、mask tint activity/Oklab/window/wheel/external gate、brush turn/kernel/flow/screen/support/inert/inversion、锐化/曲线/色彩分级、mask shapes、profile CA 逐通道/rest pair、straighten、vignette 单 pass 合成、base curve 顺序/端点/profile-name independence、creative Look tone 隔离/monochrome、retouch ellipse/brush 成片/plan metadata/orientation round-trip、HDR gate/shoulder/depth/Clarity、lens-blur focus/halo/scale/depth+protect errors、mask 错误交付 | Render 公开像素 | RAW camera profile 与真实 Lightroom 图像语料 |
| `tests/domain_behavior.rs` | 108 | session/describe/embed、face、retouch、stack、色彩、几何、共享坐标映射往返/CA 无关、camera-base known/identity/inability/sparse/texture/frame/corner selection、外部 XMP 形状 | Render、XMP、Face、Stack、Advisor、Embed | 真实 RAW camera preview gate 与未映射复杂 mask composition |
| `tests/openai_models_behavior.rs` | 15 | model picker 分类、响应资源边界、Venice/OpenRouter capability | OpenAI models、Settings | 真实远端可用性与 provider 账单/权限 |
| `tests/recipe_library_behavior.rs` | 16 | recipe CRUD、命名边界、portable losses、XMP import | Recipe library、XMP | GUI 菜单可见性与跨进程权限错误 |
| `tests/adobe_behavior.rs` | 7 | Adobe roots、递归资源 walk、budget | LCP、DCP | 真实安装目录权限与损坏资源内容 |
| `tests/panic_guard_behavior.rs` | 3 | recoverable scope、nesting、panic unwind | Decode、GUI workers | OS/GUI panic reporter 的进程级呈现 |
| `tests/xmp_behavior.rs` | 40 | payload/namespace round-trip、recipe/raster ceilings与共享loss、photo-less safety/merge、native composition/bitmap disclosure、role fallback/intent、external edit reconciliation、raster materialization/cleanup、portable raster paths、Lightroom base reconciliation、Lightroom fixture gates、coverage | XMP、Render masks | 未提供 fixture 时的真实 Adobe rewrite gate |
| `tests/xmp_external_contract_behavior.rs` | 223 | global/local round-trip、global representation/disclosure、foreign WB/XML、attribute forms/control-character round-trip、curve item spelling、crop integrity/straighten carrier、RetouchAreas ownership/fill/donor/ellipse/brush execution、HDR/SDR wire contract and measured fixture、Detail amount-gated companions、portrait radial/brush/framed-document orientation、photo-aware orientation/handedness/orientation-only geometry/loss reconciliation、reader-visible orientation merge/disclosure、inline brush base/component/CRS fixed-point/nesting/scope/refusals/token budgets、range-mask intersection/global CRS/pre-rename compatibility、nonfinite/curve/wheel refusals、HSL/ColorGrade blocks、foreign-preserving scoped merge/CDATA/nested masks、pathological XML correctness/resource bounds、creative Look isolation/scope fallback、mask merge/preservation/replacement/composition/value-boundary/local-slider/bookkeeping/era ownership、namespace scope/refusal/hardening、resource bounds、profile strength、AI component/write-back/vocabulary/scope、declared-frame geometry、rotation/inversion/roundness payloads、MaskBrushTable refusals/budgets/isolation/order/merge/survivors、Lightroom radial/P04/orientation/brush-corpus external gates | XMP public format/compatibility | deep-nesting public merge and private registry architecture remain open; real Lightroom/P04/orientation/brush-corpus gates require external fixtures |
| `tests/xmp_pair_behavior.rs` | 7 | extension case、mirror/flat/sibling discovery、优先级、absence fallback | XMP pairing | 大小写敏感卷上的同stem双扩展名竞争 |
| `tests/jobs_behavior.rs` | 15 | Sequencer stdout、pool positional/exactly-once、memory/survey budgets | Batch、Eval、资源边界 | Windows real-RAW peak threshold gate |
| `tests/stack_align_behavior.rs` | 12 | affine、warp/coverage、registered merge parity、local parallax、small-grid survival | Stack alignment、Noise merge | 真实相机 burst/focus sweep 外部语料 |
| `tests/stack_merge_behavior.rs` | 13 | focus、fusion weights/pyramid、noise/ghost、HDR structure/colour/noise/shoulder/headroom、front door | Stack merge、Pyramid | coverage injection |
| `tests/store_behavior.rs` | 102 source / 100 macOS | stable key identity/alias/bounds、atomic commit、locks、crash/clear/version-delete recovery、revisions、variant identity/member/edit-state joins、full legacy migration/suppression、XMP ordering/handoff、cross-platform safe raster paths、version snapshot/delete semantics、ownership | Store | Windows key aliases、remaining adoption crash races、lossless version XMP public read |
| `tests/properties.rs` | 10 | clamp 幂等、XMP scalar round-trip、lens/CA/warp 往返、非渲染 tier 不动像素、worker budget | Recipe、Render、Advisor、Jobs | 等价变换以外的实际成片结果 |
| `tests/decode_behavior.rs` | 13 | 合成 RAW 转向、as-shot WB finite/zero/no-matrix、校准 matrix/AsShotNeutral/第四系数拒绝、sub-black demosaic、RAW plane 资源拒绝、Sony corpus external gate | Decode、Render/as-shot | 真实相机语料gate未在当前机器执行、平台 codec gate |
| `tests/denoise_behavior.rs` | 6 | identity、适用性、sidecar 成功/缺失/超时、进程组清理 | Denoise、Process | 真实模型质量与 GPU/平台行为 |
| `tests/process_behavior.rs` | 1 | 杀 sidecar 进程组同时回收孙进程 | Lib/process、Denoise | Windows Job Object 分支 |

这些 case 数只说明本次提交 inventory，不是质量得分。每个已有 mutation 的具体故障
与红灯位置登记在 `docs/BEHAVIOR_PROTECTION.md`；没有 mutation 证据的 main 断言仍
不能靠本表宣称已保护。

## 当前外部边界基线

| 当前文件 | cases | 公开边界 | main 信息来源 |
| --- | ---: | --- | --- |
| `tests/cli_behavior.rs` | 3 | 真实 `autoshade decode/apply` 子进程、文件交付、源图不可覆盖 | `src/main.rs`、Pipeline/Render |
| `tests/mcp_behavior.rs` | 2 | 真实 stdio initialize/tools/list/frame.read 与根目录逃逸拒绝 | `src/mcp.rs` |
| `tests/library_behavior.rs` | 2 | reference build 增量复用、sidecar settings 只有在实际成片相近时附加 | `src/library/**` |
| `tests/judge_behavior.rs` | 2 | fake completion 边界下成功解析、typed failure、密钥不泄漏 | Advisor/Judge/Harness |
| `tests/generative_behavior.rs` | 2 | fake Comfy CLI 协议下完整 PNG 发布、失败不留 partial | Generative/Comfy |

这些 fixture 只替代外部网络、模型或付费系统；被测命令、进程协议、解析与文件发布
均走真实产品入口。逐 case mutation 证据见 `docs/BEHAVIOR_PROTECTION.md`。它们不
替代真实付费/模型质量 gate，也不把 Comfy 并发 collision 或 Harness 部分提交缺陷
解释成已解决。

### HTTP / Serve

- 当前入口：`tests/serve_behavior.rs` 与 `tests/http_*/mod.rs`
- 默认 gate：53 passed，7 ignored。
- 显式资源 gate：两个真实 256 MiB request case 与“999 次失败后 heal 容量恢复”
  case，`scripts/http_resource_battery.sh` 实测 2 + 1 passed。

默认套件覆盖真实 `autoshade serve` 子进程、session/image capability、revision
并发、save/reset/import、Analyze、settings、library、Fill、Heal、Stack、Export 和
Download 的公开 HTTP 结果。下列 ignore 不得混成“核心行为已绿”：

- `print_develop_directory_fixture`、`record_generated_pixel_source_fixture`：父测试
  启动的 fixture worker，不是独立产品 case。
- Harness 部分提交后失败：已知生产缺陷，保留确定性红灯与启用命令。
- 同时 Comfy Fill：已知临时路径 collision，保留红灯与启用命令。
- 三条资源 case：由显式 battery 执行，本轮已绿。

HTTP case 的具体 mutation 与公开失败结果登记在 `docs/HTTP_BEHAVIOR_AUDIT.md` 和
`docs/BEHAVIOR_PROTECTION.md`；该套件通过子进程执行，因此 llvm-cov 未合并
`serve.rs` profile 不能反向证明这些行为没执行。

## 明确不迁移的旧机制

以下机制发现即逐 case 归入 `lint` 或 `drop`，不能复制到当前测试：

- `gui_source()`、`gui_function()`、`include_str!` 读取 Rust 源码。
- `src/bin/gui/tests/architecture.rs` 中按字符串查导入、函数或调用点。
- 直接断言 `AutoShadeApp` 私有字段、私有 helper 或调用顺序。
- `#[cfg(test)] TestSeams` 暴露 rect、enabled 状态或替换被测对象内部执行。
- `cfg(test)` 强制展开面板或改变真实运行行为。

其中架构意图若有价值，必须由现有或新增的编译器、Clippy、类型或可见性边界接管；
无法机械表达的保持 `open` 或代码评审项，不能因为旧测试读取源码就默认删除其剩余
产品行为断言，也不能再建源码正则扫描器。

## 待处理顺序

顺序按产品故障后果和公共入口组织，不按覆盖率或旧 case 数量：

1. Fit / Fit Zoned 的公开交付 recipe、实际渲染、拒绝披露与 sidecar 往返。
2. Render 的最终像素、几何、蒙版、色彩和资源上限。
3. Store / Pipeline / XMP 的原子文件结果、恢复、兼容和部分失败。
4. Decode / Denoise / Stack / Segment / Generative 的外部边界与失败清理。
5. Serve / CLI / MCP 的进程级公开协议。
6. GUI 的可见状态与真实工作流，使用 `egui_kittest`，不再直接构造私有状态。
