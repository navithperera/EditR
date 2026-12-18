package com.editr.android

import com.editr.android.data.Computer
import android.app.Application
import android.os.Build
import com.editr.android.data.AtlasData
import com.editr.android.data.ChatSummary
import com.editr.android.data.ComputerState
import com.editr.android.data.DeviceSettings
import com.editr.android.data.Hit
import com.editr.android.data.Home
import com.editr.android.data.MacStyle
import com.editr.android.data.MapNode
import com.editr.android.data.Note
import com.editr.android.data.NoteRow
import com.editr.android.data.PermissionRequest
import com.editr.android.data.Post
import com.editr.android.data.Proposal
import com.editr.android.data.SavedChat
import com.editr.android.data.Store
import com.editr.android.data.objects
import com.editr.android.data.strings
import com.editr.android.net.Companion
import com.editr.android.net.Keys
import com.editr.android.net.Link
import com.editr.android.net.PairedMac
import com.editr.android.net.RemoteError
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import java.security.Signature
import java.util.Base64

class EditRApplication : Application() {
    lateinit var model: AppModel
        private set

    override fun onCreate() {
        super.onCreate()
        model = AppModel(this)
        Notifications.channels(this)
    }
}

/** Everything the screens show, kept up to date from the Mac's events. */
class AppModel(val app: Application) {
    val store = Store(app)
    val companion = Companion(app) { store.mac.value }
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    val home = MutableStateFlow(Home())
    val notes = MutableStateFlow<List<NoteRow>>(emptyList())
    val map = MutableStateFlow<List<MapNode>>(emptyList())
    val atlas = MutableStateFlow(AtlasData())
    /** Notes still to fetch for the offline copy, or 0 when it matches the Mac. */
    val syncing = MutableStateFlow(0)
    val syncedAt = MutableStateFlow(store.syncedAt)
    val requests = MutableStateFlow<List<PermissionRequest>>(emptyList())
    val chats = MutableStateFlow<List<ChatSummary>>(emptyList())
    val posts = MutableStateFlow<Map<String, List<Post>>>(emptyMap())
    val saved = MutableStateFlow<List<SavedChat>>(emptyList())
    val proposals = MutableStateFlow<List<Proposal>>(emptyList())
    val device = MutableStateFlow(DeviceSettings())
    val computer = MutableStateFlow(ComputerState())
    val macStyle = MutableStateFlow(store.macStyle)
    val macName = MutableStateFlow(store.mac.value?.name ?: "")
    /** Notes read since the last vault change, so going back is instant. */
    private val read = mutableMapOf<String, Note>()
    private val _notices = MutableSharedFlow<String>(extraBufferCapacity = 8)
    val notices: SharedFlow<String> = _notices
    private var vaultRefresh: kotlinx.coroutines.Job? = null
    /** Whether a screen of the app is showing; notifications only appear while it isn't. */
    @Volatile var foreground = false

    val link: StateFlow<Link> get() = companion.link

    init {
        loadOffline()
        scope.launch { companion.events.collect { (name, data) -> event(name, data) } }
        if (store.mac.value != null) companion.start()
    }

    fun notice(text: String) {
        _notices.tryEmit(text)
    }

    /** Run a call to the Mac, turning failures into a notice. */
    fun launch(block: suspend () -> Unit) = scope.launch {
        try {
            block()
        } catch (e: RemoteError) {
            notice(e.message ?: "Something went wrong.")
        } catch (e: Exception) {
            notice(e.message ?: "Something went wrong.")
        }
    }

    private fun loadOffline() {
        store.cached("notes")?.let { text -> notes.value = JSONArray(text).objects().map(NoteRow::from) }
        store.cached("map")?.let { text -> map.value = JSONArray(text).objects().map(MapNode::from) }
        store.cached("home")?.let { text -> home.value = Home.from(JSONObject(text)) }
        store.cached("atlas")?.let { text -> atlas.value = AtlasData.from(JSONObject(text)) }
    }

