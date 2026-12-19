//! Data exchange (P3F.2): importing and exporting neutral CAD files, and mesh files.
//!
//! - **B-rep files** go through the backend: [`crate::Kernel::import_model`] reads STEP or
//!   IGES into bodies with the file's assembly structure ([`ImportedModel`]: each distinct part
//!   once, and its occurrences with their placements and names), and
//!   [`crate::Kernel::export_model`] writes bodies (optionally as an assembly of instances) to
//!   STEP or IGES with product names.
//! - **Mesh files** are written here, from a [`TriMesh`] (the backend's tessellation at the
//!   tolerance asked for): [`write_stl_binary`], [`write_stl_ascii`] and [`write_obj`]. They
//!   need no backend support.
//! - [`mesh_volume`]: the volume a closed triangle mesh encloses (the divergence theorem), to
//!   check a mesh export against the solid.

use std::fmt::Write as _;

use nalgebra::{Point3, Vector3};

use crate::native::tol;
use crate::{BodyId, Motion, TriMesh};

/// Decodes a STEP string's contents (between the quotes, `''` already undoubled): `\\`,
/// `\X2\hhhh…\X0\`, `\X4\hhhhhhhh…\X0\`, `\X\hh` and `\S\c` escapes, `\Px\` page markers
/// dropped.
///
/// Unescaped bytes are read as UTF-8; a byte that is not valid UTF-8 is read as Windows-1252,
/// which some writers emit raw (a Latin-1 `ä` byte would otherwise read as `�`).
pub fn decode_step_string(raw: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0;
    let hex =
        |b: &[u8]| -> Option<u32> { u32::from_str_radix(std::str::from_utf8(b).ok()?, 16).ok() };
    while i < raw.len() {
        if raw[i] == b'\\' {
            let rest = &raw[i..];
            if rest.starts_with(b"\\\\") {
                out.push('\\');
                i += 2;
                continue;
            }
            if rest.starts_with(b"\\X2\\") || rest.starts_with(b"\\X4\\") {
                let w = if rest[2] == b'2' { 4 } else { 8 };
                let mut j = i + 4;
                let mut units: Vec<u16> = Vec::new();
                while j + w <= raw.len() && !raw[j..].starts_with(b"\\X0\\") {
                    match hex(&raw[j..j + w]) {
                        // UTF-16 (with surrogate pairs) for \X2\, code points for \X4\.
                        Some(u) if w == 4 => units.push(u as u16),
                        Some(u) => out.extend(char::from_u32(u)),
                        None => {}
                    }
                    j += w;
                }
                out.push_str(&String::from_utf16_lossy(&units));
                i = (j + 4).min(raw.len());
                continue;
            }
            if rest.starts_with(b"\\X\\") && rest.len() >= 5 {
                if let Some(c) = hex(&rest[3..5]).and_then(char::from_u32) {
                    out.push(c);
                }
                i += 5;
                continue;
            }
            if rest.starts_with(b"\\S\\") && rest.len() >= 4 {
                out.push(char::from(rest[3].wrapping_add(128)));
                i += 4;
                continue;
            }
            if rest.len() >= 4 && rest[1] == b'P' && rest[3] == b'\\' {
                i += 4;
                continue;
            }
        }
        let st = i;
        while i < raw.len() && raw[i] != b'\\' {
            i += 1;
        }
        if st == i {
            out.push('\\');
            i += 1;
        } else {
            for chunk in raw[st..i].utf8_chunks() {
                out.push_str(chunk.valid());
                out.extend(chunk.invalid().iter().map(|&b| windows_1252(b)));
            }
        }
    }
    out
}

/// A Windows-1252 byte as a character (its 0x80–0x9F differ from Latin-1).
fn windows_1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž',
        '\u{8F}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}',
        'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9f => HIGH[usize::from(b - 0x80)],
        _ => char::from(b),
    }
}

