//! API 57: the `http` import linked for every client mod. A mod asks for a
//! GET of a host it listed in `http-hosts`; a small worker pool
//! fetches it, and the result returns to the mod through `http-events.response`
//! on its own event thread, from [`Mods::deliver_http`].
use super::*;
use bindings::horizon::mods::http::{HttpError, HttpOutcome, HttpResponse};
use std::collections::{HashMap, HashSet, VecDeque};
use std::error::Error as _;
use std::io::{self, Read};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use ureq::rustls::{
    self, ClientConfig,
    pki_types::{CertificateDer, PrivateKeyDer},
};

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "http-host",
    });
}

/// Decoded and raw body cap per response.
const BODY_CAP: u64 = 8 << 20;
/// Wire bytes a mod may download per hour.
const WIRE_BUDGET: u64 = 16 << 20;
const WINDOW: Duration = Duration::from_secs(3600);
const MINUTE: Duration = Duration::from_secs(60);
const RATE_PER_MINUTE: usize = 10;
const MAX_PENDING: usize = 8;
/// Shared workers. Each mod runs one request at a time (its wire budget is
/// checked before each fetch), so a stalled host delays only its own mod.
const HTTP_WORKERS: usize = 4;
/// Cached responses kept per mod, oldest out first.
const CACHE_ENTRIES: usize = 16;
/// Cached body bytes per mod.
const CACHE_BYTES: usize = 16 << 20;
/// `max-age` is clamped to this range (0 stays 0: no cache).
const MAX_AGE: std::ops::RangeInclusive<u32> = 30..=3600;
const CONNECT: Duration = Duration::from_secs(5);
const TOTAL: Duration = Duration::from_secs(20);
/// Legacy `fetch` header cap; API 82 `send` allows twice as many.
const MAX_HEADERS_FETCH: usize = 32;
const MAX_HEADERS_SEND: usize = 64;
const MAX_HEADER_BYTES: usize = 16 << 10;
const MAX_BODY: usize = 1 << 20;
const MAX_METHOD: usize = 32;
const MAX_REDIRECTS: u32 = 10;
const DEFAULT_REDIRECTS: u32 = 5;
const MAX_TLS_ROOTS: usize = 16;
const MAX_TLS_CHAIN: usize = 8;
const MAX_TLS_ITEM: usize = 64 << 10;
const MAX_TLS_TOTAL: usize = 256 << 10;

/// What the transport hands back before the body checks.
pub struct RawResponse {
    pub status: u16,
    pub gzip: bool,
    /// Wire bytes, read up to one past `BODY_CAP` so an oversize body shows.
    pub wire: Vec<u8>,
    /// A 3xx `Location` header, followed only by validated HTTPS targets.
    pub location: Option<String>,
}

/// Test seam: replaces the network so caps and decoding still run. `None`
/// from the fetcher means the request failed as offline.
pub type Fetcher = fn(&str) -> Option<RawResponse>;
static FETCHER: Mutex<Option<Fetcher>> = Mutex::new(None);

#[doc(hidden)]
pub fn set_http_fetcher(fetcher: Option<Fetcher>) {
    *FETCHER.lock().unwrap_or_else(|e| e.into_inner()) = fetcher;
}

/// The validated request an API 82 seam sees: method, URL, checked headers and body.
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

/// A request-aware test seam (API 82) for methods, headers and redirects.
pub type RequestFetcher = fn(&HttpRequest) -> Option<RawResponse>;
static REQUEST_FETCHER: Mutex<Option<RequestFetcher>> = Mutex::new(None);