    private fun event(name: String, data: Any?) {
        when (name) {
            "connected" -> launch { hello() }
            "requests" -> {
                val list = (data as? JSONArray).objects().map(PermissionRequest::from)
                val fresh = list.filter { r -> requests.value.none { it.id == r.id } }
                requests.value = list
                if (!foreground) fresh.forEach { Notifications.request(app, it, store.settings.value) }
            }
            "chats" -> chats.value = (data as? JSONArray).objects().map(ChatSummary::from)
            "chat" -> (data as? JSONObject)?.let { o ->
                val id = o.optString("chat")
                val new = o.optJSONArray("posts").objects().map(Post::from)
                val current = posts.value[id] ?: emptyList()
                posts.value = posts.value + (id to (current + new.filter { p -> current.none { it.id == p.id } }))
                if (!foreground) new.filter { !it.mine }.forEach { Notifications.chat(app, id, it, store.settings.value) }
            }
            "vault" -> {
                read.clear()
                // Changes often come several at a time, as when a note and its links are saved
                // together: wait a moment and refresh once.
                vaultRefresh?.cancel()
                vaultRefresh = launch {
                    kotlinx.coroutines.delay(400)
                    refreshMemories()
                }
            }
            "proposals" -> launch {
                val before = proposals.value.map { it.id }.toSet()
                loadProposals()
                if (!foreground) {
                    proposals.value.filter { it.id !in before }
                        .forEach { Notifications.review(app, it, store.settings.value) }
                }
            }
            "device" -> (data as? JSONObject)?.let { device.value = DeviceSettings.from(it) }
            "computer" -> (data as? JSONObject)?.let { computerChanged(ComputerState.from(it)) }
            "revoked" -> {
                notice("This phone was removed on your ${Computer.word}. Pair again to reconnect.")
                forget()
            }
        }
    }

    /** The name the owner gave this phone, such as "Galaxy S23", else its model. */
    fun phoneName(): String =
        android.provider.Settings.Global.getString(app.contentResolver, android.provider.Settings.Global.DEVICE_NAME)
            ?.takeIf { it.isNotBlank() } ?: Build.MODEL.ifBlank { "Android phone" }

    private suspend fun hello() {
        val o = companion.call("hello", JSONObject().put("name", phoneName())) as JSONObject
        device.value = DeviceSettings.from(o.getJSONObject("device"))
        val style = MacStyle.from(o.optJSONObject("style"))
        macStyle.value = style
        store.macStyle = style
        macName.value = o.optString("mac")
        // EditR on a Mac or PC says which; earlier Mac versions don't.
        val platform = o.optString("platform", "mac")
        store.mac.value?.let { mac -> if (mac.platform != platform) store.savePairing(mac.copy(platform = platform)) }
        // Learn the Mac's addresses, including ones for away from home, such as Tailscale's.
        val reported = o.optJSONArray("addresses").strings().filter { it.isNotBlank() }
        store.mac.value?.let { mac ->
            if (reported.isNotEmpty() && reported != mac.hosts) store.savePairing(mac.copy(hosts = reported))
        }
        refreshAll()
    }

    suspend fun refreshAll() {
        refreshMemories()
        requests.value = (companion.call("requests.list") as? JSONArray).objects().map(PermissionRequest::from)
        refreshChats()
        loadProposals()
    }

    suspend fun refreshMemories() {
        // One request for Home and Atlas: the Mac runs its engine once for all of it.
        val snap = try {
            companion.call("snapshot") as JSONObject
        } catch (e: RemoteError) {
            if (e.message?.contains("doesn't know") != true) throw e
            null
        }
        if (snap == null) return refreshOneByOne()
        val list = snap.optJSONArray("notes") ?: JSONArray()
        val rows = list.objects().map(NoteRow::from)
        val h = JSONObject()
            .put("notes", JSONObject(rows.groupingBy { it.type }.eachCount()))
            .put("proposals", snap.optInt("proposals")).put("conflicts", snap.optInt("conflicts"))
            .put("requests", snap.optInt("requests")).put("chats", snap.optInt("chats")).put("vault", snap.optString("vault"))
        home.value = Home.from(h)
        notes.value = rows
        val tree = snap.optJSONArray("map") ?: JSONArray()
        map.value = tree.objects().map(MapNode::from)
        val links = JSONObject().put("links", snap.optJSONArray("links") ?: JSONArray()).put("sections", snap.optJSONArray("sections") ?: JSONArray())
        atlas.value = AtlasData.from(links)
        store.cache("home", h.toString())
        store.cache("notes", list.toString())
        store.cache("map", tree.toString())
        store.cache("atlas", links.toString())
        syncCopy(rows)
    }

    /** The same, one request per part, for a Mac running an older EditR. */
    private suspend fun refreshOneByOne() {
        val h = companion.call("home") as JSONObject
        home.value = Home.from(h)
        store.cache("home", h.toString())
        val list = companion.call("notes.list") as JSONArray
        notes.value = list.objects().map(NoteRow::from)
        store.cache("notes", list.toString())
        val tree = companion.call("map") as JSONArray
        map.value = tree.objects().map(MapNode::from)
        store.cache("map", tree.toString())
        val links = companion.call("atlas") as JSONObject
        atlas.value = AtlasData.from(links)
        store.cache("atlas", links.toString())
        syncCopy(notes.value)
    }

