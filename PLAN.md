# 行情 App 规划

个人自用的只读行情查看器：Rust + Rune，桌面窗口固定成手机大小，底部两个 Tab（自选、设置）。
数据只来自交易所公开接口，不登录、不交易、不碰私钥。

- 状态：v1 已实现（2026-12-10）。运行：`cargo run --offline`；测试与截图命令见 README。
- 目录：D:\web\market
- 包名/可执行文件：market，界面标题“行情”
- 与规划稿的偏差：多语言改为 `src/i18n.rs` 的两列静态表（本机 crates.io 索引不可达，
  rune-i18n 的 ICU 依赖拉不下来）；Coinbase 备用源未接；OKX 逐币请求改为并发；
  无窗口截图按 390 × 876 渲染（含 32pt 桌面标题栏）。

## 1. 结论

1. **用 Rune**。它已经是本机的跨端 UI 框架，钱包项目验证过五端、固定手机窗口、无窗口截图测试和热更新；这个 App 的形态（390 × 844、底部导航、列表、设置）和钱包几乎一样。Tauri 要多一套 Web 前端，egui 做不出这种 App 质感，iced/Slint 又等于再学一套。
2. **v1 只接 Binance + OKX**。两家都有免密钥的现货公开接口，本机实测可直连（HTTP 200）。Coinbase 作为备用源，接口已经确认可用，但先不做进 UI，避免第一版铺得太开。
3. **v1 用 REST 轮询，默认 10 秒**。自选通常只有十几个币，10 秒已经完全够用；WebSocket 留到 v2，通过 QuoteFeed 接口替换，不改 UI。OKX 按币逐个取（每次几百字节），Binance 一次批量取。
4. **界面固定 390 × 844 内容区**，桌面再加一条 32pt 自绘标题栏，居中、不可缩放、不能最大化。手机上就是整屏。
5. **只做只读行情**：搜索、自选、刷新、设置。没有账户、下单、K 线、价格提醒、云同步。
6. **语言先做中文 + 英文**（跟随系统 / 手动切换）。不做九语言包，key 少、维护轻。

## 2. 范围

### v1 必须有

- 自选列表：币对、交易所、最新价、24h 涨跌幅、最后更新时间。
- 搜索：输入币种，向已启用交易所并发搜索，结果按交易所分组；点一条加入自选。
- 自选持久化：重启后还在，顺序稳定。
- 定时刷新：默认 10 秒，可设 5/10/30/60 秒；失败保留旧价格并显示简短错误。
- 删除自选：左滑删除，桌面右键菜单也能删。
- 设置：语言、外观、涨跌颜色、刷新间隔、交易所开关、关于。
- 空状态、加载状态、单交易所失败状态。
- 中英双语；数字按 locale 分组。
- 无网络时不崩、不卡界面；请求全在后台线程。

### v1 明确不做

- 不登录、不填 API Key、不下单、不读账户余额。
- 不做 K 线/分时图、不做价格提醒、不做推送。
- 不做云同步、不做多设备、不做 Web 版。
- 不做法币换算、不做投资组合盈亏。
- 不接 undocumented 的网页接口，只用交易所公开 REST API。

## 3. 技术选型

| 用途 | 选择 | 说明 |
|---|---|---|
| UI/窗口 | rune + rune-kit | 路径依赖 ../rune，和钱包一致 |
| HTTP | ureq 3（json + gzip） | 阻塞式，跑在后台线程；gzip 对 Binance 的 18 MB exchangeInfo 很关键 |
| JSON | serde / serde_json | 每个交易所一个响应结构，fixture 测试 |
| 多语言 | rune-i18n（codegen） | locales.json + locales/app/{en,zh-CN}.json，编译期校验 key |
| 数据目录 | directories（桌面）/ Android 沙箱路径 | 复用钱包 store 的 seam |
| 时间/日志 | std::time + eprintln!（后台线程） | 个人工具，不引入日志框架 |

