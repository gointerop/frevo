#!/usr/bin/env python3
"""Writes the config-roundtrip case corpus, harness/config-roundtrip/cases/.

    python harness/config-roundtrip/make_cases.py

cases/ is this script's output: edit the script, not the directories, and rerun it.
Each case directory holds:

    case.yaml   covers: <scenario ids>, and optionally random:, process:, deviation:, note:
    files/      copied into the working directory (/app in the image) before the run
    root/       copied to the file-system root (absolute paths such as /app/extra-classes/)
    env         one NAME=value per line, the case's environment (nothing else is inherited
                on the Frevo side; the image's own PATH, LANG, SSL_CERT_FILE and JAVA_VERSION
                are present on the HAPI side, as in HAPI)
    args        one command-line argument per line

case.yaml keys other than covers:
    requests.json  (add-server-skeleton, server.oracle.005) requests the application runner issues
                once the real Application has started, whose answers are recorded beside the start-up
                lines; also hold_port (server.listen.005) and sigterm_during_request
                (server.listen.009). Read by run.py and crates/frevo-server/tests/.
    random:     <bean prefix>:<path> or reads:<read name>[, ...] values that are random by design
                (config.placeholder.010), or gates:<gate name> (config.read.009);
                compared by shape, not value
    process:    <bean prefix>:<path> values that depend on the process (PID, user, working directory;
                config.placeholder.012)
    deviation:  DEV-nnnn; HAPI's recorded result is evidence, the scenario states Frevo's behaviour
    note:       free text

The fixtures of the change's probe/ folder are copied verbatim. all-keys.yaml, all-keys.env
and all-keys-kebab.yaml are generated from keys.md and the recorded bean schema (schema.tsv)
so that a key added to either cannot be missed (config.key.005-.007).
"""

from __future__ import annotations

import json
import re
import shutil
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
CHANGE = REPO / "openspec" / "changes" / "archive" / "2026-12-18-add-config-application-yaml"
FIXTURES = CHANGE / "probe" / "fixtures"
CASES = HERE / "cases"

ALL: dict[str, dict] = {}

# Arguments that keep the packaged files out but let HAPI start: with no file at all the
# starter's version conditions throw (config.gate.005), so scenarios that state class
# defaults set the version on the command line, which binds the class default R4.
NO_FILES = ["--spring.config.location=optional:file:./none.yaml"]
R4 = ["--hapi.fhir.fhir_version=R4"]


def case(cid: str, covers, files=None, env=None, args=None, root=None, random=None, process=None,
         deviation=None, note=None, wire=None):
    if cid in ALL:
        raise SystemExit(f"duplicate case {cid}")
    if isinstance(covers, str):
        covers = [covers]
    ALL[cid] = dict(covers=covers, files=files or {}, env=env or [], args=args or [], root=root or {},
                    random=random or [], process=process or [], deviation=deviation, note=note, wire=wire)


def env(**kw) -> list[tuple[str, str]]:
    return list(kw.items())


def app(text: str) -> dict:
    return {"application.yaml": text}


def fixture(name: str) -> bytes:
    return (FIXTURES / name).read_bytes()


# ==========================================================================================
# config.dump
# ==========================================================================================
case("config.dump.001", ["config.dump.001", "config.dump.002", "config.dump.004"])
case("config.dump.003", "config.dump.003", files=app("hapi: { fhir: { defaultPageSize: 6 } }\n"))
case("config.dump.005", "config.dump.005", files=app("hapi.fhir.subscription.email.password: s3cret\n"))
case("config.dump.005-b", "config.dump.005", files=app("hapi.fhir.subscription.email.password: ''\n"))
case("config.dump.006", "config.dump.006", files=app("hapi.fhir.default_page_size: abc\n"))

# ==========================================================================================
# config.source
# ==========================================================================================
case("config.source.002", ["config.source.002", "config.yaml.015"])
case("config.source.003", "config.source.003", files={
    "application.yaml": "hapi.fhir.default_page_size: 1\nhapi.fhir.max_page_size: 1\n",
    "config/application.yaml": "hapi.fhir.default_page_size: 2\nhapi.fhir.max_page_size: 2\n",
    "config/sub/application.yaml": "hapi.fhir.default_page_size: 3\n"})
case("config.source.004", "config.source.004", files={
    "config/a/application.yaml": "hapi.fhir.max_page_size: 21\n",
    "config/b/application.yaml": "hapi.fhir.max_page_size: 22\n"})
case("config.source.005", "config.source.005", files={
    "application.properties": "hapi.fhir.default_page_size=4\n",
    "application.yml": "hapi.fhir.default_page_size: 6\n",
    "application.yaml": "hapi.fhir.default_page_size: 1\n"})
case("config.source.005-b", "config.source.005", files={
    "application.yml": "hapi.fhir.default_page_size: 6\n",
    "application.yaml": "hapi.fhir.default_page_size: 1\n"})
case("config.source.006", "config.source.006", files={
    "config/sub/readme.txt": "not an application file\n",
    "notes.txt": "not an application file\n"})
case("config.source.007", "config.source.007", args=["--spring.config.location=file:./other/x.yaml"],
     files={"other/x.yaml": "hapi.fhir.default_page_size: 5\n", "application.yaml": "hapi.fhir.max_page_size: 1\n"},
     note="exactly as the scenario states it: no source sets the version")
case("config.source.007-v", "config.source.007", args=["--spring.config.location=file:./other/x.yaml", *R4],
     files={"other/x.yaml": "hapi.fhir.default_page_size: 5\n", "application.yaml": "hapi.fhir.max_page_size: 1\n"})
case("config.source.008", "config.source.008", args=["--spring.config.location=file:./nope.yaml"])
case("config.source.009", "config.source.009", args=["--spring.config.location=optional:file:./nope.yaml"],
     note="exactly as the scenario states it: no source sets the version")
case("config.source.009-v", "config.source.009", args=["--spring.config.location=optional:file:./nope.yaml", *R4])
case("config.source.010", "config.source.010", args=["--spring.config.location=file:./dir/"],
     files={"dir/application.yaml": "hapi.fhir.default_page_size: 33\n"},
     note="exactly as the scenario states it: no source sets the version")
case("config.source.010-v", "config.source.010", args=["--spring.config.location=file:./dir/", *R4],
     files={"dir/application.yaml": "hapi.fhir.default_page_size: 33\n"})
case("config.source.010-p", "config.source.010", args=["--spring.config.location=file:./dir/", *R4],
     env=env(SPRING_PROFILES_ACTIVE="p"),
     files={"dir/application.yaml": "hapi.fhir.default_page_size: 33\n",
            "dir/application-p.yaml": "hapi.fhir.max_page_size: 34\n"})
case("config.source.011", "config.source.011",
     args=["--spring.config.location=file:./dir/", "--spring.config.name=frevo", *R4],
     files={"dir/frevo.yaml": "hapi.fhir.max_page_size: 44\n", "dir/application.yaml": "hapi.fhir.default_page_size: 33\n"})
case("config.source.012", "config.source.012", args=["--spring.config.additional-location=file:./other/x.yaml"],
     files={"other/x.yaml": "hapi.fhir.default_page_size: 5\n",
            "application.yaml": "hapi.fhir.default_page_size: 1\nhapi.fhir.max_page_size: 2\n"})
case("config.source.013", "config.source.013", args=["--spring.config.location=file:./l/1.yaml,file:./l/2.yaml", *R4],
     files={"l/1.yaml": "hapi.fhir.default_page_size: 31\n", "l/2.yaml": "hapi.fhir.default_page_size: 32\n"})
case("config.source.014", "config.source.014", env=env(SPRING_CONFIG_IMPORT="/app/config/application-extra.yaml"),
     files={"application.yaml": "hapi.fhir.default_page_size: 1\n"},
     root={"app/config/application-extra.yaml": "hapi.fhir.default_page_size: 5\n"})
case("config.source.014-b", "config.source.014", env=env(SPRING_CONFIG_IMPORT="conf/x.yaml"),
     files={"application.yaml": "hapi.fhir.default_page_size: 1\n", "conf/x.yaml": "hapi.fhir.default_page_size: 5\n"})
case("config.source.015", "config.source.015", files={
    "config/application.yaml": "spring.config.import: extra/x.yaml\nhapi.fhir.default_page_size: 1\nhapi.fhir.max_page_size: 1\n",
    "config/extra/x.yaml": "hapi.fhir.default_page_size: 2\n"})
case("config.source.016", "config.source.016", files={
    "config/application.yaml": "spring.config.import: optional:nope.yaml,missing.yaml\n"})
case("config.source.017", "config.source.017", args=["--spring.config.location=classpath:/application-cds.yaml"],
     note="exactly as the scenario states it")
case("config.source.017-v", "config.source.017", args=["--spring.config.location=classpath:/application-cds.yaml", *R4])
case("config.source.017-b", "config.source.017", args=["--spring.config.location=classpath:/another.application.yaml", *R4],
     root={"app/extra-classes/another.application.yaml": "hapi.fhir.default_page_size: 9\n"})
case("config.source.017-c", "config.source.017", args=["--spring.config.location=classpath:/another.application.yaml", *R4])
case("config.source.017-d", "config.source.017", args=["--spring.config.location=classpath:/application-cds.yaml", *R4],
     root={"app/extra-classes/application-cds.yaml": "hapi.fhir.cr.enabled: false\nhapi.fhir.default_page_size: 77\n"})
case("config.source.018", "config.source.018", args=["--spring.config.location=file:///configs/another.application.yaml", *R4],
     root={"configs/another.application.yaml": "hapi.fhir.default_page_size: 9\n"})
case("config.source.019", "config.source.019",
     files=app("hapi.fhir.default_page_size: 1\nhapi.fhir.max_page_size: 1\nhapi.fhir.expunge_thread_count: 1\n"
               "hapi.fhir.reindex_thread_count: 1\n"),
     env=env(HAPI_FHIR_DEFAULT_PAGE_SIZE="2", HAPI_FHIR_MAX_PAGE_SIZE="2", HAPI_FHIR_EXPUNGE_THREAD_COUNT="2",
             SPRING_APPLICATION_JSON='{"hapi":{"fhir":{"default_page_size":3,"max_page_size":3}}}'),
     args=["--hapi.fhir.default_page_size=4", "--hapi.fhir.reindex-thread-count=4"])
case("config.source.020", "config.source.020", env=env(SPRING_CONFIG_IMPORT="configtree:./tree/"),
     files={"tree/hapi.fhir.default_page_size": "7"}, deviation="DEV-0031")
case("config.source.020-b", "config.source.020", env=env(SPRING_CONFIG_IMPORT="x.xml"),
     files={"x.xml": '<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE properties SYSTEM "http://java.sun.com/dtd/properties.dtd">\n'
                     '<properties>\n  <entry key="hapi.fhir.default_page_size">8</entry>\n</properties>\n'},
     deviation="DEV-0031")
case("config.source.020-c", "config.source.020", env=env(SPRING_CONFIG_IMPORT="configserver:"))
case("config.source.020-d", "config.source.020", env=env(SPRING_CONFIG_IMPORT="optional:configserver:"))
case("config.source.020-e", "config.source.020", env=env(SPRING_CONFIG_IMPORT="x.txt"),
     files={"x.txt": "hapi.fhir.default_page_size: 8\n"})
case("config.source.020-f", "config.source.020", env=env(SPRING_CONFIG_IMPORT="optional:x.txt"),
     files={"x.txt": "hapi.fhir.default_page_size: 8\n"})
case("config.source.021", "config.source.021", files={"application.yaml": ""})
case("config.source.021-b", "config.source.021", files=app("# only a comment\n\n   # and another\n"))
case("config.source.022", "config.source.022", files=app("hapi.fhir.max_page_size: 50\n"),
     env=env(HAPI_FHIR_DEFAULT_PAGE_SIZE="7"))
case("config.source.023", "config.source.023", files=app("hapi.fhir.default_page_size: 1\n"),
     env=env(JAVA_TOOL_OPTIONS="-Xmx3g -Dhapi.fhir.default_page_size=6 -XX:+UseG1GC", HAPI_FHIR_DEFAULT_PAGE_SIZE="2"))
case("config.source.023-b", "config.source.023",
     env=env(JAVA_TOOL_OPTIONS="-Dhapi.fhir.default_page_size=6", JDK_JAVA_OPTIONS="-Dhapi.fhir.default_page_size=9"))
case("config.source.023-c", "config.source.023",
     env=env(JAVA_TOOL_OPTIONS="-Dhapi.fhir.default_page_size=6 -Dhapi.fhir.default_page_size=7"))
case("config.source.023-d", "config.source.023", env=env(JAVA_TOOL_OPTIONS="-Dhapi.fhir.default-page-size=6"))
case("config.source.023-e", "config.source.023", env=env(JAVA_TOOL_OPTIONS="-Dhapi.fhir.default_page_size=abc"))
case("config.source.023-f", "config.source.023",
     env=env(JAVA_TOOL_OPTIONS="-Dhapi.fhir.default_page_size=6", SPRING_APPLICATION_JSON='{"hapi.fhir.default_page_size":5}',
             HAPI_FHIR_DEFAULT_PAGE_SIZE="2"))
case("config.source.024", "config.source.024", env=env(JAVA_TOOL_OPTIONS="-Xmx3g -XX:+UseG1GC -Dhapi.fhir.server_address"))
case("config.source.024-b", "config.source.024",
     env=env(JAVA_TOOL_OPTIONS="-Dhapi.fhir.server_address=\"a b\" -Dhapi.fhir.custom_content_path='c d'"))
case("config.source.024-c", "config.source.024", env=env(JAVA_TOOL_OPTIONS='-Dhapi.fhir.server_address=a"b c"d'))
case("config.source.025", "config.source.025", env=env(JDK_JAVA_OPTIONS='-Dhapi.fhir.server_address="x y"'))
case("config.source.026", "config.source.026", env=env(SPRING_PROFILES_ACTIVE="p", SPRING_CONFIG_IMPORT="conf/extra.yaml"),
     files={"conf/extra.yaml": "hapi.fhir.default_page_size: 5\n", "conf/extra-p.yaml": "hapi.fhir.default_page_size: 6\n"})
case("config.source.026-b", "config.source.026",
     env=env(SPRING_PROFILES_ACTIVE="p", SPRING_CONFIG_IMPORT="/app/config/application-extra.yaml"),
     root={"app/config/application-extra.yaml": "hapi.fhir.default_page_size: 5\n",
           "app/config/application-extra-p.yaml": "hapi.fhir.default_page_size: 6\n"})
case("config.source.026-c", "config.source.026", env=env(SPRING_PROFILES_ACTIVE="p"),
     args=["--spring.config.location=file:./conf/extra.yaml"],
     files={"conf/extra.yaml": "hapi.fhir.fhir_version: R4\nhapi.fhir.default_page_size: 5\n",
            "conf/extra-p.yaml": "hapi.fhir.default_page_size: 6\n"})
case("config.source.026-d", "config.source.026", env=env(SPRING_PROFILES_ACTIVE="p"),
     args=["--spring.config.additional-location=file:./conf/extra.yaml"],
     files={"conf/extra.yaml": "hapi.fhir.default_page_size: 5\n", "conf/extra-p.yaml": "hapi.fhir.default_page_size: 6\n"})
case("config.source.027", "config.source.027", env=env(SPRING_CONFIG_IMPORT="conf/noext[.yaml]"),
     files={"conf/noext": "hapi.fhir.max_page_size: 7\n"})
case("config.source.027-b", "config.source.027", env=env(SPRING_CONFIG_IMPORT="conf/noext"),
     files={"conf/noext": "hapi.fhir.max_page_size: 7\n"})
case("config.source.028", "config.source.028", env=env(SPRING_PROFILES_ACTIVE="p", SPRING_CONFIG_IMPORT="conf/"),
     files={"conf/application.yaml": "hapi.fhir.max_page_size: 8\n", "conf/application-p.yaml": "hapi.fhir.default_page_size: 9\n"})
case("config.source.028-b", "config.source.028", env=env(SPRING_CONFIG_IMPORT="conf/"),
     files={"conf/x.yaml": "hapi.fhir.max_page_size: 15\n"})
case("config.source.028-c", "config.source.028", env=env(SPRING_CONFIG_IMPORT="conf/"))
case("config.source.029", "config.source.029", args=["--spring.config.additional-location=file:./conf/*/"],
     files={"conf/a/application.yaml": "hapi.fhir.max_page_size: 11\n", "conf/b/application.yaml": "hapi.fhir.max_page_size: 12\n"})
case("config.source.029-b", "config.source.029", args=["--spring.config.additional-location=file:./conf/*/x.yaml"],
     files={"conf/a/x.yaml": "hapi.fhir.max_page_size: 13\n", "conf/b/x.yaml": "hapi.fhir.max_page_size: 14\n"})
case("config.source.029-c", "config.source.029", args=["--spring.config.additional-location=file:./conf/*/*/"],
     files={"conf/a/b/application.yaml": "hapi.fhir.max_page_size: 16\n"})
case("config.source.030", "config.source.030", env=env(SPRING_PROFILES_ACTIVE="foo"), root={
    "app/extra-classes/application.properties": "hapi.fhir.default_page_size=41\n",
    "app/extra-classes/config/application.yaml": "hapi.fhir.max_page_size: 42\n",
    "app/extra-classes/application-foo.yaml": "hapi.fhir.server_address: foo\n",
    "app/extra-classes/application.yaml": "hapi.fhir.openapi_enabled: false\n"})
case("config.source.030-b", "config.source.030", env=env(SPRING_PROFILES_ACTIVE="foo"),
     files={"application.yaml": "hapi.fhir.default_page_size: 51\n", "config/application.yaml": "hapi.fhir.max_page_size: 52\n"},
     root={"app/extra-classes/application.properties": "hapi.fhir.default_page_size=41\n",
           "app/extra-classes/config/application.yaml": "hapi.fhir.max_page_size: 42\n"})

# ==========================================================================================
# config.yaml
# ==========================================================================================
case("config.yaml.001", "config.yaml.001", files=app("hapi.fhir.default_page_size: 3\n"))
case("config.yaml.001-b", "config.yaml.001", files=app("hapi: { fhir: { default_page_size: 3 } }\n"))
case("config.yaml.001-c", "config.yaml.001", files=app("hapi.fhir: { default_page_size: 3 }\n"))
case("config.yaml.002", "config.yaml.002",
     files=app("hapi.fhir.default_page_size: 1\n---\nhapi.fhir.default_page_size: 2\n"))
case("config.yaml.003", "config.yaml.003",
     files=app("hapi:\n  fhir:\n    default_page_size: 3\n    default_page_size: 4\n"))
BOOLS = "true True TRUE false False FALSE yes Yes YES no No NO on On ON off Off OFF".split()
case("config.yaml.004", "config.yaml.004",
     files=app("hapi.fhir.supported_resource_types:\n" + "".join(f"  - {b}\n" for b in BOOLS)))
case("config.yaml.004-b", "config.yaml.004", files=app("hapi.fhir.supported_resource_types: [y, Y, n, tRUE]\n"))
INTS = ["0x1F", "010", "0777", "0b101", "1_000", "190:20:30", "09", "0o17"]
case("config.yaml.005", "config.yaml.005",
     files=app("hapi.fhir.supported_resource_types:\n" + "".join(f"  - {v}\n" for v in INTS)))
FLOATS = ["1.10", "1.0", ".5", "+.5", "1_0.5", "1e3", "1.0e+3", "-.inf", ".NaN", "1e7", "0.0001"]
case("config.yaml.006", "config.yaml.006",
     files=app("hapi.fhir.supported_resource_types:\n" + "".join(f"  - {v}\n" for v in FLOATS)))
case("config.yaml.007", "config.yaml.007", files=app(
    "hapi.fhir.server_address: 2026-01-02\n"
    "hapi.fhir.custom_content_path: 2026-01-02T10:00:00Z\n"
    "hapi.fhir.mdm_rules_json_location: \"010\"\n"
    "hapi.fhir.app_content_path: 'yes'\n"
    "hapi.fhir.logger.name: !!str 010\n"))
case("config.yaml.008", "config.yaml.008", files=app(
    "hapi.fhir.server_address:\n"
    "hapi.fhir.custom_content_path: ~\n"
    "hapi.fhir.mdm_rules_json_location: null\n"
    "hapi.fhir.binary_storage_filesystem_base_directory: Null\n"
    "hapi.fhir.logger.name: NULL\n"))
case("config.yaml.009", "config.yaml.009",
     files=app("base: &b { default_page_size: 5 }\nhapi: { fhir: { <<: *b, max_page_size: 9 } }\n"))
case("config.yaml.010", "config.yaml.010",
     files=app("hapi.fhir.cors.allowed_origin: []\nhapi.fhir.partitioning: {}\n"))
case("config.yaml.011", "config.yaml.011", files=app("hapi:\n  fhir:\n    supported_resource_types: [Patient, Observation]\n"))
case("config.yaml.012", "config.yaml.012", files=app("hapi.fhir.implementationguides:\n  no:\n    name: x\n"))
case("config.yaml.013", "config.yaml.013", files=app("hapi.fhir.implementationguides:\n  \"[a.b]\":\n    name: e\n"))
case("config.yaml.014", "config.yaml.014", files=app(
    "hapi:\n  fhir:\n    logger:\n      format: >-\n"
    "        Path[${servletPath}] Source[${requestHeader.x-forwarded-for}]\n"
    "        Operation[${operationType} ${operationName} ${idOrResourceName}]\n"
    "        UA[${requestHeader.user-agent}] Params[${requestParameters}]\n"
    "        ResponseEncoding[${responseEncodingNoDefault}]\n"))
case("config.yaml.016", "config.yaml.016", files={"application.yaml": fixture("config.yaml.016.yaml")})

# ==========================================================================================
# config.properties
# ==========================================================================================
case("config.properties.001", "config.properties.001", files={"application.properties":
    "hapi.fhir.server_address = http://a\nhapi.fhir.mdm_rules_json_location: x\nhapi.fhir.custom_content_path abc\n"})
case("config.properties.002", "config.properties.002", files={"application.properties":
    "# hapi.fhir.default_page_size=1\n! hapi.fhir.max_page_size=1\n#hapi.fhir.server_address=x\n!x=y\nhapi.fhir.expunge_thread_count=3\n"})
case("config.properties.003", "config.properties.003", files={"application.properties": "hapi.fhir.server_address = http://a   \n"})
case("config.properties.004", "config.properties.004",
     files={"application.properties": fixture("config.properties.004.properties")})
PROPS_DOCS = "hapi.fhir.default_page_size=5\n#---\nspring.config.activate.on-profile=p\nhapi.fhir.default_page_size=6\n"
case("config.properties.005", "config.properties.005", files={"application.properties": PROPS_DOCS})
case("config.properties.005-b", "config.properties.005", files={"application.properties": PROPS_DOCS},
     env=env(SPRING_PROFILES_ACTIVE="p"))
case("config.properties.006", "config.properties.006", files={"application.properties": "hapi.fhir.graphql_enabled=1\n"})
case("config.properties.007", "config.properties.007", files={"application.properties": "hapi.fhir.app_content_path=\n"})

# ==========================================================================================
# config.profile
# ==========================================================================================
case("config.profile.001", "config.profile.001", env=env(SPRING_PROFILES_ACTIVE="cds"))
case("config.profile.002", ["config.profile.002", "config.gate.020"], env=env(SPRING_PROFILES_ACTIVE="elastic"))
case("config.profile.003", "config.profile.003", env=env(SPRING_PROFILES_ACTIVE="cds"),
     files=app("hapi.fhir.cdshooks.enabled: false\n"))
AB = {"application-a.yaml": "hapi.fhir.default_page_size: 11\n", "application-b.yaml": "hapi.fhir.default_page_size: 12\n"}
case("config.profile.004", "config.profile.004", files=AB, args=["--spring.profiles.active=a,b"])
case("config.profile.004-b", "config.profile.004", files=AB, args=["--spring.profiles.active=b,a"])
P5 = {"application.yaml": "hapi.fhir.default_page_size: 1\n---\nspring.config.activate.on-profile: a\nhapi.fhir.default_page_size: 2\n",
      "application-b.yaml": "hapi.fhir.default_page_size: 10\n"}
case("config.profile.005", "config.profile.005", files=P5, args=["--spring.profiles.active=a,b"])
case("config.profile.005-b", "config.profile.005", files=P5, args=["--spring.profiles.active=b,a"])
P6 = app("hapi.fhir.default_page_size: 1\n"
         "---\nspring.config.activate.on-profile: a\nhapi.fhir.default_page_size: 2\nhapi.fhir.max_page_size: 2\n"
         "---\nspring.config.activate.on-profile: \"!a\"\nhapi.fhir.max_page_size: 3\n"
         "---\nspring.config.activate.on-profile: a & b\nhapi.fhir.server_address: a-and-b\n")