    /**
     * Bring the offline copy up to date with the Mac, which is always the original: fetch notes
     * whose last-changed time differs from the copy's, 50 to a request, and drop notes the Mac no
     * longer has or no longer lets this phone see.
     */
    private suspend fun syncCopy(list: List<NoteRow>) {
        if (!store.settings.value.offline) return
        val index = store.copyIndex()
        val changed = list.filter { index[it.path] != it.updated }
        syncing.value = changed.size
        val updated = changed.associate { it.path to it.updated }
        for (chunk in changed.chunked(50)) {
            val batch = try {
                (companion.call("notes.batch", JSONObject().put("paths", JSONArray(chunk.map { it.path })), 60_000) as? JSONArray).objects()
            } catch (e: RemoteError) {
                if (e.message?.contains("doesn't know") != true) throw e
                chunk.map { companion.call("notes.read", JSONObject().put("path", it.path)) as JSONObject }
            }
            for (o in batch) {
                val path = o.optString("path")
                store.cache("note:$path", o.toString())
                read[path] = Note.from(o)
                updated[path]?.let { index[path] = it }
            }
            // Save as it goes, so a dropped connection doesn't fetch the same notes again.
            store.saveCopyIndex(index)
            syncing.value = (syncing.value - chunk.size).coerceAtLeast(0)
        }
        val present = list.map { it.path }.toSet()
        for (gone in index.keys - present) {
            store.uncache("note:$gone")
            read.remove(gone)
            index.remove(gone)
        }
        store.saveCopyIndex(index)
        syncing.value = 0
        store.syncedAt = System.currentTimeMillis()
        syncedAt.value = store.syncedAt
    }

    suspend fun refreshChats() {
        chats.value = (companion.call("chats.list") as? JSONArray).objects().map(ChatSummary::from)
        saved.value = (companion.call("saved.list") as? JSONArray).objects().map(SavedChat::from)
    }

    private suspend fun loadProposals() {
        proposals.value = (companion.call("proposals.list") as? JSONArray).objects().map(Proposal::from)
    }

    // MARK: Memories

    suspend fun note(path: String): Note {
        read[path]?.let { return it }
        // The offline copy is current when its version matches the Mac's list.
        val row = notes.value.firstOrNull { it.path == path }
        if (row != null && store.copyIndex()[path] == row.updated) {
            store.cached("note:$path")?.let { return Note.from(JSONObject(it)).also { n -> read[path] = n } }
        }
        return try {
            val o = companion.call("notes.read", JSONObject().put("path", path)) as JSONObject
            store.cache("note:$path", o.toString())
            Note.from(o).also { read[path] = it }
        } catch (e: RemoteError) {
            store.cached("note:$path")?.let { Note.from(JSONObject(it)) } ?: throw e
        }
    }

    suspend fun search(query: String): List<Hit> =
        (companion.call("search", JSONObject().put("query", query)) as? JSONArray).objects().map(Hit::from)

    suspend fun addMemory(category: String, topic: String, claim: String): String {
        val r = companion.call(
            "memory.add",
            JSONObject().put("category", category).put("topic", topic).put("claim", claim),
        ) as? JSONObject
        return if ((r?.optInt("applied") ?: 0) > 0 || device.value.changes == "full") "Saved to your memories."
        else "Sent to your ${Computer.word}. It waits in the Review Queue until you approve it."
    }

    suspend fun saveNote(path: String, content: String, base: String): String {
        val r = companion.call(
            "note.edit",
            JSONObject().put("path", path).put("content", content).put("base", base),
        ) as? JSONObject
        read.remove(path)
        return if ((r?.optInt("applied") ?: 0) > 0) "Saved." else "Sent to your ${Computer.word} for review."
    }

    suspend fun review(id: String, approve: Boolean) {
        companion.call("proposals.review", JSONObject().put("id", id).put("approve", approve))
        loadProposals()
    }

    // MARK: Permission requests

    /** The exact text the answer key signs; the Mac checks the same text. */
    fun answerText(id: String, allow: Boolean, note: String) = "editr-answer|$id|${if (allow) "allow" else "deny"}|$note"

