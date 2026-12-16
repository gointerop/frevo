//! The iteration order of a `java.util.HashMap`, which is the order Spring Boot lists the
//! names of the command-line arguments (`CommandLineArgs.optionArgs`) and of the
//! environment (`System.getenv()`), and so the order the binder meets them.
//!
//! A `HashMap` iterates its table bucket by bucket; a bucket keeps insertion order, also
//! across resizes. The bucket of a key is `(h ^ (h >>> 16)) & (capacity - 1)`. The table
//! starts at the power of two at or above the initial capacity, doubles when the size
//! exceeds three quarters of it, and also doubles while it is below 64 when one bucket
//! reaches nine keys. At 64 and more such a bucket becomes a tree, whose iteration order
//! is not modelled (nine names in one bucket of a table of 64 or more).
//!
//! `System.getenv()` is a `HashMap` of `new HashMap<>(n + 3)` for `n` variables, filled
//! from the last variable to the first; a variable's hash is `Arrays.hashCode` of its
//! name's bytes (signed, starting at 1), as measured in the pinned image.
//!
//! This is not a port: no JDK code is reproduced. The order is the documented `HashMap`
//! layout, checked against `System.getenv()` recorded in the pinned image
//! (`testdata/getenv-order.jsonl`).

/// `String.hashCode()`.
pub(crate) fn string_hash(s: &str) -> i32 {
    s.encode_utf16()
        .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
}

/// The hash of an environment variable name: `Arrays.hashCode(byte[])` of its bytes.
pub(crate) fn environment_hash(s: &str) -> i32 {
    s.bytes().fold(1i32, |h, b| {
        h.wrapping_mul(31)
            .wrapping_add(i32::from(i8::from_ne_bytes([b])))
    })
}

fn bucket(hash: i32, capacity: usize) -> usize {
    let h = u32::from_ne_bytes(hash.to_ne_bytes());
    let spread = h ^ (h >> 16);
    usize::try_from(spread).unwrap_or(usize::MAX) & (capacity - 1)
}

/// The iteration order of distinct `keys` put in this order into a `HashMap` created with
/// `initial_capacity`; a repeated key keeps its first place.
pub(crate) fn iteration_order<'a>(
    keys: impl IntoIterator<Item = &'a str>,
    initial_capacity: usize,
    hash: fn(&str) -> i32,
) -> Vec<&'a str> {
    let mut capacity = initial_capacity.max(1).next_power_of_two();
    let mut buckets: Vec<Vec<(&str, i32)>> = vec![Vec::new(); capacity];
    let mut seen = std::collections::HashSet::new();
    let mut size = 0usize;
    let resize = |buckets: &mut Vec<Vec<(&'a str, i32)>>, capacity: &mut usize| {
        *capacity *= 2;
        let mut next: Vec<Vec<(&str, i32)>> = vec![Vec::new(); *capacity];
        for (key, h) in buckets.drain(..).flatten() {
            next[bucket(h, *capacity)].push((key, h));
        }
        *buckets = next;
    };
    for key in keys {
        if !seen.insert(key) {
            continue;
        }
        let h = hash(key);
        let b = bucket(h, capacity);
        buckets[b].push((key, h));
        if buckets[b].len() >= 9 && capacity < 64 {
            resize(&mut buckets, &mut capacity);
        }
        size += 1;
        if size > capacity / 4 * 3 {
            resize(&mut buckets, &mut capacity);
        }
    }
    buckets.into_iter().flatten().map(|(k, _)| k).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_hashes() {
        assert_eq!(string_hash(""), 0);
        assert_eq!(string_hash("Aa"), string_hash("BB"));
        assert_eq!(string_hash("hapi.fhir.default_page_size"), {
            // Computed with Java's String.hashCode.
            let mut h: i32 = 0;
            for c in "hapi.fhir.default_page_size".chars() {
                h = h.wrapping_mul(31).wrapping_add(c as i32);
            }
            h
        });
        assert_eq!(environment_hash(""), 1);
        assert_eq!(environment_hash("\u{e9}"), (31 + -61) * 31 + -87);
    }

    /// `System.getenv().keySet()` in the pinned image, against the order of
    /// `/proc/self/environ`, both recorded (`testdata/getenv-order.jsonl`).
    #[test]
    fn the_environment_order_matches_the_recorded_jvm() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/sources/testdata/getenv-order.jsonl"
        );
        let text = std::fs::read_to_string(path).expect("fixture");
        let mut cases = 0;
        for line in text.lines().filter(|l| !l.is_empty()) {
            let record: serde_json::Value = serde_json::from_str(line).expect("JSON");
            let environ: Vec<String> = record["environ"]
                .as_array()
                .expect("environ")
                .iter()
                .map(|e| {
                    let e = e.as_str().expect("entry");
                    e.split_once('=').map_or(e, |(n, _)| n).to_owned()
                })
                .collect();
            let keys: Vec<&str> = record["keys"]
                .as_array()
                .expect("keys")
                .iter()
                .map(|k| k.as_str().expect("key"))
                .collect();
            let order = iteration_order(
                environ.iter().rev().map(String::as_str),
                environ.len() + 3,
                environment_hash,
            );
            assert_eq!(order, keys);
            cases += 1;
        }
        assert!(cases >= 7);
    }
}
