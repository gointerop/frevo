#!/usr/bin/env python3
"""Response normalisation for differential testing.

Two conformant FHIR servers answering identical requests differ in ways that
carry no meaning: they assign different resource ids, stamp different
timestamps, mint different paging tokens, and may order a Bundle's entries
differently where the specification leaves the order undefined. Comparing raw
responses would therefore report a diff on nearly every case.

Normalisation removes exactly those differences -- and nothing else.

**Every rule you apply is a field you have stopped checking.** A too-broad rule
turns a parity test into a test that passes whatever the server does, which is
worse than having no test, because it reports confidence that was never earned.
Rules are therefore opt-in per case, named in the corpus entry, and each one is
documented below with what it stops checking.

Never add a rule to make a diff go away. A real difference is either a bug or a
recorded deviation in docs/deviations.md.
"""
from __future__ import annotations

import copy
import json
import re
from typing import Any

# --------------------------------------------------------------------------
# Rule catalogue
# --------------------------------------------------------------------------
# name -> what it does, and what it stops checking.
RULES: dict[str, str] = {
    "ids": (
        "Replaces server-assigned resource ids with stable placeholders, "
        "consistently within one response (first-seen order). "
        "STOPS CHECKING: the literal id values. Still checks that the same id "
        "is used in the same places, so broken internal references are caught."
    ),
    "meta_lastupdated": (
        "Replaces meta.lastUpdated with a placeholder. "
        "STOPS CHECKING: the instant a resource was written."
    ),
    "meta_versionid": (
        "Replaces meta.versionId with a placeholder. "
        "STOPS CHECKING: version numbering. Use only where the case does not "
        "concern versioning -- history and optimistic-locking cases must not "
        "use this rule."
    ),
    "timestamps": (
        "Replaces server-generated instants outside meta (Bundle.timestamp, "
        "OperationOutcome issue timings, job timestamps). "
        "STOPS CHECKING: those instants. Does NOT touch clinical dates, which "
        "come from the request and must match exactly."
    ),
    "paging_links": (
        "Normalises Bundle.link urls: strips the server base and replaces "
        "opaque continuation tokens. "
        "STOPS CHECKING: the token format. Still checks which relations are "
        "present (self/next/previous/first/last), which is the behaviour that "
        "matters."
    ),
    "bundle_entry_order": (
        "Sorts Bundle.entry by a content hash. "
        "STOPS CHECKING: entry order. Only legitimate where the specification "
        "leaves order undefined -- NOT for a sorted search (_sort), a "
        "transaction response (which must mirror request order), or history "
        "(which is ordered by time)."
    ),
    "base_url": (
        "Replaces the server's own base url wherever it appears. "
        "STOPS CHECKING: absolute url construction beyond the base."
    ),
    "narrative": (
        "Removes generated narrative (text.div). "
        "STOPS CHECKING: narrative content entirely. HAPI templates with "
        "Thymeleaf and Frevo with minijinja, so identical narrative is not "
        "achievable; narrative parity is tracked separately."
    ),
    "outcome_text": (
        "Removes OperationOutcome issue.diagnostics and text, keeping "
        "severity, code, and expression/location. "
        "STOPS CHECKING: human-readable message wording. Message-text parity "
        "is far more expensive than severity parity; where a case needs exact "
        "wording, do not use this rule."
    ),
    "etag": (
        "Normalises ETag and Content-Location headers. "
        "STOPS CHECKING: the literal version token in those headers."
    ),
    "_last_modified_note": (
        "Not a rule you select. The Last-Modified header's value is "
        "placeholdered whenever meta_lastupdated or timestamps is applied, "
        "because it carries the same server-generated instant. "
        "STOPS CHECKING: that instant. The header's presence is still checked."
    ),
    "volatile_headers": (
        "Drops Date, Server, X-Powered-By, Content-Length, Keep-Alive and "
        "similar transport headers. "
        "STOPS CHECKING: nothing of FHIR significance."
    ),

    # ---- wire-level rules (transport: wire corpora; add-server-skeleton, server.oracle.001-.004).
    # They act on WireNormalizer's form of an answer: status, the header list (stably sorted by
    # name, so repeated headers keep their order), the body as text, the access-log lines.
    "request_id_generated": (
        "X-Request-ID: a value matching ^[A-Za-z0-9]{16}$ becomes <generated>; any other value "
        "becomes <invalid-request-id:VALUE>, so a malformed id is still a diff. "
        "STOPS CHECKING: which random id was generated. Not for cases that send a valid "
        "X-Request-ID (server.header.002), whose echo is compared exactly."
    ),
    "date_header": (
        "Date: an RFC 1123 GMT date becomes <date>; anything else stays a diff. "
        "STOPS CHECKING: the instant of the answer. Presence and form are still checked."
    ),
    "framing_headers": (
        "Drops Content-Length, Transfer-Encoding, Connection and Keep-Alive. "
        "STOPS CHECKING: how the body is framed and whether the connection is kept. The body "
        "itself is still compared byte for byte (after de-chunking)."
    ),
    "powered_by_dev0040": (
        "X-Powered-By: a leading 'HAPI FHIR 8.12.0' or 'Frevo <version>' becomes <server> "
        "(DEV-0040, identity strings). STOPS CHECKING: the product name and version only; the "
        "rest of the value, ' REST Server (FHIR Server; FHIR 4.0.1/R4)', is compared."
    ),
    "spring_error_timestamp": (
        "Spring Boot's error answer outside the FHIR base: the JSON member \"timestamp\" "
        "(epoch milliseconds, or with gate tester off Jackson's ISO-8601 string "
        "yyyy-MM-dd'T'HH:mm:ss.SSS+00:00, whose quotes stay) becomes <timestamp>, and the "
        "Whitelabel page's date line "
        "(java.util.Date.toString form) becomes <timestamp>; another form stays a diff. "
        "STOPS CHECKING: the instant of the error."
    ),
    "header_name_case": (
        "Header names are compared lower-cased. STOPS CHECKING: the spelling of header names, "
        "which HTTP says is not significant (Tomcat writes X-Powered-By, hyper x-powered-by). "
        "Values are not touched."
    ),
    "content_location_capability": (
        "Content-Location of a CapabilityStatement answer: the trailing "
        "/CapabilityStatement/<uuid> must name the body's own id, which becomes <id> "
        "(server.header.006); an answer with no body (HEAD, server.metadata.018) has no id to "
        "agree with, so there a lower-case version-4 UUID becomes <id>. The side's own base is "
        "always replaced by <base> in Content-Location and Location. STOPS CHECKING: the random "
        "id, but not that header and body agree on it."
    ),
    "headers_only": (
        "The body is not compared; status and headers are. For a live-HAPI answer whose body "
        "depends on which providers are wired (a CapabilityStatement, HAPI-0302): its body is "
        "graded by a twin case of harness/corpus/server-probe.yaml (server.oracle.001). "
        "STOPS CHECKING: the body entirely."
    ),
    "capability_id": (
        "Every version-4 UUID in the body or in Content-Location becomes <uuid:N>, N counted "
        "in first-seen order across all exchanges of the case; a UUID that is not lower-case "
        "version 4 stays a diff. STOPS CHECKING: the random ids, but not which answers share "
        "one (server.metadata.005, .015-.017)."
    ),
    "capability_date": (
        "CapabilityStatement.date becomes <date> when it has the form of an instant "
        "(seconds or milliseconds, Z or an offset). STOPS CHECKING: the generation or build "
        "time (server.metadata.007); its form is checked."
    ),
    "identity_dev0040": (
        "The identity strings of DEV-0040 in a CapabilityStatement: 'HAPI FHIR Server' and "
        "'Frevo' (text.div, software.name), 'HAPI FHIR R4 Server' and 'Frevo R4 Server' "
        "(implementation.description), the software.version '8.12.0' and Frevo's version, each "
        "become <name>, <name> R4 Server, <version>. STOPS CHECKING: the product name and "
        "version; their positions and the rest of the body are compared."
    ),
    "java_identity_hash": (
        "The default Object.toString of a Java String array in an error message, "
        "'[Ljava.lang.String;@' and its identity hash (1 to 8 lower-case hex digits), becomes "
        "'[Ljava.lang.String;@<hash>' (server.params.009-d: Collectors.toMap's 'Duplicate key' "
        "message names the two merged values that way). STOPS CHECKING: the JVM identity hash, "
        "an address-derived value no other implementation can reproduce; the type prefix, the "
        "rest of the message and the number of values named are compared."
    ),
    "highlighter_page": (
        "The three per-request values of the HTML page HAPI's ResponseHighlighterInterceptor "
        "writes: the two elapsed times ('Response generated in 2ms', 'in approximately 1ms') "
        "become <n>, and the X-Request-ID value in its header table becomes <generated> when it "
        "has the generated form (^[A-Za-z0-9]{16}$). Used only on DEV-0039 cases graded with "
        "expect_as, whose own body Frevo is never compared with; it keeps the self-test "
        "(server.oracle.001) stable. STOPS CHECKING: those three values."
    ),
    "format_dev0039": (
        "Applied to the HAPI side only: CapabilityStatement.format keeps only "
        "application/fhir+json and json, re-written in the layout it had (DEV-0039: Frevo "
        "lists the encodings it writes). STOPS CHECKING: HAPI's XML, Turtle and highlighter "
        "entries; Frevo's list is compared whole."
    ),
}

