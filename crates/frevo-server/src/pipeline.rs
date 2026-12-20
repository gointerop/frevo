// Derived from hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/RestfulServer.java
// (`handleRequest`, `getOrCreateRequestId`, `newRequestId`, `addRequestIdToResponse`,
// `addHeadersToResponse`, `createPoweredByHeader`) and
// hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/ServletRequestTracing.java
// (`maybeGetRequestId`) at 7ab4c7c7c49281496faa1b3c2498a652457669ae, and
// hapi-fhir-jpaserver-starter/src/main/java/ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.java
// (`restfulServer`: the interceptors' registration order) at
// 377e6eba316920082e6a90551b488e4599a71eb8.
// Original work Copyright (C) 2014 - 2026 Smile CDR, Inc., and Copyright 2014-present University
// Health Network, licensed under the Apache License, Version 2.0.
// Modified by the Frevo authors: `handleRequest` is restated as a fixed sequence of stage
// functions over a request context; the product name of `X-Powered-By` is Frevo's
// (DEV-0040); no Java code is translated.

//! The FHIR server's request pipeline (design.md section 4; server.pipeline.*).
//!
//! Every request the listener passes to the FHIR servlet ([`crate::listen`]) runs through
//! [`Pipeline::handle`], whose stages are, in `RestfulServer.handleRequest`'s order:
//!
//! | # | stage | here |
//! |---|---|---|
//! | 1 | start time; request id (server.header.002, .003) | [`begin`] |
//! | 2 | parameter map (server.params.*) | [`params::build`] |
//! | 3 | incoming-request pre-processing (`SERVER_INCOMING_REQUEST_PRE_PROCESSED`) | [`Pipeline::pre_process`]: CORS, when gate `cors` is on ([`crate::cors`]) |
//! | 4 | path parsing; server base (server.route.002-.005, .017, server.address.*) | [`route::parse`] |
//! | 5 | `Accept-Encoding` (server.negotiate.014) | [`respond_gzip`] |
//! | 6 | pre-handler selection (`SERVER_INCOMING_REQUEST_PRE_HANDLER_SELECTED`) | nothing registered |
//! | 7 | request validation (`_elements`, server.params.008) | [`params::validate`] |
//! | 8 | handler selection (server.route.*) | [`route::select`] |
//! | 9 | post-processing (`SERVER_INCOMING_REQUEST_POST_PROCESSED`) | nothing registered |
//! | 10 | pre-handled (`SERVER_INCOMING_REQUEST_PRE_HANDLED`) | nothing registered |
//! | 11 | the handler | [`Handler`] |
//! | 12 | normal completion (`SERVER_PROCESSING_COMPLETED_NORMALLY`) | the access line ([`AccessLog::completed_normally`], server.log.001) |
//! | E1-E3 | an error: outgoing exception, exception handling (the access error line, [`AccessLog::handle_exception`], server.log.004), the OperationOutcome | [`FhirError::respond`]; a panic of any stage is an internal error ([`FhirError::from_panic`]) |
//! | 13 | completion (`SERVER_PROCESSING_COMPLETED`) | nothing registered |
//!
//! The interceptors in effect (server.pipeline.001; `harness/server-probe/wiring.yaml`) are
//! [`Pipeline::interceptors`]: the default exception handler, `LoggingInterceptor` and, with
//! gate `cors` on, `CorsInterceptor`, each run at its stage above.
//!
//! Every answer the FHIR server writes, success or error, is negotiated from the request
//! ([`RequestContext::negotiated`], [`crate::negotiate`]; server.negotiate.017): from the
//! headers alone until stage 2 built the parameter map (HAPI's `getParameters()` is then
//! empty), from both afterwards, with the strict tables once stage 4 found the resource name
//! `Binary`.
//!
//! A stage is a function call, not a hook registry: a stage with nothing registered costs
//! nothing. A stage that answers the request itself (a CORS preflight or rejection) returns
//! the written response and no later stage runs (server.pipeline.002); such an answer carries
//! neither `X-Powered-By` nor `X-Request-ID` (server.header.001, .004). Every other answer the
//! FHIR server writes, success or error, carries both (server.header.001, .004, .005).
//!
//! The pipeline holds no per-request state between requests: each request has its own
//! [`RequestContext`] and everything shared is read-only, but for the CapabilityStatement
//! cache the conformance handler holds ([`crate::capability::Cache`]; server.pipeline.004).

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::header::ACCEPT_ENCODING;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::response::Response;

use crate::accesslog::{self, AccessLog, Facts};
use crate::address::{self, AddressStrategy, ServletRequest};
use crate::cors::{Cors, CorsHeaders, Outcome};
use crate::error::FhirError;
use crate::negotiate::{self, Defaults, Negotiated};
use crate::params::{self, BodyUse, ParamError, Params};
use crate::route::{self, RequestPath, Route};

/// `Constants.HEADER_REQUEST_ID`.
pub const X_REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

/// `Constants.HEADER_POWERED_BY`.
pub const X_POWERED_BY: HeaderName = HeaderName::from_static("x-powered-by");

/// `Constants.REQUEST_ID_LENGTH`.
pub const REQUEST_ID_LENGTH: usize = 16;

/// The `frevo` package version, in `X-Powered-By` (DEV-0040).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `RestfulServer.createPoweredByHeader` with Frevo's product name and version (DEV-0040):
/// `<product> <version> REST Server (FHIR Server; FHIR <version>/<enum name>)`. Only R4 starts
/// (DEV-0041, server.start.015), so the attributes are R4's.
#[must_use]
pub fn powered_by() -> String {
    format!("Frevo {VERSION} REST Server (FHIR Server; FHIR 4.0.1/R4)")
}

