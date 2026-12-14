package com.editr.android.ui

import com.editr.android.data.Computer
import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.editr.android.R
import com.editr.android.data.MacStyle
import com.editr.android.data.Settings
import kotlin.math.atan2
import kotlin.math.cbrt
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin

/** EditR's four looks, as on the Mac: Native (Liquid Glass), Folio, Bloom (Material You) and Retro. */
enum class Style(val title: String, private val about: String) {
    Native("Native", "Like EditR on your %s: system type, Liquid Glass bars and your %s's accent colour."),
    Folio("Folio", "Warm paper, fine rules and a choice of serif or sans headings."),
    Bloom("Bloom", "Rounded controls and tonal surfaces from your wallpaper or your %s's colour."),
    Retro("Retro", "Graphic type, crisp edges and stepped pixel illustrations."),
    ;

    /** Read when shown, so it names the computer this phone is paired with. */
    val summary: String get() = about.replace("%s", Computer.word)
}

enum class TextKind { LargeTitle, Title, Title2, Title3, Headline, Body, Callout, Subheadline, Footnote, Caption }

@Immutable
data class Theme(
    val style: Style,
    val dark: Boolean,
    val canvas: Color,
    val surface: Color,
    val surfaceHigh: Color,
    val text: Color,
    val secondaryText: Color,
    val hairline: Color,
    val primary: Color,
    val onPrimary: Color,
    val primaryContainer: Color,
    val onPrimaryContainer: Color,
    val secondaryContainer: Color,
    val tertiary: Color,
    val positive: Color,
    val danger: Color,
    val kinds: Map<String, Color>,
    val sansHeadings: Boolean,
    /** Glass falls back to solid frosted fills when transparency is reduced or blur is unavailable. */
    val glass: Boolean,
    /** Decorative swatches can carry more colour than foreground text (Folio's and Retro's orange). */
    val swatch: Color = primary,
) {
    val isNative get() = style == Style.Native
    /** Folio and Retro draw fine rules around controls and cards instead of fills alone. */
    val ruled get() = style == Style.Folio || style == Style.Retro
    val controlRadius: Dp get() = when (style) {
        Style.Bloom -> 20.dp
        Style.Folio -> 6.dp
        Style.Retro -> 3.dp
        Style.Native -> 12.dp
    }
    val cardRadius: Dp get() = when (style) {
        Style.Bloom -> 24.dp
        Style.Folio -> 10.dp
        Style.Retro -> 3.dp
        Style.Native -> 16.dp
    }
    val containerRadius: Dp get() = when (style) {
        Style.Bloom -> 28.dp
        Style.Retro -> 3.dp
        else -> 18.dp
    }
    /** Pills where the style has them; Folio's and Retro's controls keep their small corners. */
    val pillRadius: Dp get() = if (ruled) controlRadius else 999.dp

    fun kind(type: String): Color = kinds[type] ?: secondaryText

    fun font(kind: TextKind, weight: FontWeight? = null): TextStyle {
        val size = size(kind)
        val heading = kind in setOf(TextKind.LargeTitle, TextKind.Title, TextKind.Title2, TextKind.Title3)
        return when (style) {
            Style.Native -> TextStyle(
                fontFamily = FontFamily.Default, fontSize = size,
                fontWeight = weight ?: if (heading) FontWeight.Bold else if (kind == TextKind.Headline) FontWeight.SemiBold else FontWeight.Normal,
                letterSpacing = if (heading) (-0.3).sp else 0.sp,
            )
            Style.Folio -> if (heading && !sansHeadings) {
                TextStyle(fontFamily = Fonts.serif, fontSize = size * 1.08f, fontWeight = weight ?: FontWeight.Medium, letterSpacing = (-0.4).sp)
            } else {
                // The Mac sets Folio's sans in Helvetica Neue; the phone's own sans is closest.
                TextStyle(
                    fontFamily = FontFamily.SansSerif, fontSize = size,
                    fontWeight = weight ?: if (heading || kind == TextKind.Headline) FontWeight.SemiBold else FontWeight.Normal,
                    letterSpacing = if (heading) (-0.4).sp else 0.sp,
                    lineHeight = if (kind == TextKind.Body) size * 1.6f else TextUnit.Unspecified,
                )
            }
            // Graphic type: medium prose and bold headings, as Avenir Next is on the Mac.
            Style.Retro -> TextStyle(
                fontFamily = FontFamily.SansSerif, fontSize = size,
                fontWeight = weight ?: if (heading || kind == TextKind.Headline) FontWeight.Bold else FontWeight.Medium,
                letterSpacing = if (heading) (-0.4).sp else 0.sp,
                lineHeight = if (kind == TextKind.Body) size * 1.5f else TextUnit.Unspecified,
            )
            Style.Bloom -> TextStyle(
                fontFamily = Fonts.sans, fontSize = size,
                fontWeight = weight ?: if (heading || kind == TextKind.Headline) FontWeight.Bold else FontWeight.Normal,
                letterSpacing = if (heading) (-0.4).sp else 0.sp,
                lineHeight = if (kind == TextKind.Body) size * 1.45f else TextUnit.Unspecified,
            )
        }
    }

    val mono: TextStyle
        get() = TextStyle(fontFamily = Fonts.mono, fontSize = 13.sp)

    /** Small uppercase labels for metadata. */
    val eyebrow: TextStyle
        get() = if (isNative) TextStyle(fontSize = 11.sp, fontWeight = FontWeight.SemiBold, letterSpacing = 0.4.sp)
        else TextStyle(
            fontFamily = Fonts.mono, fontSize = 11.sp, fontWeight = FontWeight.Medium,
            letterSpacing = when (style) {
                Style.Folio -> 1.2.sp
                Style.Retro -> 0.3.sp
                else -> 0.6.sp
            },
        )

    private fun size(kind: TextKind): TextUnit = when (kind) {
        TextKind.LargeTitle -> 30.sp
        TextKind.Title -> 24.sp
        TextKind.Title2 -> 20.sp
        TextKind.Title3 -> 18.sp
        TextKind.Headline -> 16.sp
        TextKind.Body -> 16.sp
        TextKind.Callout -> 15.sp
        TextKind.Subheadline -> 14.sp
        TextKind.Footnote -> 12.sp
        TextKind.Caption -> 12.sp
    }
}

