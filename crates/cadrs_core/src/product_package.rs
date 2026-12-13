//! **Product packages** (`.cadrs-product`): a configured Part Studio published for a CPQ
//! (configure, price, quote) tool, which reads it without CADrs.
//!
//! A ZIP of:
//! - `product.json` ([`Manifest`]): the product's inputs as the customer picks them, with their
//!   defaults, units and [`Limits`], and its [`rules`](Manifest::rules).
//! - `model.cadrs`: the whole document as [`crate::native::pack`] writes it.
//! - `preview.png`: the document's thumbnail, when it has one.
//!
//! JSON rather than RON: the readers are PHP and TypeScript. `docs/product-package.md` is the
//! format's reference for them.

use std::io::{Read, Write};

use serde::{Deserialize, Serialize};

use crate::configuration::{ConfigInput, InputKind, ValueKind};
use crate::document::{Document, Element};
use crate::ids::ElementId;
use crate::{DocumentMeta, Store};

/// [`Manifest::format`].
pub const FORMAT: &str = "cadrs-product";
/// [`Manifest::version`]: raised when a reader of the last one would misread the new one.
pub const VERSION: u32 = 1;
/// The file extension, without the dot.
pub const EXTENSION: &str = "cadrs-product";

const MAX_BYTES: u64 = 512 * 1024 * 1024;

/// `product.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    /// Always [`FORMAT`].
    pub format: String,
    /// [`VERSION`] when written.
    pub version: u32,
    /// The product's name: its Part Studio's.
    pub name: String,
    /// The CADrs that wrote it ("CADrs 0.1.0").
    pub generator: String,
    pub document: Named,
    /// The configured Part Studio in `model.cadrs` that builds the product.
    pub studio: Named,
    /// The inputs in the Configuration panel's order.
    pub inputs: Vec<Input>,
    /// Rules between inputs; always empty in version 1 (netrondev/cadrs#850 adds them).
    #[serde(default)]
    pub rules: Vec<serde_json::Value>,
}

/// An id and the name shown for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

/// One input the customer sets. `id` is the configuration input's, stable across republishing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Input {
    pub id: String,
    pub name: String,
    #[serde(flatten)]
    pub kind: Kind,
}

/// What kind of input, and its default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    /// One of named options; `default` is an option's id.
    List {
        options: Vec<Named>,
        default: String,
    },
    /// On or off.
    Checkbox { default: bool },
    /// A number in `unit` ("mm", "deg" or "" for a plain number).
    Value {
        unit: String,
        default: f64,
        #[serde(default)]
        limits: Limits,
    },
}

/// What a Value input may be; empty fields mean no limit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    /// When not empty, the only values accepted.
    #[serde(default)]
    pub allowed: Vec<f64>,
}

/// The limits `input` declares: none until value limits exist (netrondev/cadrs#850), which
/// change only this function.
pub fn limits(_input: &ConfigInput) -> Limits {
    Limits::default()
}

/// The document's Part Studios that have a configuration, which [`pack`] can publish.
pub fn studios(doc: &Document) -> Vec<&Element> {
    doc.elements
        .iter()
        .filter(|e| e.configuration().is_some())
        .collect()
}

/// The manifest for `studio` of `doc` (why not: no such studio, or one without a configuration).
pub fn manifest(doc: &Document, studio: ElementId) -> Result<Manifest, String> {
    let element = doc
        .element(studio)
        .ok_or_else(|| "The Part Studio is not in the document".to_string())?;
    let configuration = element
        .configuration()
        .ok_or_else(|| format!("{} has no configuration to publish", element.name))?;
    Ok(Manifest {
        format: FORMAT.into(),
        version: VERSION,
        name: element.name.clone(),
        generator: format!("CADrs {}", env!("CARGO_PKG_VERSION")),
        document: Named {
            id: doc.id.to_string(),
            name: doc.name.clone(),
        },
        studio: Named {
            id: element.id.to_string(),
            name: element.name.clone(),
        },
        inputs: configuration.inputs.iter().map(input).collect(),
        rules: Vec::new(),
    })
}

fn input(i: &ConfigInput) -> Input {
    let kind = match &i.kind {
        InputKind::List { rows, default } => Kind::List {
            options: rows
                .iter()
                .map(|r| Named {
                    id: r.id.to_string(),
                    name: r.name.clone(),
                })
                .collect(),
            default: rows
                .get(*default)
                .or(rows.first())
                .map(|r| r.id.to_string())
                .unwrap_or_default(),
        },
        InputKind::Checkbox { default } => Kind::Checkbox { default: *default },
        InputKind::Value { kind, default } => Kind::Value {
            unit: match kind {
                ValueKind::Length => "mm",
                ValueKind::Angle => "deg",
                ValueKind::Number => "",
            }
            .into(),
            default: *default,
            limits: limits(i),
        },
    };
    Input {
        id: i.id.to_string(),
        name: i.name.clone(),
        kind,
    }
}

/// The bytes of a `.cadrs-product` file publishing `studio` of `doc`.
pub fn pack(
    doc: &Document,
    meta: &DocumentMeta,
    store: &Store,
    studio: ElementId,
) -> Result<Vec<u8>, String> {
    let manifest = manifest(doc, studio)?;
    let model = crate::native::pack(doc, meta, store, true)?;
    let preview = match cadrs_fs::read(store.thumbnail_path(doc.id)) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.to_string()),
    };
    let mut entries = vec![
        (
            "product.json",
            serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
        ),
        ("model.cadrs", model),
    ];
    entries.extend(preview.map(|p| ("preview.png", p)));
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        // `model.cadrs` is a ZIP already: deflating it again gains nothing.
        let method = if name == "model.cadrs" {
            zip::CompressionMethod::Stored
        } else {
            zip::CompressionMethod::Deflated
        };
        zip.start_file(
            name,
            zip::write::SimpleFileOptions::default().compression_method(method),
        )
        .map_err(|e| e.to_string())?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

/// A `.cadrs-product` file read back.
pub struct Package {
    pub manifest: Manifest,
    /// `model.cadrs`, for [`crate::native::unpack`].
    pub model: Vec<u8>,
    pub preview: Option<Vec<u8>>,
}

/// Reads the bytes of a `.cadrs-product` file ([`pack`]).
pub fn unpack(bytes: &[u8]) -> Result<Package, String> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Product package exceeds size limit".into());
    }
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut read = |name: &str| -> Result<Option<Vec<u8>>, String> {
        let mut entry = match zip.by_name(name) {
            Ok(entry) => entry,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        if entry.size() > MAX_BYTES {
            return Err("Product package exceeds size limit".into());
        }
        let mut out = Vec::new();
        entry
            .by_ref()
            .take(MAX_BYTES)
            .read_to_end(&mut out)
            .map_err(|e| e.to_string())?;
        Ok(Some(out))
    };
    let manifest: Manifest = serde_json::from_slice(
        &read("product.json")?.ok_or("Not a product package: no product.json")?,
    )
    .map_err(|e| e.to_string())?;
    if manifest.format != FORMAT {
        return Err(format!("Not a product package: format {}", manifest.format));
    }
    if manifest.version > VERSION {
        return Err(format!(
            "Product package version {} is newer than this CADrs reads ({VERSION})",
            manifest.version
        ));
    }
    let model = read("model.cadrs")?.ok_or("Product package has no model.cadrs")?;
    Ok(Package {
        manifest,
        model,
        preview: read("preview.png")?,
    })
}
