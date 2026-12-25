//! Gói tin của goz (dịch vụ chỉ mục file mã nguồn mở); `win/engine.rs` lo đường truyền.
//! Định dạng: `crates/goz-core/src/proto` của goz, pipe `goz-v1`. Mỗi gói = độ dài (4 byte) + nội dung.
//! Câu hỏi là JSON; câu trả lời bắt đầu bằng một byte loại: 0 = JSON (lỗi…), 1 = trang kết quả nhị phân.
use crate::{arke::quote, bytes::Bytes, engine::unix, files::Entry};

/// Gói trả lời dài nhất goz gửi.
pub const MAX_FRAME: u32 = 16 << 20;

/// File mới sửa trước: goz không chấm điểm, nên lấy `limit` file mới nhất rồi Vụt tự xếp hạng.
pub fn request(q: &str, limit: usize) -> Vec<u8> {
    let j = format!(r#"{{"t":"Query","query":{},"scope":null,"sort":{{"key":"DateModified","dir":"Desc"}},"offset":0,"limit":{limit},"want_size":false,"want_mtime":true,"match_case":false}}"#, quote(q));
    let mut b = (j.len() as u32).to_le_bytes().to_vec();
    b.extend(j.bytes());
    b
}

/// `b`: nội dung gói, không kể độ dài. None nếu goz báo lỗi hoặc gói không đúng định dạng.
pub fn parse(b: &[u8]) -> Option<Vec<Entry>> {
    let mut b = Bytes(b);
    if b.u8()? != 1 {
        return None;
    }
    b.take(16)?; // tổng số, thế hệ chỉ mục
    let (flags, n) = (b.u8()?, b.u32()?);
    if flags & 8 != 0 { b.u64()?; }
    let mut v = vec![];
    for _ in 0..n {
        let len = b.u32()? as usize;
        let path = b.take(len)?;
        let has = b.u8()?;
        // Các cột tuỳ chọn theo thứ tự: dung lượng, ngày sửa, ngày tạo, ngày đổi, thuộc tính, ngày mở
        if has & 2 != 0 { b.u64()?; }
        let date = if has & 4 != 0 { b.u64()? } else { 0 };
        if has & 8 != 0 { b.u64()?; }
        if has & 16 != 0 { b.u64()?; }
        if has & 32 != 0 { b.u32()?; }
        if has & 64 != 0 { b.u64()?; }
        if let Ok(p) = std::str::from_utf8(path) {
            v.extend(Entry::new(p.into(), has & 1 != 0, 0, unix(date)));
        }
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_is_a_length_prefixed_json_query() {
        let b = request("báo \"cáo\"", 1000);
        assert_eq!(u32::from_le_bytes(b[..4].try_into().unwrap()) as usize, b.len() - 4);
        assert_eq!(std::str::from_utf8(&b[4..]).unwrap(), r#"{"t":"Query","query":"báo \"cáo\"","scope":null,"sort":{"key":"DateModified","dir":"Desc"},"offset":0,"limit":1000,"want_size":false,"want_mtime":true,"match_case":false}"#);
    }

    /// Một trang như goz mã hoá: `extra` = tổng dung lượng chen sau phần đầu.
    fn page(extra: bool, items: &[(&[u8], u8, &[u64])]) -> Vec<u8> {
        let mut b = vec![1];
        b.extend(7u64.to_le_bytes());
        b.extend(3u64.to_le_bytes());
        b.push(if extra { 8 } else { 0 });
        b.extend((items.len() as u32).to_le_bytes());
        if extra { b.extend(99u64.to_le_bytes()); }
        for (p, flags, cols) in items {
            b.extend((p.len() as u32).to_le_bytes());
            b.extend(*p);
            b.push(*flags);
            for (i, c) in cols.iter().enumerate() {
                // Cột thuộc tính (bit 5) chỉ 4 byte
                if *flags & 32 != 0 && i + 1 == cols.len() { b.extend((*c as u32).to_le_bytes()); } else { b.extend(c.to_le_bytes()); }
            }
        }
        b
    }
    const FT: u64 = (1_707_541_200 + 11_644_473_600) * 10_000_000;

    #[test]
    fn parse_reads_paths_dates_and_folders() {
        for extra in [false, true] {
            let v = parse(&page(extra, &[("D:\\Báo cáo.txt".as_bytes(), 4, &[FT]), (b"D:\\docs", 1, &[]), (b"D:\\a.bin", 2 | 4 | 32, &[5, FT, 0x20]), (b"D:\\z", 0, &[])])).unwrap();
            assert_eq!(v.iter().map(|e| (e.path_str(), e.dir, e.mtime)).collect::<Vec<_>>(), [
                ("D:\\Báo cáo.txt", false, 1_707_541_200), ("D:\\docs", true, 0), ("D:\\a.bin", false, 1_707_541_200), ("D:\\z", false, 0),
            ]);
        }
        assert_eq!(parse(&page(false, &[])).unwrap().len(), 0);
    }
    /// Tên file có nửa ký tự (không phải Unicode hợp lệ) thì bỏ riêng file đó.
    #[test]
    fn parse_skips_names_that_are_not_unicode() {
        let v = parse(&page(false, &[(b"D:\\\xed\xa0\x80.txt", 0, &[]), (b"D:\\b.txt", 0, &[])])).unwrap();
        assert_eq!(v.iter().map(|e| e.name()).collect::<Vec<_>>(), ["b.txt"]);
    }
    #[test]
    fn parse_rejects_errors_and_cut_pages() {
        assert!(parse(b"").is_none());
        assert!(parse(b"\0{\"t\":\"Error\",\"code\":\"bad_query\",\"message\":\"x\"}").is_none());
        assert!(parse(b"\x02abc").is_none());
        let whole = page(true, &[(b"D:\\a.txt", 6, &[1, FT])]);
        for n in 0..whole.len() {
            assert!(parse(&whole[..n]).is_none(), "{n}");
        }
        // Số mục khai láo không được làm cạn bộ nhớ
        let mut lie = page(false, &[]);
        lie[18..22].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse(&lie).is_none());
    }
}