/// What one request carries through the stages.
#[derive(Debug, Clone)]
pub struct RequestContext {
    /// The moment the FHIR server received the request, before parameter parsing
    /// (server.pipeline.003): `${processingTimeMillis}` counts from here.
    pub started: Instant,
    /// The request id (server.header.002, .003), the access log's `${requestId}`
    /// (server.header.004).
    pub request_id: String,
    /// The request method.
    pub method: Method,
    /// The raw request path beneath the FHIR servlet, its leading `/` removed
    /// (`RestfulServer.getRequestPath`): `metadata` for `/fhir/metadata`.
    pub request_path: String,
    /// What the path names (stage 4, server.route.002).
    pub path: RequestPath,
    /// The raw query string, if any.
    pub query: Option<String>,
    /// The parameter map (stage 2, server.params.*).
    pub params: Params,
    /// HAPI's request contents, when stage 2 loaded them (a form `POST` with a query,
    /// server.params.006): decompressed as `ServletRequestDetails` reads them.
    pub contents: Option<Bytes>,
    /// Whether the client accepts a gzip answer (stage 5).
    pub respond_gzip: bool,
    /// How the answer is written (server.negotiate.*): the encoding, its content type and the
    /// pretty mode, from the parameters and headers seen so far.
    pub negotiated: Negotiated,
    /// What the servlet container reports about the request, after the forwarded-header valve
    /// (server.address.008): scheme, server name and port, remote address.
    pub servlet: ServletRequest,
    /// What the server-address strategy determined for this request (stage 4,
    /// server.address.*), as `determineServerBase` returns it: what
    /// `implementation.url` shows. Empty until stage 4 ran.
    pub server_address: String,
}

impl RequestContext {
    /// The time since the FHIR server received the request (server.pipeline.003).
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// `RequestDetails.getFhirServerBase()`: the server address with one trailing `/`
    /// removed (`RestfulServer.getServerBaseForRequest`), the base of this request's
    /// `Content-Location` (server.header.006).
    #[must_use]
    pub fn server_base(&self) -> &str {
        address::server_base_for_request(&self.server_address)
    }
}

/// A handler: what stage 11 runs for a request handler selection chose. It writes the body
/// and its own headers; the pipeline adds `X-Powered-By` and `X-Request-ID`.
pub type Handler = Arc<dyn Fn(&RequestContext, &Request) -> Response + Send + Sync>;

/// The FHIR server's pipeline, built once at start-up and shared read-only by every request.
#[derive(Clone)]
pub struct Pipeline {
    powered_by: HeaderValue,
    metadata: Handler,
    defaults: Defaults,
    address: AddressStrategy,
    cors: Option<Arc<Cors>>,
    access: Option<Arc<AccessLog>>,
}

/// An interceptor in effect on the FHIR server (server.pipeline.001), named by the HAPI class
/// the starter's `restfulServer` bean registers (`harness/server-probe/wiring.yaml`). Every
/// other interceptor the starter registers is absent until its owning change wires it
/// (`DEV-0045`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Interceptor {
    /// `RestfulServer`'s static `ExceptionHandlingInterceptor`, used when no registered
    /// interceptor handles an exception (stages E1-E3, server.error.*). It is not registered,
    /// so it is in effect on every server and cannot be removed.
    DefaultExceptionHandler,
    /// `LoggingInterceptor` (server.log.*): stages 12 and E2.
    Logging,
    /// `CorsInterceptor` (server.cors.*): stage 3, when gate `cors` is on.
    Cors,
}

impl Interceptor {
    /// The HAPI class.
    #[must_use]
    pub const fn class_name(self) -> &'static str {
        match self {
            Self::DefaultExceptionHandler => {
                "ca.uhn.fhir.rest.server.interceptor.ExceptionHandlingInterceptor"
            }
            Self::Logging => "ca.uhn.fhir.rest.server.interceptor.LoggingInterceptor",
            Self::Cors => "ca.uhn.fhir.rest.server.interceptor.CorsInterceptor",
        }
    }

    /// Whether `restfulServer` registers it (`registerInterceptor`), i.e. whether
    /// `wiring.yaml` lists it under `interceptors`; the default exception handler is not
    /// registered (`exception_handler: default`).
    #[must_use]
    pub const fn registered(self) -> bool {
        !matches!(self, Self::DefaultExceptionHandler)
    }
}

impl std::fmt::Debug for Pipeline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pipeline")
            .field("powered_by", &self.powered_by)
            .field("defaults", &self.defaults)
            .field("address", &self.address)
            .field("cors", &self.cors)
            .field("access", &self.access)
            .finish_non_exhaustive()
    }
}

impl Pipeline {
    /// The pipeline with `metadata` as the server's conformance handler
    /// (`GET`/`HEAD [base]/metadata`).
    #[must_use]
    pub fn new(metadata: Handler) -> Self {
        Self {
            powered_by: HeaderValue::from_str(&powered_by())
                .unwrap_or_else(|_| HeaderValue::from_static("Frevo")),
            metadata,
            defaults: Defaults::default(),
            address: AddressStrategy::default(),
            cors: None,
            access: None,
        }
    }

