#[cfg(test)]
mod match_tests {
    use super::super::*;
    use crate::filters::network::*;
    use crate::utils;

    #[test]
    fn is_anchored_by_hostname_works() {
        // matches empty hostname
        assert!(is_anchored_by_hostname("", "foo.com", false));

        // does not match when filter hostname is longer than hostname
        assert!(!is_anchored_by_hostname("bar.foo.com", "foo.com", false));
        assert!(!is_anchored_by_hostname("b", "", false));
        assert!(!is_anchored_by_hostname("foo.com", "foo.co", false));

        // does not match if there is not match
        assert!(!is_anchored_by_hostname("bar", "foo.com", false));

        // ## prefix match
        // matches exact match
        assert!(is_anchored_by_hostname("", "", false));
        assert!(is_anchored_by_hostname("f", "f", false));
        assert!(is_anchored_by_hostname("foo", "foo", false));
        assert!(is_anchored_by_hostname("foo.com", "foo.com", false));
        assert!(is_anchored_by_hostname(".com", ".com", false));
        assert!(is_anchored_by_hostname("com.", "com.", false));

        // matches partial
        // Single label
        assert!(is_anchored_by_hostname("foo", "foo.com", false));
        assert!(is_anchored_by_hostname("foo.", "foo.com", false));
        assert!(is_anchored_by_hostname(".foo", ".foo.com", false));
        assert!(is_anchored_by_hostname(".foo.", ".foo.com", false));

        // Multiple labels
        assert!(is_anchored_by_hostname("foo.com", "foo.com.", false));
        assert!(is_anchored_by_hostname("foo.com.", "foo.com.", false));
        assert!(is_anchored_by_hostname(".foo.com.", ".foo.com.", false));
        assert!(is_anchored_by_hostname(".foo.com", ".foo.com", false));

        assert!(is_anchored_by_hostname("foo.bar", "foo.bar.com", false));
        assert!(is_anchored_by_hostname("foo.bar.", "foo.bar.com", false));

        // does not match partial prefix
        // Single label
        assert!(!is_anchored_by_hostname("foo", "foobar.com", false));
        assert!(!is_anchored_by_hostname("fo", "foo.com", false));
        assert!(!is_anchored_by_hostname(".foo", "foobar.com", false));

        // Multiple labels
        assert!(!is_anchored_by_hostname("foo.bar", "foo.barbaz.com", false));
        assert!(!is_anchored_by_hostname(
            ".foo.bar",
            ".foo.barbaz.com",
            false
        ));

        // ## suffix match
        // matches partial
        // Single label
        assert!(is_anchored_by_hostname("com", "foo.com", false));
        assert!(is_anchored_by_hostname(".com", "foo.com", false));
        assert!(is_anchored_by_hostname(".com.", "foo.com.", false));
        assert!(is_anchored_by_hostname("com.", "foo.com.", false));

        // Multiple labels
        assert!(is_anchored_by_hostname("foo.com.", ".foo.com.", false));
        assert!(is_anchored_by_hostname("foo.com", ".foo.com", false));

        // does not match partial
        // Single label
        assert!(!is_anchored_by_hostname("om", "foo.com", false));
        assert!(!is_anchored_by_hostname("com", "foocom", false));

        // Multiple labels
        assert!(!is_anchored_by_hostname(
            "foo.bar.com",
            "baz.bar.com",
            false
        ));
        assert!(!is_anchored_by_hostname("fo.bar.com", "foo.bar.com", false));
        assert!(!is_anchored_by_hostname(
            ".fo.bar.com",
            "foo.bar.com",
            false
        ));
        assert!(!is_anchored_by_hostname("bar.com", "foobar.com", false));
        assert!(!is_anchored_by_hostname(".bar.com", "foobar.com", false));

        // ## infix match
        // matches partial
        assert!(is_anchored_by_hostname("bar", "foo.bar.com", false));
        assert!(is_anchored_by_hostname("bar.", "foo.bar.com", false));
        assert!(is_anchored_by_hostname(".bar.", "foo.bar.com", false));
        assert!(is_anchored_by_hostname("foo.bar", "x.foo.bar.com", false));
        assert!(is_anchored_by_hostname("bar", "example.bar.com", false));

        // does not match partial infix
        assert!(!is_anchored_by_hostname("bar", "foo.barbaz.com", false));
        assert!(!is_anchored_by_hostname("bar", "abc.barx.com", false));
    }

    #[test]
    fn hostname_anchor_matches_later_label_boundary() {
        // The first memmem hit can sit inside an earlier label (`xtracker`).
        // A later occurrence on a label boundary still anchors (#776).
        assert!(is_anchored_by_hostname(
            "tracker.com",
            "xtracker.com.tracker.com",
            false
        ));
        assert!(is_anchored_by_hostname(
            "tracker.com",
            "tracker.com.tracker.com",
            false
        ));
        assert!(!is_anchored_by_hostname(
            "tracker.com",
            "xtracker.com",
            false
        ));
        assert!(!is_anchored_by_hostname(
            "tracker.com",
            "xtracker.com.evil.com",
            false
        ));

        filter_match_url("||tracker.com^", "https://tracker.com/ad", true);
        filter_match_url("||tracker.com^", "https://ads.tracker.com/ad", true);
        filter_match_url(
            "||tracker.com^",
            "https://xtracker.com.tracker.com/ad",
            true,
        );
        filter_match_url("||tracker.com^", "https://xtracker.com/ad", false);
        filter_match_url("||tracker.com^", "https://tracker.com.evil.com/ad", false);
        filter_match_url(
            "||tracker.com^",
            "https://xtracker.com.tracker.com.evil.com/ad",
            false,
        );
        filter_match_url(
            "||tracker.com/ad",
            "https://xtracker.com.tracker.com/ad",
            true,
        );
        filter_match_url(
            "||tracker.com/ad",
            "https://xtracker.com.tracker.com/other",
            false,
        );
        // `^` is compiled as a regex separator and must be checked after the
        // anchored host, not after the earlier hit inside `xtracker`.
        filter_match_url(
            "||tracker.com^ad",
            "https://xtracker.com.tracker.com/ad",
            true,
        );
        filter_match_url("||tracker.com^ad", "https://xtracker.com/ad", false);
        // Match the host, not a second copy of the hostname in the path.
        filter_match_url(
            "||tracker.com/ad",
            "https://tracker.com/tracker.com/ad",
            false,
        );
        hosts_filter_match_url("tracker.com", "https://xtracker.com.tracker.com/ad", true);
        hosts_filter_match_url("tracker.com", "https://xtracker.com/ad", false);
    }

