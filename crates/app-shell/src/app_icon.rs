//! Embedded application icon and logo textures for window/taskbar viewports and About UI.

use std::io::Cursor;

/// Embedded 256x256 RGBA PNG application icon generated from `icons/openqb.png`.
pub const EMBEDDED_APP_ICON_PNG: &[u8] = include_bytes!("../../../icons/openqb-256.png");

/// Decode the embedded OpenQB PNG into raw `(width, height, rgba_bytes)`.
pub fn decode_embedded_icon_rgba() -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(Cursor::new(EMBEDDED_APP_ICON_PNG));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("failed to read embedded PNG header: {e}"))?;
    let mut buf = vec![0u8; reader.output_buffer_size().unwrap_or(0)];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("failed to decode embedded PNG frame: {e}"))?;
    let bytes = &buf[..info.buffer_size()];

    let rgba = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &[r, g, b] in bytes.as_chunks::<3>().0 {
                out.extend_from_slice(&[r, g, b, 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &[g, a] in bytes.as_chunks::<2>().0 {
                out.extend_from_slice(&[g, g, g, a]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &g in bytes {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        other => {
            return Err(format!(
                "unsupported embedded icon PNG color type: {other:?}"
            ));
        }
    };

    Ok((info.width, info.height, rgba))
}

/// Build an `eframe`/`egui` viewport icon from the embedded PNG.
pub fn embedded_icon_data() -> Result<egui::IconData, String> {
    let (width, height, rgba) = decode_embedded_icon_rgba()?;
    Ok(egui::IconData {
        rgba,
        width,
        height,
    })
}

/// Build an `egui::ColorImage` for displaying the OpenQB logo inside the UI (e.g., About dialog).
pub fn embedded_icon_color_image() -> Result<egui::ColorImage, String> {
    let (width, height, rgba) = decode_embedded_icon_rgba()?;
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [width as usize, height as usize],
        &rgba,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_icon_decodes_valid_rgba_png() {
        let icon = embedded_icon_data().expect("embedded icon PNG should decode");
        assert_eq!(icon.width, 256);
        assert_eq!(icon.height, 256);
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        assert!(
            icon.rgba.as_chunks::<4>().0.iter().any(|px| px[3] > 0),
            "icon must contain non-transparent pixels"
        );

        let img = embedded_icon_color_image().expect("color image should decode");
        assert_eq!(img.size, [256, 256]);
        assert_eq!(img.pixels.len(), 256 * 256);
    }
}
