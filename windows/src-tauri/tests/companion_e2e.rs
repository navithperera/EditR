//! End to end: a made-up phone pairs with the companion server over real TLS 1.3 and a WebSocket,
//! reads and suggests changes through the real engine, and is refused what it may not do; then a
//! second "computer" links to the first, reads its memories, and shares them with AIs through
//! the `com.editr.linked` pipe. A stand-in for the app's chats and AI permission requests checks
//! the phone's chat methods and fingerprint-signed answers. The Windows counterpart of scripts/companion-e2e.sh and
//! scripts/mac-link-e2e.sh. Everything lives in temporary folders, with made-up memories.
use editr_app::companion::identity::{Identity, fingerprint, pairing_number};
use editr_app::companion::phone::{Bridge, Reply};
use editr_app::companion::{Companion, Context, Notice, Options};
use futures_util::{SinkExt, StreamExt};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_rustls::client::TlsStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;

fn engine_path() -> PathBuf {
    if let Some(path) = std::env::var_os("EDITR_ENGINE") {
        return PathBuf::from(path);
    }
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    [
        here.join(r"..\..\rust\target\release\editr-engine.exe"),
        here.join(r"binaries\editr-engine-x86_64-pc-windows-msvc.exe"),
        here.join(r"..\..\rust\target\debug\editr-engine.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file())
    .expect("Build the engine first: cargo build --release -p editr-engine in rust/")
}

fn engine(path: &Path, args: &[&str], input: Option<&str>) -> Value {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    editr_app::engine::run(path, &args, input).unwrap_or_else(|e| panic!("{args:?}: {e}"))
}

/// The phone side: records the key the computer shows, and presents a made-up phone's key.
#[derive(Debug)]
struct Recorder(Arc<Mutex<String>>);

impl ServerCertVerifier for Recorder {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        *self.0.lock().unwrap() = fingerprint(end_entity);
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General("TLS 1.3 only".into()))
    }
    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        let algorithms = rustls::crypto::ring::default_provider().signature_verification_algorithms;
        rustls::crypto::verify_tls13_signature(message, cert, dss, &algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        rustls::crypto::ring::default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

struct PhoneKey {
    cert: CertificateDer<'static>,
    key: Vec<u8>,
    fingerprint: String,
}

fn phone_key() -> PhoneKey {
    let pair = rcgen::KeyPair::generate().unwrap();
    let mut params = rcgen::CertificateParams::new(Vec::<String>::new()).unwrap();
    params
        .distinguished_name
        .push(rcgen::DnType::CommonName, "EditR phone");
    let cert = params.self_signed(&pair).unwrap();
    PhoneKey {
        fingerprint: fingerprint(cert.der()),
        cert: cert.der().clone(),
        key: pair.serialize_der(),
    }
}

struct Phone {
    ws: WebSocketStream<TlsStream<TcpStream>>,
    next: u64,
    events: Vec<(String, Value)>,
    seen: String,
}

impl Phone {
    async fn connect(port: u16, key: &PhoneKey) -> Result<Phone, String> {
        let seen = Arc::new(Mutex::new(String::new()));
        let config = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Recorder(seen.clone())))
        .with_client_auth_cert(
            vec![key.cert.clone()],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.key.clone())),
        )
        .unwrap();
        let tcp = TcpStream::connect(("127.0.0.1", port))
            .await
            .map_err(|e| e.to_string())?;
        let tls = tokio_rustls::TlsConnector::from(Arc::new(config))
            .connect(ServerName::try_from("editr").unwrap(), tcp)
            .await
            .map_err(|e| e.to_string())?;
        let (ws, _) = tokio_tungstenite::client_async(format!("wss://127.0.0.1:{port}/"), tls)
            .await
            .map_err(|e| e.to_string())?;
        let seen = seen.lock().unwrap().clone();
        Ok(Phone {
            ws,
            next: 1,
            events: Vec::new(),
            seen,
        })
    }

    async fn send(&mut self, method: &str, params: Value) -> u64 {
        let id = self.next;
        self.next += 1;
        let body = json!({"id": id, "method": method, "params": params}).to_string();
        self.ws.send(Message::text(body)).await.unwrap();
        id
    }

    async fn reply(&mut self, id: u64) -> Result<Value, String> {
        loop {
            let message = tokio::time::timeout(Duration::from_secs(60), self.ws.next())
                .await
                .map_err(|_| "no reply".to_string())?;
            let Some(Ok(Message::Text(text))) = message else {
                return Err("closed".into());
            };
            let v: Value = serde_json::from_str(text.as_str()).unwrap();
            if let Some(event) = v["event"].as_str() {
                self.events.push((event.to_string(), v["data"].clone()));
                continue;
            }
            if v["id"] == json!(id) {
                return match v["error"].as_str() {
                    Some(e) => Err(e.to_string()),
                    None => Ok(v["result"].clone()),
                };
            }
        }
    }

    async fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.send(method, params).await;
        self.reply(id).await
    }
}

