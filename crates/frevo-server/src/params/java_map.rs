// The iteration order of `java.util.HashMap<String, ?>` as the JVM of the pinned HAPI FHIR
// 8.12.0 image (Java 21) shows it, reproduced from its observable behaviour and checked against
// the table that JVM wrote (`harness/server-probe/hashmap-order.json`, server.params.004).
// No JDK code is translated.

//! A model of the bucket structure of a Java `HashMap` with `String` keys, kept only to
//! know the order in which the JVM iterates a map HAPI shows (server.params.004).
//!
//! The model keeps what decides the order and nothing else: the table size and its growth,
//! the bins, the order of the nodes of each bin, and, for a bin of many colliding names, the
//! red-black tree the JVM turns it into (a tree bin's iteration order follows its insertion
//! path in the tree, and its root is moved to the front). Values are the caller's ids.

use std::cmp::Ordering;
use std::collections::HashMap;

/// The table size of a map created empty, before its first insertion.
const DEFAULT_CAPACITY: usize = 16;
/// The load factor of every map HAPI builds (0.75).
const LOAD_NUM: usize = 3;
const LOAD_DEN: usize = 4;
/// A list bin that reaches this many nodes becomes a tree bin (or the table grows).
const TREEIFY_THRESHOLD: usize = 8;
/// A tree bin that a resize leaves with this many nodes or fewer is a list again.
const UNTREEIFY_THRESHOLD: usize = 6;
/// Below this table size a bin that would become a tree grows the table instead.
const MIN_TREEIFY_CAPACITY: usize = 64;

/// Java `String.hashCode` over the string's UTF-16 code units.
#[must_use]
pub fn string_hash_code(s: &str) -> i32 {
    s.encode_utf16()
        .fold(0i32, |h, u| h.wrapping_mul(31).wrapping_add(i32::from(u)))
}

/// The hash a Java `HashMap` stores for a key: the key's hash with its high half folded into
/// its low half.
#[must_use]
pub fn spread(h: i32) -> i32 {
    h ^ ((h as u32) >> 16) as i32
}

