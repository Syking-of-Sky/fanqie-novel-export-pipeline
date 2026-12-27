//! Local single-chapter client for Fanqie's current app protocol.
//!
//! The public project this helper is integrated into previously called the
//! retired `reader/batch_full` endpoint. This binary registers an anonymous
//! device, exchanges its content key, signs requests with the current scheme,
//! and fetches one chapter at a time through `reader/full/v`.
//!
//! Reference implementation: MoYiC6/fanqie-desktop (MIT), `appsign.rs`,
//! `crypto.rs`, and the registration flow in `appapi.rs`.

mod appsign;
mod crypto;
mod util;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const AID: &str = "1967";
const APP_BASE: &str = "https://reading.snssdk.com/reading";
const REGISTER_URL: &str = "https://log5-applog-lq.fqnovel.com/service/2/device_register/";
const CONTENT_BASE: &str = "https://api5-normal-sinfonlinea.fqnovel.com/reading";
const V2_VERSION_NAME: &str = "6.1.7.32";
const V2_VERSION_CODE: &str = "61732";
const V2_CHANNEL: &str = "xiaomi_1967_64";
const V2_BRAND: &str = "Xiaomi";
const V2_MODEL: &str = "23127PN0CC";
const V2_OS_VERSION: &str = "14";
const V2_OS_API: u32 = 34;
const V2_UA: &str = "com.dragon.read/61732 (Linux; U; Android 14; zh_CN; 23127PN0CC; Build/UKQ1.230804.001; Cronet/TTNetVersion:8d40f833 2026-03-03 QuicVersion:21ac1950 2025-11-18)";
const HTTP_TIMEOUT: Duration = Duration::from_secs(35);

#[derive(Clone, Serialize, Deserialize, Default)]
struct Device {
    #[serde(default)]
    device_id: String,
    #[serde(default)]
    install_id: String,
    #[serde(default)]
    device_type: String,
    #[serde(default)]
    device_brand: String,
    #[serde(default)]
    cdid: String,
    #[serde(default)]
    openudid: String,
}

#[derive(Clone, Serialize, Deserialize, Default)]
struct DeviceCache {
    #[serde(default)]
    device: Device,
    #[serde(default)]
    key: String,
    #[serde(default)]
    key_version: Value,
    #[serde(default)]
    updated_at: u64,
    #[serde(default)]
    registrations_today: u32,
    #[serde(default)]
    registration_day: String,
}

#[derive(Debug)]
enum ChapterFailure {
    DeviceRejected(String),
    KeyRejected(String),
    MissingContent(String),
    Other(String),
}

impl ChapterFailure {
    fn message(&self) -> &str {
        match self {
            Self::DeviceRejected(m)
            | Self::KeyRejected(m)
            | Self::MissingContent(m)
            | Self::Other(m) => m,
        }
    }
}

#[derive(Debug, Serialize)]
struct Chapter {
    #[serde(rename = "chapterName")]
    chapter_name: String,
    #[serde(rename = "rawContent")]
    raw_content: String,
    #[serde(rename = "txtContent")]
    txt_content: String,
    #[serde(rename = "wordCount")]
    word_count: usize,
    #[serde(rename = "isFree")]
    is_free: bool,
}