/// The server's notices, so the test can wait for a pairing request.
fn notify() -> (editr_app::companion::Notify, Arc<Mutex<Vec<Notice>>>) {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let sink = heard.clone();
    (Arc::new(move |n| sink.lock().unwrap().push(n)), heard)
}

/// The app's side, made up: one waiting request and one chat, recording what phones ask.
#[derive(Default)]
struct Stand {
    answered: Mutex<bool>,
    requests: Mutex<Vec<Value>>,
    posts: Mutex<Vec<Value>>,
    calls: Mutex<Vec<(String, Value)>>,
}

impl Bridge for Stand {
    fn computer(&self, method: &str, p: &Value, access: &str) -> Result<Value, String> {
        let mut answered = self.answered.lock().unwrap();
        if method == "computer.answer" {
            if p["id"] != "a" || *answered {
                return Err("Expired".into());
            }
            *answered = true;
        }
        let mut v = json!({"access":access});
        if !*answered && access == "control" {
            v["approval"] = json!({"picture":"private"});
        }
        Ok(v)
    }
    fn requests(&self) -> Vec<Value> {
        self.requests.lock().unwrap().clone()
    }
    fn chats(&self) -> Vec<Value> {
        let latest = self.posts.lock().unwrap().len();
        vec![
            json!({"id": "c1", "title": "Kettles", "council": false, "live": true, "onAir": false,
            "busy": false, "members": ["Claude"], "typing": [], "latest": latest}),
        ]
    }
    fn chat(&self, id: &str) -> Option<(Value, Vec<Value>)> {
        (id == "c1").then(|| (self.chats()[0].clone(), self.posts.lock().unwrap().clone()))
    }
    fn call(&self, method: &str, params: Value) -> Reply {
        self.calls
            .lock()
            .unwrap()
            .push((method.to_string(), params));
        if method == "requests.answer" {
            self.requests.lock().unwrap().clear();
        }
        Box::pin(async { Ok(json!({"posted": true})) })
    }
}

fn post(id: u64, sender: &str, message: &str) -> Value {
    json!({"id": id, "sender": sender, "message": message, "date": "2026-01-01T00:00:00Z", "kind": "ai"})
}

