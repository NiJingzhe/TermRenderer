from __future__ import annotations

import argparse
from pathlib import Path

from termrender import Mesh, PreviewWidget
from textual.app import App, ComposeResult
from textual.containers import Horizontal, Vertical
from textual.widgets import Footer, Header, Label, Static


class TermrenderPreviewApp(App[None]):
    CSS = """
    Screen {
        background: #020617;
    }

    Horizontal {
        height: 1fr;
    }

    .preview-widget {
        width: 1fr;
        height: 1fr;
        min-width: 0;
    }

    .preview-sidebar {
        width: 34;
        height: 1fr;
        min-height: 0;
        padding: 1 2;
        border: round #334155;
        background: #111827;
    }

    .preview-title {
        text-style: bold;
        color: #f8fafc;
    }

    .preview-subtitle {
        color: #cbd5e1;
    }

    .info-panel {
        margin-top: 1;
        padding: 1 1;
        border: round #1e293b;
        background: #0b1220;
        color: #f8fafc;
    }

    .help-panel {
        margin-top: 1;
        padding: 1 1;
        border: round #374151;
        background: #1f2937;
        color: #cbd5e1;
    }

    .muted {
        color: #cbd5e1;
    }
    """

    BINDINGS = [
        ("q", "exit_app", "Quit"),
        ("left", "yaw_left", "Yaw left"),
        ("right", "yaw_right", "Yaw right"),
        ("up", "pitch_up", "Pitch up"),
        ("down", "pitch_down", "Pitch down"),
        ("equals", "zoom_in", "Zoom in"),
        ("minus", "zoom_out", "Zoom out"),
        ("space", "toggle_spin", "Spin"),
        ("r", "reset_camera", "Reset"),
    ]

    def __init__(self, mesh: Mesh, mesh_label: str, *, quality: str = "medium") -> None:
        super().__init__()
        self.mesh = mesh
        self.mesh_label = mesh_label
        self.quality = quality

    def compose(self) -> ComposeResult:
        yield Header(show_clock=True)
        with Horizontal():
            yield PreviewWidget(
                self.mesh,
                quality=self.quality,
                classes="preview-widget",
            )
            with Vertical(classes="preview-sidebar"):
                yield Label("3D Terminal Preview", classes="preview-title")
                yield Static(
                    "Kitty graphics pipeline embedded in Textual",
                    classes="preview-subtitle",
                )
                yield Static(
                    self.mesh_label, id="mesh-path", classes="info-panel muted"
                )
                yield Static(
                    f"triangles  {self.mesh.triangle_count}",
                    id="mesh-stats",
                    classes="info-panel",
                )
                yield Static(
                    f"quality  {self.quality}",
                    id="quality-stats",
                    classes="info-panel muted",
                )
                yield Static(
                    "fps  --\nframebuffer  --\nviewport  --",
                    id="frame-stats",
                    classes="info-panel",
                )
                yield Static(
                    "pitch  --\nyaw  --\nzoom  --\nspin  --",
                    id="camera-stats",
                    classes="info-panel",
                )
                yield Static(
                    "arrows  orbit\n=  zoom in\n-  zoom out\nspace  spin\nr  reset\nq  quit",
                    classes="help-panel muted",
                )
        yield Footer()

    def on_mount(self) -> None:
        self.title = "termrender"
        self.sub_title = "Textual 3D preview"

    def on_preview_widget_frame_rendered(
        self, message: PreviewWidget.FrameRendered
    ) -> None:
        self.query_one("#frame-stats", Static).update(
            "\n".join(
                [
                    f"fps  {message.fps:5.1f}",
                    f"framebuffer  {message.frame_width}x{message.frame_height}",
                    f"viewport  {message.viewport_cols}x{message.viewport_rows}",
                ]
            )
        )
        self.query_one("#camera-stats", Static).update(
            "\n".join(
                [
                    f"pitch  {message.pitch: .2f}",
                    f"yaw  {message.yaw: .2f}",
                    f"zoom  {message.zoom: .2f}",
                    f"spin  {'on' if message.auto_spin else 'off'}",
                ]
            )
        )

    def action_exit_app(self) -> None:
        self.query_one(PreviewWidget).clear_surface()
        self.exit()

    def action_yaw_left(self) -> None:
        self.query_one(PreviewWidget).adjust_yaw(-0.12)

    def action_yaw_right(self) -> None:
        self.query_one(PreviewWidget).adjust_yaw(0.12)

    def action_pitch_up(self) -> None:
        self.query_one(PreviewWidget).adjust_pitch(0.12)

    def action_pitch_down(self) -> None:
        self.query_one(PreviewWidget).adjust_pitch(-0.12)

    def action_zoom_in(self) -> None:
        self.query_one(PreviewWidget).adjust_zoom(1.12)

    def action_zoom_out(self) -> None:
        self.query_one(PreviewWidget).adjust_zoom(1 / 1.12)

    def action_toggle_spin(self) -> None:
        self.query_one(PreviewWidget).toggle_spin()

    def action_reset_camera(self) -> None:
        self.query_one(PreviewWidget).reset_camera()


def load_mesh(path: str | None) -> tuple[Mesh, str]:
    if not path:
        return Mesh.demo(), "demo mesh"

    mesh_path = Path(path).expanduser().resolve()
    mesh = Mesh.from_stl(str(mesh_path))
    return mesh, str(mesh_path)


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Textual playground for termrender")
    parser.add_argument("stl", nargs="?", help="Path to an STL file")
    parser.add_argument(
        "--quality",
        default="medium",
        choices=("low", "medium", "high"),
        help="Framebuffer quality preset",
    )
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    mesh, mesh_label = load_mesh(args.stl)
    app = TermrenderPreviewApp(mesh, mesh_label, quality=args.quality)
    app.run()


if __name__ == "__main__":
    main()