#[derive(Debug, Serialize)]
struct FetchOutput {
    ok: bool,
    chapters: BTreeMap<String, Chapter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

struct Args {
    state: PathBuf,
    book: String,
    ids: Vec<String>,
    interval_ms: u64,
    max_new_devices: u32,
}

fn parse_args() -> Result<Args, String> {
    let mut it = env::args().skip(1);
    let command = it.next().ok_or_else(|| "usage: fanqie-chapters fetch --state FILE --book ID --ids ID,ID [--interval-ms N] [--max-new-devices N]".to_string())?;
    if command != "fetch" {
        return Err("unsupported command".to_string());
    }
    let mut state = None;
    let mut book = None;
    let mut ids = None;
    let mut interval_ms = 1300u64;
    let mut max_new_devices = 3u32;
    while let Some(arg) = it.next() {
        let value = it.next().ok_or_else(|| format!("missing value for {arg}"))?;
        match arg.as_str() {
            "--state" => state = Some(PathBuf::from(value)),
            "--book" => book = Some(value),
            "--ids" => ids = Some(value.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect::<Vec<_>>()),
            "--interval-ms" => interval_ms = value.parse().map_err(|_| "invalid --interval-ms".to_string())?,
            "--max-new-devices" => max_new_devices = value.parse().map_err(|_| "invalid --max-new-devices".to_string())?,
            _ => return Err(format!("unknown argument: {arg}")),
        }
    }
    let state = state.ok_or_else(|| "--state is required".to_string())?;
    let book = book.ok_or_else(|| "--book is required".to_string())?;
    let ids: Vec<String> = ids.ok_or_else(|| "--ids is required".to_string())?;
    if ids.is_empty() {
        return Err("--ids must contain at least one chapter id".to_string());
    }
    if ids.len() > 30 {
        return Err("at most 30 chapters per invocation".to_string());
    }
    if !ids.iter().all(|s| s.chars().all(|c| c.is_ascii_digit()) && !s.is_empty()) {
        return Err("chapter ids must be numeric".to_string());
    }
    if !book.chars().all(|c| c.is_ascii_digit()) || book.is_empty() {
        return Err("book id must be numeric".to_string());
    }
    Ok(Args { state, book, ids, interval_ms, max_new_devices })
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn day_string() -> String {
    let secs = now_ms() / 1000;
    format!("{}", secs / 86400)
}

fn rand_hex(k: usize) -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    (0..k).map(|_| char::from(b"0123456789abcdef"[rng.gen_range(0..16)])).collect()
}

fn uuid_v4() -> String {
    use rand::Rng;
    let mut b: [u8; 16] = rand::thread_rng().gen();
    b[6] = (b[6] & 0x0F) | 0x40;
    b[8] = (b[8] & 0x3F) | 0x80;
    let h = hex::encode(b);
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

fn build_register_body(cdid: &str, openudid: &str, req_id: &str) -> Value {
    let gen_time = now_ms();
    let oaid = uuid_v4();
    json!({
        "magic_tag": "ss_app_log",
        "header": {
            "display_name": "番茄免费小说", "update_version_code": 61732, "manifest_version_code": 61732,
            "app_version_minor": V2_VERSION_NAME, "aid": 1967, "channel": V2_CHANNEL,
            "package": "com.dragon.read", "app_version": V2_VERSION_NAME, "version_code": 61732,
            "os": "Android", "os_version": V2_OS_VERSION, "os_api": V2_OS_API,
            "device_model": V2_MODEL, "device_brand": V2_BRAND, "device_manufacturer": V2_BRAND,
            "cpu_abi": "arm64-v8a", "language": "zh", "timezone": 8, "access": "wifi", "region": "CN",
            "tz_name": "Asia/Shanghai", "tz_offset": 28800,
            "cdid": cdid, "openudid": openudid, "clientudid": uuid_v4(),
            "ipv6_list": [], "sim_serial_number": [],
            "oaid": {
                "req_id": oaid, "hw_id_version_code": "0", "take_ms": "6", "is_track_limited": "false",
                "query_times": "1", "id": oaid, "time": (gen_time - 200).to_string(),
            },
            "oaid_may_support": true, "req_id": req_id, "device_platform": "android",
            "guest_mode": 0, "is_system_app": 0, "sdk_flavor": "china", "device_id": "0", "install_id": "0",
        },
        "_gen_time": gen_time,
    })
}

fn content_pairs(device: &Device, extra: &[(&str, String)]) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = [
        ("iid", device.install_id.as_str()),
        ("device_id", &device.device_id),
        ("ac", "wifi"),
        ("channel", V2_CHANNEL),
        ("aid", AID),
        ("app_name", "novelapp"),
        ("cdid", &device.cdid),
        ("version_code", V2_VERSION_CODE),
        ("version_name", V2_VERSION_NAME),
        ("device_platform", "android"),
        ("os", "android"),
        ("ssmix", "a"),
        ("device_type", V2_MODEL),
        ("device_brand", V2_BRAND),
        ("language", "zh"),
        ("os_api", "34"),
        ("os_version", V2_OS_VERSION),
        ("manifest_version_code", V2_VERSION_CODE),
        ("resolution", "1200*2670"),
        ("dpi", "460"),
        ("update_version_code", V2_VERSION_CODE),
        ("host_abi", "arm64-v8a"),
        ("dragon_device_type", "phone"),
        ("pv_player", V2_VERSION_CODE),
        ("compliance_status", "0"),
        ("need_personal_recommend", "1"),
        ("player_so_load", "1"),
        ("is_android_pad_screen", "0"),
        ("openudid", &device.openudid),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    pairs.extend(extra.iter().map(|(k, v)| (k.to_string(), v.clone())));
    pairs
}

fn http_client() -> Result<reqwest::blocking::Client, String> {
    // Signatures cover the exact query and body. Do not let reqwest add or
    // transparently decode compression on these signed app-protocol requests.
    reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(HTTP_TIMEOUT)
        .build()
        .map_err(|e| format!("HTTP client init failed: {e}"))
}

fn decode_http_body(response: reqwest::blocking::Response) -> Result<(u16, Vec<u8>), String> {
    let status = response.status().as_u16();
    let gzip_header = response
        .headers()
        .get("content-encoding")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_ascii_lowercase().contains("gzip"))
        .unwrap_or(false);
    let bytes = response.bytes().map_err(|e| format!("read response failed: {e}"))?.to_vec();
    if gzip_header || bytes.starts_with(&[0x1f, 0x8b]) {
        let mut decoder = flate2::read::GzDecoder::new(&bytes[..]);
        let mut out = Vec::new();
        decoder.read_to_end(&mut out).map_err(|e| format!("gzip response decode failed: {e}"))?;
        Ok((status, out))
    } else {
        Ok((status, bytes))
    }
}

fn read_json(bytes: &[u8], context: &str) -> Result<Value, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("{context}: invalid JSON ({e})"))
}

