<!-- =============================================================================
EH3D-PHOENIX-LASER
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_PHOENIX_LASER_BANNER.svg" alt="EH3D-PHOENIX-LASER banner" width="100%">
</p>

# <img src="images/brand/icon-64.png" alt="" width="40" height="40" align="absmiddle"> EH3D-PHOENIX-LASER
<p align="center"><a href="README.md">🇺🇸 English</a> | <a href="README_spa.md">🇪🇸 Español</a> | <a href="README_fra.md">🇫🇷 Français</a> | <a href="README_ita.md">🇮🇹 Italiano</a> | <a href="README_deu.md">🇩🇪 Deutsch</a> | 🇨🇳 <b>中文</b> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### 从图像进行激光雕刻，从图纸进行切割：抖动、光栅 G 代码、SVG 和 DXF 轮廓以及校准网格

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.3.0-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
</p>

---

**诚实性检查 - 今天实际能运行的内容：**一个 Rust 库和一个命令行程序（`phoenix-laser`），带有 1659 个在计算机上运行的测试：它通过抖动把图像变成点，并写出逐行烧蚀、带动态功率和过扫的激光 G 代码；读取 SVG、DXF 和 LBRN2 图纸，写出切割其轮廓的 G 代码（先切内部轮廓，考虑光束宽度，带连接桥，可多道），并用线条雕刻其图形，每个图层的设置放在文件中；烧蚀文字、二维码和条形码；按机器的限制检查程序；并写出功率对进给的测试网格。它有一个窗口（用 `--features gui` 构建），即套件的停靠面板框架，有十三个面板和四个工作区，可打开图片或图纸，显示激光路径，允许修改设置并导出 G 代码；窗口还没有人在屏幕上看过。LBRN2 工程读取器用某激光器厂商的十二个真实工程测量过（十二个都能读取，其中唯一的图片会被解码并逐点雕刻；它们的 y 轴方向从未用真实零件确认过）。它还可以把程序发送到 EH3D 服务器的激光插件，并跟踪、暂停或停止作业（`phoenix-laser server`），只针对服务器的替身测试过。**这里没有任何内容在真实激光器上运行过**：用这些工程或其他任何东西做出的东西都没有在机器上切割或烧蚀过。

---

> **安全状态：** 本程序自身不驱动任何机器，也不是安全系统：它写出 G 代码、检查它，并可把它发送到 EH3D 服务器的激光插件，该插件默认只模拟激光，也可设置为驱动真实的 GRBL 控制器（`laser_grbl_jobs`，默认关闭；未在机器上试过）。它的输出在机器上运行之前必须由人检查；这里的任何内容都没有在真实硬件上运行过。


## 📋 速览

| | |
|---|---|
| 版本 | `0.3.0` |
| 成熟度 | 可用 |
| 测试 | 1659 |
| 技术栈 | Rust |
| 真实硬件 | 未试过：这里的任何内容都没有在机器上运行过 |

