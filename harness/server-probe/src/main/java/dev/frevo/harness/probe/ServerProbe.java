package dev.frevo.harness.probe;

import ca.uhn.fhir.rest.server.IResourceProvider;
import ca.uhn.fhir.rest.server.RestfulServer;
import ca.uhn.fhir.rest.server.method.IMethodBinding;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import org.springframework.context.ApplicationListener;
import org.springframework.context.event.ContextRefreshedEvent;
import org.springframework.stereotype.Component;
import org.yaml.snakeyaml.Yaml;

/**
 * The server probe (add-server-skeleton, design.md section 9; server.oracle.002).
 *
 * <p>Loaded into the pinned image's own {@code Application} through
 * {@code hapi.fhir.custom-bean-packages=dev.frevo.harness.probe} from {@code /app/extra-classes/}.
 * When the context has refreshed (the embedded Tomcat has started and, because the starter's
 * servlet registration sets {@code loadOnStartup(1)}, {@code RestfulServer.init()} has run), it
 * unregisters from {@code RestfulServer} every resource provider, plain provider and interceptor
 * whose class {@code wiring.yaml} does not list, keeps the conformance provider, and, for
 * {@code paging_provider: none}, sets the paging provider to {@code null}. It then prints the
 * wiring before and after, and the line {@code FREVO-PROBE READY}, which the runner waits for.
 *
 * <p>It also writes, once, the JVM's {@code java.util.HashMap} iteration order for the name sets
 * of the parameter unit tests (server.params.004) to {@code /tmp/frevo-probe/hashmap-order.json}.
 *
 * <p>The wiring file is {@code $FREVO_PROBE_WIRING}, default {@code /app/probe/wiring.yaml}.
 * With {@code keep_all: true} nothing is removed: the probe's self-test (server.oracle.003).
 */
@Component
public class ServerProbe implements ApplicationListener<ContextRefreshedEvent> {

	private final RestfulServer myServer;
	private volatile boolean myDone;

	public ServerProbe(RestfulServer theServer) {
		myServer = theServer;
	}

	@Override
	public synchronized void onApplicationEvent(ContextRefreshedEvent theEvent) {
		if (myDone) {
			return;
		}
		myDone = true;
		try {
			apply();
			HashMapOrder.write(Path.of("/tmp/frevo-probe/hashmap-order.json"));
		} catch (Exception e) {
			System.out.println("FREVO-PROBE FAILED " + e);
			e.printStackTrace(System.out);
			// A probe that cannot apply its wiring must not answer as if it had.
			Runtime.getRuntime().halt(97);
		}
	}

	@SuppressWarnings("unchecked")
	private void apply() throws IOException {
		String file = System.getenv().getOrDefault("FREVO_PROBE_WIRING", "/app/probe/wiring.yaml");
		Map<String, Object> wiring;
		try (InputStream in = Files.newInputStream(Path.of(file))) {
			wiring = new Yaml().load(in);
		}
		boolean keepAll = Boolean.TRUE.equals(wiring.get("keep_all"));
		List<String> providers = (List<String>) wiring.getOrDefault("providers", List.of());
		List<String> interceptors = (List<String>) wiring.getOrDefault("interceptors", List.of());
		String conformance = (String) wiring.get("conformance_provider");
		Object paging = wiring.get("paging_provider");

		report("before");

		Object conf = myServer.getServerConformanceProvider();
		if (conformance != null && (conf == null || !conf.getClass().getName().equals(conformance))) {
			throw new IllegalStateException("conformance provider is "
					+ (conf == null ? "null" : conf.getClass().getName()) + ", wiring.yaml expects " + conformance);
		}
		if (!keepAll) {
			List<Object> drop = new ArrayList<>();
			for (IResourceProvider p : new ArrayList<>(myServer.getResourceProviders())) {
				if (!providers.contains(p.getClass().getName())) {
					drop.add(p);
				}
			}
			for (Object p : new ArrayList<>(myServer.getPlainProviders())) {
				if (p != conf && !providers.contains(p.getClass().getName())) {
					drop.add(p);
				}
			}
			myServer.unregisterProviders(drop);
			// RestfulServer.removeResourceMethods drops only the bindings of named resource
			// types: the server-level and global bindings of a plain provider (transaction,
			// history-system, the system operations) stay registered and would still be routed
			// and advertised. They are removed here, by provider identity.
			Set<Object> dropped = Collections.newSetFromMap(new IdentityHashMap<>());
			dropped.addAll(drop);
			myServer.getServerBindings().removeIf(b -> dropped.contains(b.getProvider()));
			globalBindings().removeIf(b -> dropped.contains(b.getProvider()));
			for (Object i : new ArrayList<>(myServer.getInterceptorService().getAllRegisteredInterceptors())) {
				if (!interceptors.contains(i.getClass().getName())) {
					myServer.getInterceptorService().unregisterInterceptor(i);
				}
			}
			if ("none".equals(paging)) {
				myServer.setPagingProvider(null);
			}
		}

		report("after");
		System.out.println("FREVO-PROBE READY wiring=" + file + " keep_all=" + keepAll);
		System.out.flush();
	}

	@SuppressWarnings("unchecked")
	private List<IMethodBinding> globalBindings() {
		try {
			Method m = RestfulServer.class.getDeclaredMethod("getGlobalBindings");
			m.setAccessible(true);
			return (List<IMethodBinding>) m.invoke(myServer);
		} catch (ReflectiveOperationException e) {
			throw new IllegalStateException("RestfulServer.getGlobalBindings", e);
		}
	}

	private void report(String theWhen) {
		Collection<String> rp = new TreeSet<>();
		myServer.getResourceProviders().forEach(p -> rp.add(p.getClass().getName()));
		Collection<String> pp = new TreeSet<>();
		myServer.getPlainProviders().forEach(p -> pp.add(p.getClass().getName()));
		List<String> ic = new ArrayList<>();
		myServer.getInterceptorService().getAllRegisteredInterceptors().forEach(i -> ic.add(i.getClass().getName()));
		Object conf = myServer.getServerConformanceProvider();
		System.out.println("FREVO-PROBE WIRING " + theWhen
				+ " resource_providers=" + rp.size() + " " + rp
				+ " plain_providers=" + pp
				+ " server_bindings=" + myServer.getServerBindings().size()
				+ " global_bindings=" + globalBindings().size()
				+ " interceptors=" + ic
				+ " conformance_provider=" + (conf == null ? "null" : conf.getClass().getName())
				+ " paging_provider=" + (myServer.getPagingProvider() == null
						? "null" : myServer.getPagingProvider().getClass().getName()));
		System.out.flush();
	}

	static String utf8(byte[] theBytes) {
		return new String(theBytes, StandardCharsets.UTF_8);
	}
}