PLACEHOLDER_ID = "<id:{}>"
PLACEHOLDER_TS = "<timestamp>"
PLACEHOLDER_VER = "<version>"
PLACEHOLDER_TOKEN = "<token>"

INSTANT_RE = re.compile(
    r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?(Z|[+-]\d{2}:\d{2})$"
)
UUID_RE = re.compile(
    r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}"
)

# Instants that a server generates rather than echoes. Clinical dates are
# deliberately absent: they come from the request and a difference in them is a
# real bug.
GENERATED_INSTANT_KEYS = {
    "timestamp",      # Bundle.timestamp
    "lastUpdated",
    "lastModified",   # Bundle.entry.response.lastModified
    "issued",         # only inside a Bundle wrapper; see _walk
    "startTime", "endTime", "createTime", "transactionTime",
    "expiry", "authored",
}

VOLATILE_HEADERS = {
    "date", "server", "x-powered-by", "content-length", "keep-alive",
    "connection", "transfer-encoding", "x-request-id", "x-correlation-id",
    "vary", "set-cookie", "strict-transport-security",
}


class Normalizer:
    """Applies a named set of rules to one response.

    Id mapping is per-response and order-based, so two servers that assign
    different ids still normalise to the same placeholders as long as they use
    them in the same structural positions.
    """

    def __init__(self, rules: list[str], base_urls: list[str] | None = None,
                 tokens: dict[str, str] | None = None):
        # Entries starting with "_" are documentation of implicit behaviour,
        # not selectable rules; selecting one would do nothing and imply it had.
        selectable = {k for k in RULES if not k.startswith("_")}
        unknown = [r for r in rules if r not in selectable]
        if unknown:
            raise ValueError(
                f"unknown normalisation rule(s): {unknown}. "
                f"Known rules: {sorted(RULES)}. "
                "A rule must be defined and documented before it can be used -- "
                "an undefined rule would silently normalise nothing."
            )
        self.rules = set(rules)
        self.base_urls = [u.rstrip("/") for u in (base_urls or []) if u]
        # Harness-level substitutions, applied unconditionally and independently
        # of the named rules. These are values that differ between the two runs
        # *by construction* rather than because the servers disagree: above all
        # the per-run isolation tag, which each run generates for itself and
        # then writes into the resources it creates. Without this the tag shows
        # up as a diff on every case that uses it.
        self.tokens = dict(tokens or {})
        # Longest first, so one token cannot partially shadow another.
        self._token_order = sorted(self.tokens, key=len, reverse=True)
        self._id_map: dict[str, str] = {}

    # ---- helpers ---------------------------------------------------------
    def _placeholder_for(self, raw: str) -> str:
        if raw not in self._id_map:
            self._id_map[raw] = PLACEHOLDER_ID.format(len(self._id_map))
        return self._id_map[raw]

    def _strip_base(self, s: str) -> str:
        for b in self.base_urls:
            s = s.replace(b, "<base>")
        return s

    # ---- body ------------------------------------------------------------
    def body(self, obj: Any) -> Any:
        obj = copy.deepcopy(obj)
        obj = self._walk(obj, path=())
        if "bundle_entry_order" in self.rules:
            obj = self._sort_bundles(obj)
        return obj

    def _walk(self, node: Any, path: tuple[str, ...]) -> Any:
        if isinstance(node, dict):
            out: dict[str, Any] = {}
            rt = node.get("resourceType")

            for k, v in node.items():
                # --- narrative
                if "narrative" in self.rules and k == "text" and isinstance(v, dict) \
                        and "div" in v:
                    out[k] = {"status": v.get("status"), "div": "<narrative>"}
                    continue

                # --- OperationOutcome wording
                if "outcome_text" in self.rules and rt == "OperationOutcome" \
                        and k == "issue" and isinstance(v, list):
                    out[k] = [
                        {
                            ik: ("<diagnostics>" if ik == "diagnostics" else
                                 self._walk(iv, path + (k, ik)))
                            for ik, iv in issue.items()
                            if ik != "details"
                        }
                        for issue in v if isinstance(issue, dict)
                    ]
                    continue

                # --- meta
                if k == "meta" and isinstance(v, dict):
                    m = dict(v)
                    if "meta_lastupdated" in self.rules and "lastUpdated" in m:
                        m["lastUpdated"] = PLACEHOLDER_TS
                    if "meta_versionid" in self.rules and "versionId" in m:
                        m["versionId"] = PLACEHOLDER_VER
                    out[k] = self._walk(m, path + (k,))
                    continue

                # --- resource id
                if "ids" in self.rules and k == "id" and isinstance(v, str) and rt:
                    out[k] = self._placeholder_for(v)
                    continue

                # --- Bundle.link
                if "paging_links" in self.rules and k == "link" and isinstance(v, list) \
                        and rt == "Bundle":
                    out[k] = [self._normalise_link(l) for l in v]
                    continue

                # --- generated instants
                if "timestamps" in self.rules and k in GENERATED_INSTANT_KEYS \
                        and isinstance(v, str) and INSTANT_RE.match(v):
                    # Bundle.timestamp and job timestamps are generated. An
                    # Observation.issued echoed from the request is not, so only
                    # normalise `issued` inside a Bundle wrapper, not on a
                    # stored clinical resource.
                    if k != "issued" or rt == "Bundle":
                        out[k] = PLACEHOLDER_TS
                        continue

                out[k] = self._walk(v, path + (k,))

            # Reference / fullUrl rewriting happens after the dict is built so
            # the id map is populated by the owning resource first.
            return self._rewrite_refs(out)

        if isinstance(node, list):
            return [self._walk(v, path) for v in node]

        if isinstance(node, str):
            return self._scalar(node)

        return node

    def _apply_tokens(self, s: str) -> str:
        for t in self._token_order:
            if t and t in s:
                s = s.replace(t, self.tokens[t])
        return s

    def _scalar(self, s: str) -> str:
        if "base_url" in self.rules or "paging_links" in self.rules:
            s = self._strip_base(s)
        return self._apply_tokens(s)

    def _rewrite_refs(self, node: dict[str, Any]) -> dict[str, Any]:
        if "ids" not in self.rules:
            return node
        for key in ("reference", "fullUrl", "url", "location"):
            v = node.get(key)
            if not isinstance(v, str):
                continue
            node[key] = self._rewrite_ref_string(v)
        return node

    def _rewrite_ref_string(self, v: str) -> str:
        v = self._apply_tokens(self._strip_base(v))
        # Type/id, Type/id/_history/vid, urn:uuid:...
        m = re.match(r"^(?:<base>/)?([A-Z][A-Za-z]+)/([A-Za-z0-9._-]{1,64})(/_history/.+)?$", v)
        if m:
            typ, rid, hist = m.groups()
            new = f"{typ}/{self._placeholder_for(rid)}"
            if hist:
                if "meta_versionid" in self.rules:
                    new += "/_history/" + PLACEHOLDER_VER
                else:
                    new += hist
            return new
        if v.startswith("urn:uuid:"):
            return "urn:uuid:" + self._placeholder_for(v[len("urn:uuid:"):])
        if UUID_RE.fullmatch(v):
            return self._placeholder_for(v)
        return v

    def _normalise_link(self, link: Any) -> Any:
        if not isinstance(link, dict):
            return link
        out = dict(link)
        url = out.get("url")
        if isinstance(url, str):
            url = self._apply_tokens(self._strip_base(url))
            # A link url embeds the resource id for instance-level queries
            # (<base>/Patient/1024/_history). Rewrite those through the same id
            # map as the bodies, so the link is still checked for pointing at
            # the same resource -- rather than tokenising the id, which would
            # stop checking that. `_history` is lower-case so the version
            # segment is left alone.
            if "ids" in self.rules:
                url = re.sub(
                    r"\b([A-Z][A-Za-z]+)/([A-Za-z0-9._-]{1,64})",
                    lambda m: f"{m.group(1)}/{self._placeholder_for(m.group(2))}",
                    url,
                )
            # HAPI's continuation tokens look like
            # ?_getpages=<uuid>&_getpagesoffset=20&...
            url = re.sub(r"(_getpages=)[^&]+", r"\1" + PLACEHOLDER_TOKEN, url)
            url = re.sub(r"(_searchId=)[^&]+", r"\1" + PLACEHOLDER_TOKEN, url)
            url = re.sub(r"(_pageId=)[^&]+", r"\1" + PLACEHOLDER_TOKEN, url)
            url = UUID_RE.sub(PLACEHOLDER_TOKEN, url)
            # Query parameter order is not significant.
            if "?" in url:
                head, _, q = url.partition("?")
                parts = sorted(p for p in q.split("&") if p)
                url = head + "?" + "&".join(parts)
            out["url"] = url
        return out

    def _sort_bundles(self, node: Any) -> Any:
        if isinstance(node, dict):
            out = {k: self._sort_bundles(v) for k, v in node.items()}
            if out.get("resourceType") == "Bundle" and isinstance(out.get("entry"), list):
                out["entry"] = sorted(
                    out["entry"],
                    key=lambda e: json.dumps(e, sort_keys=True, ensure_ascii=False),
                )
            return out
        if isinstance(node, list):
            return [self._sort_bundles(v) for v in node]
        return node

    # ---- headers ---------------------------------------------------------
    def headers(self, hdrs: dict[str, str]) -> dict[str, str]:
        out: dict[str, str] = {}
        for k, v in hdrs.items():
            lk = k.lower()
            if "volatile_headers" in self.rules and lk in VOLATILE_HEADERS:
                continue
            if lk == "etag" and "etag" in self.rules:
                out[lk] = re.sub(r'W?/?"[^"]*"', '"<version>"', v)
                continue
            # Last-Modified carries the resource's lastUpdated instant, so its
            # VALUE is server-generated while its PRESENCE is meaningful. It gets
            # the same treatment as meta.lastUpdated: placeholder the value, keep
            # the header. Without this, two runs that straddle a second boundary
            # differ -- which is a flake, not a parity failure, and it only
            # showed up once the database was large enough to slow the runs
            # down. The earlier all-green result was partly luck.
            if lk == "last-modified" and (
                "meta_lastupdated" in self.rules or "timestamps" in self.rules
            ):
                out[lk] = PLACEHOLDER_TS
                continue
            if lk in ("content-location", "location"):
                out[lk] = self._rewrite_ref_string(v) if "ids" in self.rules \
                    else self._strip_base(v)
                continue
            out[lk] = self._apply_tokens(v)
        return out


