//! This file contains the implementation of network filter matching logic for a filtering system.
//! It provides functions to check if a given network request matches specific filter patterns based
//! on various criteria, including hostname anchoring, pattern matching, and regular expressions.
//! The file also handles domain-specific options and ensures that requests are filtered according
//! to their type, protocol, and party (first-party or third-party). The code is designed to
//! efficiently determine if a request should be blocked or allowed based on the defined filters.

use memchr::memmem;

use crate::filters::network::{NetworkFilterMask, NetworkFilterMaskHelper};
use crate::regex_manager::RegexManager;
use crate::request;
use crate::utils::{self, Hash};
use std::collections::HashMap;

fn get_url_after_hostname<'a>(
    url: &'a str,
    request_hostname: &str,
    filter_hostname: &str,
    wildcard_filter_hostname: bool,
) -> &'a str {
    if let Some(end) = url_offset_after_anchored_hostname(
        url,
        request_hostname,
        filter_hostname,
        wildcard_filter_hostname,
    ) {
        return &url[end..];
    }
    // The filter hostname is not in the URL. Fail the same way as before: an empty tail.
    let start = memmem::find(url.as_bytes(), filter_hostname.as_bytes())
        .unwrap_or(url.len() - filter_hostname.len());
    &url[start + filter_hostname.len()..]
}

/// Byte index just after the anchored `filter_hostname` inside `url`.
///
/// The anchor is resolved against `request_hostname` (not the raw URL) so a hit
/// inside an earlier label, such as `tracker.com` in `xtracker.com`, is skipped
/// in favor of the label-boundaried occurrence.
fn url_offset_after_anchored_hostname(
    url: &str,
    request_hostname: &str,
    filter_hostname: &str,
    wildcard_filter_hostname: bool,
) -> Option<usize> {
    if filter_hostname.is_empty() || request_hostname.is_empty() {
        return None;
    }
    let rel = anchored_hostname_index(filter_hostname, request_hostname, wildcard_filter_hostname)?;
    let host_at = memmem::find(url.as_bytes(), request_hostname.as_bytes())?;
    let end = host_at + rel + filter_hostname.len();
    if end <= url.len() { Some(end) } else { None }
}

/// Index of a label-boundaried occurrence of `filter_hostname` in `hostname`.
///
/// `memmem` returns the first hit, which may sit inside a longer label
/// (`tracker.com` inside `xtracker.com`). Later hits are checked too. Without a
/// wildcard, the rightmost hit is the one nearest the end of the host, which is
/// where the rest of the pattern is applied. A wildcard consumes the middle, so
/// the leftmost hit is kept.
fn anchored_hostname_index(
    filter_hostname: &str,
    hostname: &str,
    wildcard_filter_hostname: bool,
) -> Option<usize> {
    let filter_hostname_len = filter_hostname.len();
    let hostname_len = hostname.len();
    if filter_hostname_len == 0 || filter_hostname_len > hostname_len {
        return None;
    }
    if filter_hostname_len == hostname_len {
        return if filter_hostname == hostname {
            Some(0)
        } else {
            None
        };
    }

    let hostname_bytes = hostname.as_bytes();
    let mut search_from = 0;
    let mut found = None;
    while search_from + filter_hostname_len <= hostname_len {
        let Some(rel) = memmem::find(&hostname_bytes[search_from..], filter_hostname.as_bytes())
        else {
            break;
        };
        let match_index = search_from + rel;
        if hostname_label_anchored(
            filter_hostname,
            hostname,
            match_index,
            wildcard_filter_hostname,
        ) {
            if wildcard_filter_hostname {
                return Some(match_index);
            }
            found = Some(match_index);
        }
        search_from = match_index + 1;
    }
    found
}

