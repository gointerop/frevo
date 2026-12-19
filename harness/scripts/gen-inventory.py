#!/usr/bin/env python3
"""Generate docs/inventory.md -- the Frevo parity checklist.

Extracted from the pinned upstream reference tree, not from memory:

  * configuration keys  <- AppProperties.java (@ConfigurationProperties("hapi.fhir")),
                           cross-referenced against the starter's application.yaml
  * operations          <- JpaConstants.java and ProviderConstants.java
                           (OPERATION_* constants), plus clinical-reasoning
  * interceptor hooks   <- Pointcut.java
  * REST interactions   <- the FHIR R4 interaction set, annotated with the
                           HAPI-specific behaviour the starter exposes

Every row is assigned a target crate and a phase, and carries a Status column
that must eventually point at a passing test.
"""
from __future__ import annotations

import json
import pathlib
import re
import sys

ROOT = pathlib.Path(sys.argv[1])
REF = ROOT / "reference"
STARTER = REF / "hapi-fhir-jpaserver-starter"
HAPI = REF / "hapi-fhir"
CLINICAL_REASONING = REF / "clinical-reasoning"

APP_PROPS = STARTER / "src/main/java/ca/uhn/fhir/jpa/starter/AppProperties.java"
APP_YAML = STARTER / "src/main/resources/application.yaml"
POINTCUT = HAPI / "hapi-fhir-base/src/main/java/ca/uhn/fhir/interceptor/api/Pointcut.java"
JPA_CONST = HAPI / "hapi-fhir-jpaserver-model/src/main/java/ca/uhn/fhir/jpa/model/util/JpaConstants.java"
PROV_CONST = HAPI / "hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/provider/ProviderConstants.java"

# --------------------------------------------------------------------------
# Crate / phase routing
# --------------------------------------------------------------------------
# Ordered: first matching pattern wins.
CRATE_RULES: list[tuple[str, str, int]] = [
    (r"^(cr|cql)_|measure|care[-_]?gaps|plan[-_]?definition|activity|questionnaire|cds|data[-_]requirements|collect[-_]data|submit[-_]data|\$apply|\$evaluate|\$extract|\$populate", "frevo-cr", 8),
    (r"mdm", "frevo-mdm", 6),
    (r"subscription|websocket|\$trigger-subscription|email", "frevo-subscription", 6),
    (r"ips|\$summary|\$docref|\$document", "frevo-ips", 9),
    (r"graphql", "frevo-graphql", 9),
    (r"hfql", "frevo-hfql", 9),
    (r"openapi|swagger", "frevo-openapi", 9),
    (r"narrative", "frevo-narrative", 9),
    (r"^mcp|spring[._]ai", "frevo-mcp", 9),
    (r"tester", "frevo-server", 9),
    (r"valid|snapshot|slic|profile|schematron", "frevo-validator", 4),
    (r"term|codesystem|valueset|conceptmap|\$expand|\$lookup|\$subsumes|\$translate|\$validate-code|snomed|loinc|preexpand|expansion", "frevo-terminology", 4),
    (r"package|implementationguide|^ig_|npm", "frevo-package", 4),
    (r"bulk|\$export|\$import|batch|job|reindex|delete[-_]expunge|\$expunge", "frevo-jobs", 5),
    (r"search|index|lucene|fulltext|elastic|_include|chain|composite|\$lastn|filter|contains|_has|sort|total", "frevo-search", 3),
    (r"partition|tenant|multitenan", "frevo-store", 2),
    (r"binary|storage|\$binary-access", "frevo-store", 2),
    (r"convert|\$convert|version", "frevo-convert", 9),
    (r"fhirpath|\$diff|patch", "frevo-path", 1),
    (r"cors|logger|access[-_]log|interceptor|server|port|context[-_]path|cap(ability)?[-_]?statement|metadata", "frevo-server", 1),
    (r"", "frevo-store", 2),  # default: storage behaviour
]

ORACLE_RULES: list[tuple[str, str]] = [
    (r"fhirpath|\$diff|patch", "FHIRPath suite + differential"),
    (r"valid|snapshot|slic|profile|schematron", "fhir-test-cases validator suite"),
    (r"cql|measure|care[-_]?gaps|\$evaluate|data[-_]requirements", "cql-tests + clinical-reasoning fixtures"),
    (r"term|\$expand|\$lookup|\$subsumes|\$translate|\$validate-code|codesystem|valueset", "spec expansion fixtures + differential"),
    (r"bulk|\$export|\$import", "Inferno Bulk Data + differential"),
    (r"", "differential vs HAPI 8.12.0"),
]


def route(key: str) -> tuple[str, int]:
    k = key.lower()
    for pat, crate, phase in CRATE_RULES:
        if not pat or re.search(pat, k):
            return crate, phase
    return "frevo-store", 2


def oracle(key: str) -> str:
    k = key.lower()
    for pat, o in ORACLE_RULES:
        if not pat or re.search(pat, k):
            return o
    return "differential vs HAPI 8.12.0"


