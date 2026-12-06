//! A REFERENCE picture for the image-model calls made inside [`scope`] (a
//! workshop `fill` or `reimagine` with `refs`): the photograph stays the
//! first input image and the reference rides after it — on OpenAI's
//! images/edits as a second `image[]` part, on a custom endpoint through its
//! template's `{reference}` — and the model is told what it is
//! ([`crate::image_endpoint::REFERENCE_NOTE`]). Without a reference every
//! request is the one it always was.
//!
//! Scoped to the calling thread, as [`super::WorkerHooks`] are: a fill or a
//! reimagine makes its whole call on the thread that asked, and the window's
//! worker installs the scope on its own thread.

use std::sync::{Arc, Mutex};

use anyhow::Result;

use crate::config::Config;

type Make = Box<dyn Fn() -> Result<Vec<u8>> + Send + Sync>;

/// A reference picture, a PNG, made the first time a call sends it and kept
/// for the calls after (a size retry, a second generation).
#[derive(Clone)]
pub struct Reference(Arc<(Make, Mutex<Option<Vec<u8>>>)>);

impl Reference {
    pub fn new(make: impl Fn() -> Result<Vec<u8>> + Send + Sync + 'static) -> Self {
        Reference(Arc::new((Box::new(make), Mutex::new(None))))
    }

    /// The PNG, made now if it was not made yet.
    fn png(&self) -> Result<Vec<u8>> {
        let mut kept = self.0 .1.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(png) = kept.as_ref() {
            return Ok(png.clone());
        }
        let png = (self.0 .0)()?;
        *kept = Some(png.clone());
        Ok(png)
    }
}

thread_local! {
    static CURRENT: std::cell::RefCell<Option<Reference>> = const { std::cell::RefCell::new(None) };
}

/// Puts the one before back when the scope ends, a panic included.
struct Restore(Option<Reference>);

impl Drop for Restore {
    fn drop(&mut self) {
        let old = self.0.take();
        CURRENT.with(|c| *c.borrow_mut() = old);
    }
}

/// Run `f` with `reference` sent along with every image-model call it makes
/// on this thread (`None`: none, whatever an outer scope set).
pub fn scope<T>(reference: Option<Reference>, f: impl FnOnce() -> T) -> T {
    let _restore = Restore(CURRENT.with(|c| c.replace(reference)));
    f()
}

/// The reference picture of the scope this thread runs in, made now; `None`
/// outside one. A picture that cannot be made fails the call before it is
/// sent.
pub(super) fn current() -> Result<Option<Vec<u8>>> {
    CURRENT.with(|c| c.borrow().clone()).map(|r| r.png()).transpose()
}

/// Why a reference cannot be sent as the image role is configured: the
/// custom endpoint's template has no place for one. `None` on OpenAI's own
/// call, which takes it as a second input image, and on a template that
/// cannot be read (its call fails on that, before spending).
pub fn template_refusal(cfg: &Config) -> Option<String> {
    let template = cfg.image_gen_endpoint.as_deref().filter(|_| !cfg.image_is_oauth())?;
    let ep = crate::image_endpoint::ImageEndpoint::parse(template).ok()?;
    (!ep.takes_reference()).then(|| crate::image_endpoint::NO_REFERENCE.to_string())
}

/// The wire prompt of OpenAI's call: `prompt`, and with a reference the
/// sentence that says what it is.
pub(super) fn prompt(prompt: &str, reference: bool) -> String {
    if reference { format!("{prompt}{}", crate::image_endpoint::REFERENCE_NOTE) } else { prompt.to_string() }
}

