//! `TrayManager` — gerencia o ciclo de vida do ícone do tray e seu menu.
//!
//! Decisões de design (ver ADR-003):
//!  - Os itens do menu são reconstruídos a cada mudança de IP para manter o
//!    código simples e evitar referências mutáveis a handles de `MenuItem` entre tasks.
//!  - O tooltip é sempre atualizado independentemente do SO.
//!  - No macOS o IP também é exibido como título do tray (ao lado do ícone)
//!    via branch `#[cfg(target_os = "macos")]`.
//!  - Acesso à área de transferência usa `arboard`, compatível com as três plataformas.

use std::sync::Arc;

use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager,
};

use crate::application::{ConsultaService, IpService};
use crate::domain::IpAddressInfo;

/// Tray icon identifier — used to look up the icon handle for updates.
const TRAY_ID: &str = "main";

// ---------------------------------------------------------------------------
// Menu item IDs
// ---------------------------------------------------------------------------
const ID_IP_DISPLAY: &str = "ip_display";
const ID_REFRESH: &str = "refresh";
const ID_COPY_IP: &str = "copy_ip";
const ID_CONSULTAR: &str = "consultar_api";
const ID_CONSULTA_RESULT: &str = "consulta_result";
const ID_QUIT: &str = "quit";

pub struct TrayManager;

impl TrayManager {
    /// Creates the tray icon and registers all menu event handlers.
    ///
    /// Called once during application setup.
    pub fn build(app: &AppHandle, service: Arc<IpService>) -> tauri::Result<()> {
        let menu = Self::build_menu(app, "Loading…")?;
        let icon = Self::tray_icon(app);

        TrayIconBuilder::with_id(TRAY_ID)
            .icon(icon)
            .tooltip("IPTray — detecting IP…")
            .menu(&menu)
            .show_menu_on_left_click(true)
            .on_menu_event({
                let service = service.clone();
                move |app, event| Self::handle_menu_event(app, &service, event.id.as_ref())
            })
            .build(app)?;

        Ok(())
    }

    // -----------------------------------------------------------------------
    // Event handling
    // -----------------------------------------------------------------------

