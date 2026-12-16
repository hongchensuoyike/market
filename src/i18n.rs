//! Two catalogs in one table: English (source) and Simplified Chinese.
//!
//! `t!` resolves the key in a `const`, so a typo fails the build without a code generator or
//! a network dependency. Add a language by adding one column to every row.

use std::fmt::Display;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const TEXTS: &[(&str, [&str; 2])] = &[
    ("app.name", ["Market", "行情"]),
    ("nav.watchlist", ["Watchlist", "自选"]),
    ("nav.search", ["Search", "搜索"]),
    ("nav.settings", ["Settings", "设置"]),
    ("watchlist.empty", ["Nothing watched yet", "还没有自选"]),
    ("watchlist.move_up", ["Move up", "上移"]),
    ("watchlist.move_down", ["Move down", "下移"]),
    ("watchlist.move_top", ["Move {{pair}} to top", "将 {{pair}} 置顶"]),
    ("watchlist.move_bottom", ["Move {{pair}} to bottom", "将 {{pair}} 置底"]),
    ("watchlist.mode_reorder", ["Drag to sort", "拖动排序"]),
    ("watchlist.mode_delete", ["Batch delete", "批量删除"]),
    ("watchlist.delete", ["Delete {{pair}}", "删除 {{pair}}"]),
    ("feed.loading", ["Loading", "加载中"]),
    ("feed.network_error", ["Network error", "网络连接失败"]),
    ("feed.exchange_error", ["{{exchange}} · {{reason}}", "{{exchange}} · {{reason}}"]),
    ("feed.retry", ["Retry", "重试"]),
    ("chart.view", ["View the {{pair}} chart", "查看 {{pair}} K 线"]),
    ("chart.candles", ["{{pair}} candlesticks and volume", "{{pair}} K 线图与成交量"]),
    ("chart.range", ["Chart interval", "K 线周期"]),
    ("chart.day", ["Day", "日"]),
    ("chart.week", ["Week", "周"]),
    ("chart.month", ["Month", "月"]),
    ("chart.year", ["Year", "年"]),
    ("chart.open", ["Open", "开"]),
    ("chart.high", ["High", "高"]),
    ("chart.low", ["Low", "低"]),
    ("chart.close", ["Close", "收"]),
    ("chart.volume", ["Volume", "成交量"]),
    ("chart.turnover", ["Turnover", "成交额"]),
    ("chart.compare", ["vs BTC", "对比 BTC"]),
    (
        "chart.compare_candles",
        ["{{btc}} and {{pair}} candlesticks and volume", "{{btc}} 与 {{pair}} K 线图与成交量"],
    ),
    ("chart.compare_up", ["Up vs BTC", "逆势上涨"]),
    ("chart.compare_down", ["Down vs BTC", "逆势下跌"]),
    ("chart.compare_volume_up", ["Up turnover ratio", "上涨成交额倍数"]),
    ("chart.compare_volume_down", ["Down turnover ratio", "下跌成交额倍数"]),
    ("chart.compare_relative", ["Relative return", "相对BTC"]),
    ("chart.loading", ["Loading candles", "K 线加载中"]),
    ("chart.failed", ["Candles unavailable", "K 线加载失败"]),
    ("search.title", ["Search", "搜索"]),
    ("search.placeholder", ["BTC, AAPL or 600000", "BTC、AAPL 或 600000"]),
    ("search.empty", ["No results", "没有找到"]),
    ("search.failed", ["Search failed", "搜索失败"]),
    ("search.add", ["Add", "添加"]),
    ("search.added", ["Added", "已添加"]),
    ("search.searching", ["Searching", "搜索中"]),
    ("settings.language", ["Language", "语言"]),
    ("settings.language_system", ["System", "跟随系统"]),
    ("settings.appearance", ["Appearance", "外观"]),
    ("settings.appearance_system", ["System", "跟随系统"]),
    ("settings.appearance_light", ["Light", "浅色"]),
    ("settings.appearance_dark", ["Dark", "深色"]),
    ("settings.layout", ["Layout", "界面布局"]),
    ("settings.phone_top", ["Phone top spacing", "手机顶部间距"]),
    ("settings.row_h", ["Row height", "行高"]),
    ("settings.bottom_h", ["Bottom bar height", "底部栏高度"]),
    ("settings.bottom_y", ["Bottom bar content offset", "底部栏内容垂直位置"]),
    ("settings.updown", ["Price colors", "涨跌颜色"]),
    ("settings.updown_red", ["Red up", "红涨绿跌"]),
    ("settings.updown_green", ["Green up", "绿涨红跌"]),
    ("settings.refresh", ["Refresh interval", "刷新间隔"]),
    ("settings.refresh_5", ["5s", "5 秒"]),
    ("settings.refresh_10", ["10s", "10 秒"]),
    ("settings.refresh_30", ["30s", "30 秒"]),
    ("settings.refresh_60", ["60s", "60 秒"]),
    ("settings.sync", ["Cloudflare R2", "Cloudflare R2"]),
    ("sync.account", ["Account ID", "帐户 ID"]),
    ("sync.access_key", ["Access key ID", "访问密钥 ID"]),
    ("sync.secret", ["Secret access key", "秘密访问密钥"]),
    ("sync.bucket", ["Bucket: {{bucket}}", "存储桶：{{bucket}}"]),
    ("sync.connect", ["Connect", "连接"]),
    ("sync.verifying", ["Checking", "校验中"]),
    ("sync.saved", ["Saved", "已填入"]),
    ("sync.error.fields", ["Check the four fields", "请检查这四项"]),
    ("sync.error.auth", ["Access denied", "密钥无效或权限不足"]),
    ("sync.error.parse", ["Not a watchlist object", "R2 上的数据无法识别"]),
    (
        "sync.error.store",
        ["Couldn't save the token on this device", "无法把令牌保存到本机"],
    ),
    ("settings.about", ["About", "关于"]),
    ("settings.version", ["Version {{version}}", "版本 {{version}}"]),
    ("settings.source", ["Prices from Binance, OKX and Tencent", "价格来自 Binance、OKX、腾讯"]),
    ("settings.clear", ["Clear watchlist", "清空自选"]),
    ("settings.clear_title", ["Clear the watchlist?", "清空自选？"]),
    ("common.delete", ["Delete", "删除"]),
    ("common.cancel", ["Cancel", "取消"]),
    ("common.clear", ["Clear", "清空"]),
    ("common.close", ["Close", "关闭"]),
    ("common.minimize", ["Minimize", "最小化"]),
    ("common.maximize", ["Maximize", "最大化"]),
    ("common.restore", ["Restore", "还原"]),
    ("common.retry", ["Retry", "重试"]),
    ("common.back", ["Back", "返回"]),
    ("error.timeout", ["Request timed out", "请求超时"]),
    ("error.network", ["Network error", "网络错误"]),
    ("error.rate", ["Too many requests", "请求过于频繁"]),
    ("error.http", ["Request failed ({{code}})", "请求失败（{{code}}）"]),
    ("error.parse", ["Bad response", "返回数据异常"]),
    ("exchange.binance", ["Binance", "币安"]),
    ("exchange.okx", ["OKX", "OKX"]),
    ("exchange.us_stock", ["US stocks", "美股"]),
    ("exchange.cn_stock", ["A-shares", "A股"]),
    ("exchange.index", ["Indices", "指数"]),
];