    /** Send an answer signed by a Signature that the owner just unlocked. */
    suspend fun answer(id: String, allow: Boolean, note: String, unlocked: Signature) {
        unlocked.update(answerText(id, allow, note).toByteArray())
        val signature = Base64.getEncoder().encodeToString(unlocked.sign())
        companion.call(
            "requests.answer",
            JSONObject().put("id", id).put("allow", allow).put("note", note).put("signature", signature),
        )
        requests.value = requests.value.filter { it.id != id }
        Notifications.cancelRequest(app, id)
    }

    suspend fun explain(id: String) {
        companion.call("requests.explain", JSONObject().put("id", id))
    }

    suspend fun dismiss(id: String) {
        companion.call("requests.dismiss", JSONObject().put("id", id))
        requests.value = requests.value.filter { it.id != id }
        Notifications.cancelRequest(app, id)
    }

    // MARK: Computer Use

    /** A new state from the Mac; events leave out the modes, which stay from the last request. */
    private fun computerChanged(new: ComputerState) {
        val old = computer.value
        computer.value = if (new.modes.isEmpty()) new.copy(chat = old.chat, modes = old.modes) else new
        val approval = new.approval
        if (approval != null && approval.id != old.approval?.id && !foreground) {
            Notifications.computer(app, approval, old.chat ?: new.active.firstOrNull(), store.settings.value)
        }
        if (approval == null && old.approval != null) Notifications.cancelComputer(app, old.approval.id)
    }

    suspend fun loadComputer(chat: String) {
        computerChanged(ComputerState.from(companion.call("computer.state", JSONObject().put("chat", chat), 20_000) as JSONObject))
    }

    suspend fun setComputerMode(chat: String, mode: String) {
        computerChanged(ComputerState.from(companion.call("computer.mode", JSONObject().put("chat", chat).put("mode", mode), 20_000) as JSONObject))
        refreshChats()
    }

    /** Stop, pause or resume. */
    suspend fun computerAction(action: String) {
        computerChanged(ComputerState.from(companion.call("computer.$action") as JSONObject))
    }

    /** A message that reaches Computer Use mid-task when it's working; spoken ones are marked as speech. */
    suspend fun steer(chat: String, text: String, spoken: Boolean = false) {
        companion.call("computer.say", JSONObject().put("chat", chat).put("text", text).put("spoken", spoken))
    }

    /** The exact text the answer key signs; the Mac checks the same text. */
    fun computerAnswerText(id: String, answer: String) = "editr-computer|$id|$answer"

    /** Answer a Computer Use approval: once, chat or deny, signed by a Signature the owner just unlocked. */
    suspend fun answerComputer(id: String, answer: String, unlocked: Signature) {
        unlocked.update(computerAnswerText(id, answer).toByteArray())
        val signature = Base64.getEncoder().encodeToString(unlocked.sign())
        computerChanged(
            ComputerState.from(
                companion.call("computer.answer", JSONObject().put("id", id).put("answer", answer).put("signature", signature)) as JSONObject,
            ),
        )
    }

    // MARK: Chats

    suspend fun openChat(id: String) {
        val after = posts.value[id]?.lastOrNull()?.id ?: 0
        val o = companion.call("chat.read", JSONObject().put("chat", id).put("after", after)) as JSONObject
        val new = o.optJSONArray("posts").objects().map(Post::from)
        val current = posts.value[id] ?: emptyList()
        posts.value = posts.value + (id to (current + new.filter { p -> current.none { it.id == p.id } }))
    }

    /** Post a message, with photos as (name, JPEG bytes) already made small enough to send. */
    suspend fun say(chat: String, text: String, spoken: Boolean = false, photos: List<Pair<String, ByteArray>> = emptyList()) {
        val params = JSONObject().put("chat", chat).put("text", text).put("spoken", spoken)
        if (photos.isNotEmpty()) {
            val list = JSONArray()
            photos.forEach { (name, bytes) ->
                list.put(JSONObject().put("name", name).put("data", android.util.Base64.encodeToString(bytes, android.util.Base64.NO_WRAP)))
            }
            params.put("photos", list)
        }
        companion.call("chat.say", params)
    }

    /** Pictures' thumbnails by SHA-256, as JPEG bytes, kept while the app runs. */
    private val thumbnails = java.util.concurrent.ConcurrentHashMap<String, ByteArray>()

    /** A picture's thumbnail in an open chat, from the computer, once. */
    suspend fun thumbnail(chat: String, sha256: String): ByteArray {
        thumbnails[sha256]?.let { return it }
        val o = companion.call("chat.thumbnail", JSONObject().put("chat", chat).put("sha256", sha256)) as JSONObject
        val bytes = android.util.Base64.decode(o.optString("jpeg"), android.util.Base64.DEFAULT)
        thumbnails[sha256] = bytes
        return bytes
    }

