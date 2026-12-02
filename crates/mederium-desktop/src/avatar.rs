//! Local player artwork, never model input or an external URL.
use base64::{engine::general_purpose::STANDARD, Engine};
use mederium_domain::Error;
use std::io::Cursor;

pub(crate) fn normalize(value: Option<String>) -> Result<Option<String>, Error> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.len() > 175000 {
        return Err(Error::InvalidInput);
    }
    let data = value
        .strip_prefix("data:image/png;base64,")
        .ok_or(Error::InvalidInput)?;
    let bytes = STANDARD.decode(data).map_err(|_| Error::InvalidInput)?;
    if bytes.len() > 128 * 1024 {
        return Err(Error::InvalidInput);
    }
    let mut decoder =
        png::Decoder::new_with_limits(Cursor::new(bytes), png::Limits { bytes: 256 * 1024 });
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|_| Error::InvalidInput)?;
    let info = reader.info();
    if info.width == 0
        || info.height == 0
        || info.width > 128
        || info.height > 128
        || info.animation_control.is_some()
    {
        return Err(Error::InvalidInput);
    }
    let size = reader.output_buffer_size().ok_or(Error::InvalidInput)?;
    if size > 128 * 128 * 4 {
        return Err(Error::InvalidInput);
    }
    let mut pixels = vec![0; size];
    let frame = reader
        .next_frame(&mut pixels)
        .map_err(|_| Error::InvalidInput)?;
    reader.finish().map_err(|_| Error::InvalidInput)?;
    // Re-encode pixels alone: no source filename, EXIF, text or ancillary data.
    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut output, frame.width, frame.height);
        encoder.set_color(frame.color_type);
        encoder.set_depth(frame.bit_depth);
        let mut writer = encoder.write_header().map_err(|_| Error::InvalidInput)?;
        writer
            .write_image_data(&pixels[..frame.buffer_size()])
            .map_err(|_| Error::InvalidInput)?;
        writer.finish().map_err(|_| Error::InvalidInput)?;
    }
    if output.len() > 128 * 1024 {
        return Err(Error::InvalidInput);
    }
    Ok(Some(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(output)
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine};
    fn image(size: u32) -> String {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, size, size);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .add_text_chunk("location".into(), "PRIVATE-METADATA-SENTINEL".into())
                .unwrap();
            let mut writer = encoder.write_header().unwrap();
            writer
                .write_image_data(&vec![127; size as usize * size as usize * 4])
                .unwrap();
            writer.finish().unwrap();
        }
        format!("data:image/png;base64,{}", STANDARD.encode(bytes))
    }
    #[test]
    fn avatars_accept_bounded_raster_images_and_can_be_cleared() {
        let normalized = normalize(Some(image(128))).unwrap().unwrap();
        let pixels_only = STANDARD
            .decode(normalized.strip_prefix("data:image/png;base64,").unwrap())
            .unwrap();
        assert!(!pixels_only
            .windows(b"PRIVATE-METADATA-SENTINEL".len())
            .any(|s| s == b"PRIVATE-METADATA-SENTINEL"));
        assert_eq!(
            normalize(Some(normalized.clone())).unwrap(),
            Some(normalized)
        );
        assert_eq!(normalize(None).unwrap(), None);
    }
    #[test]
    fn avatars_reject_urls_svg_malformed_and_oversized_images() {
        for input in [
            "https://example.invalid/a.png".into(),
            "data:image/svg+xml,<svg/>".into(),
            "data:image/png;base64,AAAA".into(),
            image(129),
            format!("data:image/png;base64,{}", "A".repeat(180000)),
        ] {
            assert!(normalize(Some(input)).is_err());
        }
    }
    #[tokio::test]
    async fn avatar_roundtrips_with_agent_cas_without_entering_persona() {
        let store = crate::generation2::Generation2Store::memory()
            .await
            .unwrap();
        store
            .register_samples(crate::catalog::sample_draft())
            .await
            .unwrap();
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        assert!(agent.icon_data_url.is_none());
        let original_soul = agent.markdown.clone();
        agent.icon_data_url = Some(image(128));
        store.save_agent(agent.clone()).await.unwrap();
        assert!(store.save_agent(agent.clone()).await.is_err());
        let mut saved = store
            .catalog()
            .await
            .unwrap()
            .agents
            .into_iter()
            .find(|a| a.id == agent.id)
            .unwrap();
        assert!(saved.icon_data_url.is_some());
        assert_eq!(saved.markdown, original_soul);
        saved.icon_data_url = Some("https://example.invalid/avatar".into());
        assert!(store.save_agent(saved.clone()).await.is_err());
        saved.icon_data_url = None;
        store.save_agent(saved).await.unwrap();
        assert!(store
            .catalog()
            .await
            .unwrap()
            .agents
            .into_iter()
            .find(|a| a.id == agent.id)
            .unwrap()
            .icon_data_url
            .is_none());
    }
    #[tokio::test]
    async fn saved_portrait_survives_a_database_reopen() {
        let path = std::env::temp_dir().join(format!("mederium-avatar-{}", uuid::Uuid::new_v4()));
        let store = crate::generation2::Generation2Store::open(&path)
            .await
            .unwrap();
        store
            .register_samples(crate::catalog::sample_draft())
            .await
            .unwrap();
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        let id = agent.id.clone();
        agent.icon_data_url = Some(image(128));
        store.save_agent(agent).await.unwrap();
        let saved = store
            .catalog()
            .await
            .unwrap()
            .agents
            .into_iter()
            .find(|a| a.id == id)
            .unwrap()
            .icon_data_url;
        store.close().await;
        let reopened = crate::generation2::Generation2Store::open(&path)
            .await
            .unwrap();
        assert_eq!(
            reopened
                .catalog()
                .await
                .unwrap()
                .agents
                .into_iter()
                .find(|a| a.id == id)
                .unwrap()
                .icon_data_url,
            saved
        );
        reopened.close().await;
        assert_eq!(path.parent(), Some(std::env::temp_dir().as_path()));
        for name in ["mederium.db", "mederium.lock"] {
            std::fs::remove_file(path.join("generation-2").join(name)).unwrap();
        }
        std::fs::remove_dir(path.join("generation-2")).unwrap();
        std::fs::remove_dir(path).unwrap();
    }
}