# --------------------------------------------------------------------------
# 1. Configuration keys, read the way Spring Boot's JavaBeanBinder reads them
# --------------------------------------------------------------------------
# A key exists because a class has a getter or a setter for it, NOT because it
# has a field: the binder never looks at fields. Reading fields (the first
# version of this generator) misses properties whose field is named otherwise
# (`CqlCompilerProperties.getErrorSeverityLevel` over the field `error_level`,
# every `PackageInstallationSpec` property over `my*` fields), misses classes
# outside the starter (`TerminologyServerClientSettings`, `PackageInstallationSpec`)
# and reports as bound a field nothing binds. Fields are still read, for two
# things only: the spelling the starter documents a key with, and the default.
PREFIX_RE = re.compile(r'@ConfigurationProperties\(\s*(?:prefix\s*=\s*)?"(?P<prefix>[^"]+)"')
CLASS_RE = re.compile(r"\b(?P<kind>class|enum|interface|record)\s+(?P<name>\w+)")
FIELD_RE = re.compile(
    r"^(?:(?:private|public|protected|static|final|transient|volatile)\s+)+"
    r"(?P<type>[A-Za-z_][\w.<>,\[\]\s?]*?)\s+"
    r"(?P<name>[A-Za-z_]\w*)\s*(?:=\s*(?P<default>.+?))?\s*;$",
    re.DOTALL,
)
METHOD_RE = re.compile(
    r"^(?P<mods>(?:(?:public|protected|private|static|final|abstract|synchronized)\s+)*)"
    r"(?:<[^>]+>\s+)?(?P<ret>[A-Za-z_][\w.<>,\[\]\s?]*?)\s+(?P<name>[a-z]\w*)\s*"
    r"\((?P<params>[^)]*)\)\s*(?:throws\s+[\w.,\s]+)?\s*(?:\{|;)",
    re.DOTALL,
)
RETURN_RE = re.compile(r"\breturn\s+(?:this\.)?(?P<field>[A-Za-z_]\w*)\s*;")
_STRIP_RE = re.compile(r'"(?:\\.|[^"\\\n])*"|\'(?:\\.|[^\'\\\n])*\'|//[^\n]*|/\*.*?\*/', re.DOTALL)
_LEAD_ANNOTATION_RE = re.compile(r"^@\w+(?:\.\w+)*\s*(?:\((?:[^()]|\([^()]*\))*\))?\s*")

# Classes the starter binds from outside its own tree: (repo, path under it).
EXTRA_SOURCES = [
    (HAPI, "hapi-fhir-storage/src/main/java/ca/uhn/fhir/jpa/packages/PackageInstallationSpec.java"),
    (CLINICAL_REASONING,
     "cqf-fhir-utility/src/main/java/org/opencds/cqf/fhir/utility/client/TerminologyServerClientSettings.java"),
]


def norm(name: str) -> str:
    """Spring's relaxed-binding identity: case, `_` and `-` do not count."""
    return re.sub(r"[_\-]", "", name).lower()


def decapitalize(s: str) -> str:
    """java.beans.Introspector.decapitalize."""
    if len(s) > 1 and s[0].isupper() and s[1].isupper():
        return s
    return s[:1].lower() + s[1:]


def _blank_comments(text: str) -> str:
    """Drop comments, keep string literals (and line structure)."""
    def sub(m: re.Match) -> str:
        s = m.group(0)
        return s if s[0] in "\"'" else re.sub(r"[^\n]", " ", s)
    return _STRIP_RE.sub(sub, text)


def _strip_annotations(text: str) -> str:
    """Blank out `@Name(...)`, which may span lines and carry braces of its own."""
    out, i = [], 0
    for m in re.finditer(r"@(?!interface)\w+(?:\.\w+)*[ \t\r\n]*(?=\()", text):
        if m.start() < i:
            continue
        depth, j, instr = 0, m.end(), False
        while j < len(text):
            c = text[j]
            if instr:
                if c == "\\":
                    j += 1
                elif c == '"':
                    instr = False
            elif c == '"':
                instr = True
            elif c == "(":
                depth += 1
            elif c == ")":
                depth -= 1
                if depth == 0:
                    break
            j += 1
        out.append(text[i:m.start()])
        out.append(re.sub(r"[^\n]", " ", text[m.start():j + 1]))
        i = j + 1
    out.append(text[i:])
    return "".join(out)


def _brace_delta(stmt: str) -> int:
    bare = re.sub(r'"(?:\\.|[^"\\\n])*"|\'(?:\\.|[^\'\\\n])*\'', '""', stmt)
    return bare.count("{") - bare.count("}")


def _statements(text: str):
    """Yield statements: runs of lines up to one ending in `;`, `{` or `}`."""
    buf: list[str] = []
    for raw in text.splitlines():
        line = raw.strip()
        if not line:
            continue
        buf.append(line)
        if line.endswith((";", "{", "}")):
            yield " ".join(buf)
            buf = []
    if buf:
        yield " ".join(buf)


def _parse_java_classes(path: pathlib.Path) -> dict[str, dict]:
    """Return {class name: {"fields": {name: field}, "props": {name: prop}}}.

    A prop is a bean property: {name, type, getter, setter, backing}. `backing`
    is the field a one-statement getter returns, when there is one.
    """
    out: dict[str, dict] = {}
    stack: list[tuple[str, int, str]] = []   # (class, depth inside its body, kind)
    depth = 0
    pending: dict | None = None              # getter waiting for its `return`
    for stmt in _statements(_strip_annotations(
            _blank_comments(path.read_text(encoding="utf-8", errors="replace")))):
        while True:
            m = _LEAD_ANNOTATION_RE.match(stmt)
            if not m:
                break
            stmt = stmt[m.end():].lstrip()
        if not stmt:
            continue
        in_class = bool(stack) and depth == stack[-1][1]
        header = stmt.split("{")[0]
        cm = CLASS_RE.search(header) if stmt.endswith("{") and "(" not in header else None
        if cm and (not stack or in_class):
            if cm.group("kind") == "class":
                out.setdefault(cm.group("name"), {"fields": {}, "props": {}})
            depth += _brace_delta(stmt)
            stack.append((cm.group("name"), depth, cm.group("kind")))
            pending = None
            continue
        if in_class and stack[-1][2] == "class":
            cls = out[stack[-1][0]]
            mm = METHOD_RE.match(stmt)
            fm = FIELD_RE.match(stmt)
            if mm:
                pending = None
                if "static" not in mm.group("mods").split():
                    pending = _record_accessor(cls, mm)
                    rm = RETURN_RE.search(stmt)
                    if pending is not None and rm:
                        pending["backing"] = rm.group("field")
                        pending = None
            elif fm:
                pending = None
                typ = " ".join(fm.group("type").split())
                if "static" not in stmt.split(fm.group("name"))[0].split() and typ not in ("return", "new"):
                    cls["fields"][fm.group("name")] = {
                        "name": fm.group("name"), "type": typ,
                        "default": (fm.group("default") or "").strip()}
            else:
                pending = None
        elif pending is not None and stack and depth == stack[-1][1] + 1:
            rm = RETURN_RE.search(stmt)
            if rm:
                pending["backing"] = rm.group("field")
            pending = None
        depth += _brace_delta(stmt)
        while stack and depth < stack[-1][1]:
            stack.pop()
            pending = None
    return out


