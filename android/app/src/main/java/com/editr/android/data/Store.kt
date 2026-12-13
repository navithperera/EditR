package com.editr.android.data

import com.editr.android.data.Computer
import android.content.Context
import com.editr.android.net.Keys
import com.editr.android.net.PairedMac
import com.editr.android.net.sha256Hex
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** The phone's own settings. None of them leave the phone. */
data class Settings(
    /** mac, native, folio, bloom or retro. */
    val design: String = "mac",
    /** mac, System, Daylight or Midnight. */
    val appearance: String = "mac",
    /** Bloom takes its colours from the wallpaper instead of the Mac's accent. */
    val wallpaperColors: Boolean = true,
    val reduceTransparency: Boolean = false,
    /** Secondary text as strong as body text, and darker rules, in every style. */
    val increaseContrast: Boolean = false,
    val notifyRequests: Boolean = false,
    val notifyChat: Boolean = false,
    val notifyReview: Boolean = false,
    val background: Boolean = false,
    val lock: Boolean = true,
    val hideScreen: Boolean = true,
    val offline: Boolean = true,
    /** Orbit: true turns the globe opposite to the finger, like scrolling a page. */
    val orbitReversed: Boolean = false,
    /** Orbit's spin after a flick: off, light, medium or heavy (as on the Mac). */
    val momentum: String = "medium",
    /** Easy reach: the controls you use most sit near the bottom of the screen. */
    val easyReach: Boolean = false,
    /** Home shows memory kinds as tiles (true) or a list, as Home on the Mac can. */
    val homeTiles: Boolean = true,
)

class Store(context: Context) {
    private val prefs = context.getSharedPreferences("editr", Context.MODE_PRIVATE)
    private val cacheDir = File(context.filesDir, "offline")

    private val _settings = MutableStateFlow(loadSettings())
    val settings: StateFlow<Settings> = _settings
    private val _mac = MutableStateFlow(loadMac())
    val mac: StateFlow<PairedMac?> = _mac

    init {
        Computer.set(_mac.value?.platform ?: "")
    }

    private fun loadSettings() = Settings(
        design = prefs.getString("design", "mac")!!,
        appearance = prefs.getString("appearance", "mac")!!,
        wallpaperColors = prefs.getBoolean("wallpaperColors", true),
        reduceTransparency = prefs.getBoolean("reduceTransparency", false),
        increaseContrast = prefs.getBoolean("increaseContrast", false),
        notifyRequests = prefs.getBoolean("notifyRequests", false),
        notifyChat = prefs.getBoolean("notifyChat", false),
        notifyReview = prefs.getBoolean("notifyReview", false),
        background = prefs.getBoolean("background", false),
        lock = prefs.getBoolean("lock", true),
        hideScreen = prefs.getBoolean("hideScreen", true),
        offline = prefs.getBoolean("offline", true),
        orbitReversed = prefs.getBoolean("orbitReversed", false),
        momentum = prefs.getString("momentum", "medium")!!,
        easyReach = prefs.getBoolean("easyReach", false),
        homeTiles = prefs.getBoolean("homeTiles", true),
    )

    fun update(change: (Settings) -> Settings) {
        val s = change(_settings.value)
        prefs.edit()
            .putString("design", s.design).putString("appearance", s.appearance)
            .putBoolean("wallpaperColors", s.wallpaperColors).putBoolean("reduceTransparency", s.reduceTransparency)
            .putBoolean("increaseContrast", s.increaseContrast)
            .putBoolean("notifyRequests", s.notifyRequests).putBoolean("notifyChat", s.notifyChat)
            .putBoolean("notifyReview", s.notifyReview).putBoolean("background", s.background)
            .putBoolean("lock", s.lock).putBoolean("hideScreen", s.hideScreen).putBoolean("offline", s.offline)
            .putBoolean("orbitReversed", s.orbitReversed).putString("momentum", s.momentum).putBoolean("easyReach", s.easyReach)
            .putBoolean("homeTiles", s.homeTiles)
            .apply()
        if (!s.offline) clearCache()
        _settings.value = s
    }

    private fun loadMac(): PairedMac? {
        val raw = prefs.getString("mac", null) ?: return null
        return runCatching {
            val o = JSONObject(raw)
            PairedMac(
                o.getString("name"), o.getString("fingerprint"), o.optJSONArray("hosts").strings(),
                o.getInt("port"), o.getString("deviceId"), o.optJSONArray("extra").strings(),
                o.optString("platform", "mac"),
            )
        }.getOrNull()
    }

    fun savePairing(mac: PairedMac) {
        val o = JSONObject().put("name", mac.name).put("fingerprint", mac.fingerprint).put("hosts", JSONArray(mac.hosts))
            .put("port", mac.port).put("deviceId", mac.deviceId).put("extra", JSONArray(mac.extra))
            .put("platform", mac.platform)
        prefs.edit().putString("mac", o.toString()).apply()
        _mac.value = mac
        Computer.set(mac.platform)
    }

    /** Forget the Mac, the keys and everything kept for offline reading. */
    fun forget() {
        prefs.edit().remove("mac").remove("macStyle").remove("device").apply()
        clearCache()
        Keys.reset()
        _mac.value = null
        Computer.set("")
    }

    /** The Atlas view chosen last: orbit, canopy, clusters, map or list. */
    var atlasView: String
        get() = prefs.getString("atlasView", "orbit")!!
        set(value) = prefs.edit().putString("atlasView", value).apply()

    var macStyle: MacStyle
        get() = MacStyle.from(prefs.getString("macStyle", null)?.let { runCatching { JSONObject(it) }.getOrNull() })
        set(value) {
            val o = JSONObject().put("style", value.style).put("appearance", value.appearance)
                .put("accent", value.accent ?: JSONObject.NULL).put("sansHeadings", value.sansHeadings)
            prefs.edit().putString("macStyle", o.toString()).apply()
        }

    // MARK: Offline copy, encrypted with a key that never leaves the Keystore.

    fun cache(key: String, value: String) {
        if (!_settings.value.offline) return
        runCatching {
            cacheDir.mkdirs()
            File(cacheDir, sha256Hex(key.toByteArray())).writeBytes(Keys.seal(value.toByteArray()))
        }
    }

    fun cached(key: String): String? = runCatching {
        val f = File(cacheDir, sha256Hex(key.toByteArray()))
        if (f.exists()) String(Keys.open(f.readBytes())) else null
    }.getOrNull()

    fun uncache(key: String) {
        runCatching { File(cacheDir, sha256Hex(key.toByteArray())).delete() }
    }

    /** Which version of each note the offline copy holds: path → the Mac's last-changed time. */
    fun copyIndex(): MutableMap<String, String> = cached("index")?.let { text ->
        runCatching {
            val o = JSONObject(text)
            o.keys().asSequence().associateWith { o.getString(it) }.toMutableMap()
        }.getOrNull()
    } ?: mutableMapOf()

    fun saveCopyIndex(index: Map<String, String>) = cache("index", JSONObject(index).toString())

    /** When the offline copy last matched the Mac, in milliseconds. */
    var syncedAt: Long
        get() = prefs.getLong("syncedAt", 0)
        set(value) = prefs.edit().putLong("syncedAt", value).apply()

    fun clearCache() {
        cacheDir.deleteRecursively()
        prefs.edit().remove("syncedAt").apply()
    }
}
