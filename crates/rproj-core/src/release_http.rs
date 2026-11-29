use std::time::Duration;

pub fn get(
    url: &str,
    timeout: Duration,
    redirects: u32,
) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    ureq::get(url)
        .header("User-Agent", concat!("rproj/", env!("CARGO_PKG_VERSION")))
        .config()
        .https_only(true)
        .http_status_as_error(false)
        .max_redirects(redirects)
        .timeout_global(Some(timeout))
        .build()
        .call()
}