case("config.profile.006", "config.profile.006", files=P6)
case("config.profile.006-b", "config.profile.006", files=P6, args=["--spring.profiles.active=a"])
case("config.profile.006-c", "config.profile.006", files=P6, args=["--spring.profiles.active=a,b"])
P7 = {"application-default.yaml": "hapi.fhir.server_address: default-profile\n"}
case("config.profile.007", "config.profile.007", files=P7)
case("config.profile.007-b", "config.profile.007", files=P7, args=["--spring.profiles.active=x"])
case("config.profile.008", "config.profile.008", args=["--spring.profiles.default=dd"],
     files={"application-dd.yaml": "hapi.fhir.server_address: dflt\n"})
case("config.profile.009", "config.profile.009", env=env(SPRING_PROFILES_ACTIVE="cds"),
     files={"application.yaml": "spring.profiles.include: b\n", "application-b.yaml": "hapi.fhir.default_page_size: 15\n"})
case("config.profile.010", "config.profile.010", files=app("spring.profiles.active: cds\n"))
case("config.profile.011", "config.profile.011", args=["--spring.profiles.active=g"],
     files={"application.yaml": "spring.profiles.group.g: b,a\n", **AB})
case("config.profile.012", "config.profile.012", env=env(SPRING_PROFILES_ACTIVE="q"),
     files={"application-q.yaml": "spring.profiles.active: x\n"})
case("config.profile.013", "config.profile.013", env=env(SPRING_PROFILES_ACTIVE="q"),
     files=app("hapi.fhir.default_page_size: 1\n---\nspring.config.activate.on-profile: q\nspring.profiles.active: r\n"))
case("config.profile.014", "config.profile.014", env=env(KUBERNETES_SERVICE_HOST="10.0.0.1", KUBERNETES_SERVICE_PORT="443"),
     files=app("hapi.fhir.max_page_size: 1\n---\nspring.config.activate.on-cloud-platform: kubernetes\nhapi.fhir.default_page_size: 7\n"))
for suffix, value in [("", "a b"), ("-b", "-x"), ("-c", "a/b"), ("-d", "x!"), ("-e", "a,,b"), ("-f", "a.b+c@d_e"), ("-g", " a , b ")]:
    case(f"config.profile.015{suffix}", "config.profile.015", env=env(SPRING_PROFILES_ACTIVE=value))
case("config.profile.016", "config.profile.016", env=env(SPRING_PROFILES_ACTIVE="-x"), args=["--spring.profiles.validate=false"])
case("config.profile.017", "config.profile.017", files=app("spring.profiles: dev\nhapi.fhir.default_page_size: 3\n"))
case("config.profile.018", "config.profile.018", env=env(SPRING_PROFILES_ACTIVE="q"),
     files={"application-q.yaml": "spring.profiles.include: x\n"})
case("config.profile.018-b", "config.profile.018", env=env(SPRING_PROFILES_ACTIVE="q"),
     files={"application-q.yaml": "spring.profiles.default: x\n"})
case("config.profile.018-c", "config.profile.018", env=env(SPRING_PROFILES_ACTIVE="q"),
     files={"application-q.yaml": "spring.profiles.group.g: x\n"})

# ==========================================================================================
# config.env
# ==========================================================================================
case("config.env.001", "config.env.001", env=env(HAPI_FHIR_DEFAULT_PAGE_SIZE="11"))
case("config.env.002", "config.env.002", env=env(HAPI_FHIR_DEFAULTPAGESIZE="12"))
case("config.env.003", "config.env.003", env=[("hapi.fhir.default_page_size", "13")])
case("config.env.003-b", "config.env.003", env=[("hapi.fhir.default-page-size", "14")])
case("config.env.003-c", "config.env.003", env=[("hapi.fhir.defaultPageSize", "17")])
case("config.env.004", "config.env.004", env=env(HAPI_FHIR__DEFAULT_PAGE_SIZE="18"))
case("config.env.004-b", "config.env.004", env=[("hapi_fhir_default_page_size", "15")],
     note="Linux: names are case-sensitive; the Windows clause of the scenario has no HAPI counterpart here")
case("config.env.004-c", "config.env.004", env=[("Hapi_Fhir_Default_Page_Size", "16")],
     note="Linux: names are case-sensitive; the Windows clause of the scenario has no HAPI counterpart here")
case("config.env.005", "config.env.005", env=env(HAPI_FHIR_CORS_ALLOW_CREDENTIALS="true"))
case("config.env.006", "config.env.006",
     env=env(HAPI_FHIR_SUPPORTEDRESOURCETYPES_0="Patient", HAPI_FHIR_SUPPORTEDRESOURCETYPES_1="Obs"))
case("config.env.006-b", "config.env.006", env=env(HAPI_FHIR_SUPPORTED_RESOURCE_TYPES_0="Patient"))
case("config.env.006-c", "config.env.006", env=env(HAPI_FHIR_SUPPORTED_RESOURCE_TYPES_0_="Patient"))
case("config.env.007", "config.env.007", env=env(HAPI_FHIR_LOGICAL_URLS_0="x"))
case("config.env.008", "config.env.008", env=env(HAPI_FHIR_SEARCH_PREFETCH_THRESHOLDS="1,2"))
case("config.env.009", "config.env.009",
     env=env(HAPI_FHIR_IMPLEMENTATIONGUIDES_SWISS_NAME="swiss.x", HAPI_FHIR_CR_CQL_NAMESPACES_FOO="http://foo"))
case("config.env.009-b", "config.env.009", env=[("hapi.fhir.implementationguides.someIg.name", "com.org.something")])
case("config.env.010", "config.env.010", env=env(HAPI_FHIR_TESTER_HOME_NAME="EnvTester"))
case("config.env.011", "config.env.011", env=env(HAPI_FHIR_IMPLEMENTATIONGUIDES_IPS_1_0_0_NAME="ips.x"))
case("config.env.012", "config.env.012", env=env(HAPI_FHIR_GRAPHQL_ENABLED="1"))
COMPOSE_ENV = [
    ("SPRING_DATASOURCE_URL", "jdbc:postgresql://hapi-db:5432/hapi"),
    ("SPRING_DATASOURCE_USERNAME", "hapi"),
    ("SPRING_DATASOURCE_PASSWORD", "hapi"),
    ("SPRING_DATASOURCE_DRIVERCLASSNAME", "org.postgresql.Driver"),
    ("SPRING_JPA_PROPERTIES_HIBERNATE_DIALECT", "ca.uhn.fhir.jpa.model.dialect.HapiFhirPostgres94Dialect"),
    ("SPRING_DATASOURCE_HIKARI_MAXIMUMPOOLSIZE", "30"),
    ("HAPI_FHIR_FHIR_VERSION", "R4"),
    ("HAPI_FHIR_SERVER_ADDRESS", "http://localhost:8090/fhir"),
    ("HAPI_FHIR_ALLOW_MULTIPLE_DELETE", "true"),
    ("HAPI_FHIR_ALLOW_CASCADING_DELETES", "true"),
    ("HAPI_FHIR_ALLOW_EXTERNAL_REFERENCES", "true"),
    ("HAPI_FHIR_ALLOW_PLACEHOLDER_REFERENCES", "true"),
    ("HAPI_FHIR_AUTO_CREATE_PLACEHOLDER_REFERENCE_TARGETS", "true"),
    ("HAPI_FHIR_EXPUNGE_ENABLED", "true"),
    ("HAPI_FHIR_DELETE_EXPUNGE_ENABLED", "true"),
    ("HAPI_FHIR_ENFORCE_REFERENTIAL_INTEGRITY_ON_DELETE", "true"),
    ("HAPI_FHIR_ENFORCE_REFERENTIAL_INTEGRITY_ON_WRITE", "true"),
    ("HAPI_FHIR_ETAG_SUPPORT_ENABLED", "true"),
    ("HAPI_FHIR_FILTER_SEARCH_ENABLED", "true"),
    ("HAPI_FHIR_GRAPHQL_ENABLED", "true"),
    ("HAPI_FHIR_BULK_EXPORT_ENABLED", "true"),
    ("HAPI_FHIR_BULK_IMPORT_ENABLED", "true"),
    ("HAPI_FHIR_ENABLE_INDEX_MISSING_FIELDS", "false"),
    ("HAPI_FHIR_NARRATIVE_ENABLED", "false"),
    ("HAPI_FHIR_DAO_SCHEDULING_ENABLED", "false"),
    ("HAPI_FHIR_SUBSCRIPTION_RESTHOOK_ENABLED", "false"),
    ("HAPI_FHIR_CR_ENABLED", "false"),
    ("HAPI_FHIR_MDM_ENABLED", "false"),
    ("JAVA_TOOL_OPTIONS", "-Xmx3g -XX:+UseG1GC"),
]
case("config.env.013", ["config.env.013", "config.unknown.001"], env=COMPOSE_ENV,
     note="harness/docker-compose.yml service hapi, with HAPI_PORT at its default 8090")
case("config.env.014", "config.env.014", env=[("--spring.config.location", "file:///configs/x.yaml")],
     root={"configs/x.yaml": "hapi.fhir.default_page_size: 61\n"})

# ==========================================================================================
# config.args
# ==========================================================================================
case("config.args.001", "config.args.001", args=["--hapi.fhir.default_page_size=4"],
     files=app("hapi.fhir.default_page_size: 1\n"), env=env(HAPI_FHIR_DEFAULT_PAGE_SIZE="2"))
case("config.args.002", "config.args.002", args=["--hapi.fhir.reindex-thread-count=4"])
case("config.args.003", "config.args.003", args=["notanoption", "-x"])
case("config.args.004", "config.args.004", args=["--hapi.fhir.server_address"])
case("config.args.005", "config.args.005",
     args=["--hapi.fhir.supported_resource_types=A", "--hapi.fhir.supported_resource_types=B"])
case("config.args.006", "config.args.006", env=env(SPRING_APPLICATION_JSON='{"hapi":{"fhir":{"server_address":"json"}}}'))
case("config.args.006-b", "config.args.006",
     env=env(SPRING_APPLICATION_JSON='{"hapi":{"fhir":{"default_page_size":7,"graphql_enabled":true,"mdm_rules_json_location":1.10,"server_address":true}}}'))
case("config.args.007", "config.args.007", env=env(SPRING_APPLICATION_JSON="{bad"))
J7 = '--spring.application.json={"hapi":{"fhir":{"default_page_size":7}}}'
case("config.args.008", "config.args.008", args=[J7])
case("config.args.008-b", "config.args.008", args=[J7], env=env(SPRING_APPLICATION_JSON='{"hapi":{"fhir":{"default_page_size":9}}}'))
case("config.args.008-c", "config.args.008", args=[J7, "--hapi.fhir.default_page_size=4"])
case("config.args.008-d", "config.args.008", args=['--spring.application.json={"hapi":{"fhir":{"default_page_size":"abc"}}}'])
JTO8 = "-Dspring.application.json='{\"hapi\":{\"fhir\":{\"default_page_size\":8}}}'"
case("config.args.009", "config.args.009", env=env(JAVA_TOOL_OPTIONS=JTO8))
case("config.args.009-b", "config.args.009",
     env=env(JAVA_TOOL_OPTIONS=JTO8, SPRING_APPLICATION_JSON='{"hapi":{"fhir":{"default_page_size":9}}}'))
case("config.args.009-c", "config.args.009", env=env(JAVA_TOOL_OPTIONS=JTO8), args=[J7])
case("config.args.009-d", "config.args.009",
     env=env(JAVA_TOOL_OPTIONS="-Dspring.application.json='{\"hapi\":{\"fhir\":{\"default_page_size\":\"abc\"}}}'"))
case("config.args.009-e", "config.args.009",
     env=env(JAVA_TOOL_OPTIONS='-Dspring.application.json={"hapi":{"fhir":{"default_page_size":8}}}'))
case("config.args.010", "config.args.010", args=["--=x"])
case("config.args.011", "config.args.011", args=["--", "--hapi.fhir.default_page_size=3"])
case("config.args.011-b", "config.args.011", args=["--hapi.fhir.default_page_size=3", "--", "--hapi.fhir.max_page_size=4"])
case("config.args.012", "config.args.012", args=["--hapi.fhir.server_address=a=b"])

# ==========================================================================================
# config.placeholder
# ==========================================================================================
P1 = app("hapi.fhir.server_address: ${MY_BASE:http://fallback}/fhir\n")
case("config.placeholder.001", "config.placeholder.001", files=P1)
case("config.placeholder.001-b", "config.placeholder.001", files=P1, env=env(MY_BASE="http://env"))
P2 = app("hapi.fhir.mdm_rules_json_location: ${MDMX:${MDMY:nested}}\n")
case("config.placeholder.002", "config.placeholder.002", files=P2)
case("config.placeholder.002-b", "config.placeholder.002", files=P2, env=env(MDMY="y"))
case("config.placeholder.003", "config.placeholder.003", files=app(
    "hapi.fhir.custom_content_path: ${hapi.fhir.mdm-rules-json-location}\n"
    "hapi.fhir.mdm_rules_json_location: ${MDMX:${MDMY:nested}}\n"))
case("config.placeholder.004", "config.placeholder.004", files=app("hapi.fhir.supported_resource_types: [\"${nope3}\"]\n"))
case("config.placeholder.005", "config.placeholder.005", files=app("hapi.fhir.default_page_size: ${NOPE}\n"))
case("config.placeholder.006", "config.placeholder.006", files=app("hapi.fhir.logger.name: \\${escaped}\n"))
case("config.placeholder.007", "config.placeholder.007", files=app("hapi.fhir.server_address: ${hapi.fhir.server_address}\n"))
P8 = app("hapi.fhir.cors.allowed_origin: ${ORIGINS:a,b}\n")
case("config.placeholder.008", "config.placeholder.008", files=P8)
case("config.placeholder.008-b", "config.placeholder.008", files=P8, env=env(ORIGINS="x, y"))
P9 = app("hapi.fhir.logger.error_format: \"ERROR - ${requestVerb} ${requestUrl}\"\n")
case("config.placeholder.009", "config.placeholder.009", files=P9, env=env(requestVerb="GET"))
case("config.placeholder.009-b", "config.placeholder.009", files=P9)
case("config.placeholder.010", "config.placeholder.010",
     files=app("hapi.fhir.server_address: ${random.int(10)}\nhapi.fhir.default_page_size: ${random.int[5,6]}\n"),
     random=["hapi.fhir:server-address"])
case("config.placeholder.010-b", "config.placeholder.010", files=app(
    "hapi.fhir.server_address: ${random.uuid}\nhapi.fhir.custom_content_path: ${random.long}\n"
    "hapi.fhir.mdm_rules_json_location: ${random.int}\nhapi.fhir.app_content_path: ${random.value}\n"),
     random=["hapi.fhir:server-address", "hapi.fhir:custom-content-path", "hapi.fhir:mdm-rules-json-location",
             "hapi.fhir:app-content-path", "reads:hapi.fhir.custom_content_path", "reads:hapi.fhir.app_content_path"])
for suffix, key in [("", "hapi.fhir.app_content_path"), ("-b", "hapi.fhir.custom_content_path"), ("-c", "hapi.fhir.mdm_enabled"),
                    ("-d", "hapi.fhir.binary_storage_mode"), ("-e", "hapi.fhir.enable_repository_validating_interceptor"),
                    ("-f", "hapi.fhir.ig_runtime_upload_enabled"), ("-g", "hapi.fhir.ips_enabled"),
                    ("-h", "spring.ai.mcp.server.enabled")]:
    covers = ["config.placeholder.011", "config.read.007"] if suffix == "" else "config.placeholder.011"
    case(f"config.placeholder.011{suffix}", covers, files=app(f"{key}: ${{nope}}\n"))
# config.read.007, owed by tasks.md task 2 (review.md, fifth review, finding 2): ${nope} in the
# five other reads. fhir_version and cr.enabled are also bound (AppProperties, CrProperties);
# custom-bean-packages and scheduling_disabled have no bound counterpart.
for suffix, key in [("-b", "hapi.fhir.fhir_version"), ("-c", "hapi.fhir.cr.enabled"),
                    ("-d", "hapi.fhir.cdshooks.enabled"), ("-e", "hapi.fhir.custom-bean-packages"),
                    ("-f", "scheduling_disabled")]:
    case(f"config.read.007{suffix}", "config.read.007", files=app(f"{key}: ${{nope}}\n"))
# The -e and -f output names the active version's classes (the import-candidates wrapper names
# FhirServerConfig<V>, the scheduler chain mySystemDao<V>; sixth review, finding 1), so they
# are recorded once per other version as well; the packaged file's R4 is -e and -f above.
for version in ["DSTU2", "DSTU3", "R4B", "R5"]:
    for suffix, key in [("-e", "hapi.fhir.custom-bean-packages"), ("-f", "scheduling_disabled")]:
        case(f"config.read.007{suffix}-{version.lower()}", "config.read.007",
             files=app(f"hapi.fhir.fhir_version: {version}\n{key}: ${{nope}}\n"))
case("config.placeholder.012", "config.placeholder.012", files=app(
    'hapi.fhir.server_address: "${java.io.tmpdir}|${user.dir}|${PID:nopid}|${os.name}|${file.separator}|${loader.path:none}|${user.name}"\n'),
     process=["hapi.fhir:server-address"])
case("config.placeholder.013", "config.placeholder.013", files=app(
    'hapi.fhir.server_address: "${java.version}|${java.vendor}|${java.home}|${java.class.path}"\n'))

# ==========================================================================================
# config.relaxed
# ==========================================================================================
case("config.relaxed.001", "config.relaxed.001", files=app("hapi:\n  fhir:\n    default-page-size: 5\n"))
case("config.relaxed.001-b", "config.relaxed.001", files=app("hapi:\n  fhir:\n    defaultPageSize: 6\n"))
case("config.relaxed.001-c", "config.relaxed.001", files=app("HAPI:\n  FHIR:\n    DEFAULT_PAGE_SIZE: 7\n"))
case("config.relaxed.001-d", "config.relaxed.001", files=app("hapi:\n  fhir:\n    Default__Page--Size: 9\n"))
case("config.relaxed.002", "config.relaxed.002", files=app("hapi.fhir.default.page.size: 8\n"))
case("config.relaxed.003", "config.relaxed.003", files=app(
    "hapi:\n  fhir:\n"
    "    uplifted_refchains_enabled: true\n"
    "    user-request-retry-version-conflicts-interceptor-enabled: true\n"
    "    cdshooks.client-id-header-name: x\n"
    "    cors.allow-credentials: true\n"
    "    cr.terminology_server_client_settings.max_retry_count: 5\n"
    "    implementationguides.a.install_mode: STORE_ONLY\n"
    "    subscription.email.start_tls_enable: true\n"))
case("config.relaxed.004", "config.relaxed.004", files=app("hapi.fhir.cr.cql.compiler.error_level: Error\n"))
case("config.relaxed.004-b", "config.relaxed.004", files=app("hapi.fhir.cr.cql.compiler.error_severity_level: error\n"))
case("config.relaxed.005", "config.relaxed.005", env=[("hapi.fhir.fhir-version", "R5")])
case("config.relaxed.006", "config.relaxed.006", files=app("hapi:\n  fhir:\n    default_page_size: 3\n    default-page-size: 4\n"))
case("config.relaxed.007", "config.relaxed.007", files=app("hapi:\n  fhir:\n    defaultPageSize: 4\n    default_page_size: 3\n"),
     deviation="DEV-0032")
case("config.relaxed.007-b", "config.relaxed.007", files=app("hapi:\n  fhir:\n    max_page_size: 3\n    maxPageSize: 4\n"),
     deviation="DEV-0032")
case("config.relaxed.008", "config.relaxed.008", files=app("hapi.fhir.tester.Home.name: Upper\n"))

# ==========================================================================================
# config.coerce
# ==========================================================================================
for i, v in enumerate(["yes", "on", "TRUE", "Yes"]):
    case(f"config.coerce.001{'-' + 'abcd'[i] if i else ''}", "config.coerce.001", files=app(f"hapi.fhir.graphql_enabled: {v}\n"))
for i, v in enumerate(["yes", "on", "1", "true ", "TRUE", "no", "off", "0", "false"]):
    case(f"config.coerce.002{'-' + 'abcdefghi'[i] if i else ''}", "config.coerce.002",
         files=app(f"hapi.fhir.graphql_enabled: \"{v}\"\n"))
case("config.coerce.003", "config.coerce.003", files=app("hapi.fhir.graphql_enabled: \"Y\"\n"))
case("config.coerce.003-b", "config.coerce.003", files=app("hapi.fhir.graphql_enabled: \"2\"\n"))
case("config.coerce.004", "config.coerce.004", files=app("hapi.fhir.graphql_enabled: 1\n"))
for i, v in enumerate(['""', "~", "''"]):
    case(f"config.coerce.005{'-' + 'abc'[i] if i else ''}", "config.coerce.005", files=app(f"hapi.fhir.etag_support_enabled: {v}\n"))
for i, v in enumerate(['"+5"', '" 5 "', '"5 0"']):
    case(f"config.coerce.006{'-' + 'abc'[i] if i else ''}", "config.coerce.006", files=app(f"hapi.fhir.default_page_size: {v}\n"))
for i, v in enumerate(['"0x10"', '"#10"', '"-0x10"', '"010"']):
    case(f"config.coerce.007{'-' + 'abcd'[i] if i else ''}", "config.coerce.007", files=app(f"hapi.fhir.default_page_size: {v}\n"))
case("config.coerce.008", "config.coerce.008", files=app('hapi.fhir.default_page_size: "1_000"\n'))
case("config.coerce.008-b", "config.coerce.008", files=app('hapi.fhir.default_page_size: "5.0"\n'))
for i, v in enumerate(["1_000", "1:20", "5.7", "1e3", "0x10"]):
    case(f"config.coerce.009{'-' + 'abcde'[i] if i else ''}", "config.coerce.009", files=app(f"hapi.fhir.default_page_size: {v}\n"))
case("config.coerce.010", "config.coerce.010", files=app("hapi.fhir.default_page_size: 99999999999\n"))
case("config.coerce.010-b", "config.coerce.010", files=app("hapi.fhir.default_page_size: .inf\n"))
case("config.coerce.010-c", "config.coerce.010", files=app("hapi.fhir.retain_cached_searches_mins: 99999999999\n"))
case("config.coerce.011", "config.coerce.011", files=app('hapi.fhir.default_page_size: ""\nhapi.fhir.max_binary_size: ""\n'))
case("config.coerce.011-b", "config.coerce.011", files=app("hapi.fhir.default_page_size: ~\nhapi.fhir.max_binary_size: ~\n"))
case("config.coerce.012", "config.coerce.012",
     files=app("hapi.fhir.subscription.email.port:\nhapi.fhir.subscription.email.username:\n"))
for i, v in enumerate(["off", "yes", "1.10", "1.0", "0.8.0", "010", "0x1F", "1:20", ".5", "1e3"]):
    case(f"config.coerce.013{'-' + 'abcdefghij'[i] if i else ''}", "config.coerce.013",
         files=app(f"hapi.fhir.mdm_rules_json_location: {v}\n"))
for i, v in enumerate(['""', "~", "null"]):
    case(f"config.coerce.014{'-' + 'abc'[i] if i else ''}", "config.coerce.014", files=app(f"hapi.fhir.server_address: {v}\n"))
case("config.coerce.015", "config.coerce.015", files=app('hapi.fhir.server_address: " http://x "\n'))
case("config.coerce.016", "config.coerce.016", files=app("hapi.fhir.fhir_version: R4B\n"))
case("config.coerce.016-b", "config.coerce.016", files=app("hapi.fhir.fhir_version: DSTU2_HL7ORG\n"))
for i, (k, v) in enumerate([("fhir_version", "r4"), ("fhir_version", "r-4"), ("fhir_version", "Dstu3"), ("fhir_version", '" R5 "'),
                            ("implementationguides.x.installMode", "store-and-install"),
                            ("cr.cql.data.profile_mode", "en-forced"), ("cr.cql.data.profile_mode", "Declared")]):
    case(f"config.coerce.017{'-' + 'abcdefg'[i] if i else ''}", "config.coerce.017", files=app(f"hapi.fhir.{k}: {v}\n"))
case("config.coerce.018", "config.coerce.018", files=app('hapi.fhir.fhir_version: "4.0.1"\n'))
case("config.coerce.018-b", "config.coerce.018", files=app("hapi.fhir.fhir_version: STU3\n"))
for i, v in enumerate(["OFF", "off", "false"]):
    case(f"config.coerce.019{'-' + 'abc'[i] if i else ''}", "config.coerce.019", files=app(f"hapi.fhir.cr.cql.data.profile_mode: {v}\n"))
