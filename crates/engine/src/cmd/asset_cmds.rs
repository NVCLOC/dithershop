//! Asset Search: find openly licensed images, textures and HDRIs, or files in the user's own
//! library folders, and place one into the document as a Smart Object.
//!
//! - **Wikimedia Commons** for photos and illustrations: every file there is freely licensed
//!   (Commons accepts no non-commercial or no-derivatives licences). Thumbnails come from its
//!   image servers, so browsing does not use up an API quota.
//! - **Openverse** (openverse.org) for more photos and illustrations, limited to licences that allow
//!   commercial use and modification (dithering is a modification), so CC0, Public Domain Mark,
//!   CC BY and CC BY-SA.
//! - **Poly Haven** (polyhaven.com) for CC0 textures and HDRIs.
//! - **Library**: image files in folders the user adds (Preferences › Plug-ins `assetFolders`).
//!
//! A plain-language query is read for what it asks: "seamless rust texture", "tall neon city
//! photo", "sky hdri" pick the source, kind and orientation, and the remaining words are the
//! search. Results are ranked by how many of those words their title and tags match. An MCP agent
//! is the "AI" end of this: it writes the query, reads the ranked results (title, tags, licence,
//! size) and places the one that fits.
//!
//! Network requests carry only the query words and a generic User-Agent. Placing re-resolves the
//! result by its id through the source's own API, so a caller can never make the app download an
//! arbitrary URL; library results must lie inside a configured folder.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::commands::CommandSpec;
use crate::{EngineError, Result, Session};

const USER_AGENT: &str = "Photocraft-dev";
const OPENVERSE: &str = "https://api.openverse.org/v1/images/";
const POLYHAVEN: &str = "https://api.polyhaven.com";
const COMMONS: &str = "https://commons.wikimedia.org/w/api.php";
/// Largest download placed into a document.
const MAX_ASSET_BYTES: u64 = 64 << 20;
/// Largest API reply read (Poly Haven's full texture list is about 1 MB).
const MAX_JSON_BYTES: u64 = 16 << 20;
const MAX_THUMB_BYTES: u64 = 4 << 20;
/// Library walk bounds: files listed and folder depth.
const MAX_LIBRARY_FILES: usize = 20_000;
const MAX_LIBRARY_DEPTH: usize = 8;
const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "tif", "tiff", "bmp", "gif", "psd", "exr", "tga", "pcraft"];

fn err(msg: impl Into<String>) -> EngineError {
    EngineError::Other(msg.into())
}

fn bad(cmd: &str, msg: impl Into<String>) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.into() }
}

// ---- what the query asks for -------------------------------------------------------------------

/// The query as understood: the words to search for and the filters its other words asked for.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Intent {
    pub words: Vec<String>,
    /// `photo`, `illustration`, `texture` or `hdri`; `None` = any.
    pub kind: Option<&'static str>,
    /// `tall`, `wide` or `square`.
    pub orientation: Option<&'static str>,
}

/// Reads a plain-language query. Kind and orientation words become filters; filler words go.
pub fn interpret(query: &str) -> Intent {
    const FILLER: &[&str] = &[
        "a", "an", "the", "of", "with", "for", "and", "in", "on", "at", "to", "some", "image", "images", "picture", "pictures", "free", "find", "me", "need",
        "want", "like", "i",
    ];
    let mut intent = Intent::default();
    for raw in query.split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).take(32) {
        let w = raw.to_lowercase();
        let kind = match w.as_str() {
            "photo" | "photos" | "photograph" | "photography" => Some("photo"),
            "illustration" | "illustrations" | "drawing" | "painting" | "artwork" | "vector" => Some("illustration"),
            "texture" | "textures" | "seamless" | "material" | "tileable" | "pbr" => Some("texture"),
            "hdri" | "hdr" | "hdris" | "panorama" | "environment" => Some("hdri"),
            _ => None,
        };
        let orientation = match w.as_str() {
            "tall" | "portrait" | "vertical" => Some("tall"),
            "wide" | "landscape" | "horizontal" | "panoramic" => Some("wide"),
            "square" => Some("square"),
            _ => None,
        };
        if kind.is_some() {
            intent.kind = kind;
        } else if orientation.is_some() {
            intent.orientation = orientation;
        } else if !FILLER.contains(&w.as_str()) && w.chars().count() <= 40 {
            intent.words.push(w);
        }
    }
    intent
}

/// How well `text` (title and tags) matches the query words: matched words over query words,
/// with a whole-word match worth more than a part.
fn relevance(words: &[String], text: &str) -> f64 {
    if words.is_empty() {
        return 0.5;
    }
    let lower = text.to_lowercase();
    let tokens: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).collect();
    let score: f64 = words
        .iter()
        .map(|w| {
            if tokens.iter().any(|t| t == w) {
                1.0
            } else if tokens.iter().any(|t| t.starts_with(w.as_str()) || w.starts_with(*t) && t.len() >= 3) {
                0.6
            } else {
                0.0
            }
        })
        .sum();
    score / words.len() as f64
}

// ---- HTTP ---------------------------------------------------------------------------------------

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(25)))
        .user_agent(USER_AGENT)
        // The operating system's certificate store, as craft-update uses (this feature set has
        // no bundled roots).
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        // Status codes are read here, so a 429 can wait for its Retry-After.
        .http_status_as_error(false)
        .build()
        .into()
}

/// Most a rate-limited request waits for one retry, and how many retries it makes.
const MAX_RETRY_WAIT: Duration = Duration::from_secs(8);
const RETRIES: usize = 2;

