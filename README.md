# Market

个人自用的只读行情查看器。Rust + Rune，桌面窗口固定成 390 × 844 的手机尺寸，底部两个 Tab：
自选和设置。数据来自 Binance / OKX 的公开现货接口，不需要账号、API Key 或任何密钥。

## 运行

Windows 双击 `run.cmd`，或：

```sh
cargo run --offline
```

`run.cmd` 会先增量构建，然后只留下 App 窗口；如果程序已经开着，它会把这次启动交给已有窗口。

依赖来自同级的 Rune 检出 `../rune`，首次构建会编译 Rune 和 GPU 栈，时间比较长。

常用命令：

```sh
cargo test --offline                 # 模型、解析、偏好和 Runtime UI 测试
cargo check --all-targets --offline
cargo run --offline -- --list-scenes
cargo run --offline -- --snap tmp/watchlist.png --scene watchlist --settle --scale 2
cargo run --offline -- --snap tmp/settings-zh.png --scene settings-zh --settle --scale 2
cargo test --offline live_apis_answer -- --ignored --nocapture   # 真实接口冒烟
```

无窗口截图默认按 390 × 876 渲染：上面 32pt 是桌面标题栏，下面是固定的 390 × 844 内容区。

## 功能

- 自选：币对、交易所、最新价、24h 涨跌幅、更新时间；默认 10 秒刷新，可设 5/10/30/60 秒。
- 搜索：输入 `BTC`、`BTC/USDT`、`BTC-USDT` 或 `BTCUSDT`，结果按交易所分组，点一条加入自选。
- 删除：行数据块从右往左滑（触控或鼠标拖动）呼出删除按钮，点击删除；桌面也可右键。滑动状态复用 `rune-kit` 的 `SwipeState`。
- 设置：跟随系统/中文/英文、跟随系统/浅色/深色、红涨绿跌/绿涨红跌、刷新间隔、交易所开关、清空自选。
- 界面布局：顶栏高度、顶栏内容垂直位置、行高、底部栏高度、底部栏内容垂直位置；手机上还能调状态栏下方的顶部间距。滑杆、加减按钮随时生效并保存。
- 缓存：`quotes.json` 保存上次价格，启动先显示旧值再刷新；不保存任何敏感数据。
- 失败：单家交易所失败不影响另一家；保留旧价格，页脚显示错误和重试。

## 数据与目录

- Binance：`/api/v3/exchangeInfo` 搜币，`/api/v3/ticker/24hr?symbols=[...]` 批量报价。
- OKX：`/api/v5/public/instruments?instType=SPOT` 搜币，`/api/v5/market/ticker?instId=...` 逐币报价。
- 只用公开行情接口；没有登录、下单、账户或密钥，也没有遥测。出站只访问
  `api.binance.com` 和 `www.okx.com`（如果用了出站防火墙，需要放行本程序）。
- 偏好和缓存放在系统数据目录下的 `market/data/`（Windows 是 `%APPDATA%\market\data`，Linux/macOS 走 XDG，Android 是应用沙箱）。

## 结构

```text
src/app.rs          State、Screen、搜索/刷新状态机、Latest 后台结果
src/view.rs         根视图、桌面标题栏、搜索层、清空确认层
src/ui/             设计系统、标题栏/底部导航、自选、搜索、设置、图标
src/model.rs        Pair/Watched/Quote、价格/涨跌幅格式化、查询归一化
src/exchanges/      Binance/OKX 适配器、进程内合约缓存、HTTP 错误映射
src/prefs.rs        偏好与行情缓存
src/store.rs        数据目录、原子写
src/i18n.rs         中英双列静态表；t!/tf! 在 const 中检查 key
src/scenes/         无网络截图场景
```

## 已知取舍

- v1 用 REST 轮询，不是 WebSocket；10 秒对个人看盘够用。
- 中文/英文直接放在 `src/i18n.rs` 的两列表里，不依赖 ICU 或构建期代码生成；加语言就是加一列。
- Binance 的 `exchangeInfo` 解压后约 18 MB，首次启动后台预取一次，搜索时用内存缓存。
- OKX 没有批量单币 ticker 的轻量接口；v1 对每个自选并发请求，超过二十个币时再考虑 WebSocket。
- 第一版在 Windows 上验证；代码按 Rune 的五端写，Android/iOS 还需要各自跑通构建。