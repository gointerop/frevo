import java.io.*;
import java.lang.reflect.*;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.util.*;
import org.springframework.boot.context.properties.bind.*;
import org.springframework.boot.context.properties.source.*;
import org.springframework.boot.diagnostics.FailureAnalysis;
import org.springframework.boot.diagnostics.FailureAnalyzer;
import org.springframework.core.ResolvableType;

public class ConvProbe {
  static Class<?> cls(String n) throws Exception {
    switch (n) {
      case "boolean": return boolean.class;
      case "int": return int.class;
      case "long": return long.class;
      case "byte": return byte.class;
      case "byte[]": return byte[].class;
      default: return Class.forName(n);
    }
  }
  static ResolvableType type(String t) throws Exception {
    if (t.startsWith("java.util.List<")) return ResolvableType.forClassWithGenerics(List.class, type(t.substring(15, t.length() - 1)));
    if (t.startsWith("java.util.Set<")) return ResolvableType.forClassWithGenerics(Set.class, type(t.substring(14, t.length() - 1)));
    return ResolvableType.forClass(cls(t));
  }
  static String unescape(String s) {
    StringBuilder b = new StringBuilder();
    for (int i = 0; i < s.length(); i++) {
      char c = s.charAt(i);
      if (c == '\\' && i + 1 < s.length()) {
        char n = s.charAt(++i);
        if (n == 'u') { b.append((char) Integer.parseInt(s.substring(i + 1, i + 5), 16)); i += 4; }
        else if (n == 'n') b.append('\n'); else if (n == 't') b.append('\t'); else b.append(n);
      } else b.append(c);
    }
    return b.toString();
  }
  static String escape(String s) {
    StringBuilder b = new StringBuilder();
    for (char c : s.toCharArray()) {
      if (c == '\\') b.append("\\\\"); else if (c == '\n') b.append("\\n"); else if (c == '\t') b.append("\\t");
      else if (c < 0x20 || c > 0x7e) b.append(String.format("\\u%04x", (int) c)); else b.append(c);
    }
    return b.toString();
  }
  static Object value(String kind, String v) {
    switch (kind) {
      case "string": return v;
      case "int": return Integer.valueOf(v);
      case "long": return Long.valueOf(v);
      case "bigint": return new BigInteger(v);
      case "double": return Double.valueOf(v);
      case "bool": return Boolean.valueOf(v);
      case "bytes": { String[] p = v.isEmpty() ? new String[0] : v.split(","); byte[] r = new byte[p.length]; for (int i = 0; i < p.length; i++) r[i] = Byte.parseByte(p[i]); return r; }
      case "emptylist": return new ArrayList<>();
      case "emptymap": return new LinkedHashMap<>();
      case "date": return new Date(Long.parseLong(v));
      default: throw new IllegalArgumentException(kind);
    }
  }
  static String render(Object o) {
    if (o == null) return "null";
    if (o instanceof byte[] b) return Arrays.toString(b);
    if (o instanceof Collection<?> c) { StringBuilder s = new StringBuilder("["); boolean first = true; for (Object e : c) { if (!first) s.append(", "); first = false; s.append(render(e)); } return s.append("]").toString(); }
    if (o instanceof Enum<?> e) return e.name();
    return o.getClass().getSimpleName() + ":" + o;
  }
  public static void main(String[] a) throws Exception {
    Class<?> an = Class.forName("org.springframework.boot.diagnostics.analyzer.BindFailureAnalyzer");
    Constructor<?> ctor = an.getDeclaredConstructor(); ctor.setAccessible(true);
    FailureAnalyzer analyzer = (FailureAnalyzer) ctor.newInstance();
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
    PrintStream out = new PrintStream(System.out, true, StandardCharsets.UTF_8);
    String line;
    while ((line = in.readLine()) != null) {
      if (line.isEmpty() || line.startsWith("#")) continue;
      String[] f = line.split("\t", 3);
      String result;
      try {
        Object v = value(f[1], unescape(f[2]));
        Map<String, Object> m = new HashMap<>(); m.put("x", v);
        Binder binder = new Binder(new MapConfigurationPropertySource(m));
        BindResult<?> r = binder.bind("x", Bindable.of(type(f[0])));
        result = r.isBound() ? "ok\t" + render(r.get()) : "unbound";
      } catch (BindException ex) {
        FailureAnalysis fa = analyzer.analyze(ex);
        String d = fa.getDescription();
        String reason = d.substring(d.indexOf("Reason: ") + 8);
        String act = fa.getAction();
        String vals = act.contains("valid:") ? act.substring(act.indexOf("valid:") + 6).trim().replaceAll("\\s+", ",") : "";
        result = "fail\t" + reason + "\t" + vals;
      }
      out.println(f[0] + "\t" + f[1] + "\t" + f[2] + "\t" + escape(result));
    }
  }
}