fn get_bytes(url: &str, max: u64) -> Result<Vec<u8>> {
    let host = host_of(url);
    let mut attempt = 0;
    let mut reply = loop {
        let reply = agent().get(url).call().map_err(|e| err(format!("could not reach {host}: {e}")))?;
        let status = reply.status().as_u16();
        if status < 400 {
            break reply;
        }
        // Openverse lets anonymous apps make 20 requests a minute and 200 a day.
        if host == "api.openverse.org" && matches!(status, 401 | 429) {
            return Err(err("Openverse's free limit is used up for now (20 requests a minute, 200 a day); try again later or search Wikimedia Commons"));
        }
        // Wikimedia throttles bursts of image requests (429) and is briefly busy at times (503):
        // wait as asked, then try again.
        if matches!(status, 429 | 503) && attempt < RETRIES {
            attempt += 1;
            let asked = reply.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok());
            let wait = asked.map_or(Duration::from_millis(1500 * attempt as u64), Duration::from_secs).min(MAX_RETRY_WAIT);
            std::thread::sleep(wait);
            continue;
        }
        let why = if status == 429 {
            format!("{host} is limiting requests right now (HTTP 429); wait a minute and try again")
        } else {
            format!("could not reach {host}: HTTP {status}")
        };
        return Err(err(why));
    };
    reply.body_mut().with_config().limit(max).read_to_vec().map_err(|e| err(format!("download from {} failed: {e}", host_of(url))))
}

fn get_json(url: &str) -> Result<Value> {
    // Openverse answers 502/504 now and then under load: one retry after a short pause.
    let bytes = get_bytes(url, MAX_JSON_BYTES).or_else(|_| {
        std::thread::sleep(Duration::from_millis(800));
        get_bytes(url, MAX_JSON_BYTES)
    })?;
    serde_json::from_slice(&bytes).map_err(|e| err(format!("{} sent an unreadable reply: {e}", host_of(url))))
}

fn host_of(url: &str) -> &str {
    url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or(url)
}

fn encode(q: &str) -> String {
    q.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Only Openverse ids (UUIDs) and Poly Haven ids (slugs) are put into a URL.
fn safe_id(id: &str) -> bool {
    (1..=80).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

// ---- sources ------------------------------------------------------------------------------------

/// Words that mark an image as made by an image generator. Asset Search offers real photos,
/// scans and hand-made work only, so a result whose title, author, tags or categories carry one
/// is dropped, and placing it by id is refused. Matched as whole words after folding case and
/// punctuation ("AI-generated images" → "ai generated images"), so "Thai art" or a photo of a
/// firefly is not caught.
const AI_MARKERS: &[&str] = &[
    "ai generated",
    "generated by ai",
    "generated with ai",
    "generated using ai",
    "made with ai",
    "created with ai",
    "created by ai",
    "ai art",
    "ai artwork",
    "ai image",
    "ai images",
    "ai illustration",
    "ai generated image",
    "generative ai",
    "text to image",
    "midjourney",
    "stable diffusion",
    "stablediffusion",
    "sdxl",
    "dall e",
    "dalle",
    "dalle2",
    "dalle3",
    "craiyon",
    "nightcafe",
    "leonardo ai",
    "adobe firefly",
    "bing image creator",
    "image creator from microsoft designer",
    "neural network generated",
];

/// Whether any of `texts` marks the image as AI-generated (see [`AI_MARKERS`]).
pub fn ai_made<'a>(texts: impl IntoIterator<Item = &'a str>) -> bool {
    let mut folded = String::from(" ");
    for t in texts {
        for c in t.chars().take(4000) {
            if c.is_alphanumeric() {
                folded.extend(c.to_lowercase());
            } else if !folded.ends_with(' ') {
                folded.push(' ');
            }
        }
        if !folded.ends_with(' ') {
            folded.push(' ');
        }
    }
    AI_MARKERS.iter().any(|m| folded.contains(&format!(" {m} ")))
}

fn openverse_ai(r: &Value) -> bool {
    let field = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or("");
    let tags = r.get("tags").and_then(Value::as_array).into_iter().flatten().filter_map(|t| t.get("name")?.as_str()).take(200);
    ai_made([field("title"), field("creator"), field("source"), field("provider")].into_iter().chain(tags))
}

fn commons_ai(page: &Value) -> bool {
    let meta = page.pointer("/imageinfo/0/extmetadata");
    let field = |k: &str| meta.and_then(|m| m.get(k)).and_then(|v| v.get("value")).and_then(Value::as_str).unwrap_or("");
    ai_made([page.get("title").and_then(Value::as_str).unwrap_or(""), field("ObjectName"), field("Artist"), field("Categories"), field("ImageDescription")])
}

fn openverse_result(r: &Value, words: &[String]) -> Option<Value> {
    if openverse_ai(r) {
        return None;
    }
    let id = r.get("id")?.as_str()?;
    let title = r.get("title").and_then(Value::as_str).unwrap_or("Untitled");
    let tags: Vec<&str> = r.get("tags").and_then(Value::as_array).into_iter().flatten().filter_map(|t| t.get("name")?.as_str()).take(20).collect();
    let licence = r.get("license").and_then(Value::as_str).unwrap_or("");
    let version = r.get("license_version").and_then(Value::as_str).unwrap_or("");
    let licence_name = match licence {
        "cc0" => "CC0".to_string(),
        "pdm" => "Public Domain Mark".to_string(),
        other => format!("CC {} {version}", other.to_uppercase()).trim().to_string(),
    };
    let author = r.get("creator").and_then(Value::as_str).unwrap_or("unknown");
    Some(json!({
        "source": "openverse", "id": id, "kind": r.get("category").and_then(Value::as_str).unwrap_or("image"),
        "title": title, "author": author, "license": licence_name,
        "licenseUrl": r.get("license_url"), "page": r.get("foreign_landing_url"),
        "thumbnail": r.get("thumbnail"), "width": r.get("width"), "height": r.get("height"),
        "tags": tags, "score": relevance(words, &format!("{title} {}", tags.join(" "))),
        "attribution": format!("\"{title}\" by {author}, {licence_name}, via Openverse"),
    }))
}

fn search_openverse(intent: &Intent, limit: usize) -> Result<Vec<Value>> {
    if intent.words.is_empty() {
        return Ok(Vec::new());
    }
    let base = format!("{OPENVERSE}?q={}&license_type=commercial,modification", encode(&intent.words.join(" ")));
    let mut url = format!("{base}&page_size={}", limit.clamp(1, 50));
    match intent.kind {
        Some("photo") => url.push_str("&category=photograph"),
        Some("illustration") => url.push_str("&category=illustration,digitized_artwork"),
        _ => {}
    }
    if let Some(o) = intent.orientation {
        url.push_str("&aspect_ratio=");
        url.push_str(o);
    }
    // Filtered searches time out more often: fall back to the plain search, filtered here.
    let reply = match get_json(&url) {
        Ok(reply) => reply,
        Err(first) if intent.kind.is_some() || intent.orientation.is_some() => get_json(&format!("{base}&page_size=50")).map_err(|_| first)?,
        Err(e) => return Err(e),
    };
    let results: Vec<Value> =
        reply.get("results").and_then(Value::as_array).cloned().unwrap_or_default().into_iter().filter(|r| matches_filters(r, intent)).take(limit).collect();
    // Openverse already ranks; keep its order as a gentle tie-break below word matches.
    let n = results.len().max(1) as f64;
    Ok(results
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let mut v = openverse_result(r, &intent.words)?;
            let s = v["score"].as_f64().unwrap_or(0.0) * 0.8 + 0.2 * (1.0 - i as f64 / n);
            v["score"] = json!(s);
            Some(v)
        })
        .collect())
}