    fn filter_match_url(filter: &str, url: &str, matching: bool) {
        let network_filter = NetworkFilter::parse(filter, true, Default::default()).unwrap();
        let request = request::Request::new(url, "https://example.com", "other", "").unwrap();

        assert!(
            network_filter.matches_test(&request) == matching,
            "Expected match={matching} for {filter} {network_filter:?} on {url}"
        );
    }

    fn hosts_filter_match_url(filter: &str, url: &str, matching: bool) {
        let network_filter = NetworkFilter::parse_hosts_style(filter, true).unwrap();
        let request = request::Request::new(url, "https://example.com", "other", "").unwrap();

        assert!(
            network_filter.matches_test(&request) == matching,
            "Expected match={matching} for {filter} {network_filter:?} on {url}"
        );
    }

    #[test]
    // pattern
    fn check_pattern_plain_filter_filter_works() {
        filter_match_url("foo", "https://bar.com/foo", true);
        filter_match_url("foo", "https://bar.com/baz/foo", true);
        filter_match_url("foo", "https://bar.com/q=foo/baz", true);
        filter_match_url("foo", "https://foo.com", true);
        filter_match_url("-foo-", "https://bar.com/baz/42-foo-q", true);
        filter_match_url("&fo.o=+_-", "https://bar.com?baz=42&fo.o=+_-", true);
        filter_match_url("foo/bar/baz", "https://bar.com/foo/bar/baz", true);
        filter_match_url("com/bar/baz", "https://bar.com/bar/baz", true);
        filter_match_url("https://bar.com/bar/baz", "https://bar.com/bar/baz", true);
    }

    #[test]
    // ||pattern
    fn check_pattern_hostname_anchor_filter_works() {
        filter_match_url("||foo.com", "https://foo.com/bar", true);
        filter_match_url("||foo.com/bar", "https://foo.com/bar", true);
        filter_match_url("||foo", "https://foo.com/bar", true);
        filter_match_url("||foo", "https://baz.foo.com/bar", true);
        filter_match_url("||foo", "https://foo.baz.com/bar", true);
        filter_match_url("||foo.baz", "https://foo.baz.com/bar", true);
        filter_match_url("||foo.baz.", "https://foo.baz.com/bar", true);

        filter_match_url("||foo.baz.com^", "https://foo.baz.com/bar", true);
        filter_match_url("||foo.baz^", "https://foo.baz.com/bar", false);

        filter_match_url("||foo", "https://baz.com", false);
        filter_match_url("||foo", "https://foo-bar.baz.com/bar", false);
        filter_match_url("||foo.com", "https://foo.de", false);
        filter_match_url("||foo.com", "https://bar.foo.de", false);
        filter_match_url("||s.foo.com", "https://substring.s.foo.com", true);
        filter_match_url("||s.foo.com", "https://substrings.foo.com", false);
        filter_match_url("||foo.baz", "https://x.foo.baz.com/bar", true);
        filter_match_url("||foo", "https://abc.foox.com/bar", false);
    }

    #[test]
    fn check_hosts_style_works() {
        hosts_filter_match_url("foo.com", "https://foo.com/bar", true);
        hosts_filter_match_url("foo.foo.com", "https://foo.com/bar", false);
        hosts_filter_match_url("www.foo.com", "https://www.foo.com/bar", true);
        hosts_filter_match_url("com.foo", "https://foo.baz.com/bar", false);
        hosts_filter_match_url("foo.baz", "https://foo.baz.com/bar", false);

        hosts_filter_match_url("foo.baz.com", "https://foo.baz.com/bar", true);
        hosts_filter_match_url("foo.baz", "https://foo.baz.com/bar", false);

        hosts_filter_match_url("foo.com", "https://baz.com", false);
        hosts_filter_match_url("bar.baz.com", "https://foo-bar.baz.com/bar", false);
        hosts_filter_match_url("foo.com", "https://foo.de", false);
        hosts_filter_match_url("foo.com", "https://bar.foo.de", false);
    }

    #[test]
    // ||pattern|
    fn check_pattern_hostname_right_anchor_filter_works() {
        filter_match_url("||foo.com|", "https://foo.com", true);
        filter_match_url("||foo.com/bar|", "https://foo.com/bar", true);

        filter_match_url("||foo.com/bar|", "https://foo.com/bar/baz", false);
        filter_match_url("||foo.com/bar|", "https://foo.com/", false);
        filter_match_url("||bar.com/bar|", "https://foo.com/", false);
    }

    #[test]
    // pattern|
    fn check_pattern_right_anchor_filter_works() {
        filter_match_url("foo.com", "https://foo.com", true);
        filter_match_url("foo|", "https://bar.com/foo", true);
        filter_match_url("foo|", "https://bar.com/foo/", false);
        filter_match_url("foo|", "https://bar.com/foo/baz", false);
    }

    #[test]
    // |pattern
    fn check_pattern_left_anchor_filter_works() {
        filter_match_url("|http", "http://foo.com", true);
        filter_match_url("|http", "https://foo.com", true);
        filter_match_url("|https://", "https://foo.com", true);

        filter_match_url("https", "http://foo.com", false);
    }

    #[test]
    // |pattern|
    fn check_pattern_left_right_anchor_filter_works() {
        filter_match_url("|https://foo.com|", "https://foo.com", true);
    }

    #[test]
    // ||pattern + left-anchor
    fn check_pattern_hostname_left_anchor_filter_works() {
        filter_match_url("||foo.com^test", "https://foo.com/test", true);
        filter_match_url("||foo.com/test", "https://foo.com/test", true);
        filter_match_url("||foo.com^test", "https://foo.com/tes", false);
        filter_match_url("||foo.com/test", "https://foo.com/tes", false);

        filter_match_url("||foo.com^", "https://foo.com/test", true);

        filter_match_url("||foo.com/test*bar", "https://foo.com/testbar", true);
        filter_match_url("||foo.com^test*bar", "https://foo.com/testbar", true);
    }