不选 Tauri 的原因：这个 App 没有复杂网页生态需求，Tauri 会多出前端构建、IPC、WebView 差异，窗口也不再是纯 Rust。
不选 egui 的原因：即时模式做列表/设置可以，但排版、动效、移动端质感和 Rune 差一截，而且本机已有 Rune。

## 4. 界面

### 4.1 窗口

- 内容区 390 × 844（逻辑点），桌面居中，resizable: false，min_size 固定成同一尺寸。
- 桌面加 32pt 自绘标题栏：可拖动、最小化、关闭，不提供最大化；手机没有这条。
- 单实例：第二次启动只唤醒已有窗口。
- 深浅色跟随系统，设置里可强制浅色/深色。

### 4.2 自选页

```
┌──────────────────────────────┐
│ 自选                   搜索  编辑 │  48
├──────────────────────────────┤
│ ● BTC / USDT     49,856.41   │  68
│   Binance          +4.44%    │
│ ● ETH / USDT      1,490.86   │
│   OKX              +3.59%    │
│ ...                          │
│                              │
│ 更新于 20:14:47              │  24
├──────────────────────────────┤
│    ★ 自选        ⚙ 设置      │  56
└──────────────────────────────┘
```

- 行：左侧 8pt 交易所色点；中间币对 16 semibold、交易所名 11 secondary；右侧价格 16 mono、涨跌幅 12 带颜色。
- 交易所用固定颜色点区分（Binance 黄、OKX 黑白/蓝），不放大 logo，避免版权和视觉噪音。
- 涨跌颜色默认**红涨绿跌**，设置里可切绿涨红跌。
- 删除：rune-kit 的 SwipeRow 左滑出“删除”；桌面右键 context_menu 同样有“删除”。
- 空状态：只显示“还没有自选”和一个“搜索币种”按钮，不写解释文字。
- 错误：单家交易所失败时，在该交易所的行上保留旧价，页脚显示“币安连接失败 · 重试”；两家都失败时页脚显示“网络连接失败 · 重试”。
- 刷新：不做下拉刷新；定时刷新 + 错误重试即可。页脚时间可点，点一下立即刷新一次。
- 列表用 virtual_rows，行 key 用 exchange/symbol，不要用下标。

### 4.3 搜索页

- 从底部弹出的全屏 sheet（或覆盖内容区的层），顶部输入框自动聚焦，右侧“取消”。
- 输入去抖 250ms；查询串支持 BTC、BTC/USDT、BTC-USDT、BTCUSDT。
- 结果按交易所分组，每行：币对、交易所、报价币；已加入的行显示“已添加”且不可点。
- 每家最多 15 条，总计 30 条；排序：完全匹配 > base 完全匹配 > base 前缀 > 包含；USDT/USDC/USD 市场排前面。
- 点一条：插入自选顶部、落盘、关闭搜索、立即拉一次该行价格。
- 搜索失败保留旧结果，顶部一行“搜索失败 · 重试”。
- 加载中只在输入框右侧转小圈，不整页遮罩。

### 4.4 设置页

分组列表，只有标签和控件，没有说明段落：

- 语言：跟随系统 / 简体中文 / English
- 外观：跟随系统 / 浅色 / 深色
- 涨跌颜色：红涨绿跌 / 绿涨红跌
- 刷新间隔：5 / 10 / 30 / 60 秒
- 交易所：Binance / OKX 开关（至少开一个；关掉后自选里该交易所的行变灰并停止刷新）
- 关于：版本号、数据来源“Binance / OKX 公共行情接口”
- 清空自选（二次确认）

## 5. 数据模型

