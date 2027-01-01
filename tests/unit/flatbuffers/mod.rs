use crate::filters::flatbuffer_generated::fb::NetworkFilterArgs;
use crate::filters::network::NetworkFilterMask;

/// If this ever changes, confirm that the default value hardcoded in `fb_network_filter.fbs`
/// continues to track the most common mask.
#[test]
fn default_network_filter_mask() {
    assert_eq!(
        NetworkFilterArgs::default().mask,
        (NetworkFilterMask::DEFAULT_OPTIONS
            | NetworkFilterMask::IS_HOSTNAME_ANCHOR
            | NetworkFilterMask::IS_RIGHT_ANCHOR
            | NetworkFilterMask::FROM_DOCUMENT)
            .bits()
    );
}

#[test]
fn scalar_map_set_and_duplicate_ranges() {
    use crate::flatbuffers::containers::{
        flat_map::FlatMapView, flat_multimap::FlatMultiMapView, flat_set::FlatSetView,
    };
    use crate::flatbuffers::unsafe_tools::scalar_index;

    macro_rules! vector {
        ($builder:ident, $ty:ty, $items:expr) => {{
            let offset = $builder.create_vector::<$ty>($items);
            $builder.finish(offset, None);
            flatbuffers::root::<flatbuffers::Vector<$ty>>($builder.finished_data()).unwrap()
        }};
    }
    macro_rules! check_width {
        ($ty:ty) => {{
            let mut keys = flatbuffers::FlatBufferBuilder::new();
            let mut values = flatbuffers::FlatBufferBuilder::new();
            let keys = scalar_index(vector!(keys, $ty, &[1, 255, 256, 65536, <$ty>::MAX]));
            let values = vector!(values, $ty, &[256, 65536, 255, <$ty>::MAX, 1]);
            let map = FlatMapView::new(keys, values);
            let set = FlatSetView::new(keys);
            for (key, value) in [
                (1, 256),
                (255, 65536),
                (256, 255),
                (65536, <$ty>::MAX),
                (<$ty>::MAX, 1),
            ] {
                assert_eq!(map.get(key), Some(value));
                assert!(set.contains(key));
            }
            for key in [0, 257, <$ty>::MAX - 1] {
                assert_eq!(map.get(key), None);
                assert!(!set.contains(key));
            }

            let mut keys = flatbuffers::FlatBufferBuilder::new();
            let mut values = flatbuffers::FlatBufferBuilder::new();
            let keys = scalar_index(vector!(keys, $ty, &[1, 255, 256, 256, 65536]));
            let values = vector!(values, $ty, &[1, 255, 256, 257, 65536]);
            let multi = FlatMultiMapView::new(keys, values);
            for key in [1, 255, 65536] {
                assert_eq!(multi.get(key).unwrap().collect::<Vec<_>>(), [key]);
            }
            assert_eq!(multi.get(256).unwrap().collect::<Vec<_>>(), [256, 257]);
            assert!(multi.get(257).is_none());
        }};
    }
    check_width!(u32);
    check_width!(u64);
}

#[test]
fn scalar_domain_membership() {
    use crate::Engine;
    use crate::filters::fb_network::FlatNetworkFilter;
    use crate::filters::flatbuffer_generated::fb;

    let mut builder = flatbuffers::FlatBufferBuilder::new();
    let ids = builder.create_vector(&[255_u32, 256]);
    let root = fb::NetworkFilter::create(
        &mut builder,
        &NetworkFilterArgs {
            opt_domains: Some(ids),
            opt_not_domains: Some(ids),
            opt_to_domains: Some(ids),
            opt_not_to_domains: Some(ids),
            ..Default::default()
        },
    );
    builder.finish(root, None);
    let filter = flatbuffers::root::<fb::NetworkFilter>(builder.finished_data()).unwrap();
    let context = Engine::default().filter_data_context();
    let view = FlatNetworkFilter::new(&filter, &context);
    for ids in [
        view.include_domains(),
        view.exclude_domains(),
        view.include_to_domains(),
        view.exclude_to_domains(),
    ] {
        let set = crate::flatbuffers::containers::flat_set::FlatSetView::new(ids.unwrap());
        assert!(set.contains(255));
        assert!(set.contains(256));
        assert!(!set.contains(257));
    }
}
