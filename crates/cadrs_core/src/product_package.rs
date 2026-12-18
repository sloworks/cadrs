//! **Product packages** (`.cadrs-product`): a configured Part Studio published for a CPQ
//! (configure, price, quote) tool, which reads it without CADrs.
//!
//! A ZIP of:
//! - `product.json` ([`Manifest`]): the product's inputs as the customer picks them, with their
//!   defaults, units and [`Limits`], and its [`rules`](Manifest::rules).
//! - `model.cadrs`: the whole document as [`crate::native::pack`] writes it.
//! - `preview.png`: the document's thumbnail, when it has one.
//! - `combinations/<key>.glb`: each pre-built combination's model ([`prebuild`]), listed with its
//!   bill of materials in [`Manifest::combinations`].
//!
//! JSON rather than RON: the readers are PHP and TypeScript. `docs/product-package.md` is the
//! format's reference for them.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::configuration::{
    ConfigInput, ConfigValues, Configuration, InputKind, InputValue, ValueKind,
};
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
    /// The pre-built combinations; empty when there were too many ([`MAX_COMBINATIONS`]).
    #[serde(default)]
    pub combinations: Vec<Combination>,
}

/// One combination built ahead of time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Combination {
    /// "c001", "c002", …: its model is `combinations/<key>.glb`.
    pub key: String,
    /// Every input's value by input id: an option's id, `true`/`false`, or a number.
    pub values: BTreeMap<String, serde_json::Value>,
    /// The model's entry in the package.
    pub model: String,
    pub bom: Vec<BomRow>,
}

/// A solid part of a combination.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BomRow {
    pub name: String,
    #[serde(default)]
    pub part_number: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub material: Option<String>,
    /// mm³.
    #[serde(default)]
    pub volume: Option<f64>,
    /// kg; `None` without a material.
    #[serde(default)]
    pub mass: Option<f64>,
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
        combinations: Vec::new(),
    })
}

/// Most combinations [`combinations`] pre-builds.
pub const MAX_COMBINATIONS: usize = 200;

/// Every combination of the inputs: each List row, both Checkbox states, and a Value's allowed
/// values, or its default alone when it has none (why not: more than [`MAX_COMBINATIONS`]).
pub fn combinations(config: &Configuration) -> Result<Vec<ConfigValues>, String> {
    let choices: Vec<(&ConfigInput, Vec<InputValue>)> = config
        .inputs
        .iter()
        .map(|i| {
            let values = match &i.kind {
                InputKind::List { rows, .. } => {
                    rows.iter().map(|r| InputValue::Row(r.id)).collect()
                }
                InputKind::Checkbox { .. } => {
                    vec![InputValue::Checked(false), InputValue::Checked(true)]
                }
                InputKind::Value { default, .. } => {
                    let allowed = limits(i).allowed;
                    if allowed.is_empty() {
                        vec![InputValue::Number(*default)]
                    } else {
                        allowed.into_iter().map(InputValue::Number).collect()
                    }
                }
            };
            (i, values)
        })
        .filter(|(_, v)| !v.is_empty())
        .collect();
    let count = choices
        .iter()
        .try_fold(1usize, |n, (_, v)| n.checked_mul(v.len()))
        .unwrap_or(usize::MAX);
    if count > MAX_COMBINATIONS {
        return Err(format!(
            "{count} combinations, more than the {MAX_COMBINATIONS} that can be pre-built"
        ));
    }
    let mut out = vec![ConfigValues::default()];
    for (input, values) in choices {
        out = out
            .iter()
            .flat_map(|base| {
                values.iter().map(move |v| {
                    let mut c = base.clone();
                    c.set(input.id, v.clone());
                    c
                })
            })
            .collect();
    }
    Ok(out)
}

/// A combination built: its entry in the manifest and its model.
#[derive(Debug, Clone)]
pub struct Prebuilt {
    pub combination: Combination,
    pub glb: Vec<u8>,
}

