/// The host names the lab answers to and the port it listens on. A request whose `Host` names
/// another host is refused, which defeats DNS rebinding, and a request that changes state must
/// come from one of these origins, which defeats cross-site requests from other pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guard {
    hosts: Vec<String>,
    port: u16,
}

const LOOPBACK_HOSTS: [&str; 2] = ["127.0.0.1", "localhost"];
const MAX_PREFIX_LEN: usize = 256;

impl Guard {
    /// The loopback names and `extra`, a proxy's host names on port 80, at `port`.
    pub fn new(extra: &[String], port: u16) -> Self {
        let hosts = LOOPBACK_HOSTS
            .iter()
            .map(ToString::to_string)
            .chain(extra.iter().cloned())
            .collect();
        Self { hosts, port }
    }

    pub fn allows_host(&self, host: &str) -> bool {
        self.hosts
            .iter()
            .any(|name| host == name || host == format!("{name}:{}", self.port))
    }

    pub fn allows_origin(&self, origin: &str) -> bool {
        self.hosts.iter().any(|name| {
            origin == format!("http://{name}") || origin == format!("http://{name}:{}", self.port)
        })
    }
}

/// Returns `header` when it is a path prefix such as `/a/b`: segments of letters, digits, `.`,
/// `_`, `~`, and `-`, none of them `.` or `..`, at most 256 bytes. Anything else is ignored, so
/// that no header value reaches the page unchecked.
pub fn prefix(header: Option<&str>) -> &str {
    let Some(value) = header else { return "" };
    let valid = value.len() <= MAX_PREFIX_LEN
        && value.starts_with('/')
        && value[1..].split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment.bytes().all(|byte| {
                    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'~' | b'-')
                })
        });
    if valid { value } else { "" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_and_origins_are_the_loopback_names_and_the_extra_names() {
        let guard = Guard::new(&["system".to_owned()], 8341);
        let hosts = [
            ("127.0.0.1:8341", true),
            ("localhost", true),
            ("system", true),
            ("system:8341", true),
            ("system:80", false),
            ("evil.example", false),
            ("127.0.0.1:9999", false),
            ("", false),
        ];
        for (host, expected) in hosts {
            assert_eq!(guard.allows_host(host), expected, "{host}");
        }
        let origins = [
            ("http://system", true),
            ("http://127.0.0.1:8341", true),
            ("https://system", false),
            ("http://system.evil.example", false),
            ("null", false),
        ];
        for (origin, expected) in origins {
            assert_eq!(guard.allows_origin(origin), expected, "{origin}");
        }
    }

    #[test]
    fn prefix_accepts_only_plain_path_prefixes() {
        let long = format!("/{}", "a".repeat(MAX_PREFIX_LEN));
        let cases = [
            (Some("/theme"), "/theme"),
            (Some("/a/b-c.d_e~f"), "/a/b-c.d_e~f"),
            (None, ""),
            (Some(""), ""),
            (Some("/"), ""),
            (Some("theme"), ""),
            (Some("/a//b"), ""),
            (Some("/a/../b"), ""),
            (Some("/./a"), ""),
            (Some("//evil.example"), ""),
            (Some("/x\"><script>"), ""),
            (Some(long.as_str()), ""),
        ];
        for (header, expected) in cases {
            assert_eq!(prefix(header), expected, "{header:?}");
        }
    }
}
