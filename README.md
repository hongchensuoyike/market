# Market

个人自用的只读行情查看器。Rust + Rune，桌面窗口固定成 390 × 844 的手机尺寸，底部三个 Tab：
自选、行情和设置。价格来自 Binance / OKX 的公开现货接口和东方财富的公开行情接口（美股、A 股、
指数）；市值排名来自 CoinGecko 的公开接口。不需要账号、API Key 或任何密钥。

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

### Android 模拟器

Windows 上运行 `scripts\android-emulator.cmd`：它会启动（或复用）`market-avd` 模拟器、构建 APK、安装并打开 App。
不需要 Gradle；构建用的是 SDK 自带的 aapt2 / d8 / zipalign / apksigner 加 Rune 的 Kotlin 宿主。

```sh
scripts\android-emulator.cmd                   # 模拟器 + 构建 + 安装 + 启动
scripts\android-emulator.cmd -Release          # release 构建
scripts\android-emulator.cmd -NoBuild          # 只装上次的 APK 并启动
scripts\android-emulator.cmd -Avd NAME         # 换一个 AVD
scripts\android-emulator.cmd --build-only      # 只出 APK，不启动模拟器
scripts\android-emulator.cmd --abi arm64-v8a   # 真机用 arm64
```

需要 Android SDK（`ANDROID_HOME` 或 `%LOCALAPPDATA%\Android\Sdk`，含 platform-tools、emulator、
一张 x86_64 系统镜像、NDK、platform 和 build-tools）、JDK 21（java、keytool）和 kotlinc，
以及 `rustup target add x86_64-linux-android`。首次构建要编译整条 GPU 栈，时间比较长。

## 功能

- 自选：币对、交易所、最新价、24h 涨跌幅；默认 10 秒刷新，可设 5/10/30/60 秒。一行可以是币对、美股、A 股或指数：币对显示 `BTC / USDT`；个股显示代码（`AAPL`、`600000`）和它自己的名称（苹果、浦发银行）；指数反过来，名称在上（沪深300、纳斯达克100）、代码在下（`000300`、`NDX100`），因为指数的名字才是人认得的那一半。价格一律来自该标的的源，互不混用。页面没有大标题，列表直接从顶部开始。停在自选页时再点一次底部的「自选」格：列表回到第一行并立即刷新一次。
- 行情：币安有 USDT 现货的市值前 100 个币，按 CoinGecko 市值排名从高到低；价格由币安一次批量接口刷新（权重 40，不是 100 次请求）。每行右侧的星号加入自选（已加入的显示实心星）。页面同样没有大标题，列表从顶部开始。底部导航栏中间的行情格是这一页唯一的动作，但它只换图标：列表在顶部时是放大镜（点一下打开搜索），往下拉过第一行后变成向上箭头（点一下平滑回到列表顶部），字始终是「行情」。
- K 线弹框：自选或行情页点一行弹出，宽度 90vw、水平垂直居中。上面是开/高/低/收四列，下面一行分两列：左边成交额（计价币，USDT）、右边成交量（基础币），标题和数字在同一行；再下面是蜡烛图、成交量柱状图（同槽位、同涨跌色，最大一根占满高度），最下面一行是这根蜡烛的日期。可切换日/周/月/年：日/周/月各取最近 60 根；年线用交易所的 UTC 月线（OKX 用 `1Mutc`）一次取 300 根，按 UTC 年份合成（开=首月开、收=末月收、高/低取极值、量和成交额相加），上市首年和当前年份是不完整的。开/高/低/收、成交额、成交量都跟着指针（拖动、方向键同理）指向的那根蜡烛走，指针离开图面就回到最新一根；日期以那根蜡烛的定位竖线为中线，年线只显示年份，靠最左或最右时向里收一点。指针在成交量图上也能读同一根蜡烛；图上不叠价格框。图里不画分割线。Esc、关闭按钮退出。
- 搜索：输入 `BTC`、`BTC/USDT`、`BTC-USDT` 或 `BTCUSDT` 找币对；输入 `AAPL`、`TSLA` 找美股，输入 `600000`、`茅台` 找 A 股（代码、拼音或中文名都行），输入 `沪深300`、`纳斯达克100` 找指数。结果按交易所分组，点右侧星号加入自选；行本身不添加，加完留在搜索页继续加。搜索是独立的一页，自带底部导航栏：列表在顶部时点底部行情格的放大镜进入，点任意 Tab 或右上角取消离开。
- 删除：行数据块从右往左滑过约 32pt（触控或鼠标拖动）才开始露出删除按钮，点击删除；桌面也可右键。滑动状态复用 `rune-kit` 的 `SwipeState`。
- 排序：原地点按不足 0.2 秒仍是打开 K 线；按住 0.2 秒该行直接抬起——蓝色描边和投影、右侧价格换成蓝色拖动把手、其余行变暗——拖过半个行高就与相邻行交换，松手保存。
- 图标：自选、行情、搜索和 K 线弹框都显示币种图标。图标随程序内置（`assets/coin-icons/`，来源见其中的 `SOURCES.md`），按交易所的币种符号匹配，`1000PEPE` 这类倍数币回退到 `PEPE`；没有图标的币显示首字母圆标。不联网取图标。
- 设置：跟随系统/中文/英文、跟随系统/浅色/深色、红涨绿跌/绿涨红跌、刷新间隔、数据源开关（Binance、OKX、美股、A 股、指数，最后一个开着的不许关）、清空自选。页面也没有大标题，内容直接从顶部开始。
- 界面布局：行高、底部栏高度、底部栏内容垂直位置；手机上还能调内容距窗口顶部的间距（默认 50pt，列表从状态栏下面滑过）。不安卓/iOS 的系统安全区，顶部和底部位置完全由这几个滑杆决定。滑杆、加减按钮随时生效并保存。
- 缓存：`quotes.json` 保存上次价格，启动先显示旧值再刷新；`markets.json` 保存市值排名，6 小时内不再请求 CoinGecko。不保存任何敏感数据。
- 失败：单个数据源失败不影响其它源；保留旧价格，页脚显示错误和重试。全部被请求的源都失败时才显示“网络连接失败”。

