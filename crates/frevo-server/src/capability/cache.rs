// Derived from hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/method/ConformanceMethodBinding.java
// (`invokeServer`, `createCapabilityStatement`, the cache fields and the single-thread
// executor) and hapi-fhir/hapi-fhir-base/src/main/java/ca/uhn/fhir/rest/api/CacheControlDirective.java
// (`parse`, the `no-cache` directive) at 7ab4c7c7c49281496faa1b3c2498a652457669ae.
// Original work Copyright (C) 2014 - 2026 Smile CDR, Inc., licensed under the Apache License,
// Version 2.0.
// Modified by the Frevo authors: the cached statement is held as its encoded bytes
// ([`Generated`]) rather than a resource re-encoded per request, and the background
// regeneration is a task on the runtime guarded by the expiry's compare-and-swap rather than
// a one-thread executor; no Java code is translated.

//! The CapabilityStatement cache (design.md section 8; server.metadata.015-.018,
//! server.route.006, server.header.006).
//!
//! One slot holds the last [`Generated`] statement, its compact and pretty bytes (and, made on
//! first use, their gzip forms), and the instant it expires, 60 seconds after it was stored
//! (`ConformanceMethodBinding.myCacheMillis`). For each conformance request
//! (`GET`/`HEAD [base]/metadata`, `OPTIONS [base]`), as `ConformanceMethodBinding.invokeServer`:
//!
//! - a `Cache-Control` piece that is exactly `no-cache` after trimming
//!   ([`no_cache`], server.metadata.017) generates a new statement on the request's task, for
//!   the request's server address, and stores it, restarting the 60 seconds;
//! - otherwise a stored statement is served unchanged (server.metadata.015, .016): same `id`,
//!   `date` and `implementation.url`, whichever request's base generated it; if it has
//!   expired, the expiry is first pushed 60 seconds on and a regeneration for this request's
//!   server address is started in the background, whose result replaces the slot
//!   (stale-while-regenerate). The compare-and-swap of the expiry lets one request of those
//!   that see it expired start the regeneration, as HAPI's one-thread executor runs one;
//! - with nothing stored (the first request after start-up) the statement is generated on
//!   the request's task and stored.
//!
//! Serving from the slot reads a lock, clones an [`Arc`] and the body's [`axum::body::Bytes`]
//! (reference counts): nothing is encoded, parsed or compressed again (server.perf.003). Only
//! the `Content-Location` header is written per request, from this request's base
//! (server.header.006, [`Generated::respond`]). The slot is the pipeline's only shared
//! mutable state (server.pipeline.004).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::HeaderMap;
use axum::http::header::CACHE_CONTROL;

use super::{Generated, Generator};
use crate::pipeline::{Handler, RequestContext};

/// `ConformanceMethodBinding.myCacheMillis`: one minute (`@Metadata` is not set on the
/// starter's provider, so the default stands).
pub const CACHE_MILLIS: u64 = 60 * 1000;

/// `Constants.CACHE_CONTROL_NO_CACHE`.
const NO_CACHE: &[u8] = b"no-cache";

/// The CapabilityStatement cache: the generator and the one slot.
#[derive(Debug)]
pub struct Cache {
    generator: Generator,
    slot: RwLock<Option<Arc<Generated>>>,
    /// `myCachedResponseExpires`: milliseconds since the Unix epoch, `0` before the first
    /// store.
    expires: AtomicU64,
    millis: u64,
}

impl Cache {
    /// An empty cache over `generator`, holding a statement for [`CACHE_MILLIS`].
    #[must_use]
    pub fn new(generator: Generator) -> Self {
        Self::with_millis(generator, CACHE_MILLIS)
    }

    /// An empty cache holding a statement for `millis` milliseconds
    /// (`ConformanceMethodBinding.setCacheMillis`); `0` stores nothing, so every request
    /// generates.
    #[must_use]
    pub fn with_millis(generator: Generator, millis: u64) -> Self {
        Self {
            generator,
            slot: RwLock::new(None),
            expires: AtomicU64::new(0),
            millis,
        }
    }

