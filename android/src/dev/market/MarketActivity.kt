package dev.market

import android.content.res.Configuration
import android.os.Build
import android.os.Bundle
import android.os.FileObserver
import android.view.View
import android.view.WindowInsetsController
import dev.rune.RuneActivity
import java.io.File
import org.json.JSONObject

/**
 * Rune's edge-to-edge host plus the one native detail Rune leaves to the activity: the status and
 * navigation bar icons.
 *
 * Rune makes both bars transparent and paints the app's own background behind them, so the icons
 * have to contrast with the appearance the app is drawing with, not with the system's. The app's
 * appearance is `System`, `Light` or `Dark` (Settings > Appearance); the Android host reads that
 * one field back out of `prefs.json` and reapplies the icons whenever the file lands or the system
 * flips while the activity stays alive (`uiMode` is handled without recreation).
 *
 * `prefs.json` is written atomically (temp file + rename), so the observer watches the directory
 * rather than the file's inode. Keep the `appearance` key and its `system`/`light`/`dark` values in
 * sync with `src/prefs.rs::Appearance`.
 */
class MarketActivity : RuneActivity() {
    private var prefsObserver: FileObserver? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        applySystemBarAppearance()
    }

    override fun onResume() {
        super.onResume()
        // The appearance may have changed while the activity was paused (or in another process).
        applySystemBarAppearance()
        watchPreferences()
    }

    override fun onPause() {
        stopWatchingPreferences()
        super.onPause()
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        applySystemBarAppearance()
    }

    override fun onDestroy() {
        stopWatchingPreferences()
        super.onDestroy()
    }

    private fun preferencesFile(): File = File(filesDir, "market/prefs.json")

    /** The saved appearance choice; anything unreadable falls back to the system. */
    private fun savedAppearance(): String {
        return try {
            val file = preferencesFile()
            if (file.isFile) JSONObject(file.readText()).optString("appearance", "system") else "system"
        } catch (e: Exception) {
            "system"
        }
    }

    private fun isNight(config: Configuration): Boolean =
        (config.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES

    @Suppress("DEPRECATION")
    private fun watchPreferences() {
        if (prefsObserver != null) return
        val dir = preferencesFile().parentFile ?: return
        if (!dir.isDirectory && !dir.mkdirs()) return
        // The String constructor is the one that exists on every API level this app supports.
        val observer = object : FileObserver(dir.absolutePath, FileObserver.MOVED_TO or FileObserver.CLOSE_WRITE) {
            override fun onEvent(event: Int, name: String?) {
                if (name == "prefs.json") runOnUiThread { applySystemBarAppearance() }
            }
        }
        observer.startWatching()
        prefsObserver = observer
    }

    private fun stopWatchingPreferences() {
        prefsObserver?.stopWatching()
        prefsObserver = null
    }

    private fun applySystemBarAppearance() {
        val dark = when (savedAppearance()) {
            "dark" -> true
            "light" -> false
            else -> isNight(resources.configuration)
        }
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