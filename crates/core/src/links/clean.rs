//! Removes tracking parameters from a link.
//!
//! The tables are Viareto's own, built from the documentation of each service
//! where there is some, and from links in circulation. No list of another
//! project is copied: the well-known ones are under copyleft licenses
//! (`docs/reference/platforms.md`).
//!
//! A link without tracking parameters comes out byte for byte the same, and
//! the parameters that stay keep their order and their encoding.

use super::Hosts;
use crate::link::Link;

/// Parameters of one service, removed from links of every site.
struct Family {
    /// Exact names, or the start of a name when it ends with `*`.
    names: &'static [&'static str],
    #[cfg_attr(not(test), expect(dead_code, reason = "evidence for a reader"))]
    source: Source,
}

/// How a name got into the table.
#[cfg_attr(not(test), expect(dead_code, reason = "evidence for a reader"))]
enum Source {
    /// The service's own page, which named the parameters on 22 December
    /// 2026.
    Page(&'static str),
    /// The service or the pages the names belong to. They are known from links in
    /// circulation, and no public page of the service was found that names
    /// them.
    Seen(&'static str),
}

const EVERYWHERE: &[Family] = &[
    // Web analytics.
    Family {
        names: &["utm_*"],
        source: Source::Page("https://support.google.com/analytics/answer/10917952"),
    },
    Family {
        names: &["_gl"],
        source: Source::Page("https://support.google.com/analytics/answer/10071811"),
    },
    Family {
        names: &["_ga"],
        source: Source::Seen("Google Analytics' older cross-domain linker"),
    },
    Family {
        names: &["mtm_*", "matomo_*"],
        source: Source::Page(
            "https://matomo.org/faq/reports/what-is-campaign-tracking-and-why-it-is-important/",
        ),
    },
    Family {
        names: &[
            "pk_campaign",
            "pk_cid",
            "pk_content",
            "pk_keyword",
            "pk_kwd",
            "pk_medium",
            "pk_source",
            "piwik_*",
        ],
        source: Source::Seen("Matomo's names from when it was called Piwik"),
    },
    Family {
        names: &[
            "at_campaign",
            "at_medium",
            "at_custom1",
            "at_custom2",
            "at_custom3",
            "at_custom4",
            "at_emailtype",
            "at_ptr_name",
            "xtor",
        ],
        source: Source::Seen("Piano Analytics, before that AT Internet"),
    },
    Family {
        names: &["wt_mc", "wt_zmc", "wt.mc_id", "wt.mc_ev", "wt.srch"],
        source: Source::Seen("Mapp Intelligence and Webtrends campaigns"),
    },
    Family {
        names: &["s_kwcid", "ef_id"],
        source: Source::Page(
            "https://experienceleague.adobe.com/en/docs/advertising/integrations/analytics/ids",
        ),
    },
    Family {
        names: &["s_cid"],
        source: Source::Seen("Adobe Analytics campaigns"),
    },
    Family {
        names: &["_openstat", "yclid", "ysclid"],
        source: Source::Seen("Yandex Direct and Metrica"),
    },
    // Advertising.
    Family {
        names: &["gclid"],
        source: Source::Page("https://support.google.com/google-ads/answer/9744275"),
    },
    Family {
        names: &["gad_source", "gad_campaignid"],
        source: Source::Page("https://support.google.com/google-ads/answer/16193746"),
    },
    Family {
        names: &["gbraid", "wbraid"],
        source: Source::Page("https://support.google.com/analytics/answer/11367152"),
    },
    Family {
        names: &["gclsrc", "dclid", "srsltid"],
        source: Source::Seen("Google Ads, Campaign Manager and Merchant Center"),
    },
    Family {
        names: &[
            "fbclid",
            "fb_action_ids",
            "fb_action_types",
            "fb_comment_id",
            "fb_ref",
            "fb_source",
        ],
        source: Source::Seen("Facebook"),
    },
    Family {
        names: &["msclkid"],
        source: Source::Seen("Microsoft Advertising"),
    },
    Family {
        names: &["twclid"],
        source: Source::Seen("X Ads"),
    },
    Family {
        names: &["ttclid"],
        source: Source::Page("https://ads.tiktok.com/resources/help/article/tiktok-click-id"),
    },
    Family {
        names: &["li_fat_id"],
        source: Source::Page(
            "https://learn.microsoft.com/en-us/linkedin/marketing/conversions/enabling-first-party-cookies",
        ),
    },
    Family {
        names: &["epik"],
        source: Source::Page(
            "https://developers.pinterest.com/docs/track-conversions/track-conversions-in-the-api/",
        ),
    },
    Family {
        names: &["sccid"],
        source: Source::Seen("Snapchat Ads"),
    },
    Family {
        names: &["rdt_cid"],
        source: Source::Seen("Reddit Ads"),
    },
    Family {
        names: &["irclickid", "irgwc"],
        source: Source::Seen("Impact"),
    },
    Family {
        names: &["cjevent"],
        source: Source::Seen("CJ Affiliate"),
    },
    Family {
        names: &["_branch_match_id", "_branch_referrer"],
        source: Source::Seen("Branch"),
    },
    Family {
        names: &["wickedid"],
        source: Source::Seen("Wicked Reports"),
    },
    // Mail and marketing automation.
    Family {
        names: &["mc_cid", "mc_eid"],
        source: Source::Page("https://mailchimp.com/developer/marketing/concepts/e-commerce"),
    },
    Family {
        names: &["mc_tc"],
        source: Source::Seen("Mailchimp"),
    },
    Family {
        names: &[
            "_hsenc",
            "_hsmi",
            "__hssc",
            "__hstc",
            "__hsfp",
            "hsa_*",
            "hsctatracking",
        ],
        source: Source::Seen("HubSpot"),
    },
    Family {
        names: &["mkt_tok"],
        source: Source::Page(
            "https://experienceleague.adobe.com/en/docs/marketo/using/product-docs/email-marketing/general/functions-in-the-editor/disable-tracking-for-an-email-link",
        ),
    },
    Family {
        names: &["_kx"],
        source: Source::Page("https://help.klaviyo.com/hc/en-us/articles/360034666712"),
    },
    Family {
        names: &["_ke"],
        source: Source::Seen("Klaviyo's older name"),
    },
    Family {
        names: &["vero_conv", "vero_id"],
        source: Source::Seen("Vero"),
    },
    Family {
        names: &["oly_anon_id", "oly_enc_id"],
        source: Source::Seen("Omeda Olytics"),
    },
    Family {
        names: &["__s"],
        source: Source::Seen("Drip"),
    },
    Family {
        names: &["vgo_ee"],
        source: Source::Seen("ActiveCampaign"),
    },
    Family {
        names: &["ml_subscriber", "ml_subscriber_hash"],
        source: Source::Seen("MailerLite"),
    },
    Family {
        names: &["dm_i", "dm_t"],
        source: Source::Seen("Dotdigital"),
    },
    Family {
        names: &["spjobid", "spmailingid", "spreportid", "spuserid"],
        source: Source::Seen("Acoustic Campaign, before that Silverpop"),
    },
    Family {
        names: &[
            "sc_customer",
            "sc_eh",
            "sc_lid",
            "sc_llid",
            "sc_src",
            "sc_uid",
        ],
        source: Source::Seen("SAP Emarsys"),
    },
    Family {
        names: &["_bta_c", "_bta_tid"],
        source: Source::Seen("Bronto"),
    },
    Family {
        names: &["trk_contact", "trk_module", "trk_msg", "trk_sid"],
        source: Source::Seen("Listrak"),
    },
    Family {
        names: &["gdffi", "gdfms", "gdftrk"],
        source: Source::Seen("GetResponse"),
    },
];

/// Parameters that mean tracking on some sites only. The same names carry
/// content elsewhere.
struct Site {
    hosts: Hosts,
    /// The start of the path, for a site where only some pages use the names.
    path: &'static str,
    names: &'static [&'static str],
    #[cfg_attr(not(test), expect(dead_code, reason = "evidence for a reader"))]
    source: Source,
}

const ON_SITES: &[Site] = &[
    Site {
        hosts: Hosts::Below(&["youtube.com", "youtu.be"]),
        path: "/",
        names: &[
            "ab_channel",
            "embeds_referring_euri",
            "embeds_referring_origin",
            "feature",
            "pp",
            "si",
            "source_ve_path",
        ],
        source: Source::Seen("YouTube's Share button, related videos and embedded player"),
    },
    Site {
        hosts: Hosts::Below(&["open.spotify.com"]),
        path: "/",
        names: &["dl_branch", "nd", "si", "sp_cid"],
        source: Source::Seen("Spotify's Share button"),
    },
    Site {
        hosts: Hosts::Below(&["instagram.com"]),
        path: "/",
        names: &["igsh", "igshid", "ig_mid", "ig_rid"],
        source: Source::Seen("Instagram's Share button"),
    },
    Site {
        hosts: Hosts::Below(&["threads.net", "threads.com"]),
        path: "/",
        names: &["igshid", "slof", "xmt"],
        source: Source::Seen("Threads' Share button"),
    },
    Site {
        hosts: Hosts::Below(&["twitter.com", "x.com"]),
        path: "/",
        names: &["cn", "cxt", "ref_src", "ref_url", "s", "t"],
        source: Source::Seen("X's Share button and embedded posts"),
    },
    Site {
        hosts: Hosts::Below(&["facebook.com"]),
        path: "/",
        names: &[
            "__cft__*",
            "__tn__",
            "__xts__*",
            "comment_tracking",
            "eav",
            "fref",
            "hc_location",
            "hc_ref",
            "mibextid",
            "paipv",
            "rdid",
            "refsrc",
        ],
        source: Source::Seen("Facebook's Share button and feed"),
    },
    Site {
        hosts: Hosts::Below(&["tiktok.com"]),
        path: "/",
        names: &[
            "_d",
            "_r",
            "_t",
            "checksum",
            "is_copy_url",
            "is_from_webapp",
            "sec_user_id",
            "sender_device",
            "sender_web_id",
            "share_app_id",
            "share_app_name",
            "share_iid",
            "share_item_id",
            "share_link_id",
            "social_sharing",
            "tt_from",
            "u_code",
            "ugbiz_name",
            "web_id",
        ],
        source: Source::Seen("TikTok's Share button"),
    },
    Site {
        hosts: Hosts::Below(&["linkedin.com"]),
        path: "/",
        names: &[
            "eid",
            "licu",
            "lipi",
            "midsig",
            "midtoken",
            "originalsubdomain",
            "rcm",
            "refid",
            "trackingid",
            "trk",
            "trkemail",
        ],
        source: Source::Seen("LinkedIn's mails and Share button"),
    },
    Site {
        hosts: Hosts::Below(&["reddit.com"]),
        path: "/",
        names: &[
            "correlation_id",
            "rdt",
            "ref",
            "ref_campaign",
            "ref_source",
            "share_id",
        ],
        source: Source::Seen("Reddit's Share button and mails"),
    },
    Site {
        hosts: Hosts::SitesOf("google"),
        path: "/search",
        names: &[
            "aqs", "bih", "biw", "dpr", "ei", "gs_lcp", "gs_lcrp", "gs_lp", "iflsig", "oq", "rlz",
            "sa", "sca_esv", "sca_upv", "sclient", "source", "sourceid", "sxsrf", "uact", "ved",
        ],
        source: Source::Seen("Google's page of results"),
    },
    Site {
        hosts: Hosts::Below(&["bing.com"]),
        path: "/search",
        names: &[
            "cvid", "form", "ghacc", "ghc", "ghpl", "ghsh", "lq", "pq", "qs", "sc", "sk", "sp",
        ],
        source: Source::Seen("Bing's page of results"),
    },
    Site {
        hosts: Hosts::SitesOf("amazon"),
        path: "/",
        names: &[
            "_encoding",
            "content-id",
            "crid",
            "cv_ct_cx",
            "dib",
            "dib_tag",
            "linkcode",
            "linkid",
            "pd_rd_*",
            "pf_rd_*",
            "qid",
            "ref",
            "ref_",
            "sprefix",
            "sr",
        ],
        source: Source::Seen("Amazon's search, recommendations and affiliate links"),
    },
    Site {
        hosts: Hosts::SitesOf("ebay"),
        path: "/",
        names: &[
            "_trkparms",
            "_trksid",
            "amdata",
            "campid",
            "customid",
            "mkcid",
            "mkevt",
            "mkrid",
            "toolid",
        ],
        source: Source::Seen("eBay's recommendations and partner links"),
    },
    Site {
        hosts: Hosts::Below(&[
            "aliexpress.com",
            "aliexpress.us",
            "alibaba.com",
            "taobao.com",
            "tmall.com",
        ]),
        path: "/",
        names: &[
            "aff_fcid",
            "aff_fsk",
            "aff_platform",
            "aff_trace_key",
            "algo_exp_id",
            "algo_expid",
            "algo_pvid",
            "btsid",
            "pvid",
            "scm",
            "scm_id",
            "scm-url",
            "spm",
            "terminal_id",
            "ws_ab_test",
        ],
        source: Source::Seen("The recommendations and partner links of Alibaba's shops"),
    },
    Site {
        hosts: Hosts::Below(&["etsy.com"]),
        path: "/",
        names: &[
            "click_key",
            "click_sum",
            "frs",
            "ga_order",
            "ga_search_query",
            "ga_search_type",
            "ga_view_type",
            "ls",
            "organic_search_click",
            "ref",
        ],
        source: Source::Seen("Etsy's search and Share button"),
    },
    Site {
        hosts: Hosts::Below(&["bilibili.com"]),
        path: "/",
        names: &[
            "share_medium",
            "share_plat",
            "share_session_id",
            "share_source",
            "share_tag",
            "spm_id_from",
            "unique_k",
            "vd_source",
        ],
        source: Source::Seen("Bilibili's Share button"),
    },
    Site {
        hosts: Hosts::Below(&["imdb.com"]),
        path: "/",
        names: &["pf_rd_*", "ref_"],
        source: Source::Seen("IMDb's own pages"),
    },
    Site {
        hosts: Hosts::Below(&["netflix.com"]),
        path: "/",
        names: &["tctx", "trackid", "trkid"],
        source: Source::Seen("Netflix's own pages and mails"),
    },
    Site {
        hosts: Hosts::Below(&["steampowered.com", "steamcommunity.com"]),
        path: "/",
        names: &["snr"],
        source: Source::Seen("Steam's own pages"),
    },
    Site {
        hosts: Hosts::Below(&["twitch.tv"]),
        path: "/",
        names: &["tt_content", "tt_email_id", "tt_medium"],
        source: Source::Seen("Twitch's mails"),
    },
    Site {
        hosts: Hosts::Below(&["nytimes.com"]),
        path: "/",
        names: &["smid", "smtyp"],
        source: Source::Seen("The Share button of the New York Times"),
    },
    Site {
        hosts: Hosts::Below(&["theguardian.com"]),
        path: "/",
        names: &["cmp"],
        source: Source::Seen("The Guardian's Share button"),
    },
    Site {
        hosts: Hosts::Below(&["wikipedia.org", "wikimedia.org", "wiktionary.org"]),
        path: "/",
        names: &["wprov"],
        source: Source::Seen("Wikipedia's Share button and search widgets"),
    },
    Site {
        hosts: Hosts::Below(&["apple.com"]),
        path: "/",
        names: &["itscg", "itsct", "mttnsubad"],
        source: Source::Seen("Apple's badges and mails"),
    },
    Site {
        hosts: Hosts::Below(&["microsoft.com", "office.com"]),
        path: "/",
        names: &["ocid"],
        source: Source::Seen("Microsoft's own pages and campaigns"),
    },
    Site {
        hosts: Hosts::Below(&["substack.com"]),
        path: "/",
        names: &["isfreemail", "r", "showwelcomeonshare", "triedredirect"],
        source: Source::Seen("Substack's mails and Share button"),
    },
    Site {
        hosts: Hosts::Below(&["github.com"]),
        path: "/",
        names: &["email_source", "email_token"],
        source: Source::Seen("GitHub's mails"),
    },
    Site {
        hosts: Hosts::Below(&["medium.com"]),
        path: "/",
        names: &["source"],
        source: Source::Seen("Medium's mails and own pages"),
    },
    Site {
        hosts: Hosts::Below(&["quora.com"]),
        path: "/",
        names: &["ch", "oid", "share", "srid", "target_type"],
        source: Source::Seen("Quora's Share button and mails"),
    },
];

/// Pages that need a parameter the tables would remove.
struct Exception {
    hosts: Option<Hosts>,
    /// Text the path contains.
    path: &'static str,
    names: &'static [&'static str],
    #[cfg_attr(not(test), expect(dead_code, reason = "evidence for a reader"))]
    reason: &'static str,
}

