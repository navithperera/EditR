package com.editr.android.data

import androidx.compose.runtime.mutableStateOf

/**
 * What kind of computer this phone is paired with, so the app calls it what it is: "Mac" for
 * EditR on macOS, "PC" for EditR on Windows, and "computer" before the phone knows.
 */
object Computer {
    /** "mac", "windows", or empty when no computer is chosen yet. Screens redraw when it changes. */
    private val platform = mutableStateOf("")

    fun set(platform: String) {
        this.platform.value = platform.trim().lowercase()
    }

    /** "Mac", "PC" or "computer", for the middle of a sentence. */
    val word: String
        get() = when (platform.value) {
            "mac", "macos" -> "Mac"
            "windows", "pc" -> "PC"
            else -> "computer"
        }

    /** The same word to start a sentence or stand alone: "Mac", "PC" or "Computer". */
    val title: String get() = word.replaceFirstChar { it.uppercase() }
}