def _record_accessor(cls: dict, mm: re.Match) -> dict | None:
    """Register a getter or setter as a bean property; return the prop for a getter."""
    name, params = mm.group("name"), mm.group("params").strip()
    ret = " ".join(mm.group("ret").split())
    if not params and ret != "void":
        suffix = None
        if name.startswith("get") and len(name) > 3:
            suffix = name[3:]
        elif name.startswith("is") and len(name) > 2 and ret in ("boolean", "Boolean"):
            suffix = name[2:]
        if suffix:
            prop = cls["props"].setdefault(decapitalize(suffix), {"name": decapitalize(suffix)})
            prop["getter"] = True
            prop["type"] = ret
            return prop
    elif name.startswith("set") and len(name) > 3 and params:
        flat = params
        while True:
            nxt = re.sub(r"<[^<>]*>", "", flat)
            if nxt == flat:
                break
            flat = nxt
        if "," not in flat:
            ptype = re.sub(r"\s+[A-Za-z_]\w*$", "", re.sub(r"@\w+\s*|\bfinal\s+", "", params).strip())
            pname = decapitalize(name[3:])
            prop = cls["props"].setdefault(pname, {"name": pname})
            prop["setter"] = True
            prop.setdefault("type", " ".join(ptype.split()))
    return None


def _load_classes() -> tuple[dict[str, dict], list[tuple[str, str]], dict[str, str]]:
    """(all classes by simple name, [(root class, prefix)], {class: its own prefix})."""
    all_classes: dict[str, dict] = {}
    rooted: list[tuple[str, str]] = []
    own_prefix: dict[str, str] = {}
    for f in sorted((STARTER / "src/main/java").rglob("*.java")):
        text = f.read_text(encoding="utf-8", errors="replace")
        classes = _parse_java_classes(f)
        for name, body in classes.items():
            all_classes.setdefault(name, body)
        pm = PREFIX_RE.search(text)
        if "@ConfigurationProperties" in text and pm and pm.group("prefix").startswith("hapi.fhir"):
            # The annotated class is the outermost one declared in the file.
            root = next(iter(classes), None)
            if root:
                own_prefix[root] = pm.group("prefix")
                rooted.append((root, pm.group("prefix")))
    for repo, rel in EXTRA_SOURCES:
        f = repo / rel
        if not f.exists():
            raise SystemExit(f"FATAL: {f} missing; fetch it with reference/clone.sh --sparse "
                             f"{repo.name} {pathlib.PurePosixPath(rel).parent}")
        for name, body in _parse_java_classes(f).items():
            all_classes.setdefault(name, body)
    return all_classes, rooted, own_prefix


def _members(cls: dict) -> list[dict]:
    """Rows a class contributes: bean properties, plus fields nothing exposes.

    A property is a setter, or a getter that a field of the same (relaxed) name
    backs: that is the setter-less `isEnableValidation`, which binds to its
    current value. A getter alone (`getRetrieveSettings`, which builds a new
    object per call) binds nothing and is not a row. The key is spelled as the
    starter spells it (the field name) when a field carries the property's
    relaxed name, otherwise as the bean property name; a field no property
    carries is listed as not bound.
    """
    by_norm = {norm(f): f for f in cls["fields"]}
    out, used = [], set()
    for pname, p in cls["props"].items():
        fname = by_norm.get(norm(pname))
        fld = cls["fields"].get(fname) if fname else None
        if not p.get("setter") and not fld:
            continue
        if fld:
            used.add(fld["name"])
        backing = cls["fields"].get(p.get("backing", ""))
        src = fld or backing
        out.append({
            "name": fld["name"] if fld else pname,
            "type": fld["type"] if fld else p.get("type", ""),
            "default": src["default"] if src else "",
            "bound": True,
            "has_field": bool(fld),
        })
    for fname, f in cls["fields"].items():
        if fname not in used:
            out.append({"name": fname, "type": f["type"], "default": f["default"],
                        "bound": False, "has_field": True})
    return out


def parse_config_properties() -> list[dict]:
    """Every hapi.fhir.* key bound by a @ConfigurationProperties class.

    AppProperties.java is NOT the whole configuration surface: the starter binds
    nine such classes, and the entire hapi.fhir.cr.* tree (clinical reasoning
    and the CQL compiler) lives in separate ones. Reading only AppProperties
    silently loses about a hundred keys, which would surface much later as
    missing configuration compatibility.

    Each row: key, type, default, bound (a bean property exists), and, for a map
    whose value is a bean, `entry_class`.
    """
    all_classes, rooted, own_prefix = _load_classes()
    out: list[dict] = []
    seen: set[str] = set()

    def expand(cls: str, pfx: str, trail: tuple[str, ...]) -> None:
        if cls in trail:
            return
        for m in _members(all_classes.get(cls, {"fields": {}, "props": {}})):
            base = m["type"].split("<")[0].strip()
            key = f"{pfx}.{m['name']}"
            # A property whose type carries its own @ConfigurationProperties
            # prefix is bound by that class, so it is counted there.
            if base in own_prefix and base != cls:
                continue
            if m["bound"] and base in all_classes and base != cls:
                expand(base, key, trail + (cls,))
                continue
            if key in seen:
                continue
            seen.add(key)
            row = {"key": key, "type": m["type"], "default": m["default"],
                   "bound": m["bound"], "has_field": m["has_field"]}
            mm = re.match(r"Map<\s*String\s*,\s*(\w+)\s*>", m["type"])
            if mm and mm.group(1) in all_classes:
                row["entry_class"] = mm.group(1)
            out.append(row)

    for root, prefix in rooted:
        expand(root, prefix, ())
    # Entry classes' members, for the `<id>` rows.
    for r in out:
        if "entry_class" in r:
            r["entry_members"] = _members(all_classes[r["entry_class"]])
    return out