```rust
enum ExchangeId { Binance, Okx }

struct Pair { base: String, quote: String } // 大写：BTC / USDT

struct Watched {
    exchange: ExchangeId,
    symbol: String,   // 交易所原生：BTCUSDT / BTC-USDT
    pair: Pair,
}

struct Quote {
    last: String,          // 原样保留 API 字符串，展示不经过 f64
    change_pct: Option<f64>, // 只用于正负号和颜色
    high: Option<String>,
    low: Option<String>,
    at_ms: i64,            // 本机收到的时间
    stale: bool,
}

struct SearchHit {
    exchange: ExchangeId,
    symbol: String,
    pair: Pair,
}
```

原则：

- **价格不做算术**。显示用 API 返回的字符串；小数位由交易所的 tickSize / tickSz 决定，最多 8 位，去掉末尾 0；整数部分按 locale 分组（i18n.integer）。
- **涨跌幅可以用 f64**，只用于正负、颜色、+4.44% 这种两位小数展示；不拿它参与金额计算。
- 自选主键是 (exchange, symbol)，同一个币对可以在两家交易所各存一条。
- 自选顺序就是 Vec 顺序，新加的插到最前面；v1 不做拖拽排序。

## 6. 交易所接入

### 6.1 Binance

| 用途 | 请求 | 说明 |
|---|---|---|
| 搜币 | GET https://api.binance.com/api/v3/exchangeInfo | 一次拿全量，缓存到进程内；status == "TRADING"，优先 USDT/USDC |
| 批量报价 | GET /api/v3/ticker/24hr?symbols=["BTCUSDT","ETHUSDT"] | 一次请求覆盖整个自选；返回 lastPrice、priceChangePercent、highPrice、lowPrice |
| 单币报价 | GET /api/v3/ticker/24hr?symbol=BTCUSDT | 加入自选后立即补一次 |

- 符号：base + quote 直接拼接，例如 BTCUSDT。base/quote 从 exchangeInfo 的 baseAsset / quoteAsset 取，不靠猜。
- exchangeInfo 解压后约 18 MB，gzip 后约 340 KB（本机实测）。在启动后 on_ready 后台预取一次，搜索时直接用内存缓存；不落 18 MB 原文盘。
- PRICE_FILTER.tickSize 决定价格小数位。
- 限频：ticker/24hr 带 symbols 权重很低，10 秒一次远低于 6000/分钟。

### 6.2 OKX

| 用途 | 请求 | 说明 |
|---|---|---|
| 搜币 | GET https://www.okx.com/api/v5/public/instruments?instType=SPOT | 1.36 MB，进程内缓存；state == "live" |
| 单币报价 | GET /api/v5/market/ticker?instId=BTC-USDT | 每个自选一条，几百字节；并发上限 3 |
| 全量报价 | GET /api/v5/market/tickers?instType=SPOT | 396 KB，v1 不用它轮询 |

- 符号：BASE-QUOTE，例如 BTC-USDT。
- 返回 last、open24h、high24h、low24h、ts；涨跌幅自己算 (last - open24h) / open24h * 100，open24h == 0 时为 None。
- 限频：单币 ticker 约 20 次/2 秒；自选 20 个、10 秒一轮 = 2 次/秒，安全。自选超过 20 个时改为全量 tickers 或 WebSocket。

### 6.3 Coinbase（v1.1 备用，可选）

已验证可用，先不接 UI：

- 搜币：GET https://api.exchange.coinbase.com/products（357 KB）。
- 报价：GET /products/BTC-USD/stats 一次返回 last、open、high、low、volume；涨跌幅用 (last-open)/open。
- 符号是 BASE-USD，报价币和 USDT 不同，展示时要写清楚 BTC / USD。

### 6.4 轮询还是 WebSocket

v1 用轮询：

- 实现简单，失败重试、限频、缓存都好处理。
- 10 秒对个人看行情足够；真正的“实时”是 v2。
- 接口设计成 QuoteFeed：fn poll(&self, rows: &[Watched]) -> FeedOutcome；v2 加一个 WebSocket 实现，UI 和状态机不动。

