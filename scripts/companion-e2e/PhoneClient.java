// A stand-in for EditR for Android, for scripts/companion-e2e.sh. It uses the same JSSE pieces
// as the app: a client key, a trust manager that accepts only the Mac's pinned key, and answers
// signed with SHA256withECDSA by the phone's answer key.
//
//   java PhoneClient.java <keys folder> <mac fingerprint> <port> <hook command file>
import java.io.FileInputStream;
import java.net.Socket;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.WebSocket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyStore;
import java.security.MessageDigest;
import java.security.PrivateKey;
import java.security.Signature;
import java.security.cert.CertificateException;
import java.security.cert.X509Certificate;
import java.util.Base64;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import javax.net.ssl.KeyManagerFactory;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLEngine;
import javax.net.ssl.TrustManager;
import javax.net.ssl.X509ExtendedTrustManager;

public class PhoneClient {
  static int failures = 0;

  static void check(boolean ok, String what) {
    System.out.println((ok ? "  ok   " : "  FAIL ") + what);
    if (!ok) failures++;
  }

  static String fingerprint(X509Certificate cert) throws Exception {
    StringBuilder hex = new StringBuilder();
    for (byte b : MessageDigest.getInstance("SHA-256").digest(cert.getEncoded())) hex.append(String.format("%02x", b));
    return hex.toString();
  }

  static final class Pinned extends X509ExtendedTrustManager {
    final String pin;
    Pinned(String pin) { this.pin = pin; }
    void check(X509Certificate[] chain) throws CertificateException {
      try {
        if (!fingerprint(chain[0]).equals(pin)) throw new CertificateException("Not the paired Mac");
      } catch (CertificateException e) { throw e; } catch (Exception e) { throw new CertificateException(e); }
    }
    public void checkServerTrusted(X509Certificate[] c, String a) throws CertificateException { check(c); }
    public void checkServerTrusted(X509Certificate[] c, String a, Socket s) throws CertificateException { check(c); }
    public void checkServerTrusted(X509Certificate[] c, String a, SSLEngine e) throws CertificateException { check(c); }
    public void checkClientTrusted(X509Certificate[] c, String a) throws CertificateException { throw new CertificateException(); }
    public void checkClientTrusted(X509Certificate[] c, String a, Socket s) throws CertificateException { throw new CertificateException(); }
    public void checkClientTrusted(X509Certificate[] c, String a, SSLEngine e) throws CertificateException { throw new CertificateException(); }
    public X509Certificate[] getAcceptedIssuers() { return new X509Certificate[0]; }
  }

  final WebSocket socket;
  final ConcurrentHashMap<Integer, CompletableFuture<String>> pending = new ConcurrentHashMap<>();
  final BlockingQueue<String> events = new LinkedBlockingQueue<>();
  final AtomicInteger next = new AtomicInteger(1);

  PhoneClient(SSLContext tls, String url) throws Exception {
    HttpClient http = HttpClient.newBuilder().sslContext(tls).build();
    socket = http.newWebSocketBuilder().buildAsync(URI.create(url), new WebSocket.Listener() {
      final StringBuilder text = new StringBuilder();
      public CompletionStage<?> onText(WebSocket ws, CharSequence data, boolean last) {
        text.append(data);
        if (last) {
          String message = text.toString();
          text.setLength(0);
          // Key order isn't fixed, so an event can start with "data" and hold a post's "id":
          // anything with an "event" key is an event, never a reply. A reply's own id is the
          // one at the top level; a list of posts inside it has ids too.
          Integer id = message.contains("\"event\":\"") ? null : topLevelId(message);
          if (id == null) events.add(message);
          else {
            CompletableFuture<String> f = pending.remove(id);
            if (f != null) f.complete(message);
          }
        }
        ws.request(1);
        return null;
      }
    }).get(10, TimeUnit.SECONDS);
  }

  /** The "id" key of the outermost object, skipping nested objects and strings. */
  static Integer topLevelId(String json) {
    int depth = 0;
    boolean quoted = false;
    for (int i = 0; i < json.length(); i++) {
      char ch = json.charAt(i);
      if (quoted) {
        if (ch == '\\') i++;
        else if (ch == '"') quoted = false;
      } else if (ch == '"') {
        if (depth == 1 && json.startsWith("\"id\":", i)) {
          int start = i + 5, end = start;
          while (end < json.length() && Character.isDigit(json.charAt(end))) end++;
          if (end > start) return Integer.parseInt(json.substring(start, end));
        }
        quoted = true;
      } else if (ch == '{' || ch == '[') depth++;
      else if (ch == '}' || ch == ']') depth--;
    }
    return null;
  }

