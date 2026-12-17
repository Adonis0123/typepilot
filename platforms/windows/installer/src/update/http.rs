//! The updater only needs the public repository and its release assets.
//! Do not forward credentials, cookies or feed-provided URLs.
use crate::to_wide_null;
use std::{ffi::c_void, io, ptr};
use windows_sys::Win32::Networking::WinHttp::*;

use super::manifest::{Version, invalid};

const REPO: &str = "Adonis0123/typepilot";

struct Handle(*mut c_void);

impl Handle {
    fn new(h: *mut c_void) -> io::Result<Self> {
        if h.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(h))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn redirected(location: &str) -> io::Result<(&str, &str)> {
    let (host, path) = location
        .strip_prefix("https://")
        .and_then(|r| r.split_once('/'))
        .ok_or_else(invalid)?;
    if !matches!(
        host,
        "release-assets.githubusercontent.com"
            | "objects.githubusercontent.com"
            | "github-releases.githubusercontent.com"
    ) || path.is_empty()
        || path.starts_with('/')
        || path.contains(['\\', '#'])
        || !path.bytes().all(|b| b.is_ascii_graphic())
    {
        return Err(invalid());
    }
    Ok((host, &location[location.len() - path.len() - 1..]))
}

pub(super) struct Client(Handle);

impl Client {
    pub fn open() -> io::Result<Self> {
        unsafe {
            let session = Handle::new(WinHttpOpen(
                to_wide_null("TypePilot-Windows-Update").as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                ptr::null(),
                ptr::null(),
                0,
            ))?;
            check(WinHttpSetTimeouts(session.0, 5000, 6000, 6000, 12000))?;
            Ok(Self(session))
        }
    }

    pub fn releases(&self) -> io::Result<Vec<u8>> {
        self.get(
            "api.github.com",
            &format!("/repos/{REPO}/releases?per_page=100"),
            2 * 1024 * 1024,
        )
    }

    pub fn asset(&self, version: Version, name: &str, limit: usize) -> io::Result<Vec<u8>> {
        self.get(
            "github.com",
            &format!("/{REPO}/releases/download/windows-v{version}/{name}"),
            limit,
        )
    }

    fn get(&self, host: &str, path: &str, limit: usize) -> io::Result<Vec<u8>> {
        let request = unsafe {
            let conn = Handle::new(WinHttpConnect(
                self.0.0,
                to_wide_null(host).as_ptr(),
                443,
                0,
            ))?;
            let request = Handle::new(WinHttpOpenRequest(
                conn.0,
                ptr::null(),
                to_wide_null(path).as_ptr(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
            ))?;
            let disabled = WINHTTP_DISABLE_AUTHENTICATION
                | WINHTTP_DISABLE_COOKIES
                | WINHTTP_DISABLE_REDIRECTS;
            check(WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                ptr::from_ref(&disabled).cast(),
                4,
            ))?;
            check(WinHttpSendRequest(
                request.0,
                ptr::null(),
                0,
                ptr::null(),
                0,
                0,
                0,
            ))?;
            check(WinHttpReceiveResponse(request.0, ptr::null_mut()))?;
            let mut status = 0u32;
            check(WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                ptr::null(),
                ptr::from_mut(&mut status).cast(),
                &mut 4,
                ptr::null_mut(),
            ))?;
            if host == "github.com" && matches!(status, 301 | 302 | 303 | 307 | 308) {
                let mut text = [0u16; 8192];
                let mut len = size_of_val(&text) as u32;
                check(WinHttpQueryHeaders(
                    request.0,
                    WINHTTP_QUERY_LOCATION,
                    ptr::null(),
                    text.as_mut_ptr().cast(),
                    &mut len,
                    ptr::null_mut(),
                ))?;
                let url = String::from_utf16(&text[..len as usize / 2]).map_err(|_| invalid())?;
                let (next, resource) = redirected(&url)?;
                return self.get(next, resource, limit);
            }
            if status != 200 {
                return Err(io::Error::other(format!("GitHub HTTP {status}")));
            }
            (conn, request)
        };
        let mut bytes = Vec::new();
        let mut block = [0u8; 32768];
        loop {
            let mut len = 0;
            check(unsafe {
                WinHttpReadData(
                    request.1.0,
                    block.as_mut_ptr().cast(),
                    block.len() as u32,
                    &mut len,
                )
            })?;
            if len == 0 {
                return Ok(bytes);
            }
            if bytes.len() + len as usize > limit {
                return Err(invalid());
            }
            bytes.extend_from_slice(&block[..len as usize]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redirect_is_only_allowed_to_the_release_asset_host_over_https() {
        assert_eq!(
            redirected("https://release-assets.githubusercontent.com/download/file?a=2").unwrap(),
            ("release-assets.githubusercontent.com", "/download/file?a=2")
        );
        for url in [
            "http://release-assets.githubusercontent.com/file",
            "https://release-assets.githubusercontent.com.evil.invalid/file",
            "https://release-assets.githubusercontent.com@other.invalid/file",
            "https://release-assets.githubusercontent.com//other.invalid",
            "https://github.com/redirect",
            "https://objects.githubusercontent.com/asset\r\nbad",
        ] {
            assert!(redirected(url).is_err());
        }
    }
}