YAML_KEY_RE = re.compile(r"^(?P<indent>\s*)(?P<name>[A-Za-z_][\w\-.]*)\s*:(?P<rest>(?:\s.*)?)$")


def yaml_keys() -> tuple[dict[str, bool], set[str]]:
    """Keys the starter's own YAML files mention, active or commented out.

    Returns ({leaf path: live?}, all_paths). A leaf has a value on its own line;
    an interior path is only a prefix and is not a configuration key.

    Commented-out keys are included deliberately: the starter documents most of
    its surface as commented examples, and those are exactly the keys operators
    copy into their own configuration. What is NOT read as a key:

      * prose comments (`# NOTE: Extended Lucene ... is experimental.`): after
        the colon, several unquoted words is a sentence, not a value (a
        comma-separated list is a value);
      * list items (`- http://terminology.hl7.org/*`): a list value is a value of
        the key above it, and its `:` is part of a URL (a key's colon is
        followed by whitespace).
    """
    leaves: dict[str, bool] = {}
    paths: set[str] = set()
    for yf in sorted((STARTER / "src/main/resources").glob("application*.yaml")):
        stack: list[tuple[int, str]] = []
        for raw in yf.read_text(encoding="utf-8", errors="replace").splitlines():
            if not raw.strip():
                continue
            live = not raw.lstrip().startswith("#")
            stripped = re.sub(r"^(\s*)#\s?", r"\1", raw.rstrip()) if not live else raw.rstrip()
            if re.match(r"^\s*-(\s|$)", stripped):
                continue
            m = YAML_KEY_RE.match(stripped)
            if not m:
                continue
            indent, name, rest = len(m.group("indent")), m.group("name"), m.group("rest").strip()
            rest_nc = re.sub(r"(^|\s+)#.*$", "", rest)
            if not live and re.search(r"\s", re.sub(r",\s+", ",", rest_nc)) and not rest_nc.startswith(("\"", "'", "[", "{")):
                continue
            while stack and stack[-1][0] >= indent:
                stack.pop()
            path = ".".join([p for _, p in stack] + [name])
            paths.add(path)
            if rest_nc and not rest_nc.startswith("#"):
                leaves[path] = leaves.get(path, False) or live
            else:
                stack.append((indent, name))
    return leaves, paths


# --------------------------------------------------------------------------
# 2. Operations
# --------------------------------------------------------------------------
OP_RE = re.compile(r'(?P<const>OPERATION_[A-Z0-9_]+)\s*=\s*"(?P<val>[^"]+)"')


def parse_operations() -> list[dict]:
    ops: dict[str, dict] = {}
    for f in (JPA_CONST, PROV_CONST):
        if not f.exists():
            continue
        for m in OP_RE.finditer(f.read_text(encoding="utf-8", errors="replace")):
            val, const = m.group("val"), m.group("const")
            if not val.startswith("$"):
                continue
            # HAPI namespaces a few internal operations as "$hapi.fhir.x".
            ops.setdefault(val, {"name": val, "const": const, "source": f.name})
    # Clinical reasoning operations the starter wires in through cqf-fhir-cr-hapi.
    for name in ("$evaluate-measure", "$care-gaps", "$data-requirements",
                 "$collect-data", "$submit-data", "$apply", "$evaluate",
                 "$questionnaire", "$populate", "$extract", "$package"):
        ops.setdefault(name, {"name": name, "const": "-", "source": "clinical-reasoning"})
    return sorted(ops.values(), key=lambda r: r["name"])


# --------------------------------------------------------------------------
# 3. Interceptor pointcuts
# --------------------------------------------------------------------------
def parse_pointcuts() -> list[str]:
    if not POINTCUT.exists():
        return []
    text = POINTCUT.read_text(encoding="utf-8", errors="replace")
    # Enum constants: NAME( ... at one tab of indentation.
    names = re.findall(r"^\t([A-Z][A-Z0-9_]+)\s*\(", text, re.MULTILINE)
    out, seen = [], set()
    for n in names:
        if n not in seen:
            seen.add(n)
            out.append(n)
    return out


