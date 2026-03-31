from __future__ import annotations

from time import perf_counter

from textual.message import Message
from textual.reactive import reactive
from textual.widget import Widget

from ._termrender import Camera, Mesh, Viewport
from .renderer import TerminalRenderer


class PreviewWidget(Widget):
    can_focus = True

    DEFAULT_CSS = """
    PreviewWidget {
        min-width: 12;
        min-height: 8;
        border: round #334155;
        background: #030712;
        overflow: hidden;
    }

    PreviewWidget:focus {
        border: round #3b82f6;
    }
    """

    auto_spin = reactive(True)
    frame_fps = reactive(0.0)

    class FrameRendered(Message):
        def __init__(
            self,
            *,
            fps: float,
            frame_width: int,
            frame_height: int,
            viewport_cols: int,
            viewport_rows: int,
            pitch: float,
            yaw: float,
            zoom: float,
            triangle_count: int,
            auto_spin: bool,
        ) -> None:
            self.fps = fps
            self.frame_width = frame_width
            self.frame_height = frame_height
            self.viewport_cols = viewport_cols
            self.viewport_rows = viewport_rows
            self.pitch = pitch
            self.yaw = yaw
            self.zoom = zoom
            self.triangle_count = triangle_count
            self.auto_spin = auto_spin
            super().__init__()

    def __init__(
        self,
        mesh: Mesh,
        *,
        quality: str = "medium",
        camera: Camera | None = None,
        auto_spin: bool = True,
        classes: str | None = None,
    ) -> None:
        super().__init__(classes=classes)
        self.mesh = mesh
        self.renderer = TerminalRenderer(quality)
        self.camera = camera or Camera.default()
        self.auto_spin = auto_spin
        self._dirty = True
        self._present_scheduled = False
        self._tick_interval = 1.0 / 20.0

    def render(self) -> str:
        return ""

    def on_mount(self) -> None:
        self.set_interval(self._tick_interval, self._on_tick)
        self.schedule_present()

    def on_resize(self) -> None:
        self._dirty = True
        self.schedule_present()

    def on_show(self) -> None:
        self._dirty = True
        self.schedule_present()

    def on_unmount(self) -> None:
        self.clear_surface()

    def set_mesh(self, mesh: Mesh) -> None:
        self.mesh = mesh
        self._dirty = True
        self.schedule_present()

    def set_camera(self, camera: Camera) -> None:
        self.camera = camera
        self._dirty = True
        self.schedule_present()

    def set_quality(self, quality: str) -> None:
        self.renderer.set_quality(quality)
        self._dirty = True
        self.schedule_present()

    def adjust_pitch(self, delta: float) -> None:
        self.camera.pitch += delta
        self._dirty = True
        self.schedule_present()

    def adjust_yaw(self, delta: float) -> None:
        self.camera.yaw += delta
        self._dirty = True
        self.schedule_present()

    def adjust_zoom(self, factor: float) -> None:
        self.camera.zoom = max(0.45, min(2.5, self.camera.zoom * factor))
        self._dirty = True
        self.schedule_present()

    def reset_camera(self) -> None:
        self.camera = Camera.default()
        self.auto_spin = True
        self._dirty = True
        self.schedule_present()

    def toggle_spin(self) -> None:
        self.auto_spin = not self.auto_spin
        self._dirty = True
        self.schedule_present()

    def clear_surface(self) -> None:
        try:
            self.renderer.clear()
        except Exception:
            pass

    def schedule_present(self) -> None:
        if self._present_scheduled or not self.is_mounted:
            return
        self._present_scheduled = True
        self.refresh()
        self.call_after_refresh(self._present_frame)

    def _on_tick(self) -> None:
        if self.auto_spin:
            self.camera.yaw += 0.045
            self._dirty = True
        if self._dirty:
            self.schedule_present()

    def _present_frame(self) -> None:
        self._present_scheduled = False
        if not self._dirty or not self.is_mounted:
            return

        region = self.content_region
        if region.width <= 0 or region.height <= 0:
            return

        viewport = Viewport(region.x, region.y, region.width, region.height)

        started = perf_counter()
        frame_width, frame_height = self.renderer.render_viewport(
            self.mesh,
            self.camera,
            viewport,
        )
        elapsed = max(perf_counter() - started, 1e-6)

        instant_fps = 1.0 / elapsed
        self.frame_fps = (
            instant_fps
            if self.frame_fps == 0
            else self.frame_fps * 0.84 + instant_fps * 0.16
        )
        self._dirty = False

        self.post_message(
            self.FrameRendered(
                fps=self.frame_fps,
                frame_width=frame_width,
                frame_height=frame_height,
                viewport_cols=region.width,
                viewport_rows=region.height,
                pitch=self.camera.pitch,
                yaw=self.camera.yaw,
                zoom=self.camera.zoom,
                triangle_count=self.mesh.triangle_count,
                auto_spin=self.auto_spin,
            )
        )