**跳转到：** [概述](#-概述) · [架构](#-架构) · [快速开始](#-快速开始) · [测试](#-测试) · [结构](#-仓库结构) · [相关项目](#-相关项目)

## 🚦 项目状态

每一行是本仓库的一个部分，灯号表示它今天做到了哪一步。内容依据仓库能够展示的证据（测试、构建、运行），而不是计划。

🟢 已完成并验证 · 🟡 可用，有已知限制 · 🟠 部分完成或尚未验证 · 🔴 未完成或不可用

| 领域 | 状态 | 在这里的含义 |
|---|---|---|
| 核心 | 🟡 | 用抖动把图像变成点，并写出逐行烧蚀、带动态功率和超程的激光 G 代码；读取 SVG 和 DXF 图纸并按图层切割或雕刻（轮廓排序、光束宽度、连接桥、遍数、填充）；还有功率对进给的测试网格；已在计算机上用正常和损坏的输入测试，没有用一批真实文件检查。 |
| 命令行 | 🟡 | `phoenix-laser`（`engrave`、`calibrate`、`info`、`cut`、`vector`、`layers`）运行与库相同的函数并打印结果；每个错误都以消息和非零退出码返回。 |
| 测试 | 🟡 | 1659 个测试通过（`cargo test`），包含正常情况、边界情况和损坏的输入。 |
| 安全 | 🟡 | 纯安全 Rust（`forbid(unsafe_code)`）：处理收到的文件时不会 panic，错误的值会返回带原因的错误。 |
| 窗口 | 🟠 | 已编写（egui，`--features gui`），作为套件的停靠面板框架：打开或拖入图像或 SVG、DXF、LBRN2 图纸，查看激光路径（切割为单一颜色，空移变淡），编辑图层表，文字、二维码、条形码、标记、取景框和焦点模式，校准网格，缩放与平移，估算时间，检查，报告，发送到服务器，导出；其逻辑已测试，但还没有人在屏幕上看过。 |
| 真实硬件 | 🔴 | 未试过：这里的任何内容都没有在机器上运行过。 |
| 文档 | 🟡 | 八种语言的 README、更新日志，以及由 `docs/` 绘制的两张图。 |

## 🎯 概述

* **图像**（`eh3d-image`）：PNG（灰度、彩色、透明，8 或 16 位）和 PGM（文本和二进制）被转为灰度，透明部分按白色处理，并限制尺寸，恶意文件无法要求数 GB 内存；`resize` 对像素取平均，使一个点与光斑一样大。
* **点阵**（`src/dither.rs`）：阈值，或 Floyd-Steinberg、Atkinson 误差扩散；测试检查灰度的深浅得以保持（中灰烧约一半的点），白色什么都不烧，黑色全部烧。
* **激光**（`src/raster.rs`、`src/calibrate.rs`）：逐行，先从左到右再从右到左，移动时 `M4` 加 `S0`，烧蚀处用所选功率，过扫为固定值或由加速度算出（v 的平方除以 2a），并提供每列一个功率、每行一个进给的方块网格，用来找到适合某种材料的参数。
* **每个 G 代码文件的文件头和数字**（`src/gcode_out.rs`）：文件以注释行开头，写明生成器及其版本、单位（mm，G21）、所用图片及其 SHA-256，以及工具（激光及其功率）；校准网格则注明没有来源。数字只有一种写法（最多三位小数，没有 `-0`），不是有限数的值会被拒绝，而不会被写成 `NaN` 或 `inf`。随后程序以 `G21`、`G90`、`G54`、`G94` 开头。`G54` 会改变机器当前使用的原点：运行前请先设置第一工件坐标系的零点。除非添加 `--replace`，任何命令都不会覆盖已存在的输出文件。
* **`--dry-run`：** `engrave` 计算结果并统计（点数、行数、段数、烧蚀长度、时间），但不写入输出文件（此时可省略该文件）。
* **图纸**（`src/svg.rs`、`src/dxf.rs`、`src/flatten.rs`、`src/vector.rs`）：SVG 的安全子集（含全部命令的路径、图形、变换、分组、单位，以及对同一文件中元素的 `use`）和 DXF 的实体（直线、带圆弧的多段线、圆弧、圆、椭圆、样条、带插入的块、单位）被转换为毫米图形；脚本、图像、对其他文件的 `use`、已声明的实体和一切未知内容会被跳过或拒绝，大小、深度、元素数（`use` 引入的也计入）和点数由设置限制，指回自身的 `use` 是错误，曲线在容差内变为直线段。
* **切割与雕刻**（`src/order.rs`、`src/offset.rs`、`src/cut.rs`）：图形按图层（DXF）或颜色（SVG）分组；每组按各自的设置切割（合并零散线条，先切位于其他轮廓内部的轮廓，空移最短，在正确一侧扣除光束宽度，保留连接桥，焦点逐遍推进的多遍切割）或雕刻（闭合图形按角度用线条填充，奇偶规则）。`phoenix-laser layers DRAWING --accel A` 还会给出每个图层的用时（按磁头在每个拐角以 `A` mm/s2 减速和加速计算，并给出其中激光烧蚀的时间），由程序预览统计。
* **设置文件**（`src/vconfig.rs`、`docs/vector-settings.md`）：所有调整过的值（读取器的限制、机器、各图层的设置）都在一个逐行检查的纯文本文件里；代码中没有这些值。
* **对焦测试**（`src/calibrate.rs`，设置文件中的 `[focus]`）：`phoenix-laser focus` 在不同的高度各烧一条短线，排成阶梯，最清晰的那条线显示光束的焦点位置；高度步进没有默认值（哪个方向向下取决于机器），功率服从功率上限，并且机头最后回到第一个高度。加上 `--powers 10,20,30`（最多 10 种功率）则改为烧刻对焦网格：同样的线条每种功率一列并排，从而可以读出在焦点高度烧出最细线条的功率；头每个高度只去一次并烧完该行的所有列，每种功率都遵守功率限制。
* **材料测试网格**（`src/calibrate.rs`，设置文件中的 `[calibrate]`）：`phoenix-laser calibrate --material 名称 --materials 文件` 围绕库中材料给出的值分配网格的功率和速度，保持在限制之内且不重复；`--labels` 用笔画字体在方块旁烧出每列的功率和每行的速度，之后可以直接在材料上读取网格；超过限制的材料会被拒绝，绝不会被降低。 使用材料时默认会烧出数字（`--no-labels` 可去掉），梯度的最小功率和最小速度是键 `min_power_percent` 和 `min_feed_mm_min`。
* **文字**（`src/text.rs`，设置文件中的 `[text]`）：`phoenix-laser text OUT.nc --text 文字` 用程序自带的笔画字体（大写字母、数字、空格和 `. , - + / : ! ? ( ) = _ '`、符号 `" # $ % & * ; < > @ [ ] \ | ° ± µ €`、带重音的大写字母和 `Ø Å ß ¡ ¿`；小写按大写烧刻，换行开始新的一行）烧刻名称、序列号或标记，无需字体文件。大写字母的高度、字母与行的间距、功率、速度和遍数都是设置；字体中没有的字符、超过 `max_chars` 个字符的文字、超过 `max_height_mm` 的高度、超出上限的功率或速度，或会超出台面的作业都会被拒绝而不会被裁剪，文字也绝不会写入程序的注释中。多行文字的各行可以左对齐、居中或右对齐（`--align`），文字可以按镜像烧刻，用于玻璃或亚克力的背面（`--mirror`），烧刻时间超过 `max_minutes` 的任务会被拒绝。
* **二维码**（`src/qr.rs`，设置文件中的 `[qr]`）：`phoenix-laser qr OUT.nc --text 数据` 把数据烧刻成程序自带的二维码（1 至 4 版，每边 21 至 33 个模块，字节模式，带四个级别的 Reed-Solomon 纠错和罚分最低的掩码），方法是用线条填充每个深色模块；该符号在所有版本和级别上都用独立的解码器读回验证过，测试也用自己的读取器读回。模块边长、线距、级别、功率、速度、道次和限制都是设置；超过 `max_bytes` 的数据、超过 `max_version` 的版本、大于 `max_size_mm` 的符号、超过 `max_lines` 次移动的填充、超出限制的功率或速度，或超出工作台的作业都会被拒绝，绝不裁剪或缩小，数据也绝不会写进程序的注释里。`--print` 以文本显示该符号。以下均默认关闭：`--invert` 改为烧刻浅色模块（用 `--border-modules` 可在周围加烧刻边框），`--mirror` 烧刻镜像，用于玻璃或亚克力背面，`--overscan-mm` 在关闭激光的情况下让机头在每条线前后助跑（若会超出台面则被拒绝），烧刻时间超过 `max_minutes` 的任务会被拒绝。
* **条形码**（`src/barcode.rs`，设置文件中的 `[barcode]`）：`phoenix-laser barcode OUT.nc --text 数据` 把数据烧刻成程序自带的 Code 128 条形码（空格到 `~` 的字符用 B 集，只含偶数个数字的文本用宽度减半的 C 集，并带校验符），方法是沿高度方向用线条填充每个条；测试用自己的读取器读回，但尚未用扫描器读取过。最窄条的宽度、高度、线距、功率、速度、道次和限制都是设置；不可打印字符的字节、超过 `max_chars` 的字符数、宽于 `max_width_mm` 的条形码、超过 `max_lines` 次移动的填充、耗时超过 `max_minutes` 的烧刻、超出限制的功率或速度，或超出工作台的作业都会被拒绝，绝不裁剪或缩小，数据也绝不会写进程序的注释里。`--mirror` 烧刻镜像，用于玻璃或亚克力的背面。
* **交叉填充**（`src/cut.rs`，图层中的 `hatch_cross`）：设为 `hatch_cross = on`（或在 `vector` 与 `trace` 中使用 `--cross`）的 `engrave` 图层，会在每一遍中用与第一组线成直角、间距相同的线再填充一次，线数上限对每一组都适用；图层列表给出的每平方毫米能量会翻倍，预览和程序检查把它当作任何其他程序来处理。
* **围绕多个图形的一条线**（`src/offset.rs`，`phoenix-laser outline`）：`outline DRAWING OUT.svg|dxf --offset MM` 把图纸中每个封闭图形（或 `--layer NAME` 的图形）向外移动指定距离，并把移动后的图形合并成一条外轮廓线，因此标志和它的圆环只有一条切割线；该线连同图纸一起写出（用 `--outline-only` 则单独写出），放在单独的图层中，颜色为红色。合并时在每条边遇到另一条边的地方将其切开，保留不在其他图形内部的部分，并把结果的面积与各图形核对，所以出错的线会报错；图形的孔不会包含在内，边总数超过 20000 条会被拒绝。已用为测试编写的图纸和网格上的随机方块试过；没有切割过任何东西。
* **分成多个区域的作业**（`src/job.rs`，`phoenix-laser split`）：`split DRAWING OUT.nc --zone W,H` 先算出 `cut` 的程序（图层、切缝、连接桥、遍数和焦点均按设置），再把它切成由 W × H mm 区域组成的网格的各区域程序，用于比床面大的板件，或在各部分之间在机头下移动的作业：每个区域写成 `OUT-rRcC.nc`，并经过平移，使其在第一个区域被雕刻的位置上雕刻。跨过两个区域之间分界线的移动在分界线处被切开，沿分界线的移动只雕刻一次，机头在关闭激光的情况下移动到每一部分的起点，焦点在每个区域中重新设置；在写出第一个程序之前会检查所有程序，能放进一个区域的作业、超过 400 个区域或边长不在 1 到 10000 mm 之间的设置会被拒绝。已用为测试编写的图纸和随机作业试过（各区域雕刻长度之和等于整体长度）；没有切割过任何东西，在分界线处也不会针对光束宽度或材料间隙做任何处理。
* **图纸的对象** (`src/objects.rs`, `phoenix-laser objects`)：SVG、DXF 和 LBRN2 读取器给出的每个图形都带有其所在文件中对象的标识 (SVG 元素的 `id`、DXF 实体的句柄前加 `h`、工程中图形的位置前加 `o`；重复的标识会加上 `~2`、`~3`)，同一文件每次读取都得到相同的标识，文件提供名称时也带名称 (SVG 元素的标签)；`objects DRAWING` 会连同图层和尺寸一并列出。这是单个对象设置的基础；仅此本身不会改变任何东西。
* **单个对象的设置** (`src/objects.rs`, `docs/objects-contract.md`)：在 `cut`、`vector` 和 `split` 上使用 `--objects FILE` (每个对象一个 `[object ID]` 段) 和 `--object ID=power:20,passes:2`，可更改由 `objects` 列出的标识所指定对象的功率、速度、道数、模式或图层。对象只能比其图层更安全：功率不能超过图层的功率，速度不能低于图层的速度，道数保持在机器上限内，且任何值都不能超过配置或材料的上限；不允许的值会产生带稳定代码 (`PHOENIX-LASER-OBJ-...`) 的错误，当作业设置 `on_excess = clamp` 时则带说明地回到上限。有自身设置的对象是其图层各工序之后多出的一道工序，程序与其他程序一样接受检查。文件在大小、行数和覆盖数量上有限制。面向服务器和客户端的契约建议见 `docs/objects-contract.md`；窗口尚不能编辑覆盖。
* **作业边框**（`src/frame.rs`，设置文件中的 `[frame]`）：`phoenix-laser frame` 根据尺寸或 G-code 程序烧蚀范围的外框，写出在激光关闭状态下描出作业矩形的程序，让人看到作业会落在哪里；微弱的指示功率每次都需要 `--confirm-laser-on`，上限 5 %（可由 `[frame]` 的 `max_pilot_percent` 修改），并服从功率上限，超出工作台的边框会被拒绝。
* **定位标记**（`src/frame.rs`，设置文件中的 `[marks]`）：`phoenix-laser marks OUT.nc --size W,H` 以较低功率在作业矩形的每个角（在边上，或在外侧 `margin_mm` 处）烧刻一个 L 形，加上 `--centre-cross` 还会在中心烧刻十字，使材料可以放回同一位置，并让第二次作业与第一次对齐。与在激光关闭时描框的边框不同，标记是真正烧刻的：功率和速度遵守机器的限制，长于矩形一边一半的臂，或会超出工作台的标记，会被拒绝，绝不裁剪。臂长、边距、功率、速度和道次都是设置。`phoenix-laser align PICTURE.pgm --size W,H --px-per-mm S` 在从正上方拍摄的床面图片中找出标记，并说明它们偏离应有位置多远（要加到作业原点上的偏移和旋转）；缺少标记、偏得太远或转得太多的图片会被拒绝；它只在 `--simulate` 绘制的图片上试过，从未在真实相机上试过。
* **预览**（`src/preview.rs`）：`phoenix-laser preview` 读取 G-code 程序（自己生成的或其他程序的），输出移动、烧蚀和空移的长度、范围、功率，以及计入拐角减速的时间；对看起来危险的情况发出警告（快速移动时激光开启、没有进给、功率超过满功率、工作超出工作台、没有结束），并把路径画成 SVG；测试会读回雕刻写出的程序并核对同样的长度。加上 `--laser-watts W`（激光满功率时的功率）后，还会给出程序烧刻的能量（每次移动的功率按 `--smax` 的比例乘以其烧刻时间）及其平均功率。
* **材料库**（`src/materials.rs`、`examples/materials.cfg`）：每种材料和加工方式适用的值（`[material 名称]`：功率、速度、遍数、焦距步进、光束宽度、填充线、点大小、抖动和色调曲线）只需写在一个文本文件里，用 `--material 名称 --materials 文件` 选用；命令行选项优先于它，功率上限对两者都有效。`phoenix-laser materials 文件` 列出材料库。
* **功率上限**（`src/safety.rs`、`[machine]` 中的 `max_power_percent`、`--max-power`）：功率超过上限的程序会被拒绝，错误信息指出图层或选项，绝不会悄悄调低；在文件或选项另有指定之前，上限是 100 %。
* **机器配置文件**（设置文件中的 `[profile NAME]`，`--profile NAME`）：拥有两台机器、或更换激光模块的人，可为每台保存一个配置（工作台行程、功率上限、速度上限、满功率数值和瓦数）；所选配置即为机器，`--max-speed` 与 `--max-power` 并列：超过上限的速度会被拒绝，绝不会被悄悄降低。
* **从图像提取轮廓**（`src/trace.rs`，设置文件中的 `[trace]`）：`phoenix-laser trace` 沿着徽标、剪影或模板的轮廓走，而不是逐点烧蚀；灰度按阈值划分，用亚像素精度的 marching squares 找到边界，简化到没有任何点离线超过 `simplify_mm`，并丢弃小斑点；结果是图纸的一个图层，使用相同的设置和相同的检查进行切割（或用线条填充），图像大小、边界片段、轮廓和点数都有上限。
* **窗口中的色调、材料和上限**（`src/window.rs`）：色调曲线的输入框（伽马、对比度、亮度、反相和自动色阶）使用与命令行相同的函数处理图像；材料库从文件加载（或由 `PHOENIX_LASER_MATERIALS` 指定），选择一种材料会填入功率、速度、点大小、抖动、色调以及图纸中每个图层的输入框；功率和速度上限同样是输入框，超过上限的值会被拒绝，绝不会被降低。初始值来自设置文件（`[tone]`、`[machine]`）。
* **窗口中编辑材料**（`src/window.rs`，`src/materials.rs`）：材料部分可以编辑、复制、根据输入框（功率、速度、点径、过扫、抖动和色调曲线）新建和删除材料，也可以新建材料库；文件的每个键都有一个输入框接收数值，保存时该材料的段落会在原位置重写（新材料则追加到末尾），不会改动注释、空行、顺序、换行符或其他材料。超出范围的值、为空、过长或已被使用的名称、不是 UTF-8 或不是有效材料库的文件都会被拒绝，并指出键名，文件保持原样，绝不截断；删除需要再按一次，新材料库绝不会写在已有的文件上。
* **窗口中的对焦测试**（`src/window.rs`）：一种带有 `[focus]` 部分输入框的模式（第一条线的高度、步进、线的数量和长度、间距、速度和功率）；测试使用与 `phoenix-laser focus` 相同的函数计算，其功率和速度遵守上限，没有默认步进，因为哪个方向向下取决于机器，并且测试会移动 Z 的警告保留在备注中。 窗口中有一个填写网格功率的输入框（最多 10 个，用逗号分隔），填写后窗口会烧刻 `focus --powers` 的对焦网格：每种功率烧一遍线条，每种功率一列；此时不使用单一功率的输入框，大于 0 且不超过 100 之外的功率、超过上限的功率或数量过多都会被拒绝。
* **窗口中的文字**（`src/window.rs`）：一个带有文字输入框和 `[text]` 部分各输入框的模式（大写字母的高度、最大字高、字间距和行间距、功率、速度、道次和最大字符数）；文字由与 `phoenix-laser text` 相同的函数从机器原点算出，所以字体中没有的字母、超出限制的文字、超出机器限制的功率或速度，或超出工作台的作业（当设置文件给出时）都会被拒绝，状态栏会说明原因；它以 `text.nc` 写出，带有命令行的文件头。行对齐、镜像开关和最长时间也可在窗口中设置。
* **窗口中的二维码**（`src/window.rs`）：一个带有数据输入框、纠错级别选择和 `[qr]` 部分各输入框的模式（模块边长、线距、功率、速度、道次、最大字节数、最大版本和边长，以及最大烧刻移动次数）；符号由与 `phoenix-laser qr` 相同的函数从机器原点算出，所以放不下的数据、超出限制的符号、超出机器限制的功率或速度，或超出工作台的作业（当设置文件给出时）都会被拒绝，状态栏会说明原因；它以 `qr.nc` 写出，带有命令行的文件头。反相和镜像开关，以及边框、助跑和最长时间的输入框也在窗口中提供。
* **窗口中的定位标记**（`src/window.rs`，设置文件中的 `[marks]`）：一个带有矩形尺寸、每个 L 的臂长、边距、功率、速度和道数输入框以及中心十字开关的模式（设置文件会填入 `[marks]` 的各项）；标记由与 `phoenix-laser marks` 相同的函数从机器原点算出，比半边更长的臂、超过上限的功率或速度、或超出工作台的标记都会被拒绝，状态栏会指出输入框或原因。它以 `marks.nc` 写出，带有通常的文件头。
* **窗口中的 Code 128 条形码**（`src/window.rs`，设置文件中的 `[barcode]`）：一个带有数据输入框、镜像开关和 `[barcode]` 各输入框（最窄条宽、条高、线距、功率、速度、道数和各项上限；设置文件会填入）的模式；条形码由与 `phoenix-laser barcode` 相同的函数从机器原点算出，不是可打印文本或过长的数据、超过上限的条形码、超过机器上限的功率或速度、或超出工作台的作业都会被拒绝，状态栏会指出输入框或原因。它以 `barcode.nc` 写出，带有通常的文件头。
* **窗口中的边框**（`src/window.rs`，设置文件中的 `[frame]`）：一种在激光关闭状态下框出当前打开的图像或图纸的模式；边距、圈数和速度都是输入框。大于 0 的指示功率会开启激光，因此窗口会先询问，在用户回答“是”之前不会计算或写出任何内容，而且每次都要确认（更改输入框、更改模式或写出文件都会收回回答），并受 `max_pilot_percent` 上限、功率上限和工作台范围的约束。
* **窗口中的预览**（`src/window.rs`）：窗口算出的每一份 G-code 都由与 `phoenix-laser preview` 相同的预览统计（移动次数、烧蚀与空行程长度、按输入框加速度计算拐角的时间，以及看起来危险的情况，例如作业超出设置文件的工作台范围），任何来源的程序（`.nc`、`.ngc`、`.gcode`、`.gc`、`.tap`）都可以打开或拖入窗口查看其路径和备注。它只作为文本读取，从不执行，也不会再次写出。 激光功率可以在输入框中填写（设置文件和机器配置会从 `laser_watts` 填入；0 表示未知）：预览随后还会给出程序烧刻的能量及其平均功率，与 `phoenix-laser preview --laser-watts` 相同，不是 0 到 1000 之间的数的值会被拒绝。
* **窗口中的轮廓**（`src/window.rs`，设置文件中的 `[trace]`）：一种模式，用与 `phoenix-laser trace` 相同的函数描摹已打开图片的轮廓，并将其切割，或用线条填充其形状，作为名为 `trace` 的图层；输入框有阈值、简化和最小面积，另有一个浅色为墨迹的开关；功率和速度就是激光输入框中的值并遵守限制，图片的限制（`max_pixels`、`max_contours`、`max_segments`）来自设置文件，因此过于精细的图片会报错，而不是让程序变慢。
* **窗口中的机器配置**（`src/window.rs`，设置文件中的 `[profile NAME]`）：侧边栏中列出文件里的机器；选中的那个就成为机器，与 `--profile` 的做法一致，因此满功率值以及功率和速度上限的输入框会取它的值，配置的工作台尺寸就是边框和预览所检查的尺寸。配置省略的项来自 `[machine]`，文件中没有的配置不会改变任何东西，上限仍会拒绝超过它的功率或速度。
* **窗口中按材料生成的网格**（`src/window.rs`，设置文件中的 `[calibrate]`）：校准模式会列出库中的材料；选中一种后，网格会按与 `phoenix-laser calibrate --material` 相同的梯度围绕其功率和速度展开（有步数、范围、最小功率和最小速度的输入框，并被限制在它们与上限之间），开关会按其输入框的高度在方块旁烧出数字。不选材料时，仍是两个列表的网格，与以前一样。
* **窗口中的程序检查**（`src/window.rs`，设置文件中的 `[verify]`）：为查看而打开的 G-code 程序也会由 `phoenix-laser verify` 按窗口的限制和设置文件中的台面进行检查，侧栏会说明它是否通过（附 SHA-256 的开头）或哪里有问题；一个输入框保存关闭激光时允许超出台面的余程（默认 0，最多 100 mm），在台面之外烧刻的程序无论输入框如何设置都不会通过。
* **程序检查**（`src/verify.rs`）：`phoenix-laser verify PROGRAM.nc` 将 G-code 程序（本程序或其他程序生成的）作为文本读取，从不执行，并给出该文件的 SHA-256、它的动作以及判定：只有在机器的功率和速度上限之下、位于工作台之内（工作台之外的加工算不通过；`--overscan-mm` 或 `[verify]` 中的 `overscan_mm` 允许机头在激光关闭时超出工作台这么远，就像其他程序的过扫描一样，而在工作台之外烧蚀始终不通过）、每次快速移动时激光关闭、每次烧蚀移动都有进给速度时才算通过。`--json` 输出报告，供其他程序与绑定到该哈希的授权一起保存（含机器配置、限制所依据的设置文件的 SHA-256 以及已执行检查的名称）；未通过时退出码为 1。`report` 把该检查写成作业前阅读的报告，语言由 `--lang` 决定（英语、西班牙语、德语、法语、意大利语、日语、中文或葡萄牙的葡萄牙语）：SHA-256、移动与时间、最大功率和速度与上限的对比、能量、材料是否已验证、禁区和联锁，以及结论。
* **与已授权程序绑定的检查**（`src/verify.rs`）：`phoenix-laser verify PROGRAM.nc --expect-sha256 HASH` 在程序的 SHA-256 不是给定的 64 位十六进制数时判其不通过，并说明它实际的值，因此在查看之后被改动的程序不会被误运行；该失败也出现在 JSON 报告中。
* **禁区、联锁、报告和设置清单**（`src/guard.rs`、`src/report.rs`、`src/contract.rs`）：程序必须避开的工作台矩形（`[zone 名称]`），以及设置文件所述的急停、机罩和辅助气流的状态（`[interlocks]`），会使检查失败，并阻止发送程序、矢量作业和试射；发往服务器的内容在 `[send]` 没有给出其他上限时被限制在功率的 40 %；`phoenix-laser report` 以八种语言写出作业前阅读的检查结果；`phoenix-laser settings` 列出每一项设置供其他程序读取。没有试过任何传感器或真实的急停。
* **发送到 EH3D 服务器**（`src/server.rs`，设置文件中的 `[server]`）：`phoenix-laser server send PROGRAM.nc` 通过套件共用的客户端（EH3D-COMMON 的 `eh3d-serverclient`：键 `server_address`、`server_token`、`server_machine`、`server_timeout_s`、`server_retries` 和 `server_mdns`，停顿逐渐加长的重试，创建内容的请求绝不发送两次，服务器的拒绝按代码以系统语言说明），把 G-code 程序作为 EH3D-SERVER 的 `laser` 插件的作业发送。发出之前，程序会按设置中机器的上限（功率和速度上限、工作台）检查，不合格的不会发送；`--follow` 一直等到作业结束；`status`、`job`、`pause` 和 `resume` 查询机器和作业并暂停或继续；`stop` 是激光机的紧急停止：作业立即结束，机器被锁定，在管理员运行 `release` 之前不接受、也不会被发送任何程序。令牌绝不打印（可以放在变量 `PHOENIX_LASER_SERVER_TOKEN` 中），并以明文经普通 HTTP 传输。本地命令不受影响。已针对激光插件的替身在内存中以及本机的套接字上测试；服务器的插件本身是模拟器，这里的一切都没有在真正的激光器上运行过。`phoenix-laser server vector DRAWING.svg|dxf` 将图纸作为矢量作业发送（路径和每个图层的一项操作，先按设置的上限检查），`phoenix-laser server test-fire --power-percent P --confirm-fire` 让激光短暂发射以找到焦点（作业运行期间、紧急停止锁定机器期间、外罩打开或气助吹气关闭时，以及超过服务器自身上限时，服务器会拒绝）。 本工位密钥（`server_station_key`，只写，在“服务器”部分）随登录一起发送，服务器据此将登录视为在车间完成；`https://` 地址只有在服务器证书按指纹固定时才会连接（`server_tls_pin`；`server_tls_pinning = off` 接受任何证书，仅用于测试台）。 服务器令牌保存在系统钥匙串中（Windows 凭据管理器、macOS 钥匙串或 Secret Service），而不是设置文件中；首次运行时会把文件中的令牌迁移过去。没有钥匙串时令牌留在文件中，仅所有者可读，并给出警告（`server_token_keychain = off` 让令牌留在文件中）。
* **切缝补偿、填充线、子图层、材料测试与服务器**（`src/server.rs`，仅在替身服务器上试过，从未在激光机上试过）：`server vector` 将每个子图层作为额外的操作发送；当服务器接受时（`laser_vector_shape`，服务器默认关闭），还会发送切割的切缝宽度和雕刻的填充线；`server material-tests` 列出服务器上保存的材料测试结果，`server material-test-add TEST.json` 保存一条。窗口也能做同样的事（**准备**中的**材料测试**）：按下按钮时读取列表，保存新结果，并把某条结果的功率、速度和次数写入图层（测试带有线间距和光束宽度时，也分别写入填充间距和光束宽度），超过限值则拒绝；不会向激光机发送任何内容。尚未在屏幕上查看过。
* **从窗口发送到服务器**（`src/window.rs`、`src/linkpane.rs`、设置文件中的 `[server]`）：窗口的服务器部分显示套件的面板（地址、令牌、机器、连接的限制、连接状态以及用名称和密码登录），其按钮将算出的程序作为激光机的作业发送，显示进度，并可暂停、继续或用紧急停止按钮停止（作业立即结束，机器保持锁定直到管理员解除）；点亮激光但未确认的外框、未通过上限检查的程序不会发送；仅为查看而打开的程序，只有在通过检查且本人勾选对应复选框后才会原样发送。关闭窗口后，作业仍留在服务器上原处。停止指令走自己独立的连接，因此不会等待卡住的服务器查询。只要无法确认作业已经结束，停止功能就一直可用，即使服务器拒绝了其他指令或不再应答；未送达的停止指令会重新发送，并以醒目的警告提示使用实体急停按钮。仅针对服务器替身测试过。如果已要求停止但服务器尚未收到，关闭窗口前会先询问（继续等待或仍然退出），因为程序结束后停止指令不会再发送。
* **在窗口中试射**（`src/winfire.rs`、`src/testfire.rs`、设置文件中的 `[test_fire]`）：除非设置 `button = on`，否则关闭，且任何项目文件都无法开启。按钮先要求确认，之后仅在指针按住期间以低功率（默认 1 %）出光，方式是一连串会自行结束的短脉冲：松开、失去键盘焦点、关闭窗口、界面卡住或连接中断后都不再发送脉冲，单次按住最长 5 秒。在把作业送往真实控制器的机器上，每个脉冲都是需要用户授权的作业。仅在服务器替身上试过，从未在激光器上试过。
* **LBRN2 工程**（`src/lbrn2.rs`、`docs/lbrn2.md`、`examples/lbrn2_survey.rs`）：`cut`、`vector`、`layers` 和 `convert`（以及窗口）也能读取 `.lbrn2` 工程。矩形、路径（直线段和贝塞尔曲线）、带变换的分组以及文字的轮廓会变成以毫米为单位的图纸；工程的每个图层变成表中的一行，其功率、速度（工程为 mm/s，表为 mm/min）、遍数、填充间距和顺序只是建议值，机器的限制仍然高于它们；不发送到激光器的图层会被跳过。工程内的图片（base64 的 PNG 或 PGM）在限制范围内解码，并用 `phoenix-laser engrave PROJECT.lbrn2 OUT.nc` 逐点雕刻（命令行没有给出时使用图片所在图层的功率和速度，超过限制的值会被拒绝，绝不会被降低）；也会读取椭圆和多边形（仅根据属性名称编写，属于原型）、图层的连接桥以及可变文字的计数器；超过限制或格式不同的图片，以及真实示例中未出现的图形类型，会被略过并附带稳定的代码在说明中计数。格式依据十二个真实工程的行为读取，没有规范，y 轴按 SVG 的方向处理，除非 `lbrn2_flip_y = off` 另有说明：这个方向从未用真实零件确认过，每次读取都会在说明中这样说明。`phoenix-laser text OUT.nc --text 'N{counter:4} {name}' --csv FILE.csv`（或 `--counter 起点,步长,数量`、`--counter-project PROJECT.lbrn2`）为 CSV 文件的每一行写出一个程序，并在写出第一个之前全部检查；`--preview` 不写任何文件，只显示每一行的文字。`cargo run --release --example lbrn2_survey -- 文件夹` 读取文件夹中所有 `.lbrn2` 文件，并说明哪些可读、哪些不可读及原因，以及文件中读取器未使用的元素和属性。
* **测试文件、旧版工程格式与文本形式的预设**（`src/testfiles.rs`、`src/presets.rs`、`src/dxf.rs`、`src/lbrn2.rs`）：DXF 读取器会画出 `HATCH` 和 `SOLID` 的轮廓；`.lbrn` 工程（旧格式，路径以 `V` 和 `P` 元素书写）与 `.lbrn2` 一样被读取，其中的文字用笔画字体绘制；`--project-layers` 在命令行中给工程的图层带来功率、速度和遍数；`calibrate` 接受范围（`--powers 20:80:20`）；`phoenix-laser matrix` 把功率对速度的矩阵写成工程，每一对一个图层；`phoenix-laser ytest` 写出显示 Y 轴指向的工程；预设簿以文本保存，由 `phoenix-laser presets` 列出。尚未烧制任何东西：矩阵和 Y 轴测试都没有在其他程序中打开过。
* **面板窗口**（`src/panels.rs`、`src/gui.rs`）：窗口是套件的面板框架（`eh3d-dock`）：十三个面板（附件、视图、图层、作业设置、属性、库、材料、取景、机器、模拟与时间、作业、报告和控制台）可以移除、放回、移动、合并为标签页、浮动、折叠和最大化；四个按任务而不是按经验水平划分的工作区（准备、运行、检查、紧凑）；包含文件、编辑、视图、工具、窗口和帮助的菜单栏；作业的停止按钮和联锁状态位于所有面板之外，因此任何工作区都无法隐藏它们。布局以 `dock.` 开头的行保存在设置文件中，设置读取器会忽略这些行。面板、工作区和菜单是带测试的数据；窗口还没有人在屏幕上看过。
* **四个视图的功能区**（`src/gui/ribbon.rs`、`src/gui/ribbonui.rs`、`src/gui/ribbonwin.rs`）：**准备**、**检查**、**运行**和**机器**，每个任务一个，取代旧的按钮栏。每个按钮都有专为本程序绘制的图案和文字，使用程序的绯红色，会响应指针，并且只在有用时才出现。急停是每个视图的第一个按钮，位于所有窗口之上，在跟踪服务器上的作业时，或设置中给出了服务器和机器时即可按下；该作业的暂停与继续也在功能区中。尚不存在的功能列在单独的窗口里，其中没有可按的内容（`docs/NOT_YET.md`）。它在没有屏幕的情况下构建和测试；尚未在屏幕上查看过。
* **窗口中与图层关联的预设、实时调整和作业日志**（`src/winpresets.rs`、`src/winlive.rs`、`src/winjournal.rs`、`src/gui/toolwin.rs`）：预设簿从专用文件读取并写入（绝不覆盖其他文件），预设可复制到图层或与图层关联（关联的图层被手动修改时窗口会提示），预设的修改要么到达所有关联图层，要么一个也不到达。实时调整把降低后的功率和速度写入图层表；只有在 `[live]` 让范围超过 100 % 时才会提高，需要对所输入的百分比确认，且绝不超过机器或服务器的上限。作业日志为已计算出的确切程序添加一行，附检查结论；一行只是某人声称已雕刻的内容，并不证明什么。“发送到运行中的作业”按钮（以及 `server adjust`）会请求服务器在其为该作业给出的范围内修改正在运行的作业，提高功率或放慢激光头的调整需先确认；仅在服务器替身上试过。已在没有屏幕的情况下构建和测试；尚未在屏幕上查看过。在设置文件中写入 `[presets] book`（默认启用：设置文件夹中的一个文件）后，窗口会读取该预设簿、把每个链接写入其中，并在打开图纸时把数值重新赋给链接的图层。
* **通用材料数据库的起始点**（`src/commonmat.rs`，特性 `common-machining`）：材料、激光类型（二极管或 CO2）、切割或雕刻、激光功率（瓦）和厚度会给出通用数据库中的功率、速度和遍数，按原样使用，并始终显示“尚未在机器上试过”的提示；当材料不能接触激光时会给出原因（此时没有答案）。超出数据库已知范围同样没有答案，绝不猜测。该特性默认启用（构建固定到带有 `machining` 模块的 EH3D-COMMON 版本）；使用 `--no-default-features` 则不包含它。
* **子图层**（`src/sublayers.rs`，设置文件中的 `[sublayer 图层/标签]`）：一个图层可以加工多次，例如先填充再描边，每个道次有自己的模式、功率、速度、道次数、焦点步进和填充线。子图层从其图层的设置开始，并像图层一样受机器上限约束（错误会指出图层和标签，不会悄悄降低数值）；作业先雕刻后切割，各类按其 `order` 排序，`layers` 会列出各道次及其用时。服务器只收到图层，并会说明这一点。
* **作业放在哪里、边框和用时**（`src/job.rs`，设置文件中的 `[job]`）：作业以其外框的九个点之一（`anchor`）定位，或用 `align = page` 保持绘制时的位置；作业边框是加上 `[frame]` 边距的外框，在激光关闭时描出，若会超出工作台则被拒绝；用时是一个区间，从每段移动按自身进给且不减速，到预览中按 `accel_mm_s2` 在每个拐角减速的时间，两者都包含各道次。
* **预设与实时调整**（`src/presets.rs`、`src/live.rs`，设置文件中的 `[live]`）：材料和厚度的预设可以指派给图层（复制）或与图层关联（图层跟随预设；更改会说明影响了哪些图层，只要有一个图层无法接受就整体拒绝）。公共数据库的数值原样使用，并标注为未在机器上试验，其他来源的第二组数值除非明确要求否则不使用。功率和速度的实时调整是一个受四项上限约束的计算（自身的范围，默认绝不提高数值；机器；服务器；引导光），并会说明是哪项上限限制了数值；不会向任何机器发送任何内容。
* **窗口中的报告**（`src/window.rs`）：可以用窗口算出的程序，以窗口的语言生成 `phoenix-laser report` 的报告，任何内容改变时报告会被丢弃。
* **有序抖动**（`src/dither.rs`）：`--dither bayer`（窗口中也可选）用 8 x 8 的拜耳矩阵，仅凭每个点的位置和灰度决定它是否烧蚀，因此图案规则，相同的灰度总是烧同样的点；测试检查矩阵的每个级别各出现一次，并且灰度的深浅得以保持。
* **像控制器一样读取的检查**（`src/preview.rs`、`src/verify.rs`）：数字中的空格不起作用；激光头等待、暂停或程序结束时仍开着的 `M3`、程序中的 `$` 命令、无法读取的部分、`G93`、其他控制器用于激光的 M 代码、GRBL 立即执行的字符以及过长而无法读完的程序都会使 `verify` 失败，其他提示也无法把危险挤出报告。它还会判定控制器会拒绝的内容为不通过（括号注释不能嵌套、控制器不认识的字、不能同处一行的字、过长的行、校验和）、`M2` 之后的运动，以及写入控制器会保存的数据（`G10`、`G28.1`、`G30.1`）；命令和窗口不会写出检查不通过的程序（`src/gate.rs`），写出的功率绝不高于所要求的值。
* **控制器设置与报警**（`src/grblset.rs`、`src/grblcodes.rs`）：`phoenix-laser controller` 把保存的 `$$` 回答与机器（激光模式、满功率 `$30`、最小功率、英寸、行程）比较，`verify --controller` 将结果计入结论，`phoenix-laser explain` 用八种语言说明报警或错误的含义；不向任何机器发送内容，也未用真实控制器的列表或报警试验过。
* **激光首次运行**（`src/testcli.rs`）：`phoenix-laser checklist` 以八种语言列出第一次加工前由人完成的步骤（灭火器、护目镜、急停、联锁、控制器设置、检查、走外框，以及以最低功率的首次加工）；它只负责打印，不检查任何内容。清单包含禁区检查这一步；`--sign 姓名 --journal LOG` 会在日志中记录有人签署了清单；启用 `[interlocks] require_first_run`（默认关闭）后，在写入 `first_run = done` 之前不会发送任何内容。
* **冷却、激光类别与工作台上方相机**（`src/guard.rs`、`src/report.rs`、`src/camera.rs`）：`[interlocks] require_cooling`（默认关闭）在未设 `cooling = on` 时阻止发送、试射和 `verify`；`[machine] laser_class` 会写入报告，报告总是提醒护目镜、烟雾、火灾，并说明本程序不是安全系统；`phoenix-laser camera` 根据点阵标定板（`[camera]`）的图片标定相机的透视和镜头，并把图片重绘为正上方视角供 `align` 使用。它只读取图片文件：没有使用过任何相机，测试图片是模拟的，窗口中有一个**相机**面板，它是模拟器：绘制标定板的模拟图片（绝非相机拍摄），完成标定，按相机视角或正上方视角显示，并在上面画出工作台边缘和作业范围框（`src/wincamera.rs`）。
* **宏与橙色护目镜视图** (`src/macros.rs`, `src/window.rs`): `[macros] file`（默认无）让窗口出现把自定义指令发送到服务器所接机器的按钮；只允许 `G0` 移动、延时、单位和气泵，因此任何宏都无法开启激光，每次按下前都需先授权。 `[machine] preview_theme = goggles_450nm`（或窗口中的勾选框）以不含蓝色的方式绘制预览，适用于 450 nm 二极管激光。仅限模拟器：未在任何控制器上试验，也未戴护目镜查看过。
* **阵列复制、作业日志与控制器变化**（`src/repeat.rs`、`src/journal.rs`、`src/grblset.rs`）：`phoenix-laser repeat` 按给定间距将图纸排成阵列复制并写为 SVG 或 DXF，可像其他图纸一样切割；`phoenix-laser journal` 仅在要求时记录程序的 SHA-256、是否通过检查、材料和记录人，并能找回完全相同的程序；`controller --compare` 列出两次保存的 `$$` 应答之间的变化，影响光束的设置排在前面。日志中的一行并不证明已经加工，且未在任何机器上试过。 在设置中使用 `[journal] auto = on`（默认关闭）时，写出或发送程序后也会自动记一行；不是日志的文件绝不会被覆盖。
* **更多图片格式，以及由项目文本生成的系列**（`src/picfmt.rs`、`docs/lbrn2.md`）：BMP（含游程压缩）、GIF 的第一幅图像和 JPEG（顺序式或渐进式）可作为图片读取（在项目中和由 `engrave` 读取），解码器是为本程序编写的（PBM、PGM、PPM、PAM、TGA、QOI 和 TIFF 文件也可读取；算术编码或无损 JPEG 及其他格式会被拒绝并给出代码）；`engrave --crop 左,上,右,下` 按百分比裁去各边；项目中图片的伽马、对比度和亮度以及其图层的抖动，在命令行和材料都未指定时使用；`phoenix-laser text --project-text 项目.lbrn2 --csv 文件.csv` 由项目的文本生成系列，其中 `{NAME}` 之类的位置对应文件的列。解码器仅在为测试制作的图片上试过。
* **自动排料，以及通过端口读写控制器设置**（`src/nest.rs`、`src/grblport.rs`）：`phoenix-laser nest` 把图纸中的零件（封闭轮廓及其内部的一切）按外框成行排在板材上，带间距和边距，允许时可旋转四分之一圈，并写出 SVG 或 DXF；放不下的零件是错误，不会写出任何内容。窗口中也有“排料”按钮（打开图纸时可用，`src/winnest.rs`），选项相同；结果是单独的文件，可在同一窗口中打开。`phoenix-laser grbl` 读取 GRBL 控制器的设置（`$$`）并写入其中少数几项（包括激光模式 `$32`），通过网络端口或内存中的模拟器：只会发送 `$$`、`?` 和 `$N=V`，写入需要确认两次，影响光束或运动的设置需要第三次确认，控制器必须处于空闲状态，写入的内容会被读回核对。只有带 `serial` 功能编译的程序才会打开串口（发布包已包含该功能；从源码编译需加 `--features serial`）；未设置 `[grbl] serial = on` 且每次未加 `--confirm-open` 时保持关闭，因为这可能使控制器重启；`grbl ports` 列出串口。没有在真实控制器或串口上试过。`phoenix-laser nest --by shape` 按外形排料（小零件可放进大零件的缺口，但不会放进孔内）。加上 `--in-holes`（默认关闭）时，会先把小零件放进大零件的空孔内。`phoenix-laser rotary`（`src/rotary.rs`）在代替 Y 轴的模拟滚轴上运行程序，说明绕工件转了多远、滚轴转得多快以及工件所需的 `$101`；使用 `--roller-diameter` 时工件放在两根滚轴上；除非用 `--write OUT.nc` 要求生成程序的拉伸副本，否则不写入任何内容；没有在真实旋转轴上试过。
* **吹气辅助、后处理器、孔内排料和更多图片**（`src/cut.rs`、`src/postproc.rs`、`src/nest.rs`）：`[machine]` 中的 `air_command = m7|m8` 与图层中的 `air = on` 同时设置时，在该图层前后写入 `M7` 或 `M8` 以及 `M9`（两者默认都关闭）。`phoenix-laser post` 把程序改写给 Smoothieware 或 Marlin，或改写给仅含数据、无法打开激光的自定义描述；不发送任何内容。`nest --in-holes` 把小零件放进孔内。还能读取每个分量单独扫描的 JPEG，以及 CMYK 或 16 位彩色的 TIFF。没有在任何机器或控制器上试过。在窗口中，图层表为每个图层提供 **吹气** 复选框，除非设置要求吹气，否则默认不勾选；写入的指令相同，选择随 `.eh3d` 项目保存（旧项目的读取方式不变）；没有 `air_command` 时，窗口会提示不会写入任何指令。
* **DXF 填充图案的线条**（`src/dxf.rs`、`[read] dxf_hatch_fill`）：开启该设置后，`HATCH` 图案的线条（角度、基点、间距和虚线、图案的旋转与比例、按奇偶规则处理孔）会作为其图层的线段画在轮廓内；因为每条线都会被烧，默认关闭，实心填充不会被填线。
* **读取更多图纸内容，并可在命令行修改**（`src/hpgl.rs`、`src/reshape.rs`、`src/text.rs`）：HP-GL 绘图文件（`.plt`、`.hpgl`）按图纸读取，每支笔一个图层；笔画字体增加了带重音的大写字母和标签符号；绘制 DXF 的对齐、适应和居中文字、块属性以及曲线填充边界；SVG 文字保留各行，并支持按元素所在位置选择的样式规则和 `currentColor`。`--only-layer`、`--skip-layer`、`--scale`、`--turn` 和 `--flip` 在读取时修改图纸，`nest --copies N` 排布零件的多个副本，`layers --json` 和 `objects --json` 向其他程序输出列表。仅用为测试编写的文件验证过；没有实际烧刻。
* **更多系列、图片和排料功能**（`src/series.rs`、`src/series_cli.rs`、`src/picmore.rs`、`src/nest.rs`、`src/rotary.rs`）：`text`、`qr` 和 `barcode` 的系列支持日期和时间、十六进制、三十六进制或字母计数器、选择部分行、用某一列命名文件、按数量把所有行排在一块板上，以及保存在文件中的计数器。`engrave` 可旋转、翻转图片或按高度确定尺寸，并应用照片中记录的方向。`nest` 可用副本填满板材、继续排到下一块板，并让设置中的区域保持空白。区域可以设置边距（`margin_mm`），`matrix` 会拒绝超过功率或速度上限的方格。仅在为测试编写的文件上试过，没有烧录过任何东西。
* **动态功率或恒定功率**（`src/lasermode.rs`）：在 `[machine]`、配置档或窗口中设置 `laser_mode = m4|m3`。默认为 `M4`；使用 `M3` 时程序会加入关闭激光的引入和引出段，检查会指出恒定功率烧蚀更重的位置，两种方式下控制器都必须处于激光模式（`$32=1`）。尚未在机器上试过。
* **线间距与光束宽度测试**（`src/calibrate.rs`）：`phoenix-laser interval` 以不同间距填充一排方块，`phoenix-laser kerf` 把矩形切成条，由缝隙得出光束宽度；只有通过检查才写出文件，尚未实际烧制。
* **在机器前与测试之后**（`src/winshop.rs`、`src/libedit.rs`）：窗口读取保存的 `$$` 回复，之后不会写出或发送与其相悖的内容；解释报警，并管理图层的附加工序；`report --controller` 说明控制器的回复或尚未读取；`record` 和 `merge` 扩充材料库，未经询问不覆盖任何内容；切割可以打孔（`perf_cut`、`perf_gap`），重复的线可以只切一次（`merge_doubled`）。开关 `s_max_mismatch_warns`（默认关闭）把不同的 `$30` 降为警告：功率换算错误可能导致过度烧蚀。均未在机器上试过。窗口还可以按网格重复图纸，并把附加工序写入设置文件；当服务器表示支持时，`server vector` 会发送连接桥或打孔线。
* **更多抖动方式与重复切割提示**（`src/dither.rs`、`src/cut.rs`）：Jarvis、Stucki、Sierra 和 Burkes（窗口中也可选），以及切割图层中线段画了两次时的警告。 另有两种聚点网屏：`halftone`（方形网格）和 `newsprint`（旋转 45 度），窗口中也可选用；尚未用它们实际雕刻过。
* **图片扫描线的烧蚀方式**（`src/raster.rs`，设置文件中的 `[raster]`）：`engrave --grayscale` 为每个点给出介于最小功率与雕刻功率之间的功率，`--one-way` 让每一行都朝同一方向走，`--scan-offset` 平移回程行，`--dot-correction` 从每段中扣除光束宽度，`scantest` 写出用于选择偏移量的方块，`preview --density` 绘出每个单元格的剂量。以上默认全部关闭；尚未实际烧蚀过任何东西。
* **色调曲线**（`src/tone.rs`）：生成点阵之前，可以把灰度拉伸到整个范围（`--auto-level`）、调整对比度和亮度、用伽马曲线弯曲或反相，只用一张 256 项的表；使用默认值时图像完全不变。
* **经过检查的 G 代码：**图纸的程序在交出之前逐行检查：快速移动时或没有速度时激光不会开启，`S` 不会超过满功率，不会移动到床面之外，结尾是 `M5`；文件绝不会写在它所来自的图纸或设置之上。
* **套件工程**（`src/eh3dfile.rs`、`docs/eh3d-project.md`）：`phoenix-laser project` 将工作保存在 `.eh3d` 工程的 `laser/` 分支中（一个文件，每个程序一个分支）：`save` 放入图纸、设置、材料库和程序；`import` 逐字节保留其他程序的图纸（LBRN2、LBRN、SVG 或 DXF），并附带已读取、未读取以及导出时丢失内容的报告；`take` 从其他分支（如 `cad/`）复制轮廓或网格，记录来源的哈希和格式，当来源变化时 `list` 和 `open` 会提示已过期；`open` 和 `extract` 写出文件时从不覆盖现有文件。只写入 `laser/`：其他分支（无论是否认识）字节保持不变。目前只用虚构的工程测试过。
* **窗口中的工程**（`src/suitewin.rs`、`eh3d_project::suiteview`、`docs/eh3d-project.md`）：“文件 > 套件项目 (.eh3d)”可打开工程、保存、另存为（保留所有分支）、导入文件并保留原件、取用其他分支的文件、提取分支以及列出分支。过期内容和签名始终可见；在覆盖未在此打开的工程、读取后已更改的分支或签名之前，窗口会先询问（Esc 表示否，Enter 不写入）。打开工程绝不会放宽您自己设置中的限值、联锁或服务器，含服务器令牌的设置文件不会放入工程。逻辑在无屏幕环境下测试；尚无人在屏幕上试用过这些菜单项。读取后被另一个程序保存过的工程不会被覆盖（在等待确认期间被保存也一样）：窗口会提示，并可选择重新读取或以其他名称保存。
* **自定义按键与在外部修改的文件**（`src/userkeys.rs`、`src/outside.rs`）：在设置文件中写一行 `key.<菜单项> = <快捷键>`（或 `none`）即可更改菜单项的按键，例如 `key.tools.compute = Ctrl+K`。按键需要带 Ctrl 或 Alt，或者是功能键；停止始终是 F12 和 Escape，占用其他菜单项或面板框架按键的行会被拒绝，窗口会说明原因。这些行在窗口打开时读取。如果在窗口读取或写入之后，设置文件、预设簿、对象文件或已写出的 G-code 被其他程序修改，保存命令不会写入任何内容并指出该文件；再次执行才会写入。尚无人在屏幕上试用过。
* **项目附件**（“附件”面板，EH3D-COMMON 的 `eh3d-attachpanel` crate）：位于“视图”和“文件 > 套件项目”中，针对窗口当前使用的项目。保存在 `.eh3d` 项目中的数据手册、说明书和任何其他文件可以列出、添加（文件或仅链接）、关联到元件、经询问后提取和移除，并在列表旁显示（PDF 页面、图片、文本以及办公文档的文字）。程序、脚本、含宏的文件、压缩包、HTML、SVG 和未知类型在离开项目前都会询问；程序和脚本绝不会被打开，不会下载任何内容，含服务器令牌的设置文件不会被添加。安装包带有 PDF 库（PDFium）及其许可证。尚无人在屏幕上试用过。可以把文件拖放到面板上，其限制从设置文件读取（`attachments.max_mb`、`viewer.max_*_mb`）。

## 🧩 在 EH3D 中的角色

EH3D-PHOENIX-LASER 是 EH3D Fabrication Suite 的一个程序。它以库和命令行的形式工作，用 `--features gui` 构建时还是一个与套件其他程序外观一致的窗口。它读写简单的文件，因此可以单独使用，也可以用在其他程序之间。

## 🏛️ 架构

<p align="center">
  <img src="images/architecture.svg" alt="EH3D-PHOENIX-LASER 的架构：谁在使用、包含什么、依赖什么" width="100%">
</p>


本仓库各部分如何配合：谁使用它、它包含什么、它依赖什么。图由 `docs/architecture.json` 绘制并与代码核对。

## 🖼️ 屏幕截图

这些图片由程序自身通过 `--shot` 截取（见快速开始）。

<p align="center">
  <img src="images/screens/window-vector.png" alt="切割图纸：激光在示例板上的路径，下方是图层表" width="100%">
</p>

<p align="center">
  <img src="images/screens/window-engrave.png" alt="雕刻图片：示例渐变的点按功率着色" width="100%">
</p>

<p align="center">
  <img src="images/screens/window-run.png" alt="机器面板：保存的控制器回复、其开关以及解释报警的输入框" width="100%">
</p>

## ✨ 功能

* **库加命令行：** `phoenix-laser` 的每个命令都是库中的函数，套件中的其他程序无需启动进程即可调用。
* **严格的命令行：** 写错的选项（`--powr`）或多余的词会产生指明它的错误，而不是被忽略；否则程序会用默认值生成输出。
* **损坏输入的测试：** 测试还会输入空文件、乱码、巨大数字和被截断的文件，任何情况都不允许 panic。
* **不猜测：** 没有意义的值是一个说明哪个值、为什么的错误，绝不是只是看起来正确的结果。
* **没有 unsafe 代码：** 库和程序中都有 `#![forbid(unsafe_code)]`。

## 🔒 安全与防护

| 威胁 | 防御 |
|---|---|
| 损坏、被截断或为空的文件 | 不会 panic：测试在每个位置截断有效输入并输入乱码 |
| 没有意义的数字（负数、非有限值、过大的数） | 以指出该值的错误拒绝；不会被舍入成看似合理的值 |
| 不安全的内存使用 | 带 `forbid(unsafe_code)` 的纯安全 Rust |
| 恶意图纸（脚本、已声明的实体、深层嵌套、数百万个点、巨大的数值） | 脚本、图像和链接绝不会被运行或获取；已声明的实体是错误；大小、深度、元素、图形、点和曲线的分段数都有限制；含有超出范围的点的图形会被丢弃 |
| 可能在没有速度时或超过满功率时打开激光的程序 | 每个程序在交出之前逐行检查，不合格的不会写出 |
| 超过机器或材料应承受的功率 | 功率上限（`max_power_percent`、`--max-power`）会拒绝超过它的程序，错误信息指出图层或选项；绝不会悄悄调低 |
| 损坏或巨大的材料库 | 文件的大小和材料数量有上限；超出范围的值、未知的键或重复的名称都是指出行号的错误；输出绝不会写在它上面 |
| 运行前先读取的外来 G-code 程序 | 预览只读取文本并限制大小，不执行也不下载任何东西，忽略荒谬的数字，并对快速移动时激光开启、没有进给、功率超过满功率、工作超出工作台和没有结束发出警告 |
| 仅为定位作业而点亮激光 | 边框在激光关闭时描出（不设功率，主轴从不开启）；指示功率即使设置文件要求也必须每次运行都加 `--confirm-laser-on`，在功率上限之内保持在上限值（除非 `max_pilot_percent` 另有设定，为 5 %）或更低，并在程序结束前关闭 |
| 对焦测试把机头朝 Z 的错误方向送出 | 高度步进没有默认值，在使用者给出之前测试会被拒绝；程序会说明它要移动 Z，范围受限（总共 50 mm），机头会回到第一个高度，功率服从功率上限 |
| 过长、过高、过强,或会烧到工作台之外的文字 | 只接受字体中有的字符(没有的字母会被拒绝,绝不跳过),字符数、高度、功率和速度保持在设置可以收窄的限制之内,超出工作台的作业会被拒绝而不是被裁剪,文字也绝不会写进程序的注释里 |
| 放不进二维码的数据、过大、过密或过强的符号，或会烧到工作台之外的符号 | 版本、字节数、尺寸、烧刻移动次数、功率和速度保持在设置可以收窄的限制之内，超出的会被拒绝而不是被裁剪或缩小；数据也绝不会写进程序的注释里 |
| 选在图纸或所依据的设置之上的输出文件 | 在窗口和命令中都会被拒绝 |
| 发送到服务器的程序、可能被看到的令牌、或被停止后又重新启动的机器 | 程序在发出前按机器的上限检查，不合格的不会发送；令牌绝不打印（不会出现在消息或 `Debug` 中），来自设置文件或环境，并以明文经普通 HTTP 传输，因此只适合可信网络或隧道（地址是公网地址时程序会提示）；停止就是紧急停止，它会锁定机器，直到管理员解除，被锁定的机器不会被发送程序 |

**没有防御的内容：** 无错误产生的结果不等于经过验证的结果。这里没有任何内容了解机器的极限。请私下报告漏洞（见 [SECURITY.md](SECURITY.md)）。

## 🔌 接口

库为 `eh3d_phoenix_laser`（`use eh3d_phoenix_laser::...`），命令行为 `phoenix-laser`。命令如下；每个命令把结果打印到标准输出，把错误以非零退出码报告到标准错误。没有网络访问。

```text
phoenix-laser engrave IMAGE OUT.nc --width-mm 50 [--dot-mm 0.1] [--feed 3000] [--power 50] [--smax 1000] [--replace]
              [--dither fs|atkinson|threshold|bayer|jarvis|stucki|sierra|burkes|halftone|newsprint] [--threshold 128] [--overscan MM|auto] [--accel 1000] [--origin X,Y] [--dry-run]
              [--gamma 1] [--contrast 0] [--brightness 0] [--invert] [--auto-level] [--crop LEFT,TOP,RIGHT,BOTTOM] [--turn 90|180|270 | --flip horizontal|vertical] [--height-mm H] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
              [--grayscale [--min-power P]] [--one-way] [--scan-offset MM] [--dot-correction MM]
              [--material NAME --materials FILE]
phoenix-laser calibrate OUT.nc --powers 20,40,60,80|20:80:20 --feeds 1000,2000,3000|1000:3000:1000 [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
phoenix-laser calibrate OUT.nc --material NAME --materials FILE [--steps 5] [--spread 40] [--labels|--no-labels] [--label-mm 3] [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
phoenix-laser matrix OUT.lbrn2 --powers 20:80:20 --feeds 600:2400:600 [--square-mm 8] [--gap-mm 3] [--outline] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
phoenix-laser ytest OUT.lbrn2 [--replace]
phoenix-laser presets BOOK.cfg [--lang CODE]
phoenix-laser text OUT.nc --text TEXT | --project-text PROJECT.lbrn2 [--text-number N] [--csv FILE.csv] [--counter START[,STEP[,COUNT]] | --counter-project PROJECT.lbrn2] [--preview] [--height-mm 10] [--spacing 25] [--line-spacing 50] [--power 20] [--feed 1000] [--passes 1] [--max-minutes 240] [--align left|center|right] [--mirror] [--origin X,Y] [--bed X,Y] [--smax N] [--fit-width MM] [--replace]
                [--counter-file FILE [--counter-step N] [--counter-count N]] [--rows FIRST-LAST] [--name-by COLUMN] [--sheet COLUMNS[,GAP[,GAP_Y]] [--qty-column COLUMN]] [--date YYYY-MM-DD] [--time HH:MM]
                [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser qr OUT.nc --text DATA [--ecc L|M|Q|H] [--module-mm 1] [--line-mm 0.1] [--power 20] [--feed 1000] [--passes 1] [--max-minutes 240] [--invert] [--border-modules 0] [--overscan-mm 0] [--mirror] [--origin X,Y] [--bed X,Y] [--smax N] [--print] [--replace]
                [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser barcode OUT.nc --text DATA [--module-mm 0.4] [--height-mm 10] [--line-mm 0.1] [--power 20] [--feed 1000] [--passes 1] [--max-minutes 240] [--mirror] [--origin X,Y] [--bed X,Y] [--smax N] [--replace]
                [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser marks OUT.nc --size W,H [--origin X,Y] [--arm-mm 5] [--margin-mm 0] [--power 10] [--feed 1000] [--passes 1] [--centre-cross|--no-centre-cross] [--bed X,Y] [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
phoenix-laser info IMAGE
phoenix-laser cut DRAWING OUT.nc [--config FILE] [--project-layers] [--power P] [--speed MM/MIN] [--passes N] [--focus-step MM] [--kerf MM] [--kerf-side none|auto|inside|outside] [--replace]
              [--tabs N] [--tab-width MM] [--smax N] [--overscan MM] [--origin X,Y] [--bed X,Y] [--max-power P] [--max-speed MM/MIN] [--profile NAME] [--material NAME --materials FILE] [--presets BOOK.cfg] [--dpi N] [--tolerance MM] [--dry-run]
              [--objects FILE] [--object ID=key:value,...] [--object-excess reject|clamp]
phoenix-laser vector DRAWING OUT.nc [the options of cut] [--angle DEG] [--spacing MM] [--cross|--no-cross] [--replace]
phoenix-laser layers DRAWING [--config FILE] [--project-layers] [--dpi N] [--accel MM/S2]
phoenix-laser objects DRAWING [--config FILE] [--dpi N] [--tolerance MM]
phoenix-laser split DRAWING OUT.nc --zone W,H [--dry-run] [the options of cut] [--replace]
phoenix-laser convert DRAWING OUT.svg|dxf [--config FILE] [--dpi N] [--tolerance MM] [--replace]
phoenix-laser outline DRAWING OUT.svg|dxf --offset MM [--layer NAME] [--name NAME] [--outline-only] [--config FILE] [--dpi N] [--tolerance MM] [--replace]
phoenix-laser repeat DRAWING OUT.svg|dxf --grid COLUMNSxROWS [--gap MM[,MM]] [--config FILE] [--dpi N] [--tolerance MM] [--replace]
phoenix-laser nest DRAWING OUT.svg|dxf --sheet WIDTH,HEIGHT [--gap MM] [--margin MM] [--rotate none|quarter] [--by box|shape] [--in-holes] [--copies N] [--fill] [--sheets N] [--keep-out] [--json] [--config FILE] [--dpi N] [--tolerance MM] [--replace]
phoenix-laser post PROGRAM.nc OUT --post smoothie|marlin|FILE [--config FILE] [--profile NAME] [--replace]
phoenix-laser rotary PROGRAM.nc --diameter MM [--steps-per-rev N] [--y-steps N] [--max-rpm N] [--roller-diameter MM] [--write OUT.nc [--config FILE]] [--json] [--replace]
phoenix-laser grbl ports | read|write|laser-mode on|off --address HOST:PORT | --serial PORT --confirm-open | --simulator [--set NUMBER=VALUE ...] [--save FILE] [--timeout S] [--confirm-write] [--confirm-dangerous] [--config FILE] [--profile NAME] [--replace]
phoenix-laser trace IMAGE OUT.nc --width-mm W [--threshold 128] [--invert] [--simplify MM] [--min-area MM2] [--engrave] [the options of cut] [--replace]
phoenix-laser materials FILE
phoenix-laser record LIBRARY --material NAME [--power P] [--speed MM/MIN] [--passes N] [--kerf MM | --gap MM [--strips 10]] [--replace] [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser merge LIBRARY OTHER [--keep-mine|--take-theirs|--keep-both]
phoenix-laser focus OUT.nc --z-step MM [--z-start MM] [--steps 9] [--length 10] [--spacing 2] [--feed 1000] [--power 30 | --powers 10,20,30] [--smax 1000] [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
phoenix-laser frame OUT.nc --size W,H | --gcode PROGRAM.nc [--origin X,Y] [--margin MM] [--feed 3000] [--laps 1] [--bed X,Y] [--smax N] [--replace]
              [--pilot P --confirm-laser-on] [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser verify PROGRAM.nc [--config FILE] [--profile NAME] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--overscan-mm MM] [--accel 1000] [--expect-sha256 HASH] [--controller SETTINGS.txt] [--json]
phoenix-laser report PROGRAM.nc [--config FILE] [--profile NAME] [--lang CODE] [--material NAME --materials FILE] [--controller SETTINGS.txt]
phoenix-laser controller SETTINGS.txt [--compare OLDER.txt] [--config FILE] [--profile NAME] [--smax N] [--bed X,Y] [--lang CODE]
phoenix-laser journal add LOG PROGRAM.nc [--material NAME] [--who TEXT] [--note TEXT] [--config FILE] [--profile NAME] [--lang CODE] | list LOG | check LOG PROGRAM.nc
phoenix-laser explain ALARM:n|error:n [--lang CODE]
phoenix-laser checklist [--lang CODE] [--sign NAME --journal LOG]
phoenix-laser camera simulate OUT.pgm [--config FILE] [--size-px W,H] [--tilt T] [--k1 K] [--k2 K] [--dot-mm D] [--lang CODE] [--replace]
phoenix-laser camera calibrate PICTURE OUT.cal [--config FILE] [--threshold 128] [--lang CODE] [--replace]
phoenix-laser camera rectify PICTURE CALIBRATION OUT.pgm --px-per-mm S [--bed W,H] [--config FILE] [--lang CODE] [--replace]
phoenix-laser interval OUT.nc --spacings 0.08:0.2:0.02 --power P --feed MM/MIN [--square-mm 8] [--gap-mm 3] [--label-mm 2|--no-labels] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--config FILE] [--profile NAME] [--replace]
phoenix-laser kerf OUT.nc --power P --feed MM/MIN [--strips 10] [--strip-mm 5] [--height-mm 20] [--passes 1] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--config FILE] [--profile NAME] [--replace]
phoenix-laser kerf --gap MM [--strips 10]
phoenix-laser scantest OUT.nc --offsets -0.2:0.2:0.05 --power P --feed MM/MIN [--square-mm 8] [--gap-mm 3] [--line-mm 0.2] [--label-mm 2|--no-labels] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--config FILE] [--profile NAME] [--replace]
phoenix-laser settings [--json]
phoenix-laser project list FILE.eh3d [--json]
phoenix-laser project save FILE.eh3d [--drawing D] [--config FILE] [--materials FILE] [--program P.nc] [--name NAME] [--id ID]
phoenix-laser project import FILE.eh3d DRAWING [--name NAME] [--id ID]
phoenix-laser project open FILE.eh3d [--into DIR] | take FILE.eh3d BRANCH NAME | extract FILE.eh3d BRANCH DIR
phoenix-laser preview PROGRAM.nc [OUT.svg] [--accel 1000] [--rapid 6000] [--smax N] [--laser-watts W] [--bed X,Y] [--width-px 900] [--density CELL_MM] [--config FILE] [--profile NAME] [--replace]
phoenix-laser align PICTURE.pgm|png --size W,H --px-per-mm S [--origin X,Y] [--arm-mm 5] [--margin-mm 0] [--centre-cross|--no-centre-cross] [--threshold 128] [--max-shift-mm 20] [--max-angle-deg 5] [--replace]
              [--config FILE] [--profile NAME] | --simulate OUT.pgm --size W,H --px-per-mm S [--shift DX,DY] [--turn DEG] [--picture-px W,H]
phoenix-laser server status|release [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
phoenix-laser server send PROGRAM.nc [--name TEXT] [--follow] [--authorize HASH] | job|pause|resume|stop JOB [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
phoenix-laser server vector DRAWING.svg|dxf [--name TEXT] [--follow] [--authorize HASH] [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME] [--material NAME] [--power P] [--speed MM/MIN] [--passes N]
phoenix-laser server test-fire --power-percent P [--seconds S] --confirm-fire [--authorize HASH] [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
phoenix-laser server adjust [--power-percent P] [--speed-percent S] [--confirm-raise] [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
phoenix-laser server material-tests [--material NAME] | material-test-add TEST.json [--address HOST:PORT] [--config FILE] [--profile NAME]
phoenix-laser [gui] [FILE]                       the window (a build with --features gui); with no arguments it opens
```

`DRAWING` 是 SVG 或 DXF 文件。`cut` 沿轮廓切割（先切内部的）；`vector` 用线条填充闭合图形并沿开放图形走线；两者都从 `--config FILE` 读取每个图层或颜色的设置（见 [docs/vector-settings.md](docs/vector-settings.md)），命令行选项会对所有图层生效。`layers` 列出图纸的各个图层以及对每个图层将执行的处理。`convert` 把图纸重新写成普通的 SVG 或 DXF（按输出文件的扩展名选择，绝不覆盖所读取的图纸），这样其他程序就能打开本程序所理解的内容。

## ⚙️ 配置

图像的雕刻通过命令行参数设置（见“接口”），每个默认值都写在命令的帮助里（`phoenix-laser help`）。图纸的切割和雕刻通过设置文件设置（`--config FILE`，或窗口中的“加载设置”）：读取器的限制、文件的读取方式、切割顺序、机器，以及每个图层或颜色的模式（切割、雕刻或跳过）、功率、速度、遍数、焦点步进、光束宽度及其位置、连接桥和填充。每个键、它的默认值和范围都在 [docs/vector-settings.md](docs/vector-settings.md) 中，示例见 `examples/plate.cfg`；未知的键或超出范围的值会产生指明所在行的错误。图像读取器的固定限制以具名常量的形式放在代码里，并有测试覆盖。`phoenix-laser settings` 以文本或（加 `--json`）JSON 形式列出每一项设置（节、键、值的类型、默认值以及是否为安全设置），供其他程序读取。

## 🚀 快速开始

需要稳定版 Rust 工具链（1.88 或更新）。需要把 EH3D-COMMON 仓库克隆到本仓库旁边：图像读取器通过路径从中引入。

```bash
cargo build --release
cargo test
cargo run --release -- engrave examples/gradient.pgm examples/gradient.nc --width-mm 16 --dot-mm 0.5 --overscan auto --replace
cargo run --release -- cut examples/plate.svg examples/plate.nc --config examples/plate.cfg --replace
cargo run --release --features gui   # the window
cargo run --release --features gui -- --shot screen.png examples/plate.svg   # a picture of the window
```

要在不手动打开窗口的情况下截取窗口图像，请使用 `--shot FILE.png` 运行（还可用 `--size WxH`, `--theme forge|dark|light`, `--wait N`, `--window NAME`, `--lang CODE`, `--open FILE`, `--replace`）：它按该尺寸打开，保存 PNG，不保留任何设置并自动关闭（写入文件成功时退出码为 0，否则为 1，参数错误时为 2）。`--window NAME` 显示程序的某一个窗口：`engrave`, `calibrate`, `cut`, `focus`, `frame`, `preview`, `trace`, `text`, `qr`, `marks`, `barcode`（选中该模式）或 `server`（打开服务器部分），这样 README 的图像就能展示每种模式。 `--window` 还接受 `prepare`、`run`、`review` 和 `compact`，即面板的四个工作区。

**帮助 > 有新版本时通知我**（开启之前一直关闭）最多每天一次向 GitHub 查询最新发布版本并校验其签名记录；不下载、不安装任何内容，也不发送任何关于您或您的文件的信息。

## 🧪 测试

测试套件有 1659 个测试（`cargo test`，CI 在 Windows 和 Linux 上运行）。它们检查正常情况、边界情况和损坏的输入：空文件、乱码和被截断的文件绝不会 panic。CI 还运行 `cargo fmt --check`、把警告当作错误的 `cargo clippy` 以及 `python -I tools/ci_validate.py`。

## 🏗️ 构建与发布

版本号位于 `Cargo.toml` 和 `eh3d.project.json`；每个版本在 [CHANGELOG.md](CHANGELOG.md) 中都有条目。`build.bat` / `build.sh` 构建程序，`test.bat` / `test.sh` 运行测试，`run.bat` / `run.sh` 用示例运行。版本发布在 GitHub 上。

**下载：** 本仓库的每个版本都会发布适用于各系统的现成程序：Windows（64 位和 32 位）以及 Linux（64 位）。每个软件包（`phoenix-laser-<版本>-<系统>.zip` 或 `.tar.gz`）包含程序、许可证、本 README、更新日志、图标和示例文件，并附带其 `.sha256` 文件；该版本还在 `SHA256SUMS` 和 `build-manifest.json` 中列出所有文件。各版本列在仓库的 Releases 页面。

**已签名且可校验：** 版本中的软件包使用 EH3D 的发布密钥签名，每个软件包旁边都会发布其 `.sig` 文件（OpenSSH 签名，命名空间 `eh3d-release`）。运行下载的文件之前请先校验：比较其 SHA-256（`sha256sum -c phoenix-laser-<版本>-<系统>.tar.gz.sha256`，Windows 上用 `Get-FileHash`），并用 `ssh-keygen -Y verify -f allowed_signers -I eh3d-release -n eh3d-release -s <软件包>.sig < <软件包>` 验证签名，其中 `allowed_signers` 含有一行 `eh3d-release <密钥类型> <EH3D 发布公钥>`。

## 📂 仓库结构

<p align="center">
  <img src="images/repository-structure.svg" alt="EH3D-PHOENIX-LASER 的仓库结构" width="100%">
</p>

<details>
<summary>目录树的文本版</summary>

```text
EH3D-PHOENIX-LASER/
├── src/
│   ├── lib.rs                                   库：每个命令所使用的部分
│   ├── main.rs                                  命令行：engrave、calibrate、cut、vector、verify、report、convert、settings 等
│   ├── camera.rs                                工作台上方相机的标定：镜头、透视与模拟标定板
│   ├── camcli.rs                                camera 命令
│   ├── macros.rs                                用户的宏，从不开启激光
│   ├── calibrate.rs                             测试网格：功率对进给、焦点梯形线和材料网格
│   ├── cli_args.rs                              命令行参数：每个小工具中的同一个文件
│   ├── grblset.rs                               保存的控制器设置与机器的比较
│   ├── grblport.rs                              通过端口读写 GRBL 设置
│   ├── grblcodes.rs                             GRBL 报警和错误的含义（八种语言）
│   ├── testcli.rs                               interval, kerf, controller, explain, record, merge
│   ├── repeat.rs                                图纸的阵列复制
│   ├── nest.rs                                  自动排料：把图纸中的零件按外框成行排在板材上
│   ├── postproc.rs                              后处理器：仅凭数据把程序改写给另一种固件
│   ├── rotary.rs                                旋转轴：在代替 Y 轴的模拟滚轴上运行程序
│   ├── journal.rs                               作业日志
│   ├── dither.rs                                从灰度到点：阈值、Bayer 和六种误差扩散
│   ├── density.rs                               程序使工件每一处接收到的剂量
│   ├── materials.rs                             材料库：功率、速度、遍数、点阵和色调
│   ├── commonmat.rs                             通用材料数据库的起始点，按原样使用
│   ├── preview.rs                               G-code 预览：移动、时间、风险和路径 SVG
│   ├── tone.rs                                  图像的色调曲线：生成点阵前的色阶、对比度、亮度、伽马和反相
│   ├── trace.rs                                 图像的轮廓：阈值、marching squares 和简化的环，带有限制
│   ├── text.rs                                  用自带笔画字体烧刻的文字，受限制约束
│   ├── qr.rs                                    自带的二维码，1 至 4 版并带纠错，通过填充模块烧刻
│   ├── barcode.rs                               自带的 Code 128 条形码，通过用线条填充条来烧刻
│   ├── gcode_out.rs                             G 代码数字的唯一写法和标准文件头
│   ├── raster.rs                                逐行雕刻：由点生成移动、过扫和功率
│   ├── safety.rs                                功率上限，以及展示工作范围时保持激光关闭的规则
│   ├── guard.rs                                 工作台的禁区与联锁：程序不得到达的地方
│   ├── server.rs                                通往 EH3D 服务器的途径：检查、发送、跟踪、紧急停止
│   ├── linkpane.rs                              窗口中的服务器面板：输入框、连接和登录
│   ├── shot.rs                                  窗口的截图模式（--shot）：无需屏幕即可读取和检查其参数
│   ├── vector.rs                                读入的图纸：毫米图形、图层、限制和基础几何
│   ├── verify.rs                                程序检查：其 SHA-256、动作以及对照机器上限的判定
│   ├── report.rs                                作业前阅读的报告（八种语言）
│   ├── flatten.rs                               在容差内将曲线分段为直线（贝塞尔、圆弧）
│   ├── frame.rs                                 作业边框（在激光关闭时描出的矩形）及其四角的定位标记
│   ├── gate.rs                                  检查不通过的程序不会被写出
│   ├── register.rs                              作业所在位置：在图片中找到的标记和模拟相机
│   ├── svg.rs                                   SVG 读取器：安全子集，不含脚本、图像和实体
│   ├── testfiles.rs                             功率对速度矩阵和 Y 轴测试，以工程形式
│   ├── testfire.rs                              按住试射的脉冲：松开按钮后不再发送
│   ├── dxf.rs                                   DXF 读取器：直线、多段线、圆弧、圆、椭圆、样条和块，含单位
│   ├── eh3dfile.rs                              .eh3d 工程的 laser 分支：保存、导入、引用、打开、提取
│   ├── projcli.rs                               命令行的 project 命令
│   ├── suitewin.rs                              窗口“文件”菜单对 .eh3d 工程的操作：打开、保存、导入、取用、提取
│   ├── lbrn2.rs                                 LBRN2 工程文件读取：图层、图形、分组和曲线
│   ├── lbrn2_pic.rs                             LBRN2 工程中的图片：base64、PNG、限制，按摆放方向转动
│   ├── picfmt.rs                                BMP 或 JPEG 文件中的图片、Exif 方向以及图片的裁剪
│   ├── picmore.rs                               PBM、PGM、PPM、PAM、TGA、QOI 和 TIFF 文件中的图片
│   ├── libedit.rs                               将测试结果与其他库写入材料库
│   ├── vartext.rs                               可变文字：计数器和 CSV 的列，每行一个文字
│   ├── series.rs                                系列的组成部分：日期、行、文件名、数量和整板排列
│   ├── series_cli.rs                            命令行中 text、qr 和 barcode 的系列，以及计数器文件
│   ├── sublayers.rs                             图层的额外加工道次：独立设置、上限与加工顺序
│   ├── job.rs                                   作业起点、显示作业范围的边框以及以区间表示的时间
│   ├── lasermode.rs                             动态（M4）或恒定（M3）功率及引入段
│   ├── live.rs                                  功率和速度的实时调整，受四项上限约束（不操作任何机器）
│   ├── presets.rs                               材料预设：指派（复制）或关联（跟随），并提示未经试验的数值
│   ├── export.rs                                把图纸重新写成普通的 SVG 或 DXF
│   ├── energy.rs                                由光功率算出每毫米或每平方毫米一次走刀的能量
│   ├── offset.rs                                将轮廓按光束宽度侧移，逐边校验
│   ├── order.rs                                 切割顺序：合并散线、先内后外、空移最短
│   ├── cut.rs                                   从图纸到 G-code：切割、连接桥、填充、遍数和安全检查
│   ├── vconfig.rs                               矢量作业的设置文件：限制、机器和各图层
│   ├── contract.rs                              每项设置的清单：节、键、类型、默认值以及是否为安全设置
│   ├── browse.rs                                打开文件窗口的文件列表
│   ├── gui.rs                                   窗口（egui，gui 特性）：绘制状态并传递用户的操作
│   ├── gui/                                     功能区（四个视图）、按钮图案，以及预设、实时调整和作业日志的窗口
│   ├── panels.rs                                窗口的面板、工作区和菜单（纯数据）
│   ├── lang.rs                                  窗口的文字（八种语言）
│   ├── viewport.rs                              图像的缩放和平移（纯数值）
│   ├── window.rs                                无屏幕的窗口状态：图像或图纸、设置、图层、遍数和导出
│   ├── winshop.rs                               窗口：控制器、附加工序、测试结果
│   ├── wincamera.rs                             窗口：工作台上方相机面板（模拟器）
│   ├── winpresets.rs                            窗口：预设簿及其与图层的关联
│   ├── winlive.rs                               窗口：功率与速度的实时调整，提高时需确认
│   ├── winfire.rs                               窗口：试射，先确认，仅在按住按钮时出光
│   ├── winjournal.rs                            窗口：作业日志，为已计算的程序记一行
│   ├── winnest.rs                               窗口：排料，把已打开图纸的零件排到板材上
│   ├── hpgl.rs                                  把 HP-GL 绘图文件作为切割图纸
│   ├── objects.rs                               单个对象的设置，只会更安全
│   ├── objwords.rs                              对象代码的八语言说明
│   ├── outfile.rs                               写出的文件：无 --replace 不覆盖
│   ├── outside.rs                               识别被他人改动过的文件
│   ├── pathlist.rs                              文件限定的文件夹
│   ├── reshape.rs                               图纸的图层选择、尺寸和方向
│   ├── userkeys.rs                              由用户设置的菜单快捷键
│   ├── winobjects.rs                            窗口：图纸中的对象
│   └── winwords.rs                              窗口：八种语言的回应
├── tests/
│   ├── fuzz.rs                                  固定种子的测试：损坏的文件、截断和异常数字
│   ├── hostile.rs                               恶意文件测试与读取的时间限制
│   ├── dry_run.rs                               --dry-run 测试：计数相同且不写入任何内容
│   ├── laser.rs                                 库和命令行的测试
│   ├── laser_tools.rs                           通过命令行测试雕刻周边的工具
│   ├── readme.rs                                运行 README 和 run 脚本所承诺内容的测试
│   ├── strict.rs                                命令行测试：它不认识的选项和词
│   ├── vector.rs                                图纸切割测试：命令、示例、恶意文件和 G-code 检查
│   ├── lbrn2.rs                                 LBRN2 读取器测试：自编工程、恶意文件和模糊测试
│   ├── lbrn2_more.rs                            LBRN2 图片、y 轴、椭圆、多边形、连接桥和模糊测试
│   ├── images_more.rs                           其他图片格式的测试
│   ├── raster_more.rs                           图片扫描线烧蚀方式与剂量的测试
│   ├── limits_more.rs                           更多限制的测试
│   ├── series_more.rs                           系列和计数器的测试
│   ├── layout_more.rs                           排料和旋转轴的测试
│   ├── faults.rs                                程序检查所拒绝内容的测试
│   ├── gate.rs                                  写出程序之前检查的测试
│   ├── grblset.rs                               控制器设置、报警和错误的测试
│   ├── testcuts.rs                              间距与光束宽度程序及抖动的测试
│   ├── lbrn_v1.rs                               旧版工程格式、其文字以及命令行中工程图层的测试
│   ├── dxf_hatch.rs                             DXF 填充与实体的测试，含固定种子的模糊测试
│   ├── dxfdims.rs                               DXF 尺寸标注被忽略并计数的测试
│   ├── vartext.rs                               可变文字测试：CSV、计数器、占位、系列和模糊测试
│   ├── sublayers.rs                             额外道次测试：顺序、上限、固定种子的损坏文件
│   ├── lasermode.rs                             M4 与 M3、注释和发送内容的测试
│   ├── joborigin.rs                             九个锚点、关闭激光的边框和区间时间的测试
│   ├── livelimits.rs                            实时调整测试：四项上限、八种语言、固定种子
│   ├── presets.rs                               预设测试：指派、关联、被拒绝的更改、备选值和随机序列
│   ├── presetbook.rs                            以文本保存的预设簿的测试
│   ├── matrix.rs                                测试网格的范围及其矩阵的测试
│   ├── testfiles.rs                             程序写出的矩阵与 Y 轴工程的测试
│   ├── samples.rs                               指定样本文件夹时对读取器的测试
│   ├── guard.rs                                 对禁区、联锁、材料上限、报告和设置清单的测试
│   ├── server_cli.rs                            针对激光插件替身的 server 命令
│   ├── shopfloor.rs                             打孔、材料库与控制器的测试
│   ├── window_cli.rs                            测试没有 gui 特性的构建仍然只是命令行
│   ├── dockwindow.rs                            窗口模型测试：工程图层、报告、联锁、布局和材料
│   ├── eh3dfile.rs                              工程分支测试：往返、其他分支、过期副本、损坏文件
│   ├── suitewindow.rs                           窗口工程菜单的测试（无需屏幕）
│   ├── reqs.rs                                  需求登记表的测试
│   ├── more.rs                                  回读 G 代码、数字和网格
│   ├── more2.rs                                 每个值边界上的雕刻
│   ├── rapid_power.rs                           快速移动时不带功率
│   ├── camera_bed.rs                            用模拟图片进行的相机标定
│   ├── macros.rs                                宏允许的内容以及橙色护目镜主题
│   ├── section4.rs                              针对将要发送内容的限值与联锁
│   ├── winpanes.rs                              窗口的预设、实时调整和日志，无需屏幕
│   ├── outputs.rs                               吹气辅助、后处理器和放入孔内零件的测试
│   ├── corpus_variants.rs                       小文件的损坏副本
│   ├── drawn_text.rs                            SVG 和 DXF 中的文字
│   ├── files_and_drawings.rs                    不能丢失或读错的内容
│   ├── gcode_edge_cases.rs                      检查不得放行的程序
│   ├── gcode_modes.rs                           每个程序先设置模式
│   ├── generated_gcode.rs                       对生成的 G 代码进行严格回读
│   ├── grblport.rs                              通过端口读写控制器设置
│   ├── hpgl.rs                                  HP-GL 绘图文件
│   ├── journal.rs                               任务日志
│   ├── json_cli.rs                              图纸的 --json 列表
│   ├── nest.rs                                  板材上的零件排料
│   ├── object_identity.rs                       每个对象保持其标识
│   ├── object_overrides.rs                      对象设置绝不降低安全性
│   ├── objwords.rs                              代码的八语言说明
│   ├── outline.rs                               图形外围轮廓线
│   ├── picformats.rs                            BMP 和 JPEG 图片
│   ├── picture_options.rs                       图片的裁剪、色调和抖动
│   ├── private_corpus.rs                        私有样本，缺失时忽略
│   ├── progressive_jpeg.rs                      渐进式 JPEG
│   ├── repeat.rs                                图纸的网格复制
│   ├── reshape_cli.rs                           命令行设置图层、尺寸和旋转
│   ├── rotary.rs                                模拟滚轮上的旋转轴
│   ├── safe_output.rs                           输出不覆盖输入，不留半成品
│   ├── send_checks.rs                           发送前的提示
│   ├── split.rs                                 图纸按区域拆分
│   ├── stroke_font.rs                           笔画字体的每个字符
│   ├── svg_css.rs                               SVG 的样式规则
│   ├── window_paths.rs                          窗口限定在允许的文件夹内
│   ├── winnest.rs                               窗口中的排料
│   └── winobjects.rs                            窗口中的对象
├── examples/
│   ├── gradient.pgm                             试用的示例
│   ├── plate.svg                                带孔和待雕刻面板的板（SVG）
│   ├── plate.dxf                                同一块板的 DXF
│   ├── plate.cfg                                各图层的设置：功率、速度、遍数、光束宽度、连接桥和填充
│   ├── materials.cfg                            材料库：桦木和板岩，切割、雕刻和照片
│   ├── safety.cfg                               可配合 verify 试用的禁区与联锁
│   ├── materials-starter.cfg                    起步用材料库，每一项都标明为未验证
│   └── lbrn2_survey.rs                          读取文件夹中所有 LBRN2 文件，并报告哪些可读、哪些不可读
├── docs/
│   ├── architecture.json                        架构图数据
│   ├── NOT_YET.md                               本版本暂不包含的好想法及其原因和时机
│   ├── REQUIREMENTS.md                          需求登记表：每项的状态、证据和测试
│   ├── SCOPE.md                                 用途、不做什么以及永远不由它决定的事
│   ├── STATUS.md                                已有的、缺少的和仍未决定的
│   ├── THREAT_MODEL.md                          威胁模型：保护什么、不信任什么
│   ├── structure.json                           结构图数据
│   ├── vector-settings.md                       矢量作业设置文件，逐项说明
│   ├── materials.md                             材料库，逐项说明
│   ├── eh3d-project.md                          .eh3d 工程与 laser 分支
│   └── lbrn2.md                                 LBRN2 读取器读取什么、忽略什么以及如何测量
├── tools/                                       CI 和 README 检查及绘图工具
├── images/                                      横幅图、README 图片及窗口截图
├── .github/                                     CI 与发布工作流、Issue 和 PR 模板
├── eh3d.project.json                            清单：版本、角色、成熟度和构建命令
├── Cargo.toml Cargo.lock                        工作区及其锁定的依赖
├── rust-toolchain.toml                          固定的 Rust 工具链
├── CHANGELOG.md                                 每个版本的变更
├── AGENTS.md                                    修改本仓库的人需要遵守的规则
├── SECURITY.md SUPPORT.md                       如何报告漏洞及在哪里提问
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   参与贡献、行为准则和许可证
```

</details>

## 🗺️ 路线图与已知限制

**目前已知的限制**

* 尚未在机器上或用一批真实文件试过：什么都没有烧蚀过，检查只把程序当作文本读取，服务器是替身。
* LBRN2 工程读取器只用某激光器厂商的十二个真实工程测量过：工程内的图片、其中没有出现的图形类型、y 轴方向和矩形的圆角都尚未得到确认。
* 图纸只按安全子集读取（不含对其他文件的 `use`、文字、渐变和带选择器的样式；DXF 中不含填充、文字和标注）；比光束更窄的轮廓不会被切割，程序会说明；激光是使用 `M4`/`M3` 的 GRBL 控制器的激光。
* 二维码和条形码由程序自带的读取器回读；还没有扫描器读过烧蚀出的符号，窗口也还没有人在屏幕上看过。
* 预设的链接保存在预设簿中，而不是设置文件或项目中。窗口中的运行中调整只能通过服务器(`laser/adjust`,服务器上默认关闭,仅在替身上试过)作用于正在运行的作业。窗口中的网格不会保存到项目中。

**下一步**

* 在真实的激光器和材料上做第一次验证，由一个人在机器旁并伸手可及急停。
* 在切割的拐角处保持功率恒定。
* 在屏幕上查看窗口并完善它。
* 用真实图纸和套件中的其他程序试用。
* 有意搁置的想法见[暂不包含](docs/NOT_YET.md)。

## 🌍 语言

README 和文本提供英语、西班牙语、法语、意大利语、德语、汉语、日语和欧洲葡萄牙语版本。

## 🔗 相关项目

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON)：共享 crate，其中包括图像读取器
* [EH3D-STENCILCAM](https://github.com/JuanenRac/EH3D-STENCILCAM): 锡膏钢网
* [EH3D-CAM-DEBUGGER](https://github.com/JuanenRac/EH3D-CAM-DEBUGGER): G 代码到达机器之前的检查
* [EH3D-TOOL-MANAGER](https://github.com/JuanenRac/EH3D-TOOL-MANAGER): CAM 程序共用的刀具库
* [EH3D-MOTIONCNC](https://github.com/JuanenRac/EH3D-PHOENIX-CNC): 机器控制程序
* [EH3D-SUITE-LAUNCHER](https://github.com/JuanenRac/EH3D-SUITE-LAUNCHER): 查找并启动套件程序的中心

## 📚 文档

* [更新日志](CHANGELOG.md)
* [范围](docs/SCOPE.md)： 程序的用途、不做什么，以及永远不由它决定的事。
* [需求](docs/REQUIREMENTS.md)： 功能登记表、每项的状态以及证明它的测试。
* [状态](docs/STATUS.md)： 已有的、缺少的和仍未决定的。
* [威胁模型](docs/THREAT_MODEL.md)： 程序保护什么、不信任什么以及仍未解决的问题。
* [暂不包含](docs/NOT_YET.md)： 本版本暂不包含的好想法。
* [修改仓库的规则](AGENTS.md)： 修改本仓库的人需要遵守的规则。
* [架构与结构数据](docs/architecture.json)：绘制两张图所用的数据。
* [矢量作业的设置](docs/vector-settings.md)：设置文件的每个键及其默认值和范围。
* [材料库](docs/materials.md)：材料的每个键以及材料如何应用

## 🤝 参与贡献与社区

* 提交拉取请求前请运行 `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test` 和 `python -I tools/ci_validate.py`：必须全部通过。见 [CONTRIBUTING.md](CONTRIBUTING.md) 和[行为准则](CODE_OF_CONDUCT.md)。
* README 有八种语言：修改文字要在八个文件中同时进行，两张图由 `tools/make_architecture.py` 和 `tools/make_structure.py` 根据 `docs/architecture.json` 和 `docs/structure.json` 绘制。
* 请私下报告漏洞：[SECURITY.md](SECURITY.md)。问题、想法和报告：electrohobby3d@gmail.com（[SUPPORT.md](SUPPORT.md)）。

## 👤 作者

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 许可证

软件：GPL-3.0-or-later。见 [LICENSE](LICENSE)。套件的硬件设计使用 CERN OHL-S。
