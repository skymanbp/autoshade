//! A REFERENCE picture for one image-model call.

#[cfg(test)]
mod tests {
    use super::super::*;

    pub(crate) fn print(bytes: &[u8]) -> (usize, u64) {
        (bytes.len(), bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)))
    }

    /// The image role on the stub at `url`, with a key.
    pub(crate) fn image_cfg(url: &str) -> Config {
        let mut cfg = crate::pipeline::advise_test_cfg("http://127.0.0.1:1");
        cfg.openai_api_key = Some("test-key".into());
        cfg.openai_base_url = url.to_string();
        cfg
    }

    fn answer() -> String {
        let png = encode_png(&DynamicImage::ImageRgba8(RgbaImage::new(16, 16))).unwrap();
        format!(r#"{{"data":[{{"b64_json":"{}"}}]}}"#, base64::engine::general_purpose::STANDARD.encode(png))
    }

    fn inputs() -> (Vec<u8>, Vec<u8>) {
        let image = encode_png(&DynamicImage::ImageRgb8(RgbImage::from_fn(16, 16, |x, y| image::Rgb([x as u8 * 9, y as u8 * 9, 80])))).unwrap();
        let mask = encode_png(&DynamicImage::ImageRgba8(RgbaImage::from_fn(16, 16, |x, _| Rgba([0, 0, 0, if x < 8 { 0 } else { 255 }])))).unwrap();
        (image, mask)
    }

    /// The images/edits body without a reference is the body as it stood
    /// before a reference could ride it: the print was taken on that code.
    ///
    /// MUTATION: name the photograph's part `image[]` always — the print moves.
    #[test]
    fn the_openai_body_without_a_reference_is_as_it_was() {
        let (url, seen, handle) = crate::advisor::tests::stub_endpoint(vec![(200, "application/json", answer())]);
        let cfg = image_cfg(&url);
        let (image, mask) = inputs();
        let sizes = SizePlan { flexible: None, enum_size: "16x16" };
        call_images_edit(&cfg, &mut |_| Ok((image.clone(), Some(mask.clone()))), "remove the sign", "high", &sizes, "auto").expect("the stub answers");
        crate::advisor::tests::join_stub(handle);
        let body = seen.lock().unwrap()[0].clone();
        assert_eq!(print(body.as_bytes()), (1623, 14545657582792587223), "the print");
    }

    /// The custom template's body without a reference is as it was, for the
    /// template shown in Settings, with and without a painted area.
    #[test]
    fn the_custom_body_without_a_reference_is_as_it_was() {
        let ep = crate::image_endpoint::ImageEndpoint::parse(crate::image_endpoint::EXAMPLE).unwrap();
        let (image, mask) = inputs();
        let body = |mask: Option<&[u8]>| {
            let v = crate::image_endpoint::Values { model: "m", prompt: "remove the sign", quality: "auto", width: 16, height: 16, image_png: &image, mask_png: mask };
            crate::image_endpoint::render_body(&ep, &v).unwrap().to_string()
        };
        assert_eq!((print(body(None).as_bytes()), print(body(Some(&mask)).as_bytes())), ((326, 9410794175831280941), (887, 4444419839419656884)), "the prints");
    }
}