## 数据与目录

- Binance：`/api/v3/exchangeInfo` 搜币，`/api/v3/ticker/24hr?symbols=[...]` 批量报价（单次上限 100 个币）；行情页的 100 个币也走这一个请求；弹框的 K 线用 `/api/v3/klines?symbol=...&interval=1d|1w|1M&limit=60`。
- OKX：`/api/v5/public/instruments?instType=SPOT` 搜币，`/api/v5/market/ticker?instId=...` 逐币报价，K 线用 `/api/v5/market/candles?instId=...&bar=1D|1W|1M&limit=60`（返回新到旧，解析时翻成旧到新）。
- CoinGecko：`/api/v3/coins/markets?vs_currency=usd&order=market_cap_desc&per_page=250` 只取市值排名，不取价格。匿名接口约 4–5 次/分钟就到限额，所以结果缓存 6 小时。
- 东方财富（美股、A 股与指数）：`/api/qt/stock/get?secid=105.AAPL` 逐只报价（返回按 `f59` 小数位缩放的整数，价格由整数还原成十进制字符串，全程不过 `f64`）；`/api/qt/stock/kline/get?secid=...&klt=101|102|103&fqt=0&lmt=60` 取日/周/月 K 线，年线由月线按 UTC 年合成；`/api/suggest/get` 按代码、拼音或中文名搜。secid 就是接口返回的 `105.AAPL` / `1.600000` / `100.NDX100`，原样存进自选，不自己拼。搜索按接口给的分类分源：`AStock` 归 A 股，`UsStock` 归美股，`Index` / `UniversalIndex` / `NDI` 归指数（分别是 A 股指数、美股指数和纳斯达克自家的指数系列），基金、债券、港股、德股一律不收。
- 只用公开接口；没有登录、下单、账户或密钥，也没有遥测。出站只访问
  `api.binance.com`、`www.okx.com`、`api.coingecko.com`、`push2.eastmoney.com`、
  `push2his.eastmoney.com` 和 `searchapi.eastmoney.com`（如果用了出站防火墙，需要放行本程序）。
