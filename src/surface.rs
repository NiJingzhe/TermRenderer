use anyhow::Result;

use crate::{
    kitty::Presenter,
    raster::Camera,
    raster::Renderer,
    stl::Mesh,
    viewport::{FramebufferSize, Quality, Viewport},
};

#[derive(Clone, Copy, Debug)]
pub struct SurfaceConfig {
    pub quality: Quality,
}

impl Default for SurfaceConfig {
    fn default() -> Self {
        Self {
            quality: Quality::Medium,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FramePacket {
    pub width: u32,
    pub height: u32,
    pub viewport: Viewport,
}

pub struct TerminalSurface {
    renderer: Renderer,
    presenter: Presenter,
    config: SurfaceConfig,
}

impl TerminalSurface {
    pub fn new(config: SurfaceConfig) -> Self {
        Self {
            renderer: Renderer::new(1, 1),
            presenter: Presenter::new(),
            config,
        }
    }

    pub fn config(&self) -> SurfaceConfig {
        self.config
    }

    pub fn set_quality(&mut self, quality: Quality) {
        self.config.quality = quality;
    }

    pub fn framebuffer_size(&self, viewport: Viewport) -> FramebufferSize {
        viewport.terminal_aligned_framebuffer(self.config.quality)
    }

    pub fn render(&mut self, mesh: &Mesh, camera: Camera, viewport: Viewport) -> FramePacket {
        let framebuffer = self.framebuffer_size(viewport);
        self.renderer.resize(framebuffer.width, framebuffer.height);
        self.renderer.render(mesh, camera);
        FramePacket {
            width: framebuffer.width,
            height: framebuffer.height,
            viewport,
        }
    }

    pub fn frame_rgba(&self) -> &[u8] {
        self.renderer.rgba()
    }

    pub fn present_frame<W: std::io::Write>(
        &mut self,
        out: &mut W,
        frame: FramePacket,
    ) -> Result<()> {
        self.presenter.present_rgba(
            out,
            self.renderer.rgba(),
            frame.width,
            frame.height,
            frame.viewport,
        )
    }

    pub fn render_and_present<W: std::io::Write>(
        &mut self,
        out: &mut W,
        mesh: &Mesh,
        camera: Camera,
        viewport: Viewport,
    ) -> Result<FramePacket> {
        let frame = self.render(mesh, camera, viewport);
        self.present_frame(out, frame)?;
        Ok(frame)
    }

    pub fn clear<W: std::io::Write>(&mut self, out: &mut W) -> Result<()> {
        self.presenter.clear_visible(out)
    }
}

#[cfg(test)]
mod tests {
    use super::{SurfaceConfig, TerminalSurface};
    use crate::{
        raster::Camera,
        stl::Mesh,
        viewport::{Quality, Viewport},
    };

    #[test]
    fn surface_uses_quality_to_compute_framebuffer() {
        let surface = TerminalSurface::new(SurfaceConfig {
            quality: Quality::Low,
        });
        let size = surface.framebuffer_size(Viewport::new(0, 0, 20, 10));
        assert_eq!(size.width, 60);
        assert_eq!(size.height, 60);
    }

    #[test]
    fn render_packet_matches_viewport() {
        let mesh = Mesh::demo_mesh();
        let mut surface = TerminalSurface::new(SurfaceConfig::default());
        let viewport = Viewport::new(3, 4, 12, 6);
        let frame = surface.render(&mesh, Camera::default(), viewport);
        assert_eq!(frame.viewport, viewport);
        assert_eq!(frame.width % 12, 0);
        assert_eq!(frame.height % 6, 0);
        assert_eq!(
            surface.frame_rgba().len(),
            frame.width as usize * frame.height as usize * 4
        );
    }

    #[test]
    fn render_and_present_produces_output() {
        let mesh = Mesh::demo_mesh();
        let viewport = Viewport::new(0, 0, 4, 2);
        let mut surface = TerminalSurface::new(SurfaceConfig {
            quality: Quality::Low,
        });
        let mut out = Vec::new();

        let frame = surface
            .render_and_present(&mut out, &mesh, Camera::default(), viewport)
            .unwrap();

        assert_eq!(frame.viewport, viewport);
        assert!(!out.is_empty());
    }
}