  String call(String method, String params) throws Exception {
    int id = next.getAndIncrement();
    CompletableFuture<String> f = new CompletableFuture<>();
    pending.put(id, f);
    socket.sendText("{\"id\":" + id + ",\"method\":\"" + method + "\",\"params\":" + params + "}", true);
    return f.get(30, TimeUnit.SECONDS);
  }

  static String sha256(String text) throws Exception {
    StringBuilder hex = new StringBuilder();
    for (byte b : MessageDigest.getInstance("SHA-256").digest(text.getBytes("UTF-8"))) hex.append(String.format("%02x", b));
    return hex.toString();
  }

  /** Undo JSON string escapes, enough for note text. */
  static String unescape(String s) {
    StringBuilder out = new StringBuilder();
    for (int i = 0; i < s.length(); i++) {
      char ch = s.charAt(i);
      if (ch != '\\' || i + 1 == s.length()) { out.append(ch); continue; }
      char n = s.charAt(++i);
      switch (n) {
        case 'n': out.append('\n'); break;
        case 't': out.append('\t'); break;
        case 'r': out.append('\r'); break;
        case 'u': out.append((char) Integer.parseInt(s.substring(i + 1, i + 5), 16)); i += 4; break;
        default: out.append(n);
      }
    }
    return out.toString();
  }

  static String quote(String s) {
    return "\"" + s.replace("\\", "\\\\").replace("\"", "\\\"").replace("\n", "\\n").replace("\t", "\\t") + "\"";
  }

  public static void main(String[] args) throws Exception {
    Path keys = Path.of(args[0]);
    String macPin = args[1];
    int port = Integer.parseInt(args[2]);
    Path hookOut = Path.of(args[3]);
    Path hook2Out = Path.of(args[4]);
    char[] pass = "editr".toCharArray();

    KeyStore phone = KeyStore.getInstance("PKCS12");
    try (FileInputStream in = new FileInputStream(keys.resolve("phone.p12").toFile())) { phone.load(in, pass); }
    KeyManagerFactory kmf = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm());
    kmf.init(phone, pass);
    SSLContext tls = SSLContext.getInstance("TLSv1.3");
    tls.init(kmf.getKeyManagers(), new TrustManager[] {new Pinned(macPin)}, null);

    KeyStore answer = KeyStore.getInstance("PKCS12");
    try (FileInputStream in = new FileInputStream(keys.resolve("answer.p12").toFile())) { answer.load(in, pass); }
    PrivateKey answerKey = (PrivateKey) answer.getKey(answer.aliases().nextElement(), pass);

    PhoneClient c = new PhoneClient(tls, "wss://127.0.0.1:" + port + "/");
    System.out.println("Connected to the Mac with the pinned key.");

    String hello = c.call("hello", "{}");
    check(hello.contains("\"protocol\":1") && hello.contains("\"changes\":\"suggest\""), "hello returns protocol 1 and this phone's settings");
    check(hello.contains("\"addresses\":[\""), "hello lists the Mac's addresses, so the phone learns new ones");
    check(hello.contains("\"platform\":\"mac\""), "hello says it's a Mac, so the phone calls it one");
    check(hello.contains("\"addresses\":[\"127.0.0.1\"]"), "the fixture reports only loopback");
    String archived = "{\"id\":" + quote(args[5]) + "}";
    check(c.call("saved.list", "{}").contains("\"result\":[]"), "limited phones cannot list the archive");
    for (String method : new String[]{"saved.read", "saved.continue", "saved.rename", "saved.delete"}) {
      String response = c.call(method, "{\"id\":" + quote(args[5]) + ",\"title\":\"Changed\"}");
      check(response.contains("require private access"), method + " checks access even for a known archive ID");
    }
    String home = c.call("home", "{}");
    check(home.contains("\"notes\""), "home counts memories");
    String notes = c.call("notes.list", "{}");
    check(notes.contains("knowledge/health.md"), "notes.list lists the vault's notes");
    check(!notes.contains("knowledge/diary.md"), "a private note is hidden from a phone that sees personal memories");
    String read = c.call("notes.read", "{\"path\":\"knowledge/diary.md\"}");
    check(read.contains("\"error\""), "reading a private note is refused");
    String snapshot = c.call("snapshot", "{}");
    check(snapshot.contains("\"notes\"") && snapshot.contains("\"map\"") && snapshot.contains("\"links\"") && snapshot.contains("knowledge/health.md") && !snapshot.contains("diary"),
      "snapshot returns notes, map and links in one request, without the private note");
    String batch = c.call("notes.batch", "{\"paths\":[\"knowledge/health.md\",\"knowledge/diary.md\",\"profile/core.md\"]}");
    check(batch.contains("knowledge/health.md") && batch.contains("profile/core.md") && !batch.contains("diary"),
      "notes.batch reads several notes at once and leaves out the private one");
    String atlas = c.call("atlas", "{}");
    check(atlas.contains("\"links\"") && !atlas.contains("diary"), "atlas links and sections leave out the private note");
    String search = c.call("search", "{\"query\":\"private thought\"}");
    check(!search.contains("private thought"), "search doesn't reveal private statements");