object Fonts {
    private fun variable(id: Int, w: Int) =
        Font(id, FontWeight(w), variationSettings = FontVariation.Settings(FontVariation.weight(w)))
    val serif = FontFamily(listOf(400, 500, 600, 700).map { variable(R.font.newsreader, it) })
    val sans = FontFamily(listOf(400, 500, 600, 700, 800).map { variable(R.font.plus_jakarta_sans, it) })
    val mono = FontFamily(listOf(400, 500, 700).map { variable(R.font.jetbrains_mono, it) })
}

val LocalTheme = staticCompositionLocalOf { native(false, null, glass = true) }

private fun hex(rgb: Int) = Color(0xFF000000 or rgb.toLong())
private fun Color.Companion.rgb(rgb: Int) = hex(rgb)

/** Apple's system colours, as EditR uses them on the Mac. */
private fun native(dark: Boolean, accent: Int?, glass: Boolean): Theme {
    val blue = if (dark) hex(0x0A84FF) else hex(0x007AFF)
    val primary = accent?.let { readableAccent(it, dark) } ?: blue
    return Theme(
        style = Style.Native, dark = dark,
        canvas = if (dark) hex(0x1C1C1E) else hex(0xF2F2F7),
        surface = if (dark) hex(0x2C2C2E) else hex(0xFFFFFF),
        surfaceHigh = if (dark) hex(0x3A3A3C) else hex(0xFFFFFF),
        text = if (dark) hex(0xF5F5F7) else hex(0x1D1D1F),
        secondaryText = if (dark) hex(0x98989D) else hex(0x6E6E73),
        hairline = if (dark) hex(0x38383A) else hex(0xD1D1D6),
        // Light accents such as yellow get dark text, as on a Mac's prominent buttons.
        primary = primary, onPrimary = if (primary.luminance() > 0.45f) hex(0x1D1D1F) else Color.White,
        primaryContainer = primary.copy(alpha = 0.15f), onPrimaryContainer = if (dark) hex(0xF5F5F7) else hex(0x1D1D1F),
        secondaryContainer = (if (dark) Color.White else Color.Black).copy(alpha = 0.06f),
        tertiary = if (dark) hex(0xBF5AF2) else hex(0xAF52DE),
        positive = if (dark) hex(0x30D158) else hex(0x34C759),
        danger = if (dark) hex(0xFF453A) else hex(0xFF3B30),
        kinds = mapOf(
            "profile" to (if (dark) hex(0xFF375F) else hex(0xFF2D55)),
            "project" to (if (dark) hex(0xFF9F0A) else hex(0xFF9500)),
            "knowledge" to blue,
            "journal" to (if (dark) hex(0xBF5AF2) else hex(0xAF52DE)),
        ),
        sansHeadings = false, glass = glass,
    )
}