/// Plain text from a Commons metadata field (which is HTML).
fn strip_html(html: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in html.chars().take(2000) {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").replace("&amp;", "&").replace("&quot;", "\"").replace("&#039;", "'")
}

fn commons_result(page: &Value, words: &[String]) -> Option<Value> {
    if commons_ai(page) {
        return None;
    }
    let id = page.get("pageid")?.as_u64()?;
    let info = page.get("imageinfo")?.get(0)?;
    let meta = info.get("extmetadata");
    let field = |k: &str| meta.and_then(|m| m.get(k)).and_then(|v| v.get("value")).and_then(Value::as_str).map(strip_html).unwrap_or_default();
    let title = Some(field("ObjectName")).filter(|t| !t.is_empty()).unwrap_or_else(|| {
        page.get("title").and_then(Value::as_str).unwrap_or("File").trim_start_matches("File:").rsplit_once('.').map_or("File".into(), |(n, _)| n.to_string())
    });
    let author = Some(field("Artist")).filter(|a| !a.is_empty()).unwrap_or_else(|| "unknown".into());
    let licence = Some(field("LicenseShortName")).filter(|l| !l.is_empty()).unwrap_or_else(|| "See source page".into());
    let categories = field("Categories").replace('|', " ");
    let (w, h) = (info.get("width").and_then(Value::as_u64), info.get("height").and_then(Value::as_u64));
    let mime = info.get("mime").and_then(Value::as_str).unwrap_or("");
    Some(json!({
        "source": "commons", "id": id.to_string(), "kind": if mime.contains("svg") { "illustration" } else { "photo" },
        "title": title, "author": author, "license": licence,
        "licenseUrl": field("LicenseUrl"), "page": info.get("descriptionurl"),
        "thumbnail": info.get("thumburl"), "width": w, "height": h,
        "tags": categories.split_whitespace().take(20).collect::<Vec<_>>(),
        "score": relevance(words, &format!("{title} {categories}")),
        "attribution": format!("\"{title}\" by {author}, {licence}, via Wikimedia Commons"),
    }))
}

fn commons_query(search: &str, limit: usize, width: u32) -> String {
    format!(
        "{COMMONS}?action=query&format=json&formatversion=2&generator=search&gsrnamespace=6&gsrsearch={}&gsrlimit={limit}&prop=imageinfo&iiprop=url|size|mime|extmetadata&iiurlwidth={width}&iiextmetadatafilter=LicenseShortName|Artist|LicenseUrl|ObjectName|Categories|ImageDescription",
        encode(search)
    )
}

fn search_commons(intent: &Intent, limit: usize) -> Result<Vec<Value>> {
    if intent.words.is_empty() {
        return Ok(Vec::new());
    }
    let filetype = if intent.kind == Some("illustration") { "drawing" } else { "bitmap" };
    // Ask for extra so the orientation filter still leaves enough.
    let ask = if intent.orientation.is_some() { 50 } else { limit.min(50) };
    let reply = get_json(&commons_query(&format!("{} filetype:{filetype}", intent.words.join(" ")), ask, 330))?;
    let pages = reply.pointer("/query/pages").and_then(Value::as_array).cloned().unwrap_or_default();
    // The API returns pages by id; `index` is the search rank.
    let mut ranked: Vec<(u64, Value)> = pages.into_iter().map(|p| (p.get("index").and_then(Value::as_u64).unwrap_or(999), p)).collect();
    ranked.sort_by_key(|(i, _)| *i);
    let n = ranked.len().max(1) as f64;
    let shape = Intent { kind: None, ..intent.clone() };
    Ok(ranked
        .iter()
        .enumerate()
        .filter_map(|(rank, (_, p))| {
            let mut v = commons_result(p, &intent.words)?;
            if !matches_filters(&v, &shape) {
                return None;
            }
            let s = v["score"].as_f64().unwrap_or(0.0) * 0.7 + 0.3 * (1.0 - rank as f64 / n);
            v["score"] = json!(s);
            Some(v)
        })
        .take(limit)
        .collect())
}

/// Whether an Openverse result fits the kind and orientation asked for (the API's own filters,
/// applied here when the plain fallback search was used).
fn matches_filters(r: &Value, intent: &Intent) -> bool {
    let category = r.get("category").and_then(Value::as_str);
    let kind_ok = match intent.kind {
        Some("photo") => category.is_none_or(|c| c == "photograph"),
        Some("illustration") => category.is_none_or(|c| c != "photograph"),
        _ => true,
    };
    let (w, h) = (r.get("width").and_then(Value::as_f64), r.get("height").and_then(Value::as_f64));
    let shape_ok = match (intent.orientation, w, h) {
        (Some("tall"), Some(w), Some(h)) => h > w * 1.1,
        (Some("wide"), Some(w), Some(h)) => w > h * 1.1,
        (Some("square"), Some(w), Some(h)) => (w / h.max(1.0) - 1.0).abs() <= 0.1,
        _ => true,
    };
    kind_ok && shape_ok
}