    #[test]
    // ||hostname^*/pattern
    fn check_pattern_hostname_anchor_regex_filter_works() {
        filter_match_url("||foo.com^*/bar", "https://foo.com/bar", false);
        filter_match_url("||com^*/bar", "https://foo.com/bar", false);
        filter_match_url("||foo^*/bar", "https://foo.com/bar", false);

        // @see https://github.com/cliqz-oss/adblocker/issues/29
        filter_match_url("||foo.co^aaa/", "https://bar.foo.com/bbb/aaa/", false);
        filter_match_url("||foo.com^aaa/", "https://bar.foo.com/bbb/aaa/", false);

        filter_match_url("||com*^bar", "https://foo.com/bar", true);
        filter_match_url("||foo.com^bar", "https://foo.com/bar", true);
        filter_match_url("||com^bar", "https://foo.com/bar", true);
        filter_match_url("||foo*^bar", "https://foo.com/bar", true);
        filter_match_url("||foo*/bar", "https://foo.com/bar", true);
        filter_match_url("||foo*com/bar", "https://foo.com/bar", true);
        filter_match_url("||foo2*com/bar", "https://foo2.com/bar", true);
        filter_match_url("||foo*com*/bar", "https://foo.com/bar", true);
        filter_match_url("||foo*com*^bar", "https://foo.com/bar", true);
        filter_match_url("||*foo*com*^bar", "https://foo.com/bar", true);
        filter_match_url("||*/bar", "https://foo.com/bar", true);
        filter_match_url("||*^bar", "https://foo.com/bar", true);
        filter_match_url("||*com/bar", "https://foo.com/bar", true);
        filter_match_url("||*.com/bar", "https://foo.com/bar", true);
        filter_match_url("||*foo.com/bar", "https://foo.com/bar", true);
        filter_match_url("||*com/bar", "https://foo.com/bar", true);
        filter_match_url("||*com*/bar", "https://foo.com/bar", true);
        filter_match_url("||*com*^bar", "https://foo.com/bar", true);
    }

    #[test]
    fn check_pattern_hostname_anchor_regex_filter_works_realisitic() {
        filter_match_url(
            "||vimeo.com^*?type=",
            "https://vimeo.com/ablincoln/fatal_attraction?type=pageview&target=%2F193641463",
            true,
        );
    }

    #[test]
    fn check_pattern_hostname_left_right_anchor_regex_filter_works() {
        filter_match_url("||geo*.hltv.org^", "https://geo2.hltv.org/rekl13.php", true);
        filter_match_url(
            "||www*.swatchseries.to^",
            "https://www1.swatchseries.to/sw.js",
            true,
        );
        filter_match_url(
            "||imp*.tradedoubler.com^",
            "https://impde.tradedoubler.com/imp?type(js)g(22608602)a(1725113)epi(30148500144427100033372010772028)preurl(https://pixel.mathtag.com/event/js?mt_id=1160537&mt_adid=166882&mt_exem=&mt_excl=&v1=&v2=&v3=&s1=&s2=&s3=&mt_nsync=1&redirect=https%3A%2F%2Fad28.ad-srv.net%2Fc%2Fczqwm6dm6kagr2j%3Ftprde%3D)768489806",
            true,
        );
    }

    #[test]
    fn check_pattern_exception_works() {
        {
            let filter = "@@||fastly.net/ad2/$image,script,xmlhttprequest";
            let url = "https://0914.global.ssl.fastly.net/ad2/script/x.js?cb=1549980040838";
            let network_filter = NetworkFilter::parse(filter, true, Default::default()).unwrap();
            let request =
                request::Request::new(url, "https://www.gamespot.com/metro-exodus/", "script", "")
                    .unwrap();
            assert!(
                network_filter.matches_test(&request),
                "Expected match for {filter} on {url}"
            );
        }
        {
            let filter = "@@||swatchseries.to/public/js/edit-show.js$script,domain=swatchseries.to";
            let url = "https://www1.swatchseries.to/public/js/edit-show.js";
            let network_filter = NetworkFilter::parse(filter, true, Default::default()).unwrap();
            let request = request::Request::new(
                url,
                "https://www1.swatchseries.to/serie/roswell_new_mexico",
                "script",
                "",
            )
            .unwrap();
            assert!(
                network_filter.matches_test(&request),
                "Expected match for {filter} on {url}"
            );
        }
    }

    #[test]
    fn check_pattern_match_case() {
        filter_match_url(
            r#"/BannerAd[0-9]/$match-case"#,
            "https://example.com/BannerAd0.gif",
            true,
        );
        filter_match_url(
            r#"/BannerAd[0-9]/$match-case"#,
            "https://example.com/bannerad0.gif",
            false,
        );
    }

    #[test]
    fn check_ws_vs_http_matching() {
        let network_filter =
            NetworkFilter::parse("|ws://$domain=4shared.com", true, Default::default()).unwrap();

        assert!(
            network_filter.matches_test(
                &request::Request::new("ws://example.com", "https://4shared.com", "websocket", "")
                    .unwrap()
            )
        );
        assert!(
            network_filter.matches_test(
                &request::Request::new("wss://example.com", "https://4shared.com", "websocket", "")
                    .unwrap()
            )
        );
        assert!(
            !network_filter.matches_test(
                &request::Request::new("http://example.com", "https://4shared.com", "script", "")
                    .unwrap()
            )
        );
        assert!(
            !network_filter.matches_test(
                &request::Request::new("https://example.com", "https://4shared.com", "script", "")
                    .unwrap()
            )
        );

        // The `ws://` and `wss://` protocols should be used, rather than the resource type.
        assert!(
            network_filter.matches_test(
                &request::Request::new("ws://example.com", "https://4shared.com", "script", "")
                    .unwrap()
            )
        );
        assert!(
            network_filter.matches_test(
                &request::Request::new("wss://example.com", "https://4shared.com", "script", "")
                    .unwrap()
            )
        );
        assert!(
            !network_filter.matches_test(
                &request::Request::new(
                    "http://example.com",
                    "https://4shared.com",
                    "websocket",
                    ""
                )
                .unwrap()
            )
        );
        assert!(
            !network_filter.matches_test(
                &request::Request::new(
                    "https://example.com",
                    "https://4shared.com",
                    "websocket",
                    ""
                )
                .unwrap()
            )
        );
    }