#[doc(hidden)]
pub fn set_http_request_fetcher(fetcher: Option<RequestFetcher>) {
    *REQUEST_FETCHER.lock().unwrap_or_else(|e| e.into_inner()) = fetcher;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RedirectPolicy {
    None,
    ListedHosts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TlsVersion {
    Tls12,
    Tls13,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct TlsOptions {
    extra_roots: Vec<Vec<u8>>,
    client_certificate: Vec<Vec<u8>>,
    client_key: Option<Vec<u8>>,
    min_version: Option<TlsVersion>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RequestOptions {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: Option<Vec<u8>>,
    redirects: RedirectPolicy,
    max_redirects: u32,
    tls: Option<TlsOptions>,
    max_headers: usize,
}

struct ValidatedHeaders {
    forward: Vec<(String, String)>,
    accept_gzip: bool,
}

struct Job {
    id: u32,
    url: String,
    method: String,
    headers: Vec<(String, String)>,
    body: Option<Vec<u8>>,
    max_age: u32,
    allow: Vec<String>,
    redirects: RedirectPolicy,
    max_redirects: u32,
    tls: Option<Arc<ClientConfig>>,
    accept_gzip: bool,
    cancel: Arc<AtomicBool>,
    budget: Arc<Budget>,
    busy: Arc<AtomicBool>,
    reply: Sender<Done>,
}

/// Wire bytes charged in the last [`WINDOW`], a true rolling window shared with
/// the worker so in-flight requests count the moment they finish.
#[derive(Default)]
struct Budget(Mutex<VecDeque<(Instant, u64)>>);

impl Budget {
    fn used(&self, now: Instant) -> u64 {
        let mut q = self.0.lock().unwrap_or_else(|e| e.into_inner());
        while q
            .front()
            .is_some_and(|(t, _)| now.duration_since(*t) >= WINDOW)
        {
            q.pop_front();
        }
        q.iter().map(|(_, n)| n).sum()
    }

    fn charge(&self, at: Instant, bytes: u64) {
        if bytes > 0 {
            self.0
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push_back((at, bytes));
        }
    }
}

/// What a fetch cost on the wire, and what it produced.
struct Fetched {
    wire: u64,
    body: Result<Vec<u8>, HttpError>,
}

impl Fetched {
    fn failed(e: HttpError) -> Self {
        Self {
            wire: 0,
            body: Err(e),
        }
    }
}

struct Done {
    id: u32,
    url: String,
    max_age: u32,
    cached: bool,
    outcome: Result<Vec<u8>, HttpError>,
}

#[derive(Default)]
struct Queue {
    jobs: Mutex<std::collections::VecDeque<Job>>,
    ready: std::sync::Condvar,
}

impl Queue {
    fn lock(&self) -> std::sync::MutexGuard<'_, std::collections::VecDeque<Job>> {
        self.jobs.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn push(&self, job: Job) {
        self.lock().push_back(job);
        self.ready.notify_one();
    }

    /// The oldest job whose mod has no request running.
    fn take(&self) -> Job {
        let mut jobs = self.lock();
        loop {
            if let Some(i) = jobs.iter().position(|j| !j.busy.load(Ordering::SeqCst))
                && let Some(job) = jobs.remove(i)
            {
                job.busy.store(true, Ordering::SeqCst);
                return job;
            }
            jobs = self.ready.wait(jobs).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn release(&self, busy: &AtomicBool) {
        // Under the lock, so a waiting worker cannot miss the wake-up.
        let _jobs = self.lock();
        busy.store(false, Ordering::SeqCst);
        self.ready.notify_all();
    }
}

static WORKER: OnceLock<Arc<Queue>> = OnceLock::new();

fn worker() -> &'static Queue {
    WORKER.get_or_init(|| {
        let queue = Arc::new(Queue::default());
        for n in 0..HTTP_WORKERS {
            let queue = queue.clone();
            std::thread::Builder::new()
                .name(format!("horizon-http-{n}"))
                .spawn(move || {
                    loop {
                        let job = queue.take();
                        if job.cancel.load(Ordering::SeqCst) {
                            queue.release(&job.busy);
                            continue;
                        }
                        let outcome = if job.budget.used(Instant::now()) >= WIRE_BUDGET {
                            Err(HttpError::BudgetExhausted)
                        } else {
                            // A panicking fetcher must not kill the worker pool.
                            let allowance = WIRE_BUDGET - job.budget.used(Instant::now());
                            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                fetch_request(
                                    &job.url,
                                    &job.cancel,
                                    &job.method,
                                    &job.headers,
                                    job.body.as_deref(),
                                    allowance,
                                    &job.allow,
                                    job.redirects,
                                    job.max_redirects,
                                    job.tls.as_ref(),
                                    job.accept_gzip,
                                )
                            }))
                            .unwrap_or_else(|_| Fetched::failed(HttpError::Offline));
                            job.budget.charge(Instant::now(), r.wire);
                            r.body
                        };
                        queue.release(&job.busy);
                        let _ = job.reply.send(Done {
                            id: job.id,
                            url: job.url,
                            max_age: job.max_age,
                            cached: false,
                            outcome,
                        });
                    }
                })
                .expect("spawn an http worker");
        }
        queue
    })
}

#[cfg(test)]
fn fetch(url: &str, cancel: &AtomicBool, allowance: u64) -> Fetched {
    fetch_request(
        url,
        cancel,
        "GET",
        &[],
        None,
        allowance,
        &["example.com".to_owned()],
        RedirectPolicy::ListedHosts,
        DEFAULT_REDIRECTS,
        None,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
fn fetch_request(
    url: &str,
    cancel: &AtomicBool,
    method: &str,
    headers: &[(String, String)],
    body: Option<&[u8]>,
    allowance: u64,
    allow: &[String],
    redirects: RedirectPolicy,
    max_redirects: u32,
    tls: Option<&Arc<ClientConfig>>,
    accept_gzip: bool,
) -> Fetched {
    let mut url = url.to_owned();
    let mut method = method.to_owned();
    let mut headers = headers.to_vec();
    let mut tls = tls;
    let mut body = body.map(<[u8]>::to_vec);
    let mut visited = HashSet::new();
    visited.insert(url.clone());
    let mut hops = 0u32;
    let mut total_wire = 0u64;
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Fetched {
                wire: total_wire,
                body: Err(HttpError::Cancelled),
            };
        }
        let request_seam = *REQUEST_FETCHER.lock().unwrap_or_else(|e| e.into_inner());
        let legacy_seam = *FETCHER.lock().unwrap_or_else(|e| e.into_inner());
        let raw = if let Some(f) = request_seam {
            let request = HttpRequest {
                method: method.clone(),
                url: url.clone(),
                headers: headers.clone(),
                body: body.clone(),
            };
            match f(&request) {
                Some(raw) => raw,
                None => {
                    return Fetched {
                        wire: total_wire,
                        body: Err(HttpError::Offline),
                    };
                }
            }
        } else if let Some(f) = legacy_seam {
            match f(&url) {
                Some(raw) => raw,
                None => {
                    return Fetched {
                        wire: total_wire,
                        body: Err(HttpError::Offline),
                    };
                }
            }
        } else {
            let request = NetRequest {
                url: &url,
                method: &method,
                headers: &headers,
                body: body.as_deref(),
                accept_gzip,
                tls,
            };
            match fetch_net(&request, cancel, allowance.saturating_sub(total_wire)) {
                Ok(raw) => raw,
                Err((e, wire)) => {
                    return Fetched {
                        wire: total_wire + wire,
                        body: Err(e),
                    };
                }
            }
        };
        total_wire = total_wire.saturating_add(raw.wire.len() as u64);
        if total_wire > allowance {
            return Fetched {
                wire: allowance + 1,
                body: Err(HttpError::BudgetExhausted),
            };
        }
        if matches!(raw.status, 301 | 302 | 303 | 307 | 308) {
            let Some(location) = raw.location.as_deref() else {
                return Fetched {
                    wire: total_wire,
                    body: decode(raw),
                };
            };
            if redirects == RedirectPolicy::None
                || max_redirects == 0
                || hops >= max_redirects.min(MAX_REDIRECTS)
            {
                return Fetched {
                    wire: total_wire,
                    body: Err(bad_status(raw.status)),
                };
            }
            let base = match url::Url::parse(&url) {
                Ok(u) => u,
                Err(_) => {
                    return Fetched {
                        wire: total_wire,
                        body: Err(HttpError::InvalidUrl),
                    };
                }
            };
            let joined = match base.join(location.trim()) {
                Ok(u) => u,
                Err(_) => {
                    return Fetched {
                        wire: total_wire,
                        body: Err(HttpError::InvalidUrl),
                    };
                }
            };
            let next = match check_url(joined.as_str(), allow) {
                Ok(u) => u,
                Err(e) => {
                    return Fetched {
                        wire: total_wire,
                        body: Err(e),
                    };
                }
            };
            if !visited.insert(next.clone()) {
                return Fetched {
                    wire: total_wire,
                    body: Err(bad_status(raw.status)),
                };
            }
            let old_host = base.host_str().unwrap_or("").to_ascii_lowercase();
            let new_host = url::Url::parse(&next)
                .ok()
                .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
                .unwrap_or_default();
            let drops_body = raw.status == 303
                || matches!(raw.status, 301 | 302) && method.eq_ignore_ascii_case("POST");
            if drops_body {
                if !(raw.status == 303 && method.eq_ignore_ascii_case("HEAD")) {
                    method = "GET".to_owned();
                }
                body = None;
                headers.retain(|(name, _)| {
                    !matches!(
                        name.to_ascii_lowercase().as_str(),
                        "content-type"
                            | "content-length"
                            | "content-encoding"
                            | "transfer-encoding"
                    )
                });
            }
            if old_host != new_host {
                headers.clear();
                tls = None;
            }
            url = next;
            hops += 1;
            continue;
        }
        return Fetched {
            wire: total_wire,
            body: decode(raw),
        };
    }
}

/// The body checks: wire cap, gzip with a decoded cap, then the status.
fn decode(raw: RawResponse) -> Result<Vec<u8>, HttpError> {
    if raw.wire.len() as u64 > BODY_CAP {
        return Err(HttpError::TooLarge);
    }
    let body = if raw.gzip {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(&raw.wire[..])
            .take(BODY_CAP + 1)
            .read_to_end(&mut out)
            .map_err(|_| HttpError::BadStatus(raw.status))?;
        out
    } else {
        raw.wire
    };
    if body.len() as u64 > BODY_CAP {
        return Err(HttpError::TooLarge);
    }
    if !(200..300).contains(&raw.status) {
        return Err(bad_status(raw.status));
    }
    Ok(body)
}

/// Reads at most `BODY_CAP + 1` bytes (one past, so an oversize body shows),
/// chunk by chunk, so the cap holds while streaming and a cancel lands mid-body.
fn read_capped(
    r: impl Read,
    cancel: &AtomicBool,
    out: &mut Vec<u8>,
    cap: u64,
    over_cap: HttpError,
) -> Result<(), HttpError> {
    let mut r = r.take(cap + 1);
    let mut buf = [0u8; 16 << 10];
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(HttpError::Cancelled);
        }
        match r.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => {
                out.extend_from_slice(&buf[..n]);
                if out.len() as u64 > cap {
                    return Err(over_cap);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(io_error(&e)),
        }
    }
}

fn bad_status(code: u16) -> HttpError {
    if code == 429 {
        HttpError::TooManyRequests
    } else {
        HttpError::BadStatus(code)
    }
}

fn is_tchar(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

fn check_method(method: &str) -> Result<(), HttpError> {
    if method.is_empty()
        || method.len() > MAX_METHOD
        || !method.bytes().all(is_tchar)
        || method.eq_ignore_ascii_case("CONNECT")
    {
        return Err(HttpError::InvalidUrl);
    }
    Ok(())
}

/// Applies the header policy for both legacy `fetch` (32) and API 82 `send` (64).
/// Transport authority is never guest-controlled: Host must name the URL host,
/// Content-Length must match the body, Accept-Encoding may only ask for gzip or
/// identity, and framing/hop-by-hop headers are refused. Application headers
/// such as Authorization, Cookie and User-Agent pass through; redirect handling
/// drops all mod-supplied headers when the host changes.
fn validate_headers(
    url: &str,
    body: Option<&[u8]>,
    headers: Vec<(String, String)>,
    max_headers: usize,
) -> Result<ValidatedHeaders, HttpError> {
    if headers.len() > max_headers {
        return Err(HttpError::TooLarge);
    }
    let parsed = url::Url::parse(url).map_err(|_| HttpError::InvalidUrl)?;
    let expected_host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    let expected_len = body.map_or(0, |b| b.len() as u64);
    let mut forward = Vec::new();
    let mut total = 0usize;
    let mut accept_gzip = true;
    let mut saw_accept_encoding = false;
    let mut saw_host = false;
    let mut saw_length = false;
    for (name, value) in headers {
        if name.is_empty()
            || name.len() > 256
            || !name.bytes().all(is_tchar)
            || value.len() > 4096
            || value.bytes().any(|b| (b < 0x20 && b != b'\t') || b == 0x7f)
        {
            return Err(HttpError::InvalidUrl);
        }
        total += name.len() + value.len();
        if total > MAX_HEADER_BYTES {
            return Err(HttpError::TooLarge);
        }
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "host" => {
                if saw_host {
                    return Err(HttpError::InvalidUrl);
                }
                saw_host = true;
                let value = value.trim();
                let ok = match value.rsplit_once(':') {
                    Some((host, port)) => {
                        port == "443" && host.eq_ignore_ascii_case(&expected_host)
                    }
                    None => value.eq_ignore_ascii_case(&expected_host),
                };
                if !ok {
                    return Err(HttpError::InvalidUrl);
                }
            }
            "content-length" => {
                if saw_length {
                    return Err(HttpError::InvalidUrl);
                }
                saw_length = true;
                let declared: u64 = value.trim().parse().map_err(|_| HttpError::InvalidUrl)?;
                if declared != expected_len {
                    return Err(HttpError::InvalidUrl);
                }
            }
            "accept-encoding" => {
                let mut gzip = false;
                for part in value.split(',') {
                    let token = part
                        .split(';')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_ascii_lowercase();
                    match token.as_str() {
                        "gzip" | "x-gzip" | "*" => gzip = true,
                        "identity" => {}
                        _ => return Err(HttpError::InvalidUrl),
                    }
                }
                if saw_accept_encoding {
                    accept_gzip &= gzip;
                } else {
                    accept_gzip = gzip;
                    saw_accept_encoding = true;
                }
            }
            "transfer-encoding"
            | "connection"
            | "keep-alive"
            | "upgrade"
            | "te"
            | "trailer"
            | "proxy-connection"
            | "proxy-authorization" => return Err(HttpError::InvalidUrl),
            _ => forward.push((name, value)),
        }
    }
    Ok(ValidatedHeaders {
        forward,
        accept_gzip,
    })
}

fn validate_tls(options: &TlsOptions) -> Result<Arc<ClientConfig>, HttpError> {
    if options.extra_roots.len() > MAX_TLS_ROOTS || options.client_certificate.len() > MAX_TLS_CHAIN
    {
        return Err(HttpError::TooLarge);
    }
    let total = options
        .extra_roots
        .iter()
        .chain(options.client_certificate.iter())
        .map(Vec::len)
        .sum::<usize>()
        + options.client_key.as_ref().map_or(0, Vec::len);
    if total > MAX_TLS_TOTAL
        || options
            .extra_roots
            .iter()
            .chain(options.client_certificate.iter())
            .any(|c| c.len() > MAX_TLS_ITEM)
        || options
            .client_key
            .as_ref()
            .is_some_and(|k| k.len() > MAX_TLS_ITEM)
    {
        return Err(HttpError::TooLarge);
    }
    let mut roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    for root in &options.extra_roots {
        roots
            .add(CertificateDer::from(root.clone()))
            .map_err(|_| HttpError::TlsFailed)?;
    }
    let versions: &[&'static rustls::SupportedProtocolVersion] = match options.min_version {
        Some(TlsVersion::Tls13) => &[&rustls::version::TLS13],
        Some(TlsVersion::Tls12) | None => &[&rustls::version::TLS12, &rustls::version::TLS13],
    };
    let builder =
        ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_protocol_versions(versions)
            .map_err(|_| HttpError::TlsFailed)?
            .with_root_certificates(roots);
    let config = match (&options.client_certificate, &options.client_key) {
        (certs, None) if certs.is_empty() => builder.with_no_client_auth(),
        (certs, Some(key)) if !certs.is_empty() => {
            let chain: Vec<CertificateDer<'static>> =
                certs.iter().cloned().map(CertificateDer::from).collect();
            let key = PrivateKeyDer::try_from(key.clone()).map_err(|_| HttpError::TlsFailed)?;
            builder
                .with_client_auth_cert(chain, key)
                .map_err(|_| HttpError::TlsFailed)?
        }
        _ => return Err(HttpError::TlsFailed),
    };
    Ok(Arc::new(config))
}

struct NetRequest<'a> {
    url: &'a str,
    method: &'a str,
    headers: &'a [(String, String)],
    body: Option<&'a [u8]>,
    accept_gzip: bool,
    tls: Option<&'a Arc<ClientConfig>>,
}

/// The error side carries the wire bytes already read, so they still cost budget.
fn fetch_net(
    request: &NetRequest<'_>,
    cancel: &AtomicBool,
    allowance: u64,
) -> Result<RawResponse, (HttpError, u64)> {
    let blocked = Arc::new(AtomicBool::new(false));
    let seen = blocked.clone();
    let mut builder = ureq::AgentBuilder::new()
        .redirects(0)
        .https_only(true)
        .timeout_connect(CONNECT)
        .timeout(TOTAL)
        .resolver(move |netloc: &str| -> io::Result<Vec<SocketAddr>> {
            let addrs: Vec<SocketAddr> = netloc.to_socket_addrs()?.collect();
            // Fail closed: one private address among the answers is enough to refuse.
            if addrs.iter().any(|a| blocked_address(a.ip())) {
                seen.store(true, Ordering::SeqCst);
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "blocked address",
                ));
            }
            Ok(addrs)
        });
    if let Some(tls) = request.tls {
        builder = builder.tls_config(tls.clone());
    }
    let agent = builder.build();
    let mut req = agent.request(request.method, request.url);
    req = req.set(
        "Accept-Encoding",
        if request.accept_gzip {
            "gzip"
        } else {
            "identity"
        },
    );
    if !request
        .headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("user-agent"))
    {
        req = req.set("User-Agent", "horizon-mods");
    }
    for (name, value) in request.headers {
        req = req.set(name, value);
    }
    let resp = match if let Some(body) = request.body {
        req.send_bytes(body)
    } else {
        req.call()
    } {
        Ok(resp) => resp,
        Err(ureq::Error::Status(code, _)) => return Err((bad_status(code), 0)),
        Err(ureq::Error::Transport(t)) => {
            let e = if blocked.load(Ordering::SeqCst) {
                HttpError::BlockedAddress
            } else {
                transport_error(&t)
            };
            return Err((e, 0));
        }
    };
    let status = resp.status();
    let location = resp.header("Location").map(str::to_owned);
    let gzip = resp
        .header("Content-Encoding")
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("gzip"));
    // A 3xx (handled by fetch_request) or 1xx is a refusal: its body is never read.
    if !(200..300).contains(&status) {
        return Ok(RawResponse {
            status,
            gzip: false,
            wire: Vec::new(),
            location,
        });
    }
    let mut wire = Vec::new();
    let cap = BODY_CAP.min(allowance);
    let over_cap = if allowance <= BODY_CAP {
        HttpError::BudgetExhausted
    } else {
        HttpError::TooLarge
    };
    match read_capped(resp.into_reader(), cancel, &mut wire, cap, over_cap) {
        Ok(()) => Ok(RawResponse {
            status,
            gzip,
            wire,
            location: None,
        }),
        Err(e) => Err((e, wire.len() as u64)),
    }
}