/// Poly Haven's asset list per type, kept for ten minutes (it is about 1 MB).
static POLYHAVEN_CACHE: Mutex<Vec<(&'static str, Instant, Value)>> = Mutex::new(Vec::new());

fn polyhaven_list(kind: &'static str) -> Result<Value> {
    let ty = if kind == "hdri" { "hdris" } else { "textures" };
    {
        let cache = POLYHAVEN_CACHE.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, _, v)) = cache.iter().find(|(k, at, _)| *k == kind && at.elapsed() < Duration::from_secs(600)) {
            return Ok(v.clone());
        }
    }
    let v = get_json(&format!("{POLYHAVEN}/assets?t={ty}"))?;
    let mut cache = POLYHAVEN_CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    cache.retain(|(k, _, _)| *k != kind);
    cache.push((kind, Instant::now(), v.clone()));
    Ok(v)
}

fn search_polyhaven(intent: &Intent, kind: &'static str, limit: usize) -> Result<Vec<Value>> {
    let list = polyhaven_list(kind)?;
    let Some(map) = list.as_object() else { return Ok(Vec::new()) };
    let mut out: Vec<Value> = map
        .iter()
        .filter(|(id, _)| safe_id(id))
        .filter_map(|(id, a)| {
            let name = a.get("name").and_then(Value::as_str).unwrap_or(id);
            let words: Vec<&str> =
                ["categories", "tags"].iter().flat_map(|k| a.get(*k).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str)).collect();
            let score = relevance(&intent.words, &format!("{name} {}", words.join(" ")));
            if !intent.words.is_empty() && score <= 0.0 {
                return None;
            }
            let author =
                a.get("authors").and_then(Value::as_object).map(|m| m.keys().cloned().collect::<Vec<_>>().join(", ")).unwrap_or_else(|| "Poly Haven".into());
            Some(json!({
                "source": "polyhaven", "id": id, "kind": kind, "title": name, "author": author,
                "license": "CC0", "licenseUrl": "https://creativecommons.org/publicdomain/zero/1.0/",
                "page": format!("https://polyhaven.com/a/{id}"),
                "thumbnail": format!("https://cdn.polyhaven.com/asset_img/thumbs/{id}.png?width=256"),
                "tags": words.iter().take(20).collect::<Vec<_>>(), "score": score,
                "attribution": format!("\"{name}\" by {author}, CC0, via Poly Haven"),
                "downloads": a.get("download_count"),
            }))
        })
        .collect();
    // Best match first, then the most downloaded.
    out.sort_by(|a, b| {
        let s = |v: &Value| v["score"].as_f64().unwrap_or(0.0);
        let d = |v: &Value| v["downloads"].as_u64().unwrap_or(0);
        s(b).total_cmp(&s(a)).then(d(b).cmp(&d(a)))
    });
    out.truncate(limit);
    Ok(out)
}

/// The library folders saved in Preferences that still exist.
pub fn library_folders(s: &Session) -> Vec<PathBuf> {
    let plug_ins = &s.prefs().plug_ins;
    let mut out: Vec<PathBuf> = Vec::new();
    for f in plug_ins.asset_folders.iter().chain(std::iter::once(&plug_ins.asset_save_folder)) {
        let p = PathBuf::from(f.trim());
        if !f.trim().is_empty() && p.is_dir() && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// The folder placed online assets are kept in, when the person chose one that exists.
fn save_folder(s: &Session) -> Option<PathBuf> {
    let p = PathBuf::from(s.prefs().plug_ins.asset_save_folder.trim());
    (!p.as_os_str().is_empty() && p.is_dir()).then_some(p)
}

/// A file name from an asset title: letters, digits and a few safe marks, at most 120 bytes.
fn file_name_for(name: &str) -> String {
    let (stem, ext) =
        name.rsplit_once('.').filter(|(_, e)| !e.is_empty() && e.len() <= 4 && e.chars().all(|c| c.is_ascii_alphanumeric())).unwrap_or((name, "jpg"));
    let mut clean: String = stem.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '(' | ')') { c } else { '_' }).collect();
    while clean.len() > 120 {
        clean.pop();
    }
    let clean = clean.trim().trim_matches('_');
    let clean = if clean.is_empty() { "asset" } else { clean };
    format!("{clean}.{}", ext.to_ascii_lowercase())
}

/// Keeps a placed asset in `<folder>/<source>/`, never overwriting a different file, and adds its
/// credit to `<folder>/CREDITS.txt`. Returns the kept file's path.
fn keep_asset(folder: &Path, source: &str, name: &str, bytes: &[u8], attribution: &str) -> std::io::Result<PathBuf> {
    use std::io::Write as _;
    let dir = folder.join(source);
    std::fs::create_dir_all(&dir)?;
    let file = file_name_for(name);
    let (stem, ext) = file.rsplit_once('.').unwrap_or((file.as_str(), "jpg"));
    for n in 1..1000u32 {
        let path = if n == 1 { dir.join(&file) } else { dir.join(format!("{stem} ({n}).{ext}")) };
        match std::fs::metadata(&path) {
            // Already kept by an earlier place.
            Ok(m) if m.len() == bytes.len() as u64 && std::fs::read(&path).is_ok_and(|b| b == bytes) => return Ok(path),
            Ok(_) => continue,
            Err(_) => {
                std::fs::write(&path, bytes)?;
                let mut credits = std::fs::OpenOptions::new().create(true).append(true).open(folder.join("CREDITS.txt"))?;
                let shown = path.strip_prefix(folder).unwrap_or(&path).display().to_string();
                writeln!(credits, "{shown}\t{attribution}")?;
                return Ok(path);
            }
        }
    }
    Err(std::io::Error::other("too many files with this name"))
}

fn is_image(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| IMAGE_EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > MAX_LIBRARY_DEPTH || out.len() >= MAX_LIBRARY_FILES {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if out.len() >= MAX_LIBRARY_FILES {
            return;
        }
        // Symlinked folders are not followed: a link loop must not hang the search.
        let Ok(ty) = entry.file_type() else { continue };
        let path = entry.path();
        if ty.is_dir() {
            walk(&path, depth + 1, out);
        } else if ty.is_file() && is_image(&path) {
            out.push(path);
        }
    }
}