v2 WebSocket 方案（先记着）：

- Binance：wss://stream.binance.com:9443/stream?streams=btcusdt@miniTicker/...，断线指数退避，3 分钟 ping。
- OKX：wss://ws.okx.com:8443/ws/v5/public，订阅 {"channel":"tickers","instId":"BTC-USDT"}，25 秒 ping。
- 掉线后先用 REST 补一次，再重连。

### 6.5 搜索缓存与并发

- 两家交易所的完整合约列表在**进程内**缓存，首次搜索预取；TTL 24 小时，App 不重启就不重复下载。
- 搜索时只做本地过滤，不再每敲一个字打一次网络。
- 并发搜索两家；结果用请求序号/Latest 丢弃过期答案，避免慢请求覆盖新查询。
- 只用公开接口，不发送 API Key，不带用户标识；UA 写 market/0.1 (personal)。

## 7. 架构

### 7.1 目录

```
market/
  Cargo.toml
  build.rs                 # rune-i18n codegen
  rune.toml                # 热更新范围
  locales.json
  locales/app/en.json
  locales/app/zh-CN.json
  src/
    main.rs                # 桌面入口 + single_instance
    lib.rs                 # AppSpec / poll / SCENES
    app.rs                 # State、Screen、Search、Feed、tick
    view.rs                # 根视图 + 标题栏/底部导航
    ui/
      mod.rs
      chrome.rs            # 标题栏、底部导航、页面框架
      watchlist.rs
      search.rs
      settings.rs
      icons.rs
    model.rs               # Pair/ExchangeId/Watched/Quote、格式化
    exchanges/
      mod.rs               # Exchange trait、注册表
      binance.rs
      okx.rs
      fixtures/            # 测试用 JSON
    feed.rs                # QuoteFeed、轮询节奏、错误/退避
    prefs.rs               # 读写 prefs.json + quotes.json
    store.rs               # 数据目录、原子写
    i18n.rs                # include! + 语言协商
    scenes/
    tests/
```

文件按能力拆，单文件控制在 450 行左右；app.rs 不超过 600 行。

### 7.2 状态

```rust
enum Screen { Watchlist, Settings }

enum Search {
    Closed,
    Open { query: TextEdit, hits: Vec<SearchHit>, phase: SearchPhase },
}

enum SearchPhase { Idle, Loading, Ready, Failed(String) }

struct State {
    screen: Screen,
    search: Search,
    watched: Vec<Watched>,
    quotes: BTreeMap<RowKey, Quote>,
    feed: Feed,             // Idle / Loading / Ready { at } / Partial { errors }
    prefs: Prefs,
    now: i64,
    is_scene: bool,
}
```

- 一个 State，一个 Screen 枚举；不要用一堆 bool 拼模式。
- poll 只在可见状态变化时返回 true。
- 定时刷新用 tx.wake_at，到点后 poll 发起后台请求。
- 后台结果通过 rune::Latest<T> 回到 poll，UI 线程只改 State。

### 7.3 请求流

```
用户输入 / 定时器到点
        ↓
State 里 prepare 请求（快照 rows / query）
        ↓
Latest::request(..., |input| ureq 阻塞请求)
        ↓（后台线程）
答案落地，waker 唤醒窗口
        ↓
poll 里 take()，更新 quotes / hits，返回 true
        ↓
view 重绘
```

- 搜索用 Latest<SearchOutcome> + .debounce(250ms)，天然“最新一次生效”。
- 刷新用 Latest<FeedOutcome>；上一轮没回来时下一轮直接取代它，不会堆积。
- 单次请求超时 8–10 秒；网络错误映射成短错误码，不把底层错误直接丢给界面。
- 退出时 cancel 两个 Latest，避免关窗后还唤醒。

### 7.4 持久化

prefs.json（小、用户操作后写、原子替换）：

