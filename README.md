# heic-converter

A small Rust CLI that converts HEIC/HEIF photos (the default format on iPhones)
into PNG, JPEG, GIF, WebP, BMP or TIFF. Rotation stored in the HEIC container is
applied, so photos come out upright.

## Requirements

Decoding is done by [libheif](https://github.com/strukturag/libheif), linked
through the `libheif-rs` crate.

```sh
brew install libheif        # macOS
sudo apt install libheif-dev  # Debian/Ubuntu
```

## Download

Every merge to `master` publishes a pre-release on the
[Releases page](https://github.com/context-switch/heic-converter/releases)
with tarballs for Apple silicon, Intel macOS and x86_64 Linux. Install libheif
(above), unpack, and run `./heic`.

## Build from source

```sh
cargo build --release
cargo install --path .      # puts a `heic` binary on your PATH
```

## Usage

```sh
heic IMG_0001.HEIC                       # -> IMG_0001.png next to the input
heic IMG_0001.HEIC -f jpeg -q 85         # -> IMG_0001.jpg
heic IMG_0001.HEIC -o cover.webp         # format inferred from the extension
heic ~/Pictures/import -f png -o ./out   # every .heic in a directory -> ./out/
heic a.heic b.heic c.heic -o ./out       # several files into a directory
```

| Flag | Meaning |
| --- | --- |
| `-f, --format` | `png` (default), `jpeg`/`jpg`, `gif`, `webp`, `bmp`, `tiff` |
| `-o, --output` | Output file, or directory when it already is one, there are several inputs, or it has no image extension |
| `-q, --quality` | JPEG quality 1-100 (default 90). WebP output is lossless. |
| `--overwrite` | Replace existing output files |
| `--quiet` | Only print errors |

Exit status is non-zero if any file failed to convert; the rest are still written.

Formats that cannot hold 16-bit or alpha data (JPEG, GIF, WebP, BMP) are
downsampled or flattened automatically.

## Library

The conversion logic lives in `src/lib.rs` so a GUI can reuse it:

```rust
use heic_converter::{convert_file, ConvertOptions, OutputFormat};
convert_file("in.heic".as_ref(), "out.png".as_ref(), OutputFormat::Png, &ConvertOptions::default())?;
```

## Roadmap

- [x] CLI
- [ ] Tiny drag-and-drop window that calls the same `convert_file`
