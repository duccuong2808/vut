pub mod app;
pub mod icons;
pub mod month;
pub mod notewin;
pub mod paint;
pub mod setwin;
pub mod theme;

/// Gọi ngay trước khi `main` kết thúc. Để thread_local tự huỷ thì Direct2D bị thả lúc tiến trình đang tắt,
/// khi Windows đã dừng các luồng nền mà driver đồ hoạ cần để dọn dẹp, và Vụt crash khi thoát.
pub fn shutdown() {
    notewin::close(); // lưu nốt chữ vừa gõ
    // Các cửa sổ giữ khung vẽ, thả trước bộ công cụ vẽ
    app::release();
    setwin::release();
    notewin::release();
    paint::release();
}