# --------------------------------------------------------------------------
# Wire-level normalisation (transport: wire corpora)
# --------------------------------------------------------------------------
# The same rules are implemented for the Rust side in
# crates/frevo-server/tests/common/wire.rs; a change here is a change there.

WIRE_RULES = {
    "request_id_generated", "date_header", "framing_headers", "powered_by_dev0040",
    "spring_error_timestamp", "header_name_case", "content_location_capability", "headers_only",
    "base_url", "capability_id", "capability_date", "identity_dev0040", "format_dev0039",
    "highlighter_page", "java_identity_hash",
}
JAVA_IDENTITY_HASH_RE = re.compile(r"(\[Ljava\.lang\.String;@)[0-9a-f]{1,8}\b")
HIGHLIGHTER_TIME_RE = re.compile(r"((?:Response generated in|in approximately) )\d+(ms[.<])")
HIGHLIGHTER_RID_RE = re.compile(r'(X-Request-ID: </span><span class="headerValue">)[A-Za-z0-9]{16}(</span>)')
CAPABILITY_PATH_UUID_RE = re.compile(
    r"/CapabilityStatement/[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$")
FRAMING = {"content-length", "transfer-encoding", "connection", "keep-alive"}
REQUEST_ID_RE = re.compile(r"^[A-Za-z0-9]{16}$")
HTTP_DATE_RE = re.compile(r"^(Mon|Tue|Wed|Thu|Fri|Sat|Sun), \d\d (Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec) \d{4} \d\d:\d\d:\d\d GMT$")
UUID4_RE = re.compile(r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}")
UUID4_STRICT = re.compile(r"^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$")
CAPABILITY_DATE_RE = re.compile(r'("date"\s*:\s*")(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d{3})?(?:Z|[+-]\d\d:\d\d))(")')
SPRING_TS_JSON_RE = re.compile(r'("timestamp":)(\d{10,})')
# gate tester off: Jackson's ISO-8601 form of the same java.util.Date (server.params.005-l, -m);
# the quotes stay, so the member's type is compared
SPRING_TS_ISO_RE = re.compile(r'("timestamp":")\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}\+00:00(")')
SPRING_TS_HTML_RE = re.compile(r"(Mon|Tue|Wed|Thu|Fri|Sat|Sun) (Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec) \d\d \d\d:\d\d:\d\d [A-Z]{2,5} \d{4}")
POWERED_BY_RE = re.compile(r"^(HAPI FHIR 8\.12\.0|Frevo \S+)( REST Server .*)$")
FORMAT_RE = re.compile(r'("format"\s*:\s*)\[([^\]]*)\]')
ACCESS_LINE_RE = re.compile(
    r"^(?P<ts>\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}(?:Z|[+-]\d\d:\d\d))\s+(?P<level>[A-Z]+) (?P<pid>\d*) --- "
    r"(?P<app>(?:\[[^\]]*\] )*)\[(?P<thread>[^\]]*)\] (?P<logger>.{40}) : (?P<msg>.*)$")


