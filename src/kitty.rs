use std::io::Write;

use anyhow::{bail, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use flate2::{write::ZlibEncoder, Compression};

use crate::viewport::Viewport;

const PLACEMENT_ID: u32 = 1;
const INITIAL_Z: i32 = -1_000_000_000;
const DEFAULT_TILE_COLS: u16 = 8;
const DEFAULT_TILE_ROWS: u16 = 4;

pub struct Presenter {
    layout: Option<Layout>,
    next_z: i32,
    tile_cols: u16,
    tile_rows: u16,
}

#[derive(Clone)]
struct Layout {
    width: u32,
    height: u32,
    viewport: Viewport,
    previous: Vec<u8>,
    tiles: Vec<Tile>,
}

#[derive(Clone)]
struct Tile {
    origin_col: u16,
    origin_row: u16,
    cell_x: u16,
    cell_y: u16,
    cell_cols: u16,
    cell_rows: u16,
    px_x: u32,
    px_y: u32,
    px_width: u32,
    px_height: u32,
    current_slot: Option<usize>,
}

impl Presenter {
    pub fn new() -> Self {
        Self::with_tile_grid(DEFAULT_TILE_COLS, DEFAULT_TILE_ROWS)
    }

    fn with_tile_grid(tile_cols: u16, tile_rows: u16) -> Self {
        Self {
            layout: None,
            next_z: INITIAL_Z,
            tile_cols: tile_cols.max(1),
            tile_rows: tile_rows.max(1),
        }
    }

    pub fn clear_visible<W: Write>(&mut self, out: &mut W) -> Result<()> {
        delete_visible(out)?;
        self.layout = None;
        self.next_z = INITIAL_Z;
        Ok(())
    }

    pub fn present_rgba<W: Write>(
        &mut self,
        out: &mut W,
        rgba: &[u8],
        width: u32,
        height: u32,
        viewport: Viewport,
    ) -> Result<()> {
        self.ensure_layout(out, rgba, width, height, viewport)?;

        let layout = self.layout.as_mut().unwrap();
        let dirty_tiles = collect_dirty_tiles(layout, rgba);
        if dirty_tiles.is_empty() {
            return Ok(());
        }

        for tile_index in dirty_tiles {
            let tile = &mut layout.tiles[tile_index];
            let next_slot = match tile.current_slot {
                Some(0) => 1,
                Some(1) => 0,
                None => 0,
                Some(_) => unreachable!(),
            };

            let tile_rgba = copy_tile_rgba(tile, rgba, layout.width);
            let next_image_id = tile_image_id(tile_index, next_slot);

            transmit_rgba_to_image(
                out,
                &tile_rgba,
                tile.px_width,
                tile.px_height,
                next_image_id,
            )?;
            place_image(out, next_image_id, tile, self.next_z)?;

            if let Some(old_slot) = tile.current_slot {
                delete_image(out, tile_image_id(tile_index, old_slot))?;
            }

            tile.current_slot = Some(next_slot);
            self.next_z = self.next_z.saturating_add(1);
        }

        layout.previous.copy_from_slice(rgba);
        out.flush()?;
        Ok(())
    }

    fn ensure_layout<W: Write>(
        &mut self,
        out: &mut W,
        rgba: &[u8],
        width: u32,
        height: u32,
        viewport: Viewport,
    ) -> Result<()> {
        let needs_reset = match &self.layout {
            Some(layout) => {
                layout.width != width
                    || layout.height != height
                    || layout.viewport != viewport
                    || layout.previous.len() != rgba.len()
            }
            None => true,
        };

        if needs_reset {
            self.clear_visible(out)?;
            self.layout = Some(Layout::new(
                rgba.len(),
                width,
                height,
                viewport,
                self.tile_cols,
                self.tile_rows,
            )?);
        }

        Ok(())
    }
}

impl Layout {
    fn new(
        rgba_len: usize,
        width: u32,
        height: u32,
        viewport: Viewport,
        tile_cols: u16,
        tile_rows: u16,
    ) -> Result<Self> {
        let cols_u32 = u32::from(viewport.cols.max(1));
        let rows_u32 = u32::from(viewport.rows.max(1));
        if width % cols_u32 != 0 || height % rows_u32 != 0 {
            bail!(
                "framebuffer size {width}x{height} is not cell-aligned for viewport {}x{} cells",
                viewport.cols,
                viewport.rows
            );
        }

        let px_per_cell_x = width / cols_u32;
        let px_per_cell_y = height / rows_u32;
        let grid_cols = viewport.cols.div_ceil(tile_cols.max(1));
        let grid_rows = viewport.rows.div_ceil(tile_rows.max(1));
        let mut tiles = Vec::with_capacity(usize::from(grid_cols) * usize::from(grid_rows));

        for grid_y in 0..grid_rows {
            for grid_x in 0..grid_cols {
                let cell_x = grid_x * tile_cols;
                let cell_y = grid_y * tile_rows;
                let cell_cols = (viewport.cols - cell_x).min(tile_cols);
                let cell_rows = (viewport.rows - cell_y).min(tile_rows);
                tiles.push(Tile {
                    origin_col: viewport.col,
                    origin_row: viewport.row,
                    cell_x,
                    cell_y,
                    cell_cols,
                    cell_rows,
                    px_x: u32::from(cell_x) * px_per_cell_x,
                    px_y: u32::from(cell_y) * px_per_cell_y,
                    px_width: u32::from(cell_cols) * px_per_cell_x,
                    px_height: u32::from(cell_rows) * px_per_cell_y,
                    current_slot: None,
                });
            }
        }

        Ok(Self {
            width,
            height,
            viewport,
            previous: vec![0; rgba_len],
            tiles,
        })
    }
}

pub fn delete_visible<W: Write>(out: &mut W) -> Result<()> {
    out.write_all(b"\x1b_Ga=d,d=A,q=2\x1b\\")?;
    Ok(())
}

fn delete_image<W: Write>(out: &mut W, image_id: u32) -> Result<()> {
    write!(out, "\x1b_Ga=d,d=I,q=2,i={image_id}\x1b\\")?;
    Ok(())
}

fn place_image<W: Write>(out: &mut W, image_id: u32, tile: &Tile, z: i32) -> Result<()> {
    write!(
        out,
        "\x1b[{};{}H",
        tile.origin_row + tile.cell_y + 1,
        tile.origin_col + tile.cell_x + 1
    )?;
    write!(
        out,
        "\x1b_Ga=p,q=2,i={image_id},p={PLACEMENT_ID},c={},r={},C=1,z={z}\x1b\\",
        tile.cell_cols, tile.cell_rows
    )?;
    Ok(())
}

fn tile_image_id(tile_index: usize, slot: usize) -> u32 {
    (tile_index as u32) * 2 + slot as u32 + 1
}

fn collect_dirty_tiles(layout: &Layout, rgba: &[u8]) -> Vec<usize> {
    layout
        .tiles
        .iter()
        .enumerate()
        .filter_map(|(index, tile)| {
            let needs_upload = tile.current_slot.is_none() || tile_differs(tile, layout, rgba);
            needs_upload.then_some(index)
        })
        .collect()
}

fn tile_differs(tile: &Tile, layout: &Layout, rgba: &[u8]) -> bool {
    let stride = layout.width as usize * 4;
    let row_bytes = tile.px_width as usize * 4;

    for row in 0..tile.px_height as usize {
        let offset = (tile.px_y as usize + row) * stride + tile.px_x as usize * 4;
        let current = &rgba[offset..offset + row_bytes];
        let previous = &layout.previous[offset..offset + row_bytes];
        if current != previous {
            return true;
        }
    }

    false
}

fn copy_tile_rgba(tile: &Tile, rgba: &[u8], frame_width: u32) -> Vec<u8> {
    let stride = frame_width as usize * 4;
    let row_bytes = tile.px_width as usize * 4;
    let mut out = Vec::with_capacity(row_bytes * tile.px_height as usize);

    for row in 0..tile.px_height as usize {
        let offset = (tile.px_y as usize + row) * stride + tile.px_x as usize * 4;
        out.extend_from_slice(&rgba[offset..offset + row_bytes]);
    }

    out
}

fn transmit_rgba_to_image<W: Write>(
    out: &mut W,
    rgba: &[u8],
    width: u32,
    height: u32,
    image_id: u32,
) -> Result<()> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(rgba)?;
    let compressed = encoder.finish()?;
    let encoded = STANDARD.encode(compressed);
    let bytes = encoded.as_bytes();

    let mut first = true;
    let mut offset = 0;
    while offset < bytes.len() {
        let remaining = bytes.len() - offset;
        let chunk_len = remaining.min(4096);
        let more = offset + chunk_len < bytes.len();

        if first {
            write!(
                out,
                "\x1b_Ga=t,q=2,i={image_id},f=32,s={width},v={height},o=z,m={};",
                if more { 1 } else { 0 }
            )?;
            first = false;
        } else {
            write!(out, "\x1b_Gm={};", if more { 1 } else { 0 })?;
        }

        out.write_all(&bytes[offset..offset + chunk_len])?;
        out.write_all(b"\x1b\\")?;
        offset += chunk_len;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame_1x2(a: [u8; 4], b: [u8; 4]) -> [u8; 8] {
        [a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]]
    }

    #[test]
    fn first_frame_uploads_each_tile_once() {
        let mut presenter = Presenter::with_tile_grid(1, 1);
        let mut out = Vec::new();
        let frame = frame_1x2([255, 0, 0, 255], [0, 255, 0, 255]);

        presenter
            .present_rgba(&mut out, &frame, 2, 1, Viewport::new(0, 0, 2, 1))
            .unwrap();

        let output = String::from_utf8(out).unwrap();
        assert!(output.contains("\u{1b}_Ga=t,q=2,i=1,f=32,s=1,v=1,o=z,m=0;"));
        assert!(output.contains("\u{1b}_Ga=t,q=2,i=3,f=32,s=1,v=1,o=z,m=0;"));
        assert!(
            output.contains("\u{1b}[1;1H\u{1b}_Ga=p,q=2,i=1,p=1,c=1,r=1,C=1,z=-1000000000\u{1b}\\")
        );
        assert!(
            output.contains("\u{1b}[1;2H\u{1b}_Ga=p,q=2,i=3,p=1,c=1,r=1,C=1,z=-999999999\u{1b}\\")
        );
        assert!(!output.contains("a=d,d=I"));
    }

    #[test]
    fn second_frame_updates_only_dirty_tile() {
        let mut presenter = Presenter::with_tile_grid(1, 1);
        let first = frame_1x2([255, 0, 0, 255], [0, 255, 0, 255]);
        let second = frame_1x2([0, 0, 255, 255], [0, 255, 0, 255]);
        presenter
            .present_rgba(&mut Vec::new(), &first, 2, 1, Viewport::new(0, 0, 2, 1))
            .unwrap();

        let mut out = Vec::new();
        presenter
            .present_rgba(&mut out, &second, 2, 1, Viewport::new(0, 0, 2, 1))
            .unwrap();

        let output = String::from_utf8(out).unwrap();
        assert!(output.contains("\u{1b}_Ga=t,q=2,i=2,f=32,s=1,v=1,o=z,m=0;"));
        assert!(
            output.contains("\u{1b}[1;1H\u{1b}_Ga=p,q=2,i=2,p=1,c=1,r=1,C=1,z=-999999998\u{1b}\\")
        );
        assert!(output.contains("\u{1b}_Ga=d,d=I,q=2,i=1\u{1b}\\"));
        assert!(!output.contains("i=4"));
        assert!(!output.contains("\u{1b}[1;2H\u{1b}_Ga=p"));
    }

    #[test]
    fn identical_frame_emits_no_graphics_commands() {
        let mut presenter = Presenter::with_tile_grid(1, 1);
        let frame = frame_1x2([255, 0, 0, 255], [0, 255, 0, 255]);
        presenter
            .present_rgba(&mut Vec::new(), &frame, 2, 1, Viewport::new(0, 0, 2, 1))
            .unwrap();

        let mut out = Vec::new();
        presenter
            .present_rgba(&mut out, &frame, 2, 1, Viewport::new(0, 0, 2, 1))
            .unwrap();

        assert!(out.is_empty());
    }

    #[test]
    fn placement_respects_viewport_origin() {
        let mut presenter = Presenter::with_tile_grid(1, 1);
        let mut out = Vec::new();
        let frame = frame_1x2([255, 0, 0, 255], [0, 255, 0, 255]);

        presenter
            .present_rgba(&mut out, &frame, 2, 1, Viewport::new(4, 6, 2, 1))
            .unwrap();

        let output = String::from_utf8(out).unwrap();
        assert!(
            output.contains("\u{1b}[7;5H\u{1b}_Ga=p,q=2,i=1,p=1,c=1,r=1,C=1,z=-1000000000\u{1b}\\")
        );
        assert!(
            output.contains("\u{1b}[7;6H\u{1b}_Ga=p,q=2,i=3,p=1,c=1,r=1,C=1,z=-999999999\u{1b}\\")
        );
    }
}