/** Folio's fixed palette, the same hex values as on the Mac: rust and ink pairs that read as text. */
private fun folio(dark: Boolean, sansHeadings: Boolean) = Theme(
    style = Style.Folio, dark = dark,
    canvas = if (dark) hex(0x1C1B18) else hex(0xFAF9F5),
    surface = if (dark) hex(0x252420) else hex(0xF5F4ED),
    surfaceHigh = if (dark) hex(0x2E2D28) else hex(0xEFEEE6),
    text = if (dark) hex(0xF0EEE6) else hex(0x141413),
    secondaryText = if (dark) hex(0xA8A59C) else hex(0x5E5D59),
    hairline = if (dark) hex(0x3A3934) else hex(0xE5E4DF),
    primary = if (dark) hex(0xF1AD70) else hex(0x9B432B), onPrimary = if (dark) hex(0x311C14) else hex(0xFFFCF8),
    primaryContainer = if (dark) hex(0x3D2D21) else hex(0xF6E3DA),
    onPrimaryContainer = if (dark) hex(0xF3D0A9) else hex(0x6B2F1B),
    secondaryContainer = if (dark) hex(0x2E2D28) else hex(0xEFEEE6),
    tertiary = if (dark) hex(0x98C3DD) else hex(0x355F79),
    positive = if (dark) hex(0xB4CCA2) else hex(0x496437),
    danger = if (dark) hex(0xF08A70) else hex(0xB3402A),
    kinds = mapOf(
        "profile" to hex(if (dark) 0xDF8648 else 0xD97757), "project" to hex(0xC4963F),
        "knowledge" to hex(0x6A9BCC), "journal" to hex(0x788C5D),
    ),
    sansHeadings = sansHeadings, glass = false, swatch = hex(if (dark) 0xDF8648 else 0xD97757),
)

/** Retro's palette from the Mac (Design/RETRO.md): warm paper and ink with a rust action in
 *  Daylight, near-black and amber in Midnight, cobalt links and green success. The six spectrum
 *  steps are for artwork only, never for text. */
private fun retro(dark: Boolean) = Theme(
    style = Style.Retro, dark = dark,
    canvas = if (dark) hex(0x15151B) else hex(0xF7F6F2),
    surface = if (dark) hex(0x1D1D24) else hex(0xFCFBF8),
    surfaceHigh = if (dark) hex(0x272730) else hex(0xEFEEE9),
    text = if (dark) hex(0xF2F0E9) else hex(0x191919),
    secondaryText = if (dark) hex(0xB7B5AD) else hex(0x605E58),
    hairline = if (dark) hex(0x42424B) else hex(0xDCD9D0),
    primary = if (dark) hex(0xFFB642) else hex(0xAD3016), onPrimary = if (dark) hex(0x19191D) else hex(0xFFFCF4),
    primaryContainer = if (dark) hex(0x413319) else hex(0xFFE9AF),
    onPrimaryContainer = if (dark) hex(0xFFE3A5) else hex(0x452B0D),
    secondaryContainer = if (dark) hex(0x293049) else hex(0xE3EBFC),
    tertiary = if (dark) hex(0x96B9FF) else hex(0x244B99),
    positive = if (dark) hex(0x81D6B0) else hex(0x156449),
    danger = if (dark) hex(0xFF8A75) else hex(0xB3261E),
    kinds = mapOf(
        "profile" to hex(0xE6532D), "project" to hex(0xE99A09),
        "knowledge" to (if (dark) hex(0x96B9FF) else hex(0x244B99)), "journal" to (if (dark) hex(0x81D6B0) else hex(0x156449)),
    ),
    sansHeadings = false, glass = false, swatch = hex(0xFF7900),
)

