//! Which pages may talk to the host. Any website can make a visitor's browser send requests to
//! `127.0.0.1` or a LAN address, and DNS rebinding can point the site's own name there, so both the
//! `Host` and the `Origin` header are checked.

use std::net::IpAddr;
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

/// Suffixes that are only ever resolved inside a local network.
const LOCAL_SUFFIXES: [&str; 4] = [".localhost", ".local", ".lan", ".home.arpa"];

/// Splits `name:port`, `[v6]:port` or a bare name into the name.
fn host_name(authority: &str) -> &str {
  if let Some(rest) = authority.strip_prefix('[') {
    return rest.split(']').next().unwrap_or(rest);
  }
  match authority.split_once(':') {
    // A second colon means a bare IPv6 address.
    Some((name, port)) if !port.contains(':') => name,
    _ => authority,
  }
}

/// True when `host` (a `Host` header) names this machine in a way a public website cannot
/// forge: an IP address, a local network name, or one the user listed in `extra`.
pub fn host_allowed(host: &str, extra: &[String]) -> bool {
  let name = host_name(host.trim())
    .trim_end_matches('.')
    .to_ascii_lowercase();
  if name.is_empty() {
    return false;
  }
  name.parse::<IpAddr>().is_ok()
    || !name.contains('.')
    || LOCAL_SUFFIXES.iter().any(|s| name.ends_with(s))
    || extra.iter().any(|e| e.eq_ignore_ascii_case(&name))
}

/// True for the Sonduit app's own WebView and for pages served from this machine.
fn is_app_origin(scheme: &str, authority: &str) -> bool {
  let name = host_name(authority);
  match scheme {
    "tauri" => name == "localhost",
    "http" | "https" => matches!(name, "tauri.localhost" | "localhost" | "127.0.0.1" | "::1"),
    _ => false,
  }
}

/// True when a request carrying this `Origin` may be served: the app itself, a page on this
/// machine, or the web UI this host served (`Origin` matches `Host`).
pub fn origin_allowed(origin: &str, host: Option<&str>) -> bool {
  let Some((scheme, authority)) = origin.split_once("://") else {
    return false; // "null" (sandboxed or file page) and other junk
  };
  is_app_origin(scheme, authority) || host.is_some_and(|h| h.eq_ignore_ascii_case(authority))
}

/// Refuses pages that have no business talking to the host and answers CORS for those that do.
/// Requests without an `Origin` header come from programs that are not browsers.
pub(super) async fn check(
  State(extra): State<Arc<Vec<String>>>,
  req: Request,
  next: Next,
) -> Response {
  // Owned copies: a borrow of `req`, whose body is not `Sync`, may not live across the await.
  let [host, origin] = [header::HOST, header::ORIGIN].map(|name| {
    req
      .headers()
      .get(name)
      .and_then(|v| v.to_str().ok())
      .map(str::to_string)
  });
  if host.as_deref().is_some_and(|h| !host_allowed(h, &extra)) {
    tracing::warn!("Refused a request for unknown host name {host:?} (allow it with --allow-host)");
    return (StatusCode::FORBIDDEN, "unknown host name").into_response();
  }
  if origin
    .as_deref()
    .is_some_and(|o| !origin_allowed(o, host.as_deref()))
  {
    return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
  }

  let preflight = req.method() == Method::OPTIONS;
  let mut response = if preflight {
    StatusCode::NO_CONTENT.into_response()
  } else {
    next.run(req).await
  };
  if let Some(origin) = origin.and_then(|o| HeaderValue::from_str(&o).ok()) {
    let headers = response.headers_mut();
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    headers.insert(header::VARY, HeaderValue::from_static("Origin"));
    if preflight {
      headers.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, PATCH, DELETE, OPTIONS"),
      );
      headers.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("Content-Type, Authorization"),
      );
    }
  }
  response
}