    /// The statement that answers a conformance request whose server address is
    /// `server_address` ([`crate::pipeline::RequestContext::server_address`]) and whose
    /// headers are `headers` (module documentation).
    pub fn statement(
        self: &Arc<Self>,
        server_address: &str,
        headers: &HeaderMap,
    ) -> Arc<Generated> {
        if !no_cache(headers) {
            let stored = self
                .slot
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            if let Some(stored) = stored {
                let expires = self.expires.load(Ordering::Acquire);
                let now = now_millis();
                if expires < now
                    && self
                        .expires
                        .compare_exchange(
                            expires,
                            now.saturating_add(self.millis),
                            Ordering::AcqRel,
                            Ordering::Acquire,
                        )
                        .is_ok()
                {
                    self.regenerate(server_address.to_owned());
                }
                return stored;
            }
        }
        self.create(server_address)
    }

    /// `createCapabilityStatement`: one generation, stored (and the expiry restarted) unless
    /// the cache holds nothing.
    fn create(&self, server_address: &str) -> Arc<Generated> {
        let generated = Arc::new(self.generator.generate(server_address));
        if self.millis > 0 {
            *self.slot.write().unwrap_or_else(PoisonError::into_inner) =
                Some(Arc::clone(&generated));
            self.expires
                .store(now_millis().saturating_add(self.millis), Ordering::Release);
        }
        generated
    }

    /// The background regeneration of an expired statement: a task on the runtime when the
    /// request runs on one (the server always does), else a thread.
    fn regenerate(self: &Arc<Self>, server_address: String) {
        let cache = Arc::clone(self);
        let work = move || {
            cache.create(&server_address);
        };
        match tokio::runtime::Handle::try_current() {
            Ok(runtime) => {
                runtime.spawn(async move { work() });
            }
            Err(_) => {
                std::thread::spawn(work);
            }
        }
    }

