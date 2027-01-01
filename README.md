<p align="center"><img src="docs/banner.png" alt="Cửu Long Dock"></p>

<p align="center">
  <b><a href="../../releases">⬇ Tải về · Download</a></b> &nbsp;·&nbsp;
  <a href="#tiếng-việt">Tiếng Việt</a> &nbsp;·&nbsp;
  <a href="#english">English</a>
</p>

<p align="center">
  Windows 10/11 64-bit &nbsp;·&nbsp; Rust &nbsp;·&nbsp; Một file ~5 MB / single ~5 MB exe &nbsp;·&nbsp; MIT &nbsp;·&nbsp; Beta
</p>

<p align="center"><img src="docs/day.webp" alt="Một ngày trên sông, từ 5 giờ sáng tới 11 giờ đêm / A day on the river, 5 am to 11 pm"></p>
<p align="center"><i>Một ngày trên sông, từ 5 giờ sáng tới 11 giờ đêm<br>A day on the river, 5 am to 11 pm</i></p>

---

## Tiếng Việt

Taskbar của bạn biến thành mấy chiếc ghe đậu trên sông Cửu Long. Mỗi chiếc chở một nhóm: ghe chở app, ghe chở profile Chrome, ghe chở nhạc và đồng hồ. Nước chảy, cò bay, và trời sáng tối theo đúng giờ ngoài cửa sổ.

### Bảy cảnh miền Tây

<p align="center"><img src="docs/themes.webp" alt="Chợ nổi, đồng sen, rừng tràm, miệt vườn, mùa nước nổi, đồng lúa, rừng đước"></p>

Chọn một cảnh, hoặc để dock tự đổi mỗi ngày.

### Làm được gì

<table>
<tr>
<td width="43%"><img src="docs/calendar.webp" alt="Lịch âm"></td>
<td><b>Lịch âm ngay trên dock</b><br>Bấm vào đồng hồ để xem cả tháng, ngày âm nằm dưới ngày dương. Kèm thời tiết, hẹn giờ, CPU và RAM.</td>
</tr>
<tr>
<td><b>Một ghe riêng cho Chrome</b><br>Mấy profile hay dùng nằm sẵn ngoài ghe, bấm là mở đúng profile. Còn lại gom vào một nút.</td>
<td><img src="docs/profiles.webp" alt="Các profile Chrome"></td>
</tr>
<tr>
<td><img src="docs/settings.webp" alt="Bảng tùy chỉnh"></td>
<td><b>Sắp theo ý bạn</b><br>Chia 2 đến 4 ghe, kéo thả app và tính năng qua lại. Đổi cỡ dock, độ chuyển động, cảnh và ánh sáng.</td>
</tr>
</table>

**Và những thứ taskbar phải có**
- Hiện mọi cửa sổ đang mở, kể cả cửa sổ đã thu nhỏ
- Rê chuột để xem hình thu nhỏ của cửa sổ
- Kéo icon, file hay thư mục từ ngoài vào để ghim
- Báo khi app gọi chú ý
- Mở các app nằm ẩn trong khay hệ thống
- Điều khiển nhạc đang phát và âm lượng
- Chuột phải để đóng hoặc buộc tắt app, kể cả app chạy ngầm
- Tự ẩn khi có cửa sổ phóng to (tùy chọn)

**Tiếng sông nước thật**

Tiếng ghe máy, ghe gỗ kẽo kẹt, chim, dế, ễnh ương và nước đều là bản thu ngoài đời. Ghe chạy từ trái qua phải thì tiếng cũng chạy từ loa trái qua loa phải. Một nút để bật tắt, chuột phải để chỉnh to nhỏ.

### Cài đặt

1. Tải file `.zip` ở mục [Releases](../../releases) rồi giải nén.
2. Mở `CuuLongDock.exe` là chạy, không cần cài.
3. Chuột phải vào dock để tùy chỉnh.

> [!NOTE]
> Dock **ẩn taskbar của Windows** khi chạy và trả lại khi thoát. Nếu taskbar không hiện lại, chạy `CuuLongDock.exe --restore`.
>
> File chưa ký số nên Windows SmartScreen có thể cảnh báo. Bạn có thể tự dựng từ source nếu muốn chắc chắn.

### Riêng tư

Không tài khoản, không quảng cáo, không thu thập dữ liệu.

