//! Metadata files (`.ymap`, `.ytyp`, `.ymt`, `.ymf`, `.cut`, `.pso`, …) as XML.
//!
//! The same extension can hold different encodings: RSC meta resources, PSO
//! (`PSIN`), or plain XML text. All are shown as XML, like CodeWalker exports them.

use std::path::Path;
use std::sync::Arc;

use anyhow::{Result, bail};
use rage_crypto::GtaVKeys;
use rage_resource::Resource;
use rage_rpf::vfs::Node;

/// Extensions of files that hold metadata.
pub const EXTENSIONS: &[&str] = &[
    "ymap", "ytyp", "ymt", "ymf", "cut", "pso", "psin", "rbf0", "#mt", "#map", "#typ", "#ldb", "#ldbmt", "#as", "#cov",
    "#kit", "#fc", "#lfc",
];

pub fn is_metadata(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.rsplit_once('.').is_some_and(|(_, ext)| EXTENSIONS.contains(&ext))
}

/// How a metadata file is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// RSC resource with embedded structure descriptions (resource version 2).
    Meta,
    /// Big-endian PSO sections (`PSIN`, `PMAP`, `PSCH`, …).
    Pso,
    /// Binary XML (`RBF0`).
    Rbf,
    /// Already XML text.
    Text,
}

impl Encoding {
    pub fn name(self) -> &'static str {
        match self {
            Self::Meta => "RSC meta",
            Self::Pso => "PSO",
            Self::Rbf => "RBF",
            Self::Text => "XML text",
        }
    }
}

/// A metadata file converted to XML.
#[derive(Debug, Clone)]
pub struct Xml {
    pub text: String,
    pub encoding: Encoding,
    /// The root structure, e.g. `CMapData`.
    pub root: Option<String>,
    /// Parts that could not be read (also marked with `<error>` in the text).
    pub errors: Vec<String>,
}

/// Converts the bytes of a metadata file (as stored in the archive: RSC7, PSO or text).
pub fn from_bytes(data: &[u8]) -> Result<Xml> {
    from_bytes_for(data, false)
}

/// Like [`from_bytes`] for a file from Red Dead Redemption 2 (its PSO pointers differ).
pub fn from_bytes_rdr2(data: &[u8]) -> Result<Xml> {
    from_bytes_for(data, true)
}

fn from_bytes_for(data: &[u8], rdr2: bool) -> Result<Xml> {
    if data.starts_with(b"RSC7") {
        let res = Resource::from_rsc7(data)?;
        if !rage_formats::meta::is_meta(res.version) {
            bail!("resource version {} is not a meta file", res.version);
        }
        return from_resource(&res);
    }
    if rage_formats::psin::is_psin(data) {
        let psin = rage_formats::psin::parse(data)?;
        let (text, errors) = psin.to_xml();
        return Ok(Xml { text, encoding: Encoding::Pso, root: Some(psin.root_type()), errors });
    }
    if rage_formats::pso::is_pso(data) {
        let pso = if rdr2 { rage_formats::pso::parse_rdr2(data)? } else { rage_formats::pso::parse(data)? };
        let (text, errors) = pso.to_xml();
        return Ok(Xml { text, encoding: Encoding::Pso, root: pso.root_type(), errors });
    }
    if rage_formats::rbf::is_rbf(data) {
        let (text, errors, root) = rage_formats::rbf::to_xml(data)?;
        return Ok(Xml { text, encoding: Encoding::Rbf, root: Some(root), errors });
    }
    let start = data.iter().position(|b| !b.is_ascii_whitespace() && *b != 0xEF && *b != 0xBB && *b != 0xBF);
    if start.is_some_and(|s| data[s] == b'<') {
        let text = String::from_utf8_lossy(data).into_owned();
        return Ok(Xml { text, encoding: Encoding::Text, root: None, errors: Vec::new() });
    }
    bail!("unknown metadata encoding")
}

/// Converts a meta resource (already decompressed).
pub fn from_resource(res: &Resource) -> Result<Xml> {
    let meta = rage_formats::meta::parse(res)?;
    let (text, errors) = meta.to_xml();
    Ok(Xml { text, encoding: Encoding::Meta, root: meta.root_type(), errors })
}

/// Converts a metadata file in an RDR2 archive (resource or PSO/RBF) to XML.
pub fn from_rpf8(rpf: &rage_rpf::Rpf8, i: usize) -> Result<Xml> {
    let entry = rpf.entries().and_then(|e| e.get(i)).ok_or_else(|| anyhow::anyhow!("archive table not readable"))?;
    if entry.is_resource {
        let res = rpf.read_resource(entry)?;
        if !rage_formats::meta::is_meta(res.version) {
            bail!("resource version {} is not a meta file", res.version);
        }
        return from_resource(&res);
    }
    from_bytes_rdr2(&rpf.read(entry)?)
}

/// Converts a metadata file in a GTA VI archive (resource or PSO) to XML.
pub fn from_rpf9(rpf: &rage_rpf::Rpf9, i: usize) -> Result<Xml> {
    match crate::rpf9::resource(rpf, i) {
        Ok((system, graphics)) if rage_formats::meta::is_gta6(&system) => {
            from_resource(&Resource { version: rage_formats::meta::VERSION_RDR2, system, graphics })
        }
        _ => from_bytes(&rpf.read_at(i)?),
    }
}

