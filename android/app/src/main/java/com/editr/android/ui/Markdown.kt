package com.editr.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** One line of a memory note, as EditR writes them. */
sealed interface Block {
    data class Heading(val level: Int, val text: String) : Block
    /** A statement: its claim and its source tag, such as `chatgpt · learned 2025-12`. */
    data class Statement(val text: String, val tag: String?, val depth: Int) : Block
    data class Paragraph(val text: String) : Block
}

private val tagPattern = Regex("""\s*_\(([^)]*)\)_\s*$""")

/** Parse a note's Markdown body into headings, statements and paragraphs. */
fun parseNote(body: String): List<Block> {
    val text = body.removePrefix("﻿").let { b ->
        if (b.startsWith("---\n")) b.substringAfter("\n---\n", b) else b
    }
    val blocks = mutableListOf<Block>()
    val paragraph = StringBuilder()
    fun flush() {
        if (paragraph.isNotBlank()) blocks += Block.Paragraph(paragraph.toString().trim())
        paragraph.clear()
    }
    for (raw in text.lines()) {
        val line = raw.trimEnd()
        val trimmed = line.trimStart()
        when {
            trimmed.isEmpty() -> flush()
            trimmed.startsWith("#") -> {
                flush()
                val level = trimmed.takeWhile { it == '#' }.length
                blocks += Block.Heading(level, trimmed.drop(level).trim())
            }
            trimmed.startsWith("- ") || trimmed.startsWith("* ") -> {
                flush()
                val depth = (line.length - trimmed.length) / 2
                val content = trimmed.drop(2)
                val tag = tagPattern.find(content)?.groupValues?.get(1)
                blocks += Block.Statement(content.replace(tagPattern, "").trim(), tag, depth)
            }
            else -> paragraph.append(trimmed).append(' ')
        }
    }
    flush()
    return blocks
}

/** Inline Markdown: **bold**, _italic_ and [[wikilinks]]. */
fun inline(text: String, link: SpanStyle): AnnotatedString = buildAnnotatedString {
    var i = 0
    while (i < text.length) {
        when {
            text.startsWith("[[", i) && text.indexOf("]]", i) > 0 -> {
                val end = text.indexOf("]]", i)
                val inner = text.substring(i + 2, end)
                pushStyle(link)
                append(inner.substringAfter('|').substringAfterLast('/'))
                pop()
                i = end + 2
            }
            text.startsWith("**", i) && text.indexOf("**", i + 2) > 0 -> {
                val end = text.indexOf("**", i + 2)
                pushStyle(SpanStyle(fontWeight = FontWeight.SemiBold))
                append(text.substring(i + 2, end))
                pop()
                i = end + 2
            }
            text[i] == '_' && text.indexOf('_', i + 1) > i + 1 && (i == 0 || text[i - 1] == ' ') -> {
                val end = text.indexOf('_', i + 1)
                pushStyle(SpanStyle(fontStyle = FontStyle.Italic))
                append(text.substring(i + 1, end))
                pop()
                i = end + 1
            }
            else -> {
                append(text[i])
                i++
            }
        }
    }
}

/** A readable source line from a tag: who said it and when. */
fun describeTag(tag: String): String =
    tag.split('·').map { it.trim() }.filter { it.isNotEmpty() }.joinToString(" · ") { part ->
        when {
            part == "user" -> "you"
            part.startsWith("learned ") -> part
            part.startsWith("effective ") -> "happened ${part.removePrefix("effective ")}"
            else -> part
        }
    }

@Composable
fun NoteBody(body: String, modifier: Modifier = Modifier) {
    val theme = LocalTheme.current
    val link = SpanStyle(color = theme.primary, fontWeight = FontWeight.Medium)
    Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        for (block in parseNote(body)) {
            when (block) {
                is Block.Heading -> if (block.level > 1) {
                    Spacer(Modifier.height(if (block.level == 2) 14.dp else 6.dp))
                    Text(
                        block.text,
                        style = theme.font(if (block.level == 2) TextKind.Title3 else TextKind.Headline),
                        color = theme.text,
                    )
                }
                is Block.Statement -> Row(Modifier.padding(start = (block.depth * 14).dp)) {
                    Text("•", style = theme.font(TextKind.Body), color = theme.secondaryText)
                    Spacer(Modifier.width(10.dp))
                    Column {
                        Text(inline(block.text, link), style = theme.font(TextKind.Body), color = theme.text)
                        block.tag?.let {
                            Text(describeTag(it), style = theme.font(TextKind.Caption), color = theme.secondaryText)
                        }
                    }
                }
                is Block.Paragraph -> Text(inline(block.text, link), style = theme.font(TextKind.Body), color = theme.text)
            }
        }
    }
}
