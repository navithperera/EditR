package com.editr.android.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material3.Icon
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.chrisbanes.haze.HazeInput
import dev.chrisbanes.haze.HazeState
import dev.chrisbanes.haze.glass.GlassStyle
import dev.chrisbanes.haze.glass.hazeGlass

/*
 * EditR's components. Screens use only these, never Material components directly, so every
 * screen works in all three styles: Native (Liquid Glass), Folio and Bloom (Material You).
 */

enum class ButtonKind { Primary, Secondary, Plain, Danger }

/** A translucent, blurred panel over the content behind it (Native), or a solid one. */
fun Modifier.glass(state: HazeState?, theme: Theme, shape: RoundedCornerShape): Modifier {
    val tint = if (theme.dark) Color(0xFF1C1C1E) else Color(0xFFF9F9FB)
    return if (theme.isNative && theme.glass && state != null) {
        // Liquid Glass: the content behind is blurred and bent at the edges, with a bright rim.
        this.hazeGlass(
            HazeInput.Sources(state),
            GlassStyle {
                shape(shape)
                backgroundColor(theme.canvas)
                tint(tint.copy(alpha = if (theme.dark) 0.42f else 0.5f))
            },
        )
    } else if (theme.isNative) {
        // Reduced transparency: the same shape, frosted and solid.
        this.clip(shape).background(tint.copy(alpha = 0.97f)).border(0.6.dp, theme.hairline, shape)
    } else {
        this.clip(shape).background(theme.surface).border(if (theme.ruled) 1.dp else 0.dp, theme.hairline, shape)
    }
}

@Composable
fun T(
    text: String,
    kind: TextKind = TextKind.Body,
    modifier: Modifier = Modifier,
    color: Color? = null,
    maxLines: Int = Int.MAX_VALUE,
    style: TextStyle? = null,
) {
    val theme = LocalTheme.current
    Text(
        text, modifier, style = style ?: theme.font(kind), color = color ?: theme.text,
        maxLines = maxLines, overflow = TextOverflow.Ellipsis,
    )
}

@Composable
fun Eyebrow(text: String, modifier: Modifier = Modifier) {
    val theme = LocalTheme.current
    Text(text.uppercase(), modifier, style = theme.eyebrow, color = theme.secondaryText)
}

