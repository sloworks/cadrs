use cadrs_core::configuration::{ConfigInput, ValueKind};
use cadrs_core::product_package::{self, Kind};
use cadrs_core::{Document, DocumentMeta, Store, native};

#[test]
fn package_lists_inputs_and_carries_the_model() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::new(temp.path().join("store"));
    let mut doc = Document::new("Tables");
    let studio = doc.elements[0].id;
    assert!(product_package::manifest(&doc, studio).is_err());
    let top = ConfigInput::list("Top", &["Oak", "Birch"]);
    let rows = top.row_names();
    let config = doc.elements[0].configuration_mut().unwrap();
    config.inputs.push(top);
    config
        .inputs
        .push(ConfigInput::value("Length", ValueKind::Length, 1200.0));
    config.inputs.push(ConfigInput::checkbox("Shelf", true));
    let meta = DocumentMeta::new("author", 100);
    store.create(&doc, &meta).unwrap();
    assert_eq!(product_package::studios(&doc).len(), 1);

    let bytes = product_package::pack(&doc, &meta, &store, studio).unwrap();
    let package = product_package::unpack(&bytes).unwrap();
    let m = &package.manifest;
    assert_eq!((m.format.as_str(), m.version), ("cadrs-product", 1));
    assert_eq!(m.studio.id, studio.to_string());
    assert_eq!(m.inputs.len(), 3);
    match &m.inputs[0].kind {
        Kind::List { options, default } => {
            let names: Vec<_> = options.iter().map(|o| o.name.clone()).collect();
            assert_eq!(names, rows);
            assert_eq!(*default, options[0].id);
        }
        k => panic!("{k:?}"),
    }
    match &m.inputs[1].kind {
        Kind::Value {
            unit,
            default,
            limits,
        } => {
            assert_eq!((unit.as_str(), *default), ("mm", 1200.0));
            assert_eq!(*limits, Default::default());
        }
        k => panic!("{k:?}"),
    }
    assert_eq!(m.inputs[2].kind, Kind::Checkbox { default: true });
    assert!(package.preview.is_some());
    let model = native::unpack(&package.model).unwrap();
    assert_eq!(model.file.document.id, doc.id);

    // The JSON a PHP or TypeScript reader sees.
    let json: serde_json::Value =
        serde_json::from_slice(&serde_json::to_vec(&package.manifest).unwrap()).unwrap();
    assert_eq!(json["inputs"][1]["type"], "value");
    assert_eq!(json["inputs"][1]["limits"]["min"], serde_json::Value::Null);
    assert_eq!(json["inputs"][0]["options"][1]["name"], "Birch");
    assert_eq!(json["rules"], serde_json::json!([]));
}

#[test]
fn newer_or_foreign_packages_are_refused() {
    assert!(product_package::unpack(b"not a zip").is_err());
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("product.json", zip::write::SimpleFileOptions::default())
        .unwrap();
    std::io::Write::write_all(
        &mut zip,
        br#"{"format":"cadrs-product","version":99,"name":"","generator":"","document":{"id":"","name":""},"studio":{"id":"","name":""},"inputs":[]}"#,
    )
    .unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    let err = product_package::unpack(&bytes).err().unwrap();
    assert!(err.contains("newer"), "{err}");
}
