//! Provides API to prepare and serialize cosmetic filter rules to a flatbuffer.
//! To build the struct, use `CosmeticFilterCacheBuilder`.
//! To use the serialized rules, use `CosmeticFilterCache`.

use crate::cosmetic_filter_cache::ProceduralOrActionFilter;
use crate::cosmetic_filter_utils::SpecificFilterType;
use crate::cosmetic_filter_utils::{encode_script_with_permission, key_from_selector};
use crate::filters::cosmetic::{CosmeticFilter, CosmeticFilterMask, CosmeticFilterOperator};
use crate::filters::fb_builder::EngineFlatBuilder;
use crate::filters::flatbuffer_generated::fb;
use crate::flatbuffers::containers::hash_map::HashMapBuilder;
use crate::flatbuffers::containers::hash_set::HashSetBuilder;

use crate::flatbuffers::containers::flat_serialize::{
    FlatBuilder, FlatSerialize, serialize_vec_opt,
};

use crate::utils::Hash;

use std::collections::{HashMap, HashSet};

use flatbuffers::WIPOffset;

/// Accumulates hostname-specific rules for a single domain before building HostnameSpecificRules
/// Note: hide and inject_script are now handled separately at the top level
/// See HostnameSpecificRules declaration for more details.
#[derive(Default)]
struct HostnameRule<'a> {
    unhide: Vec<WIPOffset<&'a str>>,
    uninject_script: Vec<WIPOffset<&'a str>>,
    procedural_action: Vec<WIPOffset<&'a str>>,
    procedural_action_exception: Vec<WIPOffset<&'a str>>,
}

impl<'a> FlatSerialize<'a, EngineFlatBuilder<'a>> for HostnameRule<'a> {
    type Output = WIPOffset<fb::HostnameSpecificRules<'a>>;

    fn serialize(
        value: Self,
        builder: &mut EngineFlatBuilder<'a>,
    ) -> flatbuffers::WIPOffset<fb::HostnameSpecificRules<'a>> {
        let unhide = serialize_vec_opt(value.unhide, builder);
        let uninject_script = serialize_vec_opt(value.uninject_script, builder);
        let procedural_action = serialize_vec_opt(value.procedural_action, builder);
        let procedural_action_exception =
            serialize_vec_opt(value.procedural_action_exception, builder);

        fb::HostnameSpecificRules::create(
            builder.raw_builder(),
            &fb::HostnameSpecificRulesArgs {
                unhide,
                uninject_script,
                procedural_action,
                procedural_action_exception,
            },
        )
    }
}

#[derive(Default, Clone)]
struct StringVector(Vec<String>);

/// Hash-keyed multimap that also stores the hostname each entry belongs to,
/// so lookups can reject hash collisions.
#[derive(Default)]
struct NamedMultiMapBuilder<'a> {
    entries: Vec<(Hash, WIPOffset<&'a str>, WIPOffset<&'a str>)>,
}

struct NamedMultiMapOutput<'a> {
    keys: WIPOffset<flatbuffers::Vector<'a, Hash>>,
    names: WIPOffset<flatbuffers::Vector<'a, flatbuffers::ForwardsUOffset<&'a str>>>,
    values: WIPOffset<flatbuffers::Vector<'a, flatbuffers::ForwardsUOffset<&'a str>>>,
}

impl<'a> NamedMultiMapBuilder<'a> {
    fn finish(mut self, builder: &mut EngineFlatBuilder<'a>) -> NamedMultiMapOutput<'a> {
        // Stable sort keeps insertion order within a hash, as FlatMultiMapBuilder does.
        self.entries.sort_by_key(|(hash, _, _)| *hash);
        let keys: Vec<_> = self.entries.iter().map(|e| e.0).collect();
        let names: Vec<_> = self.entries.iter().map(|e| e.1).collect();
        let values: Vec<_> = self.entries.iter().map(|e| e.2).collect();
        let raw = builder.raw_builder();
        NamedMultiMapOutput {
            keys: raw.create_vector(&keys),
            names: raw.create_vector(&names),
            values: raw.create_vector(&values),
        }
    }
}

/// Returns the name stored for `hash` in a rule's `location_names`. An empty
/// name never matches a request label, so a missing entry fails closed.
fn location_name(rule: &CosmeticFilter, hash: Hash) -> &str {
    rule.location_names
        .binary_search_by_key(&hash, |(h, _)| *h)
        .map(|i| rule.location_names[i].1.as_str())
        .unwrap_or("")
}

#[derive(Default)]
pub(crate) struct CosmeticFilterCacheBuilder<'a> {
    simple_class_rules: HashSetBuilder<String>,
    simple_id_rules: HashSetBuilder<String>,
    misc_generic_selectors: HashSet<String>,
    complex_class_rules: HashMapBuilder<String, StringVector>,
    complex_id_rules: HashMapBuilder<String, StringVector>,

    hostname_hide: NamedMultiMapBuilder<'a>,
    hostname_inject_script: NamedMultiMapBuilder<'a>,