    suspend fun newChat(): String {
        val o = companion.call("chat.new") as JSONObject
        refreshChats()
        return o.optString("id")
    }

    /** Solo, Group or Council. `council` goes too, for a Mac from before Solo, which ignores `mode`. */
    suspend fun setMode(chat: String, mode: String) {
        changed(companion.call("chat.mode", JSONObject().put("chat", chat).put("mode", mode).put("council", mode == "council")))
    }

    /** Move Solo's effort slider: the next message goes to that stop's model. */
    suspend fun setLevel(chat: String, level: Int) {
        changed(companion.call("chat.level", JSONObject().put("chat", chat).put("level", level)))
    }

    /** One chat's new state, from the Mac's answer to a change. */
    private fun changed(reply: Any?) {
        val summary = (reply as? JSONObject)?.let(ChatSummary::from) ?: return
        chats.value = chats.value.map { if (it.id == summary.id) summary else it }
    }

    /** Who is in a chat and what can join, as beside the chat on the Mac. */
    suspend fun members(chat: String): com.editr.android.data.ChatMembers =
        com.editr.android.data.ChatMembers.from(companion.call("chat.members", JSONObject().put("chat", chat), 45_000) as JSONObject)

    /** Change a chat's AIs: counts, one more with a model, removing, model, effort, search, lead or on air. */
    suspend fun changeChat(method: String, chat: String, params: JSONObject = JSONObject()): com.editr.android.data.ChatMembers? {
        val r = companion.call(method, params.put("chat", chat), 45_000) as JSONObject
        refreshChats()
        return if (r.has("people")) com.editr.android.data.ChatMembers.from(r) else null
    }

    /** Rename a chat open on the Mac (by its chat id) or a saved one (by its saved id). */
    suspend fun renameChat(id: String, open: Boolean, title: String) {
        companion.call(if (open) "chat.rename" else "saved.rename", JSONObject().put(if (open) "chat" else "id", id).put("title", title))
        refreshChats()
    }

    /** Delete a chat: a saved one goes to the Trash on the Mac, and an open one closes there. */
    suspend fun deleteChat(id: String, open: Boolean) {
        companion.call(if (open) "chat.delete" else "saved.delete", JSONObject().put(if (open) "chat" else "id", id))
        refreshChats()
    }

    /** Continue a saved chat on the Mac; returns the open chat's id. */
    suspend fun continueChat(id: String): String {
        val o = companion.call("saved.continue", JSONObject().put("id", id)) as JSONObject
        refreshChats()
        return o.optString("id")
    }

    suspend fun savedChat(id: String): Pair<String, List<Post>> {
        val o = companion.call("saved.read", JSONObject().put("id", id)) as JSONObject
        return o.optString("title") to o.optJSONArray("messages").objects().map(Post::from)
    }

    // MARK: Pairing

    suspend fun pair(host: String, hosts: List<String>, port: Int, pin: String?, code: String, showNumber: (String) -> Unit) {
        val name = phoneName()
        val (macKey, result) = companion.pair(host, port, pin, code, name, "${Build.MANUFACTURER} ${Build.MODEL}".trim(), showNumber)
        val settings = result.getJSONObject("device")
        val mac = PairedMac(
            name = result.optString("mac", Computer.title),
            platform = result.optString("platform", "mac"),
            fingerprint = macKey,
            hosts = (listOf(host) + hosts).distinct(),
            port = port,
            deviceId = settings.optString("id"),
        )
        store.savePairing(mac)
        device.value = DeviceSettings.from(settings)
        macName.value = mac.name
        companion.start()
    }

    /** Add or remove an address typed on the phone, such as the Mac's Tailscale name. */
    fun setExtraAddresses(list: List<String>) {
        val mac = store.mac.value ?: return
        store.savePairing(mac.copy(extra = list.map { it.trim() }.filter { it.isNotEmpty() }.distinct()))
        companion.stop()
        companion.start()
    }

    fun forget() {
        companion.stop()
        store.forget()
        home.value = Home()
        notes.value = emptyList()
        map.value = emptyList()
        atlas.value = AtlasData()
        syncedAt.value = 0
        requests.value = emptyList()
        chats.value = emptyList()
        posts.value = emptyMap()
        saved.value = emptyList()
        proposals.value = emptyList()
        read.clear()
        Keys.ensure()
    }
}