case("config.coerce.020", ["config.coerce.020", "config.gate.003"], files=app('hapi.fhir.fhir_version: ""\n'))
case("config.coerce.021", "config.coerce.021", files=app('hapi.fhir.supported_resource_types: " Patient , Observation,,Encounter "\n'))
case("config.coerce.022", "config.coerce.022", files=app(
    'hapi.fhir.search_prefetch_thresholds: "13, 503 ,-1"\nhapi.fhir.allowed_bundle_types: "collection, transaction-response"\n'))
case("config.coerce.023", "config.coerce.023", files=app("hapi.fhir.supported_resource_types: [Patient, 1.10, yes, ~]\n"))
case("config.coerce.024", "config.coerce.024",
     files=app("hapi.fhir.implementationguides.x.additional_resource_folders: [ex1, ex1]\n"))
case("config.coerce.025", "config.coerce.025",
     files=app("hapi.fhir.cors.allowed_origin: []\nhapi.fhir.supported_resource_types:\n"))
case("config.coerce.025-b", "config.coerce.025", files=app("hapi.fhir.cors.allowed_origin:\n"))
case("config.coerce.025-c", "config.coerce.025", files=app(
    "hapi.fhir.cors.allowed_headers:\nhapi.fhir.cors.exposed_headers: []\nhapi.fhir.cors.allowed_methods: ''\n"))
case("config.coerce.026", "config.coerce.026", files=app("hapi.fhir.fhir_version: 6\nhapi.fhir.binary_storage_mode: 1\n"))
case("config.coerce.026-b", "config.coerce.026", files=app('hapi.fhir.client_id_strategy: "1"\n'))
case("config.coerce.027", "config.coerce.027", files=app("hapi.fhir.binary_storage_mode: 7\n"))

# ==========================================================================================
# config.collection, config.object
# ==========================================================================================
case("config.collection.001", "config.collection.001", files=app("hapi.fhir.logical_urls[0]: http://x/*\n"))
case("config.collection.002", "config.collection.002", files=app("hapi.fhir.supported_resource_types[1]: Patient\n"))
case("config.collection.003", "config.collection.003", files=app("hapi.fhir.tester.other.name: Other\n"))
case("config.collection.004", "config.collection.004", files=app(
    "hapi.fhir.implementationguides:\n  ips_1_0_0:\n    name: ips\n  Swiss:\n    name: swiss\n"
    "hapi.fhir.cr.cql.namespaces:\n  Mixed_Key: http://m\n"))
case("config.collection.005", "config.collection.005", files=app(
    "hapi.fhir.cr.cql.namespaces:\n  hl7.fhir.uv.cql: http://hl7.org/fhir/uv/cql\n  \"[hl7.fhir.us.cql]\": http://hl7.org/fhir/us/cql\n"))
case("config.collection.006", "config.collection.006", files=app(
    "hapi.fhir.custom_interceptor_classes: a.B\nhapi.fhir.custom_provider_classes: c.D\nhapi.fhir.local_base_urls: http://l\n"
    "hapi.fhir.auto_version_reference_at_paths: \"Device.patient, Observation.subject\"\n"))
case("config.object.001", ["config.object.001", "config.gate.014"], files=app("hapi.fhir.partitioning: {}\nhapi.fhir.subscription.email: {}\n"))
case("config.object.001-b", ["config.object.001", "config.gate.014"], files=app("hapi.fhir.partitioning:\n  default_partition_id:\n"))
case("config.object.002", "config.object.002", files=app("hapi.fhir.subscription.email.username:\n"))
case("config.object.003", "config.object.003", files=app("hapi.fhir.partitioning:\n"))
case("config.object.004", "config.object.004", files=app("hapi.fhir.cors: true\n"))
case("config.object.005", "config.object.005", args=[*NO_FILES, *R4])

# ==========================================================================================
# config.unknown
# ==========================================================================================
case("config.unknown.001", "config.unknown.001",
     files=app("hapi.fhir.no_such_key: 1\nhapi.fhir.cors.no_such: x\nhapi.fhir.default_page_size: 3\n"))
case("config.unknown.002", "config.unknown.002", files=app(
    "hapi.fhir.search-coord-core-pool-size: abc\nhapi.fhir.search-coord-max-pool-size: abc\nhapi.fhir.search-coord-queue-capacity: abc\n"))
case("config.unknown.003", "config.unknown.003", files=app(
    "hapi.fhir.database_partition_mode_enabled: true\nhapi.fhir.patient_id_partitioning_mode: true\n"
    "hapi.fhir.request_tenant_partitioning_mode: false\nhapi.fhir.additionalResourceFolders: [example]\n"))
case("config.unknown.003-b", "config.unknown.003", files=app(
    "hapi.fhir.partitioning.database_partition_mode_enabled: true\nhapi.fhir.partitioning.patient_id_partitioning_mode: true\n"
    "hapi.fhir.partitioning.request_tenant_partitioning_mode: false\n"))
case("config.unknown.004", "config.unknown.004", files=app(
    "spring.ai.mcp.server.enabled: false\nserver.port: not-a-number\nmanagement.endpoints.web.exposure.include: abc\n"
    "spring.main.banner-mode: off\n"))
case("config.unknown.005", "config.unknown.005", files=app("hapi.fhir.cr.cql.runtime.enable_validation: true\n"))
case("config.unknown.005-b", "config.unknown.005", files=app("hapi.fhir.cr.cql.runtime.enable_validation: false\n"))
case("config.unknown.006", ["config.unknown.006", "config.gate.019"],
     files=app("hapi.fhir.remote_terminology_services_map.a.url: http://x\n"))
case("config.unknown.006-b", ["config.unknown.006", "config.gate.015"], files=app("hapi.fhir.remote_terminology_service.a.url: http://x\n"))
case("config.unknown.007", "config.unknown.007", files=app("hapi.fhir.bulk_export_enabled: true\n"))
case("config.unknown.008", "config.unknown.008", files=app("hapi.fhir.cr.cql.data.retrieve_settings.profile_mode: ENFORCED\n"))
case("config.unknown.008-b", "config.unknown.008", files=app("hapi.fhir.cr.cql.retrieve_settings.profile_mode: OFF\n"))
case("config.unknown.008-c", "config.unknown.008",
     files=app("hapi.fhir.cr.cql.terminology.terminology_settings.code_lookup_mode: AUTO\n"))

# ==========================================================================================
# config.error
# ==========================================================================================
case("config.error.002", ["config.error.002", "config.error.005", "config.error.008", "config.error.001"],
     files={"config/application.yaml": 'hapi:\n  fhir:\n    graphql_enabled: "Y"\n'})
for suffix, key in [("", "graphqlEnabled"), ("-b", "GRAPHQL_ENABLED"), ("-c", "graphql-enabled")]:
    case(f"config.error.003{suffix}", "config.error.003", files=app(f'hapi:\n  fhir:\n    {key}: "Y"\n'))
case("config.error.004", "config.error.004", env=env(HAPI_FHIR_DEFAULT_PAGE_SIZE="abc"))
case("config.error.004-b", "config.error.004", args=["--hapi.fhir.default_page_size=abc"])
case("config.error.004-c", "config.error.004", env=env(SPRING_APPLICATION_JSON='{"hapi":{"fhir":{"default_page_size":"abc"}}}'))
case("config.error.006", "config.error.006", files=app('hapi.fhir.default_page_size: abc\nhapi.fhir.graphql_enabled: "Y"\n'))
case("config.error.007", ["config.error.007", "config.error.008"], args=["--=x"])
case("config.error.009", ["config.error.009", "config.error.008"], env=env(SPRING_PROFILES_ACTIVE="cds"),
     files=app("hapi.fhir.default_page_size: abc\n"))
case("config.error.010", ["config.error.010", "config.key.012"],
     files=app("hapi.fhir.implementationguides.x.package_contents: abc\n"))

# config.error.008, owed by tasks.md task 2 (review.md, fifth review): a binding failure in
# each of the other properties beans, which the record did not have.
# CrProperties (prefix hapi.fhir.cr): a gate key, and a key no gate reads.
case("config.error.008-cr", ["config.error.008", "config.error.013"], files=app("hapi.fhir.cr.enabled: maybe\n"))
case("config.error.008-cr-b", "config.error.008",
     files=app("hapi.fhir.cr.terminology_server_client_settings.max_retry_count: abc\n"))
# CareGapsProperties (prefix hapi.fhir.cr.caregaps) has String members only: a circular
# placeholder (config.placeholder.007's failure) and a scalar for the bean itself.
case("config.error.008-caregaps", "config.error.008",
     files=app("hapi.fhir.cr.caregaps.reporter: ${hapi.fhir.cr.caregaps.reporter}\n"))
case("config.error.008-caregaps-b", "config.error.008", files=app("hapi.fhir.cr.caregaps: abc\n"))
# CqlCompilerProperties (prefix hapi.fhir.cr.cql.compiler): a boolean and an enum.
case("config.error.008-compiler", "config.error.008", files=app("hapi.fhir.cr.cql.compiler.verify_only: maybe\n"))
case("config.error.008-compiler-b", "config.error.008",
     files=app("hapi.fhir.cr.cql.compiler.error_severity_level: Bogus\n"))
# CdsHooksProperties (prefix hapi.fhir.cdshooks): the gate key, and the String member.
case("config.error.008-cdshooks", ["config.error.008", "config.error.013"], files=app("hapi.fhir.cdshooks.enabled: maybe\n"))
case("config.error.008-cdshooks-b", "config.error.008",
     files=app("hapi.fhir.cdshooks.client_id_header_name: ${hapi.fhir.cdshooks.client_id_header_name}\n"))
# Which failure surfaces first when one configuration has several (config.error.008's table).
BIND = "hapi.fhir.default_page_size: abc\n"          # AppProperties binding
ES = "spring.elasticsearch.connection-timeout: abc\n"  # ElasticsearchProperties binding
STRICT = "hapi.fhir.app_content_path: ${nope}\n"     # strict placeholder in a gate read
CQL = "hapi.fhir.cr.cql.runtime.enable_validation: true\n"  # the CqlProperties bean (config.unknown.005)
CDS = "hapi.fhir.cdshooks.enabled: maybe\n"          # CdsHooksProperties binding
NOVERSION = ["--spring.config.location=file:./x.yaml"]  # no hapi.fhir.fhir_version (config.gate.005)
case("config.error.008-order-noversion-bind", "config.error.008", args=NOVERSION, files={"x.yaml": BIND})
case("config.error.008-order-noversion-es", "config.error.008", args=NOVERSION, files={"x.yaml": ES})
case("config.error.008-order-noversion-strict", "config.error.008", args=NOVERSION, files={"x.yaml": STRICT})
case("config.error.008-order-noversion-cql", "config.error.008", args=NOVERSION, files={"x.yaml": CQL})
case("config.error.008-order-bind-es", "config.error.008", files=app(BIND + ES))
case("config.error.008-order-es-bind", "config.error.008", files=app(ES + BIND))
case("config.error.008-order-bind-strict", "config.error.008", files=app(BIND + STRICT))
case("config.error.008-order-es-strict", "config.error.008", files=app(ES + STRICT))
case("config.error.008-order-bind-cql", "config.error.008", files=app(BIND + CQL))
case("config.error.008-order-es-cql", "config.error.008", files=app(ES + CQL))
case("config.error.008-order-strict-cql", "config.error.008", files=app(STRICT + CQL))
case("config.error.008-order-bind-cds", "config.error.008", files=app(BIND + CDS))
case("config.error.008-order-es-cds", "config.error.008", files=app(ES + CDS))

# ==========================================================================================
# config.read
# ==========================================================================================
case("config.read.001", "config.read.001")
case("config.read.002", "config.read.002", files=app("hapi:\n  fhir:\n    mdm-enabled: true\n    IPS_ENABLED: \"true\"\n"))
case("config.read.003", "config.read.003", files=app("hapi.fhir.cr.Enabled: true\nhapi.fhir.CdsHooks.enabled: true\n"))
case("config.read.003-b", "config.read.003", files=app("hapi:\n  fhir:\n    customBeanPackages: a.b\n"))
case("config.read.004", "config.read.004", env=env(HAPI_FHIR_MDM_ENABLED="true"))
case("config.read.004-b", "config.read.004", env=env(HAPI_FHIR_IPSENABLED="true"))
case("config.read.004-c", "config.read.004", env=env(HAPI_FHIR_IPS_ENABLED="true"))
case("config.read.004-d", "config.read.004", env=[("hapi_fhir_ips_enabled", "true")])
case("config.read.005", "config.read.005", env=[("hapi.fhir.fhir-version", "R5")])
case("config.read.006", "config.read.006", files=app("hapi.fhir.mdm_enabled: yes\n"))
case("config.read.006-b", "config.read.006", files=app("hapi.fhir.mdm_enabled: ~\n"))
case("config.read.008", ["config.read.008", "config.gate.021"], env=env(SCHEDULING_DISABLED="true"))
case("config.read.008-b", ["config.read.008", "config.gate.021"], files=app("scheduling_disabled: TRUE\n"))
case("config.read.008-c", ["config.read.008", "config.gate.021"], files=app("scheduling_disabled: yes\n"))
case("config.read.008-d", ["config.read.008", "config.gate.021"], files=app('scheduling_disabled: "TRUE"\n'))
case("config.read.008-e", ["config.read.008", "config.gate.021"], files=app("scheduling-disabled: true\n"))

# ==========================================================================================
# config.gate
# ==========================================================================================
case("config.gate.001", "config.gate.001")
for i, v in enumerate(["R4", "r4", "R4B", "R5", "DSTU2", "DSTU3", "Dstu3", "4.0", "4.0.1"]):
    case(f"config.gate.002{'-' + 'abcdefghi'[i] if i else ''}", "config.gate.002", files=app(f'hapi.fhir.fhir_version: "{v}"\n'))
case("config.gate.004", "config.gate.004", files=app("hapi.fhir.fhir_version: r-4\n"))
case("config.gate.004-b", "config.gate.004", files=app("hapi.fhir.fhir_version: DSTU2_HL7ORG\n"))
case("config.gate.005", ["config.gate.005", "config.error.008"], args=["--spring.config.location=file:./x.yaml"],
     files={"x.yaml": "x: 1\n"})
for i, v in enumerate(['"true"', '"TRUE"', '"yes"', '"1"']):
    case(f"config.gate.006{'-' + 'abcd'[i] if i else ''}", "config.gate.006", files=app(f"hapi.fhir.cr.enabled: {v}\n"))
case("config.gate.006-e", "config.gate.006", args=[*NO_FILES, *R4])
case("config.gate.006-f", "config.gate.006", env=env(HAPI_FHIR_CR_ENABLED="yes"))
case("config.gate.006-g", "config.gate.006", files={"application.properties": "hapi.fhir.cr.enabled=yes\n"})
case("config.gate.006-h", "config.gate.006", files=app('hapi.fhir.cdshooks.enabled: "TRUE"\n'))
case("config.gate.006-i", "config.gate.006", files=app('hapi.fhir.cdshooks.enabled: "yes"\n'))
for i, v in enumerate(['"true"', '"no"', '"0"', '""', '"FALSE"']):
    case(f"config.gate.007{'-' + 'abcde'[i] if i else ''}", "config.gate.007", files=app(f"hapi.fhir.mdm_enabled: {v}\n"))
case("config.gate.007-f", "config.gate.007", args=[*NO_FILES, *R4])
G8 = "hapi.fhir.ips_enabled: \"{v}\"\nhapi.fhir.ig_runtime_upload_enabled: \"{v}\"\nhapi.fhir.enable_repository_validating_interceptor: \"{v}\"\n"
case("config.gate.008", "config.gate.008", files=app(G8.format(v="TRUE")))
case("config.gate.008-b", "config.gate.008", files=app(G8.format(v="yes")))
case("config.gate.009", "config.gate.009")
for i, v in enumerate(["DATABASE", "filesystem", "file-system"]):
    case(f"config.gate.009-{'bcd'[i]}", "config.gate.009", files=app(f'hapi.fhir.binary_storage_mode: "{v}"\n'))
for i, v in enumerate(['"./custom"', '""', '"false"']):
    case(f"config.gate.010{'-' + 'abc'[i] if i else ''}", "config.gate.010",
         files=app(f"hapi.fhir.custom_content_path: {v}\nhapi.fhir.app_content_path: {v}\n"))
case("config.gate.010-d", "config.gate.010")
case("config.gate.011", "config.gate.011", files=app("spring.ai.mcp.server.enabled: false\n"))
case("config.gate.011-b", "config.gate.011", files=app('hapi.fhir.cdshooks.enabled: "TRUE"\n'))
case("config.gate.012", "config.gate.012", args=[*NO_FILES, *R4, "--hapi.fhir.CORS.allow_credentials=true"])
case("config.gate.012-b", "config.gate.012", args=["--spring.config.location=file:./x.yaml"],
     files={"x.yaml": "hapi.fhir.fhir_version: R4\n"})
case("config.gate.013", "config.gate.013", files=app("hapi.fhir.implementationguides: {}\n"))
case("config.gate.013-b", "config.gate.013", files=app("hapi.fhir.implementationguides.x.name: x\n"))
case("config.gate.014", "config.gate.014", files=app("hapi.fhir.partitioning.allow_references_across_partitions: true\n"))
case("config.gate.015", "config.gate.015", files=app("hapi.fhir.remote_terminology_service: {}\n"))
case("config.gate.016", "config.gate.016", args=["--spring.config.location=file:./x.yaml"],
     files={"x.yaml": "hapi.fhir.fhir_version: R4\nhapi.fhir.testerx: 1\n"})
case("config.gate.016-b", "config.gate.016", args=["--spring.config.location=file:./x.yaml"],
     files={"x.yaml": "hapi.fhir.fhir_version: R4\n"}, env=env(HAPI_FHIR_TESTER_HOME_NAME="x"))
case("config.gate.017", "config.gate.017", files=app("hapi.fhir.cdshooks.enabled: true\n"))
case("config.gate.018", "config.gate.018", env=env(SPRING_PROFILES_ACTIVE="p"),
     files={"application-p.yaml": "hapi.fhir.mdm_enabled: true\n"})
case("config.gate.018-b", "config.gate.018", env=env(SPRING_CONFIG_IMPORT="x.yaml"), files={"x.yaml": "hapi.fhir.mdm_enabled: true\n"})
case("config.gate.018-c", "config.gate.018", env=env(HAPI_FHIR_MDM_ENABLED="true"))
case("config.gate.018-d", "config.gate.018", args=["--hapi.fhir.mdm_enabled=true"])
case("config.gate.020", "config.gate.020", env=[("spring.elasticsearch.uris", "http://x")])
case("config.gate.020-b", "config.gate.020", env=[("spring.elasticsearch.connection-timeout", "5s")])
case("config.gate.020-c", "config.gate.020", files=app("spring.elasticsearch.restclient.sniffer.interval: 10s\n"))
case("config.gate.020-d", "config.gate.020", files=app("spring.elasticsearch.uris: []\n"))
case("config.gate.020-e", "config.gate.020", env=[("spring.elasticsearch.foo", "x")])
case("config.gate.021", "config.gate.021", env=env(SCHEDULING_DISABLED="TRUE"))
case("config.gate.022", "config.gate.022", env=env(JAVA_TOOL_OPTIONS="-Dhapi.fhir.testerx=1"),
     args=["--spring.config.location=file:./x.yaml"], files={"x.yaml": "hapi.fhir.fhir_version: R4\n"})
case("config.gate.023", "config.gate.023", files=app("hapi.fhir.cr.enabled: yes\n"))
DUR = "spring.elasticsearch.connection-timeout: {}\nspring.elasticsearch.socket-timeout: {}\n" \
      "spring.elasticsearch.restclient.sniffer.interval: {}\nspring.elasticsearch.restclient.sniffer.delay-after-failure: {}\n"
case("config.gate.024", "config.gate.024", files=app(DUR.format("PT5S", "pt5s", "10", "-5s")))
case("config.gate.024-b", "config.gate.024", files=app(DUR.format("5S", "3d", "500ms", "7us")))
case("config.gate.024-c", "config.gate.024", files=app(DUR.format("9ns", "1m", "2h", "5m")))
case("config.gate.024-d", "config.gate.024", files=app(
    "spring.elasticsearch.uris: http://a, http://b\nspring.elasticsearch.username: u\nspring.elasticsearch.password: p\n"
    "spring.elasticsearch.socket-keep-alive: true\nspring.elasticsearch.path-prefix: /es\n"
    "spring.elasticsearch.restclient.ssl.bundle: b\n"))
for i, v in enumerate(['"5 s"', "1.5s", "abc"]):
    case(f"config.gate.024-{'efg'[i]}", "config.gate.024", files=app(f"spring.elasticsearch.connection-timeout: {v}\n"))
case("config.gate.024-h", "config.gate.024", files=app("spring.elasticsearch.socket-keep-alive: maybe\n"))
case("config.gate.024-i", "config.gate.024", files=app("spring:\n  elasticsearch:\n"))
case("config.gate.024-j", "config.gate.024", env=[("spring.elasticsearch.connection-timeout", "abc")])

# ==========================================================================================
# config.key
# ==========================================================================================
case("config.key.001", ["config.key.001", "config.key.003"], args=NO_FILES,
     note="exactly as the scenario states it: no source sets the version")
case("config.key.001-v", ["config.key.001", "config.key.003"], args=[*NO_FILES, *R4])
case("config.key.002", "config.key.002", args=["--spring.config.location=file:./x.yaml"], files={"x.yaml": (
    "hapi.fhir.fhir_version: R4\n"
    "hapi.fhir.cors.allow_credentials: false\n"
    "hapi.fhir.partitioning.allow_references_across_partitions: false\n"
    "hapi.fhir.elasticsearch.index_prefix: ''\n"
    "hapi.fhir.subscription.email.host: h\n"
    "hapi.fhir.tester.t.name: t\n"
    "hapi.fhir.remote_terminology_service.r.url: u\n")})
case("config.key.004", "config.key.004")
case("config.key.008", "config.key.008", files=app("hapi.fhir.reuse_cached_search_results_millis: 0\n"))
case("config.key.008-b", "config.key.008", files=app("hapi.fhir.reuse_cached_search_results_millis: 1\n"))
case("config.key.009", ["config.key.009", "config.gate.013"], files=app("hapi.fhir.implementationguides.x.name: x\n"))
case("config.key.009-b", "config.key.009", files=app(
    "hapi.fhir.implementationguides.x:\n  name: x\n  installResourceTypes: CodeSystem, ValueSet\n  fetch_dependencies: yes\n"
    "  reloadExisting: false\n"))
case("config.key.010", "config.key.010", files=app(
    "hapi.fhir.cr_enabled: true\nhapi.fhir.install_additional_resources_from_ig_folders: [f]\n"
    "hapi.fhir.subscription.email.auth: true\nhapi.fhir.subscription.email.quitWait: true\n"
    "hapi.fhir.subscription.email.startTlsRequired: true\nhapi.fhir.cr.cql.compiler.translator_format: XML\n"
    "hapi.fhir.cr.cql.use_embedded_libraries: false\n"))
case("config.key.012", "config.key.012", files=app('hapi.fhir.implementationguides.x.packageContents: "65,66"\n'))
case("config.key.012-b", "config.key.012", files=app("hapi.fhir.implementationguides.x.packageContents: QUI=\n"))

# ==========================================================================================
# config.oracle
# ==========================================================================================
case("config.oracle.001", ["config.oracle.001", "config.oracle.002"],
     note="the baseline case; its System.getProperties() is the record's system_properties (design.md section 3.6)")


# ==========================================================================================
# all-keys (config.key.005 - .007)
# ==========================================================================================

def keys_md_defaults() -> dict[str, str]:
    """Path -> class default (JSON text) from keys.md sections 1 and 2."""
    text = (CHANGE / "keys.md").read_text(encoding="utf-8")
    out = {}
    section = text.split("## 1.")[1].split("## 3.")[0]
    for m in re.finditer(r"^\| `([^`]+)` \| `([^`]*)` \|$", section, re.M):
        out[m.group(1)] = m.group(2)
    return out


def schema() -> dict[str, tuple[str, bool, list[str]]]:
    out = {}
    for line in (HERE / "schema.tsv").read_text(encoding="utf-8").splitlines():
        path, typ, setter, consts = (line.split("\t") + [""])[:4]
        out[path] = (typ, setter == "setter", consts.strip("[]").split(", ") if consts else [])
    return out