    specific_rules: HashMap<(Hash, String), HostnameRule<'a>>,

    /// Deduplicates hostname strings across all of the maps above.
    name_offsets: HashMap<String, WIPOffset<&'a str>>,
}

impl<'a> CosmeticFilterCacheBuilder<'a> {
    pub fn add_filter(&mut self, rule: CosmeticFilter, builder: &mut EngineFlatBuilder<'a>) {
        if rule.has_hostname_constraint() {
            if let Some(generic_rule) = rule.hidden_generic_rule() {
                self.add_generic_filter(generic_rule);
            }
            self.store_hostname_rule(rule, builder);
        } else {
            self.add_generic_filter(rule);
        }
    }

    /// Add a filter, assuming it has already been determined to be a generic rule
    fn add_generic_filter(&mut self, rule: CosmeticFilter) {
        let selector = match rule.plain_css_selector() {
            Some(s) => s.to_string(),
            None => {
                // Procedural cosmetic filters cannot be generic.
                // Silently ignoring this filter.
                return;
            }
        };

        if selector.starts_with('.') {
            if let Some(key) = key_from_selector(&selector) {
                assert!(key.starts_with('.'));
                let class = key[1..].to_string();
                if key == selector {
                    self.simple_class_rules.insert(class);
                } else {
                    let selectors = self
                        .complex_class_rules
                        .get_or_insert(class, StringVector::default());
                    selectors.0.push(selector);
                }
            }
        } else if selector.starts_with('#') {
            if let Some(key) = key_from_selector(&selector) {
                assert!(key.starts_with('#'));
                let id = key[1..].to_string();
                if key == selector {
                    self.simple_id_rules.insert(id);
                } else {
                    let selectors = self
                        .complex_id_rules
                        .get_or_insert(id, StringVector::default());
                    selectors.0.push(selector);
                }
            }
        } else {
            self.misc_generic_selectors.insert(selector);
        }
    }

    fn store_hostname_rule(&mut self, rule: CosmeticFilter, builder: &mut EngineFlatBuilder<'a>) {
        use SpecificFilterType::*;

        let with_names = |hashes: Option<Vec<Hash>>| -> Vec<(Hash, String)> {
            hashes
                .unwrap_or_default()
                .into_iter()
                .map(|h| (h, location_name(&rule, h).to_string()))
                .collect()
        };
        let tokens_to_insert: Vec<_> = with_names(rule.hostnames.clone())
            .into_iter()
            .chain(with_names(rule.entities.clone()))
            .collect();
        let tokens_to_insert_negated: Vec<_> = with_names(rule.not_hostnames.clone())
            .into_iter()
            .chain(with_names(rule.not_entities.clone()))
            .collect();

        let unhide = rule.mask.contains(CosmeticFilterMask::UNHIDE);
        let script_inject = rule.mask.contains(CosmeticFilterMask::SCRIPT_INJECT);

        let kind = match (
            script_inject,
            rule.plain_css_selector().map(|s| s.to_string()),
            rule.action,
        ) {
            (false, Some(selector), None) => Hide(selector),
            (true, Some(selector), None) => InjectScript((selector, rule.permission)),
            (false, selector, action) => ProceduralOrAction(
                serde_json::to_string(&ProceduralOrActionFilter {
                    selector: selector
                        .map(|selector| vec![CosmeticFilterOperator::CssSelector(selector)])
                        .unwrap_or(rule.selector),
                    action,
                })
                .unwrap(),
            ),
            (true, _, Some(_)) => return, // script injection with action - shouldn't be possible
            (true, None, _) => return, // script injection without plain CSS selector - shouldn't be possible
        };

        let kind = if unhide { kind.negated() } else { kind };

        self.store_hostname_filter(tokens_to_insert, &kind, builder);

        let negated = kind.negated();
        self.store_hostname_filter(tokens_to_insert_negated, &negated, builder);
    }

    fn store_hostname_filter(
        &mut self,
        tokens: Vec<(Hash, String)>,
        kind: &SpecificFilterType,
        builder: &mut EngineFlatBuilder<'a>,
    ) {
        use SpecificFilterType::*;

        match kind {
            // Handle hide and inject_script at top level for better deduplication
            Hide(s) => {
                let mut cached_offset = None;
                for (hash, name) in tokens {
                    let s = *cached_offset.get_or_insert_with(|| builder.create_string(s));
                    let name = self.name_offset(&name, builder);
                    self.hostname_hide.entries.push((hash, name, s));
                }
            }
            InjectScript((s, permission)) => {
                let mut cached_offset = None;
                for (hash, name) in tokens {
                    let s = *cached_offset.get_or_insert_with(|| {
                        builder.create_string(&encode_script_with_permission(s, permission))
                    });
                    let name = self.name_offset(&name, builder);
                    self.hostname_inject_script.entries.push((hash, name, s));
                }
            }
            // Handle remaining types through HostnameRule
            Unhide(s) => {
                let mut cached_offset = None;
                for token in tokens {
                    let s = cached_offset.get_or_insert_with(|| builder.create_string(s));
                    let entry = self.specific_rules.entry(token).or_default();
                    entry.unhide.push(*s);
                }
            }
            UninjectScript((s, _)) => {
                let mut cached_offset = None;
                for token in tokens {
                    let s = cached_offset.get_or_insert_with(|| builder.create_string(s));
                    let entry = self.specific_rules.entry(token).or_default();
                    entry.uninject_script.push(*s);
                }
            }
            ProceduralOrAction(s) => {
                let mut cached_offset = None;
                for token in tokens {
                    let s = cached_offset.get_or_insert_with(|| builder.create_string(s));
                    let entry = self.specific_rules.entry(token).or_default();
                    entry.procedural_action.push(*s);
                }
            }
            ProceduralOrActionException(s) => {
                let mut cached_offset = None;
                for token in tokens {
                    let s = cached_offset.get_or_insert_with(|| builder.create_string(s));
                    let entry = self.specific_rules.entry(token).or_default();
                    entry.procedural_action_exception.push(*s);
                }
            }
        }
    }
}