def access_lines(lines: list[str], logger_name: str) -> list[str]:
    """The access logger's lines among a side's standard output lines (server.oracle.004): the
    lines whose logger field (logback's %-40.40logger{39}, trimmed) is the logger name. The
    access logger names the cases use are short enough not to be abbreviated."""
    return [l for l in lines
            if (m := ACCESS_LINE_RE.match(l)) and m.group("logger").strip() == logger_name]


def mask_access_line(line: str, masks: list[str]) -> str:
    """Timestamp, process id and thread name masked; the case's own masks applied to the message
    (the value of ${processingTimeMillis}, server.oracle.004)."""
    m = ACCESS_LINE_RE.match(line)
    if not m:
        return line
    msg = m.group("msg")
    for rx in masks:
        msg = re.sub(rx, "<masked>", msg)
    pid = "<pid>" if m.group("pid") else ""
    return f"<ts> {m.group('level'):>5} {pid} --- {m.group('app')}[<thread>] {m.group('logger')} : {msg}"


class WireNormalizer:
    """One side's answers to one case, in the form both sides are compared in.

    `base` is the side's own FHIR base (replaced by <base> where the rules say); `side` is
    "hapi" or "frevo" (format_dev0039 acts on the HAPI side only).
    """

    def __init__(self, rules: list[str], base: str, side: str):
        unknown = [r for r in rules if r not in WIRE_RULES]
        if unknown:
            raise ValueError(f"unknown wire normalisation rule(s): {unknown}; known: {sorted(WIRE_RULES)}")
        self.rules = set(rules)
        self.base = base.rstrip("/")
        self.side = side
        self.uuids: dict[str, str] = {}

    def _uuid(self, u: str) -> str:
        if not UUID4_STRICT.match(u):
            return f"<invalid-uuid:{u}>"
        if u not in self.uuids:
            self.uuids[u] = f"<uuid:{len(self.uuids)}>"
        return self.uuids[u]

    def exchange(self, status: int, headers: list[list[str]], body: bytes | None,
                 access: list[str] | None, access_masks: list[str], compare_access_log: bool) -> dict:
        text = None if body is None else body.decode("utf-8", "surrogateescape")
        body_id = None
        if text:
            try:
                doc = json.loads(text)
                if isinstance(doc, dict) and doc.get("resourceType") == "CapabilityStatement":
                    body_id = doc.get("id")
            except ValueError:
                pass
        out_headers = []
        for name, value in headers:
            lname = name.lower()
            if "framing_headers" in self.rules and lname in FRAMING:
                continue
            if lname == "x-request-id" and "request_id_generated" in self.rules:
                value = "<generated>" if REQUEST_ID_RE.match(value) else f"<invalid-request-id:{value}>"
            elif lname == "date" and "date_header" in self.rules:
                value = "<date>" if HTTP_DATE_RE.match(value) else f"<invalid-date:{value}>"
            elif lname == "x-powered-by" and "powered_by_dev0040" in self.rules:
                m = POWERED_BY_RE.match(value)
                if m:
                    value = "<server>" + m.group(2)
            elif lname in ("content-location", "location"):
                if self.base and value.startswith(self.base):
                    value = "<base>" + value[len(self.base):]
                if lname == "content-location" and "content_location_capability" in self.rules:
                    if body_id and value.endswith("/CapabilityStatement/" + body_id):
                        value = value[: -len(body_id)] + "<id>"
                    elif not text and CAPABILITY_PATH_UUID_RE.search(value):
                        value = CAPABILITY_PATH_UUID_RE.sub("/CapabilityStatement/<id>", value)
                if "capability_id" in self.rules:
                    value = UUID4_RE.sub(lambda m: self._uuid(m.group(0)), value)
            out_headers.append([lname if "header_name_case" in self.rules else name, value])
        out_headers.sort(key=lambda h: h[0].lower())
        if text is not None and "headers_only" not in self.rules:
            if "spring_error_timestamp" in self.rules:
                text = SPRING_TS_JSON_RE.sub(r"\1<timestamp>", text)
                text = SPRING_TS_ISO_RE.sub(r"\1<timestamp>\2", text)
                text = SPRING_TS_HTML_RE.sub("<timestamp>", text)
            if "base_url" in self.rules and self.base:
                text = text.replace(self.base, "<base>")
            if "capability_id" in self.rules:
                text = UUID4_RE.sub(lambda m: self._uuid(m.group(0)), text)
            if "capability_date" in self.rules:
                text = CAPABILITY_DATE_RE.sub(r"\1<date>\3", text, count=1)
            if "identity_dev0040" in self.rules:
                text = identity_dev0040(text)
            if "format_dev0039" in self.rules and self.side == "hapi":
                text = format_dev0039(text)
            if "java_identity_hash" in self.rules:
                text = JAVA_IDENTITY_HASH_RE.sub(r"\1<hash>", text)
            if "highlighter_page" in self.rules:
                text = HIGHLIGHTER_TIME_RE.sub(r"\1<n>\2", text)
                text = HIGHLIGHTER_RID_RE.sub(r"\1<generated>\2", text)
        else:
            text = None
        out = {"status": status, "headers": out_headers, "body": text}
        if compare_access_log:
            out["access_log"] = [mask_access_line(l, access_masks) for l in (access or [])]
        return out