```json
{
  "locale": "system",
  "appearance": "system",
  "up_down": "red_up",
  "refresh_secs": 10,
  "binance": true,
  "okx": true,
  "watched": [
    { "exchange": "binance", "symbol": "BTCUSDT", "base": "BTC", "quote": "USDT" }
  ]
}
```

quotes.json（只做启动时的占位缓存，可为空）：

- 每行最后价格、涨跌幅、时间；App 正常关闭时写一次。
- 启动先画缓存值，标成 stale；首次刷新成功后覆盖。
- 不写“每次刷新都落盘”，避免后台反复写文件。

### 7.5 多语言

- rune-i18n codegen：locales.json 声明 en、zh-CN，locales/app/*.json 是平面 key-value。
- en 是源语言和回退；build.rs 在缺 key 时直接编译失败。
- 默认跟随系统语言，设置里可覆盖；“跟随系统”存空字符串。
- 文案只保留标签、按钮、错误、风险提示；不写解释段落。
- 数字分组、百分比走 locale；价格小数位走 tickSize，二者分开。

### 7.6 线程与生命周期

- 网络只在 ureq 后台线程；view 不读文件、不读时钟、不发请求、不加锁。
- State::default 只做小文件读取（prefs/quotes）和语言协商；网络预取放 on_ready。
- 事件到达用 tx.instant()，避免启动第一秒还在动画。
- 只有一个窗口；headless 截图不抢单实例。

## 8. 里程碑

### M0 骨架（0.5–1 天）

- 新建 D:\web\market，Cargo 指向 ../rune，固定 390 × 844 窗口。
- 标题栏 + 底部两个 Tab + 主题 + prefs 读写。
- 空的自选页、空的设置页；中英文字典骨架。
- 验收：cargo run 打开就是 App 大小；两个 Tab 能切；重启语言/主题还在。

### M1 纯模型 + 假数据界面（1 天）

- Pair/Watched/Quote、价格格式化、涨跌颜色、搜索排序。
- 自选列表、搜索 sheet、设置页全部用假数据渲染。
- 空/加载/错误/已添加状态；每个状态一个 scene + 截图。
- 验收：不联网也能把两个页面点通；截图在 zh/en、深/浅色下都正常。

### M2 接入 Binance + OKX 搜索（1 天）

- Exchange trait + 两个 adapter；fixture 解析测试。
- 启动预取合约列表；搜索本地过滤；Latest 去抖 + 丢弃过期结果。
- 加入自选后立即取一次价。
- 验收：输入 BTC 能同时看到 BTC/USDT（两家），点一条能进自选并显示价格。

### M3 实时刷新 + 错误处理（1–2 天）

- 批量/单币报价、10 秒轮询、退避、单交易所失败、旧价保留。
- 关闭交易所开关、空自选不请求、页面不在自选时暂停。
- 验收：拔网线后界面不卡、旧价还在、错误可重试；恢复后自动更新。

### M4 设置、持久化、打磨（1 天）

- 语言/外观/涨跌色/刷新间隔全部生效并落盘。
- 删除（左滑 + 右键）、清空自选、关于页。
- 页脚更新时间、stale 标记、无障碍标签、键盘路径。
- 验收：冷启动恢复自选和缓存；所有设置重启后保持。

### M5 打包与可选扩展（之后）

- Windows release exe + 图标；macOS/Linux 构建脚本。
- Android/iOS 按 Rune host 接入（先保证代码不写死桌面路径）。
- v2：WebSocket、24h 迷你走势图、Coinbase 备用源、价格提醒。

## 9. 测试

- **单元测试**：符号规范化（BTC/USDT → BTCUSDT / BTC-USDT）、搜索排序、fixture 解析、tickSize 小数位、涨跌幅格式化、prefs 往返、去重/删除。
- **Runtime 测试**：Tab 切换、搜索去抖、点结果加入自选、左滑删除、设置改主题/间隔、定时器到点只发一次请求。网络用 FakeExchange，不碰真实接口。
- **场景**：watchlist-empty、watchlist、watchlist-error、search、search-loading、search-empty、settings、about；不依赖网络、密钥、时钟。
- **截图**：--scale 2 看中英文、深浅色；重点看长币对名、超大/超小价格、错误行是否溢出。
- **真实接口冒烟**：#[ignore] 测试或 --check-apis 隐藏参数，手动跑一次 Binance/OKX 的单币报价；不放进日常 cargo test，避免网络抖动导致红。
- 本机 2026-12-10 实测：Binance / OKX / Coinbase / Bybit 的 HTTPS 接口均返回 200，可以做直连方案。

## 10. 风险与对策

| 风险 | 对策 |
|---|---|
| Binance/OKX 在某些地区被墙或返回 451 | 每家单独报错，不影响另一家；v1.1 接 Coinbase 备用 |
| 公开接口改字段/下线 | 每个 adapter 独立解析 + fixture 测试；失败只影响一家 |
| Binance exchangeInfo 太大 | gzip + 启动预取 + 进程内缓存；不每次搜索下载 |
| OKX 全量 tickers 太大 | 自选 ≤20 时逐币请求；更多时改全量或 WebSocket |
| 限频 429/418 | 读 Retry-After，指数退避，页脚提示“请求过于频繁” |
| 价格精度/科学计数法 | 保留 API 原始字符串，按 tickSize 裁剪，不经过 f64 |
| 秒级“实时”预期 | v1 明确 10 秒轮询；需要秒级再上 WebSocket |
| 桌面窗口被当成网页/工具 | 固定手机尺寸 + 自绘标题栏 + 底部导航，保持 App 形态 |
| 证书/代理环境 | 用系统根证书（ureq rustls）；代理走系统环境变量，设置里不做复杂代理页 |
| 打包后数据目录 | 桌面用 directories，Android 用沙箱路径；统一走 store seam |

## 11. 待确认

1. 项目名用 market 可以吗？还是叫 ticker / coinwatch。
2. 交易所先只做 Binance + OKX，还是第一版就把 Coinbase 作为第三个开关？
3. 语言先中英双语够不够？如果只需要中文，可以再省一套 key。
4. 第一版只验 Windows，还是同时把 Android 构建跑通？
5. 刷新默认 10 秒可以接受吗？还是要直接上 WebSocket 秒级。
6. 涨跌颜色默认红涨绿跌（A 股习惯），还是绿涨红跌（欧美习惯）。

确认后按 M0 → M4 开始，先把骨架和假数据界面做出来，再接真实接口。

## 12. 自选同步（2026-12-13 实现）

第 2 节的「不做云同步」只约束 v1。现在自选列表可以放在用户自己的 Cloudflare R2 存储桶里：

- 设置 → Cloudflare R2 填 Account ID / Access key ID / Secret access key 三项。存储桶不填，
  固定是代码里的 `market`（`sync::BUCKET`）。点「连接」就是一次真实往返：桶和桶里的
  `watchlist.json` 不存在就建出来（HEAD 404 → PUT 建桶，409 说明桶已存在），成功才把凭证写进
  数据目录的 `r2.json`。之后设置页只显示桶名、账户、「已填入」和删除键；删除只清本机凭证，
  R2 上的数据不动。
- 每次自选变化（增删清空、拖动排序）整份上传，带一个新的随机后缀（revision）。启动时和之后每 30 秒
  读一次对象：后缀和本机记的不一样就用 R2 上的列表覆盖本机，最后写入的设备说了算。本地有未上传的
  改动时（`r2.json` 的 `dirty`），下次启动先传再读，改动不会只停在本机。
- R2 走 S3 接口，请求用 AWS SigV4 签名，`sha2` + `hmac` 两个纯 Rust crate，签名对着 AWS 公开的
  示例向量做测试。自建桶需要 Admin 权限的 API Token。
