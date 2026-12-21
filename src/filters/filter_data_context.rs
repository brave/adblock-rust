use crate::flatbuffers::unsafe_tools::VerifiedFlatbufferMemory;
use crate::utils::Hash;
use std::collections::HashMap;
use std::collections::hash_map::Entry;

/// Maps a domain hash to the indices of unique domains with that hash.
/// Distinct names sharing a hash are rare, so all but the first go in a side list.
#[derive(Default)]
pub(crate) struct DomainHashIndex {
    first: HashMap<Hash, u32>,
    collisions: Vec<(Hash, u32)>,
}

impl DomainHashIndex {
    pub(crate) fn insert(&mut self, hash: Hash, index: u32) {
        match self.first.entry(hash) {
            Entry::Vacant(e) => {
                e.insert(index);
            }
            Entry::Occupied(_) => self.collisions.push((hash, index)),
        }
    }

    pub(crate) fn get(&self, hash: Hash) -> impl Iterator<Item = u32> + '_ {
        self.first.get(&hash).copied().into_iter().chain(
            self.collisions
                .iter()
                .filter(move |(h, _)| *h == hash)
                .map(|(_, i)| *i),
        )
    }
}

/// Whether `name` is `host` or one of its parent domains.
fn is_host_or_parent(host: &str, name: &str) -> bool {
    host.strip_suffix(name)
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

#[cfg(feature = "single-thread")]
pub(crate) type FilterDataContextRef = std::rc::Rc<FilterDataContext>;
#[cfg(not(feature = "single-thread"))]
pub(crate) type FilterDataContextRef = std::sync::Arc<FilterDataContext>;

// The struct is used to store the flatbuffer and supporting data
// for both network filter and cosmetic filters.
// Supposed to be stored via FilterDataContextRef to avoid copying the data.
pub(crate) struct FilterDataContext {
    pub(crate) memory: VerifiedFlatbufferMemory,
    unique_domains: DomainHashIndex,
    pub(crate) debug: bool,
}

impl FilterDataContext {
    pub(crate) fn new(memory: VerifiedFlatbufferMemory) -> FilterDataContextRef {
        // Reconstruct the unique_domains_hashes_map from the flatbuffer data
        let root = memory.root();
        let debug = root.debug();
        let mut unique_domains = DomainHashIndex::default();
        for (index, hash) in root.unique_domains_hashes().iter().enumerate() {
            unique_domains.insert(hash, index as u32);
        }
        FilterDataContextRef::new(Self {
            memory,
            unique_domains,
            debug,
        })
    }

    /// Returns the index of the unique domain with `hash` whose name is `host`
    /// or one of its parent domains. Comparing names rejects hash collisions.
    pub(crate) fn domain_index(&self, hash: Hash, host: &str) -> Option<u32> {
        let names = self.memory.root().unique_domains_names();
        // Bounds check: a malformed DAT may have fewer names than hashes.
        self.unique_domains
            .get(hash)
            .find(|&i| (i as usize) < names.len() && is_host_or_parent(host, names.get(i as usize)))
    }
}
