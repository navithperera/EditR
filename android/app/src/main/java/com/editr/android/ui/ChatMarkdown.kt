package com.editr.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import android.content.ClipData
import android.content.ClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * AIs' replies in chats, formatted as on the Mac (macos/EditR/App/ChatMarkdown.swift): headings,
 * bullet, numbered and task lists, quotes, tables, rules, fenced code with its language and a Copy
 * button, and inline bold, italics, strikethrough, code and links. Raw HTML stays text, and only
 * web and mail links open.
 */
object ChatMarkdown {
    sealed interface Block {
        data class Heading(val level: Int, val text: String) : Block
        data class Paragraph(val text: String) : Block
        data class Item(val text: String, val ordered: Boolean, val number: Int, val task: Boolean?, val depth: Int) : Block
        data class Quote(val text: String) : Block
        data class Code(val language: String, val text: String) : Block
        data class Table(val rows: List<List<String>>) : Block
        data object Rule : Block
    }

    private val bullet = Regex("""^(\s*)[-*+]\s+(.*)$""")
    private val numbered = Regex("""^(\s*)(\d{1,9})[.)]\s+(.*)$""")
    private val task = Regex("""^\[([ xX])]\s+(.*)$""")
    private val rule = Regex("""^\s{0,3}([-*_])(\s*\1){2,}\s*$""")
    private val fence = Regex("""^\s{0,3}(```+|~~~+)\s*([^`\s]*).*$""")
    private val separator = Regex("""^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)*\|?\s*$""")

    fun blocks(text: String): List<Block> {
        val lines = text.replace("\r\n", "\n").replace('\r', '\n').split('\n')
        val out = mutableListOf<Block>()
        val paragraph = mutableListOf<String>()
        fun flush() {
            if (paragraph.isNotEmpty()) out += Block.Paragraph(paragraph.joinToString("\n"))
            paragraph.clear()
        }
        var i = 0
        while (i < lines.size) {
            val line = lines[i]
            val trimmed = line.trim()
            val open = fence.find(line)
            when {
                open != null -> {
                    flush()
                    val mark = open.groupValues[1]
                    val body = mutableListOf<String>()
                    i++
                    while (i < lines.size && !lines[i].trim().startsWith(mark)) body += lines[i++]
                    out += Block.Code(open.groupValues[2], body.joinToString("\n"))
                }
                trimmed.isEmpty() -> flush()
                trimmed.startsWith("#") && trimmed.takeWhile { it == '#' }.length in 1..6 &&
                    trimmed.getOrNull(trimmed.takeWhile { it == '#' }.length) == ' ' -> {
                    flush()
                    val level = trimmed.takeWhile { it == '#' }.length
                    out += Block.Heading(level, trimmed.drop(level).trim().trimEnd('#').trim())
                }
                rule.matches(line) -> { flush(); out += Block.Rule }
                trimmed.startsWith(">") -> {
                    flush()
                    val quote = mutableListOf<String>()
                    while (i < lines.size && lines[i].trim().startsWith(">")) quote += lines[i++].trim().removePrefix(">").removePrefix(" ")
                    out += Block.Quote(quote.joinToString("\n"))
                    continue
                }
                trimmed.startsWith("|") && i + 1 < lines.size && separator.matches(lines[i + 1]) -> {
                    flush()
                    val rows = mutableListOf(cells(line))
                    i += 2
                    while (i < lines.size && lines[i].trim().startsWith("|")) rows += cells(lines[i++])
                    out += Block.Table(rows)
                    continue
                }
                bullet.matches(line) || numbered.matches(line) -> {
                    flush()
                    val b = bullet.find(line)
                    val n = numbered.find(line)
                    val indent = (b?.groupValues?.get(1) ?: n!!.groupValues[1]).length
                    var content = b?.groupValues?.get(2) ?: n!!.groupValues[3]
                    val t = task.find(content)
                    if (t != null) content = t.groupValues[2]
                    out += Block.Item(
                        content, ordered = n != null && b == null, number = n?.groupValues?.get(2)?.toIntOrNull() ?: 0,
                        task = t?.let { it.groupValues[1] != " " }, depth = indent / 2,
                    )
                }
                else -> paragraph += trimmed
            }
            i++
        }
        flush()
        return out
    }

    private fun cells(line: String) = line.trim().removePrefix("|").removeSuffix("|").split('|').map { it.trim() }