const fn eq(a: &str, b: &str) -> bool {
    let a = a.as_bytes();
    let b = b.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

pub const fn key_pair(key: &str) -> [&'static str; 2] {
    let mut i = 0;
    while i < TEXTS.len() {
        if eq(TEXTS[i].0, key) {
            return TEXTS[i].1;
        }
        i += 1;
    }
    panic!("unknown i18n key")
}

static LOCALE: AtomicUsize = AtomicUsize::new(0);

pub fn locale() -> usize {
    LOCALE.load(Ordering::Acquire)
}

pub fn set_locale(index: usize) -> bool {
    if index > 1 {
        return false;
    }
    LOCALE.swap(index, Ordering::AcqRel) != index
}

pub fn system_locale() -> usize {
    match sys_locale::get_locale() {
        Some(tag) if tag.to_ascii_lowercase().starts_with("zh") => 1,
        _ => 0,
    }
}

pub fn find_locale(id: &str) -> Option<usize> {
    match id {
        "zh-CN" | "zh-Hans" => Some(1),
        "en" => Some(0),
        _ => None,
    }
}

pub fn render(template: &str, args: &[(&str, &dyn Display)]) -> String {
    let mut text = template.to_string();
    for (name, value) in args {
        text = text.replace(&format!("{{{{{name}}}}}"), &value.to_string());
    }
    text
}

/// Translate a key. The key is resolved in a `const`, so a typo fails the build.
#[macro_export]
macro_rules! t {
    ($key:literal) => {{
        const PAIR: [&'static str; 2] = $crate::i18n::key_pair($key);
        PAIR[$crate::i18n::locale()]
    }};
}

/// Translate a key with `{{name}}` placeholders.
#[macro_export]
macro_rules! tf {
    ($key:literal, $args:expr) => {{
        let template = $crate::t!($key);
        $crate::i18n::render(template, $args)
    }};
}
