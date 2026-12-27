<div align="center">

<img src="app/src-tauri/icons/128x128@2x.png" width="112" alt="兰台应用图标">

# 兰台 <sub><sup>Lantai</sup></sub>

**Agent 记下过程，你写下意义。**

兰台读取 Agent 留在本机的会话，起草日报、周报、月报和季报，每条结论都能追溯到原始对话。<br>
在它旁边，你写下会话里没有的东西。

[![许可：MIT 或 Apache-2.0](https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-1f2d45?style=flat-square)](#许可)
[![平台：macOS](https://img.shields.io/badge/platform-macOS-1f2d45?style=flat-square&logo=apple&logoColor=white)](#开始使用)
[![基于 Rust 与 Tauri](https://img.shields.io/badge/built%20with-Rust%20·%20Tauri-1f2d45?style=flat-square&logo=rust&logoColor=white)](#架构)
[![状态：beta](https://img.shields.io/badge/status-beta-f2bf6c?style=flat-square)](#版本)

[主页](https://lantai.wohin.me/zh/) · [开始使用](#开始使用) · [更新日志](CHANGELOG.md) · [设计文档](docs/SPEC.md) · [路线图](docs/ROADMAP.md) · [English](README.md) | **简体中文**

</div>

> [!NOTE]
> **兰台目前处于 beta 阶段。** 1.0 之前，更新可能带来不兼容的变化，例如新的数据库格式。安装新版本之前，请先看[更新](#更新)一节。

<br>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/demo-dark.png">
    <img src="docs/images/demo-light.png" width="920" alt="兰台桌面端的日报视图：按项目分组，Agent 写的结论带有 [#S45.T3] 这样的锚点，人写的笔记以紫色显示在旁边">
  </picture>
  <br>
  <sub>日报视图，数据均为虚构。主页上有<a href="https://lantai.wohin.me/zh/">可以操作的演示</a>。</sub>
</p>

---

## 为什么

如今许多工作都交给了 Agent。把问题说清楚，Agent 把事情做完，一天的工作就散落在十几个会话里。改了什么、为什么改、在哪里卡住，都在对话里，提交记录里几乎没有。

但这一天还有一部分不在任何会话里：会话之外做的事，事情最后成没成，自己怎么看这一天。

兰台把两者放进同一份日志：Agent 起草，你落笔。

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/two-hands-dark.svg">
    <img src="docs/images/two-hands-light.svg" width="520" alt="一页抽象的日志：蓝色是 Agent 写的整齐文字条与锚点圆点，紫色是人手写的笔迹：页首的笔记、一道下划线、圈出的锚点、页边的批注和页尾的笔记">
  </picture>
</p>

## 两种笔迹，一份日志

| Agent 写 | 你写 |
| :--- | :--- |
| 会话里发生了什么：做了什么、改了哪里、在哪里卡住 | 会话之外发生了什么：一场讨论、在真机上的测试、散步时做的决定 |
| 每条结论都锚定到原始轮次，由程序校验 | 事情成没成，下一步做什么 |
| 每次重新生成或更新，都是一份新的草稿 | 对 Agent 某条要点的批注，以及当天的体会 |

你写的内容单独存放，重新生成或更新报告都不会碰它；你改过的 Agent 原文会被标出来，悬停即可看到原文。一个开关就能切换：两者并排、只看 Agent、只看你写的。

能写的有：当天的**随记**、项目小节顶部或底部的**手记**、挂在 Agent 要点上的**批注**，以及写背景和计划的**项目笔记**。笔记是大纲，可以嵌套、折叠、拖动。

## 工作方式

整理日志应该是每晚几分钟的小仪式，而不是一键生成的黑箱。

<table>
<tr>
<td width="33%" valign="top">

**① 收拢**

兰台增量读取会话记录，按天切分长会话。你可以逐条确认项目归属，也可以拖动框选多行。批量分配会设置会话所属的项目，批量忽略只影响选中的会话片段。

</td>
<td width="33%" valign="top">

**② 起草**

日报和周报共用缓存的会话摘要。即使没写日报，也能直接生成周报。月报按自然月统计，完整周使用周报，跨月周只取本月各天的会话切片摘要，季报再汇总各月的月报。

</td>
<td width="33%" valign="top">

**③ 落笔**

在草稿旁边写下只有你知道的事。还没生成报告时，也可以先写。

</td>
</tr>
</table>

```mermaid
flowchart LR
  A["Agent 会话文件"] -->|适配器| B["统一 IR<br/>（SQLite）"]
  B --> C["按日切片<br/>+ 项目"]
  C -->|脱敏 · 摘要| D["摘要缓存"]
  D --> E["日报"]
  D --> F["周报"]
  F --> G["月报"]
  G --> Q["季报"]
  G --> Y["年度回顾"]
  H["你的笔记"] -.- E
  H -.- F
  H -.- G
  H -.- Q
```

## 功能

<table>
<tr>
<td width="50%" valign="top">

### 你来归类，模型起草
项目可以按类别折叠，也可以用 Emoji 标识。你可以让规则只建议项目，或直接自动归类。模型给出的建议由你确认。

</td>
<td width="50%" valign="top">

### 每条结论都可追溯
结论带有 `[#S12.T5]` 这样的锚点，点开就是它出自的那一轮对话。每个锚点都由程序校验，模型编造的会被剔除。

</td>
</tr>
<tr>
<td valign="top">

### 重写报告，笔记照旧
**Update** 会保留你的笔记，原样复制没有变化的章节。重写有变化的章节时，兰台会把你改过的版本交给模型，请它保留新材料仍能支持的修改。

</td>
<td valign="top">

### 从日报到年度回顾
周报把每个项目一周的工作归纳成几条主线，月报在周报的基础上汇总，季报再在月报的基础上汇总。年末，年度回顾把这一年排成一册：先是全年的数字，再是根据月报写成的章节和每个重点项目的画像。你可以比较和恢复历史版本，复制整份回顾的 Markdown，或把当前卡片保存为 PNG。项目视图可以按日、周、月、季汇总任意项目，笔记也在其中。

</td>
</tr>
<tr>
<td valign="top">

### 报告和会话一起搜
一个搜索框，既能查到某件事是哪天、在哪个项目里做的，也能找到会话里那条命令、那个报错、那句话。被报告引用的轮次会链接回那份报告。Claude Code、Codex 和 DeepSeek Harness 执行期间追加的指令，也能在同一轮里搜到。升级后启用 Claude Code 并扫描，即可从本机保留的日志中补采追问。已入库的 Codex 和 DeepSeek Harness 会话保留原有分轮。搜索全在本地完成，不调用模型。

</td>
<td valign="top">

### 工作统计看板
活跃时长（并行会话只算一次）、连续天数、Agent 常用的工具类型、一天中的工作节奏，以及按模型统计的 Token 用量和缓存命中率。

</td>
</tr>
</table>

## 支持的 Agent

兰台读取以下 Agent 的会话：

| | Agent | 会话读取位置 |
| :-: | :--- | :--- |
| <img src="website/assets/agents/claudecode.svg" width="20" alt=""> | **Claude Code** | `~/.claude/projects` |
| <img src="website/assets/agents/codex.svg" width="20" alt=""> | **Codex CLI** | `~/.codex/sessions`、`~/.codex/archived_sessions` |
| <img src="website/assets/agents/antigravity.svg" width="20" alt=""> | **Antigravity** | `~/.gemini/antigravity/brain`、`~/.gemini/antigravity-ide/brain` |
| <img src="website/assets/agents/deepseek.svg" width="20" alt=""> | **DeepSeek Harness** | `~/.dsh/sessions` |
| <img src="website/assets/agents/workbuddy.svg" width="20" alt=""> | **WorkBuddy** | `~/.workbuddy/projects` |
| <img src="website/assets/agents/opencode.svg" width="20" alt=""> | **OpenCode** | `~/.local/share/opencode/opencode.db`（1.x 的存储；2.x 暂不支持） |

- **开启 Agent。** 默认只启用 Claude Code。其他 Agent 在「设置 → Agent」里开启，那里会显示本机是否找到了它，以及它的数据版本兰台能否读取。
- **会话不在默认位置**（换过主目录、放在同步盘上，或设置了 `CLAUDE_CONFIG_DIR`、`CODEX_HOME`）：在同一处添加文件夹。兰台会先用这个 Agent 的读取器检查：看起来不像它的会话时，要你确认才添加；主目录、`~/.dsh` 这类把凭据和会话放在一起的文件夹不能添加。添加的文件夹与默认位置一起读取，也可以关掉默认位置。
- **其他应用保存的会话。** 有些应用把 Agent 的会话放在自己的文件夹里，比如 Orca 会这样保存 Antigravity 的会话。在同一处的「其他应用中的会话」里点「查找目录」，兰台会查找它认识的这类文件夹，用该 Agent 的读取器逐一检查，只添加你选中的。
- **分叉的会话只算一次。** 新会话从别的会话复制了之前的轮次时，兰台只在原会话下计入这部分工作。新会话的详情里会标出这些共享轮次来自哪里，并能打开原轮次。
- **只读。** 兰台从不改动这些文件夹。OpenCode 把会话存在数据库里，兰台先把它复制到自己的缓存，再读副本。

## 写报告的模型

兰台不自带模型，报告由你添加的模型来写：

| | 选项 | 需要什么 | 脱敏后的会话文本发往 |
| :-: | :--- | :--- | :--- |
| | **OpenAI 兼容接口** | 接口地址；在线服务还需要密钥 | 该服务的提供方；如果是 Ollama、LM Studio 这类本地服务，则不出电脑 |
| <img src="website/assets/agents/claudecode.svg" width="20" alt=""> | **Claude Code** | 已安装并登录 `claude` | 你的 Claude Code 平时请求的地方 |
| <img src="website/assets/agents/codex.svg" width="20" alt=""> | **Codex CLI** | 已安装并登录 `codex` | OpenAI，使用你的 Codex 登录 |

**添加模型。** 打开「设置 → 模型」。「查找本机工具」会在登录 shell 的 `PATH` 里找 `claude` 和 `codex`（只运行 `--version`，是否已登录用「测试」确认）。「添加提供方」需要接口地址和密钥，并能拉取它的模型列表。给常用的模型起别名，第一个添加的会成为默认模型。别名可以设置推理强度，OpenAI 兼容接口的别名还可以设置温度（0～2）；留空则用提供方的默认值。Claude Code 提供简写（`fable`、`opus`、`sonnet`、`haiku`），Codex 提供它模型选择器里的模型。密钥存进 macOS 钥匙串，服务名为 `lantai`。

「设置 → 模型 → 允许跨模型复用摘要」默认关闭。开启后，切换模型仍可复用有效的会话摘要和任务聚类。桌面端和 `aj` 共用这项设置。要用当前模型重做某个切片的摘要，在会话详情中点「重新摘要」。成功后会替换该语言的旧摘要，失败则保留旧摘要。

<details>
<summary><b>Agent 命令行怎样保持封闭</b></summary>

并不是每个命令行都能关掉全部工具，所以兰台对每个命令行都用它允许的最少工具来运行，并且只在调用不留下会话、剩下的东西都不能执行命令、修改文件或联网时才使用它。以下是 2026 年 12 月的检查结果：

| 命令行 | 版本 | 兰台的运行方式 | 仍然声明的工具 | 会话 |
| :--- | :--- | :--- | :--- | :--- |
| Claude Code | 2.1 | `claude -p --tools "" --strict-mcp-config`，不加载技能、命令和钩子 | 无 | 不保存 |
| Codex CLI | 0.174 | `codex exec --ephemeral`，关闭 23 项功能，只读沙箱，从不批准 | Codex 的现行模型：`exec`（调用会失败，它的宿主已关闭）及挂在它下面的函数，如 MCP 资源（没有配置任何服务器）；`wait`；GPT-6.2 还有 `send_message_to_user_async`。其他模型：`apply_patch`（被只读沙箱拦住）。 | 不保存 |
| Antigravity | 1.4 | 不使用：工具关不掉 | | 保留 |
| OpenCode | 1.18 | 不使用：每次运行都会保存 | | 保留 |

使用 Claude Code 时，不加载任何 MCP 服务器（你自己配置的和 claude.ai 连接器都不加载），你的钩子也不会运行；`~/.claude/settings.json` 的其余设置仍会读取，因为其中可能有登录和环境设置。使用 Codex 时，请求里仍会带上你的全局 `~/.codex/AGENTS.md` 和 Codex 的技能列表，而 `~/.codex/config.toml` 会被忽略（其中的 MCP 服务器、配置档和自定义提供方都不生效）。如果 Codex 更新后改了兰台要关闭的某项功能的名字，生成会带着 Codex 的报错停下，而不是在那个工具重新打开的情况下继续运行；这时请更新兰台。具体命令见 [docs/SPEC.md](docs/SPEC.md#agent-clis)。

</details>

## 隐私

Agent 日志里有私有代码、文件路径，有时还有密钥。兰台按这个标准对待它们。

| | |
| :--- | :--- |
| 🔒 **始终只读** | 兰台从不写入、移动或删除 Agent 数据目录里的任何文件，你自己添加的文件夹也一样。这些目录里如果还有凭据，它只读会话部分。 |
| 🧹 **两次脱敏** | 密钥、令牌、私钥块和 `.env` 一类的值，在写入本地数据库前清除一次，发给模型前再清除一次。 |
| 🔑 **密钥存在钥匙串** | API 密钥存在 macOS 钥匙串里，不进配置文件、数据库或日志。Git 远程地址只记 `host/owner/repo`，内嵌的令牌不保留。 |
| 🧪 **封闭生成** | 模型写报告时，所有能执行命令、修改文件或联网的工具都已关闭，也不保存会话。会话里夹带的指令只被当作文字，不会被执行。[Agent 命令行怎样保持封闭](#写报告的模型)。 |
| 🖥️ **文本去哪由你定** | 脱敏后的会话文本只发给你添加的模型。用本地模型时，什么都不出电脑。 |
| 🚫 **无账号，无遥测** | 不用注册，没有云同步，也不做统计上报。所有内容都在本地 SQLite 数据库里，其中的会话数据随时可以从 Agent 日志重建。 |
| 🌐 **只在你要求时联网** | 除了你配置的模型，兰台不连接任何地方。检查更新默认关闭，开启后（或点菜单「检查更新…」时）只向 GitHub 查询发布列表，只发送自己的版本号，从不下载任何东西。 |

## 开始使用

**需要：** macOS 11 或更新版本，Apple 芯片或 Intel 均可；以及[上面列出的](#写报告的模型)任一种模型。

### 安装

1. 从[最新发布](https://github.com/brant-ruan/lantai/releases/latest)下载 `.dmg`，打开后把 **Lantai** 拖进「应用程序」。
2. 打开兰台。它还没有苹果开发者签名，macOS 第一次会拦下它：打开「系统设置 → 隐私与安全性」，找到关于兰台的提示，点「仍要打开」。（也可以在终端里执行 `xattr -dr com.apple.quarantine /Applications/Lantai.app`。）

<details>
<summary><b>或者从源码构建</b></summary>

需要 [Rust](https://rustup.rs)（stable）与 [Node.js](https://nodejs.org)。

```bash
git clone https://github.com/brant-ruan/lantai.git
cd lantai/app
npm install
npm run build:app        # 生成 build/Lantai.app
```

开发调试（热更新）用 `npm run tauri dev`。

</details>

### 第一份日报

1. **选择 Agent：**在「设置 → Agent」里开启（[详见](#支持的-agent)）。
2. **扫描。** 点侧栏的「扫描」。第一次扫描读取最近 90 天的会话。
3. **添加模型：**在「设置 → 模型」里添加（[详见](#写报告的模型)）。
4. **整理当天。** 在侧栏选一天，从每条会话所在的行把它归到项目里（「新建项目…」可以新建），不该进报告的点「忽略」。归属会话时，兰台会提议为它所在的文件夹建一条规则，以后这个文件夹里的会话会被建议或自动归属。
5. **生成。** 点「生成」，然后在草稿旁边写下只有你知道的事。

> [!TIP]
> 兰台打开每个会话的项目文件夹，只是为了找到它的 Git 仓库。如果你的项目放在「文稿」「桌面」「下载」或 iCloud 云盘里，macOS 会询问一次是否允许访问。拒绝也没关系，只是这些会话无法按仓库规则归属。

### 命令行

应用里自带同一套引擎的命令行版本 `aj`。在「设置 → 系统 → 命令行工具」里点「安装」：它会把 `~/.local/bin/aj` 链接到应用里，不需要管理员密码。如果 `~/.local/bin` 还不在你的 `PATH` 里，把下面这行加进 `~/.zshrc`，然后打开新的终端窗口：

```bash
export PATH="$HOME/.local/bin:$PATH"
```

```bash
aj scan              # 增量扫描并入库
aj sessions          # 当天的会话，按项目分组
aj models --find     # 本机的 Agent 命令行；`--add claude` 或 `--add codex` 添加一个
aj report daily      # 生成当天的日报
```

<details>
<summary><b>全部命令</b></summary>

```text
aj scan                          增量扫描会话并入库
aj reslice                       修改日界线后重新切分所有会话
aj days                          列出最近有活动的日期
aj year [2026]                   输出一年的数字
aj sessions [--date 2026-11-16]  列出某一天的会话切片，按项目分组
aj show <会话 | S12>              在终端回放会话或切片
aj digest S12 [--lang en]        查看送给模型的文本和已缓存的摘要
aj search <词...> [--layer reports|sessions] [--project ...] [--agent ...]   搜索报告与会话原文
aj note <会话> "一句话"           补充备注，生成报告时优先级最高
aj ignore | include <会话>        在报告中忽略某个会话，或恢复
aj project new <名称> [--path 目录] [--remote 仓库] [--regex 正则] [--auto]
aj project list | candidates | rename | describe | archive | unarchive | delete
aj rule list | add | rm | auto   管理归属规则（--auto 命中后直接归属，否则只给建议）
aj accept [--date ...] [--all]   接受归属建议
aj assign <项目|none> <会话...>   人工指定归属；目标写 S12 则只改那一天
aj unassign <会话...>             撤销人工归属
aj report daily   [--date ...]  [--update] [--prompt 名称] [--model 别名] [--dry-run]
aj report weekly  [--week 2026-W47 | --date ...] [--update]
aj report monthly [--month 2026-11 | --date ...] [--update]
aj report quarterly [--quarter 2026-Q4 | --date ...] [--update]
aj report yearly  [--year 2026] [--update] [--motto]   根据月报撰写年度回顾
aj report history | show         查看报告的各个版本（年度回顾用 --year）
aj prompt list | show | new | edit | rename | delete | default
aj export [--session <前缀>]      以 IR 交换格式导出会话
aj models [--test] [--find]      列出模型别名、测试连通性，或查找本机 Agent 命令行（--add claude|codex）
aj migrate                       备份并升级旧版兰台留下的数据
aj doctor                        查看各数据源的解析状态和读取的文件夹
```

每个命令的完整参数见 `aj <命令> --help`。

</details>

### 打磨提示词

提示词决定报告的结构、详略和语气。日报、周报、月报、季报和年度回顾的内置提示词可以在「设置 → 提示词」里直接修改，也可以在命令行保存多份对照（`aj prompt new mine --from standard`，再 `aj prompt default mine`）。锚点格式、只依据素材等规则由程序固定追加，改提示词不会破坏溯源。程序自己用的提示词（摘要、任务聚类、报告固定规则、年度回顾的项目回顾与规则）以只读方式列在下方，也可以用 `aj prompt show --internal digest` 查看。每个报告版本都记录所用的提示词。更换写作提示词时可以复用缓存的摘要，生成周报、月报和季报仍需按项目分别调用模型。

### 设置文件

Agent、模型、日界线和字符数上限保存在[数据目录](#你的数据)里的 `config.toml`。设置页会写入它，你也可以直接编辑。

<details>
<summary><b><code>config.toml</code> 示例</b></summary>

```toml
default_model = "local"            # 未指定模型时使用的别名

[providers.ollama]                 # 任意 OpenAI 兼容接口
type = "openai_compat"
base_url = "http://localhost:11434/v1"

[models.local]                     # 别名 = 提供方 + 模型 id + 选项
provider = "ollama"
model = "qwen3:32b"
# reasoning_effort = "high"        # 可选，取值由服务端决定
# temperature = 0.3                # 可选，0～2；只用于 OpenAI 兼容接口

[providers.claude]                 # Claude Code 命令行（「查找本机工具」添加的）
type = "claude_cli"                # Codex CLI 写 "codex_cli"
binary = "/Users/you/.local/bin/claude"

[models."Claude Code"]             # 不写模型 id：用命令行自己的默认模型
provider = "claude"
# reasoning_effort = "high"        # 可选：low、medium、high、xhigh 或 max

[agents.codex]                     # 扫描哪些 Agent（默认只有 Claude Code）
enabled = true
# roots = ["/Volumes/Work/codex/sessions"]  # 可选；额外的会话文件夹
# include_default = false          # 可选；只读 `roots`，不读 ~/.codex

[slicing]
day_boundary_hour = 0              # 0～12；这个时间之前的工作算作前一天

[generation]
reuse_across_models = false        # 设为 true 可跨模型复用有效摘要和任务聚类

[budgets]                          # 字符数上限，按所用模型的上下文调整
chunk_chars = 40000                # 单次摘要请求的上限
stage2_chars = 60000               # 单次报告请求的素材上限
```

完整说明见 [`crates/aj-report/src/config/mod.rs`](crates/aj-report/src/config/mod.rs) 顶部的注释。

</details>

## 你的数据

所有数据都在 `~/Library/Application Support/lantai`（可用 `--data-dir` 或 `AJ_DATA_DIR` 修改）：数据库 `journal.sqlite`、设置 `config.toml` 和缓存。数据库里的会话随时可以从各 Agent 的日志重建；你的项目、规则、提示词、报告、修改和笔记只存在这里。

- **备份与恢复**在「设置 → 系统」里。备份是一个 zip 文件，包含数据库和设置；API 密钥留在钥匙串里，不在备份中。恢复之前会先保留一份被替换的数据。
- **导出数据：**报告可以导出为 Markdown；`aj export` 按兰台中间表示的交换格式（每行一个 JSON）导出会话，格式带版本号，见 [docs/SPEC.md](docs/SPEC.md)。
- **卸载：**删除应用和上面的文件夹；如果装了命令行工具，再删除 `~/.local/bin/aj`；最后在「钥匙串访问」里删除 `lantai` 条目。

### 更新

暂时需要手动更新：下载新的 `.dmg`；因为没有签名，第一次打开时还要再点一次「仍要打开」。想在新版本发布时得到提醒，可以在「设置 → 系统」里打开检查更新，或者点应用菜单里的「检查更新…」。

beta 期间，请先看[更新日志](CHANGELOG.md)里该版本的 **Breaking** 部分。新版本改变数据库格式时，兰台会先征求你的同意再升级数据，并在升级前把备份（与手动备份相同的 zip 文件）存到数据目录的 `backups/` 里，也可以另选文件夹。想回到旧版本时，在旧版里恢复这份备份即可。命令行下用 `aj migrate` 完成同样的事。

## 架构

兰台是一个 Rust workspace，外加一层很薄的 Tauri + React 外壳。每个 Agent 的日志格式由各自的适配器处理，解析成同一套有版本的中间表示（IR），之上的一切与用的是哪个 Agent 无关。各 crate 的职责与依赖关系见 [docs/SPEC.md](docs/SPEC.md) 的 "Architecture" 一节（英文）。

- [docs/SPEC.md](docs/SPEC.md)：设计，包括中间表示、存储、报告流程与隐私
- [docs/ADAPTERS.md](docs/ADAPTERS.md)：各 Agent 的会话格式，以及如何新增适配器
- [docs/ROADMAP.md](docs/ROADMAP.md)：接下来做什么，搁置了什么、为什么
- [docs/RELEASING.md](docs/RELEASING.md)：版本与发布

以上文档均为英文。

## 版本

兰台遵循[语义化版本](https://semver.org/lang/zh-CN/)，发布的标签形如 `vX.Y.Z`。`1.0.0` 之前，任何一次发布（包括只升修订号的发布）都可能包含不兼容的变化，[更新日志](CHANGELOG.md)会把它们列在 **Breaking** 下。版本规则与发布步骤见 [docs/RELEASING.md](docs/RELEASING.md)。

## 初衷

Agent 能替我们做出很好的结果，却没法替我们度过这一天。把这种新的工作方式记下来，对 Agent 也许没什么用，对项目的完成也许也没什么用，但对人有用。翻开日报、周报、月报，能看到自己和 Agent 一起做成了许多事，有些是以前没想过能做到的。这份意义属于自己。

兰台也是一次尝试：人和 Agent 怎样一起工作，又怎样一起留下记录。如果你对其中的分寸有想法，欢迎[在 Discussions 里聊聊](https://github.com/brant-ruan/lantai/discussions)。

**为什么叫「兰台」？** 兰台是汉代宫中收藏典籍和档案的地方，班固曾在这里校理书籍、编修史书。兰是兰花，清雅内敛，不张扬，自有其香。把每天零散的工作收拢、整理、存档，正是这个应用想做的事。

## 参与贡献

欢迎提交 Issue 和 Pull Request。需要说明的是：现阶段我专注于既定的[路线图](docs/ROADMAP.md)，不能保证及时审阅，也不能保证 PR 一定会被合并。开始之前：

- **bug** 提到 [Issues](https://github.com/brant-ruan/lantai/issues)，**想法和问题**放到 [Discussions](https://github.com/brant-ruan/lantai/discussions)，**隐私或安全问题**按 [SECURITY.md](SECURITY.md) 私下报告。Issue 是公开的，请不要贴会话内容、报告或密钥。
- 比小修小补大的改动，请先开一个讨论，确认方向合适再动手，免得白费功夫。
- [AGENTS.md](AGENTS.md) 记录了协作约定与硬性约束（数据源只读、隐私规则、分层），写给 Coding Agent，也适合人阅读。[docs/SPEC.md](docs/SPEC.md) 是设计的唯一事实来源：改行为之前先改它。想支持新的 Agent，从 [docs/ADAPTERS.md](docs/ADAPTERS.md) 开始。
- 提交前运行 `cargo fmt --all`、`cargo clippy --workspace --all-targets` 与 `cargo test --workspace`。不要提交真实会话内容，测试样本必须先脱敏。

## 赞助

兰台免费开源。如果它帮你记下了自己的工作，欢迎通过[爱发电](https://afdian.com/a/bonan)（支持微信和支付宝，金额自选）或 [GitHub Sponsors](https://github.com/sponsors/brant-ruan) 支持它继续开发。

## 许可

兰台以 [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE) 双许可发布，使用者可任选其一。除非你明确声明，否则你有意提交给本项目的任何贡献，按 Apache-2.0 的定义，都将按上述双许可发布，不附加任何额外条款或条件。

<br>

<div align="center">
<sub>Claude Code、Codex CLI、Antigravity、DeepSeek Harness、WorkBuddy 与 OpenCode 均为其各自所有者的产品，兰台与它们没有关联。Agent 图标来自 <a href="website/assets/agents/LICENSE">Lobe Icons</a>（MIT）。</sub>
</div>