/// Reads a metadata file (mods included) and converts it to XML.
pub fn load(game_dir: &Path, keys: Option<Arc<GtaVKeys>>, vpath: &str) -> Result<Xml> {
    let (node, _) = rage_mods::resolve(game_dir, vpath, keys)?;
    let data = match node {
        Node::ArchiveFile(rpf, id) => rpf.read(id)?,
        Node::PlainFile(p) => std::fs::read(p)?,
        Node::Rpf8File(rpf, i) => return from_rpf8(&rpf, i),
        Node::Rpf9File(rpf, i) => return from_rpf9(&rpf, i),
        _ => bail!("{vpath} is not a file"),
    };
    from_bytes(&data)
}

#[cfg(test)]
mod tests {
    use rage_formats::texture::{Dimension, Format, Texture};
    use rage_formats::ytd::{Layout, Stored, TextureDictionary};

    use super::*;

    fn ytd_file() -> Vec<u8> {
        let mut texture = Texture {
            name: "t".into(),
            width: 4,
            height: 4,
            depth: 1,
            levels: 1,
            format: Format::B8G8R8A8_UNORM,
            dimension: Dimension::Texture2D,
            usage: 20,
            data: Vec::new(),
        };
        texture.data = vec![0; texture.expected_size().unwrap()];
        let mut root = vec![0u8; 64];
        root[8] = 1;
        let dict = TextureDictionary {
            stored: vec![Stored { template: vec![0; Layout::Legacy.texture_size()], data_ptr: 0 }],
            textures: vec![texture],
            errors: Vec::new(),
            layout: Layout::Legacy,
            version: 13,
            root,
        };
        rage_formats::ytd_write::rebuild(&dict).unwrap()
    }

    #[test]
    fn metadata_files_are_recognised_by_extension_in_any_case() {
        for name in ["a.ymap", "A.YTYP", "x/y.ymt", "c.cut", "d.pso", "e.#mt", "f.#typ", "g.rbf0"] {
            assert!(is_metadata(name), "{name}");
        }
        for name in ["a.ydr", "ymap", "a.ymap.bak", ""] {
            assert!(!is_metadata(name), "{name}");
        }
    }

    #[test]
    fn encodings_have_readable_names() {
        let all = [Encoding::Meta, Encoding::Pso, Encoding::Rbf, Encoding::Text];
        assert_eq!(all.map(Encoding::name), ["RSC meta", "PSO", "RBF", "XML text"]);
    }

    #[test]
    fn xml_text_is_passed_through() {
        let xml = from_bytes(b"<CMapData><entities /></CMapData>").unwrap();
        assert_eq!(xml.encoding, Encoding::Text);
        assert_eq!(xml.text, "<CMapData><entities /></CMapData>");
        assert_eq!(xml.root, None);
        assert!(xml.errors.is_empty());
    }

    #[test]
    fn xml_text_may_start_with_a_byte_order_mark_and_white_space() {
        let xml = from_bytes(b"\xEF\xBB\xBF \r\n\t<a/>").unwrap();
        assert_eq!(xml.encoding, Encoding::Text);
        assert!(xml.text.ends_with("<a/>"));
    }

    #[test]
    fn binary_xml_is_converted_with_its_root_name() {
        let mut d = b"RBF0".to_vec();
        d.extend([0, 0, 4, 0, b'r', b'o', b'o', b't', 0, 0, 0, 0, 1, 0]);
        d.extend([1, 0x60, 1, 0, b'a', 1, 0, b'x']);
        d.extend([0xFF, 0xFF]);
        let xml = from_bytes(&d).unwrap();
        assert_eq!((xml.encoding, xml.root.as_deref()), (Encoding::Rbf, Some("root")));
        assert!(xml.text.contains("<root a=\"x\" />"), "{}", xml.text);
        assert!(xml.errors.is_empty());
    }

    #[test]
    fn unknown_content_is_not_metadata() {
        for data in [&b""[..], b"   ", b"\x00\x01\x02", b"plain text", b"PSIN"] {
            assert!(from_bytes(data).is_err(), "{data:?}");
        }
        assert_eq!(from_bytes(b"hello").unwrap_err().to_string(), "unknown metadata encoding");
    }

    #[test]
    fn a_damaged_binary_xml_file_is_an_error() {
        assert!(from_bytes(b"RBF0\x00").is_err());
    }

    #[test]
    fn a_resource_that_is_not_a_meta_file_is_named_by_its_version() {
        let e = from_bytes(&ytd_file()).unwrap_err();
        assert_eq!(e.to_string(), "resource version 13 is not a meta file");
        assert!(from_bytes(b"RSC7short").is_err());
    }

    #[test]
    fn rdr2_files_are_read_like_the_others_when_they_are_text() {
        let xml = from_bytes_rdr2(b"<x/>").unwrap();
        assert_eq!((xml.encoding, xml.text.as_str()), (Encoding::Text, "<x/>"));
        assert!(from_bytes_rdr2(b"nothing").is_err());
    }
}
