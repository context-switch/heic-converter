use std::path::Path;

use heic_converter::{
    ConvertOptions, OutputFormat, convert_file, decode_heic, default_output_path,
};
use image::GenericImageView;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/sample.heic");

fn within(a: [u8; 4], b: [u8; 3], tol: u8) -> bool {
    a[..3].iter().zip(b).all(|(x, y)| x.abs_diff(y) <= tol)
}

fn close(a: [u8; 4], b: [u8; 3]) -> bool {
    within(a, b, 12)
}

#[test]
fn decodes_fixture_with_expected_gradient() {
    let img = decode_heic(Path::new(FIXTURE)).unwrap();
    assert_eq!(img.dimensions(), (96, 64));
    // Fixture is a red-across, green-down gradient over constant blue 128.
    assert!(close(img.get_pixel(0, 0).0, [0, 0, 128]));
    assert!(close(img.get_pixel(95, 0).0, [255, 0, 128]));
    assert!(close(img.get_pixel(0, 63).0, [0, 255, 128]));
    assert!(close(img.get_pixel(95, 63).0, [255, 255, 128]));
}

#[test]
fn writes_every_format_and_round_trips() {
    let dir = std::env::temp_dir().join(format!("heic-converter-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let opts = ConvertOptions::default();
    for format in [
        OutputFormat::Png,
        OutputFormat::Jpeg,
        OutputFormat::Gif,
        OutputFormat::Webp,
        OutputFormat::Bmp,
        OutputFormat::Tiff,
    ] {
        let out = default_output_path(Path::new(FIXTURE), format, Some(&dir));
        convert_file(Path::new(FIXTURE), &out, format, &opts).unwrap();
        let back = image::open(&out).unwrap_or_else(|e| panic!("{format:?}: {e}"));
        assert_eq!(back.dimensions(), (96, 64), "{format:?}");
        // GIF is quantized to a 256-colour palette, so allow a wider band.
        let tol = if format == OutputFormat::Gif { 48 } else { 12 };
        let px = back.get_pixel(95, 63).0;
        assert!(within(px, [255, 255, 128], tol), "{format:?}: got {px:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn output_path_defaults() {
    let input = Path::new("/photos/IMG_0001.HEIC");
    assert_eq!(
        default_output_path(input, OutputFormat::Jpeg, None),
        Path::new("/photos/IMG_0001.jpg")
    );
    assert_eq!(
        default_output_path(input, OutputFormat::Png, Some(Path::new("/out"))),
        Path::new("/out/IMG_0001.png")
    );
}