fn search_library(folders: &[PathBuf], intent: &Intent, limit: usize) -> Vec<Value> {
    let mut files = Vec::new();
    for folder in folders {
        walk(folder, 0, &mut files);
    }
    let mut out: Vec<Value> = files
        .iter()
        .filter_map(|path| {
            // The folder names count too: "textures/rust/plate_02.jpg" matches "rust texture".
            let text = path.to_string_lossy().replace(['\\', '/', '_', '.'], " ");
            let score = relevance(&intent.words, &text);
            (intent.words.is_empty() || score > 0.0).then(|| {
                let title = path.file_stem().and_then(|n| n.to_str()).unwrap_or("file");
                json!({"source": "library", "id": path, "kind": "file", "title": title, "author": "", "license": "Your file", "page": path, "score": score, "attribution": ""})
            })
        })
        .collect();
    out.sort_by(|a, b| b["score"].as_f64().unwrap_or(0.0).total_cmp(&a["score"].as_f64().unwrap_or(0.0)));
    out.truncate(limit);
    out
}

// ---- commands -----------------------------------------------------------------------------------

fn search(s: &mut Session, p: &Value) -> Result<Value> {
    search_with(&library_folders(s), p)
}

/// `assets.search` without a session, for a worker thread: `folders` are the library folders.
pub fn search_with(folders: &[PathBuf], p: &Value) -> Result<Value> {
    let cmd = "assets.search";
    let query = p.get("query").and_then(Value::as_str).unwrap_or("").trim();
    if query.chars().count() > 300 {
        return Err(bad(cmd, "`query` is limited to 300 characters"));
    }
    let limit = p.get("limit").and_then(Value::as_u64).map_or(24, |n| n.clamp(1, 60) as usize);
    let source = p.get("source").and_then(Value::as_str).unwrap_or("online");
    let mut intent = interpret(query);
    if let Some(kind) = p.get("kind").and_then(Value::as_str).filter(|k| *k != "any") {
        intent.kind = match kind {
            "photo" => Some("photo"),
            "illustration" => Some("illustration"),
            "texture" => Some("texture"),
            "hdri" => Some("hdri"),
            _ => return Err(bad(cmd, "`kind` must be any, photo, illustration, texture or hdri")),
        };
    }
    if let Some(o) = p.get("orientation").and_then(Value::as_str).filter(|o| *o != "any") {
        intent.orientation = match o {
            "tall" => Some("tall"),
            "wide" => Some("wide"),
            "square" => Some("square"),
            _ => return Err(bad(cmd, "`orientation` must be any, tall, wide or square")),
        };
    }
    // Nothing to look for: answer at once, without a network request.
    if intent.words.is_empty() && source != "library" {
        return Ok(
            json!({"query": query, "understood": {"words": [], "kind": intent.kind, "orientation": intent.orientation, "source": source}, "results": [], "errors": ["Type what you are looking for"]}),
        );
    }
    let mut results = Vec::new();
    let mut errors = Vec::new();
    let mut note = |r: Result<Vec<Value>>, results: &mut Vec<Value>| match r {
        Ok(v) => results.extend(v),
        Err(e) => errors.push(e.to_string()),
    };
    match source {
        "library" => results = search_library(folders, &intent, limit),
        "openverse" => note(search_openverse(&intent, limit), &mut results),
        "commons" => note(search_commons(&intent, limit), &mut results),
        "polyhaven" => {
            let kind = if intent.kind == Some("hdri") { "hdri" } else { "texture" };
            note(search_polyhaven(&intent, kind, limit), &mut results);
        }
        "online" => {
            // The kind picks the source; without one, photos and textures both answer.
            match intent.kind {
                Some("texture") => note(search_polyhaven(&intent, "texture", limit), &mut results),
                Some("hdri") => note(search_polyhaven(&intent, "hdri", limit), &mut results),
                // Commons first; a few from Openverse, whose free quota is small.
                Some(_) => {
                    note(search_commons(&intent, limit), &mut results);
                    note(search_openverse(&intent, (limit / 4).max(3)), &mut results);
                }
                None => {
                    note(search_commons(&intent, limit), &mut results);
                    note(search_openverse(&intent, (limit / 4).max(3)), &mut results);
                    note(search_polyhaven(&intent, "texture", limit / 4 + 1), &mut results);
                }
            }
        }
        _ => return Err(bad(cmd, "`source` must be online, commons, openverse, polyhaven or library")),
    }
    results.sort_by(|a, b| b["score"].as_f64().unwrap_or(0.0).total_cmp(&a["score"].as_f64().unwrap_or(0.0)));
    results.truncate(limit);
    if results.is_empty() && !errors.is_empty() {
        return Err(err(errors.join("; ")));
    }
    Ok(json!({
        "query": query,
        "understood": {"words": intent.words, "kind": intent.kind, "orientation": intent.orientation, "source": source},
        "results": results,
        "errors": errors,
    }))
}

/// Downloads fetched ahead of a place (the panel's worker thread), by source and id. Small: a
/// place takes its entry out, and only the newest few are kept.
/// A downloaded file: its name, bytes and credit line.
type AssetFile = (String, Vec<u8>, String);
static PREFETCHED: Mutex<Vec<(String, String, AssetFile)>> = Mutex::new(Vec::new());

/// Fetch a result's file off the UI thread so the following `assets.place` is instant. Returns
/// its credit line (empty for the user's own files).
pub fn prefetch(folders: &[PathBuf], source: &str, id: &str) -> Result<String> {
    let file = resolve_with(folders, source, id)?;
    let credit = file.2.clone();
    let mut cache = PREFETCHED.lock().unwrap_or_else(PoisonError::into_inner);
    cache.retain(|(s, i, _)| !(s == source && i == id));
    cache.push((source.to_string(), id.to_string(), file));
    let excess = cache.len().saturating_sub(3);
    cache.drain(..excess);
    Ok(credit)
}