SPELLINGS = {
    # the packaged file's or the starter documentation's spelling, where it is not snake case
    "hapi.fhir.uplifted-refchains-enabled": "hapi.fhir.upliftedRefchains_enabled",
    "hapi.fhir.user-request-retry-version-conflicts-interceptor-enabled": "hapi.fhir.userRequestRetryVersionConflictsInterceptorEnabled",
    "hapi.fhir.cdshooks.client-id-header-name": "hapi.fhir.cdshooks.clientIdHeaderName",
    "hapi.fhir.cors.allow-credentials": "hapi.fhir.cors.allow_Credentials",
    "hapi.fhir.cr.cql.data.profile-mode": "hapi.fhir.cr.cql.data.profileMode",
    "hapi.fhir.cr.cql.data.search-parameter-mode": "hapi.fhir.cr.cql.data.searchParameterMode",
    "hapi.fhir.cr.cql.terminology.code-lookup-mode": "hapi.fhir.cr.cql.terminology.codeLookupMode",
    "hapi.fhir.cr.cql.terminology.valueset-pre-expansion-mode": "hapi.fhir.cr.cql.terminology.valueset_preexpansion_mode",
    "hapi.fhir.subscription.email.quit-wait": "hapi.fhir.subscription.email.quitWait",
    "hapi.fhir.subscription.email.start-tls-enable": "hapi.fhir.subscription.email.startTlsEnable",
    "hapi.fhir.subscription.email.start-tls-required": "hapi.fhir.subscription.email.startTlsRequired",
    "hapi.fhir.remote-terminology-service": "hapi.fhir.remote_terminology_service",
    "hapi.fhir.implementation-guides": "hapi.fhir.implementationguides",
}
NOT_SET = {
    # bound only to its current value: any other value fails to start (config.unknown.005)
    "hapi.fhir.cr.cql.runtime.enable-validation": "false",
}
MAP_DEFAULTS = {
    # class defaults of map-entry members (config.key.002, config.key.009), for picking a non-default value
    "hapi.fhir.tester.<key>.refuse-to-fetch-third-party-urls": "true",
    "hapi.fhir.tester.<key>.fhir-version": '"R4"',
    "hapi.fhir.implementation-guides.<key>.fetch-dependencies": "false",
    "hapi.fhir.implementation-guides.<key>.reload-existing": "true",
    "hapi.fhir.implementation-guides.<key>.dry-run": "false",
    "hapi.fhir.implementation-guides.<key>.overwrite-content-not-present-code-systems": "false",
    "hapi.fhir.implementation-guides.<key>.version-policy": '"MULTI_VERSION"',
}
SKIP = {"hapi.fhir.remote-terminology-services-map"}  # getter of remote_terminology_service, set through it


def snake(path: str) -> str:
    if path in SPELLINGS:
        return SPELLINGS[path]
    for k, v in SPELLINGS.items():
        if path.startswith(k + "."):
            return v + "." + snake_tail(path[len(k) + 1:])
    head, _, tail = path.partition("hapi.fhir.")
    return "hapi.fhir." + snake_tail(tail)


def snake_tail(t: str) -> str:
    return t.replace("-", "_")


def nondefault(path: str, typ: str, consts: list[str], default: str | None):
    """A YAML scalar or list text, and the env text, for a non-default value."""
    name = path.rsplit(".", 1)[1]
    if typ in ("boolean", "java.lang.Boolean"):
        v = "false" if default == "true" else "true"
        return v, v
    if typ in ("int", "java.lang.Integer", "long", "java.lang.Long"):
        if default in (None, "null"):
            v = "7"
        else:
            n = int(default)
            v = str(n - 1 if n >= 2**31 - 1 else n + 1)
        return v, v
    if typ == "java.lang.String":
        v = f"v-{name}"
        return v, v
    if consts:
        d = (default or "").strip('"')
        if typ.startswith("java.util.List") or typ.startswith("java.util.Set"):
            pick = [c for c in consts if c != "NULL"][:2]
            return "[" + ", ".join(pick) + "]", ",".join(pick)
        pick = next(c for c in reversed(consts) if c != d)
        return pick, pick
    if typ == "java.util.List<java.lang.Integer>":
        return "[5, 6]", "5,6"
    if typ.startswith("java.util.List<java.lang.String>") or typ.startswith("java.util.Set<java.lang.String>"):
        return f"[{name}-b, {name}-a]", f"{name}-b,{name}-a"
    if typ == "byte[]":
        return '"65,66"', "65,66"
    raise SystemExit(f"all-keys: no non-default value rule for {path} ({typ})")


def all_keys():
    defaults = keys_md_defaults()
    sch = schema()
    rows: list[tuple[str, str, str]] = []  # canonical path, yaml text, env text
    containers = ("java.util.Map", "ca.uhn.", "org.opencds.")
    for path, (typ, setter, consts) in sorted(sch.items()):
        if any(path == k or path.startswith(k + ".") for k in SKIP) or ".retrieve-settings" in path:
            continue
        if any(typ.startswith(c) for c in containers) and not consts:
            continue  # an object or map: its members are listed separately
        concrete = path.replace(".<key>", ".alpha")
        if path in NOT_SET:
            rows.append((concrete, NOT_SET[path], NOT_SET[path]))
            continue
        y, e = nondefault(path, typ, consts, defaults.get(path, MAP_DEFAULTS.get(path)))
        rows.append((concrete, y, e))
    # string maps, and the keys.md section 6 entries a schema walk does not reach
    rows.append(("hapi.fhir.cr.cql.namespaces.alpha", "http://alpha", "http://alpha"))
    rows.append(("hapi.fhir.remote-terminology-service.alpha.system", "http://sys", "http://sys"))
    rows.append(("hapi.fhir.remote-terminology-service.alpha.url", "http://url", "http://url"))
    # the CareGapsProperties prefix (the same keys as cr.care-gaps)
    # ElasticsearchProperties (keys.md section 6), bound by the elasticsearch gate
    es = [("spring.elasticsearch.uris", "[http://es1, http://es2]", "http://es1,http://es2"),
          ("spring.elasticsearch.username", "u", "u"), ("spring.elasticsearch.password", "p", "p"),
          ("spring.elasticsearch.connection-timeout", "2s", "2s"), ("spring.elasticsearch.socket-timeout", "31s", "31s"),
          ("spring.elasticsearch.socket-keep-alive", "true", "true"), ("spring.elasticsearch.path-prefix", "/es", "/es"),
          ("spring.elasticsearch.restclient.sniffer.interval", "6m", "6m"),
          ("spring.elasticsearch.restclient.sniffer.delay-after-failure", "2m", "2m"),
          ("spring.elasticsearch.restclient.ssl.bundle", "b", "b")]
    # every keys.md section 1/2 path must be set by some row (a key added there cannot be missed)
    have = {r[0] for r in rows}
    for p in defaults:
        if p in ("hapi.fhir.cors", "hapi.fhir.partitioning", "hapi.fhir.elasticsearch", "hapi.fhir.subscription.email",
                 "hapi.fhir.tester", "hapi.fhir.implementation-guides", "hapi.fhir.remote-terminology-service",
                 "hapi.fhir.cr.cql.namespaces"):
            if not any(h.startswith(p + ".") for h in have):
                raise SystemExit(f"all-keys: nothing set beneath {p}")
            continue
        if p.startswith("hapi.fhir.cr.caregaps."):
            continue  # same keys as hapi.fhir.cr.care-gaps.*
        if p not in have:
            raise SystemExit(f"all-keys: keys.md path {p} is not set")
    yaml_lines, kebab_lines, env_lines = [], [], []
    for path, y, e in rows + es:
        key = snake(path) if path.startswith("hapi.") else path
        yaml_lines.append(f"{yaml_key(key)}: {yaml_value(y)}")
        kebab_lines.append(f"{yaml_key(path)}: {yaml_value(y)}")
        env_lines.append(env_line(path, e))
    return "\n".join(yaml_lines) + "\n", "\n".join(kebab_lines) + "\n", env_lines


def yaml_key(k: str) -> str:
    return k


def yaml_value(v: str) -> str:
    if v.startswith("[") or v.startswith('"'):
        return v
    if v.startswith("v-") or v.startswith("http") or v.startswith("/") or v[0].isalpha() or v[0].isdigit() or v[0] == "-":
        return v
    return f'"{v}"'


def env_line(path: str, value: str) -> tuple[str, str]:
    # The upper-case form where config.env.011 allows it (map keys of lower-case letters only).
    if "namespaces" in path:
        return (path, value)  # a string map entry: the dotted form keeps the key whole
    return (path.upper().replace("-", "").replace(".", "_"), value)


def generate_all_keys():
    y, k, e = all_keys()
    case("all-keys.yaml", "config.key.005", files={"application.yaml": y})
    case("all-keys-kebab.yaml", "config.key.007", files={"application.yaml": k})
    case("all-keys.env", "config.key.006", env=e)


# ==========================================================================================
# Phase E (tasks.md task 27; task 32's config.read.009 and .010): the behaviour specified after
# implementation (revision of 2026-12-16). One block per scenario, variants suffixed -b, -c, ...
# A file name may hold %3A for ':' (config.source.035): NTFS cannot hold the name, so run.py and
# tests/common/mod.rs decode it when they copy the case's files.
# ==========================================================================================

# config.dump.007 (DEV-0035): logging settings. Each case names its base, the same configuration
# without the logging settings, in its note; the test compares Frevo's output with the base's.
case("config.dump.007", "config.dump.007", args=["--spring.config.location=file:./x.yaml"],
     files={"x.yaml": "x: 1\nlogging.level.root: off\n"}, deviation="DEV-0035", note="base config.gate.005")
case("config.dump.007-b", "config.dump.007",
     files=app("hapi.fhir.default_page_size: abc\nlogging.pattern.console: \"%m%n\"\n"),
     deviation="DEV-0035", note="base config.dump.006")
case("config.dump.007-c", "config.dump.007", files=app("hapi.fhir.default_page_size: abc\n"), args=["--debug"],
     deviation="DEV-0035", note="base config.dump.006")
case("config.dump.007-d", "config.dump.007", files=app("hapi.fhir.default_page_size: abc\ndebug: true\n"),
     deviation="DEV-0035", note="base config.dump.006")
case("config.dump.007-e", "config.dump.007", files=app("hapi.fhir.default_page_size: abc\n"),
     env=env(JAVA_TOOL_OPTIONS="-DCONSOLE_LOG_PATTERN=%m%n -DLOG_LEVEL_PATTERN=%p"),
     deviation="DEV-0035", note="base config.dump.006")
case("config.dump.007-f", "config.dump.007", files=app("logging.level.root: bogus\n"),
     deviation="DEV-0035", note="base config.source.002")
case("config.dump.007-g", "config.dump.007", files=app("logging.config: classpath:nope.xml\n"),
     deviation="DEV-0035", note="base config.source.002")
case("config.dump.007-h", "config.dump.007", files=app(
    "hapi.fhir.default_page_size: abc\n"
    "logging.threshold.console: \"OFF\"\n"
    "logging.charset.console: US-ASCII\n"
    "logging.pattern.level: \"%p %p\"\n"
    "logging.pattern.dateformat: \"HH:mm\"\n"
    "logging.pattern.correlation: \"[c] \"\n"
    "logging.level.ca.uhn: debug\n"), deviation="DEV-0035", note="base config.dump.006")

# config.source.031 (DEV-0034): URL locations other than file: and classpath:.
for suffix, loc in [("", "http://host/a.yaml"), ("-b", "optional:http://host/a.yaml"), ("-c", "https://host/a.yaml"),
                    ("-d", "jar:file:/app/x.jar!/a.yaml"), ("-e", "ftp://host/a.yaml"),
                    ("-f", "nested:/app/x.jar/!a.yaml")]:
    case(f"config.source.031{suffix}", "config.source.031", args=[f"--spring.config.import={loc}"], deviation="DEV-0034")

# config.source.032: env: locations.
case("config.source.032", "config.source.032", env=env(SPRING_CONFIG_IMPORT="env:EXTRA", EXTRA="hapi.fhir.default_page_size=5"))
case("config.source.032-b", "config.source.032",
     env=env(SPRING_CONFIG_IMPORT="env:EXTRA[.yaml]", EXTRA="hapi.fhir.default_page_size: 6"))
case("config.source.032-c", "config.source.032", env=env(SPRING_CONFIG_IMPORT="env:EXTRA"))
case("config.source.032-d", "config.source.032", env=env(SPRING_CONFIG_IMPORT="optional:env:EXTRA"))
case("config.source.032-e", "config.source.032", env=env(SPRING_CONFIG_IMPORT="env:EXTRA[.txt]", EXTRA="x=1"))

# config.source.033: spring.config.on-not-found.
case("config.source.033", "config.source.033", args=["--spring.config.on-not-found=ignore", "--spring.config.import=nope.yaml"])
case("config.source.033-b", "config.source.033",
     args=["--spring.config.on-not-found=IGNORE", "--spring.config.additional-location=file:./nope/"])
case("config.source.033-c", "config.source.033", args=["--spring.config.on-not-found=Ignore"],
     files={"config/application.yaml": "spring.config.import: missing.yaml\nhapi.fhir.default_page_size: 3\n"})
case("config.source.033-d", "config.source.033", args=["--spring.config.on-not-found=fail", "--spring.config.import=nope.yaml"])
case("config.source.033-e", "config.source.033", args=["--spring.config.on-not-found=maybe"])

# config.source.034: the extension is matched case-insensitively.
case("config.source.034", "config.source.034", env=env(SPRING_CONFIG_IMPORT="x.YAML"),
     files={"x.yaml": "hapi.fhir.default_page_size: 5\n"})
case("config.source.034-b", "config.source.034", env=env(SPRING_CONFIG_IMPORT="conf/fooyaml"),
     files={"conf/fo.yaml": "hapi.fhir.max_page_size: 7\n"})
case("config.source.034-c", "config.source.034", env=env(SPRING_CONFIG_IMPORT="yaml"))

# config.source.035: an unknown scheme is a relative file name (the file is ./foo:bar.yaml).
case("config.source.035", "config.source.035", env=env(SPRING_CONFIG_IMPORT="foo:bar.yaml"),
     files={"foo%3Abar.yaml": "hapi.fhir.max_page_size: 7\n"})

# config.source.036: empty elements of a location list.
case("config.source.036", "config.source.036", args=["--spring.config.location=a.yaml,"],
     files={"a.yaml": "hapi.fhir.fhir_version: R4\n"})
case("config.source.036-b", "config.source.036", files={
    "application.yaml": "spring.config.import: \"a.yaml,\"\n", "a.yaml": "hapi.fhir.max_page_size: 7\n"})
case("config.source.036-c", "config.source.036", args=["--spring.config.location="])

# config.source.037: invalid and empty spring.config.name.
case("config.source.037", "config.source.037", args=["--spring.config.name=a*"])
case("config.source.037-b", "config.source.037", args=["--spring.config.name=", *R4],
     files=app("hapi.fhir.default_page_size: 5\n"))

# config.source.038: wildcard location rules.
case("config.source.038", "config.source.038", args=["--spring.config.additional-location=file:./conf/*/"],
     files={"conf/..x/application.yaml": "hapi.fhir.server_address: dotdot\n",
            "conf/.hidden/application.yaml": "hapi.fhir.max_page_size: 12\n"})
case("config.source.038-b", "config.source.038", args=["--spring.config.additional-location=file:./conf/*/"],
     files={"conf/readme.txt": "no subdirectory\n"})
case("config.source.038-c", "config.source.038", args=["--spring.config.additional-location=classpath*:/conf/"])
case("config.source.038-d", "config.source.038", args=["--spring.config.additional-location=file:./conf/*x/"],
     files={"conf/ax/application.yaml": "hapi.fhir.max_page_size: 12\n"})

# config.source.039: the same resource named twice loads once.
case("config.source.039", "config.source.039",
     args=["--spring.config.location=file:./a.yaml,file:./b.yaml,file:./a.yaml", *R4],
     files={"a.yaml": "hapi.fhir.default_page_size: 1\n", "b.yaml": "hapi.fhir.default_page_size: 2\n"})
case("config.source.039-b", "config.source.039",
     args=["--spring.config.location=classpath:/x.yaml,file:./y.yaml,file:/app/extra-classes/x.yaml", *R4],
     files={"y.yaml": "hapi.fhir.default_page_size: 2\n"},
     root={"app/extra-classes/x.yaml": "hapi.fhir.default_page_size: 9\n"})

# config.source.040: _JAVA_OPTIONS and the option variables' edge cases.
case("config.source.040", "config.source.040", env=env(
    JAVA_TOOL_OPTIONS="-Dhapi.fhir.default_page_size=6", JDK_JAVA_OPTIONS="-Dhapi.fhir.default_page_size=9",
    _JAVA_OPTIONS="-Dhapi.fhir.default_page_size=8"))
case("config.source.040-b", "config.source.040", env=env(JAVA_TOOL_OPTIONS="-Dloader.path=/x -Djava.class.path=/y"),
     files=app('hapi.fhir.server_address: "${loader.path}|${java.class.path}"\n'))
case("config.source.040-c", "config.source.040", env=env(JDK_JAVA_OPTIONS="-Dloader.path=/x -Djava.class.path=/y"),
     files=app('hapi.fhir.server_address: "${loader.path}|${java.class.path}"\n'))
case("config.source.040-d", "config.source.040", env=env(JAVA_TOOL_OPTIONS="", JDK_JAVA_OPTIONS="", _JAVA_OPTIONS=""))
case("config.source.040-e", ["config.source.040", "config.env.016"], env=env(JAVA_TOOL_OPTIONS="-D=v"))
case("config.source.040-f", "config.source.040", env=env(
    JAVA_TOOL_OPTIONS="-Dhapi.fhir.server_address=a\x0b-Dhapi.fhir.custom_content_path=b\x0c-Dhapi.fhir.app_content_path=c"))
case("config.source.040-g", "config.source.040", env=env(JAVA_TOOL_OPTIONS='-Dhapi.fhir.server_address="a'))
case("config.source.040-h", "config.source.040", env=env(_JAVA_OPTIONS='-Dhapi.fhir.server_address="a'))
case("config.source.040-i", "config.source.040",
     env=env(JDK_JAVA_OPTIONS='-Dhapi.fhir.server_address="a', JAVA_TOOL_OPTIONS="-Dhapi.fhir.default_page_size=6"))

# config.source.041 (DEV-0031): .xml files reached through optional and directory locations.
XML5 = ('<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE properties SYSTEM "http://java.sun.com/dtd/properties.dtd">\n'
        '<properties>\n  <entry key="hapi.fhir.default_page_size">5</entry>\n</properties>\n')
case("config.source.041", "config.source.041", files={"application.xml": XML5}, deviation="DEV-0031")
case("config.source.041-b", "config.source.041", files={"config/application.xml": XML5}, deviation="DEV-0031")
case("config.source.041-c", "config.source.041", files={"application-p.xml": XML5}, env=env(SPRING_PROFILES_ACTIVE="p"),
     deviation="DEV-0031")
case("config.source.041-d", "config.source.041", files={"x.xml": XML5}, env=env(SPRING_CONFIG_IMPORT="optional:x.xml"),
     deviation="DEV-0031")
case("config.source.041-e", "config.source.041", files={"conf/application.xml": XML5},
     args=["--spring.config.location=file:./conf/", *R4], deviation="DEV-0031")

# config.yaml.017 (DEV-0038): residual differences from SnakeYAML's scanner.
for suffix, ch in [("", "\u0085"), ("-b", "\u2028"), ("-c", "\u2029")]:
    case(f"config.yaml.017{suffix}", "config.yaml.017", files=app(f"hapi.fhir.server_address: a{ch}b\n"),
         deviation="DEV-0038")
case("config.yaml.017-d", "config.yaml.017",
     files=app("hapi.fhir.supported_resource_types: [" + "Patient, " * 120 + "Observation}\n"), deviation="DEV-0038")

# config.yaml.018: a tab where SnakeYAML looks for the next token.
for suffix, text in [("", "\thapi.fhir.server_address: x\n"),
                     ("-b", "hapi:\n\tfhir:\n\t\tserver_address: x\n"),
                     ("-c", "hapi.fhir.server_address:\tx\n"),
                     ("-d", "hapi.fhir.server_address: 'x'\t\n"),
                     ("-e", "hapi.fhir.supported_resource_types: [\tPatient]\n"),
                     ("-f", "x: {a: 1,\tb: 2}\n"),
                     # accepted, as by SnakeYAML
                     ("-g", "hapi.fhir.server_address: a\tb\t\n"),
                     ("-h", "hapi.fhir.server_address: 'a\tb'\n"),
                     ("-i", "# a\tcomment\nhapi.fhir.default_page_size: 3 #\tc\n"),
                     ("-j", "hapi.fhir.server_address: |\n  a\tb\n")]:
    case(f"config.yaml.018{suffix}", "config.yaml.018", files=app(text))

# config.yaml.019: a comment directly after a quoted scalar.
case("config.yaml.019", "config.yaml.019", files=app("hapi.fhir.server_address: 'a'#c\n"))
case("config.yaml.019-b", "config.yaml.019", files=app('hapi.fhir.server_address: "a"#c\n'))

# config.yaml.020: the escape \/ (and \<TAB>) is refused.
case("config.yaml.020", "config.yaml.020", files=app('hapi.fhir.server_address: "a\\/b"\n'))
case("config.yaml.020-b", "config.yaml.020", files=app('hapi.fhir.server_address: "a\\\tb"\n'))

# config.yaml.021: keys of an inline merge source are origin-tracked.
case("config.yaml.021", "config.yaml.021", files=app("hapi.fhir: {default_page_size: 2, <<: {default_page_size: 1}}\n"))
case("config.yaml.021-b", "config.yaml.021", files=app("hapi.fhir: {<<: {default_page_size: 1}, default_page_size: 2}\n"))
case("config.yaml.021-c", "config.yaml.021",
     files=app("base: &b {default_page_size: 1}\nhapi.fhir: {<<: *b, default_page_size: 2}\n"))
case("config.yaml.021-d", "config.yaml.021",
     files=app("a: &a {max_page_size: 1}\nb: &b {max_page_size: 2}\nhapi.fhir: {<<: [*a, *b]}\n"))
case("config.yaml.021-e", "config.yaml.021", files=app("hapi.fhir: {<<: x}\n"))
case("config.yaml.021-f", "config.yaml.021", files=app("hapi.fhir: {<<: [[1]]}\n"))

# config.yaml.022: a mapping inside a sequence needs text keys.
case("config.yaml.022", "config.yaml.022", files=app("hapi.fhir.supported_resource_types: [{1: a}]\n"))
case("config.yaml.022-b", "config.yaml.022", files=app("hapi.fhir.supported_resource_types: [{true: a}]\n"))
case("config.yaml.022-c", "config.yaml.022", files=app("hapi.fhir.supported_resource_types: [{<<: {a: 1}}]\n"))
case("config.yaml.022-d", "config.yaml.022", files=app("hapi.fhir.supported_resource_types: [{~: a}]\n"))

# config.yaml.023: empty and whitespace-only keys contribute no prefix.
case("config.yaml.023", "config.yaml.023", files=app('"": {hapi.fhir.max_page_size: 3}\n'))
case("config.yaml.023-b", "config.yaml.023", files=app('" ": {hapi.fhir.max_page_size: 3}\n'))

# config.yaml.024: explicit tags.
case("config.yaml.024", ["config.yaml.024", "config.coerce.037"], files=app("hapi.fhir.server_address: !!binary QUJD\n"))
case("config.yaml.024-b", "config.yaml.024", files=app("hapi.fhir.supported_resource_types: !!set {a, b}\n"))
case("config.yaml.024-c", "config.yaml.024",
     files=app("hapi.fhir: !!omap [{default_page_size: 3}, {max_page_size: 4}]\n"))
case("config.yaml.024-d", "config.yaml.024", files=app("x: !!pairs [{a: 1}, {a: 2}]\nhapi.fhir.default_page_size: 3\n"))
case("config.yaml.024-e", ["config.yaml.024", "config.coerce.037"],
     files=app("hapi.fhir.server_address: !!timestamp 2001-12-14t21:59:43.10-05:00\n"))
case("config.yaml.024-f", "config.yaml.024", files=app("hapi.fhir.server_address: !!timestamp nope\n"))
case("config.yaml.024-g", "config.yaml.024", files=app("hapi.fhir.server_address: !foo x\n"))
case("config.yaml.024-h", "config.yaml.024", files=app("hapi.fhir.server_address: !!foo x\n"))
case("config.yaml.024-i", "config.yaml.024", files=app("hapi.fhir.supported_resource_types:\n- ! 010\n- ! '010'\n"))