- 偏好和缓存放在系统数据目录下的 `market/data/`（Windows 是 `%APPDATA%\market\data`，Linux/macOS 走 XDG，Android 是应用沙箱）。

## 结构

```text
build.rs            扫描 assets/coin-icons，生成内置图标表
src/app.rs          State、Screen、搜索/刷新/K 线状态机、Latest 后台结果
src/view.rs         根视图、桌面标题栏、搜索层、K 线层、清空确认层
src/ui/             设计系统、标题栏/底部导航、自选、行情、搜索、设置、K 线弹框、图标
src/coins.rs        币种图标：符号→内置 SVG/PNG、ImageCache 解码、首字母回退
src/model.rs        Pair/Watched/Quote、价格/涨跌幅格式化、查询归一化、整数与十进制字符串互转
src/exchanges/      Binance/OKX/Eastmoney/CoinGecko 适配器、进程内合约缓存、HTTP 错误映射
src/prefs.rs        偏好与行情缓存
src/store.rs        数据目录、原子写
src/i18n.rs         中英双列静态表；t!/tf! 在 const 中检查 key
src/scenes/         无网络截图场景
assets/coin-icons/  内置币种图标（<ticker>.svg|png）与来源说明
assets/app-icon/    应用图标母版（app-icon.svg）、各尺寸 PNG、Windows .ico 与 Android 图标
android/            AndroidManifest 与启动图标（Kotlin 宿主来自 ../rune）
scripts/            启动、刷新 Rune、抓取图标、Android 构建等平台脚本
```

## 已知取舍

- v1 用 REST 轮询，不是 WebSocket；10 秒对个人看盘够用。
- 中文/英文直接放在 `src/i18n.rs` 的两列表里，不依赖 ICU 或构建期代码生成；加语言就是加一列。
- Binance 的 `exchangeInfo` 解压后约 18 MB，首次启动后台预取一次，搜索时用内存缓存。
- OKX 没有批量单币 ticker 的轻量接口；v1 对每个自选并发请求，超过二十个币时再考虑 WebSocket。
- 行情页的“市值前 100”实际是“币安有 USDT 现货的市值前 100”：全球市值前 100 里约四成币安不上（稳定币、LEO/WBT/OKB 等），跳过后由后面的币补满 100 个。币种按 ticker 精确匹配，改名币（例如 CoinGecko 的 `gram` 与币安的 `TON`）会被跳过。
- 市值排名 6 小时更新一次，新上市或名次刚变化的币最多延迟 6 小时才反映。
- 第一版在 Windows 上验证；Android 有 `scripts\android-emulator.cmd`（构建 + 模拟器启动），iOS 还没有构建入口。
- 股票的 K 线取不复权（`fqt=0`）：前复权在长期高分红的老股上会把历史价算成负数（浦发银行 1999 年是 `-1.48`），不复权永远是当天真实成交价，最新一根正好等于列表里的现价；代价是跨越拆股的那一段会看到台阶。A 股的成交量是“手”，代码里统一乘 100 变成股，美股本来就是股 —— 判断依据是标的自己的 secid 前缀（`1.`/`0.` 是 A 股、`105.`/`106.`/`107.` 是美股、`100.`/`251.` 是指数），不是数据源。
- 股票名称和成交量单位都跟着东方财富：名称是中文（美股也是“苹果”“英伟达”），A 股/美股的 K 线日期是当地交易日，不做时区换算。A 股没有夜间交易，闭市期间价格不动，行上的时间戳停在最后一次成交。
- 东方财富的 suggest 接口给出股票、基金、指数等多种分类：只收 `AStock`、`UsStock` 里的普通股票和上面三类指数，A 股 ETF、港股、德股不进搜索。
- 指数没有计价币：行上的“计价”一半填的是 `PTS`（点），界面上不显示；A 股指数有成交额，美股指数东方财富不给成交额（恒为 `0.00`），K 线弹框里那一列就会读成 0。
- Android 的状态栏/导航栏图标跟随 App 的「外观」设置：`MarketActivity` 从 `prefs.json` 读 `appearance`，
  切换浅色/深色时由文件监听立即重设，系统深浅色变化时也重设。