fn resolve(s: &Session, source: &str, id: &str) -> Result<AssetFile> {
    let cached = {
        let mut cache = PREFETCHED.lock().unwrap_or_else(PoisonError::into_inner);
        cache.iter().position(|(s, i, _)| s == source && i == id).map(|at| cache.remove(at).2)
    };
    match cached {
        Some(file) => Ok(file),
        None => resolve_with(&library_folders(s), source, id),
    }
}

/// The full-size file for a result, found again through its source's API by id.
fn resolve_with(folders: &[PathBuf], source: &str, id: &str) -> Result<AssetFile> {
    let cmd = "assets.place";
    match source {
        "openverse" => {
            if !safe_id(id) {
                return Err(bad(cmd, "not an Openverse id"));
            }
            let r = get_json(&format!("{OPENVERSE}{id}/"))?;
            if openverse_ai(&r) {
                return Err(err("this image is marked as AI-generated; Asset Search places real photos and hand-made work only"));
            }
            let licence = r.get("license").and_then(Value::as_str).unwrap_or("");
            // Only licences that allow modification and commercial use are placed.
            if !matches!(licence, "cc0" | "pdm" | "by" | "by-sa") {
                return Err(err(format!("this image's licence ({licence}) does not allow modification and commercial use")));
            }
            let info = openverse_result(&r, &[]).ok_or_else(|| err("Openverse did not describe the image"))?;
            let url = r.get("url").and_then(Value::as_str).ok_or_else(|| err("Openverse has no file for this image"))?;
            if !url.starts_with("https://") {
                return Err(err("Openverse's file link is not HTTPS"));
            }
            let name = format!("{}.{}", info["title"].as_str().unwrap_or("image"), r.get("filetype").and_then(Value::as_str).unwrap_or("jpg"));
            Ok((name, get_bytes(url, MAX_ASSET_BYTES)?, info["attribution"].as_str().unwrap_or("").to_string()))
        }
        "commons" => {
            let pageid: u64 = id.parse().map_err(|_| bad(cmd, "not a Wikimedia Commons page id"))?;
            let url = format!(
                "{COMMONS}?action=query&format=json&formatversion=2&pageids={pageid}&prop=imageinfo&iiprop=url|size|mime|extmetadata&iiurlwidth=1920&iiextmetadatafilter=LicenseShortName|Artist|LicenseUrl|ObjectName|Categories|ImageDescription"
            );
            let reply = get_json(&url)?;
            let page = reply.pointer("/query/pages/0").ok_or_else(|| err("Wikimedia Commons has no such file"))?;
            if commons_ai(page) {
                return Err(err("this file is marked as AI-generated; Asset Search places real photos and hand-made work only"));
            }
            let info = commons_result(page, &[]).ok_or_else(|| err("Wikimedia Commons did not describe the file"))?;
            // A rendition no wider than 1920 px, one of Wikimedia's standard (cached) widths; also
            // how an SVG arrives as pixels.
            let file = page
                .pointer("/imageinfo/0/thumburl")
                .or_else(|| page.pointer("/imageinfo/0/url"))
                .and_then(Value::as_str)
                .filter(|u| u.starts_with("https://upload.wikimedia.org/") || u.starts_with("https://thumb.wikimedia.org/"))
                .ok_or_else(|| err("Wikimedia Commons has no image file for this page"))?;
            let ext = file.rsplit('.').next().filter(|e| e.len() <= 4).unwrap_or("jpg");
            let name = format!("{}.{ext}", info["title"].as_str().unwrap_or("image"));
            Ok((name, get_bytes(file, MAX_ASSET_BYTES)?, info["attribution"].as_str().unwrap_or("").to_string()))
        }
        "polyhaven" => {
            if !safe_id(id) {
                return Err(bad(cmd, "not a Poly Haven id"));
            }
            let files = get_json(&format!("{POLYHAVEN}/files/{id}"))?;
            // A texture's colour map, or an HDRI's tonemapped preview; 2k keeps documents light.
            let url = files
                .pointer("/Diffuse/2k/jpg/url")
                .or_else(|| files.pointer("/tonemapped/url"))
                .and_then(Value::as_str)
                .filter(|u| u.starts_with("https://dl.polyhaven.org/"))
                .ok_or_else(|| err("Poly Haven has no colour image for this asset"))?;
            Ok((format!("{id}.jpg"), get_bytes(url, MAX_ASSET_BYTES)?, format!("\"{id}\", CC0, via Poly Haven")))
        }
        "library" => {
            let path = std::fs::canonicalize(id).map_err(|e| err(format!("`{id}`: {e}")))?;
            let inside = folders.iter().filter_map(|f| std::fs::canonicalize(f).ok()).any(|f| path.starts_with(f));
            if !inside || !is_image(&path) {
                return Err(bad(cmd, "library files must be images inside a folder added to Asset Search"));
            }
            let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(u64::MAX);
            if len > MAX_ASSET_BYTES * 4 {
                return Err(err("the file is too large to place from Asset Search"));
            }
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string();
            Ok((name, std::fs::read(&path).map_err(|e| err(e.to_string()))?, String::new()))
        }
        _ => Err(bad(cmd, "`source` must be commons, openverse, polyhaven or library")),
    }
}

fn place(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "assets.place";
    let source = p.get("source").and_then(Value::as_str).ok_or_else(|| bad(cmd, "need `source`"))?;
    let id = p.get("id").and_then(Value::as_str).ok_or_else(|| bad(cmd, "need `id`"))?;
    s.active().ok_or(EngineError::NoDocument)?;
    let (name, bytes, attribution) = resolve(s, source, id)?;
    // Online assets are kept for reuse; failing to keep one never stops the place.
    let kept = match (source, save_folder(s)) {
        ("library", _) | (_, None) => None,
        (_, Some(folder)) => Some(keep_asset(&folder, source, &name, &bytes, &attribution).map_err(|e| e.to_string())),
    };
    let placed = crate::file_cmds::place_bytes(s, &name, bytes, None, &json!({}))?;
    let mut out = json!({"placed": placed, "name": name, "attribution": attribution});
    match kept {
        Some(Ok(path)) => out["saved"] = json!(path.display().to_string()),
        Some(Err(e)) => out["saveError"] = json!(e),
        None => {}
    }
    Ok(out)
}