fn transport_error(t: &ureq::Transport) -> HttpError {
    match t.kind() {
        ureq::ErrorKind::InvalidUrl
        | ureq::ErrorKind::UnknownScheme
        | ureq::ErrorKind::InsecureRequestHttpsOnly => HttpError::InvalidUrl,
        // Redirects are refused (redirects 0): report the 3xx as the status.
        ureq::ErrorKind::TooManyRedirects => HttpError::BadStatus(302),
        _ => match t.source().and_then(|s| s.downcast_ref::<io::Error>()) {
            Some(e) => io_error(e),
            None => HttpError::Offline,
        },
    }
}

fn io_error(e: &io::Error) -> HttpError {
    match e.kind() {
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => HttpError::Timeout,
        // rustls reports a bad certificate or handshake as invalid data.
        io::ErrorKind::InvalidData => HttpError::TlsFailed,
        _ => HttpError::Offline,
    }
}

/// Private, loopback, link-local, CGNAT, benchmark, multicast, reserved and
/// NAT64/6to4 ranges, for IPv4 and IPv6 (and the IPv4 inside a mapped address).
pub(super) fn blocked_address(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => blocked_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return blocked_v4(v4);
            }
            let s = v6.segments();
            s[..6] == [0; 6] // ::/96: unspecified, ::1 and IPv4-compatible ::a.b.c.d
                || v6.is_multicast()
                || (s[..4] == [0; 4] && s[4] == 0xffff && s[5] == 0) // ::ffff:0:a.b.c.d (SIIT)
                || (s[0] == 0x100 && s[1..4] == [0; 3]) // 100::/64 discard
                || (s[0] == 0x2001 && (s[1] == 0 || s[1] == 0xdb8)) // Teredo, documentation
                || (s[0] == 0x3fff && s[1] & 0xf000 == 0) // 3fff::/20 documentation
                || s[0] & 0xfe00 == 0xfc00 // unique local fc00::/7
                || s[0] & 0xffc0 == 0xfe80 // link-local fe80::/10
                || s[0] & 0xffc0 == 0xfec0 // site-local fec0::/10
                || (s[0] == 0x64 && s[1] == 0xff9b) // NAT64 64:ff9b::/96
                || s[0] == 0x2002 // 6to4 embeds an IPv4 address
        }
    }
}

fn blocked_v4(a: Ipv4Addr) -> bool {
    let o = a.octets();
    a.is_private()
        || a.is_loopback()
        || a.is_link_local()
        || a.is_broadcast()
        || a.is_unspecified()
        || a.is_multicast()
        || a.is_documentation()
        || o[0] == 0 // 0.0.0.0/8
        || (o[0] == 192 && o[1] == 0 && o[2] == 0) // 192.0.0.0/24 IETF protocol
        || (o[0] == 192 && o[1] == 88 && o[2] == 99) // 192.88.99.0/24 6to4 relay
        || (o[0] == 100 && o[1] & 0xc0 == 64) // 100.64.0.0/10 carrier-grade NAT
        || (o[0] == 198 && o[1] & 0xfe == 18) // 198.18.0.0/15 benchmarking
        || o[0] >= 240 // 240.0.0.0/4 reserved
}

/// The URL check before any request: `https://` literally, no control
/// characters, backslashes or percent-escapes in the authority, a plain DNS
/// name (no IP literal), no userinfo, fragment or non-default port, and a host
/// the manifest listed, matched exactly (the parser has lowercased it and
/// punycoded it; a trailing dot or a subdomain does not match). Returns the
/// normalized URL, the only string the request and the cache ever use.
fn check_url(url: &str, allow: &[String]) -> Result<String, HttpError> {
    let rest = url
        .get(..8)
        .filter(|p| p.eq_ignore_ascii_case("https://"))
        .map(|_| &url[8..])
        .ok_or(HttpError::InvalidUrl)?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if url.len() > 2048
        || url.bytes().any(|b| b.is_ascii_control() || b == b'\\')
        || authority.contains('%')
    {
        return Err(HttpError::InvalidUrl);
    }
    let u = url::Url::parse(url).map_err(|_| HttpError::InvalidUrl)?;
    if u.scheme() != "https"
        || !u.username().is_empty()
        || u.password().is_some()
        || u.port().is_some()
        || u.fragment().is_some()
    {
        return Err(HttpError::InvalidUrl);
    }
    let Some(url::Host::Domain(host)) = u.host() else {
        return Err(HttpError::InvalidUrl);
    };
    if !allow.iter().any(|h| h == host) {
        return Err(HttpError::HostNotListed);
    }
    Ok(u.into())
}

/// One mod's http state: its allowlist, pending requests, cache, and budgets.
pub(super) struct HttpState {
    allow: Vec<String>,
    next_id: u32,
    pending: HashMap<u32, Arc<AtomicBool>>,
    cache: Vec<(String, Instant, Vec<u8>)>,
    rate: VecDeque<Instant>,
    budget: Arc<Budget>,
    tx: Sender<Done>,
    rx: Receiver<Done>,
    streams: HashMap<u32, Vec<u8>>,
    chunked: std::collections::HashSet<u32>,
    stream_offsets: HashMap<u32, usize>,
    /// Set while a worker runs one of this mod's requests.
    busy: Arc<AtomicBool>,
}

impl Drop for HttpState {
    /// A mod turned off or unloaded cancels what it queued.
    fn drop(&mut self) {
        for flag in self.pending.values() {
            flag.store(true, Ordering::SeqCst);
        }
    }
}

impl HttpState {
    pub fn new(allow: Vec<String>) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            allow,
            next_id: 0,
            pending: HashMap::new(),
            cache: Vec::new(),
            rate: VecDeque::new(),
            budget: Arc::default(),
            tx,
            rx,
            streams: HashMap::new(),
            chunked: std::collections::HashSet::new(),
            stream_offsets: HashMap::new(),
            busy: Arc::new(AtomicBool::new(false)),
        }
    }

    fn request(&mut self, url: &str, max_age: u32) -> Result<u32, HttpError> {
        self.request_full(url, max_age, "GET", Vec::new(), None)
    }

    fn request_full(
        &mut self,
        url: &str,
        max_age: u32,
        method: &str,
        headers: Vec<(String, String)>,
        body: Option<Vec<u8>>,
    ) -> Result<u32, HttpError> {
        self.request_extended(
            RequestOptions {
                method: method.to_owned(),
                url: url.to_owned(),
                headers,
                body,
                redirects: RedirectPolicy::ListedHosts,
                max_redirects: DEFAULT_REDIRECTS,
                tls: None,
                max_headers: MAX_HEADERS_FETCH,
            },
            max_age,
        )
    }

    fn request_extended(
        &mut self,
        options: RequestOptions,
        max_age: u32,
    ) -> Result<u32, HttpError> {
        if self.pending.len() >= MAX_PENDING {
            return Err(HttpError::QueueFull);
        }
        let url = check_url(&options.url, &self.allow)?;
        check_method(&options.method)?;
        if options.body.as_ref().is_some_and(|b| b.len() > MAX_BODY) {
            return Err(HttpError::TooLarge);
        }
        if options.method.eq_ignore_ascii_case("GET")
            && options.body.as_ref().is_some_and(|b| !b.is_empty())
        {
            return Err(HttpError::InvalidUrl);
        }
        let headers = validate_headers(
            &url,
            options.body.as_deref(),
            options.headers,
            options.max_headers,
        )?;
        let tls = match &options.tls {
            Some(tls) => Some(validate_tls(tls)?),
            None => None,
        };
        let max_age = if max_age == 0 {
            0
        } else {
            max_age.clamp(*MAX_AGE.start(), *MAX_AGE.end())
        };
        let now = Instant::now();
        let id = loop {
            self.next_id = self.next_id.wrapping_add(1);
            if !self.pending.contains_key(&self.next_id) {
                break self.next_id;
            }
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let fresh = Duration::from_secs(u64::from(max_age));
        let cacheable =
            options.method == "GET" && headers.forward.is_empty() && options.body.is_none();
        let hit = self
            .cache
            .iter()
            .find(|(u, at, _)| {
                cacheable && max_age > 0 && u == &url && now.duration_since(*at) < fresh
            })
            .map(|(_, _, body)| body.clone());
        if let Some(body) = hit {
            // A cache hit costs no budget or rate; it answers on the next tick.
            let done = Done {
                id,
                url: url.clone(),
                max_age,
                cached: true,
                outcome: Ok(body),
            };
            self.pending.insert(id, cancel);
            let _ = self.tx.send(done);
            return Ok(id);
        }
        if self.budget.used(now) >= WIRE_BUDGET {
            return Err(HttpError::BudgetExhausted);
        }
        self.rate.retain(|t| now.duration_since(*t) < MINUTE);
        if self.rate.len() >= RATE_PER_MINUTE {
            return Err(HttpError::TooManyRequests);
        }
        worker().push(Job {
            id,
            url: url.clone(),
            method: options.method,
            headers: headers.forward,
            body: options.body,
            max_age,
            allow: self.allow.clone(),
            redirects: options.redirects,
            max_redirects: options.max_redirects.min(MAX_REDIRECTS),
            tls,
            accept_gzip: headers.accept_gzip,
            cancel: cancel.clone(),
            budget: self.budget.clone(),
            busy: self.busy.clone(),
            reply: self.tx.clone(),
        });
        self.rate.push_back(now);
        self.pending.insert(id, cancel);
        Ok(id)
    }

    /// Cancelling drops the id from pending; a result that arrives later is ignored.
    fn cancel(&mut self, id: u32) -> bool {
        let mut found = self.streams.remove(&id).is_some();
        found |= self.chunked.remove(&id);
        found |= self.stream_offsets.remove(&id).is_some();
        match self.pending.remove(&id) {
            Some(flag) => {
                flag.store(true, Ordering::SeqCst);
                true
            }
            None => found,
        }
    }

    /// Turns a worker result into the outcome to deliver, or nothing if it was cancelled.
    fn finish(&mut self, done: Done) -> Option<(u32, HttpOutcome)> {
        self.pending.remove(&done.id)?;
        let outcome = match done.outcome {
            Ok(body) => {
                if !done.cached && done.max_age > 0 && body.len() <= CACHE_BYTES {
                    self.cache.retain(|(u, _, _)| *u != done.url);
                    let mut held: usize = self.cache.iter().map(|(_, _, b)| b.len()).sum();
                    while !self.cache.is_empty()
                        && (self.cache.len() >= CACHE_ENTRIES || held + body.len() > CACHE_BYTES)
                    {
                        held -= self.cache.remove(0).2.len();
                    }
                    self.cache.push((done.url, Instant::now(), body.clone()));
                }
                HttpOutcome::Ok(HttpResponse {
                    body,
                    from_cache: done.cached,
                })
            }
            Err(e) => HttpOutcome::Failed(e),
        };
        Some((done.id, outcome))
    }

    fn drain(&mut self) -> Vec<(u32, HttpOutcome)> {
        let mut out = Vec::new();
        while let Ok(done) = self.rx.try_recv() {
            out.extend(self.finish(done));
        }
        out
    }

    fn read(&self, id: u32, offset: u32, len: u32) -> Option<Vec<u8>> {
        let body = self.streams.get(&id)?;
        let start = offset as usize;
        if start >= body.len() || len == 0 {
            return None;
        }
        let end = start
            .saturating_add(len.min(64 << 10) as usize)
            .min(body.len());
        Some(body[start..end].to_vec())
    }
}

