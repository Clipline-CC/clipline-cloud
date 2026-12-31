pub(crate) fn validate(
    declared: &str,
    bytes: &[u8],
) -> Result<(&'static str, &'static str), &'static str> {
    let mime = declared.split(';').next().unwrap_or_default().trim();
    let (canonical, extension) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        ("image/png", "png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        ("image/jpeg", "jpg")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        ("image/webp", "webp")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        ("image/gif", "gif")
    } else {
        return Err("expected a PNG, JPEG, WebP, or GIF signature");
    };
    if mime.eq_ignore_ascii_case(canonical)
        || (canonical == "image/jpeg" && mime.eq_ignore_ascii_case("image/jpg"))
    {
        Ok((canonical, extension))
    } else {
        Err("content type does not match image signature")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_raster_signatures_return_canonical_types_and_extensions() {
        for (mime, bytes, expected) in [
            (
                "Image/PNG; x=y",
                &b"\x89PNG\r\n\x1a\n"[..],
                ("image/png", "png"),
            ),
            ("image/jpeg", b"\xff\xd8\xff\xe0", ("image/jpeg", "jpg")),
            ("image/jpg", b"\xff\xd8\xff\xe1", ("image/jpeg", "jpg")),
            (
                "image/webp",
                b"RIFF\x18\0\0\0WEBPVP8L",
                ("image/webp", "webp"),
            ),
            ("image/gif", b"GIF87a", ("image/gif", "gif")),
            ("image/gif", b"GIF89a", ("image/gif", "gif")),
        ] {
            assert_eq!(validate(mime, bytes), Ok(expected));
        }
    }

    #[test]
    fn rejects_active_truncated_and_mismatched_images() {
        for (mime, bytes) in [
            ("image/svg+xml", &b"<svg/>"[..]),
            ("image/svg+xml", b"GIF89a"),
            ("image/png", b"<html>"),
            ("image/png", b"\x89PNG"),
            ("image/jpeg", b"\xff\xd8"),
            ("image/webp", b"RIFF\x18\0\0\0WAVE"),
            ("image/webp", b"XXXX\x18\0\0\0WEBP"),
            ("image/gif", b"GIF90a"),
            ("image/png", b"GIF89a"),
            ("", b"GIF89a"),
        ] {
            assert!(validate(mime, bytes).is_err(), "{mime} {bytes:?}");
        }
    }
}