    /// The stored statement, if any (no regeneration is started).
    #[must_use]
    pub fn stored(&self) -> Option<Arc<Generated>> {
        self.slot
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// The conformance handler (`GET`/`HEAD [base]/metadata`, `OPTIONS [base]`) over `cache`: the
/// CapabilityStatement from the cache (generated for the request's server base when the cache
/// holds none, has expired or `Cache-Control: no-cache` asks), written as the request
/// negotiated it, with its `Content-Location` (server.metadata.*, server.header.006). The
/// `frevo` binary and the `server-pipeline` bench both serve `/metadata` through it.
#[must_use]
pub fn metadata_handler(cache: Arc<Cache>) -> Handler {
    Arc::new(
        move |context: &RequestContext, request: &axum::extract::Request| {
            cache
                .statement(&context.server_address, request.headers())
                .respond(context)
        },
    )
}

/// `CacheControlDirective.parse(...).isNoCache()` over every `Cache-Control` header value:
/// each value split at `,` (`StringTokenizer`, empty pieces skipped), each piece trimmed of
/// the characters up to and including the space (`StringUtils.trim`) and compared exactly,
/// case-sensitively, with `no-cache` (server.metadata.017). The container decodes header
/// bytes as ISO-8859-1, one character per byte, so the comparison is on bytes.
#[must_use]
pub fn no_cache(headers: &HeaderMap) -> bool {
    headers.get_all(CACHE_CONTROL).iter().any(|value| {
        value
            .as_bytes()
            .split(|&b| b == b',')
            .any(|piece| trim(piece) == NO_CACHE)
    })
}

/// `String.trim`: the leading and trailing bytes up to and including `0x20`.
fn trim(mut s: &[u8]) -> &[u8] {
    while let [first, rest @ ..] = s
        && *first <= b' '
    {
        s = rest;
    }
    while let [rest @ .., last] = s
        && *last <= b' '
    {
        s = rest;
    }
    s
}

/// `System.currentTimeMillis()`.
fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::{Settings, Wiring};
    use axum::http::HeaderValue;
    use std::time::{Duration, Instant};

    fn cache(millis: u64) -> Arc<Cache> {
        Arc::new(Cache::with_millis(
            Generator::new(&Wiring::skeleton(), Settings::default()),
            millis,
        ))
    }

    fn headers(values: &[&str]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for v in values {
            h.append(CACHE_CONTROL, HeaderValue::from_str(v).unwrap());
        }
        h
    }

    fn url(g: &Generated) -> String {
        let v: serde_json::Value = serde_json::from_slice(g.encoded().compact()).unwrap();
        v["implementation"]["url"].as_str().unwrap_or("").to_owned()
    }

    // covers: server.metadata.017
    #[test]
    fn no_cache_is_an_exact_trimmed_piece() {
        assert!(no_cache(&headers(&["no-cache"])));
        assert!(no_cache(&headers(&["max-age=10 , no-cache"])));
        assert!(no_cache(&headers(&["\tno-cache\t,"])));
        assert!(no_cache(&headers(&["no-store", "no-cache"])));
        for v in ["no-store", "No-Cache", "max-age=0", "no-cache=x", "", ",,"] {
            assert!(!no_cache(&headers(&[v])), "{v:?}");
        }
        assert!(!no_cache(&HeaderMap::new()));
    }

    // covers: server.perf.003
    #[test]
    fn serving_a_stored_statement_encodes_no_json() {
        use crate::respond::work;
        let c = cache(CACHE_MILLIS);
        let before = work::encodes();
        let first = c.statement("http://a/fhir", &HeaderMap::new());
        // one generation: the compact document and its pretty form
        assert_eq!(work::encodes() - before, 2, "a generation is counted");
        let (encodes, parses) = (work::encodes(), work::parses());
        for _ in 0..100 {
            let served = c.statement("http://a/fhir", &HeaderMap::new());
            assert!(Arc::ptr_eq(&first, &served));
            let _ = served.encoded().body(true, false);
            let _ = served.encoded().body(false, false);
        }
        assert_eq!(work::encodes(), encodes, "served from the cache: no encode");
        assert_eq!(work::parses(), parses, "served from the cache: no parse");
        let _ = c.statement("http://a/fhir", &headers(&["no-cache"]));
        assert_eq!(work::encodes() - encodes, 2, "no-cache generates");
    }

    // covers: server.metadata.015, server.metadata.016
    #[test]
    fn a_stored_statement_is_served_unchanged_within_the_window() {
        let c = cache(CACHE_MILLIS);
        let first = c.statement("http://a/fhir", &HeaderMap::new());
        let second = c.statement("http://b/fhir", &HeaderMap::new());
        assert_eq!(first.id(), second.id());
        assert!(Arc::ptr_eq(&first, &second), "the same bytes");
        assert_eq!(url(&second), "http://a/fhir");
    }

    // covers: server.metadata.017
    #[test]
    fn no_cache_regenerates_and_stores() {
        let c = cache(CACHE_MILLIS);
        let first = c.statement("http://a/fhir", &HeaderMap::new());
        let fresh = c.statement("http://b/fhir", &headers(&["no-cache"]));
        assert_ne!(first.id(), fresh.id());
        assert_eq!(url(&fresh), "http://b/fhir");
        let after = c.statement("http://c/fhir", &HeaderMap::new());
        assert_eq!(after.id(), fresh.id());
    }

    // covers: server.metadata.015
    #[test]
    fn an_expired_statement_is_served_once_while_a_new_one_is_made() {
        let c = cache(1);
        let first = c.statement("http://a/fhir", &HeaderMap::new());
        std::thread::sleep(Duration::from_millis(5));
        let stale = c.statement("http://b/fhir", &HeaderMap::new());
        assert_eq!(stale.id(), first.id(), "the stale statement answers");
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let stored = c.stored().unwrap();
            if stored.id() != first.id() {
                assert_eq!(url(&stored), "http://b/fhir", "the stale request's base");
                break;
            }
            assert!(Instant::now() < deadline, "no regeneration");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_zero_window_stores_nothing() {
        let c = cache(0);
        let first = c.statement("http://a/fhir", &HeaderMap::new());
        let second = c.statement("http://a/fhir", &HeaderMap::new());
        assert_ne!(first.id(), second.id());
        assert!(c.stored().is_none());
    }
}