IDENTITY = [
    ('"HAPI FHIR R4 Server"', '"<name> R4 Server"'),
    ('>HAPI FHIR Server<', '><name><'),
    ('"HAPI FHIR Server"', '"<name>"'),
    ('"version":"8.12.0"', '"version":"<version>"'),
    ('"version": "8.12.0"', '"version": "<version>"'),
]
FREVO_IDENTITY_RE = [
    (re.compile(r'"Frevo R4 Server"'), '"<name> R4 Server"'),
    (re.compile(r'>Frevo<'), '><name><'),
    (re.compile(r'"Frevo"'), '"<name>"'),
]


def identity_dev0040(text: str) -> str:
    for a, b in IDENTITY:
        text = text.replace(a, b)
    for rx, b in FREVO_IDENTITY_RE:
        text = rx.sub(b, text)
    # Frevo's version sits where HAPI's 8.12.0 sits: the software object's version member.
    text = re.sub(r'("software"\s*:\s*\{\s*"name"\s*:\s*"<name>",\s*"version"\s*:\s*")[^"]*(")',
                  r"\1<version>\2", text)
    return text


def format_dev0039(text: str) -> str:
    def repl(m: re.Match) -> str:
        inner = m.group(2)
        items = re.findall(r'"([^"]*)"', inner)
        keep = [i for i in items if i in ("application/fhir+json", "json")]
        pretty = inner.startswith(" ")
        if pretty:
            return m.group(1) + "[ " + ", ".join(f'"{i}"' for i in keep) + " ]"
        return m.group(1) + "[" + ",".join(f'"{i}"' for i in keep) + "]"
    return FORMAT_RE.sub(repl, text, count=1)


def describe_rules() -> str:
    lines = ["Normalisation rules", "==================="]
    for name in sorted(RULES):
        lines.append("")
        lines.append(f"{name}")
        lines.append("  " + RULES[name].replace(". ", ".\n  "))
    return "\n".join(lines)


if __name__ == "__main__":
    print(describe_rules())