const EXCEPTIONS: &[Exception] = &[
    Exception {
        hosts: Some(Hosts::Below(&["ga-dev-tools.google"])),
        path: "/",
        names: &["utm_*"],
        reason: "The campaign link builder takes the parameters as its input",
    },
    Exception {
        hosts: None,
        path: "/UnsubscribePage.html",
        names: &["mkt_tok"],
        reason: "Marketo's unsubscribe page finds the recipient by the token",
    },
    Exception {
        hosts: Some(Hosts::Below(&["marketo.com", "mktoweb.com"])),
        path: "/",
        names: &["mkt_tok"],
        reason: "Marketo's own pages find the recipient by the token",
    },
    Exception {
        hosts: Some(Hosts::Below(&[
            "hubspot.com",
            "hubspotemail.net",
            "hs-sites.com",
        ])),
        path: "/hs/",
        names: &["_hsenc", "_hsmi"],
        reason: "HubSpot's mail preference pages find the recipient by them",
    },
];

/// A cleaned link and the names of the parameters that are gone, in their
/// order and as they were written.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cleaned {
    pub link: Link,
    pub removed: Vec<String>,
}

/// Removes what only follows the user from a web link. `None` when there is
/// nothing to remove.
pub fn clean(link: &Link) -> Option<Cleaned> {
    if !link.is_web() {
        return None;
    }
    let host = link.host()?;
    let judge = Judge {
        host,
        path: link.url().path(),
    };
    let text = link.as_str();
    let (address, fragment) = match text.split_once('#') {
        Some((address, fragment)) => (address, Some(fragment)),
        None => (text, None),
    };
    let (address, query) = match address.split_once('?') {
        Some((address, query)) => (address, Some(query)),
        None => (address, None),
    };
    let mut removed = Vec::new();
    let address = judge.without_path_reference(address, &mut removed);
    let query = query.map(|query| {
        let parts: Vec<&str> = query
            .split('&')
            .filter(|pair| {
                let name = name_of(pair);
                let tracks = judge.is_tracking(&name);
                if tracks {
                    removed.push(name);
                }
                !tracks
            })
            .collect();
        parts.join("&")
    });
    let fragment = fragment.filter(|fragment| {
        let tracks = is_campaign_fragment(fragment);
        if tracks {
            removed.extend(fragment.split('&').map(name_of));
        }
        !tracks
    });
    if removed.is_empty() {
        return None;
    }
    let mut cleaned = address;
    if let Some(query) = query.filter(|query| !query.is_empty()) {
        cleaned.push('?');
        cleaned.push_str(&query);
    }
    if let Some(fragment) = fragment {
        cleaned.push('#');
        cleaned.push_str(fragment);
    }
    let link = Link::parse(&cleaned).ok()?;
    Some(Cleaned { link, removed })
}

