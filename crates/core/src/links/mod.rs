//! What happens to a web link between its arrival and the rules.
//!
//! Each step is a function from a link to a changed link or nothing. The
//! pipeline decides when a step runs and reports what it did. The data of
//! each step is a table of its own with a source per entry.

pub mod clean;
pub mod code;
pub mod expand;
pub mod https;
pub mod music;
pub mod suffix;
pub mod unwrap;

/// Whether a host is this domain or one below it.
fn is_below(host: &str, domain: &str) -> bool {
    host.strip_suffix(domain)
        .is_some_and(|start| start.is_empty() || start.ends_with('.'))
}

/// Whether a host is a national site of a company, such as `google.de`,
/// `www.google.co.uk` or `images.google.com` for `google`.
fn is_site_of(host: &str, company: &str) -> bool {
    let mut labels = host.rsplit('.').peekable();
    let mut suffix = 0;
    while labels
        .peek()
        .is_some_and(|label| label.len() <= 3 && *label != company)
        && suffix < 2
    {
        labels.next();
        suffix += 1;
    }
    suffix > 0 && labels.next() == Some(company)
}

/// Which hosts an entry of a table is about.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Hosts {
    /// One of these domains, or a host below one.
    Below(&'static [&'static str]),
    /// The national sites of a company.
    SitesOf(&'static str),
    /// These hosts and nothing below them.
    Only(&'static [&'static str]),
    Any,
}

impl Hosts {
    pub(crate) fn include(self, host: &str) -> bool {
        match self {
            Hosts::Below(domains) => domains.iter().any(|domain| is_below(host, domain)),
            Hosts::SitesOf(company) => is_site_of(host, company),
            Hosts::Only(hosts) => hosts.contains(&host),
            Hosts::Any => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_domain_includes_what_is_below_it() {
        let hosts = Hosts::Below(&["x.com"]);
        assert!(hosts.include("x.com") && hosts.include("a.b.x.com"));
        assert!(!hosts.include("notx.com") && !hosts.include("x.com.evil.example"));
    }

    #[test]
    fn national_sites_belong_to_their_company() {
        for host in [
            "google.com",
            "www.google.de",
            "google.co.uk",
            "images.google.com.au",
        ] {
            assert!(is_site_of(host, "google"), "{host}");
        }
        for host in [
            "google",
            "google.evil.example",
            "notgoogle.com",
            "google.com.evil.org",
        ] {
            assert!(!is_site_of(host, "google"), "{host}");
        }
    }
}
