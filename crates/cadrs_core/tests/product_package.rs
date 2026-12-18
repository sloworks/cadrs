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

    let bytes = product_package::pack(&doc, &meta, &store, studio, &[]).unwrap();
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

/// The plate of `samples::with_hole` (60 × 40 with a Ø16 hole) with a "Size" List setting its
/// depth (Thin 10 mm, Thick 20 mm) and a "Marked" Checkbox: four combinations.
#[cfg(feature = "brep")]
#[test]
fn every_combination_is_prebuilt_with_its_model_and_bom() {
    use cadrs_core::configuration::{
        CellValue, ConfigureParameter, EditConfiguration, InputValue, ParamTarget,
    };
    use cadrs_core::samples::gear_cover::DocHistory;
    use cadrs_core::samples::with_hole::{self as wh, HOLE_VOLUME, PLATE};

    let mut doc = Document::new("Plates");
    let el = doc.elements[0].id;
    let mut h = cadrs_core::History::default();
    wh::build_in(&mut DocHistory(&mut doc, &mut h), el).unwrap();
    let mut config = doc.element(el).unwrap().configuration.clone();
    config
        .inputs
        .push(ConfigInput::list("Size", &["Thin", "Thick"]));
    config.inputs.push(ConfigInput::checkbox("Marked", false));
    let size = config.inputs[0].id;
    let edit = |doc: &mut Document, h: &mut cadrs_core::History, c| {
        h.execute(
            doc,
            &EditConfiguration {
                element: el,
                configuration: c,
                label: "Edit configuration".into(),
            },
        )
        .unwrap();
    };
    edit(&mut doc, &mut h, config);
    h.execute(
        &mut doc,
        &ConfigureParameter {
            element: el,
            input: size,
            target: ParamTarget::Field {
                feature: PLATE,
                label: "Depth".into(),
                occurrence: 0,
            },
            name: None,
        },
    )
    .unwrap();
    let mut config = doc.element(el).unwrap().configuration.clone();
    config.input_mut(size).unwrap().params[0].values[1] = CellValue::Expr("20 mm".into());
    edit(&mut doc, &mut h, config);

    let combos = product_package::combinations(&doc.element(el).unwrap().configuration).unwrap();
    assert_eq!(combos.len(), 4);
    let mut r = cadrs_core::rebuild::Rebuilder::new();
    let built =
        product_package::prebuild(&mut r, doc.element(el).unwrap(), &doc.units, &combos).unwrap();
    let area = 60.0 * 40.0;
    let volumes: Vec<f64> = built
        .iter()
        .map(|b| b.combination.bom.iter().filter_map(|row| row.volume).sum())
        .collect();
    for (v, want) in volumes.iter().zip([10.0, 10.0, 20.0, 20.0]) {
        assert!(
            (v - (area * want - HOLE_VOLUME)).abs() < 1e-3,
            "{volumes:?}"
        );
    }
    assert!(cadrs_core::glb::read(&built[0].glb).is_ok());
    let thick = &built[2].combination;
    let InputValue::Row(row) = combos[2].get(size).unwrap().clone() else {
        panic!()
    };
    assert_eq!(thick.values[&size.to_string()], row.to_string());

    let temp = tempfile::tempdir().unwrap();
    let store = Store::new(temp.path().join("store"));
    let meta = DocumentMeta::new("author", 100);
    store.create(&doc, &meta).unwrap();
    let bytes = product_package::pack(&doc, &meta, &store, el, &built).unwrap();
    let package = product_package::unpack(&bytes).unwrap();
    assert_eq!(package.manifest.combinations.len(), 4);
    assert_eq!(package.models.len(), 4);
    assert_eq!(
        package.manifest.combinations[3].model,
        "combinations/c004.glb"
    );
}
