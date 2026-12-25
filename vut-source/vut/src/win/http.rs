//! GET qua WinHTTP có sẵn của hệ điều hành (dùng luôn proxy và chứng chỉ hệ thống).
use super::w;
use std::ffi::c_void;
use windows::{core::PCWSTR, Win32::Networking::WinHttp::*};

struct H(*mut c_void);
impl H {
    fn new(p: *mut c_void) -> Option<H> {
        (!p.is_null()).then_some(H(p))
    }
}
impl Drop for H {
    fn drop(&mut self) {
        unsafe { let _ = WinHttpCloseHandle(self.0); }
    }
}

pub fn get(host: &str, path: &str) -> Option<String> {
    const LIMIT: usize = 1024 * 1024;
    unsafe {
        let s = H::new(WinHttpOpen(PCWSTR(w("Vut/0.1").as_ptr()), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(s.0, 5000, 5000, 5000, 8000).ok()?;
        let c = H::new(WinHttpConnect(s.0, PCWSTR(w(host).as_ptr()), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let r = H::new(WinHttpOpenRequest(c.0, PCWSTR(w("GET").as_ptr()), PCWSTR(w(path).as_ptr()), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).ok()?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut()).ok()?;
        if code != 200 {
            return None;
        }
        let mut out = Vec::new();
        let mut buf = [0u8; 16384];
        loop {
            let mut n = 0u32;
            WinHttpReadData(r.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut n).ok()?;
            if n == 0 {
                return String::from_utf8(out).ok();
            }
            out.extend_from_slice(&buf[..n as usize]);
            if out.len() > LIMIT {
                return None;
            }
        }
    }
}
