use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

// Keep a single VISF request in flight. Use a separate sequence namespace
// from the built-in card mod's ordinary incrementing counter.
static NEXT: AtomicU32 = AtomicU32::new(0x8000_0000);
static IN_FLIGHT: Mutex<()> = Mutex::new(());
const W: usize = 512;
const H: usize = 1024;

fn crop(width: u32, height: u32) -> Option<[u32; 4]> {
    if !(320..=16384).contains(&width) || !(320..=16384).contains(&height) {
        return None;
    }
    let w = (height * 2 / 5).min(width);
    Some([(width - w) / 2, (height - 2 * w) / 2, w, 2 * w])
}

fn sample(w: usize, h: usize, rgba: &[u8]) -> Option<Vec<[u8; 3]>> {
    if w == 0 || w.checked_mul(2)? != h || w.checked_mul(h)?.checked_mul(4)? != rgba.len() {
        return None;
    }
    let mut rgb = Vec::with_capacity(W * H);
    for y in 0..H {
        let row = ((2 * y + 1) * h / (2 * H)) * w;
        for x in 0..W {
            let p = (row + (2 * x + 1) * w / (2 * W)) * 4;
            rgb.push([rgba[p], rgba[p + 1], rgba[p + 2]]);
        }
    }
    rgb.iter().flatten().any(|&v| v > 8).then_some(rgb)
}

pub fn capture() -> Option<Vec<[u8; 3]>> {
    let _guard = IN_FLIGHT.try_lock().ok()?;
    let host = crate::active_host()?;
    let focused = || intimacy::strangers_enabled() && host.input().window_focused();
    if !focused() {
        return None;
    }
    let gpu = host.gpu_ext();
    let extent = gpu.card_grab_last_extent()?;
    let rect = crop(extent.0, extent.1)?;
    let seq = NEXT.fetch_add(1, Ordering::Relaxed);
    let start = Instant::now();
    gpu.card_grab_request_cropped(seq, Some(rect));
    while start.elapsed() < Duration::from_millis(650) && focused() {
        if let Some((id, w, h, actual_rect, rgba)) = gpu.card_grab_take_cropped()
            && id == seq
        {
            if actual_rect != Some(rect) || [w, h] != [rect[2], rect[3]]
                || gpu.card_grab_last_extent() != Some(extent) || !focused()
                || start.elapsed() >= Duration::from_millis(650)
            {
                return None;
            }
            return sample(w as usize, h as usize, &rgba).filter(|_| focused());
        }
        std::thread::sleep(Duration::from_millis(6));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centered_crop_and_rgb_sampling() {
        assert_eq!(crop(640, 400), Some([240, 40, 160, 320]));
        assert_eq!(crop(0, 400), None);
        let rgba = [255, 0, 0, 0, 0, 0, 255, 0];
        let rgb = sample(1, 2, &rgba).unwrap();
        assert_eq!(rgb.len(), W * H);
        assert_eq!(rgb[0], [255, 0, 0]);
        assert_eq!(rgb[W * H - 1], [0, 0, 255]);
        assert!(sample(1, 2, &[0; 8]).is_none());
        assert!(sample(1, 2, &[0; 7]).is_none());
    }
}