impl<'a> CosmeticFilterCacheBuilder<'a> {
    fn name_offset(
        &mut self,
        name: &str,
        builder: &mut EngineFlatBuilder<'a>,
    ) -> WIPOffset<&'a str> {
        if let Some(offset) = self.name_offsets.get(name) {
            return *offset;
        }
        let offset = builder.create_string(name);
        self.name_offsets.insert(name.to_string(), offset);
        offset
    }
}

impl<'a, B: FlatBuilder<'a>> FlatSerialize<'a, B> for StringVector {
    type Output = WIPOffset<fb::StringVector<'a>>;

    fn serialize(value: Self, builder: &mut B) -> WIPOffset<fb::StringVector<'a>> {
        let v = FlatSerialize::serialize(value.0, builder);
        fb::StringVector::create(
            builder.raw_builder(),
            &fb::StringVectorArgs { data: Some(v) },
        )
    }
}

impl<'a> FlatSerialize<'a, EngineFlatBuilder<'a>> for CosmeticFilterCacheBuilder<'a> {
    type Output = WIPOffset<fb::CosmeticFilters<'a>>;

    fn serialize(
        mut value: Self,
        builder: &mut EngineFlatBuilder<'a>,
    ) -> WIPOffset<fb::CosmeticFilters<'a>> {
        // Handle top-level hostname hide and inject_script for better deduplication
        let hostname_hide = std::mem::take(&mut value.hostname_hide).finish(builder);
        let hostname_inject_script =
            std::mem::take(&mut value.hostname_inject_script).finish(builder);

        // Handle remaining rule types through HostnameSpecificRules.
        // Colliding hostnames get separate entries under the same hash.
        let mut specific_rules: Vec<_> = std::mem::take(&mut value.specific_rules)
            .into_iter()
            .collect();
        specific_rules.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
        let mut hostname_keys = Vec::with_capacity(specific_rules.len());
        let mut hostname_names = Vec::with_capacity(specific_rules.len());
        let mut hostname_values = Vec::with_capacity(specific_rules.len());
        for ((hash, name), rule) in specific_rules {
            hostname_keys.push(hash);
            hostname_names.push(value.name_offset(&name, builder));
            hostname_values.push(FlatSerialize::serialize(rule, builder));
        }
        let hostname_keys = builder.raw_builder().create_vector(&hostname_keys);
        let hostname_names = builder.raw_builder().create_vector(&hostname_names);
        let hostname_values = builder.raw_builder().create_vector(&hostname_values);

        let complex_class_rules = HashMapBuilder::finish(value.complex_class_rules, builder);
        let complex_id_rules = HashMapBuilder::finish(value.complex_id_rules, builder);

        let simple_class_rules = Some(FlatSerialize::serialize(value.simple_class_rules, builder));
        let simple_id_rules = Some(FlatSerialize::serialize(value.simple_id_rules, builder));
        let misc_generic_selectors = Some(FlatSerialize::serialize(
            value.misc_generic_selectors,
            builder,
        ));

        fb::CosmeticFilters::create(
            builder.raw_builder(),
            &fb::CosmeticFiltersArgs {
                simple_class_rules,
                simple_id_rules,
                misc_generic_selectors,
                complex_class_rules_index: Some(complex_class_rules.keys),
                complex_class_rules_values: Some(complex_class_rules.values),
                complex_id_rules_index: Some(complex_id_rules.keys),
                complex_id_rules_values: Some(complex_id_rules.values),
                hostname_hide_index: Some(hostname_hide.keys),
                hostname_hide_values: Some(hostname_hide.values),
                hostname_inject_script_index: Some(hostname_inject_script.keys),
                hostname_inject_script_values: Some(hostname_inject_script.values),
                hostname_index: Some(hostname_keys),
                hostname_values: Some(hostname_values),
                hostname_hide_names: Some(hostname_hide.names),
                hostname_inject_script_names: Some(hostname_inject_script.names),
                hostname_names: Some(hostname_names),
            },
        )
    }
}
