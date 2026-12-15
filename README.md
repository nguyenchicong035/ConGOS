# ConGOS

Bộ phần mềm hợp nhất **Dynamic Island** (`PixelPerch`), **Giao diện macOS / Liquid Glass** (`WacOS`) và **File Explorer** (`rustyfiles`) thành một gói cài đặt, một giao diện cài đặt và một hệ thống tự động cập nhật duy nhất tại `nguyenchicong035/ConGOS`.

## Kiến trúc tối ưu RAM (WinRust-first)

- **`congos.exe` (`crates/congos-host`, WinRust):** Supervisor dùng Win32 Job Object, khay hệ thống, giao diện Cài đặt thống nhất (Direct2D + DirectComposition + Windows 11 Acrylic), đồng bộ cấu hình và bộ tự động cập nhật kết nối trực tiếp tới `https://github.com/nguyenchicong035/ConGOS/releases/latest/download/`.
- **`pixelperch.exe` (`PixelPerch`, WinRust):** Đảm nhận Dynamic Island (mặc định khóa màn chính `follow = "primary"` + fix kính trong suốt không dùng `HostBackdropBrush` tránh lỗi màn đen) và WinRust Glass Dock ở chế độ Tiết kiệm RAM (~35 MB tổng).
- **`rustyfiles.exe` (`rustyfiles`, Rust/GPUI):** Đảm nhận File Explorer mặc định khi mở từ ConGOS / WacOS (chỉ tiêu thụ RAM khi cửa sổ Explorer đang mở).
- **`WacOSShell.exe` + `WacOSTitleBars.exe` (`WacOS`, C++):** Đảm nhận Menu Bar + Liquid Glass + nút đèn giao thông macOS. Khi bật chế độ **WacOS Shell**, ConGOS tự tắt Dock của PixelPerch và `ilha_dinamica` của WacOS để tránh trùng lặp.

## Build từ nguồn trên Windows

Yêu cầu: Rust (`stable-x86_64-pc-windows-msvc`) + Visual Studio 2022 Build Tools (C++).

```powershell
.\scripts\build-congos.ps1 -Version "0.1.0"
```

Kết quả nằm trong `dist/`, `ConGOS-Package.zip` và `update.json`.
Để phát hành bản cập nhật mới tự động qua GitHub Actions, đẩy tag dạng `v0.1.1`:

```powershell
git tag v0.1.1
git push origin v0.1.1
```
