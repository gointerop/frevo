package dev.frevo.harness.probe;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;

/**
 * The JVM's {@code java.util.HashMap<String, ?>} iteration order for the name sets of the
 * parameter unit tests (server.params.004, design.md section 6).
 *
 * <p>Three name sequences of 64 names each, and for every prefix of 1 to 64 names of each, the
 * iteration order of two maps HAPI builds:
 *
 * <ul>
 *   <li>{@code insert}: {@code new HashMap<>()} with the names put one by one, in sequence
 *       order: HAPI's own query parser ({@code UrlUtil.parseQueryString}) and the sanitised
 *       rebuild ({@code Collectors.toMap}, server.params.009);
 *   <li>{@code copy}: {@code new HashMap<>(m)} of a {@code LinkedHashMap} {@code m} holding the
 *       names in sequence order: the copy of the container's map (server.params.005) and
 *       {@code ResourceSearchParams.makeCopy} (server.metadata.014).
 * </ul>
 *
 * <p>The {@code collide} sequence starts with sixteen names of one {@code String.hashCode}
 * (blocks of {@code Aa} and {@code BB}), so its larger prefixes put eight or more names into one
 * bucket and the JVM treeifies it once the table has 64 slots.
 */
final class HashMapOrder {

	private HashMapOrder() {}

	static final List<String> REALISTIC = List.of(
			"b", "a", "_count", "_format", "_pretty", "_elements", "_summary", "name", "family", "given",
			"birthdate", "gender", "identifier", "_id", "_lastUpdated", "_sort", "_include", "_revinclude",
			"_total", "_has", "subject", "patient", "code", "date", "status", "category", "_tag", "_profile",
			"_security", "_text", "_content", "_list", "_query", "_filter", "_type", "_since", "_at",
			"_outputFormat", "_typeFilter", "_getpages", "_getpagesoffset", "_bundletype", "_narrative",
			"_contained", "_containedType", "x", "y", "z", "foo", "bar", "baz", "qux", "a1", "a2", "a3", "b1",
			"b2", "b3", "c", "d", "e", "f", "g", "h");

	static List<String> random() {
		Random r = new Random(20261218L);
		String alphabet = "abcdefghijklmnopqrstuvwxyz_0123456789ABC:.-";
		List<String> out = new ArrayList<>();
		while (out.size() < 64) {
			int len = 1 + r.nextInt(8);
			StringBuilder b = new StringBuilder();
			for (int i = 0; i < len; i++) {
				b.append(alphabet.charAt(r.nextInt(alphabet.length())));
			}
			if (!out.contains(b.toString())) {
				out.add(b.toString());
			}
		}
		return out;
	}

	static List<String> collide() {
		List<String> out = new ArrayList<>();
		String[] blocks = {"Aa", "BB"};
		for (int i = 0; i < 16; i++) {
			StringBuilder b = new StringBuilder();
			for (int bit = 3; bit >= 0; bit--) {
				b.append(blocks[(i >> bit) & 1]);
			}
			out.add(b.toString());
		}
		for (String s : random()) {
			if (out.size() == 64) {
				break;
			}
			out.add(s);
		}
		return out;
	}

	static List<String> insert(List<String> theNames) {
		Map<String, Integer> m = new HashMap<>();
		for (String n : theNames) {
			m.put(n, 0);
		}
		return new ArrayList<>(m.keySet());
	}

	static List<String> copy(List<String> theNames) {
		Map<String, Integer> l = new LinkedHashMap<>();
		for (String n : theNames) {
			l.put(n, 0);
		}
		return new ArrayList<>(new HashMap<>(l).keySet());
	}

	static void write(Path theFile) throws IOException {
		StringBuilder b = new StringBuilder();
		b.append("{\"java.version\":").append(q(System.getProperty("java.version")));
		b.append(",\"java.vm.version\":").append(q(System.getProperty("java.vm.version")));
		b.append(",\"sequences\":{");
		Map<String, List<String>> seqs = new LinkedHashMap<>();
		seqs.put("realistic", REALISTIC);
		seqs.put("random", random());
		seqs.put("collide", collide());
		boolean firstSeq = true;
		for (Map.Entry<String, List<String>> e : seqs.entrySet()) {
			if (!firstSeq) {
				b.append(',');
			}
			firstSeq = false;
			List<String> names = e.getValue();
			b.append(q(e.getKey())).append(":{\"names\":").append(list(names)).append(",\"prefixes\":[");
			for (int n = 1; n <= names.size(); n++) {
				List<String> p = names.subList(0, n);
				if (n > 1) {
					b.append(',');
				}
				b.append("{\"n\":").append(n)
						.append(",\"insert\":").append(list(insert(p)))
						.append(",\"copy\":").append(list(copy(p)))
						.append('}');
			}
			b.append("]}");
		}
		b.append("}}\n");
		Files.createDirectories(theFile.getParent());
		Files.write(theFile, b.toString().getBytes(StandardCharsets.UTF_8));
		System.out.println("FREVO-PROBE HASHMAP-ORDER written to " + theFile);
	}

	private static String list(List<String> theValues) {
		StringBuilder b = new StringBuilder("[");
		for (int i = 0; i < theValues.size(); i++) {
			if (i > 0) {
				b.append(',');
			}
			b.append(q(theValues.get(i)));
		}
		return b.append(']').toString();
	}

	private static String q(String theValue) {
		StringBuilder b = new StringBuilder("\"");
		for (char c : theValue.toCharArray()) {
			if (c == '"' || c == '\\') {
				b.append('\\').append(c);
			} else if (c < 0x20) {
				b.append(String.format("\\u%04x", (int) c));
			} else {
				b.append(c);
			}
		}
		return b.append('"').toString();
	}
}