# config.yaml.025: nesting deeper than 50 fails.
case("config.yaml.025", "config.yaml.025", files=app("[" * 51 + "]" * 51 + "\n"))
case("config.yaml.025-b", "config.yaml.025", files=app("[" * 52 + "]" * 52 + "\n"))
case("config.yaml.025-c", "config.yaml.025", files=app("{a: " * 50 + "1" + "}" * 50 + "\n"))
case("config.yaml.025-d", "config.yaml.025", files=app("{a: " * 51 + "1" + "}" * 51 + "\n"))

# config.properties.008: document separators and comment prefixes.
P8H = "spring.config.activate.on-profile=p\nhapi.fhir.default_page_size=5\n"
case("config.properties.008", "config.properties.008",
     files={"application.properties": P8H + "! c\n#---\nhapi.fhir.max_page_size=7\n"})
case("config.properties.008-b", "config.properties.008",
     files={"application.properties": P8H + "! c\n!---\nhapi.fhir.max_page_size=7\n"})
case("config.properties.008-c", "config.properties.008",
     files={"application.properties": P8H + "  #---\n#----\n#--- x\n#--\nhapi.fhir.max_page_size=7\n"})
case("config.properties.008-d", "config.properties.008",
     files={"application.properties": "spring.config.activate.on-profile=p\n#---\n# c\nhapi.fhir.max_page_size=7\n"})
case("config.properties.008-e", "config.properties.008",
     files={"application.properties": "spring.config.activate.on-profile=p\n#--- \t\nhapi.fhir.max_page_size=7\n"})
case("config.properties.008-f", "config.properties.008",
     files={"application.properties": "spring.config.activate.on-profile=p\n# c\n#---\nhapi.fhir.max_page_size=7\n"})
case("config.properties.008-g", "config.properties.008",
     files={"application.properties": "hapi.fhir.default_page_size=5\n#---\n#---\nhapi.fhir.max_page_size=7\n"})

# config.properties.009: a key ending [] expands to indexed elements.
case("config.properties.009", "config.properties.009",
     files={"application.properties": "hapi.fhir.supported_resource_types[]=Patient, Obs ,a\\,b,,\n"})
case("config.properties.009-b", "config.properties.009",
     files={"application.properties": "hapi.fhir.supported_resource_types[]=\n"})

# config.properties.010: a properties file is read as ISO-8859-1.
case("config.properties.010", "config.properties.010",
     files={"application.properties": "hapi.fhir.server_address=café\n".encode("utf-8")})
case("config.properties.010-b", "config.properties.010",
     files={"application.properties": "hapi.fhir.server_address=café\n".encode("iso-8859-1")})

# config.properties.011: a malformed \u escape.
case("config.properties.011", "config.properties.011",
     files={"application.properties": "hapi.fhir.server_address=\\u00g1\n"})
case("config.properties.011-b", "config.properties.011", files={"application.properties": "a=\\u12\n"})
case("config.properties.011-c", "config.properties.011",
     files={"application.properties": "# \\uxyzw\nhapi.fhir.default_page_size=3\n"})
case("config.properties.011-d", "config.properties.011",
     files={"application.properties": "#  x \\uxyzw\nhapi.fhir.default_page_size=3\n"})

# config.properties.012: origin columns follow Spring's count.
case("config.properties.012", "config.properties.012",
     files={"application.properties": "hapi.fhir.search_prefetch_thresholds[]=12,x\n"})
case("config.properties.012-b", "config.properties.012",
     files={"application.properties": "hapi.fhir.search_prefetch_thresholds[]=\\u0031\\u0032,\\x\n"})
case("config.properties.012-c", ["config.properties.012", "config.coerce.028"],
     files={"application.properties": "hapi.fhir.cr.cql.compiler.verify_only=\n"})
case("config.properties.012-d", "config.properties.012",
     files={"application.properties": "hapi.fhir.cr.cql.compiler.verify_only="})

# config.profile.014: the platform detected or set in spring.main.cloud-platform (DEV-0031 item (3)
# retired by the owner, 2026-12-18: HAPI's result is Frevo's).
K8S_DOC = app("hapi.fhir.max_page_size: 1\n---\nspring.config.activate.on-cloud-platform: kubernetes\n"
              "hapi.fhir.default_page_size: 7\n")
case("config.profile.014-b", "config.profile.014", files=K8S_DOC, args=["--spring.main.cloud-platform=kubernetes"])
case("config.profile.014-c", "config.profile.014", env=env(DYNO="1"),
     files=app("hapi.fhir.max_page_size: 1\n---\nspring.config.activate.on-cloud-platform: heroku\n"
               "hapi.fhir.default_page_size: 7\n"))
case("config.profile.014-d", "config.profile.014",
     files=app("spring.main.cloud-platform: kubernetes\nhapi.fhir.max_page_size: 1\n---\n"
               "spring.config.activate.on-cloud-platform: kubernetes\nhapi.fhir.default_page_size: 7\n"))

# config.profile.019: on-cloud-platform: none.
NONE_BODY = "---\nspring.config.activate.on-cloud-platform: none\nhapi.fhir.default_page_size: 7\n"
NONE_DOC = app("hapi.fhir.max_page_size: 1\n" + NONE_BODY)
K8S = dict(KUBERNETES_SERVICE_HOST="10.0.0.1", KUBERNETES_SERVICE_PORT="443")
WEBSITE = dict(WEBSITE_SITE_NAME="s", WEBSITE_INSTANCE_ID="i", WEBSITE_RESOURCE_GROUP="g", WEBSITE_SKU="k")
for suffix, kw, files, args in [
        ("", {}, NONE_DOC, []),
        ("-b", {}, app("hapi.fhir.max_page_size: 1\n" + NONE_BODY.replace(": none", ": NONE")), []),
        ("-c", dict(VCAP_APPLICATION="{}"), NONE_DOC, []),
        ("-d", dict(VCAP_SERVICES="{}"), NONE_DOC, []),
        ("-e", dict(DYNO="1"), NONE_DOC, []),
        ("-f", dict(HC_LANDSCAPE="x"), NONE_DOC, []),
        ("-g", dict(NOMAD_ALLOC_ID="x"), NONE_DOC, []),
        ("-h", K8S, NONE_DOC, []),
        ("-i", dict(FOO_SERVICE_HOST="10.0.0.2", FOO_SERVICE_PORT="80"), NONE_DOC, []),
        ("-j", WEBSITE, NONE_DOC, []),
        ("-k", {k: v for k, v in WEBSITE.items() if k != "WEBSITE_SKU"}, NONE_DOC, []),
        ("-l", {}, NONE_DOC, ["--DYNO=1"]),
        ("-m", dict(JAVA_TOOL_OPTIONS="-DDYNO=1"), NONE_DOC, []),
        ("-n", K8S, app("spring.main.cloud-platform: none\nhapi.fhir.max_page_size: 1\n" + NONE_BODY), []),
        ("-o", K8S, app("spring.main.cloud-platform: kubernetes\nhapi.fhir.max_page_size: 1\n" + NONE_BODY), []),
        ("-p", K8S, NONE_DOC, ["--spring.main.cloud-platform=kubernetes"]),
        ("-q", K8S, NONE_DOC, ["--spring.main.cloud-platform=foo"]),
        ("-r", K8S, app("spring.main.cloud-platform: foo\nhapi.fhir.max_page_size: 1\n" + NONE_BODY), []),
        ("-s", K8S, NONE_DOC, ["--spring.main.cloud-platform=none"]),
        ("-t", dict(KUBERNETES_SERVICE_HOST="10.0.0.1"), NONE_DOC, []),
        ("-u", {}, NONE_DOC, ["--KUBERNETES_SERVICE_HOST=10.0.0.1", "--KUBERNETES_SERVICE_PORT=443"])]:
    case(f"config.profile.019{suffix}", "config.profile.019", env=env(**kw), files=files, args=args)

# config.profile.020: invalid on-cloud-platform and spring.profiles.validate values.
case("config.profile.020", "config.profile.020",
     files=app("hapi.fhir.max_page_size: 1\n---\nspring.config.activate.on-cloud-platform: k8s\nhapi.fhir.default_page_size: 7\n"))
case("config.profile.020-b", "config.profile.020",
     files=app("hapi.fhir.max_page_size: 1\n---\nspring.config.activate.on-cloud-platform: Cloud-Foundry\n"
               "hapi.fhir.default_page_size: 7\n"))
case("config.profile.020-c", "config.profile.020", args=["--spring.profiles.validate=maybe"])
case("config.profile.020-d", "config.profile.020", env=env(SPRING_PROFILES_ACTIVE="-x"), args=["--spring.profiles.validate= OFF "])
case("config.profile.020-e", "config.profile.020", env=env(SPRING_PROFILES_ACTIVE="-x"), args=["--spring.profiles.validate=0"])
case("config.profile.020-f", "config.profile.020", env=env(V="maybe"), args=["--spring.profiles.validate=${V}"])
case("config.profile.020-g", "config.profile.020", env=env(SPRING_PROFILES_ACTIVE="-x"), args=["--spring.profiles.validate= "])

# config.profile.021: profile properties in documents that are not active.
INACTIVE_Q = "hapi.fhir.default_page_size: 1\n---\nspring.config.activate.on-profile: q\n"
case("config.profile.021", "config.profile.021", files=app(INACTIVE_Q + "spring.profiles.active: r\n"))
case("config.profile.021-b", "config.profile.021", files=app(INACTIVE_Q + "spring.main.cloud-platform: none\n"))
case("config.profile.021-c", "config.profile.021", files=app(INACTIVE_Q + "spring.profiles.validate: false\n"))
case("config.profile.021-d", "config.profile.021", files=app(INACTIVE_Q + "spring.profiles.include: x\n"))
case("config.profile.021-e", "config.profile.021", files=app(INACTIVE_Q + "spring.profiles.include[0]: x\n"))


# config.profile.022: malformed profile expressions.
def onp(expr: str, extra: str = "") -> dict:
    return app(f"hapi.fhir.max_page_size: 1\n---\n{extra}spring.config.activate.on-profile: {expr}\n"
               "hapi.fhir.default_page_size: 7\n")


case("config.profile.022", "config.profile.022", files=onp('"a & b | c"'))
case("config.profile.022-b", "config.profile.022", files=onp('"()"'))
case("config.profile.022-c", "config.profile.022", files=onp('" "'))
case("config.profile.022-d", "config.profile.022", files=onp('"(a)(b)"'), args=["--spring.profiles.active=b"])
case("config.profile.022-e", "config.profile.022", files=onp('"a &"'), args=["--spring.profiles.active=a"])
case("config.profile.022-f", "config.profile.022",
     files=onp('"a & b | c"', "spring.config.activate.on-cloud-platform: kubernetes\n"))
case("config.profile.022-g", "config.profile.022", files=onp('[x, "a & b | c"]'))

# config.profile.023: includes come from every document.
case("config.profile.023", "config.profile.023", args=["--spring.profiles.include=b"], files={
    "application.yaml": "spring.profiles.include: a\n",
    "application-a.yaml": "hapi.fhir.default_page_size: 5\n", "application-b.yaml": "hapi.fhir.max_page_size: 6\n"})
case("config.profile.023-b", "config.profile.023", args=["--spring.profiles.validate=false"],
     files=app("spring.profiles.include: -x\n"))
case("config.profile.023-c", "config.profile.023", files=app("spring.profiles.validate: false\nspring.profiles.include: -x\n"))

# config.profile.024: an invalid element of an indexed profile list.
case("config.profile.024", "config.profile.024", args=["--spring.profiles.active[0]=a", "--spring.profiles.active[1]=-x"])

# config.profile.025: the environment refuses empty and negated names.
NOVALIDATE = ["--spring.profiles.validate=false"]
case("config.profile.025", "config.profile.025", args=NOVALIDATE, files=app("spring.profiles.active: a,,b\n"))
case("config.profile.025-b", "config.profile.025", args=[*NOVALIDATE, "--spring.profiles.default=,"])
case("config.profile.025-c", "config.profile.025", args=[*NOVALIDATE, "--spring.profiles.active=!x"])
case("config.profile.025-d", "config.profile.025", args=[*NOVALIDATE, "--spring.config.import=missing.yaml"],
     files=app("spring.profiles.active: a,,b\n"))
case("config.profile.025-e", "config.profile.025",
     args=[*NOVALIDATE, "--spring.profiles.default=!y", "--spring.profiles.active=!x"])

# config.profile.026: group expansion.
case("config.profile.026", "config.profile.026", args=["--spring.profiles.group.g=b", "--spring.profiles.active=g"],
     files={"application.yaml": "spring.profiles.group.g: a\n",
            "application-a.yaml": "hapi.fhir.default_page_size: 5\n", "application-b.yaml": "hapi.fhir.max_page_size: 6\n"})
case("config.profile.026-b", "config.profile.026", args=["--spring.profiles.active=g"],
     files=app("spring.profiles.group.g: a,h\nspring.profiles.group.h: b,g\n"))
case("config.profile.026-c", "config.profile.026",
     files={"application.yaml": "spring.profiles.group.default: dx\n",
            "application-dx.yaml": "hapi.fhir.server_address: dx\n"})
case("config.profile.026-d", "config.profile.026", args=["--spring.profiles.group=x"])

# config.profile.027: profile-name characters are Java letters and digits.
case("config.profile.027", "config.profile.027", files=app("spring.profiles.active: prüfung\n"))
case("config.profile.027-b", "config.profile.027", files=app("spring.profiles.active: \"\u0665\"\n"))
case("config.profile.027-c", "config.profile.027", files=app("spring.profiles.active: a\U0001F600\n"))

# config.env.016: names with no element are never found (and config.source.040-e).
case("config.env.016", "config.env.016", env=[("_", "x"), ("__", "y")])
case("config.env.016-b", "config.env.016", env=[("--spring.config.location", "file:./nope.yaml")])
case("config.env.016-c", "config.env.016", env=[("--hapi.fhir.default_page_size", "abc")])

# config.args.013 (DEV-0037): JVM start refusals from the option variables.
case("config.args.013", "config.args.013", env=env(JDK_JAVA_OPTIONS="Main"), deviation="DEV-0037")
case("config.args.013-b", "config.args.013", env=env(JAVA_TOOL_OPTIONS="-Xbogus"), deviation="DEV-0037")
case("config.args.013-c", "config.args.013", env=env(JAVA_TOOL_OPTIONS="-Djava.home=/nonexist"), deviation="DEV-0037")
case("config.args.013-d", ["config.args.013", "config.source.040"], env=env(JAVA_TOOL_OPTIONS="-Djava.class.path=/x"),
     files=app('hapi.fhir.server_address: "${java.class.path}"\n'))

# config.args.014: spring.application.json by relaxed name first, only the first read.
J5 = '{"hapi":{"fhir":{"default_page_size":5}}}'
J6 = '{"hapi":{"fhir":{"default_page_size":6}}}'
case("config.args.014", "config.args.014", args=[f"--Spring.Application.Json={J5}"])
case("config.args.014-b", "config.args.014", args=[f"--spring.application.JSON={J5}"])
case("config.args.014-c", "config.args.014", env=[("Spring_Application_Json", J5)])
case("config.args.014-d", "config.args.014", args=[f"--spring.applicationJson={J5}"])
case("config.args.014-e", "config.args.014", env=[("spring.application-json", J5)])
case("config.args.014-f", "config.args.014", env=[("SPRING_APPLICATIONJSON", J5)])
case("config.args.014-g", "config.args.014", args=["--Spring.Application.Json="], env=env(SPRING_APPLICATION_JSON=J6))
case("config.args.014-h", "config.args.014", args=[f"--spring.application.json={J5}"], env=env(SPRING_APPLICATION_JSON="{bad"))
case("config.args.014-i", "config.args.014", args=[f"--spring.application.json={J5}", "--hapi.fhir.default_page_size=4"],
     env=env(JAVA_TOOL_OPTIONS="-Dhapi.fhir.default_page_size=6"))
case("config.args.014-j", "config.args.014", env=env(
    JAVA_TOOL_OPTIONS="'-Dspring.application.json={\"hapi.fhir.default_page_size\":5}' -Dhapi.fhir.default_page_size=6"))
case("config.args.014-k", "config.args.014", env=env(SPRING_APPLICATION_JSON="{}"))
case("config.args.014-l", ["config.args.014", "config.relaxed.007"],
     args=[f"--Spring.Application.Json={J5}", f"--spring.application.JSON={J6}"], deviation="DEV-0032")

# config.args.015: SPRING_APPLICATION_JSON as Jackson 2.21.6 parses it.
for suffix, text in [("", " "), ("-b", "null"), ("-c", "[]"), ("-d", '{"a":'), ("-e", "12345678901234567890"),
                     ("-f", J5 + " trailing"),
                     ("-g", '{"hapi":{"fhir":{"supported_resource_types":[]}}}'),
                     ("-h", '{"hapi":{"fhir":{"server_address":12345678901234567890,"custom_content_path":12345678901}}}'),
                     ("-i", '{"hapi":{"fhir":{"default_page_size":"a\\ud800b"}}}'),
                     ("-j", '{"x":' + "[" * 1000 + "]" * 1000 + "}"),
                     ("-k", '{"hapi":{"fhir":{"server_address":' + "1" * 1001 + "}}}")]:
    case(f"config.args.015{suffix}", "config.args.015", env=env(SPRING_APPLICATION_JSON=text))

# config.placeholder.014: placeholders in spring.config.* and spring.profiles.* values.
case("config.placeholder.014", "config.placeholder.014", files={
    "application.yaml": "base: extra\nspring.config.import: ${base}.yaml\n", "extra.yaml": "hapi.fhir.max_page_size: 7\n"})
case("config.placeholder.014-b", "config.placeholder.014", env=env(LOC="file:./x.yaml"),
     args=["--spring.config.location=${LOC}"], files={"x.yaml": "hapi.fhir.fhir_version: R4\nhapi.fhir.default_page_size: 5\n"})
case("config.placeholder.014-c", "config.placeholder.014", files={
    "application.yaml": "p: q\nspring.profiles.active: ${p}\n", "application-q.yaml": "hapi.fhir.default_page_size: 5\n"})
case("config.placeholder.014-d", "config.placeholder.014", args=["--spring.config.import=optional:${base}.yaml"], files={
    "application.yaml": "base: extra\n", "extra.yaml": "hapi.fhir.max_page_size: 7\n"})

# config.placeholder.015: a placeholder resolved from a document that is not active.
INACTIVE_X = "---\nspring.config.activate.on-profile: q\nx: extra\n"
case("config.placeholder.015", "config.placeholder.015", files={
    "application.yaml": "spring.config.import: optional:${x}.yaml\n" + INACTIVE_X, "extra.yaml": "hapi.fhir.max_page_size: 7\n"})
case("config.placeholder.015-b", "config.placeholder.015", files={
    "config/application.yaml": "spring.config.import: optional:${x}.yaml\n",
    "application.yaml": "hapi.fhir.default_page_size: 1\n" + INACTIVE_X, "extra.yaml": "hapi.fhir.max_page_size: 7\n"})
case("config.placeholder.015-c", "config.placeholder.015",
     files=app("spring.main.cloud-platform: ${x}\n" + INACTIVE_X))
case("config.placeholder.015-d", "config.placeholder.015",
     files=app("spring.profiles.active: ${x}\n" + INACTIVE_X))

# config.placeholder.016: circular references and bad random ranges in configuration-data values.
case("config.placeholder.016", "config.placeholder.016", files=app("spring.config.import: ${a}\na: ${a}\n"))
case("config.placeholder.016-b", "config.placeholder.016",
     files={"application.yaml": 'spring.config.import: [x.yaml, "${a}"]\na: ${a}\n', "x.yaml": "b: 1\n"})
case("config.placeholder.016-c", "config.placeholder.016", files=app("spring.profiles.active: ${random.int(0)}\n"))
case("config.placeholder.016-d", "config.placeholder.016", files=app(
    "spring.config.import: optional:${b}.yaml\na: x\n---\nspring.config.import: optional:${a}.yaml\nb: y\n"))

# config.placeholder.017: the environment's own reads resolve strictly.
case("config.placeholder.017", "config.placeholder.017", files=app("spring.profiles.active: ${nope}\n"))
case("config.placeholder.017-b", "config.placeholder.017", files=app("spring.profiles.default: ${nope}\n"))
case("config.placeholder.017-c", "config.placeholder.017", files=app("spring.main.cloud-platform: ${nope}\n"))
case("config.placeholder.017-d", "config.placeholder.017", files={
    "application.yaml": "myProfile: q\nspring.profiles.active: ${my-profile}\n",
    "application-q.yaml": "hapi.fhir.default_page_size: 5\n"})
case("config.placeholder.017-e", "config.placeholder.017", files={
    "application.yaml": "my-profile: q\nspring.profiles.active: ${myProfile}\n",
    "application-q.yaml": "hapi.fhir.default_page_size: 5\n"})

# The same with profile validation off: with it on, the profile '${nope}' fails validation before
# the environment reads the value (tasks/blockers.md, task 27 findings).
case("config.placeholder.017-f", "config.placeholder.017", args=NOVALIDATE, files=app("spring.profiles.active: ${nope}\n"))
case("config.placeholder.017-g", "config.placeholder.017", args=NOVALIDATE, files=app("spring.profiles.default: ${nope}\n"))
case("config.placeholder.017-h", "config.placeholder.017", args=NOVALIDATE, files={
    "application.yaml": "myProfile: q\nspring.profiles.active: ${my-profile}\n",
    "application-q.yaml": "hapi.fhir.default_page_size: 5\n"})
case("config.placeholder.017-i", "config.placeholder.017", args=NOVALIDATE, files={
    "application.yaml": "my-profile: q\nspring.profiles.active: ${myProfile}\n",
    "application-q.yaml": "hapi.fhir.default_page_size: 5\n"})

# config.placeholder.018: the escape character system property.
ESC = "-Dspring.placeholder.escapeCharacter.default="
case("config.placeholder.018", "config.placeholder.018", env=env(JAVA_TOOL_OPTIONS=ESC + "%"),
     files=app("x: v\nhapi.fhir.custom_content_path: \"%${x}\"\nhapi.fhir.app_content_path: \"\\\\${x}\"\n"))
case("config.placeholder.018-b", "config.placeholder.018", env=env(JAVA_TOOL_OPTIONS=ESC),
     files=app("x: v\nhapi.fhir.custom_content_path: \"\\\\${x}\"\n"))
case("config.placeholder.018-c", "config.placeholder.018", env=env(JAVA_TOOL_OPTIONS=ESC + "ab"))

# config.placeholder.019: random.* ranges and names.
for suffix, expr in [("", "${random.int<1,2>}"), ("-b", "${random.int[5, 6]}"), ("-c", "${random.int(0)}"),
                     ("-d", "${random.int[6,5]}"), ("-e", "${random.int()}"), ("-f", "${random.integer}"),
                     ("-g", "${random.long<1,2>}")]:
    case(f"config.placeholder.019{suffix}", "config.placeholder.019", files=app(f"hapi.fhir.default_page_size: {expr}\n"))
case("config.placeholder.019-h", "config.placeholder.019", files=app("hapi.fhir.server_address: ${random.foo}\n"),
     random=["hapi.fhir:server-address"])
case("config.placeholder.019-i", "config.placeholder.019",
     files=app("random.x: fixed\nhapi.fhir.server_address: ${random.x}\n"), random=["hapi.fhir:server-address"])

# config.placeholder.020: only text is resolved.
case("config.placeholder.020", "config.placeholder.020",
     files=app("hapi.fhir.default_page_size: 5\nhapi.fhir.server_address: x${hapi.fhir.default_page_size}\n"))
case("config.placeholder.020-b", "config.placeholder.020",
     files=app("hapi.fhir.server_address: x${hapi.fhir.graphql_enabled}\nhapi.fhir.graphql_enabled: true\n"))

# config.coerce.028: an empty value for a primitive property.
for suffix, text in [("", 'hapi.fhir.delete_enabled: ""\n'), ("-b", "hapi.fhir.cdshooks.enabled:\n"),
                     ("-c", "hapi.fhir.cr.cql.compiler.verify_only:\n"),
                     ("-d", "hapi.fhir.cr.terminology_server_client_settings.max_retry_count: \"\"\n"),
                     ("-e", "hapi.fhir.cr.terminology_server_client_settings.retry_interval_millis: \"\"\n"),
                     ("-g", 'hapi.fhir.store_resource_in_lucene_index_enabled: ""\n'),
                     ("-h", "hapi.fhir.mark_resources_for_reindexing_upon_search_parameter_change: maybe\n"),
                     ("-i", 'hapi.fhir.cr.cql.use_embedded_libraries: ""\n'),
                     ("-j", 'hapi.fhir.implementationguides.x.fetch_dependencies: ""\n'),
                     ("-k", 'hapi.fhir.implementationguides.x.package_contents: ""\n')]:
    case(f"config.coerce.028{suffix}", "config.coerce.028", files=app(text))