    /// The interceptors in effect (server.pipeline.001), in HAPI's registration order: the
    /// default exception handler, then `LoggingInterceptor`, then `CorsInterceptor` when gate
    /// `cors` is on (`StarterJpaConfig.restfulServer` registers the logger before CORS). The stages run each at its pointcut (module
    /// documentation); no two of them share one, so this order decides nothing at run time.
    #[must_use]
    pub fn interceptors(&self) -> Vec<Interceptor> {
        let mut out = vec![Interceptor::DefaultExceptionHandler];
        if self.access.is_some() {
            out.push(Interceptor::Logging);
        }
        if self.cors.is_some() {
            out.push(Interceptor::Cors);
        }
        out
    }

    /// The pipeline with the starter's `LoggingInterceptor` (server.log.*): its normal line at
    /// stage 12 and its error line at stage E2. [`Pipeline::new`] writes no access line.
    #[must_use]
    pub fn with_access_log(mut self, access: Option<AccessLog>) -> Self {
        self.access = access.map(Arc::new);
        self
    }

    /// The pipeline with the CORS configuration of `hapi.fhir.cors` at stage 3
    /// ([`Cors::from_app`], server.cors.*); `None` (gate `cors` off, server.cors.001) runs no
    /// CORS processing. [`Pipeline::new`] has none.
    #[must_use]
    pub fn with_cors(mut self, cors: Option<Cors>) -> Self {
        self.cors = cors.map(Arc::new);
        self
    }

    /// The pipeline with the server-address strategy `hapi.fhir.*` selects
    /// ([`AddressStrategy::from_app`], server.address.001-.005). [`Pipeline::new`] has the
    /// incoming-request strategy.
    #[must_use]
    pub fn with_address_strategy(mut self, address: AddressStrategy) -> Self {
        self.address = address;
        self
    }

    /// The pipeline with the server's default encoding and pretty mode
    /// (`hapi.fhir.default_encoding`, `hapi.fhir.default_pretty_print`; server.negotiate.008,
    /// .011). [`Pipeline::new`] has the class defaults (JSON, pretty).
    #[must_use]
    pub fn with_defaults(mut self, defaults: Defaults) -> Self {
        self.defaults = defaults;
        self
    }

    /// The FHIR servlet as a router whose every request runs [`Pipeline::handle`]. Routes
    /// added to it (tests) take precedence over the pipeline.
    pub fn router(self) -> Router {
        let pipeline = Arc::new(self);
        Router::new().fallback(move |request: Request| {
            let pipeline = Arc::clone(&pipeline);
            async move { pipeline.serve(request).await }
        })
    }

    /// Runs one request through the stages of the module documentation, reading its body
    /// first when the parameter stage needs it (a form `POST`, server.params.005, .006).
    pub async fn serve(&self, request: Request) -> Response {
        // the start time precedes reading the body, as the FHIR servlet receives the request
        // before HAPI reads it (server.pipeline.003)
        let started = Instant::now();
        let use_ = params::body_use(request.method(), request.uri().query(), request.headers());
        if use_ == BodyUse::None {
            if self.access.is_some() && accesslog::reads_body(request.headers()) {
                // `${requestBodyFhir}` may load the contents (server.log.002); the handler
                // gets them again
                let (parts, body) = request.into_parts();
                let raw = axum::body::to_bytes(body, usize::MAX).await.ok();
                let left = raw.clone().map_or_else(Body::empty, Body::from);
                return self.run(started, Request::from_parts(parts, left), None, raw);
            }
            return self.run(started, request, None, None);
        }
        let (parts, body) = request.into_parts();
        let (read, left) = match use_ {
            BodyUse::Contents => match axum::body::to_bytes(body, usize::MAX).await {
                // HAPI keeps the contents; a later reader gets them again
                Ok(bytes) => (params::Body::Contents(Ok(bytes.clone())), Body::from(bytes)),
                Err(e) => (params::Body::Contents(Err(e.to_string())), Body::empty()),
            },
            _ if params::container_reads_form(&parts.headers) => {
                // the container consumes the body it parses
                let bytes = axum::body::to_bytes(body, params::MAX_FORM_POST_SIZE)
                    .await
                    .ok();
                (params::Body::ContainerForm(bytes), Body::empty())
            }
            _ => {
                // declared over the form limit: the container reads none of it, answers, then
                // swallows the body (server.params.010); a request carrying `Expect` is left
                // as it was
                let body = if parts.headers.contains_key(axum::http::header::EXPECT) {
                    body
                } else if let Ok(runtime) = tokio::runtime::Handle::try_current() {
                    runtime.spawn(params::swallow::swallow(body));
                    Body::empty()
                } else {
                    body
                };
                (params::Body::ContainerForm(None), body)
            }
        };
        self.run(started, Request::from_parts(parts, left), Some(read), None)
    }

    /// Runs one request through the stages of the module documentation without reading its
    /// body: a form body's parameters are not seen ([`Pipeline::serve`] reads them).
    #[must_use]
    pub fn handle(&self, request: Request) -> Response {
        self.run(Instant::now(), request, None, None)
    }