    fn check_options(filter: &NetworkFilter, request: &request::Request) -> bool {
        let to_ids = |domains: &Option<Vec<&str>>| {
            domains.as_ref().map(|domains| {
                let ids = domains.iter().map(|d| utils::fast_hash(d) as u32);
                let mut ids: Vec<u32> = ids.collect();
                ids.sort_unstable();
                ids
            })
        };
        let opt_domains = to_ids(&filter.opt_domains);
        let opt_not_domains = to_ids(&filter.opt_not_domains);
        let source_hashes = request.source_hostname_hashes.as_ref();
        let source_ids: Option<Vec<u32>> =
            source_hashes.map(|hashes| hashes.iter().map(|h| *h as u32).collect());

        super::super::check_options(filter.mask, request)
            && super::super::check_included_domains_mapped(opt_domains.as_deref(), || {
                source_ids.as_deref()
            })
            && super::super::check_excluded_domains_mapped(opt_not_domains.as_deref(), || {
                source_ids.as_deref()
            })
    }

    #[test]
    // options
    fn check_options_works() {
        // cpt test
        {
            let network_filter =
                NetworkFilter::parse("||foo$image", true, Default::default()).unwrap();
            let request = request::Request::new("https://foo.com/bar", "", "image", "").unwrap();
            assert!(check_options(&network_filter, &request));
        }
        {
            let network_filter =
                NetworkFilter::parse("||foo$image", true, Default::default()).unwrap();
            let request = request::Request::new("https://foo.com/bar", "", "script", "").unwrap();
            assert!(!check_options(&network_filter, &request));
        }
        {
            let network_filter =
                NetworkFilter::parse("||foo$~image", true, Default::default()).unwrap();
            let request = request::Request::new("https://foo.com/bar", "", "script", "").unwrap();
            assert!(check_options(&network_filter, &request));
        }

        // ~third-party
        {
            let network_filter =
                NetworkFilter::parse("||foo$~third-party", true, Default::default()).unwrap();
            let request =
                request::Request::new("https://foo.com/bar", "http://baz.foo.com", "", "").unwrap();
            assert!(check_options(&network_filter, &request));
        }
        {
            let network_filter =
                NetworkFilter::parse("||foo$~third-party", true, Default::default()).unwrap();
            let request =
                request::Request::new("https://foo.com/bar", "http://baz.bar.com", "", "").unwrap();
            assert!(!check_options(&network_filter, &request));
        }

        // ~first-party
        {
            let network_filter =
                NetworkFilter::parse("||foo$~first-party", true, Default::default()).unwrap();
            let request =
                request::Request::new("https://foo.com/bar", "http://baz.bar.com", "", "").unwrap();
            assert!(check_options(&network_filter, &request));
        }
        {
            let network_filter =
                NetworkFilter::parse("||foo$~first-party", true, Default::default()).unwrap();
            let request =
                request::Request::new("https://foo.com/bar", "http://baz.foo.com", "", "").unwrap();
            assert!(!check_options(&network_filter, &request));
        }

        // opt-domain
        {
            let network_filter =
                NetworkFilter::parse("||foo$domain=foo.com", true, Default::default()).unwrap();
            let request =
                request::Request::new("https://foo.com/bar", "http://foo.com", "", "").unwrap();
            assert!(check_options(&network_filter, &request));
        }
        {
            let network_filter =
                NetworkFilter::parse("||foo$domain=foo.com", true, Default::default()).unwrap();
            let request =
                request::Request::new("https://foo.com/bar", "http://bar.com", "", "").unwrap();
            assert!(!check_options(&network_filter, &request));
        }

        // opt-not-domain
        {
            let network_filter =
                NetworkFilter::parse("||foo$domain=~bar.com", true, Default::default()).unwrap();
            let request =
                request::Request::new("https://foo.com/bar", "http://foo.com", "", "").unwrap();
            assert!(check_options(&network_filter, &request));
        }
        {
            let network_filter =
                NetworkFilter::parse("||foo$domain=~bar.com", true, Default::default()).unwrap();
            let request =
                request::Request::new("https://foo.com/bar", "http://bar.com", "", "").unwrap();
            assert!(!check_options(&network_filter, &request));
        }

        // $to matches against the request destination hostname
        {
            let network_filter =
                NetworkFilter::parse("foo$to=foo.com", true, Default::default()).unwrap();
            assert!(network_filter.has_to_option());
            let request =
                request::Request::new("https://foo.com/foo", "https://example.com", "", "")
                    .unwrap();
            assert!(network_filter.matches_test(&request));
            let request =
                request::Request::new("https://sub.foo.com/foo", "https://example.com", "", "")
                    .unwrap();
            assert!(network_filter.matches_test(&request));
            let request =
                request::Request::new("https://example.com/foo", "https://foo.com", "", "")
                    .unwrap();
            assert!(!network_filter.matches_test(&request));
        }

        // Exclude-only `$to=~` is enforced when the filter is indexable (here by pattern token)
        {
            let network_filter =
                NetworkFilter::parse("/foopath/*$to=~foo.com", true, Default::default()).unwrap();
            let request =
                request::Request::new("https://foo.com/foopath/x", "https://example.com", "", "")
                    .unwrap();
            assert!(!network_filter.matches_test(&request));
            let request =
                request::Request::new("https://bar.com/foopath/x", "https://example.com", "", "")
                    .unwrap();
            assert!(network_filter.matches_test(&request));
        }

        // Exclude-only `$to=~` and broad-only `$to=` without any index key are dropped by the
        // engine builder.
        {
            for rule in ["*$script,to=~foo.com", "*$script,to=com"] {
                let network_filter = NetworkFilter::parse(rule, true, Default::default()).unwrap();
                let request = request::Request::new(
                    "https://bar.com/foo.js",
                    "https://example.com",
                    "script",
                    "",
                )
                .unwrap();
                assert!(!network_filter.matches_test(&request), "{rule}");
            }
        }

        // Exclude-only `$to=~` with `$from=` is indexed by `$from=` and enforced
        {
            let network_filter = NetworkFilter::parse(
                "*$script,3p,from=ovagames.com,to=~facebook.net|~fbcdn.net",
                true,
                Default::default(),
            )
            .unwrap();
            let request = request::Request::new(
                "https://example.com/script.js",
                "https://ovagames.com",
                "script",
                "",
            )
            .unwrap();
            assert!(network_filter.matches_test(&request));
            let request = request::Request::new(
                "https://facebook.net/script.js",
                "https://ovagames.com",
                "script",
                "",
            )
            .unwrap();
            assert!(!network_filter.matches_test(&request));
        }

        // Mixed broad + specific: only the specific host is kept
        {
            let network_filter =
                NetworkFilter::parse("foo$to=foo.com|net", true, Default::default()).unwrap();
            assert_eq!(network_filter.opt_to_domains, Some(vec!["foo.com"]));
            let request =
                request::Request::new("https://foo.com/foo", "https://example.com", "", "")
                    .unwrap();
            assert!(network_filter.matches_test(&request));
            let request =
                request::Request::new("https://other.net/foo", "https://example.com", "", "")
                    .unwrap();
            assert!(!network_filter.matches_test(&request));
        }

        // $from + specific $to
        {
            let network_filter = NetworkFilter::parse(
                "*$script,3p,from=ovagames.com,to=cdn.example.com",
                true,
                Default::default(),
            )
            .unwrap();
            assert!(network_filter.has_to_option());
            let request = request::Request::new(
                "https://cdn.example.com/script.js",
                "https://ovagames.com",
                "script",
                "",
            )
            .unwrap();
            assert!(network_filter.matches_test(&request));
            let request = request::Request::new(
                "https://other.com/script.js",
                "https://ovagames.com",
                "script",
                "",
            )
            .unwrap();
            assert!(!network_filter.matches_test(&request));
            let request = request::Request::new(
                "https://cdn.example.com/script.js",
                "https://other.com",
                "script",
                "",
            )
            .unwrap();
            assert!(!network_filter.matches_test(&request));
        }
    }

