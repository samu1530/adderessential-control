//! The app's icon, drawn in code so no image files are needed.

/// A green rounded square holding a simple white mouse, as RGBA.
pub fn icon_rgba(n: usize) -> Vec<u8> {
    // Coverage of a rounded box, in units of the icon size.
    let inside = |x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32| {
        let (dx, dy) = ((x - cx).abs() - (hw - r), (y - cy).abs() - (hh - r));
        dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) <= r
    };
    let mut out = Vec::with_capacity(n * n * 4);
    for py in 0..n {
        for px in 0..n {
            let (mut square, mut mouse) = (0, 0);
            for s in 0..16 {
                let x = (px as f32 + (s % 4) as f32 / 4.0 + 0.125) / n as f32;
                let y = (py as f32 + (s / 4) as f32 / 4.0 + 0.125) / n as f32;
                if inside(x, y, 0.5, 0.5, 0.5, 0.5, 0.24) {
                    square += 1;
                    let body = inside(x, y, 0.5, 0.52, 0.22, 0.33, 0.22);
                    let wheel = inside(x, y, 0.5, 0.36, 0.045, 0.10, 0.045);
                    if body && !wheel {
                        mouse += 1;
                    }
                }
            }
            let white = if square == 0 { 0.0 } else { mouse as f32 / square as f32 };
            let mix = |a: f32, b: f32| (a + (b - a) * white) as u8;
            out.extend_from_slice(&[mix(46.0, 255.0), mix(190.0, 255.0), mix(98.0, 255.0), (square * 255 / 16) as u8]);
        }
    }
    out
}