# --------------------------------------------------------------------------
# 4. REST interactions and search features (curated, annotated from upstream)
# --------------------------------------------------------------------------
INTERACTIONS = [
    ("read", "GET [type]/[id]", "frevo-store", 2),
    ("vread", "GET [type]/[id]/_history/[vid]", "frevo-store", 2),
    ("update", "PUT [type]/[id]", "frevo-store", 2),
    ("update (conditional)", "PUT [type]?[search]", "frevo-store", 2),
    ("patch (JSON Patch)", "PATCH [type]/[id]", "frevo-path", 2),
    ("patch (FHIRPath Patch)", "PATCH [type]/[id]", "frevo-path", 2),
    ("patch (conditional)", "PATCH [type]?[search]", "frevo-path", 2),
    ("delete", "DELETE [type]/[id]", "frevo-store", 2),
    ("delete (conditional)", "DELETE [type]?[search]", "frevo-store", 2),
    ("delete (cascading)", "DELETE [type]/[id]?_cascade=delete", "frevo-store", 2),
    ("create", "POST [type]", "frevo-store", 2),
    ("create (conditional)", "POST [type] + If-None-Exist", "frevo-store", 2),
    ("search (type)", "GET|POST [type]/_search", "frevo-search", 3),
    ("search (system)", "GET /?[params]", "frevo-search", 3),
    ("search (compartment)", "GET [type]/[id]/[compartment]", "frevo-search", 3),
    ("capabilities", "GET /metadata", "frevo-server", 1),
    ("transaction", "POST / (Bundle type=transaction)", "frevo-store", 2),
    ("batch", "POST / (Bundle type=batch)", "frevo-store", 2),
    ("history (instance)", "GET [type]/[id]/_history", "frevo-store", 2),
    ("history (type)", "GET [type]/_history", "frevo-store", 2),
    ("history (system)", "GET /_history", "frevo-store", 2),
    ("conditional read (ETag)", "If-None-Match / If-Modified-Since", "frevo-store", 2),
    ("optimistic locking", "If-Match on update/delete", "frevo-store", 2),
    ("GraphQL", "GET|POST [type]/[id]/$graphql", "frevo-graphql", 9),
]

SEARCH_FEATURES = [
    ("parameter type: Number", 3), ("parameter type: Date/DateTime", 3),
    ("parameter type: String", 3), ("parameter type: Token", 3),
    ("parameter type: Reference", 3), ("parameter type: Composite", 3),
    ("parameter type: Quantity", 3), ("parameter type: URI", 3),
    ("parameter type: Special", 3),
    ("modifier :missing", 3), ("modifier :exact", 3), ("modifier :contains", 3),
    ("modifier :text", 3), ("modifier :in / :not-in", 4),
    ("modifier :below / :above", 4), ("modifier :of-type", 3),
    ("modifier :identifier", 3), ("modifier :not", 3),
    ("modifier :type (reference)", 3), ("modifier :mdm", 6),
    ("modifier :iterate (_include)", 3),
    ("prefix eq/ne/gt/lt/ge/le/sa/eb/ap", 3),
    ("chaining (forward)", 3), ("reverse chaining (_has)", 3),
    ("_include", 3), ("_revinclude", 3), ("_include:iterate", 3),
    ("composite parameters", 3), ("combo-unique / combo-non-unique params", 3),
    ("_sort (including -desc and chained)", 3),
    ("_total=none|estimated|accurate", 3),
    ("_contained / _containedType", 3),
    ("_list", 3), ("_filter", 3), ("_elements", 3), ("_summary", 3),
    ("_count / paging (keyset)", 3),
    ("custom SearchParameter + $reindex", 3),
    ("fulltext _content / _text (tantivy)", 3),
    ("$lastn", 3), ("uplifted refchains", 3),
    ("HFQL queries", 9),
]


# --------------------------------------------------------------------------
# Reconciling the bean tree with the starter's YAML
# --------------------------------------------------------------------------
def add_yaml_rows(cfg: list[dict], yaml_leaves: dict[str, bool], yaml_paths: set[str]) -> list[dict]:
    """Add the rows only the YAML knows about, and the `<id>` rows of bean maps.

    A leaf of the starter's YAML under `hapi.fhir.` is
      * a relaxed spelling of a bean property already listed (`profile_mode` for
        `profileMode`): listed, as bound -- Spring binds it;
      * a field of one entry of a bound map (`tester.home.name`): `map entry`;
      * otherwise something nothing binds: `not bound`, which config.unknown.*
        turns into a start-up failure.
    For a map whose entries are beans, every bean property that no YAML entry
    sets is listed once, generically, as `<map>.<id>.<property>`.
    """
    yaml_norm = {norm(p) for p in yaml_leaves}
    # A bean property with no field of its own is listed under the starter's own
    # spelling when the YAML has one (`terminology_parameter_mode` for
    # `terminologyParameterMode`), not twice.
    out = [r for r in cfg if r["has_field"] or norm(r["key"]) not in yaml_norm]
    by_key = {r["key"] for r in out}
    by_norm = {norm(r["key"]): r for r in out}
    maps = [r for r in out if re.match(r"Map<", r["type"]) and r["bound"]]

    def spelled(container: str) -> str:
        """The container's path as the YAML spells it, when it does."""
        n = norm(container)
        depth = container.count(".") + 1
        for p in sorted(yaml_paths):
            if norm(p).startswith(n + ".") or norm(p) == n:
                return ".".join(p.split(".")[:depth])
        return container

    for p in sorted(yaml_leaves):
        if not p.startswith("hapi.fhir.") or p in by_key:
            continue
        if any(q.startswith(p + ".") for q in yaml_paths):
            continue  # an interior path that happens to carry an inline comment
        n = norm(p)
        if n in by_norm and by_norm[n]["bound"]:
            row = {"key": p, "type": by_norm[n]["type"], "default": "", "disposition": "bound"}
        elif any(n.startswith(norm(m["key"]) + ".") for m in maps):
            row = {"key": p, "type": "(from yaml)", "default": "", "disposition": "map entry"}
        else:
            row = {"key": p, "type": "(from yaml)", "default": "", "disposition": "not bound"}
        out.append(row)
        by_key.add(p)

    for m in maps:
        members = m.get("entry_members")
        if not members:
            continue
        base = spelled(m["key"])
        prefix = norm(m["key"]) + "."
        for mem in members:
            if not mem["bound"]:
                continue
            if any(norm(p).startswith(prefix) and norm(p).endswith("." + norm(mem["name"]))
                   for p in yaml_leaves):
                continue
            key = f"{base}.<id>.{mem['name']}"
            if key not in by_key:
                out.append({"key": key, "type": mem["type"], "default": mem["default"],
                            "disposition": "bound"})
                by_key.add(key)
    return out