    String added = c.call("memory.add", "{\"category\":\"knowledge\",\"topic\":\"Sourdough\",\"claim\":\"Feeds the starter every Sunday.\"}");
    check(!added.contains("\"error\""), "memory.add is accepted: " + added.substring(0, Math.min(160, added.length())));
    String mine = c.call("proposals.list", "{}");
    check(mine.contains("knowledge/sourdough.md"), "the phone's memory waits in the Review Queue");
    check(!Files.exists(keys.resolve("../vault/knowledge/sourdough.md")), "and isn't written before review");
    String refused = c.call("proposals.review", "{\"id\":\"x\",\"approve\":true}");
    check(refused.contains("Approving from this phone is off"), "approving from the phone is refused while it's off");

    // Suggesting an edit: staged against the note as the phone read it.
    String health = c.call("notes.read", "{\"path\":\"knowledge/health.md\"}");
    Matcher raw = Pattern.compile("\"raw\":\"((?:[^\"\\\\]|\\\\.)*)\"").matcher(health);
    check(raw.find(), "notes.read returns the note's text");
    if (raw.find(0)) {
      String text = unescape(raw.group(1));
      String base = sha256(text);
      String edited = text + "- Walks every morning. _(user)_\n";
      String edit = c.call("note.edit", "{\"path\":\"knowledge/health.md\",\"content\":" + quote(edited) + ",\"base\":" + quote(base) + "}");
      check(!edit.contains("\"error\""), "note.edit is accepted");
      check(c.call("proposals.list", "{}").contains("knowledge/health.md"), "the edit waits in the Review Queue");
      String stale = c.call("note.edit", "{\"path\":\"knowledge/health.md\",\"content\":" + quote(edited) + ",\"base\":\"0000\"}");
      check(stale.contains("\"error\""), "an edit based on an older copy of the note is refused");
    }

