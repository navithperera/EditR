package com.editr.android.net

import com.editr.android.data.Computer
import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.os.Build
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.withTimeoutOrNull
import okhttp3.ConnectionSpec
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.TlsVersion
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.json.JSONObject
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import javax.net.ssl.SSLContext

/** The Mac this phone paired with. */
data class PairedMac(
    val name: String,
    val fingerprint: String,
    /** Addresses the Mac reported, local ones first, then any for away from home (Tailscale, VPN). */
    val hosts: List<String>,
    val port: Int,
    val deviceId: String,
    /** Addresses the owner typed on the phone, such as the Mac's Tailscale name. */
    val extra: List<String> = emptyList(),
    /** "mac" or "windows": what the app calls the computer. Pairings saved before PCs could pair are Macs. */
    val platform: String = "mac",
)

/** A Mac advertising EditR on this network. */
data class FoundMac(val name: String, val host: String, val port: Int, val fingerprintPrefix: String, val platform: String = "mac")

class RemoteError(message: String) : Exception(message)

enum class Link { Unpaired, Connecting, Online, Offline }

/** Makes OkHttp clients that present the phone's key and trust only `pin`. */
private fun client(trust: MacTrust): OkHttpClient {
    val tls = SSLContext.getInstance("TLSv1.3").apply { init(arrayOf(PhoneKeyManager()), arrayOf(trust), null) }
    val spec = ConnectionSpec.Builder(ConnectionSpec.RESTRICTED_TLS).tlsVersions(TlsVersion.TLS_1_3).build()
    return OkHttpClient.Builder()
        .sslSocketFactory(tls.socketFactory, trust)
        // Pinning replaces host names: the Mac is known by its key, wherever it is reached.
        .hostnameVerifier { _, _ -> true }
        .connectionSpecs(listOf(spec))
        .connectTimeout(6, TimeUnit.SECONDS)
        .pingInterval(20, TimeUnit.SECONDS)
        .readTimeout(0, TimeUnit.SECONDS)
        .build()
}

/** One WebSocket to the Mac: numbered requests with replies, and events pushed by the Mac. */
private class Channel(
    @Volatile var onEvent: (String, Any?) -> Unit = { _, _ -> },
    @Volatile var onClosed: (String?) -> Unit = {},
) : WebSocketListener() {
    val opened = CompletableDeferred<Unit>()
    private val pending = ConcurrentHashMap<Int, CompletableDeferred<Any?>>()
    private val next = AtomicInteger(1)
    var socket: WebSocket? = null

    override fun onOpen(webSocket: WebSocket, response: Response) {
        opened.complete(Unit)
    }

    override fun onMessage(webSocket: WebSocket, text: String) {
        val message = runCatching { JSONObject(text) }.getOrNull() ?: return
        if (message.has("event")) {
            onEvent(message.getString("event"), message.opt("data"))
            return
        }
        val id = message.optInt("id", -1)
        val waiter = pending.remove(id) ?: return
        if (message.has("error")) waiter.completeExceptionally(RemoteError(message.getString("error")))
        else waiter.complete(message.opt("result"))
    }

    override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
        opened.completeExceptionally(t)
        close(t.message)
    }

    override fun onClosed(webSocket: WebSocket, code: Int, reason: String) = close(reason)
    override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
        webSocket.close(1000, null)
        close(reason)
    }

    private fun close(reason: String?) {
        pending.values.forEach { it.completeExceptionally(RemoteError("Lost the connection to your ${Computer.word}.")) }
        pending.clear()
        onClosed(reason)
    }

    suspend fun call(method: String, params: JSONObject, timeoutMs: Long): Any? {
        val socket = socket ?: throw RemoteError("Not connected to your ${Computer.word}.")
        val id = next.getAndIncrement()
        val waiter = CompletableDeferred<Any?>()
        pending[id] = waiter
        val sent = socket.send(JSONObject().put("id", id).put("method", method).put("params", params).toString())
        if (!sent) {
            pending.remove(id)
            throw RemoteError("Not connected to your ${Computer.word}.")
        }
        return try {
            withTimeout(timeoutMs) { waiter.await() }
        } finally {
            pending.remove(id)
        }
    }
}

/**
 * The phone's link to EditR on the Mac: finds it on the network, keeps one connection open
 * while the app or its background service runs, and reconnects when it drops.
 */