/// The mod's `http-events.response` export, if it has one.
#[derive(Default)]
pub(super) struct HttpCallbacks {
    response: Option<TypedFunc<(u32, GuestOutcome), ()>>,
    chunk: Option<TypedFunc<(u32, u32, Vec<u8>, bool), ()>>,
}

/// The export's copy of the `http` outcome types (see horizon.wit `http-events`).
type GuestOutcome = bindings::exports::horizon::mods::http_events::HttpOutcome;

fn to_guest(outcome: HttpOutcome) -> GuestOutcome {
    use bindings::exports::horizon::mods::http_events::{
        HttpError as E, HttpOutcome as O, HttpResponse as R,
    };
    fn error(e: HttpError) -> E {
        match e {
            HttpError::InvalidUrl => E::InvalidUrl,
            HttpError::HostNotListed => E::HostNotListed,
            HttpError::BlockedAddress => E::BlockedAddress,
            HttpError::BadStatus(status) => E::BadStatus(status),
            HttpError::TlsFailed => E::TlsFailed,
            HttpError::Timeout => E::Timeout,
            HttpError::TooLarge => E::TooLarge,
            HttpError::TooManyRequests => E::TooManyRequests,
            HttpError::BudgetExhausted => E::BudgetExhausted,
            HttpError::QueueFull => E::QueueFull,
            HttpError::Offline => E::Offline,
            HttpError::Cancelled => E::Cancelled,
        }
    }
    match outcome {
        HttpOutcome::Ok(r) => O::Ok(R {
            body: r.body,
            from_cache: r.from_cache,
        }),
        HttpOutcome::Failed(e) => O::Failed(error(e)),
    }
}

fn chunk_result(outcome: HttpOutcome, has_chunk: bool) -> Result<HttpResponse, HttpOutcome> {
    match outcome {
        HttpOutcome::Ok(response) if has_chunk => Ok(response),
        HttpOutcome::Ok(_) => Err(HttpOutcome::Failed(HttpError::Offline)),
        failed => Err(failed),
    }
}

impl HttpCallbacks {
    pub fn new(store: &mut Store<State>, instance: &Instance) -> Self {
        let response = instance
            .get_export_index(&mut *store, None, "horizon:mods/http-events@0.1.0")
            .and_then(|interface| {
                instance.get_export_index(&mut *store, Some(&interface), "response")
            })
            .and_then(|index| instance.get_typed_func(&mut *store, index).ok());
        let chunk = instance
            .get_export_index(&mut *store, None, "horizon:mods/http-chunk-events@0.1.0")
            .and_then(|interface| instance.get_export_index(&mut *store, Some(&interface), "chunk"))
            .and_then(|index| instance.get_typed_func(&mut *store, index).ok());
        Self { response, chunk }
    }
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    bindings::horizon::mods::http::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

impl bindings::horizon::mods::http::Host for State {
    fn get(&mut self, url: String, max_age_seconds: u32) -> Result<u32, HttpError> {
        self.http.request(&url, max_age_seconds)
    }

    fn cancel(&mut self, id: u32) -> bool {
        self.http.cancel(id)
    }

    fn fetch(
        &mut self,
        request: bindings::horizon::mods::http::Request,
        max_age_seconds: u32,
    ) -> Result<u32, HttpError> {
        let method = match request.method {
            bindings::horizon::mods::http::Method::Get => "GET",
            bindings::horizon::mods::http::Method::Post => "POST",
            bindings::horizon::mods::http::Method::Put => "PUT",
        };
        let id = self.http.request_full(
            &request.url,
            max_age_seconds,
            method,
            request.headers,
            request.body,
        )?;
        self.http.chunked.insert(id);
        Ok(id)
    }

    fn send(
        &mut self,
        request: bindings::horizon::mods::http::SendRequest,
        max_age_seconds: u32,
    ) -> Result<u32, HttpError> {
        let redirects = match request.redirects {
            bindings::horizon::mods::http::RedirectPolicy::None => RedirectPolicy::None,
            bindings::horizon::mods::http::RedirectPolicy::ListedHosts => {
                RedirectPolicy::ListedHosts
            }
        };
        let tls = request.tls.map(|tls| TlsOptions {
            extra_roots: tls.extra_roots,
            client_certificate: tls.client_certificate,
            client_key: tls.client_key,
            min_version: tls.min_version.map(|v| match v {
                bindings::horizon::mods::http::TlsVersion::Tls12 => TlsVersion::Tls12,
                bindings::horizon::mods::http::TlsVersion::Tls13 => TlsVersion::Tls13,
            }),
        });
        let id = self.http.request_extended(
            RequestOptions {
                method: request.method,
                url: request.url,
                headers: request.headers,
                body: request.body,
                redirects,
                max_redirects: request.max_redirects,
                tls,
                max_headers: MAX_HEADERS_SEND,
            },
            max_age_seconds,
        )?;
        self.http.chunked.insert(id);
        Ok(id)
    }