/// The input-image parts of OpenAI's call: the photograph alone as `image`,
/// as it always was; with a reference, the photograph and then the
/// reference, both as `image[]` — the form the endpoint takes several input
/// images in (the mask, when there is one, applies to the first).
pub(super) fn image_parts(body: &mut Vec<u8>, boundary: &str, image: &[u8], reference: Option<&[u8]>, part: fn(&mut Vec<u8>, &str, &str, &str, &[u8])) {
    match reference {
        None => part(body, boundary, "image", "image.png", image),
        Some(r) => {
            part(body, boundary, "image[]", "image.png", image);
            part(body, boundary, "image[]", "reference.png", r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::{current, scope, template_refusal, Reference};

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
            let v = crate::image_endpoint::Values { model: "m", prompt: "remove the sign", quality: "auto", width: 16, height: 16, image_png: &image, mask_png: mask, reference_png: None };
            crate::image_endpoint::render_body(&ep, &v).unwrap().to_string()
        };
        assert_eq!((print(body(None).as_bytes()), print(body(Some(&mask)).as_bytes())), ((326, 9410794175831280941), (887, 4444419839419656884)), "the prints");
    }
    fn reference_png() -> Vec<u8> {
        encode_png(&DynamicImage::ImageRgb8(RgbImage::from_pixel(8, 8, image::Rgb([200, 30, 30])))).unwrap()
    }

    fn with_reference<T>(f: impl FnOnce() -> T) -> T {
        let png = reference_png();
        scope(Some(Reference::new(move || Ok(png.clone()))), f)
    }

    /// With a reference, OpenAI's call carries the photograph and then the
    /// reference as `image[]` parts, and the prompt the one sentence that
    /// says what the second image is; the scope ends with the call.
    ///
    /// MUTATION: leave the reference out of the body, or put it first — the
    /// part assertions go red; drop the sentence — the prompt one goes red.
    #[test]
    fn the_openai_body_carries_the_reference_after_the_photograph() {
        let (url, seen, handle) = crate::advisor::tests::stub_endpoint(vec![(200, "application/json", answer())]);
        let cfg = image_cfg(&url);
        let (image, mask) = inputs();
        let sizes = SizePlan { flexible: None, enum_size: "16x16" };
        with_reference(|| call_images_edit(&cfg, &mut |_| Ok((image.clone(), Some(mask.clone()))), "the sky of the reference", "high", &sizes, "auto")).expect("the stub answers");
        crate::advisor::tests::join_stub(handle);
        assert!(current().unwrap().is_none(), "the scope ended");
        let body = seen.lock().unwrap()[0].clone();
        let photo = body.find("name=\"image[]\"; filename=\"image.png\"").expect("the photograph as image[]");
        let reference = body.find("name=\"image[]\"; filename=\"reference.png\"").expect("the reference as image[]");
        assert!(photo < reference, "the photograph first");
        assert!(!body.contains("name=\"image\";"), "no lone image part beside them");
        assert!(body.contains("name=\"mask\""), "the mask still rides, for the first image");
        let note = crate::image_endpoint::REFERENCE_NOTE;
        assert!(body.contains(&format!("the sky of the reference{note}")), "the sentence follows the words");
        assert!(note.contains("The second image is a reference photograph") && note.matches(". ").count() == 0, "one sentence");
    }

    /// A custom template with `{reference}` carries the reference as its
    /// next image, and the sentence in `{reference_note}` — or after the
    /// prompt when the template has no slot for it.
    #[test]
    fn a_custom_template_carries_the_reference_where_it_says() {
        let (image, _) = inputs();
        let r = reference_png();
        let b64 = base64::engine::general_purpose::STANDARD.encode(&r);
        let body = |template: &str| {
            let ep = crate::image_endpoint::ImageEndpoint::parse(template).unwrap();
            let v = crate::image_endpoint::Values { model: "m", prompt: "p", quality: "auto", width: 16, height: 16, image_png: &image, mask_png: None, reference_png: Some(&r) };
            crate::image_endpoint::render_body(&ep, &v)
        };
        let example = body(crate::image_endpoint::EXAMPLE).unwrap();
        assert_eq!(example["images"].as_array().unwrap().len(), 2);
        assert_eq!(example["images"][1], b64.as_str());
        assert_eq!(example["prompt"], format!("p{}", crate::image_endpoint::REFERENCE_NOTE));
        let no_slot = body(r#"{"path":"/x","body":{"p":"{prompt}","images":["{image_data_url}","{reference_data_url}"]}}"#).unwrap();
        assert_eq!(no_slot["p"], format!("p{}", crate::image_endpoint::REFERENCE_NOTE), "the sentence goes into the prompt");
        assert_eq!(no_slot["images"][1], format!("data:image/png;base64,{b64}"));
        let e = body(r#"{"path":"/x","body":{"p":"{prompt}","images":["{image}"]}}"#).expect_err("no place for the reference");
        assert_eq!(e.to_string(), crate::image_endpoint::NO_REFERENCE);
    }

    /// A step with a reference under a custom template with no place for it
    /// is refused before anything is spent: the rule says so up front, and
    /// the call itself sends nothing.
    ///
    /// MUTATION: let `render_body` drop the reference silently — the stub
    /// receives a request and the error assertion goes red.
    #[test]
    fn a_template_without_a_reference_place_refuses_before_spending() {
        let (url, seen, handle) = crate::advisor::tests::stub_endpoint(Vec::new());
        let mut cfg = image_cfg(&url);
        cfg.image_gen_endpoint = Some(r#"{"path":"/image/edit","body":{"prompt":"{prompt}","images":["{image}","{marked}"]}}"#.into());
        assert_eq!(template_refusal(&cfg).as_deref(), Some(crate::image_endpoint::NO_REFERENCE));
        let (image, _) = inputs();
        let sizes = SizePlan { flexible: None, enum_size: "16x16" };
        let before = crate::advisor::spend::snapshot();
        let Err(e) = with_reference(|| call_images_edit(&cfg, &mut |_| Ok((image.clone(), None)), "x", "high", &sizes, "auto")) else { panic!("refused") };
        assert!(e.to_string().contains("no place for a reference picture"), "{e}");
        assert_eq!(crate::advisor::spend::snapshot().since(before).total(), 0, "nothing spent");
        crate::advisor::tests::join_stub(handle);
        assert!(seen.lock().unwrap().is_empty(), "nothing sent");
        cfg.image_gen_endpoint = Some(crate::image_endpoint::EXAMPLE.into());
        assert_eq!(template_refusal(&cfg), None, "the template Settings shows has the place");
        cfg.image_gen_endpoint = None;
        assert_eq!(template_refusal(&cfg), None, "OpenAI's own call takes it");
    }
}