    // Chats: start one, post in it, and get the post back as an event.
    String opened = c.call("chat.new", "{}");
    Matcher chatId = Pattern.compile("\"id\":\"([0-9A-F-]{36})\"").matcher(opened);
    check(chatId.find(), "chat.new opens a chat on the Mac");
    check(opened.contains("\"untouched\":true"), "a new chat says it's untouched, so the phone leaves it out of Recents");
    if (chatId.find(0)) {
      // Group first, so posting below doesn't start a Solo AI's reply.
      String group = c.call("chat.mode", "{\"chat\":" + quote(chatId.group(1)) + ",\"mode\":\"group\"}");
      check(group.contains("\"mode\":\"group\"") && group.contains("\"council\":false"), "chat.mode switches a chat to Group");
      String said = c.call("chat.say", "{\"chat\":" + quote(chatId.group(1)) + ",\"text\":\"Hello from the phone\"}");
      check(said.contains("\"posted\":true"), "chat.say posts as the owner");
      boolean echoed = false;
      StringBuilder seen = new StringBuilder();
      long chatUntil = System.currentTimeMillis() + 15_000;
      java.util.List<String> other = new java.util.ArrayList<>();
      while (!echoed && System.currentTimeMillis() < chatUntil) {
        String e = c.events.poll(500, TimeUnit.MILLISECONDS);
        if (e == null) continue;
        if (e.contains("\"event\":\"chat\"") && e.contains("Hello from the phone") && e.contains("\"sender\":\"You\"")) echoed = true;
        else if (e.contains("\"event\":\"chat")) seen.append("\n    ").append(e, 0, Math.min(220, e.length()));
        else other.add(e);
      }
      c.events.addAll(other);
      if (!echoed) System.out.println("  chat events seen:" + seen);
      check(echoed, "the Mac sends the post back to the phone" + (echoed ? "" : " (said: " + said + ")"));
      String chat = quote(chatId.group(1));
      String room = "{\"chat\":" + chat + "}";
      check(c.call("jobs.list", "{}").contains("challenge"), "phone jobs require a fresh challenge");
      check(c.call("jobs.run", "{}").contains("error"), "unsigned job denied");
      check(c.call("chat.mode", "{\"chat\":" + chat + ",\"mode\":\"code\"}").contains("\"error\""),
          "a phone cannot turn on Code mode");
      check(c.call("chat.diff", room).contains("\"error\""), "diffs require Mac permission");
      check(c.call("chat.edit", room).contains("\"error\""), "unsigned edits refused");
      String commands = c.call("chat.commands", room);
      check(commands.contains("\"commands\":[") && !commands.contains("\"path\":"),
          "commands exclude source files and paths");
      String snippet = "snippet/CC07C05D-1C26-489E-83B9-11FE13C4DB61";
      check(commands.contains("fixture-note") && !commands.contains("Fixture topic"), "snippet discovery hides the body");
      String invoke = "{\"chat\":" + chat + ",\"command\":" + quote(snippet);
      check(c.call("chat.say", invoke + "}").contains("\"error\""), "missing variables refused");
      check(c.call("chat.say", invoke + ",\"values\":{\"topic\":\"sailing\"}}").contains("\"posted\":true"),
          "a phone can expand a known command in the empty Group");
      check(c.call("chat.read", room).contains("Fixture topic sailing"), "only the expanded message was posted");
      check(c.call("chat.usage", room).contains("\"usage\":["), "usage in an open chat");
      check(c.call("chat.say", "{\"chat\":" + chat + ",\"command\":\"missing/test\"}").contains("\"error\""),
          "unknown commands are refused");
      check(c.call("chat.prompt", room).contains("\"error\""), "empty writer requests are refused");
      check(c.call("chat.say", "{\"chat\":" + chat + ",\"text\":\"test\",\"answer\":1}").contains("\"error\""),
          "a message is not an answerable card");
      String hits = c.call("chats.search", "{\"query\":\"Hello from the phone\"}");
      check(hits.contains("Hello from the phone") && hits.contains("\"saved\":[]"), "personal devices see live history only");
      check(c.call("computer.start", "{\"task\":\"test\",\"signature\":\"AAAA\"}").contains("\"error\""),
          "unsigned computer start refused");
      check(c.call("computer.watch", "{}").contains("\"error\""), "unsigned screen viewing refused");
      check(c.call("computer.answer", "{}").contains("\"error\""), "unsigned approval refused");
      check(c.call("computer.stop", "{}").contains("\"error\""), "a phone without computer access cannot stop a run");
      // Photos: a picture is posted and its thumbnail comes back; other files and other hashes don't.
      String png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
      String photo = c.call("chat.say", "{\"chat\":" + chat + ",\"text\":\"\",\"photos\":[{\"name\":\"dot.png\",\"data\":" + quote(png) + "}]}");
      check(photo.contains("\"posted\":true"), "chat.say posts a photo from the phone");
      String withPhoto = c.call("chat.read", "{\"chat\":" + chat + ",\"after\":0}");
      Matcher sha = Pattern.compile("\"sha256\":\"([0-9a-f]{64})\"").matcher(withPhoto);
      check(withPhoto.contains("\"attachments\":[") && sha.find(), "chat.read says which posts have pictures");
      String thumb = c.call("chat.thumbnail", "{\"chat\":" + chat + ",\"sha256\":" + quote(sha.group(1)) + "}");
      check(thumb.contains("\"jpeg\":\""), "chat.thumbnail sends a picture's thumbnail");
      String elsewhere = c.call("chat.thumbnail", "{\"chat\":" + chat + ",\"sha256\":" + quote("0".repeat(64)) + "}");
      check(elsewhere.contains("isn't in this chat"), "a phone can't fetch a file that isn't in the chat");
      String text = java.util.Base64.getEncoder().encodeToString("not a picture".getBytes(java.nio.charset.StandardCharsets.UTF_8));
      String notPicture = c.call("chat.say", "{\"chat\":" + chat + ",\"photos\":[{\"name\":\"notes.txt\",\"data\":" + quote(text) + "}]}");
      check(notPicture.contains("isn't a picture"), "a phone can send pictures only");
      String members = c.call("chat.members", "{\"chat\":" + chat + "}");
      check(members.contains("\"kinds\"") && members.contains("\"people\""), "chat.members lists who is in the chat and which AIs can join");
      String onAir = c.call("chat.onair", "{\"chat\":" + chat + ",\"on\":true}");
      check(onAir.contains("\"onAir\":true") && onAir.contains("Room code"), "going on air from the phone gives an invite");
      String offAir = c.call("chat.onair", "{\"chat\":" + chat + ",\"on\":false}");
      check(offAir.contains("\"onAir\":false"), "and going off air takes it back");
      String solo = c.call("chat.mode", "{\"chat\":" + chat + ",\"mode\":\"solo\"}");
      check(solo.contains("\"mode\":\"solo\"") && solo.contains("\"levels\":[{"), "chat.mode switches to Solo and lists the effort slider's stops");
      String level = c.call("chat.level", "{\"chat\":" + chat + ",\"level\":0}");
      check(level.contains("\"level\":0"), "chat.level moves Solo's effort slider");
      String council = c.call("chat.mode", "{\"chat\":" + chat + ",\"council\":true}");
      check(council.contains("\"mode\":\"council\""), "a phone from before Solo still turns Council on");
      // Rename and delete from the phone's chat list menu.
      check(council.contains("\"saved\":") && council.contains("\"savedId\":"), "a chat says whether and as what it's saved, so the phone lists it once");
      String renamed = c.call("chat.rename", "{\"chat\":" + chat + ",\"title\":\"Sourdough plans\"}");
      check(renamed.contains("\"renamed\":true"), "chat.rename renames an open chat");
      check(c.call("chats.list", "{}").contains("\"title\":\"Sourdough plans\""), "and the chat list shows the new name");
      check(c.call("chat.rename", "{\"chat\":" + chat + ",\"title\":\"  \"}").contains("\"error\""), "a blank name is refused");
      check(c.call("saved.delete", "{\"id\":\"no-such-chat\"}").contains("\"error\""), "deleting a saved chat that doesn't exist is refused");
      String deleted = c.call("chat.delete", "{\"chat\":" + chat + "}");
      check(deleted.contains("\"deleted\":true"), "chat.delete deletes an open chat");
      check(!c.call("chats.list", "{}").contains(chatId.group(1)), "and it's gone from the Mac");
    }