    fn handle_menu_event(app: &AppHandle, service: &Arc<IpService>, id: &str) {
        match id {
            ID_QUIT => {
                log::info!("User requested quit.");
                app.exit(0);
            }
            ID_REFRESH => {
                let service = service.clone();
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    match service.refresh().await {
                        Ok(addresses) => Self::update_display(&app, &addresses),
                        Err(e) => {
                            log::warn!("Manual refresh failed: {}", e);
                            Self::update_display(&app, &[]);
                        }
                    }
                });
            }
            ID_COPY_IP => {
                let service = service.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(addr) = service.get_primary_address().await {
                        Self::copy_to_clipboard(addr.to_string());
                    }
                });
            }
            ID_CONSULTAR => {
                let app = app.clone();
                let ip_service = service.clone();
                tauri::async_runtime::spawn(async move {
                    // Retrieve the optional ConsultaService from managed state.
                    let consulta_svc: tauri::State<'_, std::sync::Arc<ConsultaService>> =
                        match app.try_state() {
                            Some(s) => s,
                            None => {
                                log::warn!("Consulta API service is not configured.");
                                return;
                            }
                        };

                    // Rebuild menu immediately to show "Consultando..." label.
                    let ips = ip_service.get_addresses().await;
                    TrayManager::update_display(&app, &ips);

                    // Execute the query (updates the display label internally).
                    let _ = consulta_svc.inner().consultar().await;

                    // Rebuild menu once more with the final result label.
                    let ips = ip_service.get_addresses().await;
                    TrayManager::update_display(&app, &ips);
                });
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------------
    // Display update (called from background task and menu event handler)
    // -----------------------------------------------------------------------

    /// Updates the tray tooltip, optional title (macOS), and rebuilds the menu
    /// to reflect the current IP address list.
    pub fn update_display(app: &AppHandle, addresses: &[IpAddressInfo]) {
        let primary_ip = addresses
            .first()
            .map(|a| a.to_string())
            .unwrap_or_else(|| "unavailable".to_string());

        let tooltip = format!("IPTray\nIP: {}", primary_ip);

        let Some(tray) = app.tray_by_id(TRAY_ID) else {
            log::error!("Tray icon '{}' not found.", TRAY_ID);
            return;
        };

        if let Err(e) = tray.set_tooltip(Some(&tooltip)) {
            log::warn!("Could not update tray tooltip: {}", e);
        }

        // On macOS, display the IP as the tray bar title (text next to icon).
        #[cfg(target_os = "macos")]
        if let Err(e) = tray.set_title(Some(&primary_ip)) {
            log::warn!("Could not update tray title: {}", e);
        }

        // Rebuild the menu so the IP display row is always current.
        let ip_label = if addresses.is_empty() {
            "IP: unavailable".to_string()
        } else {
            addresses
                .iter()
                .map(|a| a.display_label())
                .collect::<Vec<_>>()
                .join("\n")
        };

        if let Ok(menu) = Self::build_menu(app, &ip_label) {
            if let Err(e) = tray.set_menu(Some(menu)) {
                log::warn!("Could not update tray menu: {}", e);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Helpers
    // -----------------------------------------------------------------------

    fn build_menu(app: &AppHandle, ip_label: &str) -> tauri::Result<Menu<tauri::Wry>> {
        let ip_item = MenuItem::with_id(app, ID_IP_DISPLAY, ip_label, false, None::<&str>)?;
        let sep1 = PredefinedMenuItem::separator(app)?;
        let refresh = MenuItem::with_id(app, ID_REFRESH, "Refresh", true, None::<&str>)?;
        let copy = MenuItem::with_id(app, ID_COPY_IP, "Copy IP", true, None::<&str>)?;
        let sep2 = PredefinedMenuItem::separator(app)?;
        let quit = MenuItem::with_id(app, ID_QUIT, "Quit", true, None::<&str>)?;

        // Include consulta API items only when the service is configured.
        if let Some(svc) = app.try_state::<std::sync::Arc<ConsultaService>>() {
            let result_label = svc.inner().get_display_label();
            let sep_api = PredefinedMenuItem::separator(app)?;
            let consultar =
                MenuItem::with_id(app, ID_CONSULTAR, "Consultar API", true, None::<&str>)?;
            let result_item =
                MenuItem::with_id(app, ID_CONSULTA_RESULT, &result_label, false, None::<&str>)?;

            Menu::with_items(
                app,
                &[
                    &ip_item, &sep1, &refresh, &copy, &sep_api, &consultar, &result_item, &sep2,
                    &quit,
                ],
            )
        } else {
            Menu::with_items(app, &[&ip_item, &sep1, &refresh, &copy, &sep2, &quit])
        }
    }

    /// Returns an owned `Image<'static>` for the tray icon.
    ///
    /// Tries to use the app's bundled icon first; falls back to a programmatic
    /// blue square if icons have not been generated yet.
    fn tray_icon(app: &AppHandle) -> Image<'static> {
        app.default_window_icon()
            .map(|img| {
                // Create an owned copy so the Image is not tied to `app`'s lifetime.
                Image::new_owned(img.rgba().to_vec(), img.width(), img.height())
            })
            .unwrap_or_else(Self::fallback_icon)
    }

    /// Generates a minimal solid-blue 32×32 RGBA icon used when the bundled
    /// icon files have not been generated yet (development convenience).
    fn fallback_icon() -> Image<'static> {
        const SIZE: u32 = 32;
        let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
        for _ in 0..(SIZE * SIZE) {
            data.extend_from_slice(&[0x00, 0x78, 0xFF, 0xFF]); // #0078FF fully opaque
        }
        Image::new_owned(data, SIZE, SIZE)
    }

    fn copy_to_clipboard(text: String) {
        match arboard::Clipboard::new() {
            Ok(mut cb) => {
                if let Err(e) = cb.set_text(&text) {
                    log::warn!("Clipboard write failed: {}", e);
                } else {
                    log::info!("Copied '{}' to clipboard.", text);
                }
            }
            Err(e) => log::warn!("Could not open clipboard: {}", e),
        }
    }
}