fn hostname_label_anchored(
    filter_hostname: &str,
    hostname: &str,
    match_index: usize,
    wildcard_filter_hostname: bool,
) -> bool {
    let filter_hostname_len = filter_hostname.len();
    let hostname_len = hostname.len();
    if match_index == 0 {
        // `filter_hostname` is a prefix of `hostname` and needs to match full a label.
        //
        // Examples (filter_hostname, hostname):
        //   * (foo, foo.com)
        //   * (sub.foo, sub.foo.com)
        wildcard_filter_hostname
            || filter_hostname.ends_with('.')
            || hostname[filter_hostname_len..].starts_with('.')
    } else if match_index == hostname_len - filter_hostname_len {
        // `filter_hostname` is a suffix of `hostname`.
        //
        // Examples (filter_hostname, hostname):
        //    * (foo.com, sub.foo.com)
        //    * (com, foo.com)
        filter_hostname.starts_with('.') || hostname[match_index - 1..].starts_with('.')
    } else {
        // `filter_hostname` is infix of `hostname` and needs match full labels
        (wildcard_filter_hostname
            || filter_hostname.ends_with('.')
            || hostname[match_index + filter_hostname_len..].starts_with('.'))
            && (filter_hostname.starts_with('.') || hostname[match_index - 1..].starts_with('.'))
    }
}

/// Handle hostname anchored filters, given 'hostname' from ||hostname and
/// request's hostname, check if there is a match. This is tricky because
/// filters authors rely and different assumption. We can have prefix of suffix
/// matches of anchor.
fn is_anchored_by_hostname(
    filter_hostname: &str,
    hostname: &str,
    wildcard_filter_hostname: bool,
) -> bool {
    let filter_hostname_len = filter_hostname.len();
    // Corner-case, if `filterHostname` is empty, then it's a match
    if filter_hostname_len == 0 {
        return true;
    }
    let hostname_len = hostname.len();

    if filter_hostname_len > hostname_len {
        // `filterHostname` cannot be longer than actual hostname
        false
    } else if filter_hostname_len == hostname_len {
        // If they have the same len(), they should be equal
        filter_hostname == hostname
    } else {
        anchored_hostname_index(filter_hostname, hostname, wildcard_filter_hostname).is_some()
    }
}

// pattern
fn check_pattern_plain_filter_filter<'a, FiltersIter>(
    mask: NetworkFilterMask,
    mut filters: FiltersIter,
    request: &request::Request,
) -> bool
where
    FiltersIter: Iterator<Item = &'a str> + ExactSizeIterator,
{
    if filters.len() == 0 {
        return true;
    }

    let request_url = request.get_url(mask.match_case());
    filters.any(|f| memmem::find(request_url.as_bytes(), f.as_bytes()).is_some())
}

// pattern|
fn check_pattern_right_anchor_filter<'a, FiltersIter>(
    mask: NetworkFilterMask,
    mut filters: FiltersIter,
    request: &request::Request,
) -> bool
where
    FiltersIter: Iterator<Item = &'a str> + ExactSizeIterator,
{
    if filters.len() == 0 {
        return true;
    }
    let request_url = request.get_url(mask.match_case());
    filters.any(|f| request_url.ends_with(f))
}

// |pattern
fn check_pattern_left_anchor_filter<'a, FiltersIter>(
    mask: NetworkFilterMask,
    mut filters: FiltersIter,
    request: &request::Request,
) -> bool
where
    FiltersIter: Iterator<Item = &'a str> + ExactSizeIterator,
{
    if filters.len() == 0 {
        return true;
    }
    let request_url = request.get_url(mask.match_case());
    filters.any(|f| request_url.starts_with(f))
}

// |pattern|
fn check_pattern_left_right_anchor_filter<'a, FiltersIter>(
    mask: NetworkFilterMask,
    mut filters: FiltersIter,
    request: &request::Request,
) -> bool
where
    FiltersIter: Iterator<Item = &'a str> + ExactSizeIterator,
{
    if filters.len() == 0 {
        return true;
    }
    let request_url = request.get_url(mask.match_case());
    filters.any(|f| request_url == f)
}

