//! The one network request Viareto makes on its own: a step of a shortened
//! link.

use std::io::Read as _;
use std::time::Duration;

use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use viareto_core::link::Link;
use viareto_core::ports::{Answer, Network, NetworkError};

/// How much of a page is read. A page that forwards by itself says so in its
/// head.
const PAGE_LIMIT: u64 = 64 * 1024;

/// What every program that is not a browser could send. Some shorteners
/// refuse a request without it.
const USER_AGENT: &str = "Mozilla/5.0";

/// Asks servers over HTTP, without cookies and without following redirects.
pub struct Web {
    agent: ureq::Agent,
}

impl Default for Web {
    fn default() -> Web {
        let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier);
        #[cfg(target_os = "linux")]
        let tls = tls
            .provider(TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(std::sync::Arc::new(
                rustls::crypto::aws_lc_rs::default_provider(),
            ));
        #[cfg(not(target_os = "linux"))]
        let tls = tls.provider(TlsProvider::NativeTls);
        let agent = ureq::Agent::config_builder()
            .tls_config(tls.build())
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .user_agent(USER_AGENT)
            // The next link has nothing to do with this one.
            .max_idle_connections(0)
            .build()
            .new_agent();
        Web { agent }
    }
}

impl Network for Web {
    fn ask(&self, link: &Link, deadline: Duration) -> Result<Answer, NetworkError> {
        let failed = |error: ureq::Error| match error {
            ureq::Error::Timeout(_) => NetworkError::TimedOut,
            error => NetworkError::Failed(error.to_string()),
        };
        // The parsed form: the link as it arrived may have characters that a
        // request cannot carry. The fragment stays here, as in a browser.
        let mut address = link.url().clone();
        address.set_fragment(None);
        let mut response = self
            .agent
            .get(address.as_str())
            .config()
            .timeout_global(Some(deadline))
            .build()
            .call()
            .map_err(failed)?;
        if response.status().is_redirection()
            && let Some(location) = response.headers().get("location")
        {
            // A header is bytes. Servers that do not escape send UTF-8.
            return Ok(Answer::Redirect(
                String::from_utf8_lossy(location.as_bytes()).into_owned(),
            ));
        }
        let mut page = Vec::new();
        match response
            .body_mut()
            .as_reader()
            .take(PAGE_LIMIT)
            .read_to_end(&mut page)
        {
            Ok(_) => Ok(Answer::Page(String::from_utf8_lossy(&page).into_owned())),
            Err(error) => Err(failed(ureq::Error::from(error))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    /// Answers one request with these bytes and returns what it was asked.
    fn server(answer: Vec<u8>, delay: Duration) -> (Link, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let thread = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 1024];
            while !request.ends_with(b"\r\n\r\n") {
                let count = stream.read(&mut buffer).unwrap();
                if count == 0 {
                    break;
                }
                request.extend_from_slice(&buffer[..count]);
            }
            std::thread::sleep(delay);
            // The client may be gone by now.
            let _ = stream.write_all(&answer);
            String::from_utf8(request).unwrap()
        });
        let link = Link::parse(&format!("http://127.0.0.1:{port}/a?b=c d#secret")).unwrap();
        (link, thread)
    }

    fn ask(answer: impl Into<Vec<u8>>) -> (Result<Answer, NetworkError>, String) {
        let (link, thread) = server(answer.into(), Duration::ZERO);
        let answer = Web::default().ask(&link, Duration::from_secs(10));
        (answer, thread.join().unwrap())
    }

    #[test]
    fn a_redirect_is_returned_and_not_followed() {
        let (answer, request) = ask(
            "HTTP/1.1 302 Found\r\nLocation: https://b.example/ä?x=1\r\nSet-Cookie: id=1\r\nContent-Length: 0\r\n\r\n",
        );
        assert_eq!(
            answer,
            Ok(Answer::Redirect("https://b.example/ä?x=1".to_owned()))
        );
        let request = request.to_ascii_lowercase();
        assert!(
            request.starts_with("get /a?b=c%20d http/1.1\r\n"),
            "{request}"
        );
        assert!(!request.contains("cookie") && !request.contains("secret"));
        assert!(!request.contains("referer") && !request.contains("viareto"));
    }

    #[test]
    fn a_page_is_read_up_to_a_limit_whatever_its_status() {
        let (answer, _) = ask("HTTP/1.1 404 Not Found\r\nContent-Length: 4\r\n\r\ngone");
        assert_eq!(answer, Ok(Answer::Page("gone".to_owned())));

        let size = 1_000_000;
        let mut long = format!("HTTP/1.1 200 OK\r\nContent-Length: {size}\r\n\r\n").into_bytes();
        long.extend(std::iter::repeat_n(b'x', size));
        let (Ok(Answer::Page(page)), _) = ask(long) else {
            panic!("a page");
        };
        assert_eq!(page.len() as u64, PAGE_LIMIT);
    }

    #[test]
    fn a_slow_server_is_given_up() {
        const LONG: Duration = Duration::from_secs(60);
        // On a busy computer the request ends before it reaches the server,
        // which then waits for it. So nobody waits for the server.
        let (link, _) = server(b"HTTP/1.1 200 OK\r\n\r\n".to_vec(), LONG);
        let started = std::time::Instant::now();
        assert_eq!(
            Web::default().ask(&link, Duration::from_millis(200)),
            Err(NetworkError::TimedOut)
        );
        assert!(started.elapsed() < LONG / 2);
    }

    #[test]
    fn a_server_that_is_not_there_is_an_error() {
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .unwrap()
            .port();
        let link = Link::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        assert!(matches!(
            Web::default().ask(&link, Duration::from_secs(5)),
            Err(NetworkError::Failed(_) | NetworkError::TimedOut)
        ));
    }
}