/// Java `String.compareTo`: lexicographic over UTF-16 code units.
fn compare_java(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

#[derive(Debug, Clone)]
struct Node {
    key: String,
    hash: i32,
    id: usize,
    // tree links, meaningful while the node's bin is a tree bin
    parent: Option<usize>,
    left: Option<usize>,
    right: Option<usize>,
    red: bool,
}

#[derive(Debug, Clone, Default)]
struct Bin {
    /// The nodes in iteration order.
    order: Vec<usize>,
    /// The tree root, for a tree bin.
    root: Option<usize>,
}

/// The bucket structure of one Java `HashMap<String, ?>`.
#[derive(Debug, Clone, Default)]
pub struct JavaHashMap {
    nodes: Vec<Node>,
    bins: Vec<Bin>,
    threshold: usize,
    present: HashMap<String, usize>,
}

impl JavaHashMap {
    /// `new HashMap<>()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `new HashMap<>(m)` for a map `m` of `size` entries, before its entries are put: the
    /// table is sized at once for `size` entries (the smallest power of two not below
    /// `ceil(size / 0.75)`).
    #[must_use]
    pub fn presized_copy(size: usize) -> Self {
        let mut map = Self::new();
        if size > 0 {
            let wanted = (size * LOAD_DEN).div_ceil(LOAD_NUM);
            map.threshold = wanted.next_power_of_two();
        }
        map
    }

    /// The number of keys.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the map is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// The id of `key`, if present.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<usize> {
        self.present.get(key).map(|&n| self.nodes[n].id)
    }

    /// `put` (and `putIfAbsent`): a new key is appended to its bin. Returns the id already
    /// held for the key, leaving the map unchanged, or `None` when the key was added.
    pub fn put(&mut self, key: &str, id: usize) -> Option<usize> {
        if let Some(existing) = self.get(key) {
            return Some(existing);
        }
        if self.bins.is_empty() {
            self.grow();
        }
        let n = self.new_node(key, id);
        let b = self.bin_of(self.nodes[n].hash);
        if self.bins[b].root.is_some() {
            self.tree_insert(b, n);
        } else {
            let before = self.bins[b].order.len();
            self.bins[b].order.push(n);
            if before >= TREEIFY_THRESHOLD {
                self.treeify_bin(b);
            }
        }
        if self.nodes.len() > self.threshold {
            self.grow();
        }
        None
    }

    /// `computeIfAbsent`: the table grows first when the map is already over its threshold
    /// (whether or not the key is present), and a new key goes to the front of its bin.
    /// Returns the id already held for the key, or `None` when the key was added.
    pub fn compute_if_absent(&mut self, key: &str, id: usize) -> Option<usize> {
        if self.bins.is_empty() || self.nodes.len() > self.threshold {
            self.grow();
        }
        if let Some(existing) = self.get(key) {
            return Some(existing);
        }
        let n = self.new_node(key, id);
        let b = self.bin_of(self.nodes[n].hash);
        if self.bins[b].root.is_some() {
            self.tree_insert(b, n);
        } else {
            let before = self.bins[b].order.len();
            self.bins[b].order.insert(0, n);
            if before + 1 >= TREEIFY_THRESHOLD {
                self.treeify_bin(b);
            }
        }
        None
    }

    /// The ids in the map's iteration order.
    #[must_use]
    pub fn iteration_order(&self) -> Vec<usize> {
        self.bins
            .iter()
            .flat_map(|bin| bin.order.iter().map(|&n| self.nodes[n].id))
            .collect()
    }

    fn new_node(&mut self, key: &str, id: usize) -> usize {
        let n = self.nodes.len();
        self.nodes.push(Node {
            key: key.to_owned(),
            hash: spread(string_hash_code(key)),
            id,
            parent: None,
            left: None,
            right: None,
            red: false,
        });
        self.present.insert(key.to_owned(), n);
        n
    }

    fn bin_of(&self, hash: i32) -> usize {
        (hash as u32 as usize) & (self.bins.len() - 1)
    }

    /// Doubles the table (or allocates it), redistributing every bin in order.
    fn grow(&mut self) {
        let old_cap = self.bins.len();
        let new_cap;
        let new_threshold;
        if old_cap > 0 {
            new_cap = old_cap * 2;
            new_threshold = if old_cap >= DEFAULT_CAPACITY {
                self.threshold * 2
            } else {
                new_cap * LOAD_NUM / LOAD_DEN
            };
        } else if self.threshold > 0 {
            new_cap = self.threshold;
            new_threshold = new_cap * LOAD_NUM / LOAD_DEN;
        } else {
            new_cap = DEFAULT_CAPACITY;
            new_threshold = DEFAULT_CAPACITY * LOAD_NUM / LOAD_DEN;
        }
        self.threshold = new_threshold;
        let old = std::mem::replace(&mut self.bins, vec![Bin::default(); new_cap]);
        for (j, bin) in old.into_iter().enumerate() {
            if bin.order.is_empty() {
                continue;
            }
            let (lo, hi): (Vec<usize>, Vec<usize>) = bin
                .order
                .iter()
                .partition(|&&n| (self.nodes[n].hash as u32 as usize) & old_cap == 0);
            if bin.root.is_none() || bin.order.len() == 1 {
                self.bins[j].order = lo;
                self.bins[j + old_cap].order = hi;
                continue;
            }
            // a tree bin splits in its iteration order
            let both = !lo.is_empty() && !hi.is_empty();
            for (target, half) in [(j, lo), (j + old_cap, hi)] {
                if half.is_empty() {
                    continue;
                }
                let count = half.len();
                self.bins[target].order = half;
                if count <= UNTREEIFY_THRESHOLD {
                    self.bins[target].root = None;
                } else if both {
                    self.treeify(target);
                } else {
                    // every node moved together: the tree is kept as it is
                    self.bins[target].root = bin.root;
                }
            }
        }
    }

    /// A list bin that became too long: the table grows while it is small, else the bin
    /// becomes a tree.
    fn treeify_bin(&mut self, b: usize) {
        if self.bins.len() < MIN_TREEIFY_CAPACITY {
            self.grow();
        } else {
            self.treeify(b);
        }
    }

    /// Builds bin `b`'s tree from its nodes in iteration order, then moves the root to the
    /// front of the bin.
    fn treeify(&mut self, b: usize) {
        let order = self.bins[b].order.clone();
        let mut root: Option<usize> = None;
        for &x in &order {
            self.nodes[x].left = None;
            self.nodes[x].right = None;
            self.nodes[x].parent = None;
            match root {
                None => {
                    self.nodes[x].red = false;
                    root = Some(x);
                }
                Some(r) => {
                    let parent = self.descend(r, x);
                    self.attach(parent, x);
                    root = Some(self.rebalance(r, x));
                }
            }
        }
        self.bins[b].root = root;
        if let Some(r) = root {
            self.move_to_front(b, r);
        }
    }

    /// Inserts node `x` into tree bin `b`: below its leaf parent in the tree, and right after
    /// that parent in the bin's iteration order; the new root then moves to the front.
    fn tree_insert(&mut self, b: usize, x: usize) {
        let root = self.bins[b].root.expect("a tree bin");
        let parent = self.descend(root, x);
        self.attach(parent, x);
        let at = self.bins[b]
            .order
            .iter()
            .position(|&n| n == parent)
            .expect("the parent is in the bin");
        self.bins[b].order.insert(at + 1, x);
        let root = self.rebalance(root, x);
        self.bins[b].root = Some(root);
        self.move_to_front(b, root);
    }

    /// Whether `x` goes left of `p`: by stored hash (signed), then by key.
    fn goes_left(&self, x: usize, p: usize) -> bool {
        let (hx, hp) = (self.nodes[x].hash, self.nodes[p].hash);
        match hp.cmp(&hx) {
            Ordering::Greater => true,
            Ordering::Less => false,
            Ordering::Equal => compare_java(&self.nodes[x].key, &self.nodes[p].key).is_le(),
        }
    }

    /// The leaf under which `x` is attached, descending from `root`.
    fn descend(&self, root: usize, x: usize) -> usize {
        let mut p = root;
        loop {
            let next = if self.goes_left(x, p) {
                self.nodes[p].left
            } else {
                self.nodes[p].right
            };
            match next {
                Some(n) => p = n,
                None => return p,
            }
        }
    }

    fn attach(&mut self, parent: usize, x: usize) {
        self.nodes[x].parent = Some(parent);
        self.nodes[x].left = None;
        self.nodes[x].right = None;
        if self.goes_left(x, parent) {
            self.nodes[parent].left = Some(x);
        } else {
            self.nodes[parent].right = Some(x);
        }
    }

    fn move_to_front(&mut self, b: usize, root: usize) {
        let order = &mut self.bins[b].order;
        if order.first() != Some(&root) {
            if let Some(at) = order.iter().position(|&n| n == root) {
                order.remove(at);
            }
            order.insert(0, root);
        }
    }

    /// The red-black fix-up after inserting the red node `x`; returns the root.
    fn rebalance(&mut self, mut root: usize, mut x: usize) -> usize {
        self.nodes[x].red = true;
        loop {
            let Some(xp) = self.nodes[x].parent else {
                self.nodes[x].red = false;
                return x;
            };
            if !self.nodes[xp].red {
                return root;
            }
            let Some(xpp) = self.nodes[xp].parent else {
                return root;
            };
            let parent_is_left = self.nodes[xpp].left == Some(xp);
            let uncle = if parent_is_left {
                self.nodes[xpp].right
            } else {
                self.nodes[xpp].left
            };
            if let Some(u) = uncle.filter(|&u| self.nodes[u].red) {
                self.nodes[u].red = false;
                self.nodes[xp].red = false;
                self.nodes[xpp].red = true;
                x = xpp;
                continue;
            }
            let mut xp = xp;
            let inner = if parent_is_left {
                self.nodes[xp].right == Some(x)
            } else {
                self.nodes[xp].left == Some(x)
            };
            if inner {
                x = xp;
                root = if parent_is_left {
                    self.rotate_left(root, x)
                } else {
                    self.rotate_right(root, x)
                };
                xp = self.nodes[x].parent.expect("rotated under its parent");
            }
            self.nodes[xp].red = false;
            if let Some(xpp) = self.nodes[xp].parent {
                self.nodes[xpp].red = true;
                root = if parent_is_left {
                    self.rotate_right(root, xpp)
                } else {
                    self.rotate_left(root, xpp)
                };
            }
        }
    }

    fn rotate_left(&mut self, mut root: usize, p: usize) -> usize {
        let Some(r) = self.nodes[p].right else {
            return root;
        };
        let rl = self.nodes[r].left;
        self.nodes[p].right = rl;
        if let Some(rl) = rl {
            self.nodes[rl].parent = Some(p);
        }
        let pp = self.nodes[p].parent;
        self.nodes[r].parent = pp;
        match pp {
            None => {
                root = r;
                self.nodes[r].red = false;
            }
            Some(pp) if self.nodes[pp].left == Some(p) => self.nodes[pp].left = Some(r),
            Some(pp) => self.nodes[pp].right = Some(r),
        }
        self.nodes[r].left = Some(p);
        self.nodes[p].parent = Some(r);
        root
    }

    fn rotate_right(&mut self, mut root: usize, p: usize) -> usize {
        let Some(l) = self.nodes[p].left else {
            return root;
        };
        let lr = self.nodes[l].right;
        self.nodes[p].left = lr;
        if let Some(lr) = lr {
            self.nodes[lr].parent = Some(p);
        }
        let pp = self.nodes[p].parent;
        self.nodes[l].parent = pp;
        match pp {
            None => {
                root = l;
                self.nodes[l].red = false;
            }
            Some(pp) if self.nodes[pp].right == Some(p) => self.nodes[pp].right = Some(l),
            Some(pp) => self.nodes[pp].left = Some(l),
        }
        self.nodes[l].right = Some(p);
        self.nodes[p].parent = Some(l);
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn table() -> Value {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../harness/server-probe/hashmap-order.json");
        serde_json::from_str(&std::fs::read_to_string(p).expect("the JVM table")).expect("JSON")
    }

    fn put_order(names: &[&str]) -> Vec<String> {
        let mut m = JavaHashMap::new();
        for (i, n) in names.iter().enumerate() {
            m.put(n, i);
        }
        m.iteration_order()
            .into_iter()
            .map(|i| names[i].to_owned())
            .collect()
    }

    fn copy_order(names: &[&str]) -> Vec<String> {
        let mut m = JavaHashMap::presized_copy(names.len());
        for (i, n) in names.iter().enumerate() {
            m.put(n, i);
        }
        m.iteration_order()
            .into_iter()
            .map(|i| names[i].to_owned())
            .collect()
    }

    #[test]
    fn hash_codes_are_java_s() {
        assert_eq!(string_hash_code(""), 0);
        assert_eq!(string_hash_code("a"), 97);
        assert_eq!(string_hash_code("Aa"), string_hash_code("BB"));
        assert_eq!(string_hash_code("_count"), -1_480_346_608);
        // a supplementary character hashes as its two UTF-16 units
        assert_eq!(
            string_hash_code("\u{1F600}"),
            0xD83D_i32.wrapping_mul(31).wrapping_add(0xDE00)
        );
    }

    // covers: server.params.004
    #[test]
    fn put_and_copy_orders_match_the_jvm_table() {
        let t = table();
        let mut checked = 0;
        for (seq, s) in t["sequences"].as_object().expect("sequences") {
            let all: Vec<&str> = s["names"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap())
                .collect();
            for p in s["prefixes"].as_array().unwrap() {
                let n = usize::try_from(p["n"].as_u64().unwrap()).unwrap();
                let names = &all[..n];
                for (key, got) in [("insert", put_order(names)), ("copy", copy_order(names))] {
                    let want: Vec<String> = p[key]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap().to_owned())
                        .collect();
                    assert_eq!(got, want, "{seq} n={n} {key}");
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 3 * 64 * 2);
    }
}