// pattern*^
fn check_pattern_regex_filter_at<'a, FiltersIter>(
    mask: NetworkFilterMask,
    filters: FiltersIter,
    key: u64,
    request: &request::Request,
    start_from: usize,
    regex_manager: &mut RegexManager,
) -> bool
where
    FiltersIter: Iterator<Item = &'a str> + ExactSizeIterator,
{
    let request_url = request.get_url(mask.match_case());
    regex_manager.matches(mask, filters, key, &request_url[start_from..])
}

fn check_pattern_regex_filter<'a, FiltersIter>(
    mask: NetworkFilterMask,
    filters: FiltersIter,
    key: u64,
    request: &request::Request,
    regex_manager: &mut RegexManager,
) -> bool
where
    FiltersIter: Iterator<Item = &'a str> + ExactSizeIterator,
{
    check_pattern_regex_filter_at(mask, filters, key, request, 0, regex_manager)
}

// ||pattern*^
fn check_pattern_hostname_anchor_regex_filter<'a, FiltersIter>(
    mask: NetworkFilterMask,
    filters: FiltersIter,
    hostname: Option<&'a str>,
    key: u64,
    request: &request::Request,
    regex_manager: &mut RegexManager,
) -> bool
where
    FiltersIter: Iterator<Item = &'a str> + ExactSizeIterator,
{
    let request_url = request.get_url(mask.match_case());
    let wildcard = mask.contains(NetworkFilterMask::IS_HOSTNAME_REGEX);
    hostname
        .as_ref()
        .map(|hostname| {
            if is_anchored_by_hostname(hostname, &request.hostname, wildcard) {
                let start_from = url_offset_after_anchored_hostname(
                    request_url,
                    &request.hostname,
                    hostname,
                    wildcard,
                )
                .unwrap_or_else(|| {
                    memmem::find(request_url.as_bytes(), hostname.as_bytes()).unwrap_or_default()
                        + hostname.len()
                });
                check_pattern_regex_filter_at(
                    mask,
                    filters,
                    key,
                    request,
                    start_from.min(request_url.len()),
                    regex_manager,
                )
            } else {
                false
            }
        })
        .unwrap_or_else(|| unreachable!()) // no match if filter has no hostname - should be unreachable
}

// ||pattern|
fn check_pattern_hostname_right_anchor_filter<'a, FiltersIter>(
    mask: NetworkFilterMask,
    filters: FiltersIter,
    hostname: Option<&'a str>,
    request: &request::Request,
) -> bool
where
    FiltersIter: Iterator<Item = &'a str> + ExactSizeIterator,
{
    hostname
        .as_ref()
        .map(|hostname| {
            if is_anchored_by_hostname(
                hostname,
                &request.hostname,
                mask.contains(NetworkFilterMask::IS_HOSTNAME_REGEX),
            ) {
                if filters.len() == 0 {
                    // In this specific case it means that the specified hostname should match
                    // at the end of the hostname of the request. This allows to prevent false
                    // positive like ||foo.bar which would match https://foo.bar.baz where
                    // ||foo.bar^ would not.
                    // A trailing dot in either hostname (e.g. `example.com.`) is treated as
                    // equivalent to no trailing dot for matching purposes.
                    let request_hostname = request
                        .hostname
                        .strip_suffix('.')
                        .unwrap_or(&request.hostname);
                    let filter_hostname = hostname.strip_suffix('.').unwrap_or(hostname);
                    request_hostname.len() == filter_hostname.len()        // if lengths are equal, hostname equality is implied by anchoring check
                          || request_hostname.ends_with(filter_hostname)
                } else {
                    check_pattern_right_anchor_filter(mask, filters, request)
                }
            } else {
                false
            }
        })
        .unwrap_or_else(|| unreachable!()) // no match if filter has no hostname - should be unreachable
}