fn register_device(client: &reqwest::blocking::Client) -> Result<Device, String> {
    let (cdid, openudid, req_id) = (uuid_v4(), rand_hex(16), uuid_v4());
    let body = build_register_body(&cdid, &openudid, &req_id);
    let plain = serde_json::to_vec(&body).map_err(|e| e.to_string())?;
    let encrypted = crypto::tt_encrypt(&plain)?;
    let stub = crypto::md5_hex(&encrypted).to_uppercase();
    let url = format!("{REGISTER_URL}?req_id={req_id}&tt_data=a");
    let response = client
        .post(&url)
        .header("User-Agent", V2_UA)
        .header("Content-Type", "application/octet-stream;tt-data=a")
        .header("log-encode-type", "gzip")
        .header("sdk-version", "2")
        .header("passport-sdk-version", "5051452")
        .header("x-vc-bdturing-sdk-version", "4.0.3.cn")
        .header("x-ss-dp", AID)
        .header("X-SS-STUB", stub)
        .body(encrypted)
        .send()
        .map_err(|e| format!("device registration request failed: {e}"))?;
    let (status, bytes) = decode_http_body(response)?;
    if status != 200 {
        return Err(format!("device registration returned HTTP {status}"));
    }
    let payload = read_json(&bytes, "device registration")?;
    let device_id = payload.get("device_id_str").and_then(Value::as_str).unwrap_or("").to_string();
    let install_id = payload.get("install_id_str").and_then(Value::as_str).unwrap_or("").to_string();
    if device_id.is_empty() || install_id.is_empty() {
        let code = payload.get("code").map(Value::to_string).unwrap_or_else(|| "?".to_string());
        let msg = payload.get("message").and_then(Value::as_str).unwrap_or("").chars().take(80).collect::<String>();
        return Err(format!("device registration missing ids (code={code}, message={msg})"));
    }
    Ok(Device {
        device_id,
        install_id,
        device_type: V2_MODEL.to_string(),
        device_brand: V2_BRAND.to_string(),
        cdid,
        openudid,
    })
}

