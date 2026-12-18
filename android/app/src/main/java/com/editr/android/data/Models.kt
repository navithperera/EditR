package com.editr.android.data

import org.json.JSONArray
import org.json.JSONObject
import java.time.Instant

fun JSONObject.str(key: String): String = if (isNull(key)) "" else optString(key, "")
fun JSONObject.strOrNull(key: String): String? = if (!has(key) || isNull(key)) null else optString(key)
fun JSONArray?.objects(): List<JSONObject> =
    if (this == null) emptyList() else (0 until length()).mapNotNull { optJSONObject(it) }
fun JSONArray?.strings(): List<String> =
    if (this == null) emptyList() else (0 until length()).map { optString(it) }
fun instant(text: String): Instant? = runCatching { Instant.parse(text) }.getOrNull()

data class NoteRow(val path: String, val title: String, val type: String, val updated: String, val summary: String) {
    companion object {
        fun from(o: JSONObject) = NoteRow(o.str("path"), o.str("title"), o.str("type"), o.str("updated"), readable(o.str("summary")))

        /** A summary as plain words: no bullet marks and no source tags such as `_(chatgpt · learned 2025-12)_`. */
        fun readable(text: String): String = text
            .replace(Regex("""_\([^)]*\)_"""), "")
            .lines().joinToString(" ") { it.trim().removePrefix("- ").removePrefix("* ") }
            .replace(Regex("""\s+"""), " ").trim()
    }
}

data class Note(val path: String, val raw: String, val body: String, val title: String, val detail: String?) {
    companion object {
        fun from(o: JSONObject): Note {
            val text = o.strOrNull("raw") ?: o.str("text")
            val front = o.optJSONObject("frontmatter")
            return Note(
                path = o.str("path"),
                raw = text,
                body = o.strOrNull("body") ?: text,
                title = front?.strOrNull("title") ?: o.str("path").substringAfterLast('/').removeSuffix(".md"),
                detail = o.strOrNull("detail"),
            )
        }
    }
}

data class Hit(val path: String, val title: String, val snippet: String, val heading: String?) {
    companion object {
        fun from(o: JSONObject) = Hit(o.str("path"), o.str("title"), o.str("snippet"), o.strOrNull("heading"))
    }
}

data class MapNode(val name: String, val notes: List<MapNote>, val children: List<MapNode>, val groups: List<Group>) {
    data class MapNote(val path: String, val title: String, val kind: String)
    /** Statements filed under a heading of a note, such as Identity in the core profile. */
    data class Group(val path: String, val section: String, val count: Int)
    val statements: Int get() = groups.sumOf { it.count }
    companion object {
        fun from(o: JSONObject): MapNode = MapNode(
            name = o.str("name"),
            notes = o.optJSONArray("notes").objects().map { MapNote(it.str("path"), it.str("title"), it.str("kind")) },
            children = o.optJSONArray("children").objects().map { from(it) },
            groups = o.optJSONArray("statements").objects().map { Group(it.str("path"), it.strOrNull("sub") ?: it.str("section"), it.optInt("count")) },
        )
    }
    val total: Int get() = notes.size + children.sumOf { it.total }
    val empty: Boolean get() = total == 0 && statements == 0 && children.all { it.empty }
}

data class Proposal(val id: String, val target: String, val source: String, val reason: String, val title: String?) {
    companion object {
        fun from(o: JSONObject) = Proposal(
            o.str("proposal_id"), o.str("target_path"), o.str("source_ai"), o.str("reason"), o.strOrNull("title"),
        )
    }
}

data class PermissionRequest(
    val id: String,
    val app: String,
    val appName: String,
    val tool: String,
    val title: String,
    val detail: String,
    val cwd: String,
    val received: Instant?,
    val deadline: Instant?,
    val explanation: String?,
    val explaining: Boolean,
    val dismissed: Boolean,
) {
    companion object {
        fun from(o: JSONObject) = PermissionRequest(
            o.str("id"), o.str("app"), o.str("appName"), o.str("tool"), o.str("title"), o.str("detail"), o.str("cwd"),
            instant(o.str("received")), instant(o.str("deadline")), o.strOrNull("explanation"),
            o.optBoolean("explaining"), o.optBoolean("dismissed"),
        )
    }
}

