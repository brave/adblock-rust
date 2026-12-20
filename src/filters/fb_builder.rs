//! Builder for creating flatbuffer with serialized engine.

use flatbuffers::WIPOffset;

use crate::filters::filter_data_context::DomainHashIndex;
use crate::flatbuffers::containers::flat_serialize::FlatBuilder;
use crate::flatbuffers::unsafe_tools::VerifiedFlatbufferMemory;
use crate::utils::Hash;

use super::flat::fb;

#[derive(Default)]
pub(crate) struct EngineFlatBuilder<'a> {
    fb_builder: flatbuffers::FlatBufferBuilder<'a>,
    unique_domains_hashes: Vec<Hash>,
    unique_domains_names: Vec<String>,
    unique_domains_index: DomainHashIndex,
}

impl<'a> EngineFlatBuilder<'a> {
    pub fn get_or_insert_unique_domain(&mut self, h: Hash, name: &str) -> u32 {
        let names = &self.unique_domains_names;
        if let Some(index) = self
            .unique_domains_index
            .get(h)
            .find(|&i| names[i as usize] == name)
        {
            return index;
        }
        let index = self.unique_domains_hashes.len() as u32;
        self.unique_domains_hashes.push(h);
        self.unique_domains_names.push(name.to_string());
        self.unique_domains_index.insert(h, index);
        index
    }

    pub fn finish(
        mut self,
        network_rules: flatbuffers::WIPOffset<
            flatbuffers::Vector<'a, flatbuffers::ForwardsUOffset<fb::NetworkFilterList<'a>>>,
        >,
        cosmetic_rules: WIPOffset<fb::CosmeticFilters<'_>>,
        source_info_vec: WIPOffset<
            flatbuffers::Vector<'a, flatbuffers::ForwardsUOffset<fb::SourceInfo<'a>>>,
        >,
        debug: bool,
    ) -> VerifiedFlatbufferMemory {
        let unique_domains_hashes =
            Some(self.fb_builder.create_vector(&self.unique_domains_hashes));
        let unique_domains_names = std::mem::take(&mut self.unique_domains_names);
        let unique_domains_names: Vec<_> = unique_domains_names
            .iter()
            .map(|s| self.fb_builder.create_string(s))
            .collect();
        let unique_domains_names = Some(self.fb_builder.create_vector(&unique_domains_names));
        let engine = fb::Engine::create(
            self.raw_builder(),
            &fb::EngineArgs {
                network_rules: Some(network_rules),
                unique_domains_hashes,
                cosmetic_filters: Some(cosmetic_rules),
                debug,
                source_info: Some(source_info_vec),
                unique_domains_names,
            },
        );
        self.raw_builder().finish(engine, None);
        VerifiedFlatbufferMemory::from_builder(self.into_raw_builder())
    }
}

impl<'a> FlatBuilder<'a> for EngineFlatBuilder<'a> {
    fn create_string(&mut self, s: &str) -> WIPOffset<&'a str> {
        self.fb_builder.create_string(s)
    }

    fn raw_builder(&mut self) -> &mut flatbuffers::FlatBufferBuilder<'a> {
        &mut self.fb_builder
    }

    fn into_raw_builder(self) -> flatbuffers::FlatBufferBuilder<'a> {
        self.fb_builder
    }
}
