//! Gói tin của Everything (voidtools), gửi bằng `WM_COPYDATA`; `win/everything.rs` lo cửa sổ.
//! Định dạng: `EVERYTHING_IPC_QUERY2` và `EVERYTHING_IPC_LIST2` trong `everything_ipc.h`.
//! Bản 1.4 và 1.5 đều hiểu kiểu này.
use crate::{bytes::Bytes, engine::unix, files::Entry};

const FULL_PATH: u32 = 4;
const DATE_MODIFIED: u32 = 0x40;
const BY_NAME: u32 = 1;
/// Sắp theo ngày sửa, mới nhất trước.
pub const BY_DATE: u32 = 14;

/// `dates`: Everything có sẵn chỉ mục ngày sửa, sắp theo ngày không phải đọc đĩa.
pub fn request(reply: u32, id: u32, q: &str, limit: u32, dates: bool) -> Vec<u8> {
    let (cols, sort) = if dates { (FULL_PATH | DATE_MODIFIED, BY_DATE) } else { (FULL_PATH, BY_NAME) };
    let mut b: Vec<u8> = [reply, id, 0, 0, limit, cols, sort].iter().flat_map(|n| n.to_le_bytes()).collect();
    b.extend(q.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    b
}

pub fn parse(b: &[u8]) -> Option<Vec<Entry>> {
    let mut h = Bytes(b);
    let (_total, n, _offset, cols, _sort) = (h.u32()?, h.u32()?, h.u32()?, h.u32()?, h.u32()?);
    if cols & !DATE_MODIFIED != FULL_PATH {
        return None;
    }
    let mut v = vec![];
    for _ in 0..n {
        let (flags, at) = (h.u32()?, h.u32()? as usize);
        let mut d = Bytes(b.get(at..)?);
        let len = d.u32()? as usize;
        let text: Vec<u16> = d.take(len.checked_mul(2)?)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        d.take(2)?; // NUL cuối
        let date = if cols & DATE_MODIFIED != 0 { d.u64()? } else { 0 };
        // Bit 0: thư mục, bit 1: ổ đĩa. Tên không phải Unicode hợp lệ thì bỏ qua
        if let Ok(p) = String::from_utf16(&text) {
            v.extend(Entry::new(p.into(), flags & 3 != 0, 0, unix(date)));
        }
    }
    Some(v)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn request_is_seven_numbers_and_utf16_text() {
        let b = request(0x1234, 9, "đơn", 1000, true);
        let n: Vec<u32> = b[..28].chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        assert_eq!(n, [0x1234, 9, 0, 0, 1000, 0x44, 14]);
        let u: Vec<u16> = b[28..].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        assert_eq!(String::from_utf16(&u).unwrap(), "đơn\0");
        let b = request(1, 2, "", 5, false);
        assert_eq!((b.len(), b[20], b[24]), (30, 4, 1), "không có ngày: chỉ xin đường dẫn, xếp theo tên");
    }

    fn list(flags: u32, items: &[(&str, u32, u64)]) -> Vec<u8> {
        let mut head: Vec<u8> = [500, items.len() as u32, 0, flags, 14].iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
        let (mut data, at) = (vec![], 20 + 8 * items.len());
        for (p, f, date) in items {
            head.extend(f.to_le_bytes());
            head.extend(((at + data.len()) as u32).to_le_bytes());
            data.extend((p.encode_utf16().count() as u32).to_le_bytes());
            data.extend(p.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
            if flags & DATE_MODIFIED != 0 { data.extend(date.to_le_bytes()); }
        }
        head.extend(data);
        head
    }
    const FT: u64 = (1_707_541_200 + 11_644_473_600) * 10_000_000;

    #[test]
    fn parse_reads_paths_dates_and_folders() {
        let v = parse(&list(0x44, &[("D:\\Đơn hàng.txt", 0, FT), ("D:\\docs", 1, u64::MAX), ("C:", 2, 0)])).unwrap();
        assert_eq!(v.iter().map(|e| (e.path_str(), e.dir, e.mtime)).collect::<Vec<_>>(), [("D:\\Đơn hàng.txt", false, 1_707_541_200), ("D:\\docs", true, 0), ("C:", true, 0)]);
        // Everything không có chỉ mục ngày thì bỏ cột đó khỏi câu trả lời
        assert_eq!(parse(&list(4, &[("D:\\a", 0, 0)])).unwrap()[0].mtime, 0);
        assert_eq!(parse(&list(4, &[])).unwrap().len(), 0);
    }
    #[test]
    fn parse_rejects_unknown_columns_and_cut_lists() {
        assert!(parse(&list(0x45, &[("D:\\a", 0, 0)])).is_none(), "cột lạ làm lệch chỗ đọc");
        let whole = list(0x44, &[("D:\\a.txt", 0, FT)]);
        for n in 0..whole.len() {
            assert!(parse(&whole[..n]).is_none(), "{n}");
        }
        let mut lie = list(4, &[]);
        lie[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse(&lie).is_none());
    }
}
