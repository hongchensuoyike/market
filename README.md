# Market

一个简单的看行情软件。Rust + Rune（GPU UI）开发，自选列表、搜索添加、点开看K线。加密货币的 K 线弹框里可以一键切换到与同交易所 BTC 的对比视图，上下两块 K 线和成交量按时间对齐；对比图下方显示客观统计：逆势上涨/下跌根数、各自方向的成交额倍数和相对BTC的涨跌差。数据来自网络公开接口，覆盖加密货币、美股、A股和指数。只看价格、不交易。界面支持简体中文、英语。

自选列表可以放在自己的 Cloudflare R2 存储桶里，多台设备共用一份。

<img src="docs/watchlist.png" width="250" alt="自选列表"> <img src="docs/search.png" width="250" alt="搜索"> <img src="docs/chart.png" width="250" alt="K 线">

## 自选同步（Cloudflare R2，可选）

设置 → Cloudflare R2 里填三项，点「连接」：

- **Account ID**：Cloudflare 控制台里的账户 ID（32 位十六进制）。
- **Access key ID** / **Secret access key**：R2 → Manage R2 API Tokens 创建的 S3 凭证。

存储桶不用填：每个构建固定用自己的 `market`，第一次连接时自动创建。

连接时 App 先确认存储桶和桶里的 `watchlist.json` 存在，没有就创建；校验通过后设置页只显示桶名、账户和「已填入」，右边的删除按钮清掉本机凭证（R2 上的数据不动），删掉之后可以重新填。

- 每次自选变化（添加、删除、清空、拖动排序）都把整份列表传上去，并带一个新的随机后缀。
- 启动时和之后每 30 秒读一次 R2 上的对象：后缀和本机记的不一样，就用 R2 上的列表覆盖本机，所以最后写入的那台设备说了算。
- 只同步自选列表，不同步其他设置。令牌不进数据目录：它存在系统凭据存储里——Windows 凭据管理器（DPAPI 加密，仅当前用户）、macOS / iOS 钥匙串、Linux Secret Service（GNOME Keyring / KWallet）、Android Keystore（Keystore 里不可导出的 AES 密钥加密后放在应用私有目录），条目名是 `dev.market.r2`，账户名是账户 ID。`r2.json`（和 `prefs.json` 同一个目录）只记账户 ID、R2 上的版本号和「待上传」标记，拷贝数据目录不等于拷贝令牌。

自动建桶要 Admin 权限的 API Token；只有 Object Read & Write 的话，先在 R2 控制台建一个叫 `market` 的桶再填。

## 许可证

MIT 协议，全文见 [`LICENSE`](LICENSE)。

软件按「原样」提供，不附带任何明示或默示的担保。行情数据来自第三方公开接口，可能有延迟、缺失或错误，仅供参考，不构成投资建议；据此做出的任何决定及其后果由使用者自行承担。