/** Bloom: Material You. Wallpaper colours where Android offers them, else tones from the accent. */
private fun bloom(dark: Boolean, scheme: ColorScheme?, accent: Int?): Theme {
    if (scheme != null) {
        return Theme(
            style = Style.Bloom, dark = dark,
            canvas = scheme.surface, surface = scheme.surfaceContainer, surfaceHigh = scheme.surfaceContainerHigh,
            text = scheme.onSurface, secondaryText = scheme.onSurfaceVariant, hairline = scheme.outlineVariant,
            primary = scheme.primary, onPrimary = scheme.onPrimary,
            primaryContainer = scheme.primaryContainer, onPrimaryContainer = scheme.onPrimaryContainer,
            secondaryContainer = scheme.secondaryContainer, tertiary = scheme.tertiary,
            positive = Tones.tone(scheme.primary, if (dark) 80.0 else 40.0, hueShift = 140.0), danger = scheme.error,
            kinds = mapOf(
                "profile" to scheme.primary, "project" to scheme.tertiary,
                "knowledge" to scheme.secondary, "journal" to Tones.tone(scheme.primary, if (dark) 75.0 else 50.0, hueShift = 270.0),
            ),
            sansHeadings = false, glass = false,
        )
    }
    val seed = accent?.let { hex(it) } ?: hex(0x288680)
    fun t(tone: Double, chroma: Double? = null, hueShift: Double = 0.0, neutral: Boolean = false, variant: Boolean = false) =
        Tones.tone(seed, tone, chroma ?: if (neutral) (if (variant) 0.018 else 0.008) else 0.13, hueShift)
    return Theme(
        style = Style.Bloom, dark = dark,
        canvas = t(if (dark) 6.0 else 98.0, neutral = true), surface = t(if (dark) 13.0 else 94.0, chroma = 0.022),
        surfaceHigh = t(if (dark) 17.0 else 92.0, neutral = true), text = t(if (dark) 90.0 else 10.0, neutral = true),
        secondaryText = t(if (dark) 80.0 else 30.0, neutral = true, variant = true),
        hairline = t(if (dark) 30.0 else 80.0, neutral = true, variant = true),
        primary = t(if (dark) 80.0 else 40.0), onPrimary = t(if (dark) 20.0 else 99.0, chroma = 0.02),
        primaryContainer = t(if (dark) 30.0 else 90.0, chroma = 0.07), onPrimaryContainer = t(if (dark) 90.0 else 10.0, chroma = 0.06),
        secondaryContainer = t(if (dark) 30.0 else 90.0, chroma = 0.03, hueShift = 15.0),
        tertiary = t(if (dark) 80.0 else 40.0, hueShift = 60.0), positive = t(if (dark) 80.0 else 40.0, hueShift = 140.0),
        danger = if (dark) hex(0xFFB4AB) else hex(0xBA1A1A),
        kinds = mapOf(
            "profile" to t(if (dark) 75.0 else 50.0), "project" to t(if (dark) 75.0 else 50.0, hueShift = 60.0),
            "knowledge" to t(if (dark) 75.0 else 50.0, hueShift = 180.0), "journal" to t(if (dark) 75.0 else 50.0, hueShift = 270.0),
        ),
        sansHeadings = false, glass = false,
    )
}

/** The accent for controls, darkened when too light to read on a light background (as on the Mac). */
fun readableAccent(rgb: Int, dark: Boolean): Color {
    val r = (rgb shr 16 and 255) / 255.0
    val g = (rgb shr 8 and 255) / 255.0
    val b = (rgb and 255) / 255.0
    val luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b
    if (dark || luminance <= 0.55) return hex(rgb)
    val k = 0.55 / luminance * 0.8
    return Color((r * k).toFloat(), (g * k).toFloat(), (b * k).toFloat())
}

/** Perceptual tones, the same OKLCH maths as Bloom on the Mac. */
object Tones {
    fun tone(seed: Color, t: Double, chroma: Double = 0.13, hueShift: Double = 0.0): Color {
        val y = if (t > 8) ((t + 16) / 116).pow(3) else t / 903.3
        val l = min(0.985, max(0.16, cbrt(y)))
        return color(l, chroma, hue(seed) + hueShift)
    }

