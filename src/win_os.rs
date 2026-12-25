//! Windows OS integration layer (Start Menu app scan, Win32 foreground overlap,
//! power/lock/screenshot/clipboard actions) with compile-safe cross-platform fallbacks.

use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct WinApp {
    pub name: String,
    pub target: String,
    pub comment: String,
    pub is_action: bool,
}

pub fn data_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local).join("atlantis")
    } else if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home).join(".config").join("atlantis")
    } else {
        PathBuf::from(".")
    }
}

pub fn scan_apps() -> Vec<WinApp> {
    let mut apps = Vec::new();
    #[cfg(windows)]
    {
        let mut dirs = Vec::new();
        if let Ok(pd) = std::env::var("ProgramData") {
            dirs.push(PathBuf::from(pd).join("Microsoft\\Windows\\Start Menu\\Programs"));
        }
        if let Ok(ad) = std::env::var("APPDATA") {
            dirs.push(PathBuf::from(ad).join("Microsoft\\Windows\\Start Menu\\Programs"));
        }
        for dir in dirs {
            collect_lnk_recursive(&dir, &mut apps);
        }
    }
    if apps.is_empty() {
        for (name, target, comment) in [
            ("Terminal", "wt.exe", "Windows Terminal"),
            ("Explorer", "explorer.exe", "File Explorer"),
            ("Browser", "msedge.exe", "Microsoft Edge"),
            ("Settings", "ms-settings:", "Windows Settings"),
            ("Task Manager", "taskmgr.exe", "System Performance"),
            ("Notepad", "notepad.exe", "Text Editor"),
        ] {
            apps.push(WinApp {
                name: name.into(),
                target: target.into(),
                comment: comment.into(),
                is_action: false,
            });
        }
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    apps
}

#[cfg(any(windows, test))]
fn collect_lnk_recursive(dir: &std::path::Path, out: &mut Vec<WinApp>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        // Start Menu shortcuts are ordinary .lnk files. Do not follow
        // filesystem links outside the tree or recurse through a cycle.
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                // Junctions and other directory reparse points may still be
                // reported as directories: skip them before recursing.
                const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
                let Ok(metadata) = entry.metadata() else {
                    continue;
                };
                if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                    continue;
                }
            }
            collect_lnk_recursive(&p, out);
        } else if file_type.is_file()
            && p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
        {
            let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if stem.to_lowercase().contains("uninstall") {
                continue;
            }
            out.push(WinApp {
                name: stem.to_string(),
                target: p.to_string_lossy().to_string(),
                comment: "Start Menu Application".into(),
                is_action: false,
            });
        }
    }
}

pub fn launch_app(target: &str) {
    #[cfg(windows)]
    {
        let _ = Command::new("cmd")
            .args(["/C", "start", "", target])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("sh").args(["-c", target]).spawn();
    }
}

pub fn copy_to_clipboard(text: &str) {
    #[cfg(windows)]
    {
        use std::io::Write;
        if let Ok(mut child) = Command::new("clip")
            .stdin(std::process::Stdio::piped())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("wl-copy").arg(text).spawn();
    }
}

pub fn lock_screen() {
    #[cfg(windows)]
    {
        let _ = Command::new("rundll32.exe")
            .arg("user32.dll,LockWorkStation")
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("loginctl").arg("lock-session").spawn();
    }
}

pub fn suspend() {
    #[cfg(windows)]
    {
        let _ = Command::new("rundll32.exe")
            .arg("powrprof.dll,SetSuspendState 0,1,0")
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("systemctl").arg("suspend").spawn();
    }
}

pub fn reboot() {
    #[cfg(windows)]
    {
        let _ = Command::new("shutdown").args(["/r", "/t", "0"]).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("systemctl").arg("reboot").spawn();
    }
}

pub fn poweroff() {
    #[cfg(windows)]
    {
        let _ = Command::new("shutdown").args(["/s", "/t", "0"]).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("systemctl").arg("poweroff").spawn();
    }
}

pub fn take_screenshot() {
    #[cfg(windows)]
    {
        let _ = Command::new("cmd")
            .args(["/C", "start", "", "ms-screenclip:"])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("grim").spawn();
    }
}

pub fn adjust_volume(delta: i32) {
    #[cfg(windows)]
    {
        let script = if delta == 0 {
            "(New-Object -ComObject WScript.Shell).SendKeys([char]173)"
        } else if delta > 0 {
            "(New-Object -ComObject WScript.Shell).SendKeys([char]175)"
        } else {
            "(New-Object -ComObject WScript.Shell).SendKeys([char]174)"
        };
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = delta;
    }
}

