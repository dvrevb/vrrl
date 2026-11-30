//! Fetching from websites with WinHTTP, which uses the system's proxy
//! settings and the certificates Windows trusts.

use std::ffi::c_void;

use ::windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
};
use ::windows::core::{Error, HSTRING, PCWSTR, w};
use anyhow::{Context, bail};
use url::{Position, Url};

use super::shell::os_error;
use crate::platform::Web;

/// How long each step may take (finding the server, connecting, sending,
/// waiting for the answer), in milliseconds.
const STEP_MS: i32 = 10_000;

pub struct WindowsWeb;

/// Where a request goes, in the pieces WinHTTP asks for.
#[derive(Debug, PartialEq, Eq)]
struct Target {
    host: String,
    port: u16,
    /// The path and query, like `/favicon.ico`.
    path: String,
    secure: bool,
}

fn target(url: &str) -> anyhow::Result<Target> {
    let url = Url::parse(url).context("That isn't a web address")?;
    let secure = match url.scheme() {
        "https" => true,
        "http" => false,
        other => bail!("{other}: addresses aren't fetched"),
    };
    let host = url.host_str().filter(|host| !host.is_empty()).context("The address has no server name")?;
    let port = url.port_or_known_default().context("The address has no port")?;
    Ok(Target {
        host: host.to_owned(),
        port,
        path: url[Position::BeforePath..Position::AfterQuery].to_owned(),
        secure,
    })
}

/// A WinHTTP handle, closed when dropped.
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> anyhow::Result<Self> {
        if raw.is_null() {
            Err(os_error(Error::from_thread()))
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle came from WinHTTP and is closed only here.
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

impl Web for WindowsWeb {
    fn get(&self, url: &str, limit: usize) -> anyhow::Result<Option<Vec<u8>>> {
        let target = target(url)?;
        // SAFETY: each handle is checked before it's used, and the handles
        // drop in reverse order (request, connection, session) after the
        // last call that uses them. The buffers outlive the calls they're
        // passed to.
        unsafe {
            let session = Handle::new(WinHttpOpen(
                w!("vrrl"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ))?;
            WinHttpSetTimeouts(session.0, STEP_MS, STEP_MS, STEP_MS, STEP_MS).map_err(os_error)?;
            let connection = Handle::new(WinHttpConnect(session.0, &HSTRING::from(&target.host), target.port, 0))?;
            let flags = if target.secure {
                WINHTTP_FLAG_SECURE
            } else {
                WINHTTP_OPEN_REQUEST_FLAGS(0)
            };
            let request = Handle::new(WinHttpOpenRequest(
                connection.0,
                w!("GET"),
                &HSTRING::from(&target.path),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                flags,
            ))?;
            WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(os_error)?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(os_error)?;

            let mut status = 0u32;
            let mut size = size_of::<u32>() as u32;
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some((&raw mut status).cast()),
                &mut size,
                std::ptr::null_mut(),
            )
            .map_err(os_error)?;
            if !(200..300).contains(&status) {
                return Ok(None);
            }

            let mut body = Vec::new();
            let mut chunk = [0u8; 16 * 1024];
            loop {
                let mut read = 0u32;
                WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut read)
                    .map_err(os_error)?;
                if read == 0 {
                    return Ok(Some(body));
                }
                body.extend_from_slice(&chunk[..read as usize]);
                if body.len() > limit {
                    return Ok(None);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_an_address_into_what_winhttp_asks_for() {
        assert_eq!(
            target("https://github.com/favicon.ico").expect("a target"),
            Target {
                host: "github.com".into(),
                port: 443,
                path: "/favicon.ico".into(),
                secure: true,
            }
        );
        assert_eq!(
            target("http://localhost:8080/a/b?c=1#top").expect("a target"),
            Target {
                host: "localhost".into(),
                port: 8080,
                path: "/a/b?c=1".into(),
                secure: false,
            }
        );
    }

    #[test]
    fn refuses_what_isnt_a_web_address() {
        assert!(target("ftp://example.com/x").is_err());
        assert!(target("favicon.ico").is_err());
    }
}
