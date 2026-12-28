//! The rule `url`. The pattern and the list of protocols come from Laravel (MIT, Taylor Otwell), which took the
//! pattern from Symfony (MIT, Fabien Potencier).

use std::sync::LazyLock;

use regex::Regex;

pub fn is_url(text: &str) -> bool {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| {
        let pattern = include_str!("url.regex").replace("PROTOCOLS", include_str!("protocols.txt").trim());
        Regex::new(&pattern).expect("the pattern is valid")
    });
    // The pattern takes any text between the brackets, and `Ipv6Addr` reads it.
    PATTERN.captures(text).is_some_and(|found| {
        found
            .name("ipv6")
            .is_none_or(|ip| ip.as_str().parse::<std::net::Ipv6Addr>().is_ok())
    })
}