fn send_signed(
    client: &reqwest::blocking::Client,
    base: &str,
    path: &str,
    device: &Device,
    extra: &[(&str, String)],
    body: Option<Vec<u8>>,
) -> Result<(u16, Vec<u8>), String> {
    let pairs = content_pairs(device, extra);
    let signed = appsign::sign(&pairs, &device.device_id, V2_VERSION_NAME, body.as_deref());
    let url = format!("{base}{path}?{}", signed.query);
    let now = now_ms();
    let reading_request = format!("{now}-{}", (now % 2_000_000_000));
    let cookie = format!("store-region=; store-region-src=; install_id={}; ttreq=", device.install_id);
    let mut request = if body.is_some() { client.post(&url) } else { client.get(&url) };
    request = request
        .header("User-Agent", V2_UA)
        .header("x-ss-dp", AID)
        .header("lc", "101")
        .header("Cookie", cookie)
        .header("x-reading-request", reading_request);
    for (k, v) in &signed.headers {
        request = request.header(k.as_str(), v.as_str());
    }
    if let Some(body) = body {
        request = request.body(body);
    }
    let response = request.send().map_err(|e| format!("request failed: {e}"))?;
    decode_http_body(response)
}

fn register_key(client: &reqwest::blocking::Client, state: &mut DeviceCache) -> Result<(), String> {
    let device = state.device.clone();
    let device_id: u64 = device.device_id.parse().map_err(|_| "registered device id is not numeric".to_string())?;
    let iv = rand_hex(16).into_bytes();
    let mut plain = device_id.to_le_bytes().to_vec();
    plain.extend_from_slice(&0u64.to_le_bytes());
    let mut content = iv.clone();
    content.extend(crypto::aes_cbc_encrypt(&crypto::SHARED_KEY, &iv, &plain)?);
    let body = serde_json::to_vec(&json!({ "content": crypto::base64_encode(&content), "keyver": 0 }))
        .map_err(|e| e.to_string())?;
    let (status, bytes) = send_signed(client, APP_BASE, "/crypt/registerkey", &device, &[], Some(body))?;
    if status != 200 {
        return Err(format!("content key registration returned HTTP {status}"));
    }
    if bytes.is_empty() {
        return Err("content key registration returned an empty response".to_string());
    }
    let payload = read_json(&bytes, "content key registration")?;
    let data = payload.get("data").unwrap_or(&Value::Null);
    let key_text = data.get("key").and_then(Value::as_str).unwrap_or("");
    if key_text.is_empty() {
        let code = payload.get("code").map(Value::to_string).unwrap_or_else(|| "?".to_string());
        let msg = payload.get("message").and_then(Value::as_str).unwrap_or("").chars().take(80).collect::<String>();
        return Err(format!("content key registration rejected (code={code}, message={msg})"));
    }
    let raw = crypto::base64_decode(key_text)?;
    if raw.len() < 32 || raw.len() % 16 != 0 {
        return Err("content key registration returned an unexpected encrypted key length".to_string());
    }
    let key = crypto::aes_cbc_decrypt(&crypto::SHARED_KEY, &raw[..16], &raw[16..])?;
    if key.len() != 16 {
        return Err(format!("content key has unexpected length {}", key.len()));
    }
    state.key = hex::encode(key);
    state.key_version = data.get("keyver").cloned().unwrap_or(Value::Null);
    state.updated_at = now_ms() / 1000;
    Ok(())
}

fn load_state(path: &PathBuf) -> DeviceCache {
    let Ok(text) = fs::read_to_string(path) else { return DeviceCache::default() };
    let Ok(mut state) = serde_json::from_str::<DeviceCache>(&text) else { return DeviceCache::default() };
    // Old-profile devices or incomplete states must not be reused with the new signer.
    if state.device.device_id.is_empty() || state.device.install_id.is_empty() || state.device.cdid.is_empty() || state.device.openudid.is_empty() {
        state.device = Device::default();
    }
    if state.key.is_empty() {
        state.key_version = Value::Null;
    }
    if state.registration_day != day_string() {
        state.registration_day = day_string();
        state.registrations_today = 0;
    }
    state
}