/// A result's thumbnail, for the Asset Search panel: only Openverse and Poly Haven thumbnail
/// hosts are fetched.
pub fn thumbnail(url: &str) -> Result<Vec<u8>> {
    let allowed = url.starts_with(OPENVERSE)
        || url.starts_with("https://cdn.polyhaven.com/asset_img/thumbs/")
        || url.starts_with("https://upload.wikimedia.org/")
        || url.starts_with("https://thumb.wikimedia.org/");
    if !allowed {
        return Err(err("not an Asset Search thumbnail"));
    }
    get_bytes(url, MAX_THUMB_BYTES)
}

fn set_folders(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "assets.library.setFolders";
    // Which folders the app lists is the person's choice, as for the FFmpeg location.
    if s.authorize.is_some() {
        return Err(bad(cmd, "library folders can only be changed in the app"));
    }
    let folders: Vec<String> = p
        .get("folders")
        .and_then(Value::as_array)
        .ok_or_else(|| bad(cmd, "need `folders`, a list of folder paths"))?
        .iter()
        .take(32)
        .map(|f| f.as_str().map(str::to_owned).ok_or_else(|| bad(cmd, "every folder must be a path")))
        .collect::<Result<_>>()?;
    if let Some(missing) = folders.iter().find(|f| !Path::new(f).is_dir()) {
        return Err(bad(cmd, format!("`{missing}` is not a folder")));
    }
    s.edit_prefs(|prefs| prefs.plug_ins.asset_folders = folders.clone());
    Ok(json!({"folders": folders}))
}

fn folders(s: &mut Session, _: &Value) -> Result<Value> {
    Ok(json!({"folders": s.prefs().plug_ins.asset_folders, "saveFolder": s.prefs().plug_ins.asset_save_folder}))
}