# --------------------------------------------------------------------------
# Scenario ids and status of the configuration rows: data, not code
# --------------------------------------------------------------------------
CONFIG_MAP = pathlib.Path(__file__).with_name("inventory-config-map.json")


def load_config_map() -> dict:
    """harness/scripts/inventory-config-map.json, checked in beside this script.

    It is data only. Keeping scenario ids and status in the generated file by
    hand would lose them at the next regeneration, so they live here and the
    generator emits them:

      key_spelling  bean-derived key -> the spelling the starter documents
      omit          key -> reason: rows the generator finds and the key register
                    (keys.md of add-config-application-yaml) deliberately does not list
      sets          name -> list of scenario ids, shared by many rows
      rows          config key -> {"scenarios": <set name | list>, "status": ...,
                    optionally "crate" and "phase" when the owning change is not the
                    one the routing rules pick (a key moved by a graph decision)}
      default_status  status of a row with no entry
      interactions  REST interaction name -> {"scenarios": [...], "status": ...}
      pointcuts     pointcut -> {"answer": ..., "scenarios": [...], "status": ...,
                    optionally "crate" and "phase"}
      spring_rows   [{"key", "bound_by", "scenarios", "status"}]: the Spring Boot and
                    server keys a Frevo change binds (known limit 1), listed apart
                    from the hapi.fhir.* rows and not counted in the totals
    """
    data = json.loads(CONFIG_MAP.read_text(encoding="utf-8")) if CONFIG_MAP.exists() else {}
    data.setdefault("key_spelling", {})
    data.setdefault("omit", {})
    data.setdefault("sets", {})
    data.setdefault("rows", {})
    data.setdefault("default_status", "not started")
    data.setdefault("interactions", {})
    data.setdefault("pointcuts", {})
    data.setdefault("spring_rows", [])
    return data


def apply_config_map(cfg: list[dict], cfg_map: dict) -> None:
    keys = {r["key"] for r in cfg}
    stale = sorted(set(cfg_map["rows"]) - keys)
    if stale:
        raise SystemExit("FATAL: inventory-config-map.json names rows the inventory no longer has:\n  "
                         + "\n  ".join(stale))
    for r in cfg:
        e = cfg_map["rows"].get(r["key"])
        if e is None:
            r["scenarios"], r["status"] = [], cfg_map["default_status"]
            continue
        sc = e.get("scenarios", [])
        r["scenarios"] = cfg_map["sets"][sc] if isinstance(sc, str) else list(sc)
        r["status"] = e.get("status", cfg_map["default_status"])
        if "crate" in e:
            r["crate_override"] = (e["crate"], int(e["phase"]))
    unmapped = [r["key"] for r in cfg if r["key"] not in cfg_map["rows"]]
    if cfg_map["rows"] and unmapped:
        print(f"note: {len(unmapped)} configuration rows have no entry in {CONFIG_MAP.name}:",
              file=sys.stderr)
        for k in unmapped:
            print(f"  {k}", file=sys.stderr)