case("config.coerce.028-f", "config.coerce.028", env=env(SPRING_APPLICATION_JSON='{"hapi":{"fhir":{"delete_enabled":[]}}}'))

# config.coerce.029: blank text is not empty for numbers.
for suffix, text in [("", 'hapi.fhir.default_page_size: "  "\n'), ("-b", 'hapi.fhir.retain_cached_searches_mins: "  "\n'),
                     ("-c", 'hapi.fhir.cr.terminology_server_client_settings.max_retry_count: "  "\n'),
                     ("-d", 'hapi.fhir.graphql_enabled: "  "\n'), ("-e", 'hapi.fhir.client_id_strategy: "  "\n'),
                     ("-f", 'spring.elasticsearch.connection-timeout: "  "\n')]:
    case(f"config.coerce.029{suffix}", "config.coerce.029", files=app(text))

# config.coerce.030: integer text.
for suffix, text in [("", "\u20035"), ("-b", "\u00a05"), ("-c", "\u20075"), ("-d", "\u0665\u0660"),
                     ("-e", "0x\uff26\uff26"), ("-f", "0x80000000"), ("-g", "0x-5"), ("-h", "+0x10"), ("-i", "- 5")]:
    case(f"config.coerce.030{suffix}", "config.coerce.030", files=app(f'hapi.fhir.default_page_size: "{text}"\n'))

# config.coerce.031: no number converts to Boolean.
for suffix, text in [("", "hapi.fhir.graphql_enabled: 99999999999\n"), ("-b", "hapi.fhir.graphql_enabled: 1.5\n"),
                     ("-c", "hapi.fhir.graphql_enabled: 99999999999999999999\n"),
                     ("-d", "hapi.fhir.delete_enabled: 99999999999\n")]:
    case(f"config.coerce.031{suffix}", "config.coerce.031", files=app(text))

# config.coerce.032: numbers to integer properties.
for suffix, text in [("", "hapi.fhir.default_page_size: .nan\n"), ("-b", "hapi.fhir.default_page_size: -.inf\n"),
                     ("-c", "hapi.fhir.default_page_size: 1.0e10\n"), ("-d", "hapi.fhir.retain_cached_searches_mins: 1e30\n"),
                     ("-e", "hapi.fhir.default_page_size: 99999999999999999999\n"),
                     ("-f", "hapi.fhir.retain_cached_searches_mins: 99999999999999999999\n"),
                     ("-g", "hapi.fhir.cr.terminology_server_client_settings.max_retry_count: 1.0e10\n")]:
    case(f"config.coerce.032{suffix}", "config.coerce.032", files=app(text))

# config.coerce.033: enum conversion details.
for suffix, text in [("", 'hapi.fhir.cr.cql.data.profile_mode: "false"\n'),
                     ("-b", 'hapi.fhir.cr.cql.data.profile_mode: "FALSE"\n'),
                     ("-c", "hapi.fhir.cr.cql.data.profile_mode: off\n"),
                     ("-d", "hapi.fhir.cr.cql.data.profile_mode: true\n"),
                     ("-e", "hapi.fhir.client_id_strategy: 99999999999\n"),
                     ("-f", "hapi.fhir.client_id_strategy: 1.5\n"),
                     ("-g", "hapi.fhir.client_id_strategy: -1\n"),
                     ("-h", 'hapi.fhir.client_id_strategy: " bogus "\n')]:
    case(f"config.coerce.033{suffix}", "config.coerce.033", files=app(text))

# config.coerce.034: empty elements of a converted list.
case("config.coerce.034", "config.coerce.034", files=app('hapi.fhir.search_prefetch_thresholds: "1,,2"\n'))
case("config.coerce.034-b", "config.coerce.034", files=app('hapi.fhir.allowed_bundle_types: "DOCUMENT,,MESSAGE"\n'))
case("config.coerce.034-c", "config.coerce.034", files=app('hapi.fhir.implementationguides.x.package_contents: "1,,2"\n'))

# config.coerce.035: byte[] text.
for suffix, text in [("", "0x7f,#10"), ("-b", "300"), ("-c", "0x80")]:
    case(f"config.coerce.035{suffix}", "config.coerce.035",
         files=app(f'hapi.fhir.implementationguides.x.package_contents: "{text}"\n'))

# config.coerce.036: Duration failures report the root cause.
for i, v in enumerate(["5x", "PT", "P1DT", "P9223372036854775807D", "153722867280912931m", "-PT-9223372036854775808S",
                       "PT99999999999999999999S"]):
    case(f"config.coerce.036{'-' + 'abcdefg'[i] if i else ''}", "config.coerce.036",
         files=app(f'spring.elasticsearch.connection-timeout: "{v}"\n'))
case("config.coerce.036-h", "config.coerce.036", files=app("spring.elasticsearch.connection-timeout: 5\n"))
case("config.coerce.036-i", "config.coerce.036", files=app("spring.elasticsearch.connection-timeout: 1.5\n"))

# config.coerce.037: values that are neither text nor numbers (and config.yaml.024, .024-e).
JSON_AT = '{{"hapi":{{"fhir":{{"{}":{}}}}}}}'
case("config.coerce.037", "config.coerce.037", env=env(SPRING_APPLICATION_JSON=JSON_AT.format("server_address", "{}")))
case("config.coerce.037-b", "config.coerce.037", env=env(SPRING_APPLICATION_JSON=JSON_AT.format("server_address", "[]")))
case("config.coerce.037-c", "config.coerce.037",
     env=env(SPRING_APPLICATION_JSON=JSON_AT.format("supported_resource_types", "[]")))
case("config.coerce.037-d", "config.coerce.037", env=env(SPRING_APPLICATION_JSON=JSON_AT.format("default_page_size", "[]")))
case("config.coerce.037-e", "config.coerce.037", files=app("hapi.fhir.default_page_size: !!binary QUJD\n"))
case("config.coerce.037-f", "config.coerce.037",
     files=app("hapi.fhir.retain_cached_searches_mins: !!timestamp 2001-12-14t21:59:43.10-05:00\n"))

# config.collection.007: a map entry's fields bind from every source.
case("config.collection.007", "config.collection.007", files=app("hapi.fhir.tester.home.name: N\n"))
case("config.collection.007-b", "config.collection.007", args=["--spring.config.location=file:./x.yaml"],
     files={"x.yaml": "hapi.fhir.fhir_version: R4\nhapi.fhir.tester.x.no_such: 1\n"})
case("config.collection.007-c", "config.collection.007", args=["--spring.config.location=file:./x.yaml"],
     env=env(SPRING_APPLICATION_JSON='{"hapi":{"fhir":{"tester":{}}}}'), files={"x.yaml": "hapi.fhir.fhir_version: R4\n"})

# config.collection.008: empty values and null elements in lists.
case("config.collection.008", "config.collection.008", files=app('hapi.fhir.logical_urls: ""\n'))
case("config.collection.008-b", "config.collection.008", files=app(
    "hapi.fhir.search_prefetch_thresholds[0]: 1\nhapi.fhir.search_prefetch_thresholds[1]: \"\"\n"
    "hapi.fhir.search_prefetch_thresholds[2]: 3\n"))

# config.object.006: a value at a bean's own prefix.
for suffix, key in [("", "hapi.fhir.cr"), ("-b", "hapi.fhir.cr.cql"), ("-c", "hapi.fhir.cdshooks")]:
    case(f"config.object.006{suffix}", "config.object.006", args=["--spring.config.location=file:./x.yaml"],
         files={"x.yaml": f"hapi.fhir.fhir_version: R4\n{key}: x\n"})
case("config.object.006-d", "config.object.006", args=["--spring.config.location=file:./x.yaml"],
     files={"x.yaml": "hapi.fhir: x\n"})
case("config.object.006-e", "config.object.006", args=["--spring.config.location=file:./x.yaml", *R4],
     files={"x.yaml": "hapi.fhir: x\n"})

# config.unknown.009 (DEV-0036): names beneath a String property.
case("config.unknown.009", "config.unknown.009", files=app("hapi.fhir.server_address.empty: true\n"), deviation="DEV-0036")
case("config.unknown.009-b", "config.unknown.009", files=app("hapi.fhir.server_address.bytes: 1\n"), deviation="DEV-0036")

# config.error.011: the application name and group fields of a log line.
BAD = "hapi.fhir.default_page_size: abc\n"
case("config.error.011", "config.error.011", files=app("spring.application.group: g\n" + BAD))
case("config.error.011-b", "config.error.011", files=app("spring.application.name: ${nope}\n" + BAD))
case("config.error.011-c", "config.error.011", files=app('spring.application.name: ""\n' + BAD))
case("config.error.011-d", "config.error.011", files=app("spring.application.name: 5\n" + BAD))
case("config.error.011-e", "config.error.011", files=app("spring.application.name: ${spring.application.name}\n" + BAD))
case("config.error.011-f", "config.error.011", files=app("logging.include-application-name: false\n" + BAD))
case("config.error.011-g", "config.error.011",
     files=app("spring.application.group: g\nlogging.include-application-group: false\n" + BAD))
case("config.error.011-h", "config.error.011", files=app("logging.include-application-name: maybe\n" + BAD))

# config.error.012: which properties bean fails first.
case("config.error.012", "config.error.012", files=app("hapi.fhir.cr.cql.terminology.code_lookup_mode: Bogus\n"))
case("config.error.012-b", "config.error.012", files=app(
    "hapi.fhir.partitioning.allow_references_across_partitions: maybe\n"
    "hapi.fhir.partitioning.request_tenant_partitioning_mode: maybe\n"))
case("config.error.012-c", "config.error.012", files=app(
    "hapi.fhir.cr.cql.compiler.verify_only: maybe\n"
    "hapi.fhir.cr.caregaps.reporter: ${hapi.fhir.cr.caregaps.reporter}\n"))
case("config.error.012-d", "config.error.012", files=app(
    "hapi.fhir.cr.cql.data.profile_mode: Bogus\nhapi.fhir.cr.cql.compiler.verify_only: maybe\n"))

# config.read.009 (task 32): each condition re-reads its key. ${f${random.int(2)}} is f0 or f1, so
# each resolution is "true" or "false" at random. cr is on so that HAPI's real Application starts
# either way, and mcp is off so that its cds-hooks bridge is not wired (config.gate.011, .017).
case("config.read.009", "config.read.009", files=app(
    'f0: "true"\nf1: "false"\nhapi.fhir.cdshooks.enabled: ${f${random.int(2)}}\nhapi.fhir.cr.enabled: true\n'
    "spring.ai.mcp.server.enabled: false\n"),
     random=["hapi.fhir.cdshooks:enabled", "reads:hapi.fhir.cdshooks.enabled", "gates:cdshooks", "gates:mcp-cdshooks"])

# config.read.010 (task 32): with every version gate off the two reads are not made.
for suffix, version, key in [("", "r-4", "hapi.fhir.custom-bean-packages"),
                             ("-b", "DSTU2_HL7ORG", "hapi.fhir.custom-bean-packages"),
                             ("-c", "r-4", "scheduling_disabled"), ("-d", "DSTU2_HL7ORG", "scheduling_disabled")]:
    case(f"config.read.010{suffix}", "config.read.010", files=app(f"hapi.fhir.fhir_version: {version}\n{key}: ${{nope}}\n"))

# config.gate.002, new clause: fhir-r4b is R4B.equals(read.toUpperCase()).
case("config.gate.002-j", "config.gate.002", files=app('hapi.fhir.fhir_version: "r4b"\n'))
case("config.gate.002-k", "config.gate.002", files=app('hapi.fhir.fhir_version: "4.3"\n'))

# config.gate.025: property conditions ask whether a source holds the name first.
case("config.gate.025", "config.gate.025", env=env(SPRING_APPLICATION_JSON='{"hapi":{"fhir":{"mdm_enabled":null}}}'))
case("config.gate.025-b", "config.gate.025", args=["--spring.config.location=file:./x.yaml"],
     env=env(SPRING_APPLICATION_JSON='{"hapi":{"fhir":{"mdm_enabled":null,"custom_content_path":null,"app_content_path":null}}}'),
     files={"x.yaml": "hapi.fhir.fhir_version: R4\n"})

# config.gate.026: hapi.fhir.custom-bean-packages is resolved twice.
case("config.gate.026", "config.gate.026", files=app("hapi.fhir.custom-bean-packages: a.b; c.d\n"))
case("config.gate.026-b", "config.gate.026", files=app("x: v\nhapi.fhir.custom-bean-packages: \"\\\\${x}\"\n"))
case("config.gate.026-c", "config.gate.026", files=app("hapi.fhir.custom-bean-packages: \"\\\\${nope}\"\n"))
case("config.gate.026-d", "config.gate.026",
     files=app("hapi.fhir.fhir_version: r-4\nhapi.fhir.custom-bean-packages: \"\\\\${nope}\"\n"))

# config.gate.027: case-insensitive gate comparisons fold Unicode.
for suffix, key in [("", "hapi.fhir.custom_content_path"), ("-b", "hapi.fhir.app_content_path")]:
    case(f"config.gate.027{suffix}", "config.gate.027", files=app(f"{key}: fal\u017fe\n"))

# config.relaxed.007, new clause (the DEV-0032 extension awaiting the owner): two non-kebab
# spellings met by a named read or a gate's condition (config.args.014-l: the spring.application.json lookup).
case("config.relaxed.007-c", "config.relaxed.007", deviation="DEV-0032",
     files=app("hapi.fhir.customBeanPackages: a.b\nhapi.fhir.custom_bean_packages: c.d\n"))
case("config.relaxed.007-d", "config.relaxed.007", deviation="DEV-0032",
     files=app("spring.ai.mcp.server.Enabled: false\nspring.ai.mcp.server.ENABLED: true\n"))

# ==========================================================================================
# add-server-skeleton task 29 (preamble): on-cloud-platform documents for a real platform.
# DEV-0031 item (3) is retired (owner decision 2026-12-18): config.profile.014 and the cases
# below are graded against HAPI's own result.
# ==========================================================================================
def plat(p: str, extra: str = "") -> dict:
    return app("hapi.fhir.max_page_size: 1\n" + extra + "---\nspring.config.activate.on-cloud-platform: " + p
               + "\nhapi.fhir.default_page_size: 7\n")


def plats(*docs: tuple[str, str]) -> dict:
    return app("hapi.fhir.max_page_size: 1\n" + "".join(
        f"---\nspring.config.activate.on-cloud-platform: {p}\n{body}\n" for p, body in docs))


K8S_VARS = dict(KUBERNETES_SERVICE_HOST="10.0.0.1", KUBERNETES_SERVICE_PORT="443")
AZURE = dict(WEBSITE_SITE_NAME="s", WEBSITE_INSTANCE_ID="i", WEBSITE_RESOURCE_GROUP="g", WEBSITE_SKU="k")
AZURE3 = {k: v for k, v in AZURE.items() if k != "WEBSITE_SKU"}

case("config.profile.014-e", "config.profile.014", files=K8S_DOC)  # no platform: the document does not apply

# ---- config.profile.028: each platform from its own variables
for suffix, p, kw, args, files in [
        ("a", "cloud_foundry", dict(VCAP_APPLICATION="{}"), [], None),
        ("b", "cloud_foundry", dict(VCAP_SERVICES="{}"), [], None),
        ("c", "heroku", dict(DYNO="1"), [], None),
        ("d", "sap", dict(HC_LANDSCAPE="x"), [], None),
        ("e", "nomad", dict(NOMAD_ALLOC_ID="x"), [], None),
        ("f", "kubernetes", K8S_VARS, [], None),
        ("g", "kubernetes", dict(FOO_SERVICE_HOST="10.0.0.2", FOO_SERVICE_PORT="80"), [], None),
        ("h", "azure_app_service", AZURE, [], None),
        ("i", "heroku", dict(DYNO=""), [], None),
        ("j", "kubernetes", dict(KUBERNETES_SERVICE_HOST="10.0.0.1"), [], None),
        ("k", "kubernetes", dict(FOO_SERVICE_HOST="10.0.0.2"), [], None),
        ("l", "azure_app_service", AZURE3, [], None),
        ("m", "heroku", K8S_VARS, [], None),
        ("n", "KUBERNETES", K8S_VARS, [], None),
        ("o", "Cloud-Foundry", dict(VCAP_APPLICATION="{}"), [], None),
        ("p", "azure-app-service", AZURE, [], None),
        ("q", "heroku", {}, ["--DYNO=1"], None),
        ("r", "heroku", dict(JAVA_TOOL_OPTIONS="-DDYNO=1"), [], None),
        ("s", "heroku", dict(SPRING_APPLICATION_JSON='{"DYNO":"1"}'), [], None),
        ("t", "kubernetes", {}, ["--KUBERNETES_SERVICE_HOST=10.0.0.1", "--KUBERNETES_SERVICE_PORT=443"], None),
        ("u", "heroku", {}, [], plat("heroku", "DYNO: 1\n"))]:
    case(f"config.profile.028-{suffix}", "config.profile.028", env=env(**kw), args=args, files=files or plat(p))

# ---- config.profile.029: several detected, the first in declaration order
case("config.profile.029-a", "config.profile.029", env=env(DYNO="1", **K8S_VARS),
     files=plats(("heroku", "hapi.fhir.default_page_size: 7"), ("kubernetes", "hapi.fhir.max_page_size: 8")))
case("config.profile.029-b", "config.profile.029", env=env(VCAP_SERVICES="{}", **AZURE),
     files=plats(("cloud_foundry", "hapi.fhir.default_page_size: 7"), ("azure_app_service", "hapi.fhir.max_page_size: 8")))
case("config.profile.029-c", "config.profile.029", env=env(**K8S_VARS, **AZURE),
     files=plats(("kubernetes", "hapi.fhir.default_page_size: 7"), ("azure_app_service", "hapi.fhir.max_page_size: 8")))

# ---- config.profile.030: spring.main.cloud-platform enforces a platform
HKN = plats(("heroku", "hapi.fhir.default_page_size: 7"), ("kubernetes", "hapi.fhir.max_page_size: 8"),
            ("none", "hapi.fhir.default_page_size: 9"))
for suffix, kw, args, files in [
        ("a", {}, ["--spring.main.cloud-platform=heroku"], plat("heroku")),
        ("b", K8S_VARS, ["--spring.main.cloud-platform=heroku"], HKN),
        ("c", K8S_VARS, ["--spring.main.cloud-platform=none"], HKN),
        ("d", {}, ["--spring.main.cloud-platform=HEROKU"], plat("heroku")),
        ("e", {}, ["--spring.main.cloud-platform=Heroku"], plat("heroku")),
        ("f", {}, ["--spring.main.cloud-platform=cloud_foundry"], plat("cloud_foundry")),
        ("g", {}, ["--spring.main.cloud-platform=azure_app_service"], plat("azure_app_service")),
        ("h", dict(VCAP_APPLICATION="{}"), ["--spring.main.cloud-platform=cloud-foundry"],
         plats(("none", "hapi.fhir.default_page_size: 9"), ("cloud_foundry", "hapi.fhir.default_page_size: 7"))),
        ("i", AZURE, ["--spring.main.cloud-platform=azure-app-service"],
         plats(("none", "hapi.fhir.default_page_size: 9"), ("azure_app_service", "hapi.fhir.default_page_size: 7"))),
        ("j", K8S_VARS, ["--spring.main.cloud-platform=k8s"],
         plats(("none", "hapi.fhir.default_page_size: 9"), ("kubernetes", "hapi.fhir.default_page_size: 7"))),
        ("k", dict(SPRING_MAIN_CLOUDPLATFORM="heroku"), [], plat("heroku")),
        ("l", dict(SPRING_MAIN_CLOUD_PLATFORM="heroku"), [], plat("heroku")),
        ("m", dict(JAVA_TOOL_OPTIONS="-Dspring.main.cloud-platform=heroku"), [], plat("heroku")),
        ("n", dict(SPRING_APPLICATION_JSON='{"spring":{"main":{"cloud-platform":"heroku"}}}'), [], plat("heroku")),
        ("o", {}, ["--spring.main.cloud-platform=heroku"],
         app("spring.main.cloud-platform: kubernetes\nhapi.fhir.max_page_size: 1\n"
             "---\nspring.config.activate.on-cloud-platform: heroku\nhapi.fhir.default_page_size: 7\n"
             "---\nspring.config.activate.on-cloud-platform: kubernetes\nhapi.fhir.max_page_size: 8\n")),
        ("p", K8S_VARS, ["--spring.main.cloud-platform=heroku"],
         app("spring.main.cloud-platform: kubernetes\nhapi.fhir.max_page_size: 1\n"
             "---\nspring.config.activate.on-cloud-platform: heroku\nhapi.fhir.default_page_size: 7\n"
             "---\nspring.config.activate.on-cloud-platform: kubernetes\nhapi.fhir.max_page_size: 8\n"))]:
    case(f"config.profile.030-{suffix}", "config.profile.030", env=env(**kw), args=args, files=files)

# ---- config.profile.031: decided once, before any activated document
HEROKU_DOC = "---\nspring.config.activate.on-cloud-platform: heroku\nhapi.fhir.default_page_size: 7\n"
K8S_BODY = "spring.config.activate.on-cloud-platform: kubernetes\nhapi.fhir.default_page_size: 7\n"
case("config.profile.031-a", "config.profile.031",
     files={"application.yaml": "spring.config.import: platform.yaml\nhapi.fhir.max_page_size: 1\n" + HEROKU_DOC,
            "platform.yaml": "spring.main.cloud-platform: heroku\n"})
case("config.profile.031-b", "config.profile.031", env=env(SPRING_PROFILES_ACTIVE="p"),
     files={"application.yaml": "hapi.fhir.max_page_size: 1\n" + HEROKU_DOC,
            "application-p.yaml": "spring.main.cloud-platform: heroku\n"})
case("config.profile.031-c", "config.profile.031", env=env(SPRING_PROFILES_ACTIVE="p"),
     files=app("hapi.fhir.max_page_size: 1\n---\nspring.config.activate.on-profile: p\nspring.main.cloud-platform: heroku\n"))
case("config.profile.031-d", "config.profile.031", env=env(**K8S_VARS),
     files=app("hapi.fhir.max_page_size: 1\n---\n" + K8S_BODY + "spring.main.cloud-platform: heroku\n"))
case("config.profile.031-e", "config.profile.031",
     files=app("hapi.fhir.max_page_size: 1\n---\n" + K8S_BODY + "spring.main.cloud-platform: heroku\n"))
case("config.profile.031-f", "config.profile.031", env=env(SPRING_PROFILES_ACTIVE="p", **K8S_VARS),
     files={"application.yaml": "hapi.fhir.max_page_size: 1\n", "application-p.yaml": K8S_BODY})
case("config.profile.031-g", "config.profile.031", env=env(SPRING_PROFILES_ACTIVE="p"),
     files={"application.yaml": "hapi.fhir.max_page_size: 1\n", "application-p.yaml": K8S_BODY})
case("config.profile.031-h", "config.profile.031", env=env(**K8S_VARS),
     files={"application.yaml": "spring.config.import: more.yaml\nhapi.fhir.max_page_size: 1\n",
            "more.yaml": "hapi.fhir.max_page_size: 2\n---\n" + K8S_BODY})
case("config.profile.031-i", "config.profile.031", files=plat("heroku"), args=["--spring.main.cloud-platform=${nope}"])
case("config.profile.031-j", "config.profile.031", files=plat("heroku", "spring.main.cloud-platform: ${nope}\n"))

# ---- config.profile.032: none and a real platform never apply together
NK = plats(("none", "hapi.fhir.default_page_size: 7"), ("kubernetes", "hapi.fhir.default_page_size: 8"))
for suffix, kw, args, files in [
        ("a", K8S_VARS, [], NK),
        ("b", {}, [], NK),
        ("c", K8S_VARS, ["--spring.main.cloud-platform=none"], NK),
        ("d", K8S_VARS, ["--spring.main.cloud-platform=foo"], NK),
        ("e", K8S_VARS, [], app("spring.main.cloud-platform: foo\n" + NK["application.yaml"])),
        ("f", K8S_VARS, ["--spring.main.cloud-platform=heroku"], NK)]:
    case(f"config.profile.032-{suffix}", "config.profile.032", env=env(**kw), args=args, files=files)
BOTH = app("hapi.fhir.max_page_size: 1\n---\nspring.config.activate.on-cloud-platform: kubernetes\n"
           "spring.config.activate.on-profile: p\nhapi.fhir.default_page_size: 7\n")