    fn read(&mut self, id: u32, offset: u32, len: u32) -> Option<Vec<u8>> {
        self.http.read(id, offset, len)
    }
}

impl Mods {
    /// Hands finished requests to their mods, in load order, on the game thread.
    pub(super) fn deliver_http(&mut self) {
        for i in 0..self.entries.len() {
            let ready = match self.entries[i].run.as_mut() {
                Some(run) => run.store.data_mut().http.drain(),
                None => continue,
            };
            for (id, outcome) in ready {
                if self.entries[i].run.is_none() {
                    break;
                }
                let (chunked, response) = {
                    let run = self.entries[i].run.as_mut().expect("run remains loaded");
                    (
                        run.store.data_mut().http.chunked.remove(&id),
                        run.http.response,
                    )
                };
                if chunked {
                    let has_chunk = self.entries[i]
                        .run
                        .as_ref()
                        .is_some_and(|run| run.http.chunk.is_some());
                    match chunk_result(outcome, has_chunk) {
                        Ok(response_body) => {
                            let run = self.entries[i].run.as_mut().expect("run remains loaded");
                            run.store
                                .data_mut()
                                .http
                                .streams
                                .insert(id, response_body.body);
                            run.store.data_mut().http.stream_offsets.insert(id, 0);
                        }
                        Err(failed) => {
                            if let Some(response) = response {
                                self.call(i, FUEL_EVENT, |run| {
                                    response.call(&mut run.store, (id, to_guest(failed)))
                                });
                            }
                        }
                    }
                } else if let Some(response) = response {
                    self.call(i, FUEL_EVENT, |run| {
                        response.call(&mut run.store, (id, to_guest(outcome)))
                    });
                }
            }
            let Some(chunk) = self.entries[i].run.as_ref().and_then(|r| r.http.chunk) else {
                continue;
            };
            let mut delivered = 0usize;
            loop {
                let next = {
                    let run = self.entries[i].run.as_mut().expect("run remains loaded");
                    let http = &mut run.store.data_mut().http;
                    let Some((&id, body)) = http.streams.iter().next() else {
                        break;
                    };
                    let offset = *http.stream_offsets.get(&id).unwrap_or(&0);
                    if offset >= body.len() && !body.is_empty() {
                        http.streams.remove(&id);
                        http.stream_offsets.remove(&id);
                        continue;
                    }
                    if body.is_empty() {
                        http.streams.remove(&id);
                        http.stream_offsets.remove(&id);
                        Some((id, 0, Vec::new(), true))
                    } else {
                        let count = (body.len() - offset)
                            .min(64 << 10)
                            .min((1 << 20) - delivered);
                        let data = body[offset..offset + count].to_vec();
                        let done = offset + count == body.len();
                        http.stream_offsets.insert(id, offset + count);
                        Some((id, offset as u32, data, done))
                    }
                };
                let Some((id, offset, data, done)) = next else {
                    break;
                };
                delivered += data.len();
                self.call(i, FUEL_EVENT, |run| {
                    chunk.call(&mut run.store, (id, offset, data, done))
                });
                if self.entries[i].run.is_none() || delivered >= 1 << 20 {
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fetcher seam is process-wide, so the tests that set it run one at a time.
    static SEAM: Mutex<()> = Mutex::new(());

    fn ok(_: &str) -> Option<RawResponse> {
        Some(RawResponse {
            status: 200,
            gzip: false,
            wire: b"hi".to_vec(),
            location: None,
        })
    }

    static NO: AtomicBool = AtomicBool::new(false);

    static GZ: OnceLock<Vec<u8>> = OnceLock::new();

    fn gz_seam(_: &str) -> Option<RawResponse> {
        Some(RawResponse {
            status: 200,
            gzip: true,
            wire: GZ.get()?.clone(),
            location: None,
        })
    }

    fn allow() -> Vec<String> {
        vec!["example.com".to_owned()]
    }

    /// Drains until nothing is pending, so the worker's answers land in order.
    fn settle(st: &mut HttpState) -> Vec<(u32, HttpOutcome)> {
        let mut out = Vec::new();
        for _ in 0..2000 {
            out.extend(st.drain());
            if st.pending.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        out
    }

    #[test]
    fn url_must_be_https_default_port_and_listed() {
        let a = allow();
        assert!(matches!(
            check_url("http://example.com/x", &a),
            Err(HttpError::InvalidUrl)
        ));
        assert!(matches!(
            check_url("https://example.com:8443/x", &a),
            Err(HttpError::InvalidUrl)
        ));
        assert!(matches!(
            check_url("https://user@example.com/x", &a),
            Err(HttpError::InvalidUrl)
        ));
        assert!(matches!(
            check_url("https://other.com/x", &a),
            Err(HttpError::HostNotListed)
        ));
        assert!(check_url("https://example.com/x", &a).is_ok());
    }

    #[test]
    fn host_match_is_exact_and_url_tricks_fail() {
        let a = allow();
        let not_listed = [
            "https://api.example.com/x",      // subdomain
            "https://example.com.evil.com/x", // suffix
            "https://evilexample.com/x",      // prefix
            "https://example.com./x",         // trailing dot
            "https://example.com../x",
            "https://ex\u{430}mple.com/x", // cyrillic a: punycode, not listed
            "https://xn--exmple-cua.com/x",
            "https://example.com@evil.com/x", // real host is evil.com
            "https://evil.com#@example.com/",
            "https://evil.com?@example.com/",
        ];
        for u in not_listed {
            assert!(
                matches!(
                    check_url(u, &a),
                    Err(HttpError::HostNotListed | HttpError::InvalidUrl)
                ),
                "{u}"
            );
        }
        // Case folds in the parser; the listed name is the lowercase one.
        assert!(check_url("https://EXAMPLE.COM/x", &a).is_ok());
        assert!(check_url("HTTPS://Example.Com/x?q=1", &a).is_ok());
        assert!(check_url("https://example.com:443/x", &a).is_ok());
        let invalid = [
            "https://example.com\\@evil.com/", // backslash
            "https://example.com\\evil.com/",
            "https://exam%70le.com/x", // percent-encoded host
            "https://example.com/x#frag",
            "https://example.com/\nx",
            "https://example.com/\tx",
            "https:example.com/x", // not literally https://
            "https:/example.com/x",
            "ftp://example.com/x",
            "file:///etc/passwd",
            "https://:pw@example.com/",
            "https://user:pw@example.com/",
            "https://example.com:0/",
            "https://example.com:80/",
            "https://[::1]/",
            "https://127.0.0.1/",
            "https://0x7f.1/",
            "https://2130706433/",
            "https:///",
            "https://",
            "",
            "https://example.com/\u{0}",
        ];
        for u in invalid {
            assert!(
                matches!(
                    check_url(u, &a),
                    Err(HttpError::InvalidUrl | HttpError::HostNotListed)
                ),
                "{u}"
            );
        }
        // IP literals never pass even when someone lists them (the manifest forbids it too).
        let ips = vec!["127.0.0.1".to_owned(), "::1".to_owned(), "[::1]".to_owned()];
        assert!(matches!(
            check_url("https://127.0.0.1/", &ips),
            Err(HttpError::InvalidUrl)
        ));
        assert!(matches!(
            check_url("https://[::1]/", &ips),
            Err(HttpError::InvalidUrl)
        ));
        let long = format!("https://example.com/{}", "a".repeat(3000));
        assert!(matches!(check_url(&long, &a), Err(HttpError::InvalidUrl)));
    }

    #[test]
    fn check_url_returns_the_normalized_url() {
        let a = allow();
        assert_eq!(
            check_url("HTTPS://EXAMPLE.com:443/x?q=1", &a).unwrap(),
            "https://example.com/x?q=1"
        );
    }

    #[test]
    fn blocklist_covers_private_and_mapped_ranges() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "192.168.0.9",
            "169.254.1.1",
            "100.64.0.1",
            "198.18.0.1",
            "240.0.0.1",
            "::1",
            "fc00::1",
            "fe80::1",
            "::ffff:10.0.0.1",
            "64:ff9b::808:808",
            "0.0.0.0",
            "0.1.2.3",
            "255.255.255.255",
            "224.0.0.1",
            "100.127.255.254", // top of CGNAT (Tailscale 100.64/10)
            "192.0.0.8",
            "192.88.99.1",
            "203.0.113.5",
            "172.16.0.1",
            "172.31.255.255",
            "::",
            "::127.0.0.1", // IPv4-compatible
            "::ffff:127.0.0.1",
            "::ffff:100.64.0.1",
            "::ffff:169.254.169.254",
            "::ffff:0:7f00:1", // SIIT
            "ff02::1",
            "fd12:3456::1",
            "fdff::1",
            "febf::1",
            "fec0::1",
            "2001:db8::1",
            "2001::1",
            "2002:7f00:1::1",
            "100::1",
        ] {
            assert!(
                blocked_address(ip.parse().unwrap()),
                "{ip} should be blocked"
            );
        }
        for ip in [
            "8.8.8.8",
            "1.1.1.1",
            "100.63.255.255", // just under CGNAT
            "100.128.0.1",    // just over
            "172.15.0.1",
            "172.32.0.1",
            "198.17.0.1",
            "198.20.0.1",
            "2606:4700::1111",
            "::ffff:8.8.8.8",
        ] {
            assert!(!blocked_address(ip.parse().unwrap()), "{ip} should pass");
        }
    }

    #[test]
    fn gzip_bodies_decode_and_oversize_is_refused() {
        let _g = SEAM.lock().unwrap_or_else(|e| e.into_inner());
        use std::io::Write;
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(b"{\"ok\":true}").unwrap();
        let gz = enc.finish().unwrap();
        let _ = GZ.set(gz.clone());
        set_http_fetcher(Some(gz_seam));
        let f = fetch("https://example.com/a", &NO, WIRE_BUDGET);
        let (body, wire) = (f.body.ok().unwrap(), f.wire);
        assert_eq!(body, b"{\"ok\":true}");
        assert_eq!(wire, gz.len() as u64);
        set_http_fetcher(Some(|_| None));
        assert!(matches!(
            fetch("https://example.com/a", &NO, WIRE_BUDGET).body.err(),
            Some(HttpError::Offline)
        ));
        set_http_fetcher(Some(|_| {
            Some(RawResponse {
                status: 200,
                gzip: false,
                wire: vec![0; (BODY_CAP + 1) as usize],
                location: None,
            })
        }));
        assert!(matches!(
            fetch("https://example.com/a", &NO, WIRE_BUDGET).body.err(),
            Some(HttpError::TooLarge)
        ));
        set_http_fetcher(Some(|_| {
            Some(RawResponse {
                status: 503,
                gzip: false,
                wire: Vec::new(),
                location: None,
            })
        }));
        assert!(matches!(
            fetch("https://example.com/a", &NO, WIRE_BUDGET).body.err(),
            Some(HttpError::BadStatus(503))
        ));
        set_http_fetcher(None);
    }

    #[test]
    fn rate_pending_and_budget_refuse_before_the_worker() {
        let _g = SEAM.lock().unwrap_or_else(|e| e.into_inner());
        set_http_fetcher(Some(ok));
        let mut st = HttpState::new(allow());
        for n in 0..RATE_PER_MINUTE {
            let url = format!("https://example.com/{n}");
            st.request(&url, 0).expect("within the rate");
            let got = settle(&mut st);
            assert!(matches!(got.as_slice(), [(_, HttpOutcome::Ok(_))]));
        }
        assert!(matches!(
            st.request("https://example.com/x", 0),
            Err(HttpError::TooManyRequests)
        ));
        set_http_fetcher(None);

        let mut st = HttpState::new(allow());
        st.budget.charge(Instant::now(), WIRE_BUDGET);
        assert!(matches!(
            st.request("https://example.com/y", 0),
            Err(HttpError::BudgetExhausted)
        ));

        let mut st = HttpState::new(allow());
        st.pending = (1..=MAX_PENDING as u32)
            .map(|i| (i, Arc::new(AtomicBool::new(false))))
            .collect();
        assert!(matches!(
            st.request("https://example.com/z", 0),
            Err(HttpError::QueueFull)
        ));
    }

    #[test]
    fn cache_serves_repeat_without_budget_and_cancel_drops_the_answer() {
        let _g = SEAM.lock().unwrap_or_else(|e| e.into_inner());
        set_http_fetcher(Some(ok));
        let mut st = HttpState::new(allow());
        let id = st.request("https://example.com/c", 60).unwrap();
        assert!(
            matches!(settle(&mut st).as_slice(), [(i, HttpOutcome::Ok(r))] if *i == id && !r.from_cache)
        );
        let again = st.request("https://example.com/c", 60).unwrap();
        assert!(
            matches!(settle(&mut st).as_slice(), [(i, HttpOutcome::Ok(r))] if *i == again && r.from_cache)
        );

        let gone = st.request("https://example.com/d", 0).unwrap();
        assert!(st.cancel(gone));
        assert!(!st.cancel(gone));
        assert!(settle(&mut st).is_empty());
        set_http_fetcher(None);
    }

    fn raw(status: u16, gzip: bool, wire: Vec<u8>) -> RawResponse {
        RawResponse {
            status,
            gzip,
            wire,
            location: None,
        }
    }

    #[test]
    fn decode_caps_decoded_size_and_checks_status() {
        use std::io::Write;
        // A gzip bomb: a few KiB on the wire, 9 MiB decoded.
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        enc.write_all(&vec![0u8; (BODY_CAP + (1 << 20)) as usize])
            .unwrap();
        let bomb = enc.finish().unwrap();
        assert!((bomb.len() as u64) < BODY_CAP / 100);
        assert!(matches!(
            decode(raw(200, true, bomb)),
            Err(HttpError::TooLarge)
        ));
        // Exactly at the cap is fine, one over is not.
        let at = vec![1u8; BODY_CAP as usize];
        assert_eq!(
            decode(raw(200, false, at.clone())).unwrap().len() as u64,
            BODY_CAP
        );
        let mut over = at;
        over.push(1);
        assert!(matches!(
            decode(raw(200, false, over)),
            Err(HttpError::TooLarge)
        ));
        // Garbage that claims gzip is an error, not a panic.
        assert!(decode(raw(200, true, b"not gzip".to_vec())).is_err());
        assert!(decode(raw(200, true, Vec::new())).is_err());
        assert!(matches!(
            decode(raw(302, false, Vec::new())),
            Err(HttpError::BadStatus(302))
        ));
        assert!(matches!(
            decode(raw(404, false, b"x".to_vec())),
            Err(HttpError::BadStatus(404))
        ));
        assert!(matches!(
            decode(raw(429, false, Vec::new())),
            Err(HttpError::TooManyRequests)
        ));
        assert!(matches!(
            decode(raw(199, false, Vec::new())),
            Err(HttpError::BadStatus(199))
        ));
    }

    #[test]
    fn read_capped_stops_at_the_cap_while_streaming() {
        // An endless body: the reader detects one byte past the cap without buffering forever.
        let mut out = Vec::new();
        assert!(matches!(
            read_capped(io::repeat(7), &NO, &mut out, BODY_CAP, HttpError::TooLarge),
            Err(HttpError::TooLarge)
        ));
        assert_eq!(out.len() as u64, BODY_CAP + 1);
        let mut small = Vec::new();
        read_capped(&b"abc"[..], &NO, &mut small, BODY_CAP, HttpError::TooLarge).unwrap();
        assert_eq!(small, b"abc");
    }

    #[test]
    fn partial_wire_budget_stops_after_one_over_allowance() {
        let budget = Budget::default();
        let now = Instant::now();
        budget.charge(now, WIRE_BUDGET - (1 << 20));
        let allowance = WIRE_BUDGET - budget.used(now);
        let mut wire = Vec::new();
        let result = read_capped(
            io::repeat(1),
            &NO,
            &mut wire,
            allowance,
            HttpError::BudgetExhausted,
        );
        budget.charge(Instant::now(), wire.len() as u64);
        assert!(matches!(result, Err(HttpError::BudgetExhausted)));
        assert_eq!(wire.len() as u64, allowance + 1);
        assert_eq!(budget.used(Instant::now()), WIRE_BUDGET + 1);
    }

    #[test]
    fn cancel_stops_a_body_in_flight() {
        let flag = AtomicBool::new(true);
        let mut out = Vec::new();
        assert!(matches!(
            read_capped(
                io::repeat(1),
                &flag,
                &mut out,
                BODY_CAP,
                HttpError::TooLarge
            ),
            Err(HttpError::Cancelled)
        ));
        assert!(out.is_empty());
    }

    #[test]
    fn read_errors_map_without_panicking() {
        struct Bad(io::ErrorKind);
        impl Read for Bad {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::from(self.0))
            }
        }
        let mut out = Vec::new();
        assert!(matches!(
            read_capped(
                Bad(io::ErrorKind::TimedOut),
                &NO,
                &mut out,
                BODY_CAP,
                HttpError::TooLarge
            ),
            Err(HttpError::Timeout)
        ));
        assert!(matches!(
            read_capped(
                Bad(io::ErrorKind::InvalidData),
                &NO,
                &mut out,
                BODY_CAP,
                HttpError::TooLarge
            ),
            Err(HttpError::TlsFailed)
        ));
        assert!(matches!(
            read_capped(
                Bad(io::ErrorKind::ConnectionReset),
                &NO,
                &mut out,
                BODY_CAP,
                HttpError::TooLarge
            ),
            Err(HttpError::Offline)
        ));
    }

    #[test]
    fn budget_is_a_rolling_window_not_a_reset() {
        let b = Budget::default();
        let now = Instant::now();
        let Some(old) = now.checked_sub(WINDOW - Duration::from_secs(10)) else {
            return;
        };
        b.charge(old, WIRE_BUDGET);
        assert_eq!(b.used(now), WIRE_BUDGET);
        // 10 s later the old charge has aged out; a fixed window would have reset earlier or later.
        assert_eq!(b.used(now + Duration::from_secs(11)), 0);
        b.charge(now, 5);
        assert_eq!(b.used(now + Duration::from_secs(11)), 5);
        assert_eq!(b.used(now + Duration::from_secs(11) + WINDOW), 0);
    }

    #[test]
    fn rate_limit_rolls_per_request_not_per_minute_block() {
        let _g = SEAM.lock().unwrap_or_else(|e| e.into_inner());
        set_http_fetcher(Some(ok));
        let mut st = HttpState::new(allow());
        let now = Instant::now();
        let Some(old) = now.checked_sub(Duration::from_secs(61)) else {
            return;
        };
        // Ten stamps at 61 s old and one fresh: only the fresh one still counts.
        for _ in 0..RATE_PER_MINUTE - 1 {
            st.rate.push_back(old);
        }
        st.rate.push_back(now);
        for n in 0..RATE_PER_MINUTE - 1 {
            st.request(&format!("https://example.com/r{n}"), 0)
                .expect("old stamps aged out");
            settle(&mut st);
        }
        assert!(matches!(
            st.request("https://example.com/over", 0),
            Err(HttpError::TooManyRequests)
        ));
        // A refused request is not stamped and does not extend the window.
        assert_eq!(st.rate.len(), RATE_PER_MINUTE);
        set_http_fetcher(None);
    }

    #[test]
    fn budget_charges_failures_and_in_flight_work() {
        let _g = SEAM.lock().unwrap_or_else(|e| e.into_inner());
        // A 500 with a big body still costs the wire bytes it carried.
        set_http_fetcher(Some(|_| Some(raw(500, false, vec![0; 1 << 20]))));
        let mut st = HttpState::new(allow());
        st.request("https://example.com/e", 0).unwrap();
        assert!(matches!(
            settle(&mut st).as_slice(),
            [(_, HttpOutcome::Failed(HttpError::BadStatus(500)))]
        ));
        assert_eq!(st.budget.used(Instant::now()), 1 << 20);
        // Once spent, a queued job is refused by the worker, not just at request time.
        st.budget.charge(Instant::now(), WIRE_BUDGET);
        let id = st.request("https://example.com/f", 0);
        assert!(matches!(id, Err(HttpError::BudgetExhausted)));
        set_http_fetcher(None);
    }

    #[test]
    fn worker_refuses_queued_jobs_once_the_budget_is_gone() {
        let _g = SEAM.lock().unwrap_or_else(|e| e.into_inner());
        // Hold the worker until all four are queued, else it can spend the
        // budget first and `request` itself refuses. Bounded so it cannot hang.
        static QUEUED: AtomicBool = AtomicBool::new(false);
        set_http_fetcher(Some(|_| {
            for _ in 0..5000 {
                if QUEUED.load(Ordering::SeqCst) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            Some(raw(200, false, vec![0; (WIRE_BUDGET / 2) as usize]))
        }));
        let mut st = HttpState::new(allow());
        // Queue four 8 MiB answers back to back before any is delivered.
        for n in 0..4 {
            st.request(&format!("https://example.com/b{n}"), 0).unwrap();
        }
        QUEUED.store(true, Ordering::SeqCst);
        let got = settle(&mut st);
        let ok = got
            .iter()
            .filter(|(_, o)| matches!(o, HttpOutcome::Ok(_)))
            .count();
        let spent = got
            .iter()
            .filter(|(_, o)| matches!(o, HttpOutcome::Failed(HttpError::BudgetExhausted)))
            .count();
        assert_eq!((ok, spent), (2, 2));
        set_http_fetcher(None);
    }

    #[test]
    fn worker_pool_runs_other_mods_while_one_mod_is_stalled() {
        static NOW: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        static MAX: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let _g = SEAM.lock().unwrap_or_else(|e| e.into_inner());
        set_http_fetcher(Some(|_| {
            let n = NOW.fetch_add(1, Ordering::SeqCst) + 1;
            MAX.fetch_max(n, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(5));
            NOW.fetch_sub(1, Ordering::SeqCst);
            Some(raw(200, false, b"x".to_vec()))
        }));
        let mut a = HttpState::new(allow());
        let mut b = HttpState::new(allow());
        for n in 0..2 {
            a.request(&format!("https://example.com/a{n}"), 0).unwrap();
            b.request(&format!("https://example.com/b{n}"), 0).unwrap();
        }
        assert_eq!(settle(&mut a).len(), 2);
        assert_eq!(settle(&mut b).len(), 2);
        assert!(MAX.load(Ordering::SeqCst) > 1);
        set_http_fetcher(None);
    }

    #[test]
    fn a_panicking_fetch_fails_the_request_and_keeps_the_worker() {
        let _g = SEAM.lock().unwrap_or_else(|e| e.into_inner());
        set_http_fetcher(Some(|_| panic!("boom")));
        let mut st = HttpState::new(allow());
        st.request("https://example.com/p", 0).unwrap();
        assert!(matches!(
            settle(&mut st).as_slice(),
            [(_, HttpOutcome::Failed(HttpError::Offline))]
        ));
        set_http_fetcher(Some(ok));
        st.request("https://example.com/q", 0).unwrap();
        assert!(matches!(
            settle(&mut st).as_slice(),
            [(_, HttpOutcome::Ok(_))]
        ));
        set_http_fetcher(None);
    }

    #[test]
    fn dropping_a_mods_state_cancels_its_queue() {
        let flag;
        {
            let mut st = HttpState::new(allow());
            st.pending.insert(9, Arc::new(AtomicBool::new(false)));
            flag = st.pending[&9].clone();
        }
        assert!(flag.load(Ordering::SeqCst));
    }

    #[test]
    fn cancel_removes_completed_stream_state() {
        let mut st = HttpState::new(allow());
        st.streams.insert(7, b"body".to_vec());
        st.chunked.insert(7);
        st.stream_offsets.insert(7, 2);
        assert!(st.cancel(7));
        assert!(st.streams.is_empty());
        assert!(st.chunked.is_empty());
        assert!(st.stream_offsets.is_empty());
        assert!(!st.cancel(7));
    }

    #[test]
    fn cancelled_job_is_skipped_by_the_worker() {
        let _g = SEAM.lock().unwrap_or_else(|e| e.into_inner());
        static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        CALLS.store(0, Ordering::SeqCst);
        set_http_fetcher(Some(|_| {
            CALLS.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(20));
            Some(raw(200, false, b"x".to_vec()))
        }));
        let mut st = HttpState::new(allow());
        st.request("https://example.com/1", 0).unwrap();
        let second = st.request("https://example.com/2", 0).unwrap();
        assert!(st.cancel(second)); // still queued behind the first
        assert_eq!(settle(&mut st).len(), 1);
        std::thread::sleep(Duration::from_millis(60));
        assert_eq!(CALLS.load(Ordering::SeqCst), 1);
        set_http_fetcher(None);
    }

    #[test]
    fn max_age_is_clamped_and_cache_is_bounded() {
        let _g = SEAM.lock().unwrap_or_else(|e| e.into_inner());
        set_http_fetcher(Some(ok));
        let mut st = HttpState::new(allow());
        // A huge max-age cannot pin an entry past an hour.
        st.request("https://example.com/m", u32::MAX).unwrap();
        settle(&mut st);
        let (_, at, _) = st.cache[0];
        let Some(aged) = Instant::now().checked_sub(Duration::from_secs(3601)) else {
            return;
        };
        assert!(at > aged);
        st.cache[0].1 = aged;
        st.request("https://example.com/m", u32::MAX).unwrap();
        assert!(matches!(settle(&mut st).as_slice(), [(_, HttpOutcome::Ok(r))] if !r.from_cache));
        // Entry count and total bytes stay under their caps.
        for n in 0..CACHE_ENTRIES + 4 {
            st.rate.clear();
            st.request(&format!("https://example.com/n{n}"), 60)
                .unwrap();
            settle(&mut st);
        }
        assert_eq!(st.cache.len(), CACHE_ENTRIES);
        set_http_fetcher(Some(|_| Some(raw(200, false, vec![0; 6 << 20]))));
        for n in 0..4 {
            st.rate.clear();
            st.budget.0.lock().unwrap().clear();
            st.request(&format!("https://example.com/big{n}"), 60)
                .unwrap();
            settle(&mut st);
        }
        assert!(st.cache.iter().map(|(_, _, b)| b.len()).sum::<usize>() <= CACHE_BYTES);
        // Failures are never cached.
        set_http_fetcher(Some(|_| Some(raw(500, false, b"x".to_vec()))));
        let before = st.cache.len();
        st.rate.clear();
        st.request("https://example.com/fail", 60).unwrap();
        settle(&mut st);
        assert_eq!(st.cache.len(), before);
        set_http_fetcher(None);
    }

    #[test]
    fn ids_do_not_collide_after_wrap() {
        let mut st = HttpState::new(allow());
        st.next_id = u32::MAX;
        st.pending.insert(0, Arc::new(AtomicBool::new(false)));
        st.pending.insert(1, Arc::new(AtomicBool::new(false)));
        let _g = SEAM.lock().unwrap_or_else(|e| e.into_inner());
        set_http_fetcher(Some(ok));
        let id = st.request("https://example.com/w", 0).unwrap();
        assert!(id != 1);
        set_http_fetcher(None);
    }

    #[test]
    fn disallowed_urls_never_reach_the_worker_or_the_rate() {
        let mut st = HttpState::new(allow());
        for u in [
            "http://example.com/",
            "https://evil.com/",
            "https://127.0.0.1/",
            "x",
        ] {
            assert!(st.request(u, 0).is_err());
        }
        assert!(st.rate.is_empty() && st.pending.is_empty());
    }

    #[test]
    fn fetch_methods_and_chunk_reads_are_bounded() {
        let _g = SEAM.lock().unwrap_or_else(|e| e.into_inner());
        set_http_fetcher(Some(ok));
        let mut st = HttpState::new(allow());
        let id = st
            .request_full(
                "https://example.com/post",
                60,
                "POST",
                vec![("content-type".into(), "application/octet-stream".into())],
                Some(vec![1, 2]),
            )
            .unwrap();
        assert!(matches!(settle(&mut st).as_slice(), [(got, HttpOutcome::Ok(_))] if *got == id));
        st.streams.insert(id, vec![7; (64 << 10) + 3]);
        assert_eq!(st.read(id, 0, u32::MAX).unwrap().len(), 64 << 10);
        assert_eq!(st.read(id, 64 << 10, 64).unwrap(), [7; 3]);
        assert!(st.read(id, u32::MAX, 64).is_none());
        set_http_fetcher(None);
    }

    #[test]
    fn successful_fetch_without_chunk_export_does_not_retain_response() {
        let state = HttpState::new(allow());
        let outcome = HttpOutcome::Ok(HttpResponse {
            body: b"response body".to_vec(),
            from_cache: false,
        });
        assert!(matches!(
            chunk_result(outcome, false),
            Err(HttpOutcome::Failed(HttpError::Offline))
        ));
        assert!(state.streams.is_empty());
        assert!(state.stream_offsets.is_empty());
    }

    struct SeamCleanup;
    impl Drop for SeamCleanup {
        fn drop(&mut self) {
            set_http_fetcher(None);
            set_http_request_fetcher(None);
        }
    }

    fn fetch_with_seam(
        url: &str,
        method: &str,
        headers: &[(String, String)],
        body: Option<&[u8]>,
        allow: &[String],
        redirects: RedirectPolicy,
        max_redirects: u32,
        allowance: u64,
    ) -> Fetched {
        fetch_request(
            url,
            &NO,
            method,
            headers,
            body,
            allowance,
            allow,
            redirects,
            max_redirects,
            None,
            true,
        )
    }

    fn redirect(status: u16, location: &str) -> RawResponse {
        RawResponse {
            status,
            gzip: false,
            wire: Vec::new(),
            location: Some(location.to_owned()),
        }
    }

    fn ok_body(body: &str) -> RawResponse {
        RawResponse {
            status: 200,
            gzip: false,
            wire: body.as_bytes().to_vec(),
            location: None,
        }
    }

    fn same_host_redirect(req: &HttpRequest) -> Option<RawResponse> {
        match req.url.as_str() {
            "https://example.com/start" => Some(redirect(307, "/next")),
            "https://example.com/next" => {
                let auth = req
                    .headers
                    .iter()
                    .find(|(n, _)| n.eq_ignore_ascii_case("authorization"))
                    .map(|(_, v)| v.as_str())
                    .unwrap_or("");
                Some(ok_body(&format!(
                    "{}|{}|{}",
                    req.method,
                    auth,
                    req.body.as_ref().map_or(0, Vec::len)
                )))
            }
            _ => None,
        }
    }

    fn cross_host_redirect(req: &HttpRequest) -> Option<RawResponse> {
        match req.url.as_str() {
            "https://example.com/start" => Some(redirect(302, "https://other.com/next")),
            "https://other.com/next" => {
                let has = |wanted: &str| {
                    req.headers
                        .iter()
                        .any(|(n, _)| n.eq_ignore_ascii_case(wanted))
                };
                Some(ok_body(&format!(
                    "{}|{}|{}|{}|{}",
                    req.method,
                    has("authorization"),
                    has("cookie"),
                    has("x-api-key"),
                    req.body.is_some()
                )))
            }
            _ => None,
        }
    }

    fn unlisted_redirect(req: &HttpRequest) -> Option<RawResponse> {
        match req.url.as_str() {
            "https://example.com/start" => Some(redirect(302, "https://evil.com/x")),
            _ => Some(ok_body("unexpected")),
        }
    }

    fn downgrade_redirect(req: &HttpRequest) -> Option<RawResponse> {
        match req.url.as_str() {
            "https://example.com/start" => Some(redirect(302, "http://example.com/x")),
            _ => Some(ok_body("unexpected")),
        }
    }

    fn loop_redirect(req: &HttpRequest) -> Option<RawResponse> {
        match req.url.as_str() {
            "https://example.com/a" => Some(redirect(302, "/b")),
            "https://example.com/b" => Some(redirect(302, "/a")),
            _ => None,
        }
    }

    fn chain_redirect(req: &HttpRequest) -> Option<RawResponse> {
        let n: u32 = req
            .url
            .rsplit('/')
            .next()
            .and_then(|s| s.parse().ok())
            .unwrap_or(99);
        if n < 5 {
            Some(redirect(302, &format!("/{}", n + 1)))
        } else {
            Some(ok_body("end"))
        }
    }

    fn wire_redirect(req: &HttpRequest) -> Option<RawResponse> {
        match req.url.as_str() {
            "https://example.com/start" => Some(RawResponse {
                status: 307,
                gzip: false,
                wire: vec![0; 50],
                location: Some("/next".to_owned()),
            }),
            "https://example.com/next" => Some(RawResponse {
                status: 200,
                gzip: false,
                wire: vec![0; 50],
                location: None,
            }),
            _ => None,
        }
    }

    fn echo_request(req: &HttpRequest) -> Option<RawResponse> {
        let headers = req
            .headers
            .iter()
            .map(|(n, v)| format!("{n}={v}"))
            .collect::<Vec<_>>()
            .join(";");
        Some(ok_body(&format!(
            "{}|{}|{}",
            req.method,
            headers,
            req.body.as_ref().map_or(0, Vec::len)
        )))
    }

    #[test]
    fn redirects_stay_on_listed_https_hosts_and_keep_or_strip_request_parts() {
        let _g = SEAM.lock().unwrap_or_else(|e| e.into_inner());
        let _clean = SeamCleanup;
        set_http_fetcher(None);
        set_http_request_fetcher(Some(same_host_redirect));
        let headers = vec![("Authorization".to_owned(), "Bearer t".to_owned())];
        let body = vec![1, 2, 3];
        let f = fetch_with_seam(
            "https://example.com/start",
            "PATCH",
            &headers,
            Some(&body),
            &allow(),
            RedirectPolicy::ListedHosts,
            5,
            WIRE_BUDGET,
        );
        assert_eq!(f.body.unwrap(), b"PATCH|Bearer t|3");

        set_http_request_fetcher(Some(cross_host_redirect));
        let headers = vec![
            ("Authorization".to_owned(), "Bearer t".to_owned()),
            ("Cookie".to_owned(), "session=1".to_owned()),
            ("X-Api-Key".to_owned(), "secret".to_owned()),
        ];
        let other = vec!["example.com".to_owned(), "other.com".to_owned()];
        let f = fetch_with_seam(
            "https://example.com/start",
            "POST",
            &headers,
            Some(&body),
            &other,
            RedirectPolicy::ListedHosts,
            5,
            WIRE_BUDGET,
        );
        assert_eq!(f.body.unwrap(), b"GET|false|false|false|false");

        set_http_request_fetcher(Some(unlisted_redirect));
        let f = fetch_with_seam(
            "https://example.com/start",
            "GET",
            &[],
            None,
            &allow(),
            RedirectPolicy::ListedHosts,
            5,
            WIRE_BUDGET,
        );
        assert!(matches!(f.body, Err(HttpError::HostNotListed)));

        set_http_request_fetcher(Some(downgrade_redirect));
        let f = fetch_with_seam(
            "https://example.com/start",
            "GET",
            &[],
            None,
            &allow(),
            RedirectPolicy::ListedHosts,
            5,
            WIRE_BUDGET,
        );
        assert!(matches!(f.body, Err(HttpError::InvalidUrl)));

        set_http_request_fetcher(Some(options_redirect));
        let f = fetch_with_seam(
            "https://example.com/start",
            "GET",
            &[],
            None,
            &allow(),
            RedirectPolicy::None,
            5,
            WIRE_BUDGET,
        );
        assert!(matches!(f.body, Err(HttpError::BadStatus(302))));

        set_http_request_fetcher(Some(loop_redirect));
        let f = fetch_with_seam(
            "https://example.com/a",
            "GET",
            &[],
            None,
            &allow(),
            RedirectPolicy::ListedHosts,
            5,
            WIRE_BUDGET,
        );
        assert!(matches!(f.body, Err(HttpError::BadStatus(302))));

        set_http_request_fetcher(Some(chain_redirect));
        let f = fetch_with_seam(
            "https://example.com/0",
            "GET",
            &[],
            None,
            &allow(),
            RedirectPolicy::ListedHosts,
            2,
            WIRE_BUDGET,
        );
        assert!(matches!(f.body, Err(HttpError::BadStatus(302))));
        let f = fetch_with_seam(
            "https://example.com/0",
            "GET",
            &[],
            None,
            &allow(),
            RedirectPolicy::ListedHosts,
            5,
            WIRE_BUDGET,
        );
        assert_eq!(f.body.unwrap(), b"end");

        set_http_request_fetcher(Some(wire_redirect));
        let f = fetch_with_seam(
            "https://example.com/start",
            "GET",
            &[],
            None,
            &allow(),
            RedirectPolicy::ListedHosts,
            5,
            80,
        );
        assert!(matches!(f.body, Err(HttpError::BudgetExhausted)));
        set_http_request_fetcher(None);
    }

    fn options_redirect(req: &HttpRequest) -> Option<RawResponse> {
        if req.url == "https://example.com/start" {
            Some(redirect(302, "/next"))
        } else {
            Some(ok_body("unexpected"))
        }
    }

    #[test]
    fn method_and_checked_header_rules_are_bounded() {
        assert!(check_method("PATCH").is_ok());
        assert!(check_method("DELETE").is_ok());
        assert!(check_method("M-SEARCH").is_ok());
        for bad in ["", "CONNECT", "connect", "GET ", "GE/T", "x\ny"] {
            assert!(
                matches!(check_method(bad), Err(HttpError::InvalidUrl)),
                "{bad}"
            );
        }
        assert!(check_method(&"A".repeat(33)).is_err());

        let url = "https://example.com/x";
        let body = b"abc";
        let v = validate_headers(
            url,
            Some(body),
            vec![
                ("Host".into(), "example.com:443".into()),
                ("Content-Length".into(), "3".into()),
                ("Authorization".into(), "Bearer t".into()),
                ("Cookie".into(), "a=b".into()),
                ("User-Agent".into(), "mine".into()),
                ("Accept-Encoding".into(), "identity".into()),
            ],
            MAX_HEADERS_SEND,
        )
        .unwrap();
        assert!(!v.accept_gzip);
        let names = v
            .forward
            .iter()
            .map(|(n, _)| n.to_ascii_lowercase())
            .collect::<Vec<_>>();
        assert_eq!(names, ["authorization", "cookie", "user-agent"]);
        let gzip = validate_headers(
            url,
            None,
            vec![("Accept-Encoding".into(), "gzip, identity".into())],
            1,
        )
        .unwrap();
        assert!(gzip.accept_gzip);
        let invalid = [
            vec![("Host".into(), "evil.com".into())],
            vec![
                ("Host".into(), "example.com".into()),
                ("Host".into(), "example.com".into()),
            ],
            vec![("Content-Length".into(), "2".into())],
            vec![("Transfer-Encoding".into(), "chunked".into())],
            vec![("Connection".into(), "close".into())],
            vec![("Upgrade".into(), "websocket".into())],
            vec![("Proxy-Authorization".into(), "x".into())],
            vec![("Accept-Encoding".into(), "br".into())],
            vec![("Bad Name".into(), "x".into())],
            vec![("X-Test".into(), "a\r\nb".into())],
        ];
        for headers in invalid {
            assert!(matches!(
                validate_headers(url, Some(body), headers, MAX_HEADERS_SEND),
                Err(HttpError::InvalidUrl)
            ),);
        }
        let many = vec![("X-A".to_owned(), "v".to_owned()); MAX_HEADERS_SEND + 1];
        assert!(matches!(
            validate_headers(url, None, many, MAX_HEADERS_SEND),
            Err(HttpError::TooLarge)
        ));
        let huge = vec![("X-Big".to_owned(), "v".repeat(4000)); 5];
        assert!(matches!(
            validate_headers(url, None, huge, MAX_HEADERS_SEND),
            Err(HttpError::TooLarge)
        ));
    }

    #[test]
    fn extended_requests_send_checked_headers_and_reject_bad_config_before_work() {
        let _g = SEAM.lock().unwrap_or_else(|e| e.into_inner());
        let _clean = SeamCleanup;
        set_http_fetcher(None);
        set_http_request_fetcher(Some(echo_request));
        let mut st = HttpState::new(allow());
        let id = st
            .request_extended(
                RequestOptions {
                    method: "PATCH".into(),
                    url: "https://example.com/x".into(),
                    headers: vec![
                        ("Host".into(), "example.com".into()),
                        ("Content-Length".into(), "3".into()),
                        ("Authorization".into(), "Bearer t".into()),
                        ("User-Agent".into(), "mine".into()),
                        ("Accept-Encoding".into(), "identity".into()),
                        ("Content-Type".into(), "text/plain".into()),
                    ],
                    body: Some(b"abc".to_vec()),
                    redirects: RedirectPolicy::ListedHosts,
                    max_redirects: 3,
                    tls: None,
                    max_headers: MAX_HEADERS_SEND,
                },
                0,
            )
            .unwrap();
        let got = settle(&mut st);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, id);
        assert_eq!(
            got[0].1.clone().ok_body().unwrap(),
            b"PATCH|Authorization=Bearer t;User-Agent=mine;Content-Type=text/plain|3"
        );
        assert!(st.rate.is_empty() || st.rate.len() == 1);
        st.rate.clear();
        st.pending.clear();

        let bad = [
            RequestOptions {
                method: "CONNECT".into(),
                url: "https://example.com/x".into(),
                headers: vec![],
                body: None,
                redirects: RedirectPolicy::ListedHosts,
                max_redirects: 3,
                tls: None,
                max_headers: MAX_HEADERS_SEND,
            },
            RequestOptions {
                method: "GET".into(),
                url: "https://example.com/x".into(),
                headers: vec![("Host".into(), "evil.com".into())],
                body: None,
                redirects: RedirectPolicy::ListedHosts,
                max_redirects: 3,
                tls: None,
                max_headers: MAX_HEADERS_SEND,
            },
            RequestOptions {
                method: "GET".into(),
                url: "https://example.com/x".into(),
                headers: vec![],
                body: None,
                redirects: RedirectPolicy::ListedHosts,
                max_redirects: 3,
                tls: Some(TlsOptions {
                    extra_roots: vec![vec![0; 32]],
                    ..Default::default()
                }),
                max_headers: MAX_HEADERS_SEND,
            },
        ];
        for options in bad {
            assert!(st.request_extended(options, 0).is_err());
        }
        assert!(st.pending.is_empty());
        assert!(st.rate.is_empty());
        set_http_request_fetcher(None);
    }