    fn run(
        &self,
        started: Instant,
        request: Request,
        body: Option<params::Body>,
        raw: Option<Bytes>,
    ) -> Response {
        // 1. start time and request id
        let mut context = begin(started, &request, &self.defaults);
        // `RestfulServer.handleRequest` catches every `Throwable` of the stages after the
        // request id; a panic is Rust's counterpart of an exception that is not a HAPI request
        // error, and becomes the internal error of server.error.003 and .007 (E1-E3). The
        // stages share nothing mutable between requests (server.pipeline.004), and the context
        // a panic leaves half-written is only read for the request id, which stage 1 set.
        // The CORS headers stage 3 wrote for an allowed cross-origin request stay on every
        // answer after it, an error's included (server.cors.003, .012).
        let mut cors = CorsHeaders::new();
        let mut progress = Progress::default();
        let stages = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.stages(
                &mut context,
                &mut cors,
                &mut progress,
                &request,
                body.as_ref(),
            )
        }));
        let error = match stages {
            Ok(Stage::Finish(response)) => {
                // 12. normal completion: the access line
                if let Some(access) = &self.access {
                    access.completed_normally(&progress.facts(
                        &context,
                        &request,
                        raw.as_ref(),
                        Some(response.headers()),
                        None,
                    ));
                }
                return self.finish(&context, &cors, response);
            }
            Ok(Stage::Answered(response)) => return response,
            Ok(Stage::Failed(error)) => error,
            Err(payload) => FhirError::from_panic(&*payload),
        };
        // E1 (the default conversion is the error's own); E2. exception handling: the access
        // error line; E3. the OperationOutcome
        if let Some(access) = &self.access {
            let logged = access.handle_exception(&progress.facts(
                &context,
                &request,
                raw.as_ref(),
                None,
                Some(&error),
            ));
            if !logged {
                // the hook's failure escapes `handleRequest`: the container's error page,
                // Spring Boot's `500` document, with no FHIR header (server.log.004)
                return crate::listen::container_error(
                    &request,
                    request.uri().path(),
                    StatusCode::INTERNAL_SERVER_ERROR,
                );
            }
        }
        let answer = error.respond_as(&context.negotiated);
        self.finish(&context, &cors, answer)
    }

    /// Stages 2 to 13. A stage that answers the request itself returns
    /// [`Stage::Answered`]; an error is [`Stage::Failed`]; every answer but the first is
    /// written with the headers of [`Pipeline::finish`].
    fn stages(
        &self,
        context: &mut RequestContext,
        cors: &mut CorsHeaders,
        progress: &mut Progress,
        request: &Request,
        body: Option<&params::Body>,
    ) -> Stage {
        // 2. parameters
        match params::build_with_form(
            request.method(),
            request.uri().query(),
            request.headers(),
            body,
            request.extensions().get::<params::form::FormParams>(),
        ) {
            Ok(built) => {
                context.params = built.params;
                context.contents = built.contents;
                context.negotiated =
                    negotiate::negotiate(&context.params, request.headers(), false, &self.defaults);
            }
            Err(e) => return Stage::Failed(param_error(&e)),
        }
        // 3. incoming-request pre-processing: a stage that answers ends the request here
        if let Some(ended) = self.pre_process(context, cors, request) {
            return ended;
        }
        // 4. path parsing and server base
        context.request_path = parse_path(context.servlet.path_within_context());
        let parsed = route::parse(&context.request_path);
        let binary = match &parsed {
            Ok(path) => path.resource_name.as_deref() == Some(BINARY),
            Err(_) => {
                // the resource name is set before a later token is refused
                progress.resource_name = route::resource_name(&context.request_path);
                progress.resource_name.as_deref() == Some(BINARY)
            }
        };
        if binary {
            context.negotiated =
                negotiate::negotiate(&context.params, request.headers(), true, &self.defaults);
        }
        match parsed {
            Ok(path) => context.path = path,
            Err(e) => return Stage::Failed(e),
        }
        // the server base, once the path parsed; a failure is an internal error, for every
        // FHIR request (server.address.006)
        match self
            .address
            .determine(&context.servlet, request.uri().query(), request.headers())
        {
            Ok(determined) => context.server_address = determined,
            Err(e) => return Stage::Failed(FhirError::internal(e.0)),
        }
        // a `PUT`'s `Content-Location` is the request's id (`RestfulServer.java:1137-1144`)
        if context.method == Method::PUT {
            if let Some(location) = request.headers().get(axum::http::header::CONTENT_LOCATION) {
                context.path.content_location =
                    Some(location.as_bytes().iter().map(|&b| char::from(b)).collect());
            }
        }
        // 5. Accept-Encoding
        context.respond_gzip = respond_gzip(request.headers());
        // 6. pre-handler selection: nothing registered
        // 7. request validation
        if let Err(e) = params::validate(&context.params) {
            return Stage::Failed(param_error(&e));
        }
        // 8. handler selection
        let selected = route::select(
            &context.method,
            &context.path,
            &context.request_path,
            &context.params,
        );
        let route = match selected {
            Ok(route) => route,
            Err(e) => return Stage::Failed(e),
        };
        progress.operation = Some(route.operation_type());
        // 9, 10. post-processing, pre-handled: nothing registered
        // 11. the handler (12, normal completion, and 13, completion, follow in `run`)
        match route {
            Route::Conformance => Stage::Finish((self.metadata)(context, request)),
            Route::Paging => Stage::Failed(route::paging()),
            Route::OperationDefinitionRead => Stage::Failed(route::read_operation_definition(
                &context.path,
                &context.params,
            )),
        }
    }

    /// Stage 3 (`SERVER_INCOMING_REQUEST_PRE_PROCESSED`): `CorsInterceptor`, when gate `cors`
    /// is on. A preflight or a rejection is answered here and ends the request
    /// (server.pipeline.002); an allowed cross-origin request keeps its CORS headers for its
    /// answer; an `Origin` Spring cannot read is the internal error of server.cors.013.
    fn pre_process(
        &self,
        context: &RequestContext,
        written: &mut CorsHeaders,
        request: &Request,
    ) -> Option<Stage> {
        let cors = self.cors.as_deref()?;
        match cors.process(request.method(), request.headers(), &context.servlet) {
            Outcome::NotCors => None,
            Outcome::Allowed(headers) => {
                *written = headers;
                None
            }
            Outcome::Answered(response) => Some(Stage::Answered(response)),
            Outcome::Failed(message) => Some(Stage::Failed(FhirError::internal(message))),
        }
    }

    /// The headers `RestfulServer` adds to every answer the FHIR server writes:
    /// `X-Powered-By` (`addHeadersToResponse`, server.header.001) and `X-Request-ID`
    /// (`addRequestIdToResponse`, server.header.004).
    fn finish(
        &self,
        context: &RequestContext,
        cors: &CorsHeaders,
        mut response: Response,
    ) -> Response {
        let headers = response.headers_mut();
        for (name, value) in cors {
            headers.append(name.clone(), value.clone());
        }
        headers.insert(X_POWERED_BY, self.powered_by.clone());
        // the id is written as the container writes a header, in ISO-8859-1: an echoed id
        // above U+007F is its request bytes again (record `server.header.002-c`), not UTF-8
        let id = if context.request_id.is_ascii() {
            HeaderValue::from_str(&context.request_id)
        } else {
            HeaderValue::from_bytes(&latin1(&context.request_id))
        };
        if let Ok(id) = id {
            headers.insert(X_REQUEST_ID, id);
        }
        response
    }
}