fn name_of(pair: &str) -> String {
    let name = pair.split_once('=').map_or(pair, |(name, _)| name);
    percent_encoding::percent_decode_str(name)
        .decode_utf8_lossy()
        .into_owned()
}

struct Judge<'a> {
    host: &'a str,
    path: &'a str,
}

impl Judge<'_> {
    fn is_tracking(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        let excepted = EXCEPTIONS.iter().any(|exception| {
            exception.hosts.is_none_or(|hosts| hosts.include(self.host))
                && self.path.contains(exception.path)
                && is_listed(exception.names, &name)
        });
        !excepted
            && (is_tracking_everywhere(&name)
                || ON_SITES.iter().any(|site| {
                    site.hosts.include(self.host)
                        && self.path.starts_with(site.path)
                        && is_listed(site.names, &name)
                }))
    }

    /// Amazon writes the reference into the path: `/dp/B000000000/ref=sr_1_1`.
    fn without_path_reference(&self, address: &str, removed: &mut Vec<String>) -> String {
        if Hosts::SitesOf("amazon").include(self.host)
            && let Some(at) = address.find("/ref=")
        {
            removed.push("ref".to_owned());
            return address[..at].to_owned();
        }
        address.to_owned()
    }
}

/// Whether a parameter with this name goes from the links of every site. The
/// name is in lowercase.
pub fn is_tracking_everywhere(name: &str) -> bool {
    EVERYWHERE
        .iter()
        .any(|family| is_listed(family.names, name))
}

