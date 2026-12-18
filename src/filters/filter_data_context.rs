use crate::flatbuffers::unsafe_tools::VerifiedFlatbufferMemory;
use crate::flatbuffers::unsafe_tools::fb_vector_to_domain_hash_pairs;
use crate::utils::{DomainHash, domain_hash_from_pair};
use std::collections::HashMap;

#[cfg(feature = "single-thread")]
pub(crate) type FilterDataContextRef = std::rc::Rc<FilterDataContext>;
#[cfg(not(feature = "single-thread"))]
pub(crate) type FilterDataContextRef = std::sync::Arc<FilterDataContext>;

// The struct is used to store the flatbuffer and supporting data
// for both network filter and cosmetic filters.
// Supposed to be stored via FilterDataContextRef to avoid copying the data.
pub(crate) struct FilterDataContext {
    pub(crate) memory: VerifiedFlatbufferMemory,
    pub(crate) unique_domains_hashes_map: HashMap<DomainHash, u32>,
    pub(crate) debug: bool,
}

impl FilterDataContext {
    pub(crate) fn new(memory: VerifiedFlatbufferMemory) -> FilterDataContextRef {
        // Reconstruct the unique_domains_hashes_map from the flatbuffer data
        let root = memory.root();
        let debug = root.debug();
        let mut unique_domains_hashes_map: HashMap<DomainHash, u32> = HashMap::new();
        for (index, pair) in fb_vector_to_domain_hash_pairs(root.unique_domains_hashes())
            .iter()
            .enumerate()
        {
            unique_domains_hashes_map.insert(domain_hash_from_pair(*pair), index as u32);
        }
        FilterDataContextRef::new(Self {
            memory,
            unique_domains_hashes_map,
            debug,
        })
    }
}
