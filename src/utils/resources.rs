use std::{path::PathBuf};

#[cfg(target_family = "unix")]
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .and_then(|h| if h.is_empty() { None } else { Some(h) })
        .map(PathBuf::from)
}

#[cfg(all(target_family = "unix", not(target_os = "macos")))]
fn xdg_config_base() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .and_then(|h| if h.is_empty() { None } else { Some(h) })
        .map(PathBuf::from)
        .or_else(|| home().map(|h| h.join(".config")))
}

/// Folder used by versions before settings moved to their own app folder
/// (shared with the Neothesia piano app on Linux).
#[cfg(all(target_family = "unix", not(target_os = "macos")))]
fn xdg_config() -> Option<PathBuf> {
    xdg_config_base().map(|p| p.join("neothesia"))
}

/// Per-user folder for Drumsthesia's settings and data.
///
/// - Linux: `~/.config/drumsthesia` (or `$XDG_CONFIG_HOME/drumsthesia`)
/// - Windows: `%APPDATA%\Drumsthesia`
/// - macOS: `~/Library/Application Support/Drumsthesia`
pub fn app_dir() -> Option<PathBuf> {
    #[cfg(all(target_family = "unix", not(target_os = "macos")))]
    return xdg_config_base().map(|p| p.join("drumsthesia"));

    #[cfg(target_os = "windows")]
    return std::env::var_os("APPDATA")
        .filter(|p| !p.is_empty())
        .map(|p| PathBuf::from(p).join("Drumsthesia"))
        .or_else(|| Some(PathBuf::from(".")));

    #[cfg(target_os = "macos")]
    return home().map(|h| h.join("Library/Application Support/Drumsthesia"));
}

/// Where older versions kept settings.ron.
fn legacy_settings_ron() -> Option<PathBuf> {
    #[cfg(all(target_family = "unix", not(target_os = "macos")))]
    return xdg_config().map(|p| p.join("settings.ron"));

    #[cfg(target_os = "windows")]
    return std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("settings.ron")));

    #[cfg(target_os = "macos")]
    return bundled_resource_path("settings", "ron").map(PathBuf::from);
}

const SF2_NAME: &str = "Arachno SoundFont - Version 1.0.sf2";

/// The soundfont placed next to the executable, if any.
#[allow(dead_code)] // unused on macOS, where it lives in the app bundle
fn sf2_next_to_exe() -> Option<PathBuf> {
    let path = std::env::current_exe().ok()?.parent()?.join(SF2_NAME);
    path.exists().then_some(path)
}

pub fn default_sf2() -> Option<PathBuf> {
    #[cfg(all(target_family = "unix", not(target_os = "macos")))]
    {
        if let Some(path) = sf2_next_to_exe() {
            return Some(path);
        }

        for dir in [app_dir(), xdg_config()].into_iter().flatten() {
            let path = dir.join(SF2_NAME);
            if path.exists() {
                return Some(path);
            }
        }

        let flatpak = PathBuf::from("/app/share/drumsthesia/Arachno SoundFont - Version 1.0.sf2");
        if flatpak.exists() {
            Some(flatpak)
        } else {
            None
        }
    }

    #[cfg(target_os = "windows")]
    return sf2_next_to_exe().or_else(|| Some(PathBuf::from(SF2_NAME)));

    #[cfg(target_os = "macos")]
    return bundled_resource_path("Arachno SoundFont - Version 1.0", "sf2").map(PathBuf::from);
}

pub fn settings_ron() -> Option<PathBuf> {
    let path = app_dir()?.join("settings.ron");
    if !path.exists() {
        // One-off migration from the old location.
        if let Some(old) = legacy_settings_ron().filter(|p| p.exists()) {
            if std::fs::create_dir_all(path.parent()?).is_ok() {
                match std::fs::copy(&old, &path) {
                    Ok(_) => log::info!("Moved settings from {:?} to {:?}", old, path),
                    Err(err) => log::warn!("Could not migrate settings from {:?}: {}", old, err),
                }
            }
        }
    }
    Some(path)
}

#[cfg(target_os = "macos")]
fn bundled_resource_path(name: &str, extension: &str) -> Option<String> {
    use objc::runtime::{Class, Object};
    use objc::{msg_send, sel, sel_impl};

    unsafe {
        let cls = Class::get("NSBundle").unwrap();
        let bundle: *mut Object = msg_send![cls, mainBundle];
        let cls = Class::get("NSString").unwrap();
        let objc_str: *mut Object = msg_send![cls, alloc];
        let objc_name: *mut Object = msg_send![objc_str,
                                              initWithBytes:name.as_ptr()
                                              length:name.len()
                                              encoding: 4]; // UTF8_ENCODING
        let objc_str: *mut Object = msg_send![cls, alloc];
        let objc_ext: *mut Object = msg_send![objc_str,
                                              initWithBytes:extension.as_ptr()
                                              length:extension.len()
                                              encoding: 4]; // UTF8_ENCODING
        let ini: *mut Object = msg_send![bundle,
                                         pathForResource:objc_name
                                         ofType:objc_ext];
        let _: () = msg_send![objc_name, release];
        let _: () = msg_send![objc_ext, release];
        let cstr: *const i8 = msg_send![ini, UTF8String];
        if !cstr.is_null() {
            let rstr = std::ffi::CStr::from_ptr(cstr)
                .to_string_lossy()
                .into_owned();
            return Some(rstr);
        }
        None
    }
}