data class ChatSummary(
    val id: String,
    val title: String,
    val council: Boolean,
    val live: Boolean,
    val onAir: Boolean,
    val busy: Boolean,
    val members: List<String>,
    val typing: List<String>,
    val latest: Int,
    /** The chat's Computer Use mode: off, direct, hybrid, tandem, crew or onDevice. */
    val computerUse: String = "off",
    /** solo, group or council. A Mac from before Solo sends only `council`. */
    val mode: String = if (council) "council" else "group",
    /** Solo's effort slider: its stops, lowest effort first, as set on the Mac. */
    val levels: List<ChatLevel> = emptyList(),
    /** The slider's stop, or null when the AI answering isn't one of them. */
    val level: Int? = null,
    /** The stop new chats start at, which the reset button returns to. */
    val levelStart: Int = 0,
    /** The AI answering in Solo. */
    val solo: String = "",
    /** Whether the Mac has saved this chat; Delete sends a saved chat to the Trash. */
    val saved: Boolean = false,
    /** The saved chat this open chat is, so the list shows it once. Empty when unsaved. */
    val savedId: String = "",
    /** A new chat nobody has written in yet. The Mac keeps it out of Recents, and so does the phone. */
    val untouched: Boolean = false,
    /** What went wrong in the chat on the computer, such as an AI app's own error. Empty when nothing did. */
    val issue: String = "",
) {
    val isSolo get() = mode == "solo"

    companion object {
        fun from(o: JSONObject): ChatSummary {
            val council = o.optBoolean("council")
            return ChatSummary(
                o.str("id"), o.str("title"), council, o.optBoolean("live"), o.optBoolean("onAir"),
                o.optBoolean("busy"), o.optJSONArray("members").strings(), o.optJSONArray("typing").strings(), o.optInt("latest"),
                o.strOrNull("computerUse") ?: "off",
                mode = o.strOrNull("mode") ?: if (council) "council" else "group",
                levels = o.optJSONArray("levels").objects().map(ChatLevel::from),
                level = if (o.has("level") && !o.isNull("level")) o.optInt("level") else null,
                levelStart = o.optInt("levelStart", 0),
                solo = o.strOrNull("solo") ?: "",
                saved = o.optBoolean("saved"),
                savedId = o.strOrNull("savedId") ?: "",
                untouched = o.optBoolean("untouched"),
                issue = o.strOrNull("issue") ?: "",
            )
        }
    }
}

/** One stop on Solo's effort slider: the model that answers there and how hard it thinks. */
data class ChatLevel(val name: String, val effort: String, val word: String) {
    companion object {
        fun from(o: JSONObject) = ChatLevel(o.str("name"), o.optString("effort"), o.optString("word"))
    }
}

/** A file added to a chat message: what it is. Pictures show as thumbnails the computer sends. */
data class Attachment(val name: String, val kind: String, val size: Long, val sha256: String) {
    val picture: Boolean get() = kind == "picture"
    companion object {
        fun from(o: JSONObject) = Attachment(o.str("name"), o.str("kind"), o.optLong("size"), o.str("sha256"))
    }
}

data class Post(
    val id: Int,
    val sender: String,
    val message: String,
    val date: Instant?,
    val kind: String,
    /** Said aloud in Live voice and written down by speech recognition. */
    val spoken: Boolean = false,
    val attachments: List<Attachment> = emptyList(),
) {
    val mine: Boolean get() = kind == "owner"
    companion object {
        fun from(o: JSONObject) = Post(
            o.optInt("id"), o.str("sender"), o.str("message"), instant(o.str("date")), o.str("kind"), o.optBoolean("spoken"),
            o.optJSONArray("attachments").objects().map(Attachment::from),
        )
    }
}