/// How the stages of one request ended.
enum Stage {
    /// The handler's answer: the request completed normally; it gets `X-Powered-By` and
    /// `X-Request-ID`.
    Finish(Response),
    /// An error of a stage, answered with its OperationOutcome (stages E1-E3), which also
    /// gets the two headers.
    Failed(FhirError),
    /// An answer a pre-processing stage wrote itself (server.pipeline.002), as it is.
    Answered(Response),
}

/// What the stages learnt about a request that the request context does not hold, for the
/// access line (server.log.002).
#[derive(Debug, Default)]
struct Progress {
    /// `RestOperationTypeEnum`'s code of the binding handler selection chose.
    operation: Option<&'static str>,
    /// The resource name of a path that was then refused (stage 4).
    resource_name: Option<String>,
}

impl Progress {
    fn facts<'a>(
        &'a self,
        context: &'a RequestContext,
        request: &'a Request,
        body: Option<&'a Bytes>,
        response: Option<&'a HeaderMap>,
        exception: Option<&'a FhirError>,
    ) -> Facts<'a> {
        Facts {
            context,
            headers: request.headers(),
            response,
            operation: self.operation,
            resource_name: self
                .resource_name
                .as_deref()
                .or(context.path.resource_name.as_deref()),
            body,
            exception,
        }
    }
}

/// An error of the parameter stages (2, 7): the decoder's and `Collectors.toMap`'s exceptions
/// are internal errors, the others invalid requests.
fn param_error(error: &ParamError) -> FhirError {
    let message = error.message().to_owned();
    match error {
        ParamError::Decode(_) | ParamError::DuplicateKey(_) => FhirError::internal(message),
        ParamError::Contents(_) | ParamError::Elements(_) => FhirError::invalid_request(message),
    }
}

/// The resource name that makes negotiation strict (`RestfulServerUtils`).
const BINARY: &str = "Binary";

/// Stage 1: the start time, then the request id (`RestfulServer.getOrCreateRequestId`). The
/// negotiation sees no parameters yet.
fn begin(started: Instant, request: &Request, defaults: &Defaults) -> RequestContext {
    let request_id = request_id(request.headers()).unwrap_or_else(new_request_id);
    let params = Params::default();
    let negotiated = negotiate::negotiate(&params, request.headers(), false, defaults);
    RequestContext {
        started,
        request_id,
        method: request.method().clone(),
        request_path: String::new(),
        path: RequestPath::default(),
        query: request.uri().query().map(str::to_owned),
        params,
        contents: None,
        respond_gzip: false,
        negotiated,
        servlet: request
            .extensions()
            .get::<ServletRequest>()
            .cloned()
            .unwrap_or_else(|| ServletRequest::new(request.headers(), request.uri(), None)),
        server_address: String::new(),
    }
}

/// Stage 4: the request path beneath the FHIR servlet, its leading `/` removed
/// ([`route::request_path`]).
fn parse_path(path: &str) -> String {
    route::request_path(path).to_owned()
}

/// Stage 5: `Accept-Encoding`, its first value trimmed and split at `\s*,\s*`, lists the exact
/// token `gzip` (`RestfulServer.handleRequest`).
#[must_use]
pub fn respond_gzip(headers: &HeaderMap) -> bool {
    headers
        .get(ACCEPT_ENCODING)
        .map(|v| {
            let text: String = v.as_bytes().iter().map(|&b| char::from(b)).collect();
            text.trim()
                .split(',')
                .map(|part| part.trim_matches(is_java_regex_space))
                .any(|part| part == "gzip")
        })
        .unwrap_or(false)
}

/// The characters of Java's regex `\s`: space, `\t`, `\n`, `\u{b}`, `\f`, `\r`.
fn is_java_regex_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

/// `ServletRequestTracing.maybeGetRequestId`: the first `X-Request-ID` header (any case), its
/// bytes read as ISO-8859-1, when it is not blank and every character is a letter or digit
/// (`Character.isLetterOrDigit`) or one of `.`, `-`, `_` and space (server.header.002).
/// `None` asks for a generated id (server.header.003).
#[must_use]
pub fn request_id(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(X_REQUEST_ID)?;
    let text: String = value.as_bytes().iter().map(|&b| char::from(b)).collect();
    let blank = text.chars().all(is_java_whitespace);
    let valid = text
        .chars()
        .all(|c| is_java_letter_or_digit(c) || matches!(c, '.' | '-' | '_' | ' '));
    (!blank && valid).then_some(text)
}