case("config.profile.032-g", "config.profile.032", env=env(SPRING_PROFILES_ACTIVE="p", **K8S_VARS), files=BOTH)
case("config.profile.032-h", "config.profile.032", env=env(**K8S_VARS), files=BOTH)
case("config.profile.032-i", "config.profile.032", env=env(SPRING_PROFILES_ACTIVE="p"), files=BOTH)
BAD_EXPR = app("hapi.fhir.max_page_size: 1\n---\nspring.config.activate.on-cloud-platform: kubernetes\n"
               "spring.config.activate.on-profile: \"a & (\"\nhapi.fhir.default_page_size: 7\n")
case("config.profile.032-j", "config.profile.032", files=BAD_EXPR)
case("config.profile.032-k", "config.profile.032", env=env(**K8S_VARS), files=BAD_EXPR)
IMP = plat("kubernetes").copy()
IMP["application.yaml"] += "spring.config.import: missing.yaml\n"
case("config.profile.032-l", "config.profile.032", files=IMP)
case("config.profile.032-m", "config.profile.032", env=env(**K8S_VARS), files=IMP)
INC = plat("kubernetes").copy()
INC["application.yaml"] += "spring.profiles.include: x\n"
case("config.profile.032-n", "config.profile.032", env=env(**K8S_VARS), files=INC)
case("config.profile.032-o", "config.profile.032", files=INC)
ACT = plat("kubernetes").copy()
ACT["application.yaml"] += "spring.profiles.active: x\n"
case("config.profile.032-p", "config.profile.032", files=ACT)
case("config.profile.032-q", "config.profile.032", env=env(**K8S_VARS), files=ACT)

# ==========================================================================================
# add-server-skeleton: server.* (start-up failures, and configuration plus requests)
# ==========================================================================================
# A case with `wire` has requests.json: run.py issues the requests once the real Application has
# started (server.oracle.005), from 127.0.0.1 with Host localhost:8080, never following a
# redirect. Each request carries the wire normalisation rules its answer is compared with
# (harness/normalize.py, WireNormalizer); the base is never stripped for these cases, so a
# Content-Location or Location shows the base exactly (server.address.*).
FHIR = ["request_id_generated", "date_header", "framing_headers", "powered_by_dev0040", "header_name_case"]
# A live Application answers a CapabilityStatement of every provider HAPI wires: status and headers
# only (DEV-0045); Content-Location must name the body's id.
CAP = FHIR + ["headers_only", "content_location_capability"]
WIRING = FHIR + ["headers_only"]
SPRING = ["date_header", "framing_headers", "header_name_case", "spring_error_timestamp"]
TOMCAT = ["date_header", "framing_headers", "header_name_case"]


def req(target: str, method: str = "GET", headers=(), rules=None, log: bool = False, **extra) -> dict:
    d = {"method": method, "target": target, "headers": [list(h) for h in headers],
         "normalize": list(rules if rules is not None else FHIR)}
    if log:
        d["compare_access_log"] = True
    d.update(extra)
    return d


def wire(*reqs, **kw) -> dict:
    return {"requests": list(reqs), **kw}


META = req("/fhir/metadata", rules=CAP)
ERR = req("/fhir/Foo/$a/$b")
REPLACED = ["--spring.config.location=file:./application.yaml"]

# ---- server.start.002 (F-17): server.port that does not convert
case("server.start.002-b", ["server.start.002", "server.start.022"], env=env(SERVER_PORT="abc"))
case("server.start.002-c", ["server.start.002", "server.start.022"], args=REPLACED,
     files=app("server:\n  port: not-a-number\nspring.main.allow-circular-references: true\nhapi.fhir.fhir_version: R4\n"))

# ---- server.start.003: server.port values that convert
case("server.start.003-a", "server.start.003", files=app('server.port: "0x1F90"\n'), wire=wire(META))
case("server.start.003-b", "server.start.003", files=app("server.port: 0\n"))
case("server.start.003-c", ["server.start.003", "server.listen.004"], files=app("server.port: -1\n"), wire=wire(META))
case("server.start.003-d", "server.start.003", files=app("server.port: 70000\n"))
case("server.start.003-e", "server.start.003", files=app("server.port: -2\n"))
case("server.start.003-f", "server.start.003", files=app('server.port: " 8080 "\n'), wire=wire(META))
# task 2b: the port range is checked at the connector's start, after every wiring failure (server.start.020)
case("server.start.003-g", ["server.start.003", "server.start.020"],
     files=app("server.port: 70000\nhapi.fhir.custom_interceptor_classes: a.B\n"))

# ---- server.start.004: server.address
case("server.start.004-a", ["server.start.004", "server.listen.004"], files=app("server.address: 127.0.0.1\n"), wire=wire(META))
case("server.start.004-b", ["server.start.004", "server.listen.004"], files=app('server.address: "::1"\n'), wire=wire(META))
case("server.start.004-c", "server.start.004", files=app("server.address: not a host\n"))

# ---- server.start.005: the context path is cleaned, then validated
for suffix, value, ok in [("a", '"/"', "/fhir/metadata"), ("b", "x", None), ("c", '"/x/"', "/x/fhir/metadata"),
                          ("d", "/x", "/x/fhir/metadata"), ("e", '"//"', None), ("f", '"/x//"', None),
                          ("g", '" /x "', "/x/fhir/metadata")]:
    covers = ["server.start.005"] + (["server.listen.001", "server.oracle.005"] if suffix == "d" else [])
    reqs = []
    if ok:
        reqs = [req(ok, rules=CAP)]
        if suffix == "d":
            reqs.append(req("/fhir/metadata", rules=SPRING))
    case(f"server.start.005-{suffix}", covers, files=app(f"server.servlet.context-path: {value}\n"),
         wire=wire(*reqs) if reqs else None)

# ---- server.start.006: every server.* key is bound and type-checked
case("server.start.006-a", "server.start.006", files=app("server.tomcat.threads.max: abc\n"))
case("server.start.006-b", "server.start.006", files=app("server.error.include-message: sometimes\n"))
case("server.start.006-c", "server.start.006", files=app("server.max-http-request-header-size: 8XB\n"))
case("server.start.006-d", "server.start.006", files=app("server.shutdown: bogus\n"))
case("server.start.006-e", "server.start.006", files=app("server.no-such-key: 1\nserver.tomcat.no-such: x\n"), wire=wire(META))

# ---- server.start.007: spring.main.* binding
case("server.start.007-a", "server.start.007", files=app("spring.main.banner-mode: bogus\n"))
case("server.start.007-b", "server.start.007", files=app("spring.main.web-application-type: bogus\n"))
case("server.start.007-c", "server.start.007", files=app("spring.main.allow-circular-references: maybe\n"))
case("server.start.007-d", "server.start.007", files=app("spring.main.lazy-initialization: 2\n"))
case("server.start.007-e", "server.start.007", files=app("spring.main.no-such-key: 1\n"), wire=wire(META))

# ---- server.start.008: web-application-type
case("server.start.008-a", "server.start.008", files=app("spring.main.web-application-type: none\n"), wire=wire(META))
case("server.start.008-b", "server.start.008", files=app("spring.main.web-application-type: reactive\n"))
case("server.start.008-c", "server.start.008", files=app("spring.main.web-application-type: servlet\n"), wire=wire(META))
# task 2b: the reactive failure against F-1 and against F-17 (server.start.020)
case("server.start.008-d", ["server.start.008", "server.start.020"],
     files=app("spring.main.web-application-type: reactive\nhapi.fhir.custom_interceptor_classes: a.B\n"))
case("server.start.008-e", ["server.start.008", "server.start.020"],
     files=app("spring.main.web-application-type: reactive\nserver.port: not-a-number\n"))

# ---- server.start.009, .010
case("server.start.009-a", ["server.start.009", "server.start.015"], files=app("spring.main.allow-circular-references: false\n"))
case("server.start.010-a", "server.start.010", deviation="DEV-0043", files=app("spring.main.banner-mode: console\n"), wire=wire(META))
case("server.start.010-b", "server.start.010", deviation="DEV-0043", files=app("spring.main.lazy-initialization: true\n"), wire=wire(META))

# ---- server.start.011 (DEV-0044): transport settings Frevo does not implement
case("server.start.011-a", "server.start.011", deviation="DEV-0044",
     files=app("server.ssl.enabled: true\nserver.ssl.key-store: file:./keystore.p12\nserver.ssl.key-store-password: changeit\n"),
     note="no key store file is shipped (no key material in the repository); the record is what HAPI does without one")
case("server.start.011-b", "server.start.011", deviation="DEV-0044", files=app("server.compression.enabled: true\n"),
     wire=wire(req("/fhir/metadata", headers=[["Accept-Encoding", "gzip"]], rules=CAP)))

# ---- server.start.012 to .014 (F-1): custom classes
case("server.start.012-a", ["server.start.012", "server.ext.003"], files=app("hapi.fhir.custom_interceptor_classes: [a.B, c.D]\n"))
case("server.start.012-b", "server.start.012", deviation="DEV-0042",
     files=app("hapi.fhir.custom_interceptor_classes: [ca.uhn.fhir.rest.server.interceptor.ResponseSizeCapturingInterceptor]\n"),
     wire=wire(META))
case("server.start.012-c", "server.start.012", files=app("hapi.fhir.custom_interceptor_classes: [\"\"]\n"))
case("server.start.013-a", "server.start.013", files=app("hapi.fhir.custom_provider_classes: a.B\n"))
case("server.start.014-a", "server.start.014", files=app(
    "hapi.fhir.custom_provider_classes: p.Q\nhapi.fhir.custom_interceptor_classes: a.B\n"))

# ---- server.start.015 (F-20): the bean cycle for every version gate
for suffix, version in [("a", "DSTU2"), ("b", "DSTU3"), ("c", "R4B"), ("d", "R5")]:
    case(f"server.start.015-{suffix}", ["server.start.015", "server.start.022"],
         args=[*NO_FILES, f"--hapi.fhir.fhir_version={version}"])

# ---- server.start.017 (DEV-0041): versions HAPI serves and this build does not
for suffix, version in [("a", "DSTU2"), ("b", "DSTU3"), ("c", "R4B"), ("d", "R5"), ("e", '""')]:
    case(f"server.start.017-{suffix}", "server.start.017", deviation="DEV-0041",
         files=app(f"hapi.fhir.fhir_version: {version}\n"), wire=wire(META))

# ---- server.start.018, .019 (F-3): the logger
case("server.start.018-a", "server.start.018", files=app('hapi.fhir.logger.name: "  "\n'))
case("server.start.019-a", "server.start.019", files=app('hapi.fhir.logger.format: ""\n'))
case("server.start.019-b", "server.start.019", files=app('hapi.fhir.logger.error_format: ""\n'))
case("server.start.019-c", "server.start.019", files=app('hapi.fhir.logger.format: " "\nhapi.fhir.logger.error_format: ""\n'))

# ---- server.start.020: the order of the owned failures
case("server.start.020-a", "server.start.020", args=REPLACED, files=app("server.port: abc\nhapi.fhir.fhir_version: R4\n"))
case("server.start.020-b", "server.start.020", files=app('hapi.fhir.fhir_version: r-4\nhapi.fhir.logger.name: ""\n'))
case("server.start.020-c", "server.start.020", args=REPLACED, files=app('hapi.fhir.fhir_version: R4\nhapi.fhir.logger.name: ""\n'))
case("server.start.020-d", "server.start.020", files=app('hapi.fhir.logger.name: ""\nhapi.fhir.custom_interceptor_classes: a.B\n'))
case("server.start.020-e", "server.start.020", files=app("spring.main.banner-mode: bogus\nserver.port: abc\n"))
case("server.start.020-f", "server.start.020", files=app("spring.main.sources: a.B\nserver.port: abc\n"))
case("server.start.020-g", "server.start.020", files=app("spring.main.sources: a.B\nserver.servlet.context-path: x\n"))
case("server.start.020-h", "server.start.020", files=app("hapi.fhir.custom_provider_classes: a.B\nhapi.fhir.fhir_version: R5\n"))
case("server.start.020-i", "server.start.020", files=app("server.servlet.context-path: x\nhapi.fhir.fhir_version: r-4\n"))

# ---- server.start.023 (DEV-0047): server.* keys that change HAPI's answers
case("server.start.023-a", "server.start.023", deviation="DEV-0047", files=app("server.error.include-message: always\n"),
     wire=wire(req("/nope", rules=SPRING), req("/nope", headers=[["Accept", "text/html"]], rules=SPRING)))
case("server.start.023-b", "server.start.023", deviation="DEV-0047",
     files=app("server.servlet.encoding.charset: ISO-8859-1\nserver.servlet.encoding.force: true\n"),
     wire=wire(ERR, req("/fhir/Foo/$a/$b", headers=[["Accept", "application/fhir+json; charset=utf-8"]])))
case("server.start.023-c", "server.start.023", deviation="DEV-0047", files=app("server.tomcat.uri-encoding: ISO-8859-1\n"),
     wire=wire(req("/fhir/F%E9o/$a/$b"), req("/fhir/$foo/$a?x=%E9", method="DELETE", rules=WIRING)))

# ---- server.start.024 (DEV-0042): spring.main.sources
case("server.start.024-a", "server.start.024", files=app("spring.main.sources: a.B\n"))
case("server.start.024-b", "server.start.024", deviation="DEV-0042",
     files=app("spring.main.sources: ca.uhn.fhir.jpa.starter.Application\n"), wire=wire(META))

# ---- server.start.025: the owned failures without a web server
NONE = "spring.main.web-application-type: none\n"
case("server.start.025-a", "server.start.025", files=app(NONE + "hapi.fhir.custom_interceptor_classes: a.B\n"))
case("server.start.025-b", "server.start.025", files=app(NONE + 'hapi.fhir.logger.name: ""\n'))
case("server.start.025-c", "server.start.025", files=app(NONE + "hapi.fhir.fhir_version: r-4\n"))
case("server.start.025-d", "server.start.025", args=REPLACED, files=app(NONE + "hapi.fhir.fhir_version: R4\n"))
# task 2b: a version gate other than fhir-r4, and a server.* value that does not bind
case("server.start.025-e", "server.start.025", files=app(NONE + "hapi.fhir.fhir_version: R5\n"))
case("server.start.025-f", ["server.start.025", "server.start.020"], files=app(NONE + "server.port: not-a-number\n"))

# ---- the listener
case("server.listen.005-a", ["server.listen.005", "server.start.020"], wire=wire(hold_port=8080))
case("server.listen.006-d", "server.listen.006", files=app('server.tomcat.relaxed-query-chars: "ab"\n'))
case("server.listen.006-e", "server.listen.006", files=app('server.tomcat.relaxed-query-chars: ["{", "|"]\n'),
     wire=wire(req("/fhir/metadata?x=a{b", rules=CAP), req("/fhir/metadata?x=a^b", rules=TOMCAT)))
case("server.listen.007-b", "server.listen.007", files=app('server.tomcat.relaxed-path-chars: "{"\n'),
     wire=wire(req("/fhir/Fo{o", rules=WIRING), req("/fhir/Fo{o/$a/$b"), req("/fhir/F^o", rules=TOMCAT)))
IN_FLIGHT = {"method": "POST", "target": "/fhir/Foo/$a/$b?x=1",
             "headers": [["Content-Type", "application/x-www-form-urlencoded"]],
             "body": "a=" + "x" * 64 + "&b=2", "pause_s": 6, "term_after_s": 2, "normalize": FHIR}
case("server.listen.009-a", "server.listen.009", wire=wire(sigterm_during_request=IN_FLIGHT))
case("server.listen.009-b", "server.listen.009", files=app("spring.lifecycle.timeout-per-shutdown-phase: abc\n"))
case("server.listen.009-c", "server.listen.009", files=app("server.shutdown: immediate\n"),
     wire=wire(sigterm_during_request=IN_FLIGHT))
case("server.listen.009-d", "server.listen.009", files=app("spring.lifecycle.timeout-per-shutdown-phase: 2s\n"),
     wire=wire(sigterm_during_request={**IN_FLIGHT, "pause_s": 8}))
SH = "server.server-header: frevo-x\n"
case("server.listen.013-a", "server.listen.013", files=app(SH), wire=wire(META, ERR))
case("server.listen.013-b", "server.listen.013", files=app(SH), wire=wire(req("/nope", rules=SPRING),
                                                                          req("/fhir/metadata?x=a{b", rules=TOMCAT)))
case("server.listen.013-c", "server.listen.013", files=app(SH), wire=wire(
    req("/fhir/metadata", method="OPTIONS", headers=[["Origin", "http://x.example"], ["Access-Control-Request-Method", "FOO"]]),
    req("/fhir/metadata", method="OPTIONS", headers=[["Origin", "http://x.example"], ["Access-Control-Request-Method", "GET"]])))
case("server.listen.013-d", "server.listen.013", files=app('server.server-header: " "\n'), wire=wire(META, ERR))
CTX = "server.servlet.context-path: /ctx\n"
case("server.listen.014-a", "server.listen.014", files=app(CTX), wire=wire(req("/ctx", rules=TOMCAT)))
case("server.listen.014-b", "server.listen.014", files=app(CTX), wire=wire(req("/ctx?a=1&b", rules=TOMCAT)))
case("server.listen.014-c", "server.listen.014", deviation="DEV-0045",
     files=app(CTX + "server.tomcat.redirect-context-root: false\n"),
     wire=wire(req("/ctx", rules=TOMCAT + ["headers_only"]), req("/ctx/", rules=TOMCAT + ["headers_only"])))
case("server.listen.014-d", "server.listen.014", files=app(CTX + "server.tomcat.use-relative-redirects: true\n"),
     wire=wire(req("/ctx", rules=TOMCAT)))
case("server.listen.014-e", "server.listen.014", files=app(CTX), wire=wire(
    req("/ctx", headers=[["Host", "example.org:80"]], rules=TOMCAT),
    req("/ctx", headers=[["Host", "example.org:8443"]], rules=TOMCAT)))

# ---- negotiation and errors with configuration
case("server.negotiate.011-c", "server.negotiate.011", files=app("hapi.fhir.default_pretty_print: false\n"),
     wire=wire(ERR, req("/fhir/Foo/$a/$b", headers=[["Accept", "application/fhir+json; pretty=true"]]),
               req("/fhir/Foo/$a/$b?_pretty=true")))
case("server.negotiate.005-d", ["server.negotiate.005", "server.negotiate.015"], deviation="DEV-0039",
     files=app("hapi.fhir.default_encoding: XML\n"),
     wire=wire(req("/fhir/Foo/$a/$b", headers=[["Accept", "application/fhir+json, application/fhir+xml"]]), ERR))
case("server.error.006-a", "server.error.006", deviation="DEV-0045", files=app("hapi.fhir.narrative_enabled: true\n"),
     wire=wire(ERR))

# ---- the server base
case("server.address.001-f", "server.address.001", files=app("server.servlet.context-path: /fhir\n"),
     wire=wire(req("/fhir/fhir/metadata", headers=[["Cache-Control", "no-cache"]], rules=CAP)))
case("server.address.001-g", "server.address.001", files=app("server.servlet.context-path: /a/fhir\n"),
     wire=wire(req("/a/fhir/fhir/metadata", headers=[["Cache-Control", "no-cache"]], rules=CAP)))
case("server.address.001-h", "server.address.001", files=app(CTX),
     wire=wire(req("/ctx;x=1/fhir/metadata", headers=[["Cache-Control", "no-cache"]], rules=CAP)))
FWD = [["Cache-Control", "no-cache"], ["X-Forwarded-Proto", "https"], ["X-Forwarded-Host", "ext.example"]]
K8S = env(KUBERNETES_SERVICE_HOST="10.0.0.1", KUBERNETES_SERVICE_PORT="443")
for suffix, kw in [
        ("a", dict(env=K8S)),
        ("b", dict(env=env(KUBERNETES_SERVICE_HOST="10.0.0.1"))),
        ("c", dict(files=app("spring.main.cloud-platform: kubernetes\n"))),
        ("d", dict(env=K8S, files=app("spring.main.cloud-platform: none\n"))),
        ("e", dict(files=app("server.tomcat.remoteip.remote-ip-header: x-real-ip\n"))),
        ("f", dict(files=app("server.forward-headers-strategy: native\n"))),
        ("g", dict(env=K8S, files=app("server.forward-headers-strategy: none\n"))),
        ("h", dict(env=env(DYNO="1"))),
        ("i", dict(env=env(DB_SERVICE_HOST="10.0.0.2", DB_SERVICE_PORT="5432"))),
        ("j", dict(env=[*K8S, ("SPRING_MAIN_CLOUD_PLATFORM", "foo")])),
        ("k", dict(env=[*K8S, ("SPRING_MAIN_CLOUD_PLATFORM", "")])),
        ("l", dict(env=[*K8S, ("SPRING_MAIN_CLOUD_PLATFORM", "cloud-foundry")])),
        ("m", dict(files=app("DYNO: 1\n"))),
        ("n", dict(env=K8S, files=app("spring.main.cloud-platform: foo\n"))),
        ("o", dict(files=app("server.forward-headers-strategy: none\nserver.tomcat.remoteip.protocol-header: X-Forwarded-Proto\n"))),
        ("p", dict(files=app("spring.main.cloud-platform: ${nope}\n"))),
        ("q", dict(env=[("VCAP_APPLICATION", "{}")])),
        ("r", dict(env=[("WEBSITE_SITE_NAME", "a"), ("WEBSITE_INSTANCE_ID", "b"), ("WEBSITE_RESOURCE_GROUP", "c"), ("WEBSITE_SKU", "d")])),
        ("s", dict(env=[("WEBSITE_SITE_NAME", "a"), ("WEBSITE_INSTANCE_ID", "b")]))]:
    case(f"server.address.007-{suffix}", "server.address.007",
         wire=None if suffix == "p" else wire(req("/fhir/metadata", headers=FWD, rules=CAP)), **kw)

RIP = "server.tomcat.remoteip.remote-ip-header: X-Forwarded-For\n"
ADDR_LOG = ("hapi.fhir.logger.format: 'remote[${remoteAddr}] url[${requestUrl}] xff[${requestHeader.x-forwarded-for}] "
            "xfb[${requestHeader.x-forwarded-by}] proto[${requestHeader.x-forwarded-proto}]'\n")
case("server.address.008-a", "server.address.008", files=app(RIP), wire=wire(req("/fhir/metadata", headers=FWD, rules=CAP)))
case("server.address.008-b", "server.address.008", files=app(RIP), wire=wire(
    req("/fhir/metadata", headers=FWD + [["X-Forwarded-Port", "8443"]], rules=CAP)))
case("server.address.008-c", ["server.address.008", "server.log.002"], files=app(RIP + ADDR_LOG), wire=wire(
    req("/fhir/metadata", headers=[["X-Forwarded-For", "203.0.113.9, 198.51.100.7, 10.0.0.1"]], rules=CAP, log=True),
    req("/fhir/metadata", headers=[["X-Forwarded-For", "203.0.113.9"], ["X-Forwarded-For", "10.0.0.5 ,10.0.0.6"]], rules=CAP, log=True)))
case("server.address.008-d", "server.address.008",
     files=app(RIP + ADDR_LOG + "server.tomcat.remoteip.internal-proxies: '192\\.168\\.0\\.1'\n"),
     wire=wire(req("/fhir/metadata", headers=FWD + [["X-Forwarded-For", "203.0.113.9"]], rules=CAP, log=True)))
case("server.address.008-e", "server.address.008", files=app(RIP),
     wire=wire(req("/fhir/metadata", headers=[["Cache-Control", "no-cache"], ["X-Forwarded-Port", "8443"]], rules=CAP)))
case("server.address.008-f", "server.address.008", files=app(RIP),
     wire=wire(req("/fhir/metadata", headers=[["Cache-Control", "no-cache"], ["X-Forwarded-Host", "ext.example:9000"]], rules=CAP)))
TRUST = "server.tomcat.remoteip.internal-proxies: '10\\.9\\.9\\.9'\nserver.tomcat.remoteip.trusted-proxies: '127\\.0\\.0\\.1'\n"
case("server.address.008-g", "server.address.008", files=app(RIP + ADDR_LOG + TRUST),
     wire=wire(req("/fhir/metadata", headers=[["X-Forwarded-For", "203.0.113.9"]], rules=CAP, log=True)))
TRUST2 = ("server.tomcat.remoteip.internal-proxies: '10\\.9\\.9\\.9'\n"
          "server.tomcat.remoteip.trusted-proxies: '127\\.0\\.0\\.1|198\\.51\\.100\\.7'\n")
case("server.address.008-h", "server.address.008", files=app(RIP + ADDR_LOG + TRUST2),
     wire=wire(req("/fhir/metadata", headers=[["X-Forwarded-For", "203.0.113.9, 198.51.100.7"]], rules=CAP, log=True)))