/** A Computer Use mode, and why the chat can't use it now (null when it can). */
data class ComputerMode(val id: String, val title: String, val detail: String, val problem: String?)

/** A Computer Use question waiting for the owner, with a screenshot (JPEG, base64) when there is one. */
data class ComputerApproval(
    val id: String,
    val title: String,
    val step: String,
    val message: String,
    val picture: String?,
    /** Only Allow and Deny: a button such as Send or Pay, asked every time. */
    val once: Boolean,
) {
    companion object {
        fun from(o: JSONObject) = ComputerApproval(
            o.str("id"), o.str("title"), o.str("step"), o.str("message"), o.strOrNull("picture"), o.optBoolean("once"),
        )
    }
}

/** What Computer Use on the Mac is doing, for this phone. */
data class ComputerState(
    val access: String = "off",
    val busy: Boolean = false,
    val acting: String? = null,
    val paused: Boolean = false,
    val stopReason: String? = null,
    val steps: List<String> = emptyList(),
    val approval: ComputerApproval? = null,
    /** Chats whose Computer Use is on. */
    val active: List<String> = emptyList(),
    /** For the chat last asked about. */
    val chat: String? = null,
    val modes: List<ComputerMode> = emptyList(),
) {
    companion object {
        fun from(o: JSONObject) = ComputerState(
            o.str("access"), o.optBoolean("busy"), o.strOrNull("acting"), o.optBoolean("paused"), o.strOrNull("stopReason"),
            o.optJSONArray("steps").strings(), o.optJSONObject("approval")?.let(ComputerApproval::from),
            o.optJSONArray("active").strings(), o.strOrNull("chat"),
            o.optJSONArray("modes").objects().map {
                ComputerMode(it.str("id"), it.str("title"), it.str("detail"), it.strOrNull("problem"))
            },
        )
    }
}

data class SavedChat(val id: String, val title: String, val project: String, val updated: String) {
    /** A saved Go Live session, as on the Mac: in Go Live's project, or an older "Hands-free" chat. */
    val isGoLive: Boolean get() = project == "Go Live" || (project.isBlank() && title == "Hands-free")

    companion object {
        fun from(o: JSONObject) = SavedChat(
            o.str("id"), o.str("title"), o.strOrNull("project") ?: "", o.strOrNull("updated") ?: o.str("saved"),
        )
    }
}

/** What the owner lets this phone do, set on the Mac in Settings › Devices. */
data class DeviceSettings(
    val name: String = "",
    val changes: String = "suggest",
    val approve: Boolean = false,
    val chat: String = "post",
    val requests: String = "answer",
    val level: String = "personal",
    /** Computer Use on the Mac: off, watch (follow and stop) or control. */
    val computer: String = "off",
) {
    val canWrite get() = changes != "read"
    val canPost get() = chat == "post"
    val canAnswer get() = requests == "answer"
    val canWatchComputer get() = computer != "off"
    val canControlComputer get() = computer == "control" && canPost
    companion object {
        fun from(o: JSONObject) = DeviceSettings(
            o.str("name"), o.str("changes"), o.optBoolean("approve"), o.str("chat"), o.str("requests"), o.str("level"),
            o.strOrNull("computer") ?: "off",
        )
    }
}

/** The Mac's look, for Match my Mac. */
data class MacStyle(val style: String = "native", val appearance: String = "System", val accent: Int? = null, val sansHeadings: Boolean = false) {
    companion object {
        fun from(o: JSONObject?) = if (o == null) MacStyle() else MacStyle(
            o.optString("style", "native"), o.optString("appearance", "System"),
            if (o.isNull("accent") || !o.has("accent")) null else o.optInt("accent"), o.optBoolean("sansHeadings"),
        )
    }
}