// |||pattern|
fn check_pattern_hostname_left_right_anchor_filter<'a, FiltersIter>(
    mask: NetworkFilterMask,
    mut filters: FiltersIter,
    hostname: Option<&'a str>,
    request: &request::Request,
) -> bool
where
    FiltersIter: Iterator<Item = &'a str> + ExactSizeIterator,
{
    // Since this is not a regex, the filter pattern must follow the hostname
    // with nothing in between. So we extract the part of the URL following
    // after hostname and will perform the matching on it.

    hostname
        .as_ref()
        .map(|hostname| {
            if is_anchored_by_hostname(
                hostname,
                &request.hostname,
                mask.contains(NetworkFilterMask::IS_HOSTNAME_REGEX),
            ) {
                let request_url = request.get_url(mask.match_case());
                if filters.len() == 0 {
                    return true;
                }
                let url_after_hostname = get_url_after_hostname(
                    request_url,
                    &request.hostname,
                    hostname,
                    mask.contains(NetworkFilterMask::IS_HOSTNAME_REGEX),
                );
                filters.any(|f| {
                    // Since it must follow immediatly after the hostname and be a suffix of
                    // the URL, we conclude that filter must be equal to the part of the
                    // url following the hostname.
                    url_after_hostname == f
                })
            } else {
                false
            }
        })
        .unwrap_or_else(|| unreachable!()) // no match if filter has no hostname - should be unreachable
}

// ||pattern + left-anchor => This means that a plain pattern needs to appear
// exactly after the hostname, with nothing in between.
fn check_pattern_hostname_left_anchor_filter<'a, FiltersIter>(
    mask: NetworkFilterMask,
    mut filters: FiltersIter,
    hostname: Option<&'a str>,
    request: &request::Request,
) -> bool
where
    FiltersIter: Iterator<Item = &'a str> + ExactSizeIterator,
{
    hostname
        .as_ref()
        .map(|hostname| {
            if is_anchored_by_hostname(
                hostname,
                &request.hostname,
                mask.contains(NetworkFilterMask::IS_HOSTNAME_REGEX),
            ) {
                if filters.len() == 0 {
                    return true;
                }
                let request_url = request.get_url(mask.match_case());
                let url_after_hostname = get_url_after_hostname(
                    request_url,
                    &request.hostname,
                    hostname,
                    mask.contains(NetworkFilterMask::IS_HOSTNAME_REGEX),
                );
                filters.any(|f| {
                    // Since this is not a regex, the filter pattern must follow the hostname
                    // with nothing in between. So we extract the part of the URL following
                    // after hostname and will perform the matching on it.
                    url_after_hostname.starts_with(f)
                })
            } else {
                false
            }
        })
        .unwrap_or_else(|| unreachable!()) // no match if filter has no hostname - should be unreachable
}

// ||pattern
fn check_pattern_hostname_anchor_filter<'a, FiltersIter>(
    mask: NetworkFilterMask,
    mut filters: FiltersIter,
    hostname: Option<&'a str>,
    request: &request::Request,
) -> bool
where
    FiltersIter: Iterator<Item = &'a str> + ExactSizeIterator,
{
    hostname
        .as_ref()
        .map(|hostname| {
            if is_anchored_by_hostname(
                hostname,
                &request.hostname,
                mask.contains(NetworkFilterMask::IS_HOSTNAME_REGEX),
            ) {
                if filters.len() == 0 {
                    return true;
                }
                let request_url = request.get_url(mask.match_case());
                let url_after_hostname = get_url_after_hostname(
                    request_url,
                    &request.hostname,
                    hostname,
                    mask.contains(NetworkFilterMask::IS_HOSTNAME_REGEX),
                );
                filters.any(|f| {
                    // Filter hostname does not necessarily have to be a full, proper hostname, part of it can be lumped together with the URL
                    url_after_hostname.contains(f)
                })
            } else {
                false
            }
        })
        .unwrap_or_else(|| unreachable!()) // no match if filter has no hostname - should be unreachable
}