# --------------------------------------------------------------------------
# Render
# --------------------------------------------------------------------------
def main() -> None:
    cfg = parse_config_properties()
    yaml_leaves, yaml_paths = yaml_keys()
    ops = parse_operations()
    pointcuts = parse_pointcuts()
    cfg_map = load_config_map()

    for r in cfg:
        r["disposition"] = "bound" if r["bound"] else "not bound"
    cfg = add_yaml_rows(cfg, yaml_leaves, yaml_paths)
    absent = sorted(set(cfg_map["omit"]) - {r["key"] for r in cfg})
    if absent:
        raise SystemExit("FATAL: inventory-config-map.json omits rows that do not exist:\n  "
                         + "\n  ".join(absent))
    cfg = [r for r in cfg if r["key"] not in cfg_map["omit"]]
    for r in cfg:
        r["key"] = cfg_map["key_spelling"].get(r["key"], r["key"])
    cfg.sort(key=lambda r: r["key"])
    apply_config_map(cfg, cfg_map)

    for r in cfg:
        r["crate"], r["phase"] = r.get("crate_override") or route(r["key"])
        r["oracle"] = oracle(r["key"])
        r["in_yaml"] = r["key"] in yaml_paths or r["key"] in yaml_leaves

    for r in ops:
        r["crate"], r["phase"] = route(r["name"])
        r["oracle"] = oracle(r["name"])

    names = {n for n, _, _, _ in INTERACTIONS}
    for kind, have in (("interactions", names), ("pointcuts", set(pointcuts))):
        stale = sorted(set(cfg_map[kind]) - have)
        if stale:
            raise SystemExit(f"FATAL: inventory-config-map.json {kind} names entries that do not "
                             "exist:\n  " + "\n  ".join(stale))

    lines: list[str] = []
    A = lines.append

    A("# Feature inventory (parity checklist)")
    A("")
    A("Every feature HAPI FHIR JPA Server Starter 8.12.0 exposes, extracted from")
    A("the pinned upstream sources in [`reference/`](../reference/) rather than from")
    A("documentation or memory. This is the parity checklist: **every row must")
    A("eventually point at a passing test.**")
    A("")
    A("Generated by `harness/scripts/gen-inventory.py` from:")
    A("")
    A("| Source | Pinned at | Used for |")
    A("|---|---|---|")
    A("| starter: all 9 `@ConfigurationProperties(\"hapi.fhir*\")` classes | `377e6eba` | configuration keys (bean properties: getters and setters) |")
    A("| `hapi-fhir` `PackageInstallationSpec.java` (`hapi-fhir-storage`) | `7ab4c7c7` | the entries of `hapi.fhir.implementationguides.<id>` |")
    A("| `clinical-reasoning` `TerminologyServerClientSettings.java` (`cqf-fhir-utility`) | `ccba474a` | `hapi.fhir.cr.terminologyServerClientSettings.*` |")
    A("| `harness/scripts/inventory-config-map.json` | this repository | scenario ids and status of the configuration rows |")
    A("| starter: `application.yaml`, `application-cds.yaml`, `application-elastic.yaml` | `377e6eba` | keys bound elsewhere, and which keys are documented |")
    A("| `hapi-fhir` `JpaConstants.java`, `ProviderConstants.java` | `7ab4c7c7` | operations |")
    A("| `hapi-fhir` `Pointcut.java` | `7ab4c7c7` | interceptor hooks |")
    A("| `clinical-reasoning` `cqf-fhir-cr-hapi` | `ccba474a` | clinical reasoning operations |")
    A("")
    A("> `AppProperties.java` alone is **not** the configuration surface. The starter")
    A("> binds nine properties classes, and the whole `hapi.fhir.cr.*` tree (clinical")
    A("> reasoning, and the CQL compiler's own flags) lives in separate ones. Reading")
    A(f"> only `AppProperties` yields 124 keys instead of {len(cfg)} -- the first version of")
    A("> this inventory made exactly that mistake, and the YAML cross-check below is")
    A("> what caught it. The generator now asserts that every `hapi.fhir.*` leaf key")
    A("> in the starter's own YAML appears here.")
    A("")
    A("Status values: `not started`, `in progress` (names the change id), `done`")
    A("(names the scenario ids, which resolve to passing tests), `gap` (names a")
    A("`GAP-nnnn` entry), `deviation` (names a `DEV-nnnn` entry). `not started`")
    A("names the change in `tasks/graph.yaml` that owns the row, when one does. Every")
    A("configuration row is already bound, validated and reported by")
    A("`add-config-application-yaml` (its Scenarios column); its status is that of the")
    A("change that wires the key to behaviour (`keys.md` of that change, section 5,")
    A("\"Wired to behaviour by\").")
    A("")

    # ---- totals
    A("## Totals")
    A("")
    A("| Category | Count |")
    A("|---|---|")
    A(f"| Configuration keys (`hapi.fhir.*`) | **{len(cfg)}** |")
    A(f"| &nbsp;&nbsp;bound by a `@ConfigurationProperties` class | {sum(1 for r in cfg if r['disposition'] == 'bound')} |")
    A(f"| &nbsp;&nbsp;set in the starter's YAML but bound elsewhere (map entries) | {sum(1 for r in cfg if r['disposition'] == 'map entry')} |")
    A(f"| &nbsp;&nbsp;in the starter's YAML but bound by nothing (`config.unknown.*`) | {sum(1 for r in cfg if r['disposition'] == 'not bound')} |")
    A(f"| &nbsp;&nbsp;mentioned in the starter's YAML at all | {sum(1 for r in cfg if r['in_yaml'])} |")
    A(f"| Operations | **{len(ops)}** |")
    A(f"| REST interactions | **{len(INTERACTIONS)}** |")
    A(f"| Search features (types, modifiers, prefixes, result params) | **{len(SEARCH_FEATURES)}** |")
    A(f"| Interceptor pointcuts | **{len(pointcuts)}** |")
    total = len(cfg) + len(ops) + len(INTERACTIONS) + len(SEARCH_FEATURES) + len(pointcuts)
    A(f"| **Total rows to reach parity** | **{total}** |")
    A("")
    A("Counts are of distinct named features, not of upstream lines. They are the")
    A("denominator for the parity percentage in the README.")
    A("")

    # ---- per crate
    A("## By target crate")
    A("")
    counts: dict[str, int] = {}
    for r in cfg + ops:
        counts[r["crate"]] = counts.get(r["crate"], 0) + 1
    for _, _, c, _ in [(0, 0, c, 0) for _, _, c, _ in INTERACTIONS]:
        counts[c] = counts.get(c, 0) + 1
    A("| Crate | Config keys | Operations |")
    A("|---|---|---|")
    for crate in sorted({r["crate"] for r in cfg} | {r["crate"] for r in ops}):
        nc = sum(1 for r in cfg if r["crate"] == crate)
        no = sum(1 for r in ops if r["crate"] == crate)
        A(f"| `{crate}` | {nc} | {no} |")
    A("")

    # ---- config keys
    A("## Configuration keys")
    A("")
    A("Source of truth: `AppProperties.java`, annotated")
    A('`@ConfigurationProperties(prefix = "hapi.fhir")`. Key names and semantics must')
    A("match exactly, so an existing deployment can switch without changing its")
    A("configuration. `in yaml` marks keys the starter's own `application.yaml`")
    A("mentions, including commented-out examples -- those are the keys operators")
    A("are most likely to be using.")
    A("")
    A("| Key | Type | Default | Bound by | in yaml | Crate | Phase | Scenarios | Status |")
    A("|---|---|---|---|---|---|---|---|---|")
    for r in cfg:
        d = r["default"].replace("|", "\\|")
        if len(d) > 34:
            d = d[:31] + "..."
        t = r["type"].replace("|", "\\|")
        bound = {"bound": "properties class", "map entry": "**elsewhere**",
                 "not bound": "**not bound**"}[r["disposition"]]
        sc = ", ".join(r["scenarios"]) if r["scenarios"] else "-"
        A(f"| `{r['key']}` | `{t}` | {('`' + d + '`') if d else '-'} | {bound} | "
          f"{'yes' if r['in_yaml'] else '-'} | `{r['crate']}` | {r['phase']} | {sc} | {r['status']} |")
    A("")

    # ---- operations
    A("## Operations")
    A("")
    A("Extracted from the `OPERATION_*` constants in `JpaConstants.java` and")
    A("`ProviderConstants.java`, plus the operations the starter wires in from")
    A("`cqf-fhir-cr-hapi`. Names prefixed `$hapi.fhir.` are HAPI's own namespaced")
    A("operations, not specification operations; they are still part of the parity")
    A("surface because existing clients call them.")
    A("")
    A("| Operation | Upstream constant | Crate | Phase | Oracle | Status |")
    A("|---|---|---|---|---|---|")
    for r in ops:
        A(f"| `{r['name']}` | `{r['const']}` | `{r['crate']}` | {r['phase']} | "
          f"{r['oracle']} | not started |")
    A("")

    # ---- interactions
    A("## REST interactions")
    A("")
    A("| Interaction | Form | Crate | Phase | Scenarios | Status |")
    A("|---|---|---|---|---|---|")
    for name, form, crate, phase in INTERACTIONS:
        e = cfg_map["interactions"].get(name, {})
        sc = ", ".join(e.get("scenarios", [])) or "-"
        A(f"| {name} | `{form}` | `{crate}` | {phase} | {sc} | "
          f"{e.get('status', cfg_map['default_status'])} |")
    A("")

    # ---- search
    A("## Search features")
    A("")
    A("| Feature | Phase | Status |")
    A("|---|---|---|")
    for name, phase in SEARCH_FEATURES:
        A(f"| {name} | {phase} | not started |")
    A("")

    # ---- pointcuts
    A("## Interceptor pointcuts")
    A("")
    A(f"HAPI exposes {len(pointcuts)} pointcuts through its `Pointcut` enum. Parity means a")
    A("Frevo hook point with equivalent timing and the ability to alter the same")
    A("outcome. Not all are reachable from the starter's configuration alone -- some")
    A("exist only for custom Java interceptors, which have no equivalent here; those")
    A("are expected to become documented gaps rather than ports.")
    A("")
    A("The Frevo counterpart of the server pointcuts is the stage of the request")
    A("pipeline (design.md section 11 of `add-server-skeleton`) at which a hook with")
    A("the same timing runs.")
    A("")
    A("| Pointcut | Frevo counterpart | Crate | Phase | Scenarios | Status |")
    A("|---|---|---|---|---|---|")
    for p in pointcuts:
        e = cfg_map["pointcuts"].get(p, {})
        crate, phase = (e["crate"], int(e["phase"])) if "crate" in e else route(p)
        sc = ", ".join(e.get("scenarios", [])) or "-"
        A(f"| `{p}` | {e.get('answer', '-')} | `{crate}` | {phase} | {sc} | "
          f"{e.get('status', cfg_map['default_status'])} |")
    A("")

    # ---- Spring Boot and server keys
    A("## Spring Boot and server keys bound by Frevo")
    A("")
    A("Not `hapi.fhir.*` keys and not counted in the totals (known limit 1): the")
    A("Spring Boot, Tomcat and Spring Framework settings a Frevo change binds,")
    A("type-checks or acts on, grouped as the owning change's scenarios group them.")
    A("")
    A("| Key | Bound by | Scenarios | Status |")
    A("|---|---|---|---|")
    for r in cfg_map["spring_rows"]:
        A(f"| {r['key']} | {r['bound_by']} | {', '.join(r['scenarios']) or '-'} | {r['status']} |")
    A("")

    # ---- gaps in this inventory itself
    A("## Known limits of this inventory")
    A("")
    A("Stated so they are not mistaken for completeness:")
    A("")
    A("1. **Spring and server keys are excluded.** `server.*`, `spring.*` and")
    A("   `management.*` in the starter's `application.yaml` configure Spring Boot,")
    A("   Tomcat, Actuator and the datasource, not FHIR behaviour. Frevo must accept")
    A("   the ones that affect deployment (`server.port`, `server.servlet.context-path`,")
    A("   `spring.datasource.*`, the Actuator health and Prometheus endpoints) but")
    A("   they are tracked in the `frevo-config` capability, not row by row here.")
    A("   The groups a change binds are listed, outside the totals, under \"Spring")
    A("   Boot and server keys bound by Frevo\" above.")
    A("2. **Spring relaxed binding is not enumerated.** Each key below is also")
    A("   settable as kebab-case, camelCase and as an environment variable. Which")
    A("   spellings must be supported is an open question in")
    A("   [`docs/capabilities/config.md`](capabilities/config.md).")
    A("3. **Operations reachable only through custom providers** (the starter's")
    A("   `custom_provider_classes`) cannot be enumerated: they are arbitrary Java.")
    A("   Frevo has no equivalent extension point and this is expected to be a")
    A("   documented gap.")
    A("4. **Per-operation parameters are not listed.** `$expand` alone takes more")
    A("   than a dozen. Those are enumerated in each capability's spec delta, where")
    A("   they get scenario ids.")
    A("5. **Pointcut counts include client-side and test pointcuts.** The server")
    A("   pointcuts are triaged (design.md section 11 of `add-server-skeleton`); the")
    A("   others are triaged by the change that owns their crate.")
    A("")

    (ROOT / "docs" / "inventory.md").write_text("\n".join(lines) + "\n",
                                                encoding="utf-8", newline="\n")

    summary = {
        "config_keys": len(cfg),
        "config_keys_in_yaml": sum(1 for r in cfg if r["in_yaml"]),
        "operations": len(ops),
        "interactions": len(INTERACTIONS),
        "search_features": len(SEARCH_FEATURES),
        "pointcuts": len(pointcuts),
        "total": total,
    }
    (ROOT / "docs" / "inventory-totals.json").write_text(
        json.dumps(summary, indent=2) + "\n", encoding="utf-8", newline="\n")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