async fn waiting_number(companion: &Companion) -> String {
    for _ in 0..200 {
        if let Some(n) = companion.status()["pairing"]["waiting"]["number"].as_str() {
            return n.to_string();
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("nobody asked to pair");
}

#[test]
fn a_phone_pairs_reads_suggests_and_a_computer_links() {
    let root = tempfile::TempDir::new().unwrap();
    let support = root.path().join("support");
    let other = root.path().join("other");
    // The engine this test runs, and the one the server runs, see only the temporary folder.
    // SAFETY: this test binary has a single test, so nothing else reads the environment.
    unsafe { std::env::set_var("EDITR_SUPPORT_DIR", &support) };
    let engine_exe = engine_path();
    let vault = root.path().join("Vault");
    let init = engine(
        &engine_exe,
        &[
            "vault",
            "init",
            "--path",
            vault.to_str().unwrap(),
            "--name",
            "Made-up vault",
        ],
        None,
    );
    let vault_id = init["vault"]["id"]
        .as_str()
        .or(init["id"].as_str())
        .map(str::to_string)
        .unwrap_or_else(|| {
            engine(&engine_exe, &["config", "get"], None)["active_vault_id"]
                .as_str()
                .unwrap()
                .to_string()
        });
    let made = engine(
        &engine_exe,
        &[
            "atlas",
            "create",
            "--path",
            "knowledge/kettles.md",
            "--title",
            "Kettles",
            "--content-stdin",
        ],
        Some("Blue kettles boil quietly.\n"),
    );
    engine(
        &engine_exe,
        &[
            "proposals",
            "approve",
            "--id",
            made["proposal_id"].as_str().unwrap(),
        ],
        None,
    );

    let (heard, _notices) = notify();
    let server = Companion::new(Options {
        engine: engine_exe.clone(),
        support: support.clone(),
        name: "TEST-PC".into(),
        port: 0,
        advertise: false,
        notify: heard,
    });
    let (heard_b, _) = notify();
    let second = Companion::new(Options {
        engine: engine_exe.clone(),
        support: other.clone(),
        name: "OTHER-PC".into(),
        port: 0,
        advertise: false,
        notify: heard_b,
    });
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let result = runtime.block_on(async {
        server.sync(Context {
            vault_id: Some(vault_id.clone()),
            vault_name: Some("Made-up vault".into()),
            ..Context::default()
        });
        server.set_enabled(true);
        for _ in 0..200 {
            if server.port() != 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        let port = server.port();
        assert_ne!(port, 0, "the server didn't start: {}", server.status()["issue"]);
        let ours = server.identity().unwrap().fingerprint;

        // A phone nobody paired can't get in.
        let key = phone_key();
        let refused = match Phone::connect(port, &key).await {
            Err(_) => true,
            Ok(mut p) => p.call("hello", json!({})).await.is_err(),
        };
        assert!(refused, "an unpaired phone got in");

        // Pairing: a wrong code, then the right one and the matching number on both screens.
        let code = server.begin_pairing();
        let mut phone = Phone::connect(port, &key).await.unwrap();
        assert_eq!(phone.seen, ours);
        assert!(phone.call("notes.list", json!({})).await.unwrap_err().contains("isn't paired"));
        let wrong = if code == "11111111" { "22222222" } else { "11111111" };
        let missed = phone.call("pair", json!({"code": wrong, "answerKey": "AA=="})).await;
        assert!(missed.unwrap_err().contains("doesn't match"));
        let keyless = phone.call("pair", json!({"code": code, "answerKey": "AA=="})).await;
        assert!(keyless.unwrap_err().contains("answer key"));
        let (answer_key, signer) = answer_key();
        let id = phone
            .send("pair", json!({"code": code, "name": "Made-up Pixel", "model": "Pixel", "answerKey": answer_key}))
            .await;
        let number = waiting_number(&server).await;
        assert_eq!(number, pairing_number(&ours, &key.fingerprint));
        server.confirm_pairing().await.unwrap();
        let paired = phone.reply(id).await.unwrap();
        assert_eq!(paired["paired"], true);
        assert_eq!(paired["platform"], "windows");
        assert_eq!(paired["mac"], "TEST-PC");
        let device = paired["device"]["id"].as_str().unwrap().to_string();
        assert_eq!(paired["device"]["changes"], "suggest");
        let saved: Value = serde_json::from_slice(&std::fs::read(support.join(r"Companion\devices.json")).unwrap()).unwrap();
        assert_eq!(saved[0]["answerKey"], answer_key);

        // The phone follows the style and appearance. Home layout stays on the PC.
        let look = json!({"style": "retro", "appearance": "Midnight", "homeTiles": true});
        server.set_style(look.as_object().unwrap());

        // Reading, as the device.
        let hello = phone.call("hello", json!({"name": "Renamed Pixel"})).await.unwrap();
        assert_eq!(hello["protocol"], 1);
        assert_eq!(hello["style"]["style"], "retro");
        assert_eq!(hello["style"]["appearance"], "Midnight");
        assert!(hello["style"].get("homeTiles").is_none());
        assert_eq!(hello["vault"], "Made-up vault");
        assert!(hello["addresses"].as_array().is_some());
        assert_eq!(hello["platform"], "windows", "phones call this computer a PC");
        assert_eq!(server.status()["devices"][0]["name"], "Renamed Pixel");
        let snapshot = phone.call("snapshot", json!({})).await.unwrap();
        assert!(snapshot["notes"].as_array().unwrap().iter().any(|n| n["path"] == "knowledge/kettles.md"));
        let note = phone.call("notes.read", json!({"path": "knowledge/kettles.md"})).await.unwrap();
        assert!(note.to_string().contains("Blue kettles"));
        let batch = phone.call("notes.batch", json!({"paths": ["knowledge/kettles.md"]})).await.unwrap();
        assert_eq!(batch.as_array().unwrap().len(), 1);
        let found = phone.call("search", json!({"query": "kettles", "limit": 99})).await.unwrap();
        assert!(!found.as_array().unwrap().is_empty());
        phone.call("map", json!({})).await.unwrap();
        let atlas = phone.call("atlas", json!({})).await.unwrap();
        assert!(atlas.get("links").is_some() && atlas.get("sections").is_some());
        let home = phone.call("home", json!({})).await.unwrap();
        assert_eq!(home["notes"]["knowledge"], 1);

        // Suggesting: staged for review, and only the phone's own changes are listed.
        let added = phone.call("memory.add", json!({"claim": "Green kettles whistle.", "category": "knowledge"})).await.unwrap();
        assert!(added.get("applied").is_none());
        let mine = phone.call("proposals.list", json!({})).await.unwrap();
        assert!(!mine.as_array().unwrap().is_empty());
        assert!(mine.as_array().unwrap().iter().all(|p| p["source_ai"] == "phone"));
        assert!(phone.call("proposals.review", json!({"id": "x", "approve": true})).await.unwrap_err().contains("Approving from this phone is off"));
        assert!(phone.call("chat.read", json!({"chat": "c1"})).await.unwrap_err().contains("still starting"));

        // Chats and AI permission requests, through the app's side.
        let stand = Arc::new(Stand::default());
        *stand.requests.lock().unwrap() = vec![json!({"id": "r1", "app": "claude", "appName": "Claude Code",
            "tool": "Bash", "title": "Run a made-up command", "detail": "echo hi", "cwd": "C:\\made-up",
            "received": "2026-01-01T00:00:00Z", "deadline": "2026-01-01T00:01:00Z"})];
        *stand.posts.lock().unwrap() = vec![post(1, "You", "Hello"), post(2, "Claude", "Hi there")];
        server.set_bridge(stand.clone());
        let home = phone.call("home", json!({})).await.unwrap();
        assert_eq!((home["requests"].clone(), home["chats"].clone()), (json!(1), json!(1)));
        assert_eq!(phone.call("requests.list", json!({})).await.unwrap()[0]["id"], "r1");
        let chats = phone.call("chats.list", json!({})).await.unwrap();
        assert_eq!(chats[0]["title"], "Kettles");
        let read = phone.call("chat.read", json!({"chat": "c1", "after": 1})).await.unwrap();
        assert_eq!(read["posts"], json!([post(2, "Claude", "Hi there")]));
        assert!(phone.call("chat.read", json!({"chat": "gone"})).await.unwrap_err().contains("closed"));
        phone.call("chat.say", json!({"chat": "c1", "text": "Tell me about kettles"})).await.unwrap();
        // A new post reaches the phone as an event, once.
        stand.posts.lock().unwrap().push(post(3, "Claude", "They boil."));
        server.chats_changed();
        server.chats_changed();
        tokio::time::sleep(Duration::from_millis(400)).await;
        phone.call("hello", json!({})).await.unwrap();
        let heard: Vec<&Value> = phone.events.iter().filter(|(e, _)| e == "chat").map(|(_, d)| d).collect();
        assert_eq!(heard.len(), 1, "{heard:?}");
        assert_eq!(heard[0]["posts"], json!([post(3, "Claude", "They boil.")]));
        assert!(phone.events.iter().any(|(e, d)| e == "chats" && d[0]["latest"] == 3));
        // An answer counts only when signed with the phone's key over exactly what it says.
        let unsigned = phone.call("requests.answer", json!({"id": "r1", "allow": true, "signature": "AA=="})).await;
        assert!(unsigned.unwrap_err().contains("fingerprint"));
        let forged = sign(&signer, "editr-answer|r1|deny|");
        let swapped = phone.call("requests.answer", json!({"id": "r1", "allow": true, "signature": forged})).await;
        assert!(swapped.unwrap_err().contains("fingerprint"));
        let signature = sign(&signer, "editr-answer|r1|allow|");
        let answered = phone.call("requests.answer", json!({"id": "r1", "allow": true, "signature": signature})).await.unwrap();
        assert_eq!(answered["answered"], true);
        let again = phone.call("requests.answer", json!({"id": "r1", "allow": true, "signature": signature})).await;
        assert!(again.unwrap_err().contains("already answered"));
        let calls: Vec<String> = stand.calls.lock().unwrap().iter().map(|(m, _)| m.clone()).collect();
        assert_eq!(calls, ["chat.say", "requests.answer"]);
        assert!(phone.call("computer.state",json!({})).await.is_err());
        server.set_computer(&device,"watch".into());
        server.computer_changed();
        assert!(phone.call("computer.state",json!({})).await.unwrap()["approval"].is_null());
        assert!(phone.events.iter().any(|(e,v)| e=="computer" && v["access"]=="watch" && v["approval"].is_null()));
        phone.call("computer.stop",json!({})).await.unwrap();
        let signed=json!({"id":"a","answer":"once","signature":sign(&signer,"editr-computer|a|once")});
        for method in ["computer.mode","computer.pause","computer.resume","computer.say","computer.answer"]{
            assert!(phone.call(method,signed.clone()).await.is_err());
        }
        server.set_computer(&device,"control".into());
        assert_eq!(phone.call("computer.state",json!({})).await.unwrap()["approval"]["picture"],"private");
        for method in ["computer.mode","computer.pause","computer.resume","computer.say"]{
            phone.call(method,json!({"chat":"c1","mode":"direct","text":"wait","spoken":true})).await.unwrap();
        }
        for bad in [json!({"id":"a","answer":"once"}),json!({"id":"a","answer":"deny","signature":signed["signature"]}),
            json!({"id":"old","answer":"once","signature":sign(&signer,"editr-computer|old|once")})]{
            assert!(phone.call("computer.answer",bad).await.is_err());
        }
        phone.call("computer.answer",signed.clone()).await.unwrap();
        assert!(phone.call("computer.answer",signed.clone()).await.is_err());
        // The owner limits the phone: it reads chats only, and requests are off.
        server.set_modes(&device, Some("read".into()), Some("off".into()));
        assert!(phone.call("chat.say", json!({"chat": "c1", "text": "hi"})).await.unwrap_err().contains("can read chats but not post"));
        assert!(phone.call("chat.new", json!({})).await.unwrap_err().contains("can't start chats"));
        assert_eq!(phone.call("requests.list", json!({})).await.unwrap(), json!([]));
        assert!(phone.call("requests.explain", json!({"id": "r1"})).await.is_err());
        assert!(phone.events.iter().any(|(e, d)| e == "device" && d["chat"] == "read" && d["requests"] == "off"));
        server.set_modes(&device, Some("post".into()), Some("answer".into()));
        assert!(phone.call("computer.state",json!({})).await.is_err());
        assert!(phone.call("computer.answer",signed).await.is_err());
        assert!(phone.call("teleport", json!({})).await.unwrap_err().contains("doesn't know"));

        // Full access applies a phone's change at once; the phone hears its new settings.
        server.update(&device, Some("full".into()), Some(true));
        let applied = phone.call("memory.add", json!({"claim": "Red kettles rust.", "category": "knowledge"})).await.unwrap();
        assert_eq!(applied["applied"], 1);
        assert!(phone.events.iter().any(|(e, d)| e == "device" && d["changes"] == "full"));
        server.set_level(device.clone(), "normal".into()).await.unwrap();
        let level = engine(&engine_exe, &["config", "get"], None)["clients"][format!("device:{device}")].clone();
        assert_eq!(level, "normal");

        // Read-only access refuses changes.
        server.update(&device, Some("read".into()), None);
        assert!(phone.call("memory.add", json!({"claim": "x"})).await.unwrap_err().contains("read memories only"));

        // Another computer pairs with this one, as a computer: it reads, and changes nothing.
        let code = server.begin_pairing();
        let host = format!("127.0.0.1:{port}");
        let pairing = second.link_pair(host, None, code);
        let confirm = async {
            let number = waiting_number(&server).await;
            let theirs = second.identity().unwrap().fingerprint;
            assert_eq!(number, pairing_number(&ours, &theirs));
            assert_eq!(second.links_status()["number"], number);
            server.confirm_pairing().await.unwrap();
        };
        let (link, ()) = tokio::join!(pairing, confirm);
        let link = link.unwrap();
        assert_eq!(link.name, "TEST-PC");
        assert_eq!(link.fingerprint, ours);
        let computer = server.status()["devices"].as_array().unwrap().iter().find(|d| d["kind"] == "mac").cloned().unwrap();
        assert_eq!(computer["changes"], "read");
        assert_eq!(computer["chat"], "off");
        let notes = second.link_notes(link.id.clone(), None).await.unwrap();
        assert!(notes.iter().any(|n| n["path"] == "knowledge/kettles.md" && n["raw"].as_str().unwrap().contains("Blue kettles")));
        let refused = second.link_call(link.id.clone(), "memory.add".into(), json!({"claim": "x"})).await;
        assert!(refused.unwrap_err().contains("read memories only"));

        // AIs on the second computer read the first through the pipe while it's shared.
        second.link_share(Some(&link.id), None);
        let pipe = editr_app::companion::links::PIPE;
        let start = json!({"action": "start", "method": "search", "params": {"query": "kettles"}, "level": "personal"});
        let started: Value = tokio::task::spawn_blocking(move || {
            let reply = editr_channel::request(pipe, start.to_string().as_bytes(), Duration::from_secs(5)).unwrap().unwrap();
            serde_json::from_slice(&reply).unwrap()
        })
        .await
        .unwrap();
        assert_eq!(started["device"], "TEST-PC");
        let ticket = started["ticket"].as_str().unwrap().to_string();
        let mut answer = Value::Null;
        for _ in 0..200 {
            let poll = json!({"action": "poll", "ticket": ticket}).to_string();
            let reply: Value = tokio::task::spawn_blocking(move || {
                serde_json::from_slice(&editr_channel::request(pipe, poll.as_bytes(), Duration::from_secs(5)).unwrap().unwrap()).unwrap()
            })
            .await
            .unwrap();
            if reply["pending"] != true {
                answer = reply;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(answer["result"].as_array().is_some_and(|r| !r.is_empty()), "{answer}");
        second.link_share(None, None);
        second.link_forget(&link.id);
        assert!(second.links_status()["links"].as_array().unwrap().is_empty());

        // Removing the phone tells it and closes its connection.
        server.remove(device.clone()).await.unwrap();
        let mut revoked = phone.events.iter().any(|(e, _)| e == "revoked");
        while !revoked {
            match tokio::time::timeout(Duration::from_secs(5), phone.ws.next()).await {
                Ok(Some(Ok(Message::Text(t)))) => revoked = t.as_str().contains("revoked"),
                _ => break,
            }
        }
        assert!(revoked);
        server.end_pairing();
        // Once pairing is closed and the phone is forgotten, its key is refused again.
        let back = match Phone::connect(port, &key).await {
            Err(_) => true,
            Ok(mut p) => p.call("hello", json!({})).await.is_err(),
        };
        assert!(back);
        server.set_enabled(false);
        Ok::<(), String>(())
    });
    drop(server);
    drop(second);
    Identity::delete(&support);
    Identity::delete(&other);
    result.unwrap();
}

/// A made-up answer key, as the phone keeps it: the public point (base64) and the signing pair.
fn answer_key() -> (String, ring::signature::EcdsaKeyPair) {
    use base64::Engine;
    use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
    let pair =
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng).unwrap();
    let public = base64::engine::general_purpose::STANDARD.encode(pair.public_key().as_ref());
    (public, pair)
}

/// Sign as the phone does after a fingerprint or face check.
fn sign(pair: &ring::signature::EcdsaKeyPair, message: &str) -> String {
    use base64::Engine;
    let rng = ring::rand::SystemRandom::new();
    let signature = pair.sign(&rng, message.as_bytes()).unwrap();
    base64::engine::general_purpose::STANDARD.encode(signature.as_ref())
}