/// `Character.isLetterOrDigit` for a character of ISO-8859-1: the letters (general category
/// `L*`, which within U+0000-U+00FF is exactly Unicode `Alphabetic`) and `0`-`9` (the only
/// `Nd` characters there; `²`, `³`, `¹`, `¼`-`¾` are `No` and do not count).
fn is_java_letter_or_digit(c: char) -> bool {
    c.is_ascii_digit() || (u32::from(c) <= 0xFF && c.is_alphabetic())
}

/// `Character.isWhitespace` (commons-lang `isBlank`) for a character of ISO-8859-1.
fn is_java_whitespace(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{1c}'..='\u{1f}'
    )
}

/// The ISO-8859-1 bytes of a string whose characters are all within U+0000-U+00FF (an echoed
/// request id).
pub(crate) fn latin1(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
        .collect()
}

/// The 62 symbols of `RandomStringUtils.randomAlphanumeric`.
const ALPHANUMERIC: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// `RestfulServer.newRequestId`: 16 characters drawn uniformly from `A`-`Z`, `a`-`z`, `0`-`9`
/// (server.header.003), from the operating system's random source (ADR 0008). A byte is
/// used only below 248 (four times 62), so each symbol is equally likely.
#[must_use]
pub fn new_request_id() -> String {
    const LIMIT: u8 = 248;
    let mut id = String::with_capacity(REQUEST_ID_LENGTH);
    let mut buf = [0u8; 32];
    while id.len() < REQUEST_ID_LENGTH {
        if getrandom::fill(&mut buf).is_err() {
            // The operating system's source failed: the clock and a counter still give an
            // id of the right form, distinct within the process.
            fallback_bytes(&mut buf);
        }
        for &b in &buf {
            if b < LIMIT && id.len() < REQUEST_ID_LENGTH {
                id.push(char::from(ALPHANUMERIC[usize::from(b % 62)]));
            }
        }
    }
    id
}