    /// Semantics of `$to=` as described in the uBO wiki ("Static filter syntax"): `to=` gives
    /// the equivalent of DNR's `requestDomains` / `excludedRequestDomains`, i.e. a hostname
    /// matches a listed domain if it is equal to it or is one of its subdomains.
    #[test]
    fn check_to_option_domain_semantics() {
        fn matches(rule: &str, url: &str, source: &str, request_type: &str) -> bool {
            let filter = NetworkFilter::parse(rule, true, Default::default()).unwrap();
            let request = request::Request::new(url, source, request_type, "").unwrap();
            filter.matches_test(&request)
        }
        let page = "https://page.example/";

        // Label boundaries: `pages.dev` must not match `notpages.dev` or `pages.dev.evil.com`.
        let rule = "/ad/*$script,3p,to=pages.dev";
        assert!(matches(rule, "https://pages.dev/ad/x.js", page, "script"));
        assert!(matches(
            rule,
            "https://abc.pages.dev/ad/x.js",
            page,
            "script"
        ));
        assert!(matches(
            rule,
            "https://a.b.pages.dev/ad/x.js",
            page,
            "script"
        ));
        assert!(!matches(
            rule,
            "https://notpages.dev/ad/x.js",
            page,
            "script"
        ));
        assert!(!matches(
            rule,
            "https://abc.notpages.dev/ad/x.js",
            page,
            "script"
        ));
        assert!(!matches(
            rule,
            "https://pages.dev.evil.com/ad/x.js",
            page,
            "script"
        ));
        assert!(!matches(rule, "https://abc.dev/ad/x.js", page, "script"));

        // Port and user info do not influence the destination hostname.
        let rule = "/ad/*$to=cdn.example.com";
        for url in [
            "https://cdn.example.com:8443/ad/x",
            "https://user:pass@cdn.example.com/ad/x",
        ] {
            assert!(matches(rule, url, page, ""), "{url}");
        }

        // Include and exclude: the more specific exclusion wins.
        let rule = "/ad/*$to=example.com|~cdn.example.com";
        assert!(matches(rule, "https://example.com/ad/x", page, ""));
        assert!(matches(rule, "https://www.example.com/ad/x", page, ""));
        assert!(!matches(rule, "https://cdn.example.com/ad/x", page, ""));
        assert!(!matches(rule, "https://eu.cdn.example.com/ad/x", page, ""));
        assert!(!matches(rule, "https://other.org/ad/x", page, ""));

        // Duplicated and re-ordered entries are equivalent.
        let a =
            NetworkFilter::parse("/ad/*$to=b.com|a.com|b.com", true, Default::default()).unwrap();
        let b = NetworkFilter::parse("/ad/*$to=a.com|b.com", true, Default::default()).unwrap();
        assert_eq!(a.opt_to_domains, b.opt_to_domains);
        assert_eq!(a.get_id(), b.get_id());

        // `$to=` is independent from `$from=`: both must hold.
        let rule = "/ad/*$from=src.example,to=dst.example";
        assert!(matches(
            rule,
            "https://dst.example/ad/x",
            "https://src.example/",
            ""
        ));
        assert!(!matches(
            rule,
            "https://src.example/ad/x",
            "https://dst.example/",
            ""
        ));
        assert!(!matches(rule, "https://dst.example/ad/x", page, ""));

        // `$to=` combines with `$3p` / `$1p` using request party, not the `$to=` host.
        let rule = "/ad/*$3p,to=dst.example";
        assert!(matches(
            rule,
            "https://dst.example/ad/x",
            "https://src.example/",
            ""
        ));
        assert!(!matches(
            rule,
            "https://dst.example/ad/x",
            "https://dst.example/",
            ""
        ));

        // Exclude-only is enforced when something else indexes the filter.
        let rule = "/ad/*$to=~good.example";
        assert!(matches(rule, "https://bad.example/ad/x", page, ""));
        assert!(!matches(rule, "https://good.example/ad/x", page, ""));
        assert!(!matches(rule, "https://sub.good.example/ad/x", page, ""));
    }