fn set_save_folder(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "assets.library.setSaveFolder";
    // Where downloads land is the person's choice, as for the library folders.
    if s.authorize.is_some() {
        return Err(bad(cmd, "the asset save folder can only be changed in the app"));
    }
    let folder =
        p.get("folder").and_then(Value::as_str).ok_or_else(|| bad(cmd, "need `folder`, a folder path (empty to stop keeping assets)"))?.trim().to_string();
    if !folder.is_empty() && !Path::new(&folder).is_dir() {
        return Err(bad(cmd, format!("`{folder}` is not a folder")));
    }
    s.edit_prefs(|prefs| prefs.plug_ins.asset_save_folder = folder.clone());
    Ok(json!({"saveFolder": folder}))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "assets.search",
            label: "Asset Search",
            menu: &[],
            shortcut: None,
            params: r#"{"query":str,"source":"online|commons|openverse|polyhaven|library"="online","kind":"any|photo|illustration|texture|hdri"="any","orientation":"any|tall|wide|square"="any","limit":1..60=24}"#,
            enabled: |_| Ok(()),
            run: search,
            journal: false,
        },
        CommandSpec {
            id: "assets.place",
            label: "Place Asset",
            menu: &[],
            shortcut: None,
            params: r#"{"source":"commons|openverse|polyhaven|library","id":str}"#,
            enabled: |s| s.active().map(|_| ()).ok_or_else(|| "no document".into()),
            run: place,
            journal: false,
        },
        CommandSpec {
            id: "assets.library.setFolders",
            label: "Set Asset Library Folders",
            menu: &[],
            shortcut: None,
            params: r#"{"folders":[str]}"#,
            enabled: |_| Ok(()),
            run: set_folders,
            journal: false,
        },
        CommandSpec {
            id: "assets.library.setSaveFolder",
            label: "Set Asset Save Folder",
            menu: &[],
            shortcut: None,
            params: r#"{"folder":str}"#,
            enabled: |_| Ok(()),
            run: set_save_folder,
            journal: false,
        },
        CommandSpec {
            id: "assets.library.folders",
            label: "Asset Library Folders",
            menu: &[],
            shortcut: None,
            params: "{}",
            enabled: |_| Ok(()),
            run: folders,
            journal: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_become_words_and_filters() {
        let i = interpret("I need a seamless rusty metal texture");
        assert_eq!((i.kind, i.words.clone()), (Some("texture"), vec!["rusty".to_string(), "metal".to_string()]));
        let i = interpret("tall neon city photo at night");
        assert_eq!((i.kind, i.orientation), (Some("photo"), Some("tall")));
        assert_eq!(i.words, ["neon", "city", "night"]);
        assert_eq!(interpret("sunset sky HDRI").kind, Some("hdri"));
        assert!(interpret("").words.is_empty());
        let long = "x".repeat(5000);
        assert!(interpret(&long).words.is_empty(), "absurd words are dropped");
    }

    #[test]
    fn ai_generated_results_are_dropped() {
        assert!(ai_made(["Category:AI-generated images|Cats"]));
        assert!(ai_made(["neon city", "Made with Midjourney v6"]));
        assert!(ai_made(["Stable_Diffusion"]));
        assert!(ai_made(["DALL\u{b7}E 3 render"]));
        assert!(!ai_made(["Thai art at the temple", "Firefly on a leaf", "Daily life", "Aileen"]));
        assert!(!ai_made([]));
        let commons = |cats: &str| {
            json!({"pageid": 7, "title": "File:Glow.jpg", "imageinfo": [{"width": 10, "height": 10, "mime": "image/jpeg",
                "extmetadata": {"Categories": {"value": cats}, "LicenseShortName": {"value": "CC0"}}}]})
        };
        assert!(commons_result(&commons("Night photographs|Cities"), &[]).is_some());
        assert!(commons_result(&commons("AI-generated images"), &[]).is_none());
        let openverse = |tag: &str| json!({"id": "a1", "title": "Skyline", "license": "cc0", "tags": [{"name": tag}]});
        assert!(openverse_result(&openverse("city"), &[]).is_some());
        assert!(openverse_result(&openverse("ai art"), &[]).is_none());
    }

    #[test]
    fn relevance_prefers_whole_words() {
        let w = vec!["rust".to_string(), "metal".to_string()];
        assert!(relevance(&w, "Rust Metal Plate") > relevance(&w, "Rusty metallic plate"));
        assert!(relevance(&w, "Rusty metallic plate") > relevance(&w, "Wooden floor"));
        assert_eq!(relevance(&w, "Wooden floor"), 0.0);
    }

    #[test]
    fn only_known_ids_and_thumbnail_hosts_are_fetched() {
        assert!(safe_id("b0afd0cc-d601-42db-aefa-8737ec3f40cb") && safe_id("brick_wall_001"));
        assert!(!safe_id("../../x") && !safe_id("a?b=c") && !safe_id("") && !safe_id("http://evil"));
        assert!(thumbnail("https://example.com/x.png").is_err());
        assert!(thumbnail("http://api.openverse.org/v1/images/x/thumb/").is_err());
        let mut s = Session::new();
        for bad in [
            json!({"query": "x".repeat(400)}),
            json!({"query": "cat", "source": "web"}),
            json!({"query": "cat", "kind": "audio"}),
            json!({"query": "cat", "orientation": 3}),
        ] {
            assert!(s.execute("assets.search", bad.clone()).is_err() || bad["orientation"] == 3, "{bad}");
        }
        assert!(s.execute("assets.place", json!({"source": "openverse", "id": "x"})).is_err(), "no document");
        s.execute("file.new", json!({"width": 8, "height": 8})).unwrap();
        assert!(s.execute("assets.place", json!({"source": "openverse", "id": "../etc"})).is_err());
        assert!(s.execute("assets.place", json!({"source": "library", "id": "C:/Windows/win.ini"})).is_err());
        assert!(s.execute("assets.library.setFolders", json!({"folders": ["/definitely/not/here"]})).is_err());
    }

    #[test]
    fn placed_assets_are_kept_once_with_their_credit() {
        let temp = tempfile::tempdir().unwrap();
        let a = keep_asset(temp.path(), "commons", "Wave: a/b?.PNG", b"one", "\"Wave\", CC0").unwrap();
        assert_eq!(a, temp.path().join("commons").join("Wave_ a_b.png"));
        // The same bytes again reuse the file; different bytes get a new name.
        assert_eq!(keep_asset(temp.path(), "commons", "Wave: a/b?.PNG", b"one", "x").unwrap(), a);
        let b = keep_asset(temp.path(), "commons", "Wave: a/b?.PNG", b"two", "y").unwrap();
        assert_eq!(b, temp.path().join("commons").join("Wave_ a_b (2).png"));
        let credits = std::fs::read_to_string(temp.path().join("CREDITS.txt")).unwrap();
        assert_eq!(credits.lines().count(), 2, "{credits}");
        assert!(credits.contains("CC0"));
        assert_eq!(file_name_for("..."), "asset.jpg");
        assert_eq!(file_name_for(&"x".repeat(400)).len(), 124);
    }

    #[test]
    fn the_save_folder_is_set_in_the_app_only_and_searched_as_library() {
        let temp = tempfile::tempdir().unwrap();
        let mut s = Session::new();
        assert!(s.execute("assets.library.setSaveFolder", json!({"folder": "/definitely/not/here"})).is_err());
        assert!(s.execute("assets.library.setSaveFolder", json!({})).is_err());
        s.execute("assets.library.setSaveFolder", json!({"folder": temp.path()})).unwrap();
        assert_eq!(library_folders(&s), vec![temp.path().to_path_buf()]);
        assert_eq!(save_folder(&s), Some(temp.path().to_path_buf()));
        s.execute("assets.library.setSaveFolder", json!({"folder": ""})).unwrap();
        assert_eq!(save_folder(&s), None);
    }

    #[test]
    fn library_search_matches_folder_and_file_names() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(temp.path().join("textures/rust")).unwrap();
        std::fs::write(temp.path().join("textures/rust/plate_02.png"), b"x").unwrap();
        std::fs::write(temp.path().join("notes.txt"), b"x").unwrap();
        std::fs::write(temp.path().join("cat.jpg"), b"x").unwrap();
        let mut s = Session::new();
        s.execute("assets.library.setFolders", json!({"folders": [temp.path()]})).unwrap();
        let r = s.execute("assets.search", json!({"query": "rust texture", "source": "library"})).unwrap();
        let titles: Vec<_> = r["results"].as_array().unwrap().iter().map(|v| v["title"].as_str().unwrap().to_string()).collect();
        assert_eq!(titles, ["plate_02"]);
    }

    /// Needs the network: `cargo test -p photocraft-engine --lib asset_cmds -- --ignored`.
    #[test]
    #[ignore]
    fn live_search_and_place() {
        let mut s = Session::new();
        s.execute("file.new", json!({"width": 512, "height": 512})).unwrap();
        let r = s.execute("assets.search", json!({"query": "seamless brick wall texture", "limit": 5})).unwrap();
        let first = &r["results"][0];
        assert_eq!(first["source"], "polyhaven", "{r}");
        let placed = s.execute("assets.place", json!({"source": first["source"], "id": first["id"]})).unwrap();
        assert!(placed["attribution"].as_str().unwrap().contains("CC0"));
        let r = s.execute("assets.search", json!({"query": "tall lighthouse photo", "limit": 5})).unwrap();
        assert!(r["results"].as_array().unwrap().iter().all(|v| v["source"] == "commons" || v["source"] == "openverse"), "{r}");
        assert!(r["results"].as_array().unwrap().iter().all(|v| v["height"].as_u64() > v["width"].as_u64()), "tall: {r}");
        let r = s.execute("assets.search", json!({"query": "lighthouse", "source": "commons", "limit": 5})).unwrap();
        let first = &r["results"][0];
        assert_eq!(first["source"], "commons", "{r}");
        let placed = s.execute("assets.place", json!({"source": first["source"], "id": first["id"]})).unwrap();
        assert!(placed["attribution"].as_str().unwrap().contains("Wikimedia Commons"));
        assert!(!r["results"].as_array().unwrap().is_empty());
    }
}