class Companion(private val context: Context, private val paired: () -> PairedMac?) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val _link = MutableStateFlow(if (paired() == null) Link.Unpaired else Link.Offline)
    val link: StateFlow<Link> = _link
    private val _events = MutableSharedFlow<Pair<String, Any?>>(extraBufferCapacity = 128)
    val events: SharedFlow<Pair<String, Any?>> = _events
    private val _problem = MutableStateFlow<String?>(null)
    val problem: StateFlow<String?> = _problem
    @Volatile private var channel: Channel? = null
    /** The address the last connection used. */
    @Volatile private var lastGood: Pair<String, Int>? = null
    private var loop: Job? = null
    private val found = ConcurrentHashMap<String, FoundMac>()
    private var discovery: NsdManager.DiscoveryListener? = null
    private val _nearby = MutableStateFlow<List<FoundMac>>(emptyList())
    val nearby: StateFlow<List<FoundMac>> = _nearby

    /** Stay connected until [stop]. */
    @Synchronized
    fun start() {
        if (loop?.isActive == true) return
        discover()
        loop = scope.launch {
            var wait = 1_000L
            while (isActive) {
                val mac = paired()
                if (mac == null) {
                    _link.value = Link.Unpaired
                    return@launch
                }
                _link.value = Link.Connecting
                val closed = CompletableDeferred<String?>()
                val opened = open(mac) { closed.complete(it) }
                if (opened != null) {
                    channel = opened
                    _link.value = Link.Online
                    _problem.value = null
                    wait = 1_000L
                    _events.tryEmit("connected" to null)
                    closed.await()
                    channel = null
                }
                _link.value = Link.Offline
                delay(wait)
                wait = (wait * 2).coerceAtMost(30_000L)
            }
        }
    }

    @Synchronized
    fun stop() {
        loop?.cancel()
        loop = null
        channel?.socket?.close(1000, null)
        channel = null
        stopDiscovery()
        _link.value = if (paired() == null) Link.Unpaired else Link.Offline
    }

    /**
     * Try every address at once: where Bonjour last saw the Mac, the addresses it reported, and any
     * the owner added. The first to answer with the Mac's key wins, so addresses that only work at
     * home don't slow the phone down elsewhere.
     */
    private suspend fun open(mac: PairedMac, onClosed: (String?) -> Unit): Channel? {
        val candidates = buildList {
            found.values.filter { mac.fingerprint.startsWith(it.fingerprintPrefix) && it.fingerprintPrefix.isNotEmpty() }
                .forEach { add(it.host to it.port) }
            (mac.hosts + mac.extra).forEach { add(it to mac.port) }
        }.distinct()
        if (candidates.isEmpty()) {
            _problem.value = "Looking for your ${Computer.word} on this network…"
            return null
        }
        // The address that worked last time goes first; the others start a moment later, so a
        // reconnect usually opens one connection instead of one per address.
        val last = lastGood
        val ordered = candidates.sortedBy { if (it == last) 0 else 1 }
        val winner = CompletableDeferred<Channel?>()
        val lock = Any()
        var left = ordered.size
        var impostor: String? = null
        val attempts = ordered.mapIndexed { i, (host, port) ->
            scope.launch {
                if (i > 0 && ordered[0] == last) delay(500)
                if (winner.isCompleted) {
                    synchronized(lock) { left -= 1 }
                    return@launch
                }
                val trust = MacTrust(mac.fingerprint)
                val ch = Channel()
                val socket = client(trust).newWebSocket(Request.Builder().url("wss://${hostForUrl(host)}:$port/").build(), ch)
                ch.socket = socket
                val ok = withTimeoutOrNull(9_000) { runCatching { ch.opened.await() }.isSuccess } ?: false
                synchronized(lock) {
                    if (ok && !winner.isCompleted) {
                        ch.onEvent = { name, data -> _events.tryEmit(name to data) }
                        ch.onClosed = onClosed
                        lastGood = host to port
                        winner.complete(ch)
                        return@launch
                    }
                    socket.cancel()
                    if (!ok && trust.seen != null && trust.seen != mac.fingerprint) impostor = host
                    left -= 1
                    if (left == 0 && !winner.isCompleted) winner.complete(null)
                }
            }
        }
        val chosen = winner.await()
        attempts.forEach { it.cancel() }
        if (chosen == null) {
            _problem.value = impostor?.let { "Something at $it answered with a different key than your ${Computer.word}. EditR didn't connect." }
                ?: "Can't reach ${mac.name}. Is EditR open on your ${Computer.word}, with phones turned on in Settings › Devices? Away from home, both need Tailscale on."
        }
        return chosen
    }

    suspend fun call(method: String, params: JSONObject = JSONObject(), timeoutMs: Long = 30_000): Any? {
        val ch = channel ?: throw RemoteError("Not connected to your ${Computer.word}.")
        return ch.call(method, params, timeoutMs)
    }

    // MARK: Pairing

    /**
     * Pair with a Mac at [host]. [pin] is the Mac's key from its QR code; without one the phone
     * accepts the key it sees, and [showNumber] shows the number the owner compares with the Mac.
     */
    suspend fun pair(
        host: String,
        port: Int,
        pin: String?,
        code: String,
        name: String,
        model: String,
        showNumber: (String) -> Unit,
    ): Pair<String, JSONObject> {
        Keys.ensure()
        val trust = MacTrust(pin)
        val closed = CompletableDeferred<String?>()
        val ch = Channel(onClosed = { closed.complete(it) })
        val socket = client(trust).newWebSocket(Request.Builder().url("wss://${hostForUrl(host)}:$port/").build(), ch)
        ch.socket = socket
        try {
            withTimeout(8_000) { ch.opened.await() }
            val macKey = trust.seen ?: throw RemoteError("The ${Computer.title} sent no key.")
            showNumber(pairingNumber(macKey, Keys.fingerprint()))
            val params = JSONObject()
                .put("code", code)
                .put("name", name)
                .put("model", model)
                .put("answerKey", Keys.answerPublicKey())
            val result = ch.call("pair", params, timeoutMs = 300_000) as JSONObject
            return macKey to result
        } catch (e: RemoteError) {
            throw e
        } catch (e: Exception) {
            throw RemoteError(
                if (trust.seen != null && pin != null && trust.seen != pin) "That isn't the ${Computer.word} in the QR code. EditR didn't pair."
                else "Couldn't reach EditR on the ${Computer.word} at $host. Check that both are on the same network.",
            )
        } finally {
            socket.close(1000, null)
        }
    }

    // MARK: Finding Macs

    private val nsd by lazy { context.getSystemService(Context.NSD_SERVICE) as NsdManager }

    fun discover() {
        if (discovery != null) return
        val listener = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(serviceType: String) {}
            override fun onDiscoveryStopped(serviceType: String) {}
            override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) { discovery = null }
            override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) {}
            override fun onServiceFound(info: NsdServiceInfo) = resolve(info)
            override fun onServiceLost(info: NsdServiceInfo) {
                found.remove(info.serviceName)
                _nearby.value = found.values.toList()
            }
        }
        discovery = listener
        runCatching { nsd.discoverServices("_editr._tcp", NsdManager.PROTOCOL_DNS_SD, listener) }
            .onFailure { discovery = null }
    }

    private fun stopDiscovery() {
        discovery?.let { runCatching { nsd.stopServiceDiscovery(it) } }
        discovery = null
    }

    @Suppress("DEPRECATION")
    private fun resolve(info: NsdServiceInfo) {
        val record = { resolved: NsdServiceInfo ->
            val host = if (Build.VERSION.SDK_INT >= 34) resolved.hostAddresses.firstOrNull()?.hostAddress
            else resolved.host?.hostAddress
            if (host != null) {
                val fp = resolved.attributes["fp"]?.let { String(it) } ?: ""
                val os = resolved.attributes["os"]?.let { String(it) } ?: "mac"
                found[resolved.serviceName] = FoundMac(resolved.serviceName, host, resolved.port, fp, os)
                _nearby.value = found.values.toList()
            }
        }
        if (Build.VERSION.SDK_INT >= 34) {
            nsd.registerServiceInfoCallback(info, context.mainExecutor, object : NsdManager.ServiceInfoCallback {
                override fun onServiceInfoCallbackRegistrationFailed(errorCode: Int) {}
                override fun onServiceUpdated(serviceInfo: NsdServiceInfo) {
                    record(serviceInfo)
                    runCatching { nsd.unregisterServiceInfoCallback(this) }
                }
                override fun onServiceLost() {}
                override fun onServiceInfoCallbackUnregistered() {}
            })
        } else {
            nsd.resolveService(info, object : NsdManager.ResolveListener {
                override fun onResolveFailed(serviceInfo: NsdServiceInfo, errorCode: Int) {}
                override fun onServiceResolved(serviceInfo: NsdServiceInfo) = record(serviceInfo)
            })
        }
    }

    private fun hostForUrl(host: String) = if (host.contains(':') && !host.startsWith("[")) "[$host]" else host
}