data class Home(
    val counts: Map<String, Int> = emptyMap(),
    val proposals: Int = 0,
    val conflicts: Int = 0,
    val requests: Int = 0,
    val chats: Int = 0,
    val vault: String = "",
) {
    companion object {
        fun from(o: JSONObject): Home {
            val notes = o.optJSONObject("notes")
            return Home(
                counts = notes?.keys()?.asSequence()?.associateWith { notes.optInt(it) } ?: emptyMap(),
                proposals = o.optInt("proposals"), conflicts = o.optInt("conflicts"), requests = o.optInt("requests"),
                chats = o.optInt("chats"), vault = o.str("vault"),
            )
        }
    }
}

/** A topic section of a note, drawn as a small branch in the Atlas. */
data class Section(val path: String, val heading: String, val count: Int) {
    companion object {
        fun from(o: JSONObject) = Section(o.str("path"), o.str("heading"), o.optInt("count"))
    }
}

/** The links between memories and their sections, for the Atlas views. */
data class AtlasData(val links: List<Pair<String, String>> = emptyList(), val sections: List<Section> = emptyList()) {
    companion object {
        fun from(o: JSONObject) = AtlasData(
            links = (0 until (o.optJSONArray("links")?.length() ?: 0)).mapNotNull { i ->
                o.optJSONArray("links")?.optJSONArray(i)?.let { pair ->
                    if (pair.length() == 2) pair.optString(0) to pair.optString(1) else null
                }
            },
            sections = o.optJSONArray("sections").objects().map(Section::from),
        )
    }
}

/** Model, effort and web search for an AI EditR runs in a chat. */
data class MemberSetup(
    val kind: String,
    val model: String,
    val effort: String,
    val search: Boolean?,
    val models: List<Pair<String, String>>,
    val efforts: List<String>,
)

/** Someone in a chat: an AI EditR runs (with [setup]) or an AI chat invited from the Mac. */
data class ChatPerson(
    val name: String,
    val onDevice: Boolean,
    val hosted: Boolean,
    val posts: Int,
    val typing: Boolean,
    val listening: Boolean,
    val leads: Boolean,
    val setup: MemberSetup?,
)

/** One kind of AI the Mac can run in a chat, and how many are in this one. */
data class ChatKind(val key: String, val title: String, val onDevice: Boolean, val count: Int)

/** An AI that can join with a chosen model. */
data class AddableAI(val key: String, val title: String, val models: List<Pair<String, String>>)

/** Everything beside a chat on the Mac: who is in it, what can join, and invites. */
data class ChatMembers(
    val chat: ChatSummary,
    val people: List<ChatPerson>,
    val kinds: List<ChatKind>,
    val addable: List<AddableAI>,
    val maxSeats: Int,
    val onAir: Boolean,
    val invite: String,
    val removed: List<String>,
    val lmStudio: Boolean,
) {
    companion object {
        private fun pairs(a: JSONArray?) = a.objects().map { it.str("slug") to it.str("name") }
        fun from(o: JSONObject) = ChatMembers(
            chat = ChatSummary.from(o.getJSONObject("chat")),
            people = o.optJSONArray("people").objects().map { p ->
                val m = p.optJSONObject("member")
                ChatPerson(
                    p.str("name"), p.optBoolean("onDevice"), p.optBoolean("hosted"), p.optInt("posts"),
                    p.optBoolean("typing"), p.optBoolean("listening"), p.optBoolean("leads"),
                    m?.let {
                        MemberSetup(
                            it.str("kind"), it.str("model"), it.str("effort"),
                            if (it.has("search")) it.optBoolean("search") else null,
                            pairs(it.optJSONArray("models")), it.optJSONArray("efforts").strings(),
                        )
                    },
                )
            },
            kinds = o.optJSONArray("kinds").objects().map { ChatKind(it.str("key"), it.str("title"), it.optBoolean("onDevice"), it.optInt("count")) },
            addable = o.optJSONArray("addable").objects().map { AddableAI(it.str("key"), it.str("title"), pairs(it.optJSONArray("models"))) },
            maxSeats = o.optInt("maxSeats", 6),
            onAir = o.optBoolean("onAir"),
            invite = o.str("invite"),
            removed = o.optJSONArray("removed").strings(),
            lmStudio = o.optBoolean("lmStudio"),
        )
    }
}
