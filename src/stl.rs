use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{bail, Context, Result};

use crate::math::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct Triangle {
    pub normal: Vec3,
    pub vertices: [Vec3; 3],
}

#[derive(Clone, Debug)]
pub struct Mesh {
    pub name: String,
    pub source: Option<PathBuf>,
    pub triangles: Vec<Triangle>,
}

impl Mesh {
    pub fn from_path(path: &Path) -> Result<Self> {
        let bytes = fs::read(path)
            .with_context(|| format!("failed to read STL file {}", path.display()))?;
        let mut mesh = from_bytes(
            &bytes,
            path.file_stem().and_then(|s| s.to_str()).unwrap_or("model"),
        )?;
        mesh.source = Some(path.to_path_buf());
        Ok(mesh)
    }

    pub fn normalized(&self) -> Self {
        let mut min = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
        let mut max = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);

        for tri in &self.triangles {
            for vertex in tri.vertices {
                min = min.min(vertex);
                max = max.max(vertex);
            }
        }

        let center = (min + max) * 0.5;
        let extent = max - min;
        let max_extent = extent.max_component();
        let scale = if max_extent <= f32::EPSILON {
            1.0
        } else {
            2.0 / max_extent
        };

        let triangles = self
            .triangles
            .iter()
            .map(|tri| {
                let vertices = tri.vertices.map(|v| (v - center) * scale);
                let normal = compute_normal(vertices, tri.normal);
                Triangle { normal, vertices }
            })
            .collect();

        Self {
            name: self.name.clone(),
            source: self.source.clone(),
            triangles,
        }
    }

    pub fn demo_mesh() -> Self {
        let vertices = [
            Vec3::new(-0.9, -0.6, -0.6),
            Vec3::new(0.8, -0.6, -0.6),
            Vec3::new(0.8, 0.6, -0.6),
            Vec3::new(-0.9, 0.6, -0.6),
            Vec3::new(-0.6, -0.4, 0.8),
            Vec3::new(1.0, -0.4, 0.6),
            Vec3::new(0.7, 0.7, 0.8),
            Vec3::new(-0.7, 0.8, 0.7),
        ];

        let faces = [
            (0, 1, 2),
            (0, 2, 3),
            (4, 6, 5),
            (4, 7, 6),
            (0, 4, 5),
            (0, 5, 1),
            (1, 5, 6),
            (1, 6, 2),
            (2, 6, 7),
            (2, 7, 3),
            (3, 7, 4),
            (3, 4, 0),
        ];

        let triangles = faces
            .into_iter()
            .map(|(a, b, c)| {
                let tri_vertices = [vertices[a], vertices[b], vertices[c]];
                Triangle {
                    normal: compute_normal(tri_vertices, Vec3::ZERO),
                    vertices: tri_vertices,
                }
            })
            .collect();

        Self {
            name: "demo hull".to_string(),
            source: None,
            triangles,
        }
    }
}

pub fn from_bytes(bytes: &[u8], fallback_name: &str) -> Result<Mesh> {
    if let Some(mesh) = try_parse_binary(bytes, fallback_name)? {
        return Ok(mesh);
    }

    parse_ascii(bytes, fallback_name)
}

fn try_parse_binary(bytes: &[u8], fallback_name: &str) -> Result<Option<Mesh>> {
    if bytes.len() < 84 {
        return Ok(None);
    }

    let tri_count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    let expected_len = 84 + tri_count.saturating_mul(50);
    if expected_len != bytes.len() {
        return Ok(None);
    }

    let header = bytes[..80]
        .iter()
        .map(|b| {
            if b.is_ascii_graphic() || *b == b' ' {
                *b as char
            } else {
                ' '
            }
        })
        .collect::<String>()
        .trim()
        .to_string();
    let name = if header.is_empty() {
        fallback_name.to_string()
    } else {
        header
    };

    let mut triangles = Vec::with_capacity(tri_count);
    let mut offset = 84;
    while offset + 50 <= bytes.len() {
        let normal = read_vec3(&bytes[offset..offset + 12]);
        let v0 = read_vec3(&bytes[offset + 12..offset + 24]);
        let v1 = read_vec3(&bytes[offset + 24..offset + 36]);
        let v2 = read_vec3(&bytes[offset + 36..offset + 48]);
        let vertices = [v0, v1, v2];
        triangles.push(Triangle {
            normal: compute_normal(vertices, normal),
            vertices,
        });
        offset += 50;
    }

    if triangles.is_empty() {
        bail!("binary STL contained no triangles");
    }

    Ok(Some(Mesh {
        name,
        source: None,
        triangles,
    }))
}