    // A permission request from Claude Code's hook, answered from the "phone".
    System.out.println("Waiting for the permission request from the hook…");
    String requestId = null;
    long until = System.currentTimeMillis() + 20_000;
    while (requestId == null && System.currentTimeMillis() < until) {
      String e = c.events.poll(1, TimeUnit.SECONDS);
      if (e == null || !e.startsWith("{\"event\":\"requests\"") && !e.contains("\"event\":\"requests\"")) continue;
      Matcher m = Pattern.compile("\"id\":\"([0-9A-F-]{36})\"").matcher(e);
      if (m.find()) requestId = m.group(1);
    }
    check(requestId != null, "the request reaches the phone as an event");
    if (requestId != null) {
      String unsigned = c.call("requests.answer", "{\"id\":" + quote(requestId) + ",\"allow\":true,\"note\":\"\",\"signature\":\"AAAA\"}");
      check(unsigned.contains("wasn't confirmed"), "an answer without the answer key's signature is refused");
      Signature s = Signature.getInstance("SHA256withECDSA");
      s.initSign(answerKey);
      s.update(("editr-answer|" + requestId + "|allow|").getBytes());
      String signature = Base64.getEncoder().encodeToString(s.sign());
      String answered = c.call("requests.answer", "{\"id\":" + quote(requestId) + ",\"allow\":true,\"note\":\"\",\"signature\":" + quote(signature) + "}");
      check(answered.contains("\"answered\":true"), "a signed Allow is accepted");
      long wait = System.currentTimeMillis() + 10_000;
      String out = "";
      while (System.currentTimeMillis() < wait) {
        if (Files.exists(hookOut)) out = Files.readString(hookOut);
        if (out.contains("behavior")) break;
        Thread.sleep(300);
      }
      check(out.contains("\"behavior\":\"allow\""), "Claude Code's hook prints allow: " + out.trim());
    }
    // Codex asks next; the phone denies it with a note for the AI.
    String codexId = null;
    long codexUntil = System.currentTimeMillis() + 20_000;
    while (codexId == null && System.currentTimeMillis() < codexUntil) {
      String e = c.events.poll(1, TimeUnit.SECONDS);
      if (e == null || !e.contains("\"event\":\"requests\"") || !e.contains("\"app\":\"codex\"")) continue;
      // The list can still hold Claude's request too: take the id from Codex's own entry.
      Matcher entry = Pattern.compile("\\{[^{}]*\"app\":\"codex\"[^{}]*\\}").matcher(e);
      if (entry.find()) {
        Matcher m = Pattern.compile("\"id\":\"([0-9A-F-]{36})\"").matcher(entry.group());
        if (m.find()) codexId = m.group(1);
      }
    }
    check(codexId != null, "a Codex request reaches the phone");
    if (codexId != null) {
      String note = "Use the package manager instead";
      Signature s = Signature.getInstance("SHA256withECDSA");
      s.initSign(answerKey);
      s.update(("editr-answer|" + codexId + "|deny|" + note).getBytes());
      String sig = Base64.getEncoder().encodeToString(s.sign());
      String forged = c.call("requests.answer", "{\"id\":" + quote(codexId) + ",\"allow\":true,\"note\":" + quote(note) + ",\"signature\":" + quote(sig) + "}");
      check(forged.contains("wasn't confirmed"), "a Deny signature can't be replayed as an Allow" + (forged.contains("wasn't confirmed") ? "" : ": " + forged));
      String denied = c.call("requests.answer", "{\"id\":" + quote(codexId) + ",\"allow\":false,\"note\":" + quote(note) + ",\"signature\":" + quote(sig) + "}");
      check(denied.contains("\"answered\":true"), "a signed Deny with a note is accepted");
      String out = "";
      long wait = System.currentTimeMillis() + 10_000;
      while (System.currentTimeMillis() < wait) {
        if (Files.exists(hook2Out)) out = Files.readString(hook2Out);
        if (out.contains("behavior")) break;
        Thread.sleep(300);
      }
      check(out.contains("\"behavior\":\"deny\"") && out.contains(note), "Codex's hook prints deny with the note: " + out.trim());
    }
    // A second identity has private archive and control rights. No model, task or screen capture.
    KeyStore control = KeyStore.getInstance("PKCS12");
    try (FileInputStream in = new FileInputStream(keys.resolve("controller.p12").toFile())) { control.load(in, pass); }
    kmf.init(control, pass);
    SSLContext controlTLS = SSLContext.getInstance("TLSv1.3");
    controlTLS.init(kmf.getKeyManagers(), new TrustManager[] {new Pinned(macPin)}, null);
    PhoneClient controller = new PhoneClient(controlTLS, "wss://127.0.0.1:" + port + "/");
    String historic = controller.call("saved.read", archived);
    check(historic.contains("Archived fixture") && !historic.contains("Hidden original"),
        "a private phone can read the archive without writer originals");
    check(controller.call("saved.read", "{\"id\":" + quote(args[5]) + ",\"cap\":\"normal\"}").contains("\"error\""),
        "a lower request cap hides the archive");
    Matcher challenge = Pattern.compile("\"challenge\":\"([0-9A-F-]{36})\"").matcher(controller.call("computer.state", "{}"));
    check(challenge.find(), "a controlling phone receives a challenge");
    if (challenge.find(0)) {
      check(controller.call("computer.watch", "{}").contains("\"error\""), "controllers must sign viewing");
      Signature watch = Signature.getInstance("SHA256withECDSA");
      watch.initSign(answerKey);
      watch.update(("editr-watch|" + challenge.group(1)).getBytes(java.nio.charset.StandardCharsets.UTF_8));
      String signed = quote(Base64.getEncoder().encodeToString(watch.sign()));
      check(controller.call("computer.start", "{\"task\":\"test\",\"signature\":" + signed + "}").contains("Confirm this task"),
          "a watch signature does not authorize a start");
      String request = "{\"signature\":" + signed + "}";
      String idle = controller.call("computer.watch", request);
      check(idle.contains("\"watching\":true") && idle.contains("\"jpeg\":null"), "signed viewing produces no idle frame");
      check(controller.call("computer.watch", "{\"on\":false}").contains("\"watching\":false"), "viewing can be stopped");
      check(controller.call("computer.watch", request).contains("\"error\""), "a consumed watch challenge cannot be reused");
    }
    controller.socket.sendClose(WebSocket.NORMAL_CLOSURE, "done").get(5, TimeUnit.SECONDS);
    c.socket.sendClose(WebSocket.NORMAL_CLOSURE, "done").get(5, TimeUnit.SECONDS);
    System.out.println(failures == 0 ? "All checks passed." : failures + " check(s) failed.");
    System.exit(failures == 0 ? 0 : 1);
  }
}