/// A neutral B-rep file format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExchangeFormat {
    /// STEP (ISO 10303, AP214).
    Step,
    /// IGES 5.3 (solids as MSBO solids).
    Iges,
    /// OpenCASCADE's BRep text format (what `BRepTools::Write` writes): exact geometry only,
    /// no names, colours or assembly structure.
    Brep,
}

impl ExchangeFormat {
    /// The format's name for the user ("STEP", "IGES").
    pub fn label(self) -> &'static str {
        match self {
            ExchangeFormat::Step => "STEP",
            ExchangeFormat::Iges => "IGES",
            ExchangeFormat::Brep => "BREP",
        }
    }

    /// The format a file name's extension says (`.step`/`.stp`, `.iges`/`.igs`,
    /// `.brep`/`.brp`).
    pub fn of_path(path: &std::path::Path) -> Option<Self> {
        let ext = path.extension()?.to_string_lossy().to_lowercase();
        match ext.as_str() {
            "step" | "stp" => Some(ExchangeFormat::Step),
            "iges" | "igs" => Some(ExchangeFormat::Iges),
            "brep" | "brp" => Some(ExchangeFormat::Brep),
            _ => None,
        }
    }
}

/// A part of an imported file: its body (where the file puts the part's own coordinates) and
/// its product name (empty when the file gives none).
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedPart {
    /// The part's body.
    pub body: BodyId,
    /// The product name.
    pub name: String,
}

/// One use of an imported part: which part, where (the file's coordinates), and the
/// instance's name (empty when the file gives none).
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedOccurrence {
    /// Instance-level surface color overriding the source part.
    pub color: Option<[u8; 4]>,
    /// The index of the part in [`ImportedModel::parts`].
    pub part: usize,
    /// Where the part is placed.
    pub placement: Motion,
    /// The instance's name.
    pub name: String,
}

/// An imported file. A file without assemblies has one occurrence per part, at the identity.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedModel {
    /// The top-level product's name (empty when the file gives none).
    pub name: String,
    /// Each distinct part once.
    pub parts: Vec<ImportedPart>,
    /// Every use of a part.
    pub occurrences: Vec<ImportedOccurrence>,
}

impl ImportedModel {
    /// True when some part is used more than once or away from the identity: the file is an
    /// assembly, not just a list of parts.
    pub fn is_assembly(&self) -> bool {
        let mut seen = vec![0usize; self.parts.len()];
        for o in &self.occurrences {
            if let Some(n) = seen.get_mut(o.part) {
                *n += 1;
            }
            let moved = (o.placement.linear - nalgebra::Matrix3::identity()).norm()
                > tol::ROUNDOFF_FINE
                || o.placement.translation.norm() > tol::ROUNDOFF_FINE;
            if moved {
                return true;
            }
        }
        seen.iter().any(|n| *n > 1)
    }
}

/// An instance to export: which of the exported parts, where, and its name.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportInstance {
    /// The index of the part in the exported parts.
    pub part: usize,
    /// Where the part is placed in the assembly.
    pub placement: Motion,
    /// The instance's name.
    pub name: String,
}

/// The triangles of a mesh as corner positions (skipping triangles with a bad index).
pub fn triangles(mesh: &TriMesh) -> impl Iterator<Item = [Point3<f64>; 3]> + '_ {
    mesh.indices.iter().filter_map(|t| {
        let p = |i: u32| mesh.positions.get(i as usize).copied();
        Some([p(t[0])?, p(t[1])?, p(t[2])?])
    })
}

fn facet_normal(t: &[Point3<f64>; 3]) -> Vector3<f64> {
    let n = (t[1] - t[0]).cross(&(t[2] - t[0]));
    let l = n.norm();
    if l > 0.0 { n / l } else { Vector3::zeros() }
}

