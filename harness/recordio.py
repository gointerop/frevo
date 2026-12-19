"""Packing of large response bodies in the HAPI records (add-server-skeleton).

A CapabilityStatement of the starter is several hundred kilobytes of JSON, and the
server-probe and config-roundtrip records hold hundreds of them, more than a file
the repository can carry. So a record stores every response body (`body`,
`body_gunzipped`) longer than PACK_OVER characters as `<field>_gz_b64`: the UTF-8 text,
gzip-compressed with a zero timestamp (so the same body always packs to the same
bytes) and base64-encoded. Nothing is dropped or rewritten: unpacking gives back the
exact text, and every reader unpacks before it looks at a record
(`harness/server-probe/run.py`, `harness/config-roundtrip/run.py`,
`crates/frevo-server/tests/common/mod.rs`).
"""
from __future__ import annotations

import base64
import gzip

PACK_OVER = 2048
FIELDS = ("body", "body_gunzipped")


def pack(obj):
    """Packs, in place, every long body below `obj`; returns `obj`."""
    if isinstance(obj, dict):
        for k in FIELDS:
            v = obj.get(k)
            if isinstance(v, str) and len(v) > PACK_OVER:
                obj[k + "_gz_b64"] = base64.b64encode(
                    gzip.compress(v.encode("utf-8"), compresslevel=9, mtime=0)).decode("ascii")
                del obj[k]
        for v in obj.values():
            pack(v)
    elif isinstance(obj, list):
        for v in obj:
            pack(v)
    return obj


def unpack(obj):
    """The inverse of `pack`, in place; returns `obj`."""
    if isinstance(obj, dict):
        for k in FIELDS:
            v = obj.get(k + "_gz_b64")
            if isinstance(v, str):
                obj[k] = gzip.decompress(base64.b64decode(v)).decode("utf-8")
                del obj[k + "_gz_b64"]
        for v in obj.values():
            unpack(v)
    elif isinstance(obj, list):
        for v in obj:
            unpack(v)
    return obj
