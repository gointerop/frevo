package dev.frevo.harness.config;

import org.springframework.boot.context.properties.bind.DataObjectPropertyName;

import java.beans.Introspector;
import java.lang.reflect.Array;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.net.InetAddress;
import java.nio.charset.Charset;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

/**
 * The dump of Spring Boot's {@code ServerProperties} (add-server-skeleton, design.md section 5):
 * every bean property with a getter, by its canonical (dashed) name, recursing into Spring Boot's
 * own nested classes ({@code ServerProperties.Tomcat}, {@code ErrorProperties}, {@code Ssl},
 * {@code Session.Cookie}, ...). Values are written as JSON text where they are not JSON
 * types: a {@code Duration} or {@code DataSize} as its {@code toString} ({@code PT30S},
 * {@code 8192B}), a {@code Charset} by its name, an enum constant by its name, a character as a
 * one-character string, an {@code InetAddress} by {@code getHostAddress}; anything else as
 * {@code {"type": <class>, "text": <toString>}}. Sets are sorted; maps are keyed by
 * {@code String.valueOf} of the key.
 */
final class ServerDump {
	private ServerDump() {}

	static Map<String, Object> bean(Object o, String path, int depth) throws Exception {
		if (depth > 12) throw new IllegalStateException("too deep at " + path);
		Map<String, Object> out = new TreeMap<>();
		Method[] methods = o.getClass().getMethods();
		Arrays.sort(methods, java.util.Comparator.comparing((Method m) -> m.getName().startsWith("is") ? 0 : 1)
				.thenComparing(Method::getName));
		for (Method m : methods) {
			if (Modifier.isStatic(m.getModifiers()) || m.getParameterCount() != 0) continue;
			if (m.getDeclaringClass() == Object.class || m.getDeclaringClass() == Class.class) continue;
			if (m.getDeclaringClass().isEnum()) continue;
			String n = m.getName();
			String prop;
			if (n.startsWith("get") && n.length() > 3) prop = Introspector.decapitalize(n.substring(3));
			else if (n.startsWith("is") && n.length() > 2) prop = Introspector.decapitalize(n.substring(2));
			else continue;
			if (m.getReturnType() == void.class) continue;
			String name = DataObjectPropertyName.toDashedForm(prop);
			if (out.containsKey(name)) continue; // the get- getter, sorted after is-, does not replace it
			Object v;
			try {
				v = m.invoke(o);
			} catch (InvocationTargetException e) {
				out.put(name, Map.of("threw", String.valueOf(e.getCause())));
				continue;
			}
			out.put(name, value(v, path + "." + name, depth + 1));
		}
		return out;
	}

	static Object value(Object v, String path, int depth) throws Exception {
		if (v == null) return null;
		if (v instanceof Boolean) return v;
		if (v instanceof CharSequence) return v.toString();
		if (v instanceof Character c) return String.valueOf(c);
		if (v instanceof Integer || v instanceof Long || v instanceof Short || v instanceof Byte) return ((Number) v).longValue();
		if (v instanceof Number) return v.toString();
		if (v instanceof Enum<?> e) return e.name();
		if (v instanceof Charset c) return c.name();
		if (v instanceof InetAddress a) return a.getHostAddress();
		if (v instanceof java.time.Duration || v instanceof java.time.Period
				|| v instanceof org.springframework.util.unit.DataSize || v instanceof java.util.Locale
				|| v instanceof java.io.File || v instanceof java.nio.file.Path) {
			return v.toString();
		}
		if (v instanceof Class<?> c) return c.getName();
		if (v.getClass().isArray()) {
			List<Object> l = new ArrayList<>();
			for (int i = 0; i < Array.getLength(v); i++) l.add(value(Array.get(v, i), path + "[" + i + "]", depth + 1));
			return l;
		}
		if (v instanceof Set<?> s) {
			List<Object> l = new ArrayList<>();
			for (Object x : s) l.add(value(x, path + "[]", depth + 1));
			l.sort(java.util.Comparator.comparing(String::valueOf));
			return l;
		}
		if (v instanceof Collection<?> c) {
			List<Object> l = new ArrayList<>();
			int i = 0;
			for (Object x : c) l.add(value(x, path + "[" + (i++) + "]", depth + 1));
			return l;
		}
		if (v instanceof Map<?, ?> m) {
			Map<String, Object> out = new TreeMap<>();
			for (Map.Entry<?, ?> e : m.entrySet()) {
				out.put(String.valueOf(e.getKey()), value(e.getValue(), path + "." + e.getKey(), depth + 1));
			}
			return out;
		}
		if (v.getClass().getName().startsWith("org.springframework.boot.")) return bean(v, path, depth);
		Map<String, Object> other = new TreeMap<>();
		other.put("type", v.getClass().getName());
		other.put("text", String.valueOf(v));
		return other;
	}
}