/// A binary STL file: an 80-byte header, the triangle count, then per triangle its normal,
/// three corners (f32, little-endian) and a zero attribute word. Lengths as given (mm).
pub fn write_stl_binary(mesh: &TriMesh, header: &str) -> Vec<u8> {
    let tris: Vec<[Point3<f64>; 3]> = triangles(mesh).collect();
    let mut out = Vec::with_capacity(84 + tris.len() * 50);
    let mut h = [b' '; 80];
    for (i, b) in header.bytes().take(80).enumerate() {
        h[i] = b;
    }
    // A binary STL must not start with "solid" (readers would take it for ASCII).
    if h.starts_with(b"solid") {
        h[0] = b'S';
    }
    out.extend_from_slice(&h);
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for t in &tris {
        let n = facet_normal(t);
        for v in [n.x, n.y, n.z] {
            out.extend_from_slice(&(v as f32).to_le_bytes());
        }
        for p in t {
            for v in [p.x, p.y, p.z] {
                out.extend_from_slice(&(v as f32).to_le_bytes());
            }
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

/// An ASCII STL file (`solid <name>` … `endsolid <name>`).
pub fn write_stl_ascii(mesh: &TriMesh, name: &str) -> String {
    let name: String = name
        .chars()
        .map(|c| if c.is_whitespace() { '_' } else { c })
        .collect();
    let mut s = format!("solid {name}\n");
    for t in triangles(mesh) {
        let n = facet_normal(&t);
        let _ = writeln!(s, "  facet normal {:e} {:e} {:e}", n.x, n.y, n.z);
        s.push_str("    outer loop\n");
        for p in &t {
            let _ = writeln!(s, "      vertex {:e} {:e} {:e}", p.x, p.y, p.z);
        }
        s.push_str("    endloop\n  endfacet\n");
    }
    let _ = writeln!(s, "endsolid {name}");
    s
}

/// A Wavefront OBJ file: one object (`o <name>`) per mesh with its vertices (`v`), vertex
/// normals (`vn`) and triangles (`f v//vn`), numbered across the whole file.
pub fn write_obj(meshes: &[(&str, &TriMesh)]) -> String {
    let mut s = String::from("# cadrs OBJ export (millimetres)\n");
    let mut base = 1usize;
    for (name, mesh) in meshes {
        let name: String = name
            .chars()
            .map(|c| if c.is_whitespace() { '_' } else { c })
            .collect();
        let _ = writeln!(s, "o {name}");
        for p in &mesh.positions {
            let _ = writeln!(s, "v {} {} {}", p.x, p.y, p.z);
        }
        let normals = mesh.normals.len() == mesh.positions.len();
        if normals {
            for n in &mesh.normals {
                let _ = writeln!(s, "vn {} {} {}", n.x, n.y, n.z);
            }
        }
        for t in &mesh.indices {
            let [a, b, c] = t.map(|i| i as usize + base);
            if normals {
                let _ = writeln!(s, "f {a}//{a} {b}//{b} {c}//{c}");
            } else {
                let _ = writeln!(s, "f {a} {b} {c}");
            }
        }
        base += mesh.positions.len();
    }
    s
}

/// The volume a closed, outward-oriented triangle mesh encloses: Σ (a · (b × c)) / 6 over its
/// triangles (the divergence theorem; exact for a mesh of flat faces).
pub fn mesh_volume(tris: impl IntoIterator<Item = [Point3<f64>; 3]>) -> f64 {
    tris.into_iter()
        .map(|[a, b, c]| a.coords.dot(&b.coords.cross(&c.coords)))
        .sum::<f64>()
        / 6.0
}

/// The triangles of a binary STL file.
pub fn read_stl_binary(bytes: &[u8]) -> Option<Vec<[Point3<f64>; 3]>> {
    let n = u32::from_le_bytes(bytes.get(80..84)?.try_into().ok()?) as usize;
    // (Capacity only for the records the file can hold: the count is the file's word.)
    let mut out = Vec::with_capacity(n.min(bytes.len().saturating_sub(84) / 50));
    for k in 0..n {
        let rec: &[u8; 50] = bytes.get(84 + k * 50..84 + (k + 1) * 50)?.try_into().ok()?;
        let f = |i: usize| {
            f32::from_le_bytes([rec[i * 4], rec[i * 4 + 1], rec[i * 4 + 2], rec[i * 4 + 3]]) as f64
        };
        let p = |j: usize| Point3::new(f(3 + j * 3), f(4 + j * 3), f(5 + j * 3));
        out.push([p(0), p(1), p(2)]);
    }
    Some(out)
}

/// The triangles of an ASCII STL file.
pub fn read_stl_ascii(text: &str) -> Vec<[Point3<f64>; 3]> {
    let mut out = Vec::new();
    let mut cur = Vec::new();
    for line in text.lines() {
        let mut w = line.split_whitespace();
        if w.next() == Some("vertex") {
            let v: Vec<f64> = w.filter_map(|x| x.parse().ok()).collect();
            if v.len() == 3 {
                cur.push(Point3::new(v[0], v[1], v[2]));
            }
            if cur.len() == 3 {
                out.push([cur[0], cur[1], cur[2]]);
                cur.clear();
            }
        }
    }
    out
}

/// The triangles of an OBJ file (faces with more corners are fanned).
pub fn read_obj(text: &str) -> Vec<[Point3<f64>; 3]> {
    let mut vs = Vec::new();
    let mut out = Vec::new();
    for line in text.lines() {
        let mut w = line.split_whitespace();
        match w.next() {
            Some("v") => {
                let v: Vec<f64> = w.take(3).filter_map(|x| x.parse().ok()).collect();
                if v.len() == 3 {
                    vs.push(Point3::new(v[0], v[1], v[2]));
                }
            }
            Some("f") => {
                let idx: Vec<usize> = w
                    .filter_map(|x| x.split('/').next()?.parse::<usize>().ok())
                    .collect();
                for k in 1..idx.len().saturating_sub(1) {
                    let g = |i: usize| vs.get(i.wrapping_sub(1)).copied();
                    if let (Some(a), Some(b), Some(c)) = (g(idx[0]), g(idx[k]), g(idx[k + 1])) {
                        out.push([a, b, c]);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The elements of an OpenCASCADE BRep text file as OCCT indexes them (`TopExp::MapShapes`: each
/// shape and location once, in the order of first use, depth first), which is how other programs
/// name them: FreeCAD's `Edge12` is `edges[11]`, its `Face3` is `faces[2]`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OcctElements {
    /// Each edge's middle point (a degenerate edge's: its vertex), in the file's coordinates.
    pub edges: Vec<[f64; 3]>,
    /// Each face's edges, as indices into `edges`.
    pub faces: Vec<Vec<usize>>,
    /// What could not be read; the elements read are still in order up to there.
    pub warnings: Vec<String>,
}

/// Reads the OCCT-indexed edges and faces of an OpenCASCADE BRep text file ([`OcctElements`]).
pub fn occt_elements(bytes: &[u8]) -> std::result::Result<OcctElements, String> {
    let r = crate::native::brep_occt::read_ordered(bytes)?;
    Ok(OcctElements {
        edges: r.edge_order.iter().map(|p| [p.x, p.y, p.z]).collect(),
        faces: r.face_edges,
        warnings: r.warnings,
    })
}

/// An edge outside faces in an OpenCASCADE BRep text file ([`occt_free_curves`]), in the
/// file's coordinates.
#[derive(Debug, Clone, PartialEq)]
pub enum FreeCurve {
    /// A segment from the first point to the second.
    Line([f64; 3], [f64; 3]),
    /// A circular arc (or whole circle) about `center` in the plane of the unit vectors `x` and
    /// `y`, from angle `t0` to `t1` (radians, from `x` towards `y`).
    Arc {
        /// Its centre.
        center: [f64; 3],
        /// Where angle 0 points.
        x: [f64; 3],
        /// Where angle 90° points.
        y: [f64; 3],
        /// Its radius.
        radius: f64,
        /// Where it starts (radians).
        t0: f64,
        /// Where it ends (radians).
        t1: f64,
    },
    /// Any other curve, as a B-spline over the edge's range.
    Spline(crate::Bspline3),
}

/// The edges outside faces of an OpenCASCADE BRep text file (a wire's, a compound's loose
/// edges), in the file's order.
pub fn occt_free_curves(bytes: &[u8]) -> std::result::Result<Vec<FreeCurve>, String> {
    use crate::native::curve::Curve;
    let r = crate::native::brep_occt::read_ordered(bytes)?;
    let a3 = |p: nalgebra::Point3<f64>| [p.x, p.y, p.z];
    let v3 = |v: nalgebra::Vector3<f64>| [v.x, v.y, v.z];
    Ok(r.free_edges
        .iter()
        .map(|(c, t0, t1)| match c {
            Curve::Line { .. } => FreeCurve::Line(a3(c.point(*t0)), a3(c.point(*t1))),
            Curve::Circle { c: o, x, y, r } => FreeCurve::Arc {
                center: a3(*o),
                x: v3(*x),
                y: v3(*y),
                radius: *r,
                t0: *t0,
                t1: *t1,
            },
            _ => FreeCurve::Spline(c.to_nurbs(*t0, *t1).to_bspline()),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_scandinavian_letters_in_step_strings() {
        // Each way writers put "Kääntö Å" in a STEP string.
        for raw in [
            &b"K\\X2\\00E400E4\\X0\\nt\\X2\\00F6\\X0\\ \\X2\\00C5\\X0\\"[..],
            b"K\\X\\E4\\X\\E4nt\\X\\F6 \\X\\C5",
            b"K\\S\\d\\S\\dnt\\S\\v \\S\\E",
            "Kääntö Å".as_bytes(),
            b"K\xe4\xe4nt\xf6 \xc5",
        ] {
            assert_eq!(
                decode_step_string(raw),
                "Kääntö Å",
                "{}",
                raw.escape_ascii()
            );
        }
        assert_eq!(decode_step_string(b"\x80 \\\\ a\\b"), "€ \\ a\\b");
    }

    /// A unit cube as 12 outward triangles.
    fn cube() -> TriMesh {
        let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
        let positions = vec![
            p(0., 0., 0.),
            p(1., 0., 0.),
            p(1., 1., 0.),
            p(0., 1., 0.),
            p(0., 0., 1.),
            p(1., 0., 1.),
            p(1., 1., 1.),
            p(0., 1., 1.),
        ];
        let indices = vec![
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        TriMesh {
            normals: vec![Vector3::zeros(); 8],
            positions,
            indices,
            ..TriMesh::default()
        }
    }

    #[test]
    fn mesh_files_round_trip_with_the_volume() {
        let m = cube();
        assert!((mesh_volume(triangles(&m)) - 1.0).abs() < 1e-12);
        let bin = write_stl_binary(&m, "solid cube");
        assert_eq!(bin.len(), 84 + 12 * 50);
        assert_ne!(&bin[..5], b"solid");
        let t = read_stl_binary(&bin).unwrap();
        assert_eq!(t.len(), 12);
        assert!((mesh_volume(t) - 1.0).abs() < 1e-6);
        let ascii = read_stl_ascii(&write_stl_ascii(&m, "the cube"));
        assert_eq!(ascii.len(), 12);
        assert!((mesh_volume(ascii) - 1.0).abs() < 1e-9);
        let obj = read_obj(&write_obj(&[("a", &m), ("b", &m)]));
        assert_eq!(obj.len(), 24);
        assert!((mesh_volume(obj) - 2.0).abs() < 1e-9);
    }
}