case("server.address.008-i", "server.address.008", files=app(RIP), wire=wire(
    req("/fhir/metadata", headers=[["Cache-Control", "no-cache"], ["X-Forwarded-Proto", "HTTPS,https"], ["X-Forwarded-Host", "ext.example"]], rules=CAP),
    req("/fhir/metadata", headers=[["Cache-Control", "no-cache"], ["X-Forwarded-Proto", "https, http"]], rules=CAP)))
case("server.address.009-a", "server.address.009",
     files=app(RIP + ADDR_LOG + "server.tomcat.remoteip.internal-proxies: '10\\.9\\.9\\.9'\n"),
     wire=wire(req("/fhir/metadata", headers=FWD + [["X-Forwarded-For", "203.0.113.9"]], rules=CAP, log=True)))

# ---- CORS with configuration
CORS_GOOD = "hapi.fhir.cors.allowed_origin: [http://good.example]\n"


def pre(origin: str, method: str, hdrs: str | None = None) -> dict:
    h = [["Origin", origin], ["Access-Control-Request-Method", method]]
    if hdrs:
        h.append(["Access-Control-Request-Headers", hdrs])
    return req("/fhir/metadata", method="OPTIONS", headers=h)


# The case file replaces the packaged one; narrative_enabled: false keeps the packaged value,
# so HAPI's 405 for the OPTIONS request carries no narrative (Frevo generates none, DEV-0045).
# A case-level `deviation:` would also take the case out of frevo-config's judged cases.
case("server.cors.001-a", "server.cors.001", args=REPLACED,
     files=app("spring.main.allow-circular-references: true\nhapi.fhir.fhir_version: R4\n"
               "hapi.fhir.narrative_enabled: false\n"),
     wire=wire(req("/fhir/metadata", headers=[["Origin", "http://x.example"]], rules=CAP),
               req("/fhir/metadata", method="OPTIONS", headers=[["Origin", "http://x.example"], ["Access-Control-Request-Method", "GET"]]),
               req("/fhir", method="OPTIONS", headers=[["Origin", "http://x.example"], ["Access-Control-Request-Method", "GET"]], rules=CAP)))
case("server.cors.005-d", "server.cors.005", files=app(CORS_GOOD), wire=wire(
    req("/fhir/metadata", headers=[["Origin", "http://bad.example"]], log=True), pre("http://bad.example", "GET"),
    req("/fhir/metadata", headers=[["Origin", "http://good.example"]], rules=CAP)))
case("server.cors.006-a", "server.cors.006", files=app("hapi.fhir.cors.allowed_methods: [GET]\n"), wire=wire(
    pre("http://x.example", "GET"), pre("http://x.example", "POST"), pre("http://x.example", "get"),
    req("/fhir/Foo/$a/$b", method="DELETE", headers=[["Origin", "http://x.example"]])))
case("server.cors.006-b", "server.cors.006", files=app("hapi.fhir.cors.allowed_methods: []\n"), wire=wire(
    pre("http://x.example", "GET"), pre("http://x.example", "HEAD"), pre("http://x.example", "POST")))
case("server.cors.006-c", "server.cors.006", files=app('hapi.fhir.cors.allowed_methods: ["*"]\n'), wire=wire(
    pre("http://x.example", "FOO"), pre("http://x.example", "DELETE")))
case("server.cors.006-d", "server.cors.006", files=app("hapi.fhir.cors.allowed_methods: [GET, bogus]\n"), wire=wire(
    pre("http://x.example", "bogus"), pre("http://x.example", "BOGUS")))
for suffix, pattern, yes, no in [("a", "http://*.example.com", "http://a.b.example.com", "http://example.com"),
                                 ("b", "http://x.example:[8080,8081]", "http://x.example:8081", "http://x.example:8082"),
                                 ("c", "https://*.example.com:[*]", "https://a.example.com:9999/", "http://a.example.com:9999")]:
    case(f"server.cors.008-{suffix}", "server.cors.008", files=app(f'hapi.fhir.cors.allowed_origin: ["{pattern}"]\n'),
         wire=wire(req("/fhir/Foo/$a/$b", headers=[["Origin", yes]]), req("/fhir/Foo/$a/$b", headers=[["Origin", no]])))
case("server.cors.009-a", "server.cors.009", files=app(CORS_GOOD + "hapi.fhir.cors.allow_Credentials: true\n"), wire=wire(
    req("/fhir/Foo/$a/$b", headers=[["Origin", "http://good.example"]]), pre("http://good.example", "GET")))
case("server.cors.010-a", "server.cors.010", files=app("hapi.fhir.cors.exposed_headers: []\n"), wire=wire(
    req("/fhir/Foo/$a/$b", headers=[["Origin", "http://x.example"]]), pre("http://x.example", "GET")))
case("server.cors.010-b", "server.cors.010", files=app("hapi.fhir.cors.allowed_headers:\nhapi.fhir.cors.allowed_methods:\n"),
     wire=wire(pre("http://x.example", "PATCH", "x-fhir-starter, prefer")))
case("server.cors.010-c", "server.cors.010", files=app("hapi.fhir.cors.allowed_headers: []\n"),
     wire=wire(pre("http://x.example", "GET", "accept"), pre("http://x.example", "GET")))
case("server.cors.011-a", "server.cors.011", files=app("hapi.fhir.cors.allow_Credentials: true\n"), wire=wire(
    req("/fhir/Foo/$a/$b", headers=[["Origin", "http://any.example"]])))
case("server.cors.014-a", ["server.cors.014", "server.pipeline.002"], files=app(CORS_GOOD), wire=wire(
    req("/fhir/Foo/$a/$b", headers=[["Origin", "http://bad.example"]], log=True)))

# ---- the access log with configuration
ALL_KEYS = ("hapi.fhir.logger.format: 'op[${operationType}] name[${operationName}] id[${id}] ior[${idOrResourceName}] "
            "sp[${servletPath}] params[${requestParameters}] enc[${responseEncodingNoDefault}] url[${requestUrl}] "
            "verb[${requestVerb}] rid[${requestId}] resid[${responseId}] accept[${requestHeader.accept}] "
            "body[${requestBodyFhir}] ex[${exceptionMessage}] other[${nope}] esc[\\${x}] def[${exceptionMessage:-none}]'\n")
ALL_ERR = ("hapi.fhir.logger.error_format: 'E op[${operationType}] name[${operationName}] id[${id}] ior[${idOrResourceName}] "
           "params[${requestParameters}] enc[${responseEncodingNoDefault}] url[${requestUrl}] verb[${requestVerb}] "
           "rid[${requestId}] body[${requestBodyFhir}] ex[${exceptionMessage}] other[${nope}]'\n")
RID = ["X-Request-ID", "fixed-id-1"]
case("server.log.002-a", "server.log.002", files=app(ALL_KEYS), wire=wire(
    req("/fhir/metadata?_format=json&b=x%20y", headers=[RID, ["Accept", "application/fhir+json"]], rules=CAP, log=True),
    req("/fhir/metadata", headers=[RID], rules=CAP, log=True)))
# Request 2 (PUT, a non-FHIR body, no _format) fails in RestfulServer's path parsing
# (HAPI-0299, before any resource type is looked up), so its ${exceptionMessage} does not
# depend on which resource providers are wired; PUT /fhir/Foo's HAPI-0302 lists them (146 in
# this runner, none in Frevo's add-server-skeleton wiring, DEV-0045).
case("server.log.002-b", "server.log.002", files=app(ALL_ERR), wire=wire(
    req("/fhir/Foo/$a/$b?_format=json", method="POST", headers=[RID, ["Content-Type", "application/fhir+json"]],
        body='{"resourceType":"Patient"}', log=True),
    req("/fhir/Foo/$a/$b", method="PUT", headers=[RID, ["Content-Type", "text/plain"]], body="plain", rules=WIRING, log=True),
    req("/fhir/OperationDefinition/x", headers=[RID], rules=WIRING, log=True),
    req("/fhir/$foo?a=1", headers=[RID], rules=WIRING, log=True)))
case("server.log.002-c", ["server.log.002", "server.pipeline.003"],
     files=app("hapi.fhir.logger.format: 'T[${processingTimeMillis}] ${requestVerb}'\n"),
     wire=wire(req("/fhir/metadata", rules=CAP, log=True, access_log_masks=[r"(?<=T\[)\d+(?=\])"])))
case("server.log.002-d", "server.log.002",
     files=app("hapi.fhir.logger.format: 'remote[${remoteAddr}] ua[${requestHeader.user-agent}] ua2[${requestHeader.User-Agent}]'\n"),
     wire=wire(req("/fhir/metadata", headers=[["User-Agent", "u/1"], ["user-agent", "u/2"]], rules=CAP, log=True)))
# Requests 1 and 4 select XML and Turtle, which Frevo answers as JSON (DEV-0039). The deviation
# is the request's (`deviation:` in requests.json, read only by frevo-server's startup.rs), not the
# case's: a case-level one would also take the case out of frevo-config's judged binding. The
# grader keeps HAPI's status, headers and access line (enc[XML], enc[RDF]) and replaces only the
# Content-Type label; CAP masks the CapabilityStatement id of Content-Location, as for 2 and 3.
case("server.log.002-e", "server.log.002", files=app("hapi.fhir.logger.format: 'enc[${responseEncodingNoDefault}]'\n"),
     wire=wire(req("/fhir/metadata?_format=xml", rules=CAP, log=True, deviation="DEV-0039"),
               req("/fhir/metadata", headers=[["Accept", "application/fhir+json"]], rules=CAP, log=True),
               req("/fhir/metadata", headers=[["Content-Type", "application/fhir+json"]], rules=CAP, log=True),
               req("/fhir/metadata?_format=ttl", rules=CAP, log=True, deviation="DEV-0039")))
case("server.log.002-f", "server.log.002",
     files=app("hapi.fhir.logger.format: '${requestHeader.x-a}|${requestHeader.x-b:-dflt}'\n"),
     wire=wire(req("/fhir/metadata", headers=[["X-A", "${requestVerb}"]], rules=CAP, log=True),
               req("/fhir/metadata", headers=[["X-A", "${requestHeader.x-a}"]], rules=CAP, log=True)))
case("server.log.003-a", "server.log.003", env=env(requestVerb="X"),
     files=app("hapi.fhir.logger.format: 'v[${requestVerb}] p[${servletPath}]'\n"), wire=wire(req("/fhir/metadata", rules=CAP, log=True)))
case("server.log.004-a", "server.log.004", files=app("hapi.fhir.logger.log_exceptions: false\n"),
     wire=wire(req("/fhir/Foo/$a/$b", log=True), req("/fhir/metadata", rules=CAP, log=True)))
case("server.log.007-a", "server.log.007", deviation="DEV-0035", files=app("logging.level.fhirtest.access: off\n"),
     wire=wire(req("/fhir/metadata", rules=CAP, log=True), req("/fhir/Foo/$a/$b", log=True)))
case("server.log.008-a", "server.log.008", files=app("hapi.fhir.logger.name: my.access\n"),
     wire=wire(req("/fhir/metadata", rules=CAP, log=True), req("/fhir/Foo/$a/$b", log=True), logger_name="my.access"))

# ---- Java extension points
case("server.ext.001-a", "server.ext.001", deviation="DEV-0042",
     files=app("hapi.fhir.custom-bean-packages: ca.uhn.fhir.jpa.starter.custom\n"), wire=wire(META))
case("server.ext.002-a", "server.ext.002", files=app(
    "hapi.fhir.custom_interceptor_classes: []\nhapi.fhir.custom_provider_classes:\n"), wire=wire(META))
case("server.ext.003-a", ["server.ext.003", "server.start.012"], files=app('hapi.fhir.custom_interceptor_classes: "a.B, c.D"\n'))
case("server.ext.003-b", ["server.ext.003", "server.start.013"], files=app(
    "hapi.fhir.custom_provider_classes[1]: c.D\nhapi.fhir.custom_provider_classes[0]: a.B\n"))

# ---- server.params.005-l (task 10a): server.params.005-b with every hapi.fhir.tester* key removed
# The packaged application.yaml (packaged/, byte-identical to the war's) with its `tester:` block
# cut out, replacing the packaged file (REPLACED), so FhirTesterConfigCondition finds no key and
# FhirTesterConfig (and with it the UNVERIFIED @EnableWebMvc of FhirTesterMvcConfig) is not
# imported. The first request is the probe case's: a PUT form body to the unknown operation; the
# PATCH and DELETE ones are server.params.005-j and -k's.
def without_tester(text: str) -> str:
    out, cut = re.subn(r"(?m)^    tester:\n(?:(?:      .*)?\n)*", "", text)
    if cut != 1 or re.search(r"(?m)^\s*tester:", out):
        raise SystemExit("packaged/application.yaml: the tester block is not where server.params.005-l expects it")
    return out


case("server.params.005-l", "server.params.005", args=REPLACED,
     files=app(without_tester((HERE / "packaged" / "application.yaml").read_text(encoding="utf-8"))),
     wire=wire(*(req("/fhir/$foo?q=a+b", method=m, headers=[["Content-Type", "application/x-www-form-urlencoded"]],
                     body="b=2&q=3", log=True) for m in ("PUT", "PATCH", "DELETE")),
               # owed by the round-12 correction (server.params.005): whether the answers outside
               # the FHIR base depend on gate tester (WebMvcAutoConfiguration active with it off)
               req("/nope", rules=SPRING)))


# ==========================================================================================
# add-server-skeleton task 30: the owed cases of the spec correction (register-entries.md
# section 5, item 9). Each records on the HAPI side a statement the server delta marks
# UNVERIFIED or a pair of failures whose order server.start.020 derives; the record decides.
# ==========================================================================================

# ---- server.start.011-c: another server.ssl.* key without key material
case("server.start.011-c", "server.start.011", files=app("server.ssl.protocol: TLS\n"), wire=wire(META))

# ---- server.start.020: pairs across the phases of the context refresh
case("server.start.020-j", "server.start.020", files=app("spring.main.banner-mode: bogus\nhapi.fhir.default_page_size: abc\n"))
case("server.start.020-k", "server.start.020",
     files=app("spring.lifecycle.timeout-per-shutdown-phase: abc\nhapi.fhir.custom_interceptor_classes: a.B\n"))
case("server.start.020-l", "server.start.020", files=app("spring.main.cloud-platform: ${nope}\nserver.port: not-a-number\n"))
case("server.start.020-m", "server.start.020",
     files=app("spring.main.cloud-platform: ${nope}\nspring.main.web-application-type: reactive\n"))
case("server.start.020-n", "server.start.020", files=app("server.port: not-a-number\nhapi.fhir.default_page_size: abc\n"))
case("server.start.020-o", "server.start.020", files=app("server.address: not a host\nhapi.fhir.cr.enabled: maybe\n"))
case("server.start.020-p", "server.start.020",
     files=app("hapi.fhir.custom-bean-packages: ${nope}\nserver.port: not-a-number\n"))
case("server.start.008-f", ["server.start.008", "server.start.020"],
     files=app("spring.main.web-application-type: reactive\nhapi.fhir.default_page_size: abc\n"))
case("server.start.025-g", ["server.start.025", "server.start.020"], files=app(NONE + "hapi.fhir.default_page_size: abc\n"))
case("server.start.025-h", ["server.start.025", "server.start.020"],
     files=app(NONE + "hapi.fhir.custom-bean-packages: ${nope}\n"))

# ---- server.start.026: values the configuration layer accepts and the starter's bean methods
# reject. A YAML null (~) is the empty string in Spring Boot's YAML property source.
for suffix, text in [("a", 'hapi.fhir.server_address: "  "\n'),
                     ("b", "hapi.fhir.use_apache_address_strategy: ~\n"),
                     ("c", "hapi.fhir.default_pretty_print: ~\n"),
                     ("d", "hapi.fhir.default_encoding: ~\n"),
                     ("e", "hapi.fhir.allow_multiple_delete: ~\n"),
                     ("f", "hapi.fhir.logger: ~\n"),
                     ("g", "hapi.fhir.cors.allowed_methods: [GET, ~]\n"),
                     ("h", "hapi.fhir.custom_interceptor_classes: [~]\n"),
                     ("i", 'spring.main.sources: [""]\n')]:
    case(f"server.start.026-{suffix}", "server.start.026", files=app(text), wire=wire(META))

# ---- the listener
case("server.listen.005-b", "server.listen.005", files=app("server.address: 192.0.2.1\n"))
# server.listen.006-f: indexed keys and the \uXXXX form (single-quoted: YAML keeps the backslash);
# -g a numeric string, -h an empty element (the other CharacterEditor forms of the scenario)
case("server.listen.006-f", "server.listen.006",
     files=app("server.tomcat.relaxed-query-chars[0]: '\\u007B'\nserver.tomcat.relaxed-query-chars[1]: '|'\n"),
     wire=wire(req("/fhir/metadata?x=a{b", rules=CAP), req("/fhir/metadata?x=a^b", rules=TOMCAT)))
case("server.listen.006-g", "server.listen.006", files=app("server.tomcat.relaxed-query-chars: ['94']\n"),
     wire=wire(req("/fhir/metadata?x=a^b", rules=TOMCAT)))
case("server.listen.006-h", "server.listen.006", files=app("server.tomcat.relaxed-query-chars: ['', '{']\n"),
     wire=wire(req("/fhir/metadata?x=a{b", rules=CAP)))
case("server.listen.009-e", "server.listen.009", wire=wire(sigterm_during_request={**IN_FLIGHT, "signal": "INT"}))
case("server.listen.009-f", "server.listen.009", files=app('spring.lifecycle.timeout-per-shutdown-phase: ""\n'),
     wire=wire(sigterm_during_request=IN_FLIGHT))
case("server.listen.014-f", "server.listen.014", files=app(CTX + RIP),
     wire=wire(req("/ctx", headers=[["X-Forwarded-Proto", "https"], ["X-Forwarded-Host", "ext.example"]], rules=TOMCAT)))
# No Host header: Tomcat builds the redirect from the connector's own port, so the file names
# the packaged default (8080) and Frevo is graded on that port (crates/frevo-server/tests/startup.rs,
# sets_port) rather than on a free one.
case("server.listen.014-g", "server.listen.014", files=app(CTX + "server.port: 8080\n"),
     wire=wire(req("/ctx", version="HTTP/1.0", no_host=True, rules=TOMCAT)))

# ---- routing
ID_LOG = ("hapi.fhir.logger.format: 'id[${id}] ior[${idOrResourceName}] op[${operationType}] name[${operationName}]'\n"
          "hapi.fhir.logger.error_format: 'E id[${id}] ior[${idOrResourceName}] ex[${exceptionMessage}]'\n")
case("server.route.003-b", ["server.route.003", "server.log.002"], files=app(ID_LOG),
     wire=wire(req("/fhir/$x/abc/_history/2", log=True)))
case("server.route.018-d", "server.route.018", files=app('server.servlet.context-path: "/a b"\n'),
     wire=wire(req("/a%20b/fhir/Foo/$a/$b"), req("/a%20b/fhir/metadata", rules=CAP)))

# ---- server.params.005-m to -p: PUT form bodies with gate tester off (server.params.005-l's file)
FORM = [["Content-Type", "application/x-www-form-urlencoded"]]
# -m's answer is Spring Boot's JSON error document, its timestamp the ISO-8601 string
for suffix, body in [("m", dict(body="a=%zz&b=1", rules=FHIR + ["spring_error_timestamp"])),
                     # over 2 MB: "b=2" and 2097152 "&" (server.params.006-h's body)
                     ("n", dict(body_parts=[["b=2", 1], ["&", 2097152]])),
                     # 10001 parameters: "a=1" ten thousand times, then "b=1" (server.params.005-g's)
                     ("o", dict(body_parts=[["a=1&", 10000], ["b=1", 1]])),
                     ("p", dict(body=" b =2&&c"))]:
    case(f"server.params.005-{suffix}", "server.params.005", args=REPLACED,
         files=app(without_tester((HERE / "packaged" / "application.yaml").read_text(encoding="utf-8"))),
         wire=wire(req("/fhir/$foo?q=a+b", method="PUT", headers=FORM, log=True, **body)))

# ---- the server base
case("server.address.008-j", "server.address.008",
     files=app(RIP + ADDR_LOG + "server.tomcat.remoteip.internal-proxies: '(?=127\\.)127\\.0\\.0\\.1'\n"),
     wire=wire(req("/fhir/metadata", headers=FWD + [["X-Forwarded-For", "203.0.113.9"]], rules=CAP, log=True)))
case("server.address.008-k", "server.address.008",
     files=app(RIP + "server.tomcat.remoteip.protocol-header-https-value: ~\n"),
     wire=wire(req("/fhir/metadata", headers=FWD, rules=CAP), req("/fhir/metadata", rules=CAP)))

# ---- CORS
case("server.cors.008-d", "server.cors.008", files=app("hapi.fhir.cors.allowed_origin: ['http://a\\E.*']\n"),
     wire=wire(*(req("/fhir/Foo/$a/$b", headers=[["Origin", o]]) for o in ("http://ab", "http://a.b", "http://a\\E.x"))))
case("server.cors.010-d", "server.cors.010",
     files=app("hapi.fhir.cors.exposed_headers: [Location, ~]\nhapi.fhir.cors.allowed_headers: [~, accept]\n"),
     wire=wire(req("/fhir/Foo/$a/$b", headers=[["Origin", "http://x.example"]]),
               pre("http://x.example", "GET", "accept, x-b"), pre("http://x.example", "GET", "x-b")))

# ---- the access log
# The HAPI-0302 message lists the resource types the wired providers serve, which this change
# does not wire (graded by the probe's twins, server.oracle.001); the access-log mask hides only
# that list.
case("server.log.002-j", "server.log.002", files=app(ID_LOG), wire=wire(
    req("/fhir/Foo/1", method="PUT", headers=[["Content-Location", "Foo/2"], ["Content-Type", "text/plain"]],
        body="x", rules=WIRING, log=True, access_log_masks=[r"(?<=Server knows how to handle: \[)[^\]]*(?=\])"])))
GZ_FHIR = [["Content-Type", "application/fhir+json"], ["Content-Encoding", "gzip"]]
case("server.log.002-k", "server.log.002",
     files=app("hapi.fhir.logger.format: 'body[${requestBodyFhir}]'\n"
               "hapi.fhir.logger.error_format: 'E body[${requestBodyFhir}]'\n"),
     wire=wire(req("/fhir/metadata", headers=GZ_FHIR, body="{}", rules=CAP, log=True),
               # the gzip body that will not decompress: Spring Boot's JSON error document
               req("/fhir/Foo/$a/$b", method="POST", headers=GZ_FHIR, body="{}",
                   rules=FHIR + ["spring_error_timestamp"], log=True)))
case("server.log.004-c", "server.log.004", files=app("hapi.fhir.logger.error_format: 'E ${requestHeader.x-a}'\n"),
     wire=wire(req("/fhir/Foo/$a/$b", headers=[["X-A", "${requestHeader.x-a}"]], rules=FHIR + ["spring_error_timestamp"],
                   log=True)))


# ==========================================================================================
# writer
# ==========================================================================================

def write():
    if CASES.exists():
        shutil.rmtree(CASES)
    CASES.mkdir()
    for cid, c in ALL.items():
        d = CASES / cid
        d.mkdir()
        lines = [f"# config-roundtrip case {cid}; written by make_cases.py, do not edit",
                 f"covers: {', '.join(c['covers'])}"]
        if c["random"]:
            lines.append(f"random: {', '.join(c['random'])}")
        if c["process"]:
            lines.append(f"process: {', '.join(c['process'])}")
        if c["deviation"]:
            lines.append(f"deviation: {c['deviation']}")
        if c["note"]:
            lines.append(f"note: {c['note']}")
        (d / "case.yaml").write_bytes(("\n".join(lines) + "\n").encode("utf-8"))
        for sub, files in (("files", c["files"]), ("root", c["root"])):
            for rel, content in files.items():
                p = d / sub / rel
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_bytes(content if isinstance(content, bytes) else content.encode("utf-8"))
        if c["env"]:
            for name, value in c["env"]:
                if "\n" in name or "\n" in value or "=" in name:
                    raise SystemExit(f"{cid}: unrepresentable variable {name!r}")
            (d / "env").write_bytes("".join(f"{n}={v}\n" for n, v in c["env"]).encode("utf-8"))
        if c["args"]:
            (d / "args").write_bytes("".join(f"{a}\n" for a in c["args"]).encode("utf-8"))
        if c["wire"]:
            (d / "requests.json").write_bytes(
                (json.dumps(c["wire"], indent=1, ensure_ascii=False) + "\n").encode("utf-8"))
    print(f"wrote {len(ALL)} cases to {CASES}")


if __name__ == "__main__":
    generate_all_keys()
    write()
