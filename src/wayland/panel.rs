//! Candidate panel using wlr-layer-shell-unstable-v1
//! 
//! This provides a floating overlay window for displaying pinyin candidates.

use anyhow::Result;
use std::sync::{Arc, Mutex};
use wayland_client::{
    protocol::{wl_output, wl_surface},
    Connection, Dispatch, QueueHandle,
};
use wayland_protocols_wlr::layer_shell_unstable_v1::client::{
    zwlr_layer_shell_v1::{ZwlrLayerShellV1, Layer},
    zwlr_layer_surface_v1::{ZwlrLayerSurfaceV1, Anchor, KeyboardInteractivity},
};

/// Message for configuring the layer surface
pub struct LayerSurfaceConfigure {
    pub width: u32,
    pub height: u32,
}

/// Pending configuration state
pub struct LayerSurfaceState {
    pub configure_pending: bool,
    pub configured: bool,
}

impl Default for LayerSurfaceState {
    fn default() -> Self {
        Self {
            configure_pending: true,
            configured: false,
        }
    }
}

/// Dispatch implementation for ZwlrLayerSurfaceV1
pub struct LayerSurfaceData {
    pub state: Mutex<LayerSurfaceState>,
}

impl Dispatch<ZwlrLayerSurfaceV1, Arc<LayerSurfaceData>> for LayerSurfaceData {
    fn event(
        _state: &mut Self,
        _surface: &ZwlrLayerSurfaceV1,
        event: <ZwlrLayerSurfaceV1 as wayland_client::Proxy>::Event,
        _data: &Arc<LayerSurfaceData>,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure { serial, width, height } => {
                tracing::debug!("Layer surface configure: {}x{}", width, height);
                // Surface will be acked after rendering
            }
            zwlr_layer_surface_v1::Event::Closed => {
                tracing::info!("Layer surface closed");
            }
            _ => {}
        }
    }
}

/// Layer shell wrapper for candidate panel
pub struct CandidatePanel {
    layer_shell: ZwlrLayerShellV1,
    surface: Option<wl_surface::WlSurface>,
    layer_surface: Option<ZwlrLayerSurfaceV1>,
}

impl CandidatePanel {
    /// Create new candidate panel with layer shell
    pub fn new(layer_shell: ZwlrLayerShellV1) -> Self {
        Self {
            layer_shell,
            surface: None,
            layer_surface: None,
        }
    }

    /// Create layer surface for candidates overlay
    pub fn create_layer_surface(
        &self,
        surface: wl_surface::WlSurface,
        output: &wl_output::WlOutput,
        width: u32,
        height: u32,
        position: AnchorPosition,
    ) -> Result<ZwlrLayerSurfaceV1> {
        let layer_surface = self.layer_shell.get_layer_surface(
            &surface,
            Some(output),
            Layer::Overlay,
            "pinyin-candidates",
        )?;

        // Set anchor based on position
        let anchor = match position {
            AnchorPosition::BottomCenter => {
                Anchor::Bottom | Anchor::Left | Anchor::Right
            }
            AnchorPosition::TopCenter => {
                Anchor::Top | Anchor::Left | Anchor::Right
            }
            AnchorPosition::BottomLeft => Anchor::Bottom | Anchor::Left,
            AnchorPosition::BottomRight => Anchor::Bottom | Anchor::Right,
        };

        layer_surface.set_anchor(anchor);
        layer_surface.set_size(width, height);
        layer_surface.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
        layer_surface.commit();

        Ok(layer_surface)
    }

    /// Show the panel with candidates
    pub fn show(&mut self, candidates: &[String]) {
        if let Some(surface) = &self.surface {
            // For now, just trace - actual rendering would need wl_shm + buffer
            tracing::debug!("Showing {} candidates on panel", candidates.len());
        }
    }

    /// Hide the panel
    pub fn hide(&mut self) {
        if let Some(surface) = &self.surface {
            // Commit empty buffer to hide
            tracing::debug!("Hiding candidate panel");
        }
    }
}

/// Position for the candidate panel
#[derive(Debug, Clone, Copy)]
pub enum AnchorPosition {
    BottomCenter,
    TopCenter,
    BottomLeft,
    BottomRight,
}

impl Default for AnchorPosition {
    fn default() -> Self {
        Self::BottomCenter
    }
}