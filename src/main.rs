fn main() {
    if !rune::is_headless() && !rune::single_instance("dev.market") {
        return;
    }
    market_app::start();
    rune::release_instance();
}