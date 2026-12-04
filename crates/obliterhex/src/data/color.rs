//! `Color`: a colour as a designer writes it in the data, `"#rrggbb"` sRGB, read into linear
//! light.

use gfg_scene::srgb;
use glam::Vec3;
use serde::Deserialize;

/// A colour as a designer writes it, `"#rrggbb"` sRGB, read into linear light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub Vec3);

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let hex = s
            .strip_prefix('#')
            .filter(|h| h.len() == 6)
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .ok_or_else(|| {
                serde::de::Error::custom(format!("a colour is written \"#rrggbb\", not \"{s}\""))
            })?;
        Ok(Color(srgb(hex)))
    }
}