    private fun lin(x: Double) = if (x <= 0.04045) x / 12.92 else ((x + 0.055) / 1.055).pow(2.4)
    private fun gamma(x: Double): Double {
        val v = min(1.0, max(0.0, x))
        return if (v <= 0.0031308) v * 12.92 else 1.055 * v.pow(1 / 2.4) - 0.055
    }

    private fun hue(c: Color): Double {
        val r = lin(c.red.toDouble()); val g = lin(c.green.toDouble()); val b = lin(c.blue.toDouble())
        val l = cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
        val m = cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
        val s = cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
        val a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s
        val bb = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s
        val h = Math.toDegrees(atan2(bb, a))
        return if (h < 0) h + 360 else h
    }

    private fun rgb(L: Double, a: Double, b: Double): Triple<Double, Double, Double> {
        val l = (L + 0.3963377774 * a + 0.2158037573 * b).pow(3)
        val m = (L - 0.1055613458 * a - 0.0638541728 * b).pow(3)
        val s = (L - 0.0894841775 * a - 1.2914855480 * b).pow(3)
        return Triple(
            4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
            -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
            -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
        )
    }

    private fun color(l: Double, c: Double, h: Double): Color {
        val rad = Math.toRadians(h)
        var chroma = c
        repeat(24) {
            val (r, g, b) = rgb(l, chroma * cos(rad), chroma * sin(rad))
            if (listOf(r, g, b).all { it >= -0.0005 && it <= 1.0005 }) {
                return Color(gamma(r).toFloat(), gamma(g).toFloat(), gamma(b).toFloat())
            }
            chroma *= 0.85
        }
        val (r, g, b) = rgb(l, 0.0, 0.0)
        return Color(gamma(r).toFloat(), gamma(g).toFloat(), gamma(b).toFloat())
    }
}

/** The look chosen on the phone, or the Mac's with Match my Mac. */
@Composable
fun EditRTheme(settings: Settings, mac: MacStyle, content: @Composable () -> Unit) {
    val styleName = if (settings.design == "mac") mac.style else settings.design
    val style = when (styleName) {
        "folio" -> Style.Folio
        "bloom" -> Style.Bloom
        "retro" -> Style.Retro
        else -> Style.Native
    }
    val appearance = if (settings.appearance == "mac") mac.appearance else settings.appearance
    val dark = when (appearance) {
        "Daylight" -> false
        "Midnight", "Dusk" -> true
        else -> isSystemInDarkTheme()
    }
    val context = LocalContext.current
    val accent = mac.accent?.takeIf { it >= 0 }
    val glass = !settings.reduceTransparency && Build.VERSION.SDK_INT >= 31
    val chosen = when (style) {
        Style.Native -> native(dark, accent, glass)
        Style.Folio -> folio(dark, mac.sansHeadings)
        Style.Retro -> retro(dark)
        Style.Bloom -> bloom(
            dark,
            if (settings.wallpaperColors && Build.VERSION.SDK_INT >= 31) {
                if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
            } else null,
            accent,
        )
    }
    // Increase contrast, as the Mac does with its accessibility setting: secondary text reads as
    // text and rules darken.
    val theme = if (settings.increaseContrast) {
        chosen.copy(secondaryText = chosen.text, hairline = chosen.text.copy(alpha = 0.65f))
    } else chosen
    val base = if (dark) darkColorScheme() else lightColorScheme()
    val scheme = base.copy(
        primary = theme.primary, onPrimary = theme.onPrimary,
        primaryContainer = theme.primaryContainer, onPrimaryContainer = theme.onPrimaryContainer,
        secondaryContainer = theme.secondaryContainer, tertiary = theme.tertiary,
        background = theme.canvas, onBackground = theme.text, surface = theme.canvas, onSurface = theme.text,
        surfaceVariant = theme.surfaceHigh, onSurfaceVariant = theme.secondaryText,
        surfaceContainer = theme.surface, surfaceContainerHigh = theme.surfaceHigh, surfaceContainerHighest = theme.surfaceHigh,
        surfaceContainerLow = theme.surface, outline = theme.hairline, outlineVariant = theme.hairline, error = theme.danger,
    )
    MaterialTheme(colorScheme = scheme) {
        CompositionLocalProvider(LocalTheme provides theme, content = content)
    }
}