    const TEST_TLS_CERT: &[u8] = &[
        0x30, 0x82, 0x01, 0x94, 0x30, 0x82, 0x01, 0x39, 0xa0, 0x03, 0x02, 0x01, 0x02, 0x02, 0x14,
        0x49, 0xba, 0x6b, 0xc7, 0xc7, 0xe1, 0x6b, 0x84, 0x68, 0xac, 0x59, 0x2d, 0xc8, 0xee, 0xd5,
        0x19, 0xf2, 0x2d, 0xd2, 0x5f, 0x30, 0x0a, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04,
        0x03, 0x02, 0x30, 0x1f, 0x31, 0x1d, 0x30, 0x1b, 0x06, 0x03, 0x55, 0x04, 0x03, 0x0c, 0x14,
        0x68, 0x6f, 0x72, 0x69, 0x7a, 0x6f, 0x6e, 0x2d, 0x74, 0x65, 0x73, 0x74, 0x2e, 0x65, 0x78,
        0x61, 0x6d, 0x70, 0x6c, 0x65, 0x30, 0x1e, 0x17, 0x0d, 0x32, 0x36, 0x31, 0x32, 0x31, 0x38,
        0x32, 0x32, 0x31, 0x32, 0x33, 0x34, 0x5a, 0x17, 0x0d, 0x33, 0x36, 0x31, 0x32, 0x31, 0x35,
        0x32, 0x32, 0x31, 0x32, 0x33, 0x34, 0x5a, 0x30, 0x1f, 0x31, 0x1d, 0x30, 0x1b, 0x06, 0x03,
        0x55, 0x04, 0x03, 0x0c, 0x14, 0x68, 0x6f, 0x72, 0x69, 0x7a, 0x6f, 0x6e, 0x2d, 0x74, 0x65,
        0x73, 0x74, 0x2e, 0x65, 0x78, 0x61, 0x6d, 0x70, 0x6c, 0x65, 0x30, 0x59, 0x30, 0x13, 0x06,
        0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d,
        0x03, 0x01, 0x07, 0x03, 0x42, 0x00, 0x04, 0x90, 0x35, 0xef, 0x1e, 0x3a, 0xce, 0xb9, 0xb5,
        0x17, 0x0e, 0x60, 0xb4, 0xa0, 0xed, 0x9e, 0x9a, 0x6e, 0x57, 0xa1, 0x47, 0x2d, 0x32, 0x5c,
        0xaf, 0x10, 0xd0, 0x9d, 0xec, 0xa2, 0x1c, 0xe0, 0xe1, 0x79, 0x8a, 0x77, 0x57, 0x19, 0x0e,
        0xb2, 0xc8, 0x00, 0x95, 0xb7, 0x02, 0x58, 0x34, 0x7e, 0xec, 0x37, 0x07, 0xa9, 0x44, 0x31,
        0x49, 0x96, 0xc8, 0xc1, 0xa1, 0x2c, 0x6f, 0x3c, 0x2a, 0x92, 0x39, 0xa3, 0x53, 0x30, 0x51,
        0x30, 0x1d, 0x06, 0x03, 0x55, 0x1d, 0x0e, 0x04, 0x16, 0x04, 0x14, 0x79, 0x98, 0xfc, 0x81,
        0x41, 0x61, 0x12, 0xf8, 0xd5, 0x85, 0x7d, 0xde, 0xdc, 0x5f, 0xef, 0xfb, 0xc4, 0x1f, 0x6d,
        0xa2, 0x30, 0x1f, 0x06, 0x03, 0x55, 0x1d, 0x23, 0x04, 0x18, 0x30, 0x16, 0x80, 0x14, 0x79,
        0x98, 0xfc, 0x81, 0x41, 0x61, 0x12, 0xf8, 0xd5, 0x85, 0x7d, 0xde, 0xdc, 0x5f, 0xef, 0xfb,
        0xc4, 0x1f, 0x6d, 0xa2, 0x30, 0x0f, 0x06, 0x03, 0x55, 0x1d, 0x13, 0x01, 0x01, 0xff, 0x04,
        0x05, 0x30, 0x03, 0x01, 0x01, 0xff, 0x30, 0x0a, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d,
        0x04, 0x03, 0x02, 0x03, 0x49, 0x00, 0x30, 0x46, 0x02, 0x21, 0x00, 0xfc, 0xa1, 0x9c, 0x5d,
        0xbf, 0x62, 0x02, 0x29, 0x8c, 0x7c, 0x9d, 0xcb, 0xce, 0xee, 0x2c, 0xc4, 0xfb, 0x3e, 0x3a,
        0xe3, 0x1e, 0x1b, 0xc5, 0x75, 0x94, 0x2d, 0x1b, 0xf6, 0xd2, 0x55, 0xc5, 0x36, 0x02, 0x21,
        0x00, 0x82, 0x8f, 0x74, 0xe8, 0xf2, 0x2d, 0x8b, 0x2f, 0x5a, 0xc9, 0xe2, 0x6f, 0x3a, 0x70,
        0xfa, 0xac, 0xe4, 0xc5, 0x7f, 0x63, 0x6b, 0x4b, 0x81, 0x96, 0xce, 0xf4, 0xc5, 0x98, 0x61,
        0xc6, 0x77, 0xcf,
    ];
    const TEST_TLS_KEY: &[u8] = &[
        0x30, 0x81, 0x87, 0x02, 0x01, 0x00, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d,
        0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x04, 0x6d, 0x30,
        0x6b, 0x02, 0x01, 0x01, 0x04, 0x20, 0xe0, 0x55, 0xf3, 0xd8, 0xe6, 0x67, 0x4e, 0xe8, 0x42,
        0xdc, 0xd4, 0x48, 0xeb, 0x22, 0x2e, 0xcd, 0xc9, 0x35, 0x0d, 0x0c, 0x39, 0x22, 0x5b, 0x5b,
        0xd7, 0x00, 0xc6, 0x56, 0x84, 0x19, 0xee, 0x79, 0xa1, 0x44, 0x03, 0x42, 0x00, 0x04, 0x90,
        0x35, 0xef, 0x1e, 0x3a, 0xce, 0xb9, 0xb5, 0x17, 0x0e, 0x60, 0xb4, 0xa0, 0xed, 0x9e, 0x9a,
        0x6e, 0x57, 0xa1, 0x47, 0x2d, 0x32, 0x5c, 0xaf, 0x10, 0xd0, 0x9d, 0xec, 0xa2, 0x1c, 0xe0,
        0xe1, 0x79, 0x8a, 0x77, 0x57, 0x19, 0x0e, 0xb2, 0xc8, 0x00, 0x95, 0xb7, 0x02, 0x58, 0x34,
        0x7e, 0xec, 0x37, 0x07, 0xa9, 0x44, 0x31, 0x49, 0x96, 0xc8, 0xc1, 0xa1, 0x2c, 0x6f, 0x3c,
        0x2a, 0x92, 0x39,
    ];