pub fn adjust_brightness(pct: u32) {
    #[cfg(windows)]
    {
        let script = format!(
            "(Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightnessMethods).WmiSetBrightness(1,{})",
            pct.clamp(5, 100)
        );
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = pct;
    }
}

pub fn query_battery() -> (u32, bool) {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemPowerStatus {
            ac_line_status: u8,
            battery_flag: u8,
            battery_life_percent: u8,
            system_status_flag: u8,
            battery_life_time: u32,
            battery_full_life_time: u32,
        }
        extern "system" {
            fn GetSystemPowerStatus(lp_system_power_status: *mut SystemPowerStatus) -> i32;
        }
        let mut s = SystemPowerStatus {
            ac_line_status: 1,
            battery_flag: 0,
            battery_life_percent: 100,
            system_status_flag: 0,
            battery_life_time: 0,
            battery_full_life_time: 0,
        };
        if unsafe { GetSystemPowerStatus(&mut s) } != 0 {
            let pct = if s.battery_life_percent <= 100 {
                s.battery_life_percent as u32
            } else {
                100
            };
            return (pct, s.ac_line_status == 1);
        }
    }
    (100, true)
}

pub fn open_home_dir() {
    #[cfg(windows)]
    {
        if let Ok(home) = std::env::var("USERPROFILE") {
            let _ = Command::new("explorer.exe").arg(home).spawn();
        } else {
            let _ = Command::new("explorer.exe").spawn();
        }
    }
    #[cfg(not(windows))]
    {
        if let Ok(home) = std::env::var("HOME") {
            let _ = Command::new("xdg-open").arg(home).spawn();
        }
    }
}

pub fn open_task_manager() {
    #[cfg(windows)]
    {
        let _ = Command::new("cmd")
            .args(["/C", "start", "", "taskmgr.exe"])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("foot").args(["-e", "btop"]).spawn();
    }
}

pub fn capture_screen_rgba(dw: u32, dh: u32) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct BitmapInfoHeader {
            bi_size: u32,
            bi_width: i32,
            bi_height: i32,
            bi_planes: u16,
            bi_bit_count: u16,
            bi_compression: u32,
            bi_size_image: u32,
            bi_x_pels_per_meter: i32,
            bi_y_pels_per_meter: i32,
            bi_clr_used: u32,
            bi_clr_important: u32,
        }
        #[repr(C)]
        struct BitmapInfo {
            bmi_header: BitmapInfoHeader,
            bmi_colors: [u32; 1],
        }
        extern "system" {
            fn GetDC(hwnd: isize) -> isize;
            fn ReleaseDC(hwnd: isize, hdc: isize) -> i32;
            fn CreateCompatibleDC(hdc: isize) -> isize;
            fn DeleteDC(hdc: isize) -> i32;
            fn CreateCompatibleBitmap(hdc: isize, cx: i32, cy: i32) -> isize;
            fn SelectObject(hdc: isize, h: isize) -> isize;
            fn DeleteObject(ho: isize) -> i32;
            fn StretchBlt(
                hdc_dest: isize,
                x_dest: i32,
                y_dest: i32,
                w_dest: i32,
                h_dest: i32,
                hdc_src: isize,
                x_src: i32,
                y_src: i32,
                w_src: i32,
                h_src: i32,
                rop: u32,
            ) -> i32;
            fn GetDeviceCaps(hdc: isize, index: i32) -> i32;
            fn GetDIBits(
                hdc: isize,
                hbm: isize,
                start: u32,
                lines: u32,
                bits: *mut u8,
                lpbmi: *mut BitmapInfo,
                usage: u32,
            ) -> i32;
        }
        const HORZRES: i32 = 8;
        const VERTRES: i32 = 10;
        const SRCCOPY: u32 = 0x00CC0020;
        unsafe {
            let hdc_screen = GetDC(0);
            if hdc_screen == 0 {
                return None;
            }
            let sw = GetDeviceCaps(hdc_screen, HORZRES).max(1);
            let sh = GetDeviceCaps(hdc_screen, VERTRES).max(1);
            let hdc_mem = CreateCompatibleDC(hdc_screen);
            let hbm = CreateCompatibleBitmap(hdc_screen, dw as i32, dh as i32);
            if hdc_mem == 0 || hbm == 0 {
                if hbm != 0 {
                    DeleteObject(hbm);
                }
                if hdc_mem != 0 {
                    DeleteDC(hdc_mem);
                }
                ReleaseDC(0, hdc_screen);
                return None;
            }
            let old = SelectObject(hdc_mem, hbm);
            let ok = StretchBlt(
                hdc_mem, 0, 0, dw as i32, dh as i32, hdc_screen, 0, 0, sw, sh, SRCCOPY,
            ) != 0;
            let mut rgba = vec![0u8; (dw * dh * 4) as usize];
            if ok {
                let mut bi = BitmapInfo {
                    bmi_header: BitmapInfoHeader {
                        bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                        bi_width: dw as i32,
                        bi_height: -(dh as i32),
                        bi_planes: 1,
                        bi_bit_count: 32,
                        bi_compression: 0,
                        bi_size_image: 0,
                        bi_x_pels_per_meter: 0,
                        bi_y_pels_per_meter: 0,
                        bi_clr_used: 0,
                        bi_clr_important: 0,
                    },
                    bmi_colors: [0],
                };
                GetDIBits(hdc_mem, hbm, 0, dh, rgba.as_mut_ptr(), &mut bi, 0);
                // Convert BGRA (Windows DIB) -> RGBA and make opaque
                for px in rgba.as_chunks_mut::<4>().0 {
                    px.swap(0, 2);
                    px[3] = 255;
                }
            }
            SelectObject(hdc_mem, old);
            DeleteObject(hbm);
            DeleteDC(hdc_mem);
            ReleaseDC(0, hdc_screen);
            if ok {
                return Some(rgba);
            }
        }
    }
    let _ = (dw, dh);
    None
}

