# ConGOS

**Tác giả:** CongDev (`nguyenchicong035`) — Dịch vụ mạng xã hội Nguyễn Chí Công  
**Kho mã nguồn & Cập nhật:** https://github.com/nguyenchicong035/ConGOS

Phần mềm hợp nhất **Dynamic Island**, **Giao diện macOS / Liquid Glass** và **File Explorer** thành một bộ ứng dụng thống nhất, một giao diện cài đặt và một hệ thống tự động cập nhật duy nhất, ưu tiên **WinRust** để tối ưu RAM.

## Kiến trúc tối ưu RAM (WinRust-first)

- **`congos.exe` (`crates/congos-host`, WinRust):** Supervisor dùng Win32 Job Object, khay hệ thống, giao diện Cài đặt thống nhất (Direct2D + DirectComposition + Windows 11 Acrylic), đồng bộ cấu hình và bộ tự động cập nhật kết nối trực tiếp tới `https://github.com/nguyenchicong035/ConGOS/releases/latest/download/`.
- **`pixelperch.exe` (Dynamic Island WinRust):** Mặc định khóa màn chính (`follow = "primary"`), nền kính dùng `ColorBrush` trong suốt (tránh lỗi đen màn hình của `HostBackdropBrush`) và WinRust Glass Dock ở chế độ Tiết kiệm RAM.
- **`rustyfiles.exe` (ConGOS Explorer GPUI):** Trình quản lý tệp mặc định khi mở từ ConGOS (chỉ tiêu thụ RAM khi cửa sổ đang mở).
- **`WacOSShell.exe` + `WacOSTitleBars.exe` (ConGOS Shell):** Menu Bar, Liquid Glass và nút đèn giao thông macOS. Khi bật chế độ **macOS Shell**, ConGOS tự tắt Dock của Dynamic và `ilha_dinamica` để tránh trùng lặp.

## Build từ nguồn trên Windows

Yêu cầu: Rust (`stable-x86_64-pc-windows-msvc`) + Visual Studio 2022 Build Tools (C++).

```powershell
.\scripts\build-congos.ps1 -Version "0.1.0"
```

Kết quả nằm trong `dist/`, `ConGOS-Package.zip` và `update.json`.
Để phát hành bản cập nhật mới qua GitHub Actions, đẩy tag dạng `v0.1.1`:

```powershell
git tag v0.1.1
git push origin v0.1.1
```
