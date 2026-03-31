use crate::math::{edge, rotate_euler, Vec2, Vec3};
use crate::stl::Mesh;

pub struct Renderer {
    width: u32,
    height: u32,
    color: Vec<u8>,
    depth: Vec<f32>,
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            pitch: 0.45,
            yaw: -0.55,
            roll: 0.0,
            zoom: 1.0,
        }
    }
}

#[derive(Clone, Copy)]
struct ScreenVertex {
    position: Vec2,
    inv_z: f32,
}

impl Renderer {
    pub fn new(width: u32, height: u32) -> Self {
        let len = (width as usize).saturating_mul(height as usize);
        Self {
            width,
            height,
            color: vec![0; len.saturating_mul(4)],
            depth: vec![f32::INFINITY; len],
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if self.width == width && self.height == height {
            return;
        }

        self.width = width;
        self.height = height;
        let len = (width as usize).saturating_mul(height as usize);
        self.color.resize(len.saturating_mul(4), 0);
        self.depth.resize(len, f32::INFINITY);
    }

    pub fn rgba(&self) -> &[u8] {
        &self.color
    }

    pub fn render(&mut self, mesh: &Mesh, camera: Camera) {
        self.clear_background();

        let width = self.width as f32;
        let height = self.height as f32;
        let aspect = width / height.max(1.0);
        let fov_y = 50.0_f32.to_radians();
        let focal = 1.0 / (fov_y * 0.5).tan();
        let camera_distance = 3.25 / camera.zoom.clamp(0.45, 2.5);
        let light_dir = Vec3::new(0.7, 0.9, 0.55).normalized();
        let camera_pos = Vec3::new(0.0, 0.0, camera_distance);

        for triangle in &mesh.triangles {
            let world = triangle
                .vertices
                .map(|vertex| rotate_euler(vertex, camera.pitch, camera.yaw, camera.roll));

            let view = world.map(|p| Vec3::new(p.x, p.y, camera_distance - p.z));
            if view.iter().any(|vertex| vertex.z <= 0.1) {
                continue;
            }

            let face_view = (view[1] - view[0]).cross(view[2] - view[0]);
            if face_view.z <= 0.0 {
                continue;
            }

            let face_world = (world[1] - world[0])
                .cross(world[2] - world[0])
                .normalized();
            let centroid = (world[0] + world[1] + world[2]) / 3.0;
            let view_dir = (camera_pos - centroid).normalized();

            let diffuse = face_world.dot(light_dir).max(0.0);
            let rim = (1.0 - face_world.dot(view_dir).max(0.0)).powf(2.2);
            let warm = Vec3::new(0.86, 0.72, 0.56);
            let cool = Vec3::new(0.47, 0.62, 0.78);
            let base = cool.lerp(warm, (centroid.y * 0.4 + 0.5).clamp(0.0, 1.0));
            let light_amount = 0.22 + diffuse * 0.72;
            let fog = ((camera_distance - centroid.z) / (camera_distance + 1.5)).clamp(0.0, 1.0);
            let shaded = (base * light_amount + Vec3::new(1.0, 0.96, 0.9) * (rim * 0.18))
                .lerp(Vec3::new(0.14, 0.17, 0.2), 1.0 - fog)
                .clamp01();

            let projected = view.map(|vertex| {
                let x_ndc = (vertex.x * focal / aspect) / vertex.z;
                let y_ndc = (vertex.y * focal) / vertex.z;
                ScreenVertex {
                    position: Vec2::new(
                        (x_ndc * 0.5 + 0.5) * width,
                        (1.0 - (y_ndc * 0.5 + 0.5)) * height,
                    ),
                    inv_z: 1.0 / vertex.z,
                }
            });

            if projected.iter().all(|v| v.position.x < 0.0)
                || projected.iter().all(|v| v.position.x > width)
                || projected.iter().all(|v| v.position.y < 0.0)
                || projected.iter().all(|v| v.position.y > height)
            {
                continue;
            }

            self.raster_triangle(projected, shaded);
        }
    }

    fn clear_background(&mut self) {
        self.depth.fill(f32::INFINITY);

        let width = self.width as f32;
        let height = self.height as f32;
        let top = Vec3::new(0.05, 0.08, 0.12);
        let bottom = Vec3::new(0.14, 0.09, 0.08);
        let glow = Vec3::new(0.21, 0.16, 0.11);

        for y in 0..self.height {
            let ty = y as f32 / height.max(1.0);
            for x in 0..self.width {
                let tx = x as f32 / width.max(1.0);
                let centered_x = tx - 0.5;
                let centered_y = ty - 0.42;
                let vignette = (1.08
                    - (centered_x * centered_x * 1.8 + centered_y * centered_y * 2.8))
                    .clamp(0.0, 1.0);
                let radial = (1.0
                    - (centered_x * centered_x * 6.0 + centered_y * centered_y * 8.5))
                    .clamp(0.0, 1.0)
                    .powf(2.0);

                let mut color = top.lerp(bottom, ty.powf(1.25));
                color += glow * (radial * 0.35);
                color = color * (0.55 + vignette * 0.45);

                let idx = ((y * self.width + x) as usize) * 4;
                self.color[idx] = (color.x.clamp(0.0, 1.0) * 255.0) as u8;
                self.color[idx + 1] = (color.y.clamp(0.0, 1.0) * 255.0) as u8;
                self.color[idx + 2] = (color.z.clamp(0.0, 1.0) * 255.0) as u8;
                self.color[idx + 3] = 255;
            }
        }
    }

    fn raster_triangle(&mut self, vertices: [ScreenVertex; 3], color: Vec3) {
        let min_x = vertices
            .iter()
            .map(|v| v.position.x)
            .fold(f32::INFINITY, f32::min)
            .floor()
            .clamp(0.0, (self.width.saturating_sub(1)) as f32) as i32;
        let max_x = vertices
            .iter()
            .map(|v| v.position.x)
            .fold(f32::NEG_INFINITY, f32::max)
            .ceil()
            .clamp(0.0, (self.width.saturating_sub(1)) as f32) as i32;
        let min_y = vertices
            .iter()
            .map(|v| v.position.y)
            .fold(f32::INFINITY, f32::min)
            .floor()
            .clamp(0.0, (self.height.saturating_sub(1)) as f32) as i32;
        let max_y = vertices
            .iter()
            .map(|v| v.position.y)
            .fold(f32::NEG_INFINITY, f32::max)
            .ceil()
            .clamp(0.0, (self.height.saturating_sub(1)) as f32) as i32;

        let area = edge(
            vertices[0].position,
            vertices[1].position,
            vertices[2].position,
        );
        if area.abs() <= 0.0001 {
            return;
        }

        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let p = Vec2::new(px as f32 + 0.5, py as f32 + 0.5);
                let w0 = edge(vertices[1].position, vertices[2].position, p);
                let w1 = edge(vertices[2].position, vertices[0].position, p);
                let w2 = edge(vertices[0].position, vertices[1].position, p);

                let inside = if area > 0.0 {
                    w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0
                } else {
                    w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0
                };

                if !inside {
                    continue;
                }

                let b0 = w0 / area;
                let b1 = w1 / area;
                let b2 = w2 / area;
                let inv_z =
                    b0 * vertices[0].inv_z + b1 * vertices[1].inv_z + b2 * vertices[2].inv_z;
                if inv_z <= 0.0 {
                    continue;
                }
                let depth = 1.0 / inv_z;

                let idx = (py as u32 * self.width + px as u32) as usize;
                if depth >= self.depth[idx] {
                    continue;
                }
                self.depth[idx] = depth;

                let pixel = idx * 4;
                self.color[pixel] = (color.x * 255.0) as u8;
                self.color[pixel + 1] = (color.y * 255.0) as u8;
                self.color[pixel + 2] = (color.z * 255.0) as u8;
                self.color[pixel + 3] = 255;
            }
        }
    }
}