@Composable
fun EButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    kind: ButtonKind = ButtonKind.Secondary,
    icon: ImageVector? = null,
    enabled: Boolean = true,
) {
    val theme = LocalTheme.current
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val bloom = theme.style == Style.Bloom
    val shape = RoundedCornerShape(if (bloom || theme.isNative) 999.dp else theme.controlRadius)
    val fill = when (kind) {
        ButtonKind.Primary -> theme.primary
        ButtonKind.Danger -> theme.danger.copy(alpha = if (theme.isNative) 0.14f else 1f)
        ButtonKind.Secondary -> if (bloom) theme.secondaryContainer else if (theme.isNative) theme.secondaryContainer else theme.surface
        ButtonKind.Plain -> Color.Transparent
    }
    val ink = when (kind) {
        ButtonKind.Primary -> theme.onPrimary
        ButtonKind.Danger -> if (theme.isNative) theme.danger else Color.White
        ButtonKind.Secondary -> if (bloom) theme.onPrimaryContainer else theme.text
        ButtonKind.Plain -> theme.primary
    }
    val scale by animateFloatAsState(if (pressed && (bloom || theme.isNative)) 0.96f else 1f, label = "press")
    val layer by animateColorAsState(if (pressed) ink.copy(alpha = 0.12f) else Color.Transparent, label = "layer")
    Row(
        modifier
            .scale(scale)
            .alpha(if (enabled) 1f else 0.45f)
            .clip(shape)
            .background(fill)
            .background(layer)
            .then(if (kind == ButtonKind.Secondary && theme.ruled) Modifier.border(1.dp, theme.hairline, shape) else Modifier)
            .clickable(source, null, enabled = enabled, onClick = onClick)
            .defaultMinSize(minHeight = if (bloom) 44.dp else 42.dp)
            .padding(horizontal = if (kind == ButtonKind.Plain) 8.dp else 18.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center,
    ) {
        if (icon != null) {
            Icon(icon, null, tint = ink, modifier = Modifier.size(18.dp))
            Spacer(Modifier.width(8.dp))
        }
        Text(text, style = theme.font(TextKind.Callout, androidx.compose.ui.text.font.FontWeight.SemiBold), color = ink, maxLines = 1)
    }
}


@Composable
fun ECard(
    modifier: Modifier = Modifier,
    accented: Boolean = false,
    border: Color? = null,
    padding: Dp = 16.dp,
    onClick: (() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val theme = LocalTheme.current
    val shape = RoundedCornerShape(theme.cardRadius)
    val fill = if (accented) theme.primaryContainer else theme.surface
    val stroke = border ?: if (theme.ruled) theme.hairline else null
    Column(
        modifier
            .clip(shape)
            .background(fill)
            .then(if (stroke != null) Modifier.border(BorderStroke(1.dp, stroke), shape) else Modifier)
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(padding),
        content = content,
    )
}

@Composable
fun EChip(text: String, tint: Color? = null, modifier: Modifier = Modifier) {
    val theme = LocalTheme.current
    val fill = tint?.copy(alpha = 0.16f) ?: theme.secondaryContainer
    Text(
        text,
        modifier
            .clip(RoundedCornerShape(if (theme.style == Style.Retro) 2.dp else if (theme.style == Style.Folio) 4.dp else 999.dp))
            .background(fill)
            .padding(horizontal = if (theme.style == Style.Bloom) 10.dp else 8.dp, vertical = 3.dp),
        style = theme.font(TextKind.Caption, androidx.compose.ui.text.font.FontWeight.Medium),
        color = tint ?: theme.text,
        maxLines = 1,
    )
}

@Composable
fun EField(
    value: String,
    onChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    singleLine: Boolean = true,
    mono: Boolean = false,
    number: Boolean = false,
    leading: ImageVector? = null,
    minLines: Int = 1,
) {
    val theme = LocalTheme.current
    val shape = RoundedCornerShape(if (theme.style == Style.Bloom) 24.dp else if (theme.isNative) 14.dp else theme.controlRadius)
    val style = (if (mono) theme.mono else theme.font(TextKind.Body)).copy(color = theme.text)
    Row(
        modifier
            .clip(shape)
            .background(if (theme.style == Style.Bloom) theme.surfaceHigh else if (theme.isNative) theme.surface else theme.canvas)
            .then(if (theme.style != Style.Bloom) Modifier.border(if (theme.isNative) 0.5.dp else 1.dp, theme.hairline, shape) else Modifier)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = if (singleLine) Alignment.CenterVertically else Alignment.Top,
    ) {
        if (leading != null) {
            Icon(leading, null, tint = theme.secondaryText, modifier = Modifier.size(20.dp))
            Spacer(Modifier.width(10.dp))
        }
        Box(Modifier.weight(1f)) {
            // The field keeps its own editing state; the caller's value stays the source of truth.
            val state = rememberTextFieldState(value)
            val latest by rememberUpdatedState(value)
            val change by rememberUpdatedState(onChange)
            LaunchedEffect(value) {
                if (state.text.toString() != value) state.setTextAndPlaceCursorAtEnd(value)
            }
            LaunchedEffect(state) {
                snapshotFlow { state.text.toString() }.collect { if (it != latest) change(it) }
            }
            if (value.isEmpty()) Text(placeholder, style = style.copy(color = theme.secondaryText))
            BasicTextField(
                state = state,
                textStyle = style, cursorBrush = SolidColor(theme.primary),
                lineLimits = if (singleLine) TextFieldLineLimits.SingleLine else TextFieldLineLimits.MultiLine(minHeightInLines = minLines),
                keyboardOptions = if (number) KeyboardOptions(keyboardType = KeyboardType.Number) else KeyboardOptions.Default,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

/** A segmented control: Native's capsule, Folio's hairline tabs, Bloom's tonal pills. */
@Composable
fun <T> ESegmented(options: List<Pair<T, String>>, selected: T, onSelect: (T) -> Unit, modifier: Modifier = Modifier) {
    val theme = LocalTheme.current
    val outer = RoundedCornerShape(theme.pillRadius)
    Row(
        modifier.clip(outer).background(if (theme.style == Style.Bloom) theme.surfaceHigh else theme.secondaryContainer).padding(3.dp),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        options.forEach { (value, label) ->
            val on = value == selected
            val bg by animateColorAsState(
                if (!on) Color.Transparent else if (theme.style == Style.Bloom) theme.primaryContainer else theme.surface,
                label = "segment",
            )
            Box(
                Modifier.weight(1f).clip(outer).background(bg).clickable { onSelect(value) }.padding(vertical = 8.dp),
                contentAlignment = Alignment.Center,
            ) {
                // Equal segments can be narrower than a word such as "Canopy" on a phone held
                // upright: the label steps down in size rather than being cut off.
                val style = theme.font(TextKind.Subheadline, androidx.compose.ui.text.font.FontWeight.SemiBold)
                androidx.compose.foundation.text.BasicText(
                    label, style = style,
                    color = { if (on && theme.style == Style.Bloom) theme.onPrimaryContainer else if (on) theme.text else theme.secondaryText },
                    maxLines = 1, softWrap = false,
                    autoSize = androidx.compose.foundation.text.TextAutoSize.StepBased(
                        minFontSize = 10.sp, maxFontSize = style.fontSize, stepSize = 0.5.sp,
                    ),
                )
            }
        }
    }
}

/** A grouped list section, like Settings on the Mac. */
@Composable
fun ESection(title: String? = null, footer: String? = null, content: @Composable ColumnScope.() -> Unit) {
    val theme = LocalTheme.current
    Column(Modifier.fillMaxWidth()) {
        if (title != null) Eyebrow(title, Modifier.padding(start = 6.dp, bottom = 8.dp))
        ECard(Modifier.fillMaxWidth(), padding = 0.dp) { content() }
        if (footer != null) {
            Text(footer, Modifier.padding(horizontal = 6.dp, vertical = 8.dp), style = theme.font(TextKind.Footnote), color = theme.secondaryText)
        }
    }
}

@Composable
fun ERow(
    title: String,
    detail: String? = null,
    icon: ImageVector? = null,
    iconTint: Color? = null,
    onClick: (() -> Unit)? = null,
    trailing: @Composable RowScope.() -> Unit = {},
) {
    val theme = LocalTheme.current
    Row(
        Modifier.fillMaxWidth().then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = 16.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) {
            Icon(icon, null, tint = iconTint ?: theme.primary, modifier = Modifier.size(22.dp))
            Spacer(Modifier.width(14.dp))
        }
        Column(Modifier.weight(1f)) {
            Text(title, style = theme.font(TextKind.Body), color = theme.text)
            if (detail != null) Text(detail, style = theme.font(TextKind.Footnote), color = theme.secondaryText)
        }
        trailing()
    }
}

@Composable
fun EToggle(title: String, detail: String? = null, checked: Boolean, onChange: (Boolean) -> Unit) {
    val theme = LocalTheme.current
    ERow(title, detail, onClick = { onChange(!checked) }) {
        Spacer(Modifier.width(12.dp))
        Switch(
            checked = checked, onCheckedChange = onChange,
            colors = SwitchDefaults.colors(
                checkedTrackColor = if (theme.isNative) theme.positive else theme.primary,
                checkedThumbColor = if (theme.isNative) Color.White else theme.onPrimary,
                checkedBorderColor = Color.Transparent,
                uncheckedTrackColor = theme.secondaryContainer, uncheckedBorderColor = theme.hairline,
                uncheckedThumbColor = if (theme.isNative) Color.White else theme.secondaryText,
            ),
        )
    }
}

@Composable
fun Divider() {
    val theme = LocalTheme.current
    Box(Modifier.fillMaxWidth().padding(start = 16.dp).height(if (theme.ruled) 1.dp else 0.5.dp).background(theme.hairline))
}

/** Choose one of several values, as a list of rows with a check mark. */
@Composable
fun <T> EChoice(options: List<Triple<T, String, String?>>, selected: T, onSelect: (T) -> Unit) {
    val theme = LocalTheme.current
    options.forEachIndexed { i, (value, title, detail) ->
        if (i > 0) Divider()
        ERow(title, detail, onClick = { onSelect(value) }) {
            if (value == selected) {
                Icon(Icons.Rounded.Check, null, tint = theme.primary)
            }
        }
    }
}
