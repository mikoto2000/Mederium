//! The shared resident definition and icon checks used by world-set transport.
use base64::{engine::general_purpose::STANDARD, Engine};
use mederium_domain::Error;
use std::io::Cursor;

const KIB: usize = 1024;

#[derive(PartialEq, Eq, Debug)]
pub struct Definition {
    pub name: String,
    pub soul: String,
    pub icon_png: Option<Vec<u8>>,
}

impl Definition {
    pub fn icon_data_url(&self) -> Option<String> {
        self.icon_png.as_deref().map(icon_data_url)
    }

    #[cfg(test)]
    pub fn from_agent(agent: &crate::catalog::AgentDto) -> Result<Self, Error> {
        Self::from_data_url(&agent.name, &agent.markdown, agent.icon_data_url.as_deref())
    }

    pub(crate) fn from_data_url(name: &str, soul: &str, icon: Option<&str>) -> Result<Self, Error> {
        let icon_png = icon
            .map(|url| {
                let encoded = url
                    .strip_prefix("data:image/png;base64,")
                    .ok_or(Error::InvalidInput)?;
                STANDARD.decode(encoded).map_err(|_| Error::InvalidInput)
            })
            .transpose()?;
        Ok(Self {
            name: name.into(),
            soul: soul.into(),
            icon_png,
        })
    }
}

fn icon_data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(png))
}

pub(crate) fn normalize_icon(png: &[u8]) -> Result<Vec<u8>, Error> {
    if png.len() > 128 * KIB {
        return Err(Error::InvalidInput);
    }
    let decoder = png::Decoder::new_with_limits(Cursor::new(png), png::Limits { bytes: 256 * KIB });
    let reader = decoder.read_info().map_err(|_| Error::InvalidInput)?;
    if (reader.info().width, reader.info().height) != (128, 128) {
        return Err(Error::InvalidInput);
    }
    let url = crate::avatar::normalize(Some(icon_data_url(png)))?.ok_or(Error::InvalidInput)?;
    let encoded = url
        .strip_prefix("data:image/png;base64,")
        .ok_or(Error::InvalidInput)?;
    STANDARD.decode(encoded).map_err(|_| Error::InvalidInput)
}

pub(crate) fn validate_definition(name: &str, soul: &str) -> Result<(), Error> {
    if name.trim().is_empty() || name.chars().count() > 100 || soul.len() > 1024 * KIB {
        return Err(Error::InvalidInput);
    }
    Ok(())
}
