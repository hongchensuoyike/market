package dev.market

import android.content.res.Configuration
import android.os.Build
import android.os.Bundle
import android.view.View
import android.view.WindowInsetsController
import dev.rune.RuneActivity

/**
 * Rune's edge-to-edge host plus the one system detail Rune leaves to the activity: the status and
 * navigation bar icons.
 *
 * Rune makes both bars transparent and paints the app's own background behind them, so the icons
 * have to contrast with the app's appearance rather than with the platform's default window
 * chrome. On Android the app follows the system appearance (the in-app 浅色/深色 override repaints
 * the phone, not the platform), which is exactly what the theme's night resources select. The
 * manifest handles `uiMode` without recreating the activity, so the appearance is also reapplied
 * whenever the system flips while the app stays alive.
 */
class MarketActivity : RuneActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        applySystemBarAppearance(isNight(resources.configuration))
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        applySystemBarAppearance(isNight(newConfig))
    }

    private fun isNight(config: Configuration): Boolean =
        (config.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES

    private fun applySystemBarAppearance(dark: Boolean) {
        if (Build.VERSION.SDK_INT >= 30) {
            val controller = window.insetsController ?: return
            val light = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
                WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
            controller.setSystemBarsAppearance(if (dark) 0 else light, light)
        } else {
            // Rune's own edge-to-edge flags stay: only the two light-icon bits are rewritten.
            var flags = window.decorView.systemUiVisibility
            flags = if (dark) flags and View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR.inv()
            else flags or View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR
            flags = if (dark) flags and View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR.inv()
            else flags or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR
            window.decorView.systemUiVisibility = flags
        }
    }
}