/// Efficiently checks if a certain network filter matches against a network
/// request.
pub fn check_pattern<'a, FiltersIter>(
    mask: NetworkFilterMask,
    filters: FiltersIter,
    hostname: Option<&'a str>,
    key: u64,
    request: &request::Request,
    regex_manager: &mut RegexManager,
) -> bool
where
    FiltersIter: Iterator<Item = &'a str> + ExactSizeIterator,
{
    if mask.is_hostname_anchor() {
        if mask.is_regex() {
            check_pattern_hostname_anchor_regex_filter(
                mask,
                filters,
                hostname,
                key,
                request,
                regex_manager,
            )
        } else if mask.is_right_anchor() && mask.is_left_anchor() {
            check_pattern_hostname_left_right_anchor_filter(mask, filters, hostname, request)
        } else if mask.is_right_anchor() {
            check_pattern_hostname_right_anchor_filter(mask, filters, hostname, request)
        } else if mask.is_left_anchor() {
            check_pattern_hostname_left_anchor_filter(mask, filters, hostname, request)
        } else {
            check_pattern_hostname_anchor_filter(mask, filters, hostname, request)
        }
    } else if mask.is_regex() || mask.is_complete_regex() {
        check_pattern_regex_filter(mask, filters, key, request, regex_manager)
    } else if mask.is_left_anchor() && mask.is_right_anchor() {
        check_pattern_left_right_anchor_filter(mask, filters, request)
    } else if mask.is_left_anchor() {
        check_pattern_left_anchor_filter(mask, filters, request)
    } else if mask.is_right_anchor() {
        check_pattern_right_anchor_filter(mask, filters, request)
    } else {
        check_pattern_plain_filter_filter(mask, filters, request)
    }
}

#[inline]
pub fn check_options(mask: NetworkFilterMask, request: &request::Request) -> bool {
    // We first check requests based on type, protocol and party. This is really
    // cheap and should be done first.
    mask.check_cpt_allowed(&request.request_type)
        && (mask.first_party() || request.is_third_party)
        && (mask.third_party() || !request.is_third_party)
        && (!request.is_https || mask.for_https())
        && (!request.is_http || mask.for_http())
        && NetworkFilterMask::check_method_allowed(mask, request.method.as_ref())
}

#[inline]
pub fn check_included_domains_mapped(
    opt_domains: Option<&[u32]>,
    hostname_hashes: Option<&[Hash]>,
    mapping: &HashMap<Hash, u32>,
) -> bool {
    // Hostname must be among these domains to match
    if let Some(included_domains) = opt_domains.as_ref() {
        if let Some(hashes) = hostname_hashes {
            if hashes.iter().all(|h| {
                mapping
                    .get(h)
                    .is_none_or(|index| !utils::bin_lookup(included_domains, *index))
            }) {
                return false;
            }
        } else {
            // If there are domain restrictions but no hostname, we can't apply the rule
            return false;
        }
    }
    true
}

#[inline]
pub fn check_excluded_domains_mapped(
    opt_not_domains: Option<&[u32]>,
    hostname_hashes: Option<&[Hash]>,
    mapping: &HashMap<Hash, u32>,
) -> bool {
    if let Some(excluded_domains) = opt_not_domains.as_ref() {
        if let Some(hashes) = hostname_hashes {
            if hashes.iter().any(|h| {
                mapping
                    .get(h)
                    .is_some_and(|index| utils::bin_lookup(excluded_domains, *index))
            }) {
                return false;
            }
        } else {
            // If there are domain restrictions but no hostname
            // (i.e. about:blank for source), apply the rule anyway.
            return true;
        }
    }

    true
}

#[cfg(test)]
#[path = "../../tests/unit/filters/network_matchers.rs"]
mod unit_tests;
