"""Tests of the readers in gen-inventory.py (no reference/ tree needed).

    python harness/scripts/test_gen_inventory.py
"""
import importlib.util
import pathlib
import sys
import tempfile
import textwrap
import unittest

HERE = pathlib.Path(__file__).resolve().parent
_argv, sys.argv = sys.argv, ["gen-inventory.py", str(HERE.parent.parent)]
_spec = importlib.util.spec_from_file_location("gen_inventory", HERE / "gen-inventory.py")
gen = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(gen)
sys.argv = _argv


def parse_java(src: str) -> dict:
    with tempfile.TemporaryDirectory() as d:
        f = pathlib.Path(d) / "X.java"
        f.write_text(textwrap.dedent(src), encoding="utf-8")
        return gen._parse_java_classes(f)


class BeanProperties(unittest.TestCase):
    def test_property_comes_from_the_accessor_not_the_field(self):
        c = parse_java("""
            public class P {
                private Level error_level = Level.Info;
                public Level getErrorSeverityLevel() { return error_level; }
                public void setErrorSeverityLevel(Level l) { this.error_level = l; }
            }
        """)["P"]
        self.assertEqual(set(c["props"]), {"errorSeverityLevel"})
        self.assertTrue(c["props"]["errorSeverityLevel"]["setter"])
        self.assertEqual(c["props"]["errorSeverityLevel"]["backing"], "error_level")
        keys = {m["name"]: m for m in gen._members(c)}
        self.assertTrue(keys["errorSeverityLevel"]["bound"])
        self.assertFalse(keys["error_level"]["bound"])  # the field alone binds nothing

    def test_fluent_setters_boolean_getters_and_annotations(self):
        c = parse_java("""
            @JsonPropertyOrder({
                "a", "b"
            })
            public class S {
                private boolean myDryRun;
                private byte[] myPackageContents;
                public boolean isDryRun() { return myDryRun; }
                public S setDryRun(boolean theDryRun) { myDryRun = theDryRun; return this; }
                public S setPackageContents(byte[] b) { return this; }
                public S withThing(int x) { return this; }
                public static S copyOf(S s) { return s; }
            }
        """)["S"]
        self.assertEqual(set(c["props"]), {"dryRun", "packageContents"})
        self.assertEqual(c["props"]["packageContents"]["type"], "byte[]")

    def test_multiline_field_declaration(self):
        c = parse_java("""
            public class A {
                private NormalizedQuantitySearchLevel normalized_quantity_search_level =
                        NormalizedQuantitySearchLevel.NORMALIZED_QUANTITY_SEARCH_NOT_SUPPORTED;
            }
        """)["A"]
        self.assertIn("normalized_quantity_search_level", c["fields"])

    def test_getter_without_setter_or_field_is_not_a_row(self):
        c = parse_java("""
            public class G {
                private Boolean enable_validation = false;
                public boolean isEnableValidation() { return enable_validation; }
                public Settings getSettings() { return new Settings(); }
            }
        """)["G"]
        names = {m["name"]: m["bound"] for m in gen._members(c)}
        self.assertEqual(names, {"enable_validation": True})

    def test_enums_are_not_beans(self):
        out = parse_java("""
            public class T {
                public enum Mode { AUTO, ENABLED }
                private Mode mode = Mode.AUTO;
                public Mode getMode() { return mode; }
                public void setMode(Mode m) { mode = m; }
            }
        """)
        self.assertEqual(set(out), {"T"})

    def test_decapitalize_matches_introspector(self):
        self.assertEqual(gen.decapitalize("MaxRetryCount"), "maxRetryCount")
        self.assertEqual(gen.decapitalize("URL"), "URL")
        self.assertEqual(gen.decapitalize("Advanced_lucene_indexing"), "advanced_lucene_indexing")


class YamlKeys(unittest.TestCase):
    def read(self, text: str):
        with tempfile.TemporaryDirectory() as d:
            res = pathlib.Path(d) / "src/main/resources"
            res.mkdir(parents=True)
            (res / "application.yaml").write_text(textwrap.dedent(text), encoding="utf-8")
            old = gen.STARTER
            gen.STARTER = pathlib.Path(d)
            try:
                return gen.yaml_keys()
            finally:
                gen.STARTER = old

    def test_prose_comments_and_list_values_are_not_keys(self):
        leaves, _ = self.read("""
            hapi:
              fhir:
                # NOTE: Extended Lucene indexing is experimental.
                # See https://example.org/docs
                # advanced_lucene_indexing: true
                # auto_version: Device.patient, Device.parent
                logical_urls:
                  - http://terminology.hl7.org/*
                  - https://terminology.hl7.org/*
                real_key: 1
        """)
        self.assertEqual(set(leaves), {
            "hapi.fhir.advanced_lucene_indexing", "hapi.fhir.auto_version", "hapi.fhir.real_key"})
        self.assertFalse(leaves["hapi.fhir.advanced_lucene_indexing"])  # commented out
        self.assertTrue(leaves["hapi.fhir.real_key"])

    def test_commented_parent_with_inline_comment_still_nests_its_children(self):
        leaves, _ = self.read("""
            hapi:
              fhir:
                cql:
                  # namespaces:   # to be registered
                    # hl7.fhir.uv.cql: http://hl7.org/fhir/uv/cql
        """)
        self.assertEqual(set(leaves), {"hapi.fhir.cql.namespaces.hl7.fhir.uv.cql"})


if __name__ == "__main__":
    unittest.main()
