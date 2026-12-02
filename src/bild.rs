//! Das Enten-Icon, per Code gezeichnet (für Fenster und Taskleiste).

/// RGBA-Pixel einer kleinen Ente, `groesse` × `groesse`. Mit `grau` = pausiert.
pub fn ente_rgba(groesse: u32, grau: bool) -> Vec<u8> {
    let g = groesse as usize;
    let f = 64.0 / groesse as f32; // Zeichnung ist für 64×64 entworfen
    let mut rgba = vec![0u8; g * g * 4];
    let kreis = |x: f32, y: f32, cx: f32, cy: f32, r: f32| (x - cx).powi(2) + (y - cy).powi(2) <= r * r;
    for y in 0..g {
        for x in 0..g {
            let (fx, fy) = ((x as f32 + 0.5) * f, (y as f32 + 0.5) * f);
            let farbe: Option<[u8; 3]> = if kreis(fx, fy, 41.0, 20.0, 3.2) {
                Some([0x10, 0x26, 0x3D])
            } else if fx > 47.0 && fx < 62.0 && fy > 19.0 + (fx - 47.0) * 0.05 && fy < 29.0 - (fx - 47.0) * 0.25 {
                Some([0xFF, 0x8A, 0x1F])
            } else if kreis(fx, fy, 39.0, 23.0, 12.5) {
                Some([0xFF, 0xC9, 0x28])
            } else if kreis(fx, fy, 27.0, 42.0, 8.5) {
                Some([0xF2, 0xA9, 0x00])
            } else if kreis(fx, fy, 22.0, 41.0, 16.0) || kreis(fx, fy, 37.0, 42.0, 15.0) {
                Some([0xFF, 0xC9, 0x28])
            } else if fy > 52.0 && fy < 60.0 && fx > 4.0 && fx < 60.0 {
                Some([0x3A, 0xA6, 0xC9])
            } else {
                None
            };
            if let Some([r, gg, b]) = farbe {
                let [r, gg, b] = if grau {
                    let l = (0.3 * r as f32 + 0.59 * gg as f32 + 0.11 * b as f32) as u8;
                    [l, l, l]
                } else {
                    [r, gg, b]
                };
                let i = (y * g + x) * 4;
                rgba[i..i + 4].copy_from_slice(&[r, gg, b, 255]);
            }
        }
    }
    rgba
}
