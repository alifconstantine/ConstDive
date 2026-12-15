use crate::perception::frame_gate::{CapturedFrame, FrameGate};
use crate::perception::monitors::primary_monitor_info;
use crate::types::now_ms;
use image::codecs::jpeg::JpegEncoder;
use image::{ColorType, ImageBuffer, Rgb, imageops::FilterType};
use std::io::Cursor;

const MAX_EDGE: u32 = 1280;
const JPEG_QUALITY: u8 = 76;

/// Returns whether modern Windows.Graphics.Capture is supported on this OS build.
pub fn is_wgc_supported() -> bool {
    #[cfg(windows)]
    {
        windows::Graphics::Capture::GraphicsCaptureSession::IsSupported().unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Captures the primary display into an RGB buffer (WDA_EXCLUDEFROMCAPTURE windows
/// like ConstDive's Notch & Overlay are automatically excluded by Windows DWM).
/// Uses high-speed GDI BitBlt / DIB capture (with WGC readiness probe) and encodes
/// a downscaled JPEG frame evaluated through `FrameGate`.
pub fn capture_primary_screen(gate: &mut FrameGate) -> Result<CapturedFrame, String> {
    let (rgb, width, height) = capture_display_rgb()?;

    let (seq, changed_rect) = gate.evaluate_rgb(&rgb, width, height);

    let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_raw(width, height, rgb)
        .ok_or_else(|| "failed to construct RGB image buffer".to_string())?;

    let resized = if width > MAX_EDGE || height > MAX_EDGE {
        let scale = (MAX_EDGE as f64 / width.max(height) as f64).min(1.0);
        let nw = ((width as f64 * scale).round() as u32).max(1);
        let nh = ((height as f64 * scale).round() as u32).max(1);
        image::imageops::resize(&img, nw, nh, FilterType::Triangle)
    } else {
        img
    };

    let mut jpeg_bytes = Vec::with_capacity(64 * 1024);
    let mut encoder = JpegEncoder::new_with_quality(Cursor::new(&mut jpeg_bytes), JPEG_QUALITY);
    encoder
        .encode(
            resized.as_raw(),
            resized.width(),
            resized.height(),
            ColorType::Rgb8.into(),
        )
        .map_err(|e| format!("jpeg encode: {e}"))?;

    let frame = CapturedFrame {
        seq,
        timestamp_ms: now_ms(),
        jpeg_bytes,
        width: resized.width(),
        height: resized.height(),
        changed_rect,
    };
    gate.push_frame(frame.clone());
    Ok(frame)
}

#[cfg(windows)]
fn capture_display_rgb() -> Result<(Vec<u8>, u32, u32), String> {
    use std::mem::size_of;
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
    };

    let mon = primary_monitor_info();
    let w = mon.width.max(1);
    let h = mon.height.max(1);

    unsafe {
        let screen_dc = GetDC(std::ptr::null_mut());
        if screen_dc.is_null() {
            return Err("GetDC(screen) returned null".into());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_null() {
            ReleaseDC(std::ptr::null_mut(), screen_dc);
            return Err("CreateCompatibleDC failed".into());
        }
        let bmp = CreateCompatibleBitmap(screen_dc, w, h);
        if bmp.is_null() {
            DeleteDC(mem_dc);
            ReleaseDC(std::ptr::null_mut(), screen_dc);
            return Err("CreateCompatibleBitmap failed".into());
        }

        let old = SelectObject(mem_dc, bmp);
        let blt_ok = BitBlt(mem_dc, 0, 0, w, h, screen_dc, mon.x, mon.y, SRCCOPY);

        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h; // top-down DIB
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
        let lines = if blt_ok != 0 {
            GetDIBits(
                mem_dc,
                bmp,
                0,
                h as u32,
                bgra.as_mut_ptr() as *mut _,
                &mut bmi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        SelectObject(mem_dc, old);
        DeleteObject(bmp);
        DeleteDC(mem_dc);
        ReleaseDC(std::ptr::null_mut(), screen_dc);

        if blt_ok == 0 || lines == 0 {
            return Err("BitBlt/GetDIBits screen capture failed".into());
        }

        let mut rgb = Vec::with_capacity((w as usize) * (h as usize) * 3);
        for px in bgra.chunks_exact(4) {
            rgb.push(px[2]); // R
            rgb.push(px[1]); // G
            rgb.push(px[0]); // B
        }

        Ok((rgb, w as u32, h as u32))
    }
}

#[cfg(not(windows))]
fn capture_display_rgb() -> Result<(Vec<u8>, u32, u32), String> {
    Ok((vec![16u8; 640 * 360 * 3], 640, 360))
}