/// `name` is in lowercase, like the tables.
fn is_listed(names: &[&str], name: &str) -> bool {
    names.iter().any(|listed| match listed.strip_suffix('*') {
        Some(start) => name.starts_with(start),
        None => *listed == name,
    })
}

/// A fragment that holds campaign parameters and nothing else, which some
/// analytics tools allow. Every other fragment stays: it names a place in the
/// page. A text highlight (`:~:text=`) also names a place and follows nobody.
fn is_campaign_fragment(fragment: &str) -> bool {
    !fragment.is_empty()
        && fragment
            .split('&')
            .all(|pair| pair.contains('=') && is_tracking_everywhere(&name_of(pair).to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cleaned(link: &str) -> String {
        let link = Link::parse(link).unwrap();
        clean(&link).map_or(link.to_string(), |cleaned| cleaned.link.to_string())
    }

    #[test]
    fn every_listed_name_is_removed_and_the_rest_stays() {
        for family in EVERYWHERE {
            for name in family.names {
                let name = name.replace('*', "x");
                let link = format!("https://shop.example/p?a=1&{name}=Zz9&b=%7e+x#top");
                assert_eq!(
                    cleaned(&link),
                    "https://shop.example/p?a=1&b=%7e+x#top",
                    "{name}"
                );
                let upper = link.replace(&name, &name.to_uppercase());
                assert_eq!(
                    cleaned(&upper),
                    "https://shop.example/p?a=1&b=%7e+x#top",
                    "{name}"
                );
            }
        }
        for site in ON_SITES {
            let host = match site.hosts {
                Hosts::Below(domains) => format!("www.{}", domains[0]),
                Hosts::SitesOf(company) => format!("www.{company}.co.uk"),
                Hosts::Only(hosts) => hosts[0].to_owned(),
                Hosts::Any => "any.example".to_owned(),
            };
            for name in site.names {
                let name = name.replace('*', "x");
                let link = format!("https://{host}{}?a=1&{name}=1", site.path);
                assert_eq!(
                    cleaned(&link),
                    format!("https://{host}{}?a=1", site.path),
                    "{link}"
                );
                if !is_tracking_everywhere(&name) {
                    let elsewhere = format!("https://other.example{}?{name}=1", site.path);
                    assert_eq!(cleaned(&elsewhere), elsewhere);
                }
            }
        }
    }

    #[test]
    fn every_entry_has_a_source_or_a_reason() {
        for family in EVERYWHERE {
            let (Source::Page(source) | Source::Seen(source)) = family.source;
            assert!(!source.is_empty(), "{:?}", family.names);
            assert!(family.names.iter().all(|name| *name == name.to_lowercase()));
        }
        for site in ON_SITES {
            let (Source::Page(source) | Source::Seen(source)) = site.source;
            assert!(!source.is_empty(), "{:?}", site.names);
            assert!(site.names.iter().all(|name| *name == name.to_lowercase()));
        }
        assert!(
            EXCEPTIONS
                .iter()
                .all(|exception| !exception.reason.is_empty())
        );
    }

    #[test]
    fn real_links_lose_only_their_tracking() {
        for (link, expected) in [
            (
                "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s&si=AbC&pp=x",
                "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s",
            ),
            (
                "https://youtu.be/dQw4w9WgXcQ?si=AbC",
                "https://youtu.be/dQw4w9WgXcQ",
            ),
            (
                "https://x.com/user/status/1?s=20&t=abc",
                "https://x.com/user/status/1",
            ),
            (
                "https://www.amazon.de/Some-Thing/dp/B000000000/ref=sr_1_1?crid=X&qid=1&psc=1",
                "https://www.amazon.de/Some-Thing/dp/B000000000?psc=1",
            ),
            (
                "https://www.google.com/search?q=rust&sca_esv=1&source=hp&ei=x&udm=14",
                "https://www.google.com/search?q=rust&udm=14",
            ),
            (
                "https://news.example/a?utm_source=x&utm_medium=mail",
                "https://news.example/a",
            ),
            (
                "https://news.example/a?utm_source=x#part-2",
                "https://news.example/a#part-2",
            ),
            (
                "https://news.example/a#utm_source=x&utm_medium=y",
                "https://news.example/a",
            ),
            (
                "https://news.example?%75tm_source=x",
                "https://news.example",
            ),
        ] {
            assert_eq!(cleaned(link), expected);
        }
    }

    #[test]
    fn links_without_tracking_do_not_change() {
        for link in [
            "https://example.com",
            "https://example.com?",
            "https://example.com/?a&b=&=c&&d",
            "https://example.com/?q=utm_source%3Dx",
            "https://example.com/watch?t=1&s=2&source=api&ref=main",
            "https://example.com/a#:~:text=utm_source",
            "https://example.com/#/route?utm_source=x",
            "https://example.com/ref=1?x",
            "https://www.google.com/maps?source=x",
            "https://ga-dev-tools.google/campaign-url-builder/?utm_source=x",
            "https://go.vendor.example/UnsubscribePage.html?mkt_tok=abc",
            "mailto:a@example.com?utm_source=x",
            "file:///a.html?utm_source=x",
        ] {
            assert_eq!(clean(&Link::parse(link).unwrap()), None, "{link}");
        }
    }

    #[test]
    fn the_removed_names_are_reported() {
        let link = Link::parse("https://example.com/?UTM_Source=a&x=1&fbclid=b").unwrap();
        assert_eq!(clean(&link).unwrap().removed, ["UTM_Source", "fbclid"]);
    }

    #[test]
    fn cleaning_twice_is_cleaning_once() {
        let names = ["utm_source", "a", "si", "fbclid", "", "%75tm_x", "ref", "q"];
        let mut state = 7_u64;
        for _ in 0..5000 {
            let mut link = String::from(match state % 3 {
                0 => "https://www.youtube.com/watch?",
                1 => "https://www.amazon.com/dp/B0/ref=x/ref=y?",
                _ => "https://example.com/?",
            });
            for _ in 0..5 {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                let pick = usize::try_from(state >> 33).unwrap();
                link.push_str(names[pick % names.len()]);
                link.push_str(["=1&", "&", "=&", "#"][pick / 8 % 4]);
            }
            let once = cleaned(&link);
            assert_eq!(cleaned(&once), once, "{link}");
        }
    }
}
