use anyhow::Context;
use pyo3::{
    exceptions::{PyRuntimeError, PyValueError},
    prelude::*,
};

use crate::{Camera, Mesh, Quality, SurfaceConfig, TerminalSurface, Viewport};

fn py_runtime_error(err: anyhow::Error) -> PyErr {
    PyRuntimeError::new_err(err.to_string())
}

#[pyclass(name = "Viewport")]
pub struct PyViewport {
    inner: Viewport,
}

#[pymethods]
impl PyViewport {
    #[new]
    #[pyo3(signature = (col, row, cols, rows))]
    fn new(col: u16, row: u16, cols: u16, rows: u16) -> Self {
        Self {
            inner: Viewport::new(col, row, cols, rows),
        }
    }

    #[staticmethod]
    #[pyo3(signature = (cols, rows, reserved_bottom_rows=0))]
    fn full_screen(cols: u16, rows: u16, reserved_bottom_rows: u16) -> Self {
        Self {
            inner: Viewport::full_screen(cols, rows, reserved_bottom_rows),
        }
    }

    #[getter]
    fn col(&self) -> u16 {
        self.inner.col
    }

    #[getter]
    fn row(&self) -> u16 {
        self.inner.row
    }

    #[getter]
    fn cols(&self) -> u16 {
        self.inner.cols
    }

    #[getter]
    fn rows(&self) -> u16 {
        self.inner.rows
    }

    fn __repr__(&self) -> String {
        format!(
            "Viewport(col={}, row={}, cols={}, rows={})",
            self.inner.col, self.inner.row, self.inner.cols, self.inner.rows
        )
    }
}

#[pyclass(name = "Camera")]
pub struct PyCamera {
    inner: Camera,
}

#[pymethods]
impl PyCamera {
    #[new]
    #[pyo3(signature = (pitch=0.45, yaw=-0.55, roll=0.0, zoom=1.0))]
    fn new(pitch: f32, yaw: f32, roll: f32, zoom: f32) -> Self {
        Self {
            inner: Camera {
                pitch,
                yaw,
                roll,
                zoom,
            },
        }
    }

    #[staticmethod]
    fn default() -> Self {
        Self {
            inner: Camera::default(),
        }
    }

    #[getter]
    fn pitch(&self) -> f32 {
        self.inner.pitch
    }

    #[getter]
    fn yaw(&self) -> f32 {
        self.inner.yaw
    }

    #[getter]
    fn roll(&self) -> f32 {
        self.inner.roll
    }

    #[getter]
    fn zoom(&self) -> f32 {
        self.inner.zoom
    }

    #[setter]
    fn set_pitch(&mut self, value: f32) {
        self.inner.pitch = value;
    }

    #[setter]
    fn set_yaw(&mut self, value: f32) {
        self.inner.yaw = value;
    }

    #[setter]
    fn set_roll(&mut self, value: f32) {
        self.inner.roll = value;
    }

    #[setter]
    fn set_zoom(&mut self, value: f32) {
        self.inner.zoom = value;
    }

    fn __repr__(&self) -> String {
        format!(
            "Camera(pitch={}, yaw={}, roll={}, zoom={})",
            self.inner.pitch, self.inner.yaw, self.inner.roll, self.inner.zoom
        )
    }
}

#[pyclass(name = "Mesh")]
pub struct PyMesh {
    inner: Mesh,
}

#[pymethods]
impl PyMesh {
    #[staticmethod]
    fn from_stl(path: &str) -> PyResult<Self> {
        let mesh = Mesh::from_path(std::path::Path::new(path))
            .with_context(|| format!("failed to load STL from {path}"))
            .map_err(py_runtime_error)?
            .normalized();
        Ok(Self { inner: mesh })
    }

    #[staticmethod]
    fn demo() -> Self {
        Self {
            inner: Mesh::demo_mesh(),
        }
    }

    #[getter]
    fn name(&self) -> String {
        self.inner.name.clone()
    }

    #[getter]
    fn triangle_count(&self) -> usize {
        self.inner.triangles.len()
    }

    fn __repr__(&self) -> String {
        format!(
            "Mesh(name={:?}, triangles={})",
            self.inner.name,
            self.inner.triangles.len()
        )
    }
}

#[pyclass(name = "Surface")]
pub struct PySurface {
    inner: TerminalSurface,
}

#[pymethods]
impl PySurface {
    #[new]
    #[pyo3(signature = (quality="medium"))]
    fn new(quality: &str) -> PyResult<Self> {
        let quality = parse_quality(quality)?;
        Ok(Self {
            inner: TerminalSurface::new(SurfaceConfig { quality }),
        })
    }

    fn set_quality(&mut self, quality: &str) -> PyResult<()> {
        self.inner.set_quality(parse_quality(quality)?);
        Ok(())
    }

    fn framebuffer_size(&self, viewport: &PyViewport) -> (u32, u32) {
        let size = self.inner.framebuffer_size(viewport.inner);
        (size.width, size.height)
    }

    fn render_to_terminal(
        &mut self,
        mesh: &PyMesh,
        camera: &PyCamera,
        viewport: &PyViewport,
    ) -> PyResult<(u32, u32)> {
        let mut out = std::io::stdout();
        let frame = self
            .inner
            .render_and_present(&mut out, &mesh.inner, camera.inner, viewport.inner)
            .map_err(py_runtime_error)?;
        Ok((frame.width, frame.height))
    }

    fn clear(&mut self) -> PyResult<()> {
        let mut out = std::io::stdout();
        self.inner.clear(&mut out).map_err(py_runtime_error)
    }

    fn __repr__(&self) -> String {
        let quality = self.inner.config().quality.label();
        format!("Surface(quality={:?})", quality)
    }
}

fn parse_quality(value: &str) -> PyResult<Quality> {
    Quality::from_str(value).ok_or_else(|| {
        PyValueError::new_err(format!(
            "unknown quality '{value}', expected low|medium|high"
        ))
    })
}

#[pymodule]
fn _termrender(_py: Python<'_>, m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyViewport>()?;
    m.add_class::<PyCamera>()?;
    m.add_class::<PyMesh>()?;
    m.add_class::<PySurface>()?;
    Ok(())
}
