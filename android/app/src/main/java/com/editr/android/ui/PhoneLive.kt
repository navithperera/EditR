package com.editr.android.ui

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import android.os.Handler
import android.os.Looper
import kotlinx.coroutines.flow.MutableStateFlow

/**
 * Live voice on the phone, as a remote for a chat on the Mac: the phone's speech recognition
 * listens until Live ends, each thing the owner says is sent when they pause, and replies can be
 * read aloud with the phone's voice. It doesn't listen while it speaks, so it doesn't hear itself.
 */
class PhoneLive(private val context: Context, private val send: (String) -> Unit, private val failed: (String) -> Unit) {
    val on = MutableStateFlow(false)
    val heard = MutableStateFlow("")
    val speaking = MutableStateFlow(false)
    val level = MutableStateFlow(0f)
    var readsReplies = true

    private val main = Handler(Looper.getMainLooper())
    private var recognizer: SpeechRecognizer? = null
    private var voice: TextToSpeech? = null
    private var voiceReady = false
    private var queued = 0

    fun start() {
        if (on.value) return
        if (!SpeechRecognizer.isRecognitionAvailable(context)) {
            failed("Speech recognition isn't available on this phone.")
            return
        }
        recognizer = SpeechRecognizer.createSpeechRecognizer(context).apply { setRecognitionListener(listener) }
        voice = TextToSpeech(context) { status -> voiceReady = status == TextToSpeech.SUCCESS }.apply {
            setOnUtteranceProgressListener(object : UtteranceProgressListener() {
                override fun onStart(id: String?) {}
                override fun onDone(id: String?) = main.post { doneSpeaking() }.let {}
                @Deprecated("Deprecated in Java")
                override fun onError(id: String?) = main.post { doneSpeaking() }.let {}
            })
        }
        on.value = true
        listen()
    }

    fun stop() {
        on.value = false
        main.removeCallbacksAndMessages(null)
        recognizer?.destroy()
        recognizer = null
        voice?.stop()
        voice?.shutdown()
        voice = null
        queued = 0
        speaking.value = false
        heard.value = ""
        level.value = 0f
    }

    /** Reads a reply aloud, shortened for listening. */
    fun reply(sender: String, message: String, named: Boolean) {
        val text = forSpeech(message)
        if (!on.value || !readsReplies || !voiceReady || text.isBlank()) return
        recognizer?.cancel()
        heard.value = ""
        speaking.value = true
        queued += 1
        voice?.speak(if (named) "$sender: $text" else text, TextToSpeech.QUEUE_ADD, null, "reply-$queued")
    }

    /** Stops reading aloud and listens again. */
    fun stopSpeaking() {
        voice?.stop()
        queued = 0
        doneSpeaking()
    }

    private fun doneSpeaking() {
        queued = (queued - 1).coerceAtLeast(0)
        if (queued > 0 && voice?.isSpeaking == true) return
        queued = 0
        speaking.value = false
        // A moment for the room to go quiet.
        main.postDelayed({ if (on.value && !speaking.value) listen() }, 300)
    }

    private fun listen() {
        if (!on.value || speaking.value) return
        val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            .putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
            .putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_COMPLETE_SILENCE_LENGTH_MILLIS, 1500L)
            .putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_POSSIBLY_COMPLETE_SILENCE_LENGTH_MILLIS, 1500L)
        runCatching { recognizer?.startListening(intent) }
    }

    private val listener = object : RecognitionListener {
        override fun onReadyForSpeech(params: Bundle?) {}
        override fun onBeginningOfSpeech() {}
        override fun onRmsChanged(rmsdB: Float) { level.value = ((rmsdB + 2f) / 12f).coerceIn(0f, 1f) }
        override fun onBufferReceived(buffer: ByteArray?) {}
        override fun onEndOfSpeech() { level.value = 0f }
        override fun onEvent(eventType: Int, params: Bundle?) {}
        override fun onPartialResults(partial: Bundle?) {
            partial?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()?.let { if (it.isNotBlank()) heard.value = it }
        }
        override fun onResults(results: Bundle?) {
            val said = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()?.trim().orEmpty()
                .ifBlank { heard.value.trim() }
            heard.value = ""
            if (said.isNotEmpty()) send(said)
            main.postDelayed({ listen() }, 150)
        }
        override fun onError(error: Int) {
            when (error) {
                SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> {
                    failed("Allow the microphone for EditR to use Live.")
                    stop()
                }
                // Nothing said, or the recogniser is still finishing: listen again.
                else -> if (on.value && !speaking.value) main.postDelayed({ listen() }, if (error == SpeechRecognizer.ERROR_RECOGNIZER_BUSY) 400 else 150)
            }
        }
    }

    companion object {
        /** A reply as something to listen to: no code, links or Markdown, and only the first few sentences. */
        fun forSpeech(message: String, limit: Int = 320): String {
            var text = message.replace(Regex("```[\\s\\S]*?(```|$)"), " (code in the chat) ")
            text = text.replace(Regex("\\[([^\\]]+)\\]\\([^)]+\\)"), "$1")
                .replace(Regex("https?://\\S+"), "a link")
                .replace(Regex("[*_`#>|]+"), "")
                .replace(Regex("\\s+"), " ").trim()
            if (text.length <= limit) return text
            val cut = StringBuilder()
            for (sentence in text.split(Regex("(?<=[.!?])\\s+"))) {
                if (cut.isNotEmpty() && cut.length + sentence.length > limit) break
                cut.append(sentence).append(' ')
            }
            val short = cut.toString().trim().let { if (it.length > limit) it.take(limit) + "…" else it }
            return "$short The rest is in the chat."
        }
    }
}