- **Gửi ra mạng:** chỉ tọa độ hoặc tên thành phố bạn chọn, tới [Open-Meteo](https://open-meteo.com) để lấy thời tiết.
- **Đọc trên máy:** cửa sổ đang mở, app đã ghim, bài nhạc đang phát, tên và ảnh profile Chrome. Không đọc mật khẩu, cookie hay lịch sử duyệt web.
- **Lưu tại** `%APPDATA%\CuuLongDock`, hoặc trong thư mục `du-lieu` nếu bạn tạo thư mục đó cạnh file exe. Trong đó có đường dẫn app và tên chương trình trên máy bạn, nên đừng đăng nguyên thư mục này khi báo lỗi.

### Chưa có

Danh sách file gần đây khi bấm chuột phải, số thông báo và thanh tiến trình trên icon.

---

## English

Your taskbar, turned into boats moored on the Mekong. Each one carries a group: apps on the first, Chrome profiles on the second, music and the clock on the third. The water moves, egrets fly past, and the light follows the real time of day.

**Seven scenes:** floating market, lotus field, melaleuca forest, orchard, flood season, rice field and mangrove. Pick one, or let the dock change it daily.

### Features

- **Your layout:** 2 to 4 boats, with apps and widgets you drag between them
- **Chrome profiles on their own boat:** one click opens the right profile, and extra ones fold into a single button
- **Every open window,** minimized ones included, with thumbnails on hover
- **Drag to pin** icons, files or folders from outside
- **Attention alerts** and a button for apps hidden in the system tray
- **Right-click to close** or force-quit an app, background ones included
- **Optional auto-hide** when a window is maximized
- **Real river sounds:** boats, birds, crickets, bullfrogs and water, all field recordings, panned left to right as each boat passes
- **Widgets:** now playing, volume, weather, Vietnamese lunar calendar, timer, CPU and RAM

The interface is in Vietnamese only for now.

### Install

1. Download the `.zip` from [Releases](../../releases) and extract it.
2. Run `CuuLongDock.exe`. There is nothing to install.
3. Right-click the dock to customize it.

> [!NOTE]
> The dock **hides the Windows taskbar** while it runs and brings it back when you quit. If the taskbar doesn't return, run `CuuLongDock.exe --restore`.
>
> The file isn't code-signed, so Windows SmartScreen may warn you. You can build it from source instead.

### Privacy

No account, no ads, no data collection.

- **Sent online:** only the coordinates or name of the city you choose, to [Open-Meteo](https://open-meteo.com) for the weather.
- **Read on your PC:** open windows, pinned apps, the current track, and Chrome profile names and pictures. Never passwords, cookies or browsing history.
- **Stored in** `%APPDATA%\CuuLongDock`, or in a `du-lieu` folder if you create one next to the exe. It contains app paths and program names from your PC, so don't post the whole folder in a bug report.

### Not there yet

Jump lists, notification badges and progress bars on icons.

---

## Dựng từ source · Build from source

```
cargo build --release
```

| File | Phần việc · What it does |
|---|---|
| `src/scene.rs`, `art/mientay.js` | Ghe, sông, ánh sáng · Boats, river, light |
| `src/ui.rs`, `src/pop.rs` | Bố cục, kéo thả, menu · Layout, drag and drop, menus |
| `src/sys.rs`, `src/shell.rs` | Gọi Windows · Windows integration |
| `src/audio.rs`, `assets/sounds` | Tiếng sông nước · River sounds |
| `examples/readme.rs` | Vẽ ảnh trong trang này, dùng icon và tên mẫu · Renders the images on this page, with sample icons and names |

## Ghi công · Credits

- Font [Be Vietnam Pro](https://github.com/bettergui/BeVietnamPro), SIL OFL 1.1 (`assets/OFL.txt`)
- Lịch âm theo thuật toán của Hồ Ngọc Đức · Lunar calendar based on Hồ Ngọc Đức's algorithm
- Âm thanh · Sounds: tiếng ghe máy của [kevp888](https://freesound.org/s/441215) (CC BY 4.0, đã cắt và lọc · trimmed and filtered); tiếng ễnh ương của [Inspector](https://commons.wikimedia.org/wiki/File:Banded_Bull_Frog_Call.ogg) (CC BY-SA 3.0, đã chỉnh · modified); các tiếng còn lại thuộc CC0 hoặc phạm vi công cộng · the rest are CC0 or public domain. Xem · See [`assets/sounds/CREDITS.md`](assets/sounds/CREDITS.md)
- Thời tiết · Weather: [Open-Meteo](https://open-meteo.com), CC BY 4.0

MIT © 2026 KidDragon