pub fn is_foreground_overlapping(rx: i32, ry: i32, rw: i32, rh: i32) -> bool {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct Rect {
            left: i32,
            top: i32,
            right: i32,
            bottom: i32,
        }
        extern "system" {
            fn GetForegroundWindow() -> isize;
            fn GetWindowRect(hwnd: isize, lp_rect: *mut Rect) -> i32;
            fn IsZoomed(hwnd: isize) -> i32;
        }
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd == 0 {
                return false;
            }
            if IsZoomed(hwnd) != 0 {
                return true;
            }
            let mut r = Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetWindowRect(hwnd, &mut r) != 0 {
                let rr = rx + rw;
                let rb = ry + rh;
                return r.left < rr && r.right > rx && r.top < rb && r.bottom > ry;
            }
        }
    }
    let _ = (rx, ry, rw, rh);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("atlantis-win-scan-{name}-{}", std::process::id()));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn file(&self, relative: &str) {
            let path = self.0.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"fixture").unwrap();
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn names(dir: &std::path::Path) -> Vec<String> {
        let mut apps = Vec::new();
        collect_lnk_recursive(dir, &mut apps);
        let mut names: Vec<_> = apps.into_iter().map(|app| app.name).collect();
        names.sort();
        names
    }

    #[test]
    fn ordinary_and_nested_shortcuts_are_found() {
        let f = Fixture::new("ordinary");
        f.file("Editor.lnk");
        f.file("Tools/Terminal.lnk");
        f.file("Other.txt");
        f.file("Uninstall Editor.lnk");
        assert_eq!(names(&f.0), ["Editor", "Terminal"]);
    }

    #[test]
    fn mixed_case_windows_shortcut_extensions_are_found() {
        let f = Fixture::new("case");
        f.file("Editor.LNK");
        f.file("Tools/Terminal.LnK");
        f.file("Uninstall Editor.LNK");
        f.file("Other.LnK.txt");
        assert_eq!(names(&f.0), ["Editor", "Terminal"]);
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_directory_does_not_escape_scan_root() {
        let f = Fixture::new("scan-root");
        let outside = Fixture::new("scan-outside");
        f.file("Editor.lnk");
        outside.file("Outside.lnk");
        std::os::unix::fs::symlink(&outside.0, f.0.join("Linked")).unwrap();
        assert_eq!(names(&f.0), ["Editor"]);
    }

    #[cfg(unix)]
    #[test]
    fn filesystem_link_is_not_a_windows_shortcut() {
        let f = Fixture::new("file-link");
        f.file("Editor.lnk");
        std::os::unix::fs::symlink(f.0.join("Editor.lnk"), f.0.join("Alias.lnk")).unwrap();
        assert_eq!(names(&f.0), ["Editor"]);
    }
}