/// Builds `studio` in each of `combinations` with the rebuild session `r`: a GLB of its solid
/// parts and their bill of materials (why not: a combination that fails to build).
pub fn prebuild(
    r: &mut crate::rebuild::Rebuilder,
    studio: &Element,
    units: &cadrs_sketch::units::Units,
    combinations: &[ConfigValues],
) -> Result<Vec<Prebuilt>, String> {
    use crate::rebuild::exchange::{ExportItem, ExportRequest, ModelFormat};
    let mut out = Vec::new();
    for (n, values) in combinations.iter().enumerate() {
        let key = format!("c{:03}", n + 1);
        let el = crate::configuration::generate(studio, values, studio.id, units);
        let features = Arc::new(el.active_features());
        let build = r.rebuild(&features);
        if let Some((_, why)) = build.errors.first() {
            return Err(format!("{}: {why}", describe(studio, values)));
        }
        let props = el.part_props();
        let parts: Vec<&crate::Part> = build
            .parts
            .iter()
            .filter(|p| {
                p.kind == crate::PartKind::Solid && !crate::publish::out_of_bom(&build, p.id)
            })
            .collect();
        let items = parts
            .iter()
            .map(|p| {
                let name = crate::parts::display_name(p, props).to_string();
                ExportItem {
                    features: features.clone(),
                    part: p.id,
                    name: name.clone(),
                    pose: None,
                    source: (el.id, p.id),
                    source_name: name,
                    color: Some(crate::appearance::part_appearance(p, props)),
                }
            })
            .collect();
        let glb = r
            .export_files(&ExportRequest::new(ModelFormat::Glb, &key, items))?
            .into_iter()
            .next()
            .map(|f| f.bytes)
            .unwrap_or_default();
        let bom = parts
            .iter()
            .map(|p| {
                let own = crate::parts::effective_props(p, props);
                let material = own.as_ref().and_then(|o| o.material.clone()).or_else(|| {
                    let src = p.source?;
                    props.iter().find(|q| q.part == src)?.material.clone()
                });
                let text = |key| {
                    own.as_ref()
                        .and_then(|o| o.properties.text(key))
                        .map(str::to_string)
                };
                let volume = p.mass.map(|m| m.volume);
                BomRow {
                    name: crate::parts::display_name(p, props).to_string(),
                    part_number: text(crate::properties::PropertyKey::PartNumber),
                    description: text(crate::properties::PropertyKey::Description),
                    mass: volume
                        .zip(material.as_ref())
                        .map(|(v, m)| v * m.density_kg_mm3()),
                    material: material.map(|m| m.name),
                    volume,
                }
            })
            .collect();
        out.push(Prebuilt {
            combination: Combination {
                values: json_values(studio, values),
                model: format!("combinations/{key}.glb"),
                key,
                bom,
            },
            glb,
        });
    }
    Ok(out)
}

/// [`prebuild`] on the rebuild worker, for every combination of `studio` of `doc`.
pub fn prebuild_job(
    doc: &Document,
    studio: ElementId,
) -> Result<crate::rebuild::PendingJob<Result<Vec<Prebuilt>, String>>, String> {
    let el = doc
        .element(studio)
        .ok_or_else(|| "The Part Studio is not in the document".to_string())?
        .clone();
    let combos = combinations(&el.configuration)?;
    let units = doc.units.clone();
    Ok(crate::rebuild::run_on_worker(move |r| {
        prebuild(r, &el, &units, &combos)
    }))
}

/// "Top Oak, Shelf on, Length 1200": a combination for a message.
fn describe(studio: &Element, values: &ConfigValues) -> String {
    let config = &studio.configuration;
    config
        .inputs
        .iter()
        .map(|i| match i.resolve_value(values.get(i.id)) {
            crate::configuration::Resolved::Row(r) => {
                format!(
                    "{} {}",
                    i.name,
                    i.row_names().get(r).cloned().unwrap_or_default()
                )
            }
            crate::configuration::Resolved::Checked(c) => {
                format!("{} {}", i.name, if c { "on" } else { "off" })
            }
            crate::configuration::Resolved::Number(x) => format!("{} {x}", i.name),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn json_values(studio: &Element, values: &ConfigValues) -> BTreeMap<String, serde_json::Value> {
    studio
        .configuration
        .inputs
        .iter()
        .map(|i| {
            let v = match i.resolve_value(values.get(i.id)) {
                crate::configuration::Resolved::Row(r) => match &i.kind {
                    InputKind::List { rows, .. } => rows
                        .get(r)
                        .map(|r| serde_json::Value::from(r.id.to_string()))
                        .unwrap_or_default(),
                    _ => serde_json::Value::Null,
                },
                crate::configuration::Resolved::Checked(c) => c.into(),
                crate::configuration::Resolved::Number(x) => x.into(),
            };
            (i.id.to_string(), v)
        })
        .collect()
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
    prebuilt: &[Prebuilt],
) -> Result<Vec<u8>, String> {
    let mut manifest = manifest(doc, studio)?;
    manifest.combinations = prebuilt.iter().map(|p| p.combination.clone()).collect();
    let model = crate::native::pack(doc, meta, store, true)?;
    let preview = match cadrs_fs::read(store.thumbnail_path(doc.id)) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.to_string()),
    };
    let entries = vec![
        (
            "product.json",
            serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
        ),
        ("model.cadrs", model),
    ];
    let mut entries: Vec<(String, Vec<u8>)> = entries
        .into_iter()
        .map(|(n, b)| (n.to_string(), b))
        .collect();
    entries.extend(preview.map(|p| ("preview.png".to_string(), p)));
    entries.extend(
        prebuilt
            .iter()
            .map(|p| (p.combination.model.clone(), p.glb.clone())),
    );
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
    /// Each pre-built combination's GLB, in [`Manifest::combinations`]' order.
    pub models: Vec<Vec<u8>>,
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
    let models = manifest
        .combinations
        .iter()
        .map(|c| read(&c.model)?.ok_or_else(|| format!("Product package has no {}", c.model)))
        .collect::<Result<_, _>>()?;
    Ok(Package {
        preview: read("preview.png")?,
        manifest,
        model,
        models,
    })
}