    /// Real-world shapes taken from `data/brave/brave-main-list.txt` where `$to=` lists only
    /// single-label destinations (TLDs). They are too common to index by, so they are only
    /// kept when something selective narrows the filter.
    #[test]
    fn check_broad_to_option_real_world_rules() {
        fn matches(rule: &str, url: &str, source: &str, request_type: &str) -> bool {
            let filter = NetworkFilter::parse(rule, true, Default::default()).unwrap();
            let request = request::Request::new(url, source, request_type, "").unwrap();
            filter.matches_test(&request)
        }
        let page = "https://page.example/";

        // Dropped: nothing but `$to=<tld>` and a regex.
        for rule in [
            r"/^https:\/\/[0-9a-f]{10}\.[0-9a-f]{10}\.com\/[0-9a-f]{32}\.js$/$script,3p,match-case,to=com",
            r"/^https?:\/\/[-a-z]{6,}\.(?:com?|info|pro|xyz)\/[a-d]x+$/$script,xhr,3p,match-case,to=co|com|info|pro|xyz",
            "/^https:\\/\\/[a-z0-9-]{7,}\\.[a-z]{3,6}\\/assets\\/script$/$script,1p,match-case,to=~edu|~gov",
        ] {
            let filter = NetworkFilter::parse(rule, true, Default::default()).unwrap();
            assert!(filter.has_to_option(), "{rule}");
            let url = "https://0123456789.abcdef0123.com/0123456789abcdef0123456789abcdef.js";
            assert!(!matches(rule, url, page, "script"), "{rule}");
        }

        // Kept: `$from=` narrows the filter.
        let rule = r"/\/[0-9a-f]{32}\.js/$script,xhr,3p,to=com,from=bembed.net|embedv.net";
        let url = "https://cdn.example.com/0123456789abcdef0123456789abcdef.js";
        assert!(matches(rule, url, "https://bembed.net/", "script"));
        assert!(matches(rule, url, "https://embedv.net/", "xhr"));
        assert!(!matches(rule, url, page, "script"));
        // Only `.com` destinations.
        let url = "https://cdn.example.org/0123456789abcdef0123456789abcdef.js";
        assert!(!matches(rule, url, "https://bembed.net/", "script"));

        // Kept: selective pattern token narrows the filter, mixed with an exclusion.
        let rule = "://www.*.com/css/$script,3p,to=com|~principalcdn.com,from=a.example";
        let url = "https://www.foo.com/css/x.js";
        assert!(matches(rule, url, "https://a.example/", "script"));
        assert!(!matches(
            rule,
            "https://www.principalcdn.com/css/x.js",
            "https://a.example/",
            "script"
        ));
        assert!(!matches(
            rule,
            "https://www.foo.org/css/x.js",
            "https://a.example/",
            "script"
        ));

        // Kept: exclude-only with a pattern token.
        let rule = "/8b3ytkn.js|$script,3p,to=~com|~net|~org";
        assert!(matches(
            rule,
            "https://x.example.io/8b3ytkn.js",
            page,
            "script"
        ));
        assert!(!matches(
            rule,
            "https://x.example.com/8b3ytkn.js",
            page,
            "script"
        ));
        assert!(!matches(
            rule,
            "https://x.example.net/8b3ytkn.js",
            page,
            "script"
        ));

        // Mixed: specific hosts win, so the single-label entry is dropped from matching.
        let rule = "/ad/*$to=domain.com|net";
        assert!(matches(rule, "https://domain.com/ad/x", page, ""));
        assert!(!matches(rule, "https://other.net/ad/x", page, ""));
    }

    #[test]
    fn check_method_options_works() {
        let url = "https://foo.com/bar";

        {
            let filter =
                NetworkFilter::parse("||foo$method=post", true, Default::default()).unwrap();
            let request = request::Request::new(url, "", "xhr", "post").unwrap();
            assert!(check_options(&filter, &request));
            let request = request::Request::new(url, "", "xhr", "get").unwrap();
            assert!(!check_options(&filter, &request));
        }

        {
            let filter =
                NetworkFilter::parse("||foo$method=post|get", true, Default::default()).unwrap();
            let request = request::Request::new(url, "", "xhr", "get").unwrap();
            assert!(check_options(&filter, &request));
        }

        {
            let filter =
                NetworkFilter::parse("||foo$method=head|get", true, Default::default()).unwrap();
            let request = request::Request::new(url, "", "xhr", "head").unwrap();
            assert!(check_options(&filter, &request));
            let request = request::Request::new(url, "", "xhr", "post").unwrap();
            assert!(!check_options(&filter, &request));
        }

        {
            let filter =
                NetworkFilter::parse("||foo$method=~get", true, Default::default()).unwrap();
            let request = request::Request::new(url, "", "xhr", "get").unwrap();
            assert!(!check_options(&filter, &request));
            let request = request::Request::new(url, "", "xhr", "post").unwrap();
            assert!(check_options(&filter, &request));
            let request = request::Request::new(url, "", "xhr", "head").unwrap();
            assert!(check_options(&filter, &request));
            let request = request::Request::new(url, "", "xhr", "").unwrap();
            assert!(!check_options(&filter, &request));
        }

        {
            let filter = NetworkFilter::parse("||foo", true, Default::default()).unwrap();
            let request = request::Request::new(url, "", "xhr", "post").unwrap();
            assert!(check_options(&filter, &request));
        }

        {
            let filter =
                NetworkFilter::parse("||foo$xhr,method=post", true, Default::default()).unwrap();
            let request = request::Request::new(url, "", "xhr", "post").unwrap();
            assert!(check_options(&filter, &request));
            let request = request::Request::new(url, "", "xhr", "get").unwrap();
            assert!(!check_options(&filter, &request));
            let request = request::Request::new(url, "", "script", "post").unwrap();
            assert!(!check_options(&filter, &request));
        }

        {
            let filter =
                NetworkFilter::parse("||foo$xhr,method=get", true, Default::default()).unwrap();
            let request = request::Request::new(url, "", "xhr", "get").unwrap();
            assert!(check_options(&filter, &request));
        }

        {
            let filter =
                NetworkFilter::parse("||foo$xhr,method=head", true, Default::default()).unwrap();
            let request = request::Request::new(url, "", "xhr", "head").unwrap();
            assert!(check_options(&filter, &request));
        }
    }

