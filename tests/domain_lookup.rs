#[test]
fn scalar_scope_after_restore() {
    use adblock::{Engine, FilterSet, request::Request};

    // Keep registration process-local to this integration test.
    #[cfg(not(feature = "embedded-domain-resolver"))]
    {
        use adblock::url_parser::{ResolvesDomain, set_domain_resolver};
        struct TestResolver;
        impl ResolvesDomain for TestResolver {
            fn get_host_domain(&self, host: &str) -> (usize, usize) {
                (if host == "no.a.test" { 3 } else { 0 }, host.len())
            }
        }
        assert!(set_domain_resolver(Box::new(TestResolver)).is_ok());
    }

    for debug in [false, true] {
        let mut set = FilterSet::new(debug);
        let rules = [
            "/scope$script,from=a.test|~no.a.test,to=~skip.test",
            "*$image,to=end.test",
            "*$media,from=start.test",
        ];
        set.add_filter_list(rules.join("\n"), Default::default());
        let fresh = Engine::new_with_filter_set(set);
        let bytes = fresh.serialize();
        let mut copy = Engine::default();
        copy.deserialize(&bytes).unwrap();
        let mut owner = Engine::default();
        // SAFETY: the owned Vec is immutable and freshly serialized.
        unsafe { owner.deserialize_from_owner(bytes) }.unwrap();
        for engine in [&fresh, &copy, &owner] {
            for (src, dest, kind, blocked) in [
                ("a.test", "pass.test", "script", true),
                ("no.a.test", "pass.test", "script", false),
                ("other.test", "pass.test", "script", false),
                ("a.test", "skip.test", "script", false),
                ("a.test", "end.test", "image", true),
                ("a.test", "pass.test", "image", false),
                ("start.test", "pass.test", "media", true),
                ("other.test", "pass.test", "media", false),
            ] {
                let url = format!("https://{dest}/scope");
                let parsed = Request::new(&url, &format!("https://{src}/"), kind, "GET").unwrap();
                let preparsed =
                    Request::new_preparsed(&url, dest, src, kind, parsed.is_third_party, "GET");
                for req in [parsed, preparsed] {
                    assert_eq!(
                        engine.check_network_request(&req).should_block(),
                        blocked,
                        "{src} {dest} {kind}"
                    );
                }
            }
        }
    }
}