/// Bytes from the clock and a process-wide counter, for the case the operating system's
/// random source fails.
pub(crate) fn fallback_bytes(buf: &mut [u8]) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let mut x = COUNTER.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed)
        ^ u64::try_from(nanos & u128::from(u64::MAX)).unwrap_or_default();
    for b in buf.iter_mut() {
        // xorshift64*
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        *b = x.wrapping_mul(0x2545_F491_4F6C_DD1D).to_be_bytes()[0];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;
    use axum::response::IntoResponse;

    fn headers(pairs: &[(&str, &[u8])]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (n, v) in pairs {
            h.append(
                HeaderName::from_bytes(n.as_bytes()).unwrap(),
                HeaderValue::from_bytes(v).unwrap(),
            );
        }
        h
    }

    // covers: server.header.002
    #[test]
    fn a_valid_request_id_is_echoed() {
        assert_eq!(
            request_id(&headers(&[("X-Request-ID", b"abc-1.2_3 4")])).as_deref(),
            Some("abc-1.2_3 4")
        );
        // the first header, whatever the name's case
        assert_eq!(
            request_id(&headers(&[
                ("x-request-id", b"abc"),
                ("X-Request-ID", b"second")
            ]))
            .as_deref(),
            Some("abc")
        );
        // ISO-8859-1 letters count (`é`), superscript digits do not (`²`)
        assert_eq!(
            request_id(&headers(&[("X-Request-ID", b"caf\xe9")])).as_deref(),
            Some("caf\u{e9}")
        );
        assert_eq!(request_id(&headers(&[("X-Request-ID", b"a\xb2")])), None);
    }

    // covers: server.header.003
    #[test]
    fn otherwise_a_request_id_is_generated() {
        for bad in [&b"a/b"[..], b"a:b", b"   ", b"", b"a\tb"] {
            assert_eq!(
                request_id(&headers(&[("X-Request-ID", bad)])),
                None,
                "{bad:?}"
            );
        }
        assert_eq!(request_id(&HeaderMap::new()), None);
        let a = new_request_id();
        let b = new_request_id();
        assert_eq!(a.len(), REQUEST_ID_LENGTH);
        assert!(a.bytes().all(|c| c.is_ascii_alphanumeric()), "{a}");
        assert_ne!(a, b, "new for each request");
    }

    // covers: server.header.003
    #[test]
    fn generated_ids_use_every_symbol() {
        let mut seen = [false; 128];
        for _ in 0..200 {
            for c in new_request_id().bytes() {
                seen[usize::from(c)] = true;
            }
        }
        for &c in ALPHANUMERIC {
            assert!(seen[usize::from(c)], "{} never drawn", char::from(c));
        }
    }

    // covers: server.header.001
    #[test]
    fn x_powered_by_names_frevo() {
        assert_eq!(
            powered_by(),
            format!("Frevo {VERSION} REST Server (FHIR Server; FHIR 4.0.1/R4)")
        );
    }

    #[test]
    fn gzip_is_the_exact_token() {
        assert!(respond_gzip(&headers(&[(
            "Accept-Encoding",
            b" deflate , gzip "
        )])));
        assert!(!respond_gzip(&headers(&[("Accept-Encoding", b"gzip;q=1")])));
        assert!(!respond_gzip(&headers(&[("Accept-Encoding", b"GZIP")])));
        assert!(!respond_gzip(&HeaderMap::new()));
    }

    // covers: server.header.004, server.header.005, server.pipeline.003
    #[test]
    fn every_answer_carries_the_two_headers_and_the_start_precedes_the_handler() {
        let seen = Arc::new(std::sync::Mutex::new(None));
        let record = Arc::clone(&seen);
        let pipeline = Pipeline::new(Arc::new(move |ctx: &RequestContext, _: &Request| {
            *record.lock().unwrap() = Some((ctx.request_id.clone(), ctx.elapsed()));
            StatusCode::OK.into_response()
        }));
        let request = |target: &str, id: Option<&str>| {
            let mut b = Request::builder().uri(target);
            if let Some(id) = id {
                b = b.header("X-Request-ID", id);
            }
            b.body(axum::body::Body::empty()).unwrap()
        };
        let r = pipeline.handle(request("/fhir/metadata", Some("abc")));
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()[X_REQUEST_ID], "abc");
        assert_eq!(r.headers()[X_POWERED_BY], powered_by().as_str());
        assert_eq!(r.headers().len(), 2, "no other header: {:?}", r.headers());
        let (id, _elapsed) = seen.lock().unwrap().clone().unwrap();
        assert_eq!(id, "abc", "the handler sees the id the response carries");
        let r = pipeline.handle(request("/fhir/Foo", None));
        assert_eq!(r.headers()[X_POWERED_BY], powered_by().as_str());
        let id = r.headers()[X_REQUEST_ID].to_str().unwrap();
        assert_eq!(id.len(), REQUEST_ID_LENGTH);
    }

    fn recording() -> (Pipeline, Arc<std::sync::Mutex<Option<RequestContext>>>) {
        let seen = Arc::new(std::sync::Mutex::new(None));
        let record = Arc::clone(&seen);
        let pipeline = Pipeline::new(Arc::new(move |ctx: &RequestContext, _: &Request| {
            *record.lock().unwrap() = Some(ctx.clone());
            StatusCode::OK.into_response()
        }));
        (pipeline, seen)
    }

    fn post(target: &str, headers: &[(&str, &str)], body: &'static [u8]) -> Request {
        let mut b = Request::builder().method(Method::POST).uri(target);
        for (n, v) in headers {
            b = b.header(*n, *v);
        }
        b.body(Body::from(body)).unwrap()
    }

    // covers: server.params.001, server.params.003, server.params.008
    #[tokio::test(flavor = "multi_thread")]
    async fn the_handler_sees_the_map_and_parameter_errors_end_the_request() {
        let (pipeline, seen) = recording();
        let get = |target: &str| Request::builder().uri(target).body(Body::empty()).unwrap();
        let r = pipeline.serve(get("/fhir/metadata?b=1&a=2&_count=3")).await;
        assert_eq!(r.status(), StatusCode::OK);
        let ctx = seen.lock().unwrap().take().unwrap();
        assert_eq!(ctx.params.key_set_string(), "[a, b, _count]");
        // stage 2: a malformed escape, before handler selection
        let r = pipeline.serve(get("/fhir/metadata?a=%zz")).await;
        assert_eq!(r.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert!(r.headers().contains_key(X_POWERED_BY));
        assert!(r.headers().contains_key(X_REQUEST_ID));
        // stage 7: `_elements`
        let r = pipeline.serve(get("/fhir/metadata?_elements=a:b")).await;
        assert_eq!(r.status(), StatusCode::BAD_REQUEST);
        assert!(seen.lock().unwrap().is_none(), "no handler ran");
    }

    // covers: server.params.005, server.params.006
    #[tokio::test(flavor = "multi_thread")]
    async fn serve_reads_a_form_body_when_the_map_needs_it() {
        let (pipeline, _) = recording();
        let form = ("Content-Type", params::FORM_URLENCODED);
        // a form POST with a query: HAPI's contents, here not gzip data
        let r = pipeline
            .serve(post(
                "/fhir/_history?a=1",
                &[form, ("Content-Encoding", "gzip")],
                b"b=2&a=3",
            ))
            .await;
        assert_eq!(r.status(), StatusCode::BAD_REQUEST);
        // the body's parameters reach stage 7: HAPI's parser (with a query), the container's
        // (without), and neither with a Content-Encoding (server.params.007)
        for target in ["/fhir/metadata?x=1", "/fhir/metadata"] {
            let r = pipeline
                .serve(post(target, &[form], b"_elements=a:b"))
                .await;
            assert_eq!(r.status(), StatusCode::BAD_REQUEST, "{target}");
        }
        let r = pipeline
            .serve(post(
                "/fhir/metadata",
                &[form, ("Content-Encoding", "br")],
                b"_elements=a:b",
            ))
            .await;
        assert_eq!(
            r.status(),
            StatusCode::METHOD_NOT_ALLOWED,
            "HAPI-0388, not the body's _elements"
        );
        // `handle` reads no body
        let r = pipeline.handle(post("/fhir/metadata", &[form], b"_elements=a:b"));
        assert_eq!(r.status(), StatusCode::METHOD_NOT_ALLOWED);
    }

    // covers: server.error.003, server.error.004
    #[tokio::test]
    async fn a_panicking_handler_is_an_internal_error_with_the_error_headers() {
        let pipeline = Pipeline::new(Arc::new(|_: &RequestContext, _: &Request| -> Response {
            // a handler that had started a compressed answer before it failed
            let _started = [(axum::http::header::CONTENT_ENCODING, "gzip")].into_response();
            panic!("the cause's message")
        }));
        let r = pipeline.handle(
            Request::builder()
                .uri("/fhir/metadata?_summary=count")
                .header("X-Request-ID", "abc")
                .header("Accept-Encoding", "gzip")
                .body(axum::body::Body::empty())
                .unwrap(),
        );
        assert_eq!(r.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(r.headers()[X_REQUEST_ID], "abc");
        assert_eq!(r.headers()[X_POWERED_BY], powered_by().as_str());
        assert_eq!(
            r.headers()[axum::http::header::CONTENT_TYPE],
            crate::error::FHIR_JSON_UTF8
        );
        assert!(
            r.headers()
                .get(axum::http::header::CONTENT_ENCODING)
                .is_none()
        );
        let body = axum::body::to_bytes(r.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(
            std::str::from_utf8(&body).unwrap(),
            FhirError::internal("the cause's message".into()).operation_outcome()
        );
    }

    // covers: server.error.008
    // A parser error is HAPI's `DataFormatException`, which
    // `ExceptionHandlingInterceptor.preProcessOutgoingException` converts to an
    // `InvalidRequestException` (`ExceptionHandlingInterceptor.java:153-156`): status `400`, one
    // issue `error`/`processing` whose diagnostics is the parser error's own message. Frevo's
    // parser is `frevo-model`'s decoder; a handler fails, as the pipeline documents, by
    // unwinding, here with the decoder's own error as the payload.
    #[tokio::test]
    async fn a_parser_error_is_a_400_with_the_parsers_message() {
        let failure = frevo_model::decode(
            b"{\"resourceType\":\"Patient\",",
            frevo_model::ParseMode::Strict,
        )
        .expect_err("a truncated resource body does not decode");
        let message = failure.to_string();
        let payload = failure.clone();
        let pipeline = Pipeline::new(Arc::new(
            move |_: &RequestContext, _: &Request| -> Response {
                std::panic::panic_any(payload.clone())
            },
        ));
        let r = pipeline.handle(
            Request::builder()
                .uri("/fhir/metadata")
                .body(axum::body::Body::empty())
                .unwrap(),
        );
        assert_eq!(
            r.status(),
            StatusCode::BAD_REQUEST,
            "a parser error is a 400"
        );
        let body = axum::body::to_bytes(r.into_body(), usize::MAX)
            .await
            .unwrap();
        let oo: serde_json::Value = serde_json::from_slice(&body).expect("an OperationOutcome");
        assert_eq!(oo["resourceType"], "OperationOutcome");
        let issues = oo["issue"].as_array().expect("issue");
        assert_eq!(issues.len(), 1, "one issue: {oo}");
        assert_eq!(issues[0]["severity"], "error");
        assert_eq!(issues[0]["code"], "processing");
        assert_eq!(issues[0]["diagnostics"].as_str(), Some(message.as_str()));
    }

    #[test]
    fn the_path_beneath_the_servlet() {
        assert_eq!(parse_path("/fhir/metadata"), "metadata");
        assert_eq!(parse_path("/fhir"), "");
        assert_eq!(parse_path("/fhir/"), "");
        assert_eq!(parse_path("/fhir/Foo/$a/$b"), "Foo/$a/$b");
    }

    /// `harness/server-probe/wiring.yaml`'s `interceptors` list, in its order.
    fn probe_interceptors() -> (String, Vec<String>) {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../harness/server-probe/wiring.yaml"
        );
        let text = std::fs::read_to_string(path).expect("wiring.yaml");
        let mut handler = String::new();
        let mut list = Vec::new();
        let mut inside = false;
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("exception_handler:") {
                handler = v.trim().to_owned();
            }
            if line.starts_with("interceptors:") {
                inside = true;
                continue;
            }
            if inside {
                match line.strip_prefix("  - ") {
                    Some(class) => list.push(class.trim().to_owned()),
                    None => inside = false,
                }
            }
        }
        (handler, list)
    }

    // covers: server.pipeline.001
    #[test]
    fn the_interceptors_in_effect_are_the_probes() {
        let handler: Handler = Arc::new(|_: &RequestContext, _: &Request| -> Response {
            StatusCode::OK.into_response()
        });
        let access = || {
            AccessLog::new(
                accesslog::DEFAULT_NAME,
                accesslog::DEFAULT_FORMAT,
                accesslog::DEFAULT_ERROR_FORMAT,
                true,
                1,
                "",
                None,
            )
        };
        let cors = Cors::new(&[Some("*".to_owned())], &[], &[], &[], false);
        // the packaged configuration: the access log always, CORS with gate `cors` on
        let packaged = Pipeline::new(Arc::clone(&handler))
            .with_access_log(Some(access()))
            .with_cors(Some(cors));
        assert_eq!(
            packaged.interceptors(),
            [
                Interceptor::DefaultExceptionHandler,
                Interceptor::Logging,
                Interceptor::Cors
            ]
        );
        let (default, registered) = probe_interceptors();
        assert_eq!(
            default, "default",
            "the probe keeps the default exception handler"
        );
        let ours: Vec<&str> = packaged
            .interceptors()
            .into_iter()
            .filter(|i| i.registered())
            .map(Interceptor::class_name)
            .collect();
        assert_eq!(ours, registered, "wiring.yaml's interceptors, in order");
        // gate `cors` off: no CORS processor
        let no_cors = Pipeline::new(handler).with_access_log(Some(access()));
        assert_eq!(
            no_cors.interceptors(),
            [Interceptor::DefaultExceptionHandler, Interceptor::Logging]
        );
    }
}