    /** Inline Markdown: **bold**, *italics* and _italics_, ~~strikethrough~~, `code` and links. */
    fun inline(text: String, link: Color, code: SpanStyle): AnnotatedString = buildAnnotatedString {
        var i = 0
        fun closes(mark: String, from: Int) = text.indexOf(mark, from).takeIf { it > from }
        while (i < text.length) {
            val c = text[i]
            when {
                c == '\\' && i + 1 < text.length && text[i + 1] in "\\`*_~[]()#>|-" -> { append(text[i + 1]); i += 2 }
                c == '`' && closes("`", i + 1) != null -> {
                    val end = closes("`", i + 1)!!
                    withStyle(code) { append(text.substring(i + 1, end)) }
                    i = end + 1
                }
                text.startsWith("**", i) && closes("**", i + 2) != null -> {
                    val end = closes("**", i + 2)!!
                    withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(inline(text.substring(i + 2, end), link, code)) }
                    i = end + 2
                }
                text.startsWith("~~", i) && closes("~~", i + 2) != null -> {
                    val end = closes("~~", i + 2)!!
                    withStyle(SpanStyle(textDecoration = TextDecoration.LineThrough)) { append(inline(text.substring(i + 2, end), link, code)) }
                    i = end + 2
                }
                (c == '*' || c == '_') && (i == 0 || !text[i - 1].isLetterOrDigit()) &&
                    i + 1 < text.length && !text[i + 1].isWhitespace() && closes(c.toString(), i + 1) != null -> {
                    val end = closes(c.toString(), i + 1)!!
                    withStyle(SpanStyle(fontStyle = FontStyle.Italic)) { append(inline(text.substring(i + 1, end), link, code)) }
                    i = end + 1
                }
                c == '[' && !text.startsWith("[[", i) -> {
                    val close = text.indexOf("](", i)
                    val end = if (close > i) text.indexOf(')', close) else -1
                    val url = if (end > close && close > i) text.substring(close + 2, end) else ""
                    if (end > 0 && (url.startsWith("https://") || url.startsWith("http://") || url.startsWith("mailto:"))) {
                        withLink(LinkAnnotation.Url(url, TextLinkStyles(SpanStyle(color = link, textDecoration = TextDecoration.Underline)))) {
                            append(text.substring(i + 1, close))
                        }
                        i = end + 1
                    } else { append(c); i++ }
                }
                text.startsWith("https://", i) || text.startsWith("http://", i) -> {
                    var end = i
                    while (end < text.length && !text[end].isWhitespace() && text[end] != ')') end++
                    while (end > i && text[end - 1] in ".,;:!?") end--
                    val url = text.substring(i, end)
                    withLink(LinkAnnotation.Url(url, TextLinkStyles(SpanStyle(color = link, textDecoration = TextDecoration.Underline)))) { append(url) }
                    i = end
                }
                else -> { append(c); i++ }
            }
        }
    }
}

/** An AI's reply, formatted. The owner's own messages stay exactly as typed. */
@Composable
fun ChatMessageBody(text: String, color: Color, style: TextStyle) {
    val theme = LocalTheme.current
    val code = SpanStyle(fontFamily = Fonts.mono, fontSize = 13.sp, background = theme.secondaryContainer)
    val link = theme.tertiary
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        for (block in ChatMarkdown.blocks(text)) {
            when (block) {
                is ChatMarkdown.Block.Heading -> Text(
                    ChatMarkdown.inline(block.text, link, code),
                    style = theme.font(if (block.level <= 1) TextKind.Title3 else TextKind.Headline), color = color,
                )
                is ChatMarkdown.Block.Paragraph -> Text(ChatMarkdown.inline(block.text, link, code), style = style, color = color)
                is ChatMarkdown.Block.Item -> Row(Modifier.padding(start = (block.depth * 14).dp)) {
                    val mark = when {
                        block.task == true -> "☑"
                        block.task == false -> "☐"
                        block.ordered -> "${block.number}."
                        else -> "•"
                    }
                    Text(mark, style = style, color = theme.secondaryText, modifier = Modifier.widthIn(min = 18.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(ChatMarkdown.inline(block.text, link, code), style = style, color = color)
                }
                is ChatMarkdown.Block.Quote -> Row(Modifier.height(IntrinsicSize.Min)) {
                    Box(Modifier.width(3.dp).fillMaxHeight().background(theme.hairline))
                    Spacer(Modifier.width(10.dp))
                    Text(ChatMarkdown.inline(block.text, link, code), style = style, color = theme.secondaryText)
                }
                is ChatMarkdown.Block.Code -> CodeBlock(block)
                is ChatMarkdown.Block.Table -> Column(
                    Modifier.horizontalScroll(rememberScrollState()).clip(RoundedCornerShape(theme.controlRadius.coerceAtMost(8.dp)))
                        .background(theme.surfaceHigh).padding(8.dp),
                ) {
                    block.rows.forEachIndexed { r, row ->
                        Row {
                            row.forEach { cell ->
                                Text(
                                    ChatMarkdown.inline(cell, link, code), Modifier.width(120.dp).padding(4.dp),
                                    style = theme.font(TextKind.Subheadline, if (r == 0) FontWeight.SemiBold else null), color = color,
                                )
                            }
                        }
                    }
                }
                ChatMarkdown.Block.Rule -> Box(Modifier.fillMaxWidth().padding(vertical = 4.dp).height(1.dp).background(theme.hairline))
            }
        }
    }
}

/** Fenced code: its language, a Copy button, and lines that scroll sideways instead of wrapping. */
@Composable
private fun CodeBlock(block: ChatMarkdown.Block.Code) {
    val theme = LocalTheme.current
    val context = LocalContext.current
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(theme.controlRadius.coerceAtMost(10.dp)))
            .background(theme.surfaceHigh).border(if (theme.ruled) 1.dp else 0.dp, theme.hairline, RoundedCornerShape(theme.controlRadius.coerceAtMost(10.dp))),
    ) {
        Row(Modifier.fillMaxWidth().padding(start = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(block.language.ifBlank { "code" }, Modifier.weight(1f), style = theme.eyebrow, color = theme.secondaryText)
            IconButton(Icons.Rounded.ContentCopy, "Copy code", theme.secondaryText) {
                context.getSystemService(ClipboardManager::class.java)?.setPrimaryClip(ClipData.newPlainText("Code", block.text))
            }
        }
        Text(
            block.text, Modifier.horizontalScroll(rememberScrollState()).padding(start = 10.dp, end = 10.dp, bottom = 10.dp),
            style = theme.mono, color = theme.text, softWrap = false,
        )
    }
}