fn save_state(path: &PathBuf, state: &mut DeviceCache) -> Result<(), String> {
    state.updated_at = now_ms() / 1000;
    state.registration_day = day_string();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create state directory failed: {e}"))?;
    }
    let temp = path.with_extension("json.tmp");
    let text = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temp).map_err(|e| format!("open state temp failed: {e}"))?;
    file.write_all(&text).map_err(|e| format!("write state failed: {e}"))?;
    file.sync_all().ok();
    fs::rename(&temp, path).map_err(|e| format!("replace state failed: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn ensure_ready(
    client: &reqwest::blocking::Client,
    state: &mut DeviceCache,
    state_path: &PathBuf,
) -> Result<(), String> {
    if state.device.device_id.is_empty() {
        eprintln!("registering a new anonymous chapter device");
        state.device = register_device(client)?;
        state.key.clear();
        state.registrations_today = state.registrations_today.saturating_add(1);
        save_state(state_path, state)?;
    }
    if state.key.is_empty() || hex::decode(&state.key).map(|k| k.len() != 16).unwrap_or(true) {
        eprintln!("registering content key for the anonymous device");
        register_key(client, state)?;
        save_state(state_path, state)?;
    }
    Ok(())
}

fn new_device(
    client: &reqwest::blocking::Client,
    state: &mut DeviceCache,
    state_path: &PathBuf,
) -> Result<(), String> {
    eprintln!("chapter device was rejected; registering a fresh anonymous device");
    state.device = register_device(client)?;
    state.key.clear();
    state.key_version = Value::Null;
    state.registrations_today = state.registrations_today.saturating_add(1);
    save_state(state_path, state)?;
    register_key(client, state)?;
    save_state(state_path, state)?;
    Ok(())
}

fn strip_html_for_count(value: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in value.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => { in_tag = false; out.push('\n'); }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn fetch_one(
    client: &reqwest::blocking::Client,
    state: &DeviceCache,
    book: &str,
    item_id: &str,
) -> Result<Chapter, ChapterFailure> {
    let extra = [("book_id", book.to_string()), ("item_id", item_id.to_string())];
    let (status, bytes) = send_signed(client, CONTENT_BASE, "/reader/full/v", &state.device, &extra, None)
        .map_err(ChapterFailure::Other)?;
    if status != 200 {
        return Err(ChapterFailure::Other(format!("chapter request returned HTTP {status}")));
    }
    if bytes.is_empty() {
        return Err(ChapterFailure::DeviceRejected("chapter API returned an empty response".to_string()));
    }
    let payload = read_json(&bytes, "chapter response").map_err(ChapterFailure::Other)?;
    let code = payload.get("code").and_then(Value::as_i64).unwrap_or(-1);
    if code != 0 {
        let message = payload.get("message").and_then(Value::as_str).unwrap_or("");
        if code == 110 {
            return Err(ChapterFailure::DeviceRejected(format!("chapter device rejected (code 110, message={message})")));
        }
        return Err(ChapterFailure::Other(format!("chapter request rejected (code={code}, message={message})")));
    }
    let data = payload.get("data").ok_or_else(|| ChapterFailure::MissingContent("chapter response has no data".to_string()))?;
    if !data.is_object() {
        return Err(ChapterFailure::MissingContent("chapter data is not an object".to_string()));
    }
    let content = data.get("content").and_then(Value::as_str).unwrap_or("");
    if content.is_empty() {
        return Err(ChapterFailure::MissingContent("chapter response has no content (possibly unavailable for this account)".to_string()));
    }
    if content == "Invalid" {
        return Err(ChapterFailure::KeyRejected("chapter content key is no longer valid".to_string()));
    }
    let raw = crypto::base64_decode(content).map_err(|e| ChapterFailure::Other(format!("chapter content decode failed: {e}")))?;
    if raw.len() < 32 || raw.len() % 16 != 0 {
        return Err(ChapterFailure::Other("chapter content has an unexpected encrypted length".to_string()));
    }
    let key = hex::decode(&state.key).map_err(|_| ChapterFailure::KeyRejected("cached content key is invalid".to_string()))?;
    let mut plain = crypto::aes_cbc_decrypt(&key, &raw[..16], &raw[16..])
        .map_err(|e| ChapterFailure::KeyRejected(format!("chapter decryption failed: {e}")))?;
    if plain.starts_with(&[0x1f, 0x8b]) {
        let mut decoder = flate2::read::GzDecoder::new(&plain[..]);
        let mut decompressed = Vec::new();
        decoder.read_to_end(&mut decompressed)
            .map_err(|_| ChapterFailure::KeyRejected("chapter content is not readable with the current key".to_string()))?;
        plain = decompressed;
    }
    let raw_content = String::from_utf8(plain)
        .map_err(|_| ChapterFailure::KeyRejected("chapter content is not valid UTF-8 (key may have expired)".to_string()))?;
    let title = data.get("title").and_then(Value::as_str).unwrap_or("").to_string();
    let txt_content = strip_html_for_count(&raw_content);
    let word_count = txt_content.chars().filter(|c| !c.is_whitespace()).count();
    Ok(Chapter {
        chapter_name: title,
        raw_content,
        txt_content,
        word_count,
        is_free: true,
    })
}

fn run(args: &Args) -> Result<FetchOutput, FetchOutput> {
    let client = match http_client() {
        Ok(c) => c,
        Err(e) => return Err(FetchOutput { ok: false, chapters: BTreeMap::new(), error: Some(e) }),
    };
    let mut state = load_state(&args.state);
    if let Err(e) = ensure_ready(&client, &mut state, &args.state) {
        return Err(FetchOutput { ok: false, chapters: BTreeMap::new(), error: Some(e) });
    }
    let mut chapters = BTreeMap::new();
    let mut last_request: Option<Instant> = None;
    let mut new_devices_used = 0u32;
    let mut last_error: Option<String> = None;

    for item_id in &args.ids {
        if let Some(prev) = last_request {
            let elapsed = prev.elapsed();
            let interval = Duration::from_millis(args.interval_ms);
            if elapsed < interval {
                thread::sleep(interval - elapsed);
            }
        }
        let mut attempt = 0;
        loop {
            attempt += 1;
            last_request = Some(Instant::now());
            match fetch_one(&client, &state, &args.book, item_id) {
                Ok(chapter) => {
                    chapters.insert(item_id.clone(), chapter);
                    last_error = None;
                    new_devices_used = 0;
                    break;
                }
                Err(ChapterFailure::DeviceRejected(message)) => {
                    last_error = Some(message.clone());
                    if new_devices_used >= args.max_new_devices {
                        eprintln!("{message}; device replacement limit reached");
                        break;
                    }
                    eprintln!("{message}; trying a fresh anonymous device");
                    thread::sleep(Duration::from_millis(1200));
                    if let Err(e) = new_device(&client, &mut state, &args.state) {
                        last_error = Some(e);
                        break;
                    }
                    new_devices_used += 1;
                    if attempt >= 4 {
                        break;
                    }
                }
                Err(ChapterFailure::KeyRejected(message)) => {
                    last_error = Some(message.clone());
                    if attempt == 1 {
                        eprintln!("{message}; refreshing content key");
                        if let Err(e) = register_key(&client, &mut state) {
                            last_error = Some(e);
                            break;
                        }
                        if let Err(e) = save_state(&args.state, &mut state) {
                            last_error = Some(e);
                            break;
                        }
                    } else if new_devices_used < args.max_new_devices {
                        eprintln!("{message}; key refresh did not help, trying a fresh anonymous device");
                        if let Err(e) = new_device(&client, &mut state, &args.state) {
                            last_error = Some(e);
                            break;
                        }
                        new_devices_used += 1;
                        attempt = 0;
                    } else {
                        break;
                    }
                }
                Err(ChapterFailure::MissingContent(message)) | Err(ChapterFailure::Other(message)) => {
                    last_error = Some(message);
                    break;
                }
            }
        }
        if let Some(error) = &last_error {
            eprintln!("chapter {item_id}: {error}");
            // Do not hammer the service after an unrecoverable device failure.
            if error.contains("code 110") || error.contains("empty response") || error.contains("replacement limit") {
                break;
            }
        }
    }
    let ok = chapters.len() == args.ids.len() && last_error.is_none();
    let output = FetchOutput { ok, chapters, error: last_error };
    if output.ok { Ok(output) } else { Err(output) }
}

fn main() {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            let out = FetchOutput { ok: false, chapters: BTreeMap::new(), error: Some(e) };
            println!("{}", serde_json::to_string(&out).unwrap_or_else(|_| "{\"ok\":false,\"chapters\":{}}".to_string()));
            std::process::exit(2);
        }
    };
    match run(&args) {
        Ok(out) => {
            println!("{}", serde_json::to_string(&out).unwrap_or_else(|_| "{\"ok\":false,\"chapters\":{}}".to_string()));
        }
        Err(out) => {
            println!("{}", serde_json::to_string(&out).unwrap_or_else(|_| "{\"ok\":false,\"chapters\":{}}".to_string()));
            std::process::exit(1);
        }
    }
}