    fn tls_options(cert: Vec<Vec<u8>>, key: Option<Vec<u8>>, roots: Vec<Vec<u8>>) -> TlsOptions {
        TlsOptions {
            extra_roots: roots,
            client_certificate: cert,
            client_key: key,
            min_version: None,
        }
    }

    #[test]
    fn tls_options_add_roots_and_client_auth_without_disabling_verification() {
        assert!(validate_tls(&TlsOptions::default()).is_ok());
        assert!(
            validate_tls(&TlsOptions {
                min_version: Some(TlsVersion::Tls13),
                ..Default::default()
            })
            .is_ok()
        );
        assert!(
            validate_tls(&TlsOptions {
                min_version: Some(TlsVersion::Tls12),
                ..Default::default()
            })
            .is_ok()
        );
        // A DER root is parsed and added alongside the built-in public roots.
        assert!(validate_tls(&tls_options(vec![], None, vec![TEST_TLS_CERT.to_vec()])).is_ok());
        // A matching client certificate chain and key build a rustls client config.
        assert!(
            validate_tls(&tls_options(
                vec![TEST_TLS_CERT.to_vec()],
                Some(TEST_TLS_KEY.to_vec()),
                vec![TEST_TLS_CERT.to_vec()]
            ))
            .is_ok()
        );
        // Invalid certificate bytes, a missing pair half or a malformed key fail closed.
        assert!(matches!(
            validate_tls(&tls_options(vec![], None, vec![vec![0; 32]])),
            Err(HttpError::TlsFailed)
        ));
        assert!(matches!(
            validate_tls(&tls_options(vec![TEST_TLS_CERT.to_vec()], None, vec![])),
            Err(HttpError::TlsFailed)
        ));
        assert!(matches!(
            validate_tls(&tls_options(vec![], Some(TEST_TLS_KEY.to_vec()), vec![])),
            Err(HttpError::TlsFailed)
        ));
        assert!(matches!(
            validate_tls(&tls_options(
                vec![TEST_TLS_CERT.to_vec()],
                Some(vec![0; 16]),
                vec![]
            )),
            Err(HttpError::TlsFailed)
        ));
        assert!(matches!(
            validate_tls(&tls_options(
                vec![],
                None,
                vec![TEST_TLS_CERT.to_vec(); MAX_TLS_ROOTS + 1]
            )),
            Err(HttpError::TooLarge)
        ));
        assert!(matches!(
            validate_tls(&tls_options(vec![], None, vec![vec![0; MAX_TLS_ITEM + 1]])),
            Err(HttpError::TooLarge)
        ));
    }

    trait OutcomeExt {
        fn ok_body(self) -> Option<Vec<u8>>;
    }
    impl OutcomeExt for HttpOutcome {
        fn ok_body(self) -> Option<Vec<u8>> {
            match self {
                HttpOutcome::Ok(r) => Some(r.body),
                _ => None,
            }
        }
    }
}