    #[test]
    fn check_domain_option_subsetting_works() {
        {
            let network_filter = NetworkFilter::parse(
                "adv$domain=example.com|~foo.example.com",
                true,
                Default::default(),
            )
            .unwrap();
            assert!(
                network_filter.matches_test(
                    &request::Request::new("http://example.net/adv", "http://example.com", "", "")
                        .unwrap()
                )
            );
            assert!(
                !network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://foo.example.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
            assert!(
                !network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://subfoo.foo.example.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
            assert!(
                network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://bar.example.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
            assert!(
                !network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://anotherexample.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
        }
        {
            let network_filter = NetworkFilter::parse(
                "adv$domain=~example.com|~foo.example.com",
                true,
                Default::default(),
            )
            .unwrap();
            assert!(
                !network_filter.matches_test(
                    &request::Request::new("http://example.net/adv", "http://example.com", "", "")
                        .unwrap()
                )
            );
            assert!(
                !network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://foo.example.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
            assert!(
                !network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://subfoo.foo.example.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
            assert!(
                !network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://bar.example.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
            assert!(
                network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://anotherexample.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
        }
        {
            let network_filter = NetworkFilter::parse(
                "adv$domain=example.com|foo.example.com",
                true,
                Default::default(),
            )
            .unwrap();
            assert!(
                network_filter.matches_test(
                    &request::Request::new("http://example.net/adv", "http://example.com", "", "")
                        .unwrap()
                )
            );
            assert!(
                network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://foo.example.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
            assert!(
                network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://subfoo.foo.example.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
            assert!(
                network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://bar.example.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
            assert!(
                !network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://anotherexample.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
        }
        {
            let network_filter = NetworkFilter::parse(
                "adv$domain=~example.com|foo.example.com",
                true,
                Default::default(),
            )
            .unwrap();
            assert!(
                !network_filter.matches_test(
                    &request::Request::new("http://example.net/adv", "http://example.com", "", "")
                        .unwrap()
                )
            );
            assert!(
                !network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://foo.example.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
            assert!(
                !network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://subfoo.foo.example.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
            assert!(
                !network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://bar.example.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
            assert!(
                !network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://anotherexample.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
        }
        {
            let network_filter =
                NetworkFilter::parse("adv$domain=com|~foo.com", true, Default::default()).unwrap();
            assert!(network_filter.matches_test(
                &request::Request::new("http://example.net/adv", "http://com", "", "").unwrap()
            ));
            assert!(!network_filter.matches_test(
                &request::Request::new("http://example.net/adv", "http://foo.com", "", "").unwrap()
            ));
            assert!(
                !network_filter.matches_test(
                    &request::Request::new(
                        "http://example.net/adv",
                        "http://subfoo.foo.com",
                        "",
                        ""
                    )
                    .unwrap()
                )
            );
            assert!(network_filter.matches_test(
                &request::Request::new("http://example.net/adv", "http://bar.com", "", "").unwrap()
            ));
            assert!(!network_filter.matches_test(
                &request::Request::new("http://example.net/adv", "http://co.uk", "", "").unwrap()
            ));
        }
    }

    #[test]
    fn check_unicode_handled() {
        filter_match_url(
            "||firstrowsports.li/frame/",
            "https://firstrowsports.li/frame/bar",
            true,
        );
        filter_match_url(
            "||fırstrowsports.eu/pu/",
            "https://fırstrowsports.eu/pu/foo",
            true,
        );
        filter_match_url(
            "||fırstrowsports.eu/pu/",
            "https://xn--frstrowsports-39b.eu/pu/foo",
            true,
        );

        filter_match_url("||atđhe.net/pu/", "https://atđhe.net/pu/foo", true);
        filter_match_url("||atđhe.net/pu/", "https://xn--athe-1ua.net/pu/foo", true);

        filter_match_url("foo", "https://example.com/Ѥ/foo", true);
        filter_match_url("Ѥ", "https://example.com/Ѥ/foo", true);
    }

    #[test]
    fn check_regex_escaping_handled() {
        // A few rules that are not correctly escaped for rust Regex
        {
            // regex escaping "\/" unrecognised
            let filter =
                r#"/^https?:\/\/.*(bitly|bit)\.(com|ly)\/.*/$domain=123movies.com|1337x.to"#;
            let network_filter = NetworkFilter::parse(filter, true, Default::default()).unwrap();
            let url = "https://bit.ly/bar/";
            let source = "http://123movies.com";
            let request = request::Request::new(url, source, "", "").unwrap();
            assert!(
                network_filter.matches_test(&request),
                "Expected match for {filter} on {url}"
            );
        }
        {
            // regex escaping "\:" unrecognised
            let filter = r#"/\:\/\/data.*\.com\/[a-zA-Z0-9]{30,}/$third-party,xmlhttprequest"#;
            let network_filter = NetworkFilter::parse(filter, true, Default::default()).unwrap();
            let url = "https://data.foo.com/9VjjrjU9Or2aqkb8PDiqTBnULPgeI48WmYEHkYer";
            let source = "http://123movies.com";
            let request = request::Request::new(url, source, "xmlhttprequest", "").unwrap();
            assert!(
                network_filter.matches_test(&request),
                "Expected match for {filter} on {url}"
            );
        }
        //
        {
            let filter = r#"/\.(accountant|bid|click|club|com|cricket|date|download|faith|link|loan|lol|men|online|party|racing|review|science|site|space|stream|top|trade|webcam|website|win|xyz|com)\/(([0-9]{2,9})(\.|\/)(css|\?)?)$/$script,stylesheet,third-party,xmlhttprequest"#;
            let network_filter = NetworkFilter::parse(filter, true, Default::default()).unwrap();
            let url = "https://hello.club/123.css";
            let source = "http://123movies.com";
            let request = request::Request::new(url, source, "stylesheet", "").unwrap();
            assert!(
                network_filter.matches_test(&request),
                "Expected match for {filter} on {url}"
            );
        }
    }

    #[test]
    // Backslashes in plain patterns are literal characters, not regex escapes.
    fn check_pattern_backslash_is_literal() {
        let url = r"https://gamer.no/?module=Tumedia\DFProxy\Modules";
        filter_match_url(r"||gamer.no/?module=Tumedia\DFProxy\Modules", url, true);
        filter_match_url(r"||gamer.no/?module=Tumedia\DFProxy\Modules^", url, true);
        filter_match_url(r"||gamer.no/*Tumedia\DFProxy\Modules", url, true);

        filter_match_url(r"?a=x\d^", r"https://example.com/?a=x\d", true);
        filter_match_url(r"?a=x\d^", "https://example.com/?a=x5", false);
    }

    #[test]
    fn check_pattern_backslash_does_not_break_other_filters() {
        // These filters are fused into a single regex by the optimizer.
        let engine = crate::Engine::new_with_list_text("/ads*x.js\n/ads*\\m");
        let request =
            request::Request::new("https://example.com/ads/1/x.js", "", "script", "").unwrap();
        assert!(engine.check_network_request(&request).should_block());
    }

    #[test]
    fn check_pattern_consecutive_separators() {
        filter_match_url("/ads^^x", "https://example.com/ads//x", true);
        filter_match_url("/ads^^x", "https://example.com/ads/x", false);
        filter_match_url("/ads^^^x", "https://example.com/ads/?/x", true);
        // Only the last separator can match the end of the URL.
        filter_match_url("/ads^^", "https://example.com/ads/", true);
        filter_match_url("/ads^^", "https://example.com/ads", false);
    }

    #[test]
    #[cfg(feature = "debug-info")]
    fn check_lookaround_regex_handled() {
        {
            use crate::Engine;
            let filter = r#"/^https?:\/\/([0-9a-z\-]+\.)?(9anime|animeland|animenova|animeplus|animetoon|animewow|gamestorrent|goodanime|gogoanime|igg-games|kimcartoon|memecenter|readcomiconline|toonget|toonova|watchcartoononline)\.[a-z]{2,4}\/(?!([Ee]xternal|[Ii]mages|[Ss]cripts|[Uu]ploads|ac|ajax|assets|combined|content|cov|cover|(img\/bg)|(img\/icon)|inc|jwplayer|player|playlist-cat-rss|static|thumbs|wp-content|wp-includes)\/)(.*)/$image,other,script,~third-party,xmlhttprequest,domain=~animeland.hu"#;
            let engine = Engine::new_with_list_text(filter);
            let url = "https://9anime.to/watch/episode-1";
            let source = "https://9anime.to";
            let request = request::Request::new(url, source, "script", "").unwrap();
            assert_eq!(
                engine
                    .get_debug_info()
                    .regex_debug_info
                    .compiled_regex_count,
                0
            );
            // Regex can't be compiled, so no match.
            assert!(
                !engine.check_network_request(&request).should_block(),
                "Expected no match for {filter} on {url}"
            );
            assert_eq!(
                engine
                    .get_debug_info()
                    .regex_debug_info
                    .compiled_regex_count,
                1
            );
        }
    }

    #[test]
    fn check_empty_host_anchor_matches() {
        {
            let filter = "||$domain=auth.wi-fi.ru";
            let network_filter = NetworkFilter::parse(filter, true, Default::default()).unwrap();
            let url = "https://example.com/ad.js";
            let source = "http://auth.wi-fi.ru";
            let request = request::Request::new(url, source, "script", "").unwrap();
            assert!(
                network_filter.matches_test(&request),
                "Expected match for {filter} on {url}"
            );
        }
        {
            let filter = "@@||$domain=auth.wi-fi.ru";
            let network_filter = NetworkFilter::parse(filter, true, Default::default()).unwrap();
            let url = "https://example.com/ad.js";
            let source = "http://auth.wi-fi.ru";
            let request = request::Request::new(url, source, "script", "").unwrap();
            assert!(
                network_filter.matches_test(&request),
                "Expected match for {filter} on {url}"
            );
        }
    }

    #[test]
    fn check_url_path_regex_matches() {
        {
            let filter = "@@||www.google.com/aclk?*&adurl=$document,~third-party";
            let network_filter = NetworkFilter::parse(filter, true, Default::default()).unwrap();
            let url = "https://www.google.com/aclk?sa=l&ai=DChcSEwioqMfq5ovjAhVvte0KHXBYDKoYABAJGgJkZw&sig=AOD64_0IL5OYOIkZA7qWOBt0yRmKL4hKJw&ctype=5&q=&ved=0ahUKEwjQ88Hq5ovjAhXYiVwKHWAgB5gQww8IXg&adurl=";
            let source = "https://www.google.com/aclk?sa=l&ai=DChcSEwioqMfq5ovjAhVvte0KHXBYDKoYABAJGgJkZw&sig=AOD64_0IL5OYOIkZA7qWOBt0yRmKL4hKJw&ctype=5&q=&ved=0ahUKEwjQ88Hq5ovjAhXYiVwKHWAgB5gQww8IXg&adurl=";
            let request = request::Request::new(url, source, "document", "").unwrap();
            assert!(!request.is_third_party);
            assert!(
                network_filter.matches_test(&request),
                "Expected match for {filter} on {url}"
            );
        }
        {
            let filter = "@@||www.google.*/aclk?$first-party";
            let network_filter = NetworkFilter::parse(filter, true, Default::default()).unwrap();
            let url = "https://www.google.com/aclk?sa=l&ai=DChcSEwioqMfq5ovjAhVvte0KHXBYDKoYABAJGgJkZw&sig=AOD64_0IL5OYOIkZA7qWOBt0yRmKL4hKJw&ctype=5&q=&ved=0ahUKEwjQ88Hq5ovjAhXYiVwKHWAgB5gQww8IXg&adurl=";
            let source = "https://www.google.com/aclk?sa=l&ai=DChcSEwioqMfq5ovjAhVvte0KHXBYDKoYABAJGgJkZw&sig=AOD64_0IL5OYOIkZA7qWOBt0yRmKL4hKJw&ctype=5&q=&ved=0ahUKEwjQ88Hq5ovjAhXYiVwKHWAgB5gQww8IXg&adurl=";
            let request = request::Request::new(url, source, "main_frame", "").unwrap();
            assert!(!request.is_third_party);
            assert!(
                network_filter.matches_test(&request),
                "Expected match for {filter} on {url}"
            );
        }
    }

    #[test]
    fn check_get_url_after_hostname_handles_bad_input() {
        // The function requires an anchored occurrence of the filter hostname
        // within the request hostname (`rel`), and the request hostname to
        // necessarily be there in the URL, but should fail gracefully if that
        // is not the case. Graceful failure here is returning an empty string
        // for the rest of the URL.
        let rel = anchored_hostname_index("google.com", "www.google.com", false).unwrap();
        assert_eq!(
            get_url_after_hostname(
                "https://www.google.com/ad",
                "www.google.com",
                rel,
                "google.com"
            ),
            "/ad"
        );
        assert_eq!(
            get_url_after_hostname(
                "https://www.google.com/?aclksa=l&ai=DChcSEwioqMfq5",
                "www.google.com",
                rel,
                "google.com"
            ),
            "/?aclksa=l&ai=DChcSEwioqMfq5"
        );
        let rel = anchored_hostname_index("www.google.com", "www.google.com", false).unwrap();
        assert_eq!(
            get_url_after_hostname(
                "https://www.google.com/?aclksa=l&ai=DChcSEwioqMfq5",
                "www.google.com",
                rel,
                "www.google.com"
            ),
            "/?aclksa=l&ai=DChcSEwioqMfq5"
        );
        // No anchored occurrence of `google.com` in `www.youtube.com`.
        assert!(anchored_hostname_index("google.com", "www.youtube.com", false).is_none());
        // The request hostname not being found in the URL also yields an empty tail.
        assert_eq!(
            get_url_after_hostname("https://www.youtube.com/ad", "youtube.org", 0, "google.com"),
            ""
        );
        let rel =
            anchored_hostname_index("tracker.com", "xtracker.com.tracker.com", false).unwrap();
        assert_eq!(
            get_url_after_hostname(
                "https://xtracker.com.tracker.com/ad",
                "xtracker.com.tracker.com",
                rel,
                "tracker.com"
            ),
            "/ad"
        );
    }
}