fn parse_ascii(bytes: &[u8], fallback_name: &str) -> Result<Mesh> {
    let text = std::str::from_utf8(bytes).context("ASCII STL is not valid UTF-8")?;
    let mut triangles = Vec::new();
    let mut current_normal = Vec3::ZERO;
    let mut vertices = Vec::with_capacity(3);
    let mut name = fallback_name.to_string();

    for (index, line) in text.lines().enumerate() {
        let parts = line.split_whitespace().collect::<Vec<_>>();
        if parts.is_empty() {
            continue;
        }

        match parts.as_slice() {
            ["solid", rest @ ..] if index == 0 && !rest.is_empty() => {
                name = rest.join(" ");
            }
            ["facet", "normal", nx, ny, nz] => {
                current_normal = Vec3::new(nx.parse()?, ny.parse()?, nz.parse()?);
                vertices.clear();
            }
            ["vertex", x, y, z] => {
                vertices.push(Vec3::new(x.parse()?, y.parse()?, z.parse()?));
                if vertices.len() == 3 {
                    let tri_vertices = [vertices[0], vertices[1], vertices[2]];
                    triangles.push(Triangle {
                        normal: compute_normal(tri_vertices, current_normal),
                        vertices: tri_vertices,
                    });
                    vertices.clear();
                }
            }
            _ => {}
        }
    }

    if triangles.is_empty() {
        bail!("failed to parse STL triangles from ASCII source");
    }

    Ok(Mesh {
        name,
        source: None,
        triangles,
    })
}

fn read_vec3(bytes: &[u8]) -> Vec3 {
    let x = f32::from_le_bytes(bytes[0..4].try_into().unwrap());
    let y = f32::from_le_bytes(bytes[4..8].try_into().unwrap());
    let z = f32::from_le_bytes(bytes[8..12].try_into().unwrap());
    Vec3::new(x, y, z)
}

fn compute_normal(vertices: [Vec3; 3], preferred: Vec3) -> Vec3 {
    let computed = (vertices[1] - vertices[0])
        .cross(vertices[2] - vertices[0])
        .normalized();
    if preferred.length() > 0.0001 {
        preferred.normalized()
    } else {
        computed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ascii_stl() {
        let ascii = br#"solid test
facet normal 0 0 1
  outer loop
    vertex 0 0 0
    vertex 1 0 0
    vertex 0 1 0
  endloop
endfacet
endsolid test
"#;

        let mesh = from_bytes(ascii, "fallback").unwrap();
        assert_eq!(mesh.triangles.len(), 1);
        assert_eq!(mesh.name, "test");
    }

    #[test]
    fn parses_binary_stl() {
        let mut bytes = vec![0_u8; 84 + 50];
        bytes[80..84].copy_from_slice(&1_u32.to_le_bytes());

        let normal = [0.0_f32, 0.0, 1.0];
        let vertices = [
            [0.0_f32, 0.0, 0.0],
            [1.0_f32, 0.0, 0.0],
            [0.0_f32, 1.0, 0.0],
        ];
        let mut offset = 84;
        for value in normal {
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            offset += 4;
        }
        for vertex in vertices {
            for value in vertex {
                bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
                offset += 4;
            }
        }

        let mesh = from_bytes(&bytes, "fallback").unwrap();
        assert_eq!(mesh.triangles.len(), 1);
    }
}
