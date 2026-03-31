from __future__ import annotations

from ._termrender import Camera, Mesh, Surface, Viewport


class TerminalRenderer:
    def __init__(self, quality: str = "medium") -> None:
        self.surface = Surface(quality)

    def set_quality(self, quality: str) -> None:
        self.surface.set_quality(quality)

    def render_region(
        self,
        mesh: Mesh,
        camera: Camera,
        *,
        col: int,
        row: int,
        cols: int,
        rows: int,
    ) -> tuple[int, int]:
        viewport = Viewport(col, row, cols, rows)
        return self.render_viewport(mesh, camera, viewport)

    def render_viewport(
        self,
        mesh: Mesh,
        camera: Camera,
        viewport: Viewport,
    ) -> tuple[int, int]:
        return self.surface.render_to_terminal(mesh, camera, viewport)

    def clear(self) -> None:
        self.surface.clear